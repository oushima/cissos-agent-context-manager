//! Background-surviving streaming local CLI chat runner for `cissos-server`.
//!
//! Spawns allowlisted local CLIs (`agy`, `claude`, `codex`) with explicit
//! `argv` arrays (never via a shell), normalizes their JSON streams into
//! [`ChatStreamEvent`] SSE frames, and buffers events inside [`ChatHub`] so
//! browser refreshes or Vite HMR reloads never kill an in-flight agent run.
//! Runs are terminated only when the user explicitly calls `POST /api/chat/stop`.

use std::collections::HashMap;
use std::convert::Infallible;
use std::path::PathBuf;
use std::pin::Pin;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use cissos_core::chat::{
    ChatProviderId, ChatProvidersReport, ChatRequestSpec, ChatStreamEvent, build_command_args,
    discover_providers, find_binary, parse_agy_event_line, parse_claude_event_line,
    parse_codex_event_line, validate_request,
};
use cissos_core::{Env, ProjectPath};
use futures_core::Stream;
use serde::Serialize;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{broadcast, mpsc, oneshot};

const PROVIDERS_CACHE_TTL: Duration = Duration::from_secs(30);
const FINISHED_RUN_TTL: Duration = Duration::from_secs(90);
const MAX_BUFFERED_EVENTS: usize = 4096;

/// Summary of an active or recently finished background chat run.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ActiveChatRunSummary {
    pub(crate) run_id: String,
    pub(crate) thread_id: Option<String>,
    pub(crate) provider: ChatProviderId,
    pub(crate) conversation_id: Option<String>,
    pub(crate) event_count: usize,
    pub(crate) finished: bool,
}

struct ActiveRun {
    run_id: String,
    thread_id: Option<String>,
    provider: ChatProviderId,
    conversation_id: Mutex<Option<String>>,
    events: Mutex<Vec<ChatStreamEvent>>,
    finished: AtomicBool,
    finished_at: Mutex<Option<Instant>>,
    cancel_tx: Mutex<Option<oneshot::Sender<()>>>,
    notify: broadcast::Sender<usize>,
}

impl ActiveRun {
    fn new(
        run_id: String,
        thread_id: Option<String>,
        provider: ChatProviderId,
        conv_id: Option<String>,
        cancel_tx: oneshot::Sender<()>,
    ) -> Arc<Self> {
        let (notify, _) = broadcast::channel(256);
        Arc::new(Self {
            run_id,
            thread_id,
            provider,
            conversation_id: Mutex::new(conv_id),
            events: Mutex::new(Vec::new()),
            finished: AtomicBool::new(false),
            finished_at: Mutex::new(None),
            cancel_tx: Mutex::new(Some(cancel_tx)),
            notify,
        })
    }

    fn push_event(&self, ev: ChatStreamEvent) {
        match &ev {
            ChatStreamEvent::Session {
                conversation_id, ..
            } if !conversation_id.is_empty() => {
                if let Ok(mut cid) = self.conversation_id.lock() {
                    *cid = Some(conversation_id.clone());
                }
            }
            ChatStreamEvent::Done {
                conversation_id: Some(cid),
                ..
            } if !cid.is_empty() => {
                if let Ok(mut guard) = self.conversation_id.lock() {
                    *guard = Some(cid.clone());
                }
            }
            _ => {}
        }
        let idx = if let Ok(mut buf) = self.events.lock() {
            if buf.len() >= MAX_BUFFERED_EVENTS {
                let drop_n = buf.len() / 4;
                buf.drain(0..drop_n);
            }
            buf.push(ev);
            buf.len() - 1
        } else {
            return;
        };
        let _ = self.notify.send(idx);
    }

    fn mark_finished(&self) {
        self.finished.store(true, Ordering::SeqCst);
        if let Ok(mut ts) = self.finished_at.lock() {
            *ts = Some(Instant::now());
        }
        if let Ok(mut tx) = self.cancel_tx.lock() {
            let _ = tx.take();
        }
        let _ = self.notify.send(usize::MAX);
    }

    fn stop(&self) -> bool {
        let tx = self.cancel_tx.lock().ok().and_then(|mut g| g.take());
        if let Some(cancel) = tx {
            let _ = cancel.send(());
            true
        } else {
            false
        }
    }

    fn summary(&self) -> ActiveChatRunSummary {
        let event_count = self.events.lock().map_or(0, |b| b.len());
        let conversation_id = self.conversation_id.lock().ok().and_then(|g| g.clone());
        ActiveChatRunSummary {
            run_id: self.run_id.clone(),
            thread_id: self.thread_id.clone(),
            provider: self.provider,
            conversation_id,
            event_count,
            finished: self.finished.load(Ordering::SeqCst),
        }
    }
}

/// Tracks active/recent background runs and caches provider discovery.
#[derive(Clone, Default)]
pub(crate) struct ChatHub {
    runs: Arc<Mutex<HashMap<String, Arc<ActiveRun>>>>,
    cache: Arc<Mutex<Option<(Instant, ChatProvidersReport)>>>,
}

impl std::fmt::Debug for ChatHub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChatHub").finish_non_exhaustive()
    }
}

impl ChatHub {
    /// Create a fresh empty chat hub.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    fn prune_expired(&self) {
        if let Ok(mut map) = self.runs.lock() {
            map.retain(|_, run| {
                if !run.finished.load(Ordering::SeqCst) {
                    return true;
                }
                run.finished_at
                    .lock()
                    .ok()
                    .and_then(|g| *g)
                    .is_some_and(|t| t.elapsed() < FINISHED_RUN_TTL)
            });
        }
    }

    /// Return cached or freshly discovered provider/model/effort metadata.
    pub(crate) async fn providers(&self, env: &Env, force_refresh: bool) -> ChatProvidersReport {
        if !force_refresh
            && let Ok(guard) = self.cache.lock()
            && let Some((ts, rep)) = guard.as_ref()
            && ts.elapsed() < PROVIDERS_CACHE_TTL
        {
            return rep.clone();
        }
        let home = env.home().to_path_buf();
        let rep = tokio::task::spawn_blocking(move || discover_providers(&home))
            .await
            .unwrap_or_else(|_| ChatProvidersReport {
                providers: Vec::new(),
            });
        if let Ok(mut guard) = self.cache.lock() {
            *guard = Some((Instant::now(), rep.clone()));
        }
        rep
    }

    /// List all currently active (and recently finished) background chat runs.
    pub(crate) fn list_runs(&self) -> Vec<ActiveChatRunSummary> {
        self.prune_expired();
        self.runs
            .lock()
            .ok()
            .map(|map| map.values().map(|r| r.summary()).collect())
            .unwrap_or_default()
    }

    /// Cancel an active run by ID. Returns `true` if a live run was signaled.
    pub(crate) fn stop(&self, run_id: &str) -> bool {
        let run = self
            .runs
            .lock()
            .ok()
            .and_then(|map| map.get(run_id).cloned());
        run.is_some_and(|r| r.stop())
    }

    /// Subscribe to a run's SSE stream starting at event index `from`.
    pub(crate) fn subscribe(&self, run_id: &str, from: usize) -> Option<ChatEventStream> {
        self.prune_expired();
        let run = self
            .runs
            .lock()
            .ok()
            .and_then(|map| map.get(run_id).cloned())?;
        Some(stream_from_run(run, from))
    }

    fn insert_run(&self, run: Arc<ActiveRun>) {
        self.prune_expired();
        if let Ok(mut map) = self.runs.lock() {
            map.insert(run.run_id.clone(), run);
        }
    }
}

/// SSE stream wrapper backed by a bounded `mpsc` channel.
pub(crate) struct ChatEventStream {
    rx: mpsc::Receiver<ChatStreamEvent>,
}

impl Stream for ChatEventStream {
    type Item = Result<axum::response::sse::Event, Infallible>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match Pin::new(&mut self.rx).poll_recv(cx) {
            Poll::Ready(Some(ev)) => {
                let data = serde_json::to_string(&ev).unwrap_or_else(|_| "{}".to_owned());
                Poll::Ready(Some(Ok(axum::response::sse::Event::default().data(data))))
            }
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}

fn stream_from_run(run: Arc<ActiveRun>, from: usize) -> ChatEventStream {
    let (tx, rx) = mpsc::channel::<ChatStreamEvent>(128);
    let mut bcast_rx = run.notify.subscribe();

    tokio::spawn(async move {
        let mut cursor = from;
        loop {
            let batch: Vec<ChatStreamEvent> = run
                .events
                .lock()
                .map(|buf| {
                    if cursor < buf.len() {
                        let slice = buf[cursor..].to_vec();
                        cursor = buf.len();
                        slice
                    } else {
                        Vec::new()
                    }
                })
                .unwrap_or_default();

            for ev in batch {
                if tx.send(ev).await.is_err() {
                    // Client disconnected; background CLI run keeps going!
                    return;
                }
            }

            if run.finished.load(Ordering::SeqCst) {
                // Flush any final events appended right before finished flag flipped.
                let tail: Vec<ChatStreamEvent> = run
                    .events
                    .lock()
                    .map(|buf| {
                        if cursor < buf.len() {
                            let slice = buf[cursor..].to_vec();
                            cursor = buf.len();
                            slice
                        } else {
                            Vec::new()
                        }
                    })
                    .unwrap_or_default();
                for ev in tail {
                    if tx.send(ev).await.is_err() {
                        return;
                    }
                }
                break;
            }

            if bcast_rx.recv().await.is_err() {
                // Lagged or closed; re-check buffer on next iteration.
                if run.finished.load(Ordering::SeqCst) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
    });

    ChatEventStream { rx }
}

fn new_run_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("run-{nanos:x}")
}

/// Spawn the requested CLI provider in a detached background task and return a
/// live SSE stream attached from event `0`.
///
/// # Errors
/// Returns a user-facing error message if validation fails, the binary is
/// missing, or the working directory is invalid.
#[allow(clippy::too_many_lines)]
pub(crate) async fn start_stream(
    hub: ChatHub,
    env: Env,
    mut spec: ChatRequestSpec,
    thread_id: Option<String>,
) -> Result<(String, ChatEventStream), String> {
    validate_request(&spec).map_err(|e| e.to_string())?;

    let cwd: Option<PathBuf> = if let Some(raw_proj) = spec
        .project_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let p = ProjectPath::from_untrusted_absolute(raw_proj).map_err(|e| e.to_string())?;
        let canon = p.as_path().to_path_buf();
        spec.project_path = Some(canon.to_string_lossy().into_owned());
        Some(canon)
    } else {
        spec.project_path = None;
        None
    };

    let Some(bin) = find_binary(spec.provider) else {
        return Err(format!(
            "{} CLI (`{}`) is not installed on this machine.",
            spec.provider.display_name(),
            spec.provider.binary_name()
        ));
    };

    let catalog = hub.providers(&env, false).await;
    let provider_models = catalog
        .providers
        .iter()
        .find(|p| p.id == spec.provider)
        .map(|p| p.models.clone())
        .unwrap_or_default();

    let args = build_command_args(&spec, &provider_models).map_err(|e| e.to_string())?;
    let run_id = new_run_id();
    let (cancel_tx, mut cancel_rx) = oneshot::channel::<()>();
    let run = ActiveRun::new(
        run_id.clone(),
        thread_id.filter(|s| !s.trim().is_empty()),
        spec.provider,
        spec.conversation_id.clone(),
        cancel_tx,
    );
    hub.insert_run(run.clone());

    let stream = stream_from_run(run.clone(), 0);
    let run_id_task = run_id.clone();
    let provider = spec.provider;

    tokio::spawn(async move {
        let mut cmd = Command::new(&bin);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env("CISSOS_CHAT_NESTED", "1")
            .kill_on_drop(true);
        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }

        run.push_event(ChatStreamEvent::Session {
            run_id: run_id_task.clone(),
            provider,
            conversation_id: spec.conversation_id.clone().unwrap_or_default(),
        });

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                run.push_event(ChatStreamEvent::Error {
                    message: format!("Failed to start `{}`: {e}", provider.binary_name()),
                });
                run.push_event(ChatStreamEvent::Done {
                    conversation_id: spec.conversation_id,
                    ok: false,
                    duration_ms: None,
                    cost_usd: None,
                });
                run.mark_finished();
                return;
            }
        };

        let stderr_task = child.stderr.take().map(|stderr| {
            tokio::spawn(async move {
                let mut reader = BufReader::new(stderr).lines();
                let mut buf = Vec::<String>::new();
                while let Ok(Some(line)) = reader.next_line().await {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() && buf.len() < 12 {
                        buf.push(trimmed.chars().take(240).collect());
                    }
                }
                buf.join("\n")
            })
        });

        let mut saw_done = false;
        let mut saw_delta = false;
        let mut last_conv_id = spec.conversation_id.clone();
        let mut cancelled = false;

        if let Some(stdout) = child.stdout.take() {
            let mut lines = BufReader::new(stdout).lines();
            loop {
                tokio::select! {
                    _ = &mut cancel_rx => {
                        cancelled = true;
                        let _ = child.kill().await;
                        break;
                    }
                    next = lines.next_line() => {
                        match next {
                            Ok(Some(line)) => {
                                let events = match provider {
                                    ChatProviderId::Antigravity => parse_agy_event_line(&run_id_task, &line),
                                    ChatProviderId::Claude => parse_claude_event_line(&run_id_task, &line, &mut saw_delta),
                                    ChatProviderId::Codex => parse_codex_event_line(&run_id_task, &line),
                                };
                                for ev in events {
                                    match &ev {
                                        ChatStreamEvent::Session { conversation_id, .. } if !conversation_id.is_empty() => {
                                            last_conv_id = Some(conversation_id.clone());
                                        }
                                        ChatStreamEvent::Done { conversation_id, .. } => {
                                            saw_done = true;
                                            if let Some(cid) = conversation_id.as_ref().filter(|s| !s.is_empty()) {
                                                last_conv_id = Some(cid.clone());
                                            }
                                        }
                                        _ => {}
                                    }
                                    run.push_event(ev);
                                }
                            }
                            Ok(None) | Err(_) => break,
                        }
                    }
                }
            }
        }

        let status = child.wait().await.ok();
        let stderr_text = if let Some(h) = stderr_task {
            h.await.unwrap_or_default()
        } else {
            String::new()
        };

        if cancelled {
            run.push_event(ChatStreamEvent::Status {
                message: "Stopped by user.".to_owned(),
            });
            run.push_event(ChatStreamEvent::Done {
                conversation_id: last_conv_id,
                ok: false,
                duration_ms: None,
                cost_usd: None,
            });
        } else if !saw_done {
            let ok = status.is_some_and(|s| s.success());
            if !ok && !stderr_text.is_empty() {
                run.push_event(ChatStreamEvent::Error {
                    message: stderr_text,
                });
            }
            run.push_event(ChatStreamEvent::Done {
                conversation_id: last_conv_id,
                ok,
                duration_ms: None,
                cost_usd: None,
            });
        }

        run.mark_finished();
    });

    Ok((run_id, stream))
}
