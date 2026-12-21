//! # cissos-server
//!
//! Hardened localhost HTTP API and embedded Svelte 5 UI for **Cissos — Agent
//! Context Manager**.
//!
//! Security contract (§7):
//! - Binds strictly to `127.0.0.1:0` (ephemeral loopback port).
//! - Single-use 256-bit CSPRNG bootstrap token exchanged via
//!   `GET /auth/callback?token=<hex>` (constant-time compare) for a separate
//!   256-bit `HttpOnly; SameSite=Strict` session cookie.
//! - Every route rejects non-loopback `Host` headers (`403`, DNS rebinding).
//! - Mutating methods (`POST`, `PUT`, `DELETE`, `PATCH`) require matching
//!   `Origin` AND `Sec-Fetch-Site: same-origin` (`403`, CSRF).
//! - Strict CSP, `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`.
//! - Markdown previews rendered via `pulldown-cmark` and sanitized via
//!   `ammonia::clean`.
//! - All synchronous `cissos-core` calls run inside `tokio::task::spawn_blocking`.

mod chat;

use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use axum::extract::{Path as AxumPath, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use cissos_core::{
    AgentSelection, ApplyOptions, CheckRequest, CoreError, DeleteEntryTarget, Env, ErrorKind,
    InspectRequest, ProfileId, ProjectPath, Publisher, Session,
};
use futures_core::Stream;
use notify::{Event as NotifyEvent, RecommendedWatcher, RecursiveMode, Watcher};
use pulldown_cmark::{Options as MdOptions, Parser as MdParser, html as md_html};
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use serde_json::json;
use subtle::ConstantTimeEq;
use tokio::net::TcpListener;
use tokio::sync::mpsc;

const SESSION_COOKIE: &str = "cissos_session";
const CSP_HEADER: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'";

#[derive(RustEmbed)]
#[folder = "../../web/dist"]
struct Assets;

/// Server configuration and cryptographic state.
#[derive(Clone)]
pub struct AppState {
    env: Env,
    fallback_project: Option<PathBuf>,
    port: u16,
    bootstrap_token: Arc<Mutex<Option<String>>>,
    session_id: String,
    chat: chat::ChatHub,
}

impl std::fmt::Debug for AppState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState")
            .field("port", &self.port)
            .field("fallback_project", &self.fallback_project)
            .finish_non_exhaustive()
    }
}

fn random_hex_256() -> String {
    let mut bytes = [0u8; 32];
    rand::fill(&mut bytes);
    hex::encode(bytes)
}

impl AppState {
    /// Build state bound to `port` using `env` and an optional fallback project
    /// directory (shown first when `machine.toml` has no bindings yet).
    pub fn new(env: Env, fallback_project: Option<PathBuf>, port: u16) -> (Self, String) {
        let token = random_hex_256();
        let session_id = random_hex_256();
        let state = Self {
            env,
            fallback_project,
            port,
            bootstrap_token: Arc::new(Mutex::new(Some(token.clone()))),
            session_id,
            chat: chat::ChatHub::new(),
        };
        (state, token)
    }

    fn host_allowed(&self, host: &str) -> bool {
        host == format!("127.0.0.1:{}", self.port) || host == format!("localhost:{}", self.port)
    }

    fn origin_allowed(&self, origin: &str) -> bool {
        origin == format!("http://127.0.0.1:{}", self.port)
            || origin == format!("http://localhost:{}", self.port)
    }
}

/// Server startup/runtime errors.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ServerError {
    /// Binding or serving failed.
    #[error("server I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Could not initialize the async runtime.
    #[error("runtime error: {0}")]
    Runtime(String),
}

fn json_error(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(json!({ "error": msg.into() }))).into_response()
}

fn map_core_error(err: &CoreError) -> Response {
    let status = match err.kind() {
        ErrorKind::InvalidInput => StatusCode::BAD_REQUEST,
        ErrorKind::Safety => StatusCode::CONFLICT,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    json_error(status, err.to_string())
}

fn extract_cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|s| s.split(';'))
        .find_map(|pair| {
            let (k, v) = pair.trim().split_once('=')?;
            (k.trim() == name).then_some(v.trim())
        })
}

fn session_valid(headers: &HeaderMap, expected: &str) -> bool {
    let Some(got) = extract_cookie(headers, SESSION_COOKIE) else {
        return false;
    };
    got.len() == expected.len() && bool::from(got.as_bytes().ct_eq(expected.as_bytes()))
}

async fn security_headers_and_guards(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    // 1. DNS rebinding guard: Host must be strictly 127.0.0.1:<port> or localhost:<port>.
    let host_ok = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|h| state.host_allowed(h));
    if !host_ok {
        return attach_headers(json_error(StatusCode::FORBIDDEN, "invalid Host header"));
    }

    // 2. CSRF guard on mutating HTTP methods.
    let mutating = matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::DELETE | Method::PATCH
    );
    if mutating {
        let origin_ok = req
            .headers()
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|o| state.origin_allowed(o));
        let fetch_ok = req
            .headers()
            .get("sec-fetch-site")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|s| s == "same-origin");
        if !origin_ok || !fetch_ok {
            return attach_headers(json_error(
                StatusCode::FORBIDDEN,
                "CSRF check failed: missing or mismatched Origin / Sec-Fetch-Site",
            ));
        }
    }

    // 3. Session cookie required on all /api/* routes.
    if req.uri().path().starts_with("/api/") && !session_valid(req.headers(), &state.session_id) {
        return attach_headers(json_error(StatusCode::UNAUTHORIZED, "unauthorized"));
    }

    attach_headers(next.run(req).await)
}

fn attach_headers(mut res: Response) -> Response {
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP_HEADER),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    res
}

async fn run_core<T, F>(f: F) -> Result<T, Response>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, CoreError> + Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map_err(|e| map_core_error(&e))
}

/// Sanitize Markdown into XSS-safe HTML (`pulldown-cmark` → `ammonia::clean`).
pub fn render_safe_markdown(markdown: &str) -> String {
    let mut opts = MdOptions::empty();
    opts.insert(MdOptions::ENABLE_TABLES);
    opts.insert(MdOptions::ENABLE_STRIKETHROUGH);
    opts.insert(MdOptions::ENABLE_TASKLISTS);
    let parser = MdParser::new_ext(markdown, opts);
    let mut raw_html = String::new();
    md_html::push_html(&mut raw_html, parser);
    ammonia::clean(&raw_html)
}

// ------------------------------------------------------------------ auth

#[derive(Debug, Deserialize)]
struct AuthQuery {
    token: String,
}

async fn auth_callback(State(state): State<AppState>, Query(q): Query<AuthQuery>) -> Response {
    let consumed = {
        let Ok(mut guard) = state.bootstrap_token.lock() else {
            return json_error(StatusCode::INTERNAL_SERVER_ERROR, "token lock poisoned");
        };
        let Some(expected) = guard.as_ref() else {
            return json_error(StatusCode::FORBIDDEN, "bootstrap token already consumed");
        };
        let matched = q.token.len() == expected.len()
            && bool::from(q.token.as_bytes().ct_eq(expected.as_bytes()));
        if matched {
            *guard = None;
            true
        } else {
            false
        }
    };
    if !consumed {
        return json_error(StatusCode::FORBIDDEN, "invalid bootstrap token");
    }
    let cookie = format!(
        "{SESSION_COOKIE}={}; HttpOnly; SameSite=Strict; Path=/",
        state.session_id
    );
    let mut resp = Redirect::to("/").into_response();
    if let Ok(val) = HeaderValue::from_str(&cookie) {
        resp.headers_mut().insert(header::SET_COOKIE, val);
    }
    resp
}

// ------------------------------------------------------------- read API

async fn api_projects(State(state): State<AppState>) -> Response {
    let env = state.env;
    let fallback = state.fallback_project;
    let res = run_core(move || {
        let session = Session::load(env)?;
        let projects = session.list_projects_with_fallback(fallback.as_deref());
        let store_files = session.list_store_files();
        let active_profile = session.active_profile(None).to_string();
        let profiles: Vec<String> = session
            .list_profiles()
            .into_iter()
            .map(|p| p.to_string())
            .collect();
        Ok(json!({
            "projects": projects,
            "store_files": store_files,
            "active_profile": active_profile,
            "profiles": profiles,
        }))
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct InspectQuery {
    project: String,
    #[serde(default = "default_all")]
    agent: String,
}

fn default_all() -> String {
    "all".to_owned()
}

async fn api_inspect(State(state): State<AppState>, Query(q): Query<InspectQuery>) -> Response {
    let env = state.env;
    let res = run_core(move || {
        let session = Session::load(env)?;
        let project = ProjectPath::from_untrusted_absolute(&q.project)?;
        let agents: AgentSelection = q.agent.parse()?;
        session.inspect(&InspectRequest::new(project).agents(agents))
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct CheckQuery {
    project: String,
    #[serde(default = "default_all")]
    agent: String,
}

async fn api_check(State(state): State<AppState>, Query(q): Query<CheckQuery>) -> Response {
    let env = state.env;
    let res = run_core(move || {
        let session = Session::load(env)?;
        let project = ProjectPath::from_untrusted_absolute(&q.project)?;
        let agents: AgentSelection = q.agent.parse()?;
        session.check(&CheckRequest::new(project).agents(agents))
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct DiffQuery {
    target: String,
}

async fn api_diff(State(state): State<AppState>, Query(q): Query<DiffQuery>) -> Response {
    let env = state.env;
    let res = run_core(move || {
        let session = Session::load(env)?;
        session.diff(std::path::Path::new(&q.target), None)
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct CreateProfileBody {
    name: String,
}

async fn api_create_profile(
    State(state): State<AppState>,
    Json(body): Json<CreateProfileBody>,
) -> Response {
    let id: ProfileId = match body.name.trim().to_ascii_lowercase().parse() {
        Ok(p) => p,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, e.to_string()),
    };
    let env = state.env;
    let res = run_core(move || {
        let session = Session::load(env)?;
        let profiles: Vec<String> = session
            .create_profile(&id)?
            .into_iter()
            .map(|p| p.to_string())
            .collect();
        Ok(json!({
            "active_profile": id.to_string(),
            "profiles": profiles,
        }))
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct ConfigureRemoteBody {
    url: String,
}

async fn api_sync_remote(
    State(state): State<AppState>,
    Json(body): Json<ConfigureRemoteBody>,
) -> Response {
    let env = state.env;
    let url = body.url;
    let res = run_core(move || Session::load(env)?.configure_git_remote(&url)).await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct AdoptBody {
    #[serde(default = "default_all")]
    agent: String,
    #[serde(default)]
    apply: bool,
}

async fn api_adopt(State(state): State<AppState>, Json(body): Json<AdoptBody>) -> Response {
    let sel: AgentSelection = match body.agent.parse() {
        Ok(s) => s,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, e.to_string()),
    };
    let env = state.env;
    let apply = body.apply;
    let res = run_core(move || Session::load(env)?.adopt(&sel, None, apply)).await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

async fn api_sync_status(State(state): State<AppState>) -> Response {
    let env = state.env;
    let res = run_core(move || Ok(Session::load(env)?.sync_status())).await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct ContextFileQuery {
    project: String,
    path: String,
}

async fn api_get_context_file(
    State(state): State<AppState>,
    Query(q): Query<ContextFileQuery>,
) -> Response {
    let project = match ProjectPath::from_untrusted_absolute(&q.project) {
        Ok(p) => p,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, e.to_string()),
    };
    let target = PathBuf::from(&q.path);
    if !target.is_absolute() {
        return json_error(StatusCode::BAD_REQUEST, "path must be absolute");
    }
    let env = state.env;
    let res = run_core(move || {
        let (path, content, writable) = Session::load(env)?.read_context_file(&project, &target)?;
        let html = render_safe_markdown(&content);
        Ok(json!({
            "path": path,
            "content": content,
            "html": html,
            "writable": writable,
        }))
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct PutContextFileBody {
    project: String,
    path: String,
    content: String,
}

async fn api_put_context_file(
    State(state): State<AppState>,
    Json(body): Json<PutContextFileBody>,
) -> Response {
    let project = match ProjectPath::from_untrusted_absolute(&body.project) {
        Ok(p) => p,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, e.to_string()),
    };
    let target = PathBuf::from(&body.path);
    if !target.is_absolute() {
        return json_error(StatusCode::BAD_REQUEST, "path must be absolute");
    }
    let env = state.env;
    let content = body.content;
    let res = run_core(move || {
        let saved = Session::load(env)?.write_context_file(&project, &target, &content)?;
        let html = render_safe_markdown(&content);
        Ok(json!({ "path": saved, "html": html }))
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

async fn api_context_history(
    State(state): State<AppState>,
    Query(q): Query<ContextFileQuery>,
) -> Response {
    let project = match ProjectPath::from_untrusted_absolute(&q.project) {
        Ok(p) => p,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, e.to_string()),
    };
    let target = PathBuf::from(&q.path);
    if !target.is_absolute() {
        return json_error(StatusCode::BAD_REQUEST, "path must be absolute");
    }
    let env = state.env;
    let res = run_core(move || {
        let snapshots = Session::load(env)?.list_context_history(&project, &target)?;
        Ok(json!({ "snapshots": snapshots }))
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct SnapshotQuery {
    project: String,
    path: String,
    id: String,
}

async fn api_context_snapshot(
    State(state): State<AppState>,
    Query(q): Query<SnapshotQuery>,
) -> Response {
    let project = match ProjectPath::from_untrusted_absolute(&q.project) {
        Ok(p) => p,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, e.to_string()),
    };
    let target = PathBuf::from(&q.path);
    if !target.is_absolute() {
        return json_error(StatusCode::BAD_REQUEST, "path must be absolute");
    }
    let env = state.env;
    let id = q.id;
    let res = run_core(move || {
        let content = Session::load(env)?.read_context_snapshot(&project, &target, &id)?;
        let html = render_safe_markdown(&content);
        Ok(json!({ "id": id, "content": content, "html": html }))
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize)]
struct DeleteEntriesBody {
    project: String,
    targets: Vec<DeleteEntryTarget>,
    #[serde(default = "default_true")]
    dry_run: bool,
    #[serde(default)]
    allow_shared: bool,
}

async fn api_delete_context_entries(
    State(state): State<AppState>,
    Json(body): Json<DeleteEntriesBody>,
) -> Response {
    let project = match ProjectPath::from_untrusted_absolute(&body.project) {
        Ok(p) => p,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, e.to_string()),
    };
    if body.targets.is_empty() {
        return json_error(StatusCode::BAD_REQUEST, "targets must not be empty");
    }
    let env = state.env;
    let targets = body.targets;
    let dry_run = body.dry_run;
    let allow_shared = body.allow_shared;
    let res = run_core(move || {
        Session::load(env)?.delete_context_entries(&project, &targets, dry_run, allow_shared)
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct SetSourceBody {
    project: String,
    path: String,
    #[serde(default)]
    publisher: Option<Publisher>,
    #[serde(default)]
    name: Option<String>,
}

async fn api_set_entry_source(
    State(state): State<AppState>,
    Json(body): Json<SetSourceBody>,
) -> Response {
    let project = match ProjectPath::from_untrusted_absolute(&body.project) {
        Ok(p) => p,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, e.to_string()),
    };
    let target = PathBuf::from(&body.path);
    if !target.is_absolute() {
        return json_error(StatusCode::BAD_REQUEST, "path must be absolute");
    }
    let env = state.env;
    let publisher = body.publisher;
    let name = body.name;
    let res = run_core(move || {
        Session::load(env)?.set_entry_source(&project, &target, publisher, name.as_deref())
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

async fn api_list_backups(State(state): State<AppState>) -> Response {
    let env = state.env;
    let res = run_core(move || Session::load(env)?.list_backups()).await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct BackupFileQuery {
    id: String,
    path: String,
}

async fn api_get_backup_file(
    State(state): State<AppState>,
    Query(q): Query<BackupFileQuery>,
) -> Response {
    let env = state.env;
    let id = q.id;
    let path = q.path;
    let res = run_core(move || {
        let content = Session::load(env)?.read_backup_file(&id, &path)?;
        let html = render_safe_markdown(&content);
        Ok(serde_json::json!({
            "id": id,
            "path": path,
            "content": content,
            "html": html,
        }))
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct DeleteBackupsBody {
    #[serde(default)]
    ids: Vec<String>,
    #[serde(default)]
    delete_all: bool,
}

async fn api_delete_backups(
    State(state): State<AppState>,
    Json(body): Json<DeleteBackupsBody>,
) -> Response {
    if !body.delete_all && body.ids.is_empty() {
        return json_error(
            StatusCode::BAD_REQUEST,
            "ids must not be empty when delete_all is false",
        );
    }
    let env = state.env;
    let ids = body.ids;
    let delete_all = body.delete_all;
    let res = run_core(move || Session::load(env)?.delete_backups(&ids, delete_all)).await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct ChatProvidersQuery {
    #[serde(default)]
    refresh: bool,
}

async fn api_chat_providers(
    State(state): State<AppState>,
    Query(q): Query<ChatProvidersQuery>,
) -> Response {
    let report = state.chat.providers(&state.env, q.refresh).await;
    Json(report).into_response()
}

#[derive(Debug, Deserialize)]
struct ChatStreamRequestBody {
    #[serde(flatten)]
    spec: cissos_core::ChatRequestSpec,
    #[serde(default)]
    images: Vec<cissos_core::ChatImageUpload>,
    #[serde(default)]
    thread_id: Option<String>,
}

async fn api_chat_stream(
    State(state): State<AppState>,
    Json(mut body): Json<ChatStreamRequestBody>,
) -> Response {
    if !body.images.is_empty() {
        let cfg = state.env.config_dir().to_path_buf();
        let uploads = std::mem::take(&mut body.images);
        let saved = tokio::task::spawn_blocking(move || {
            cissos_core::chat::save_chat_images(&cfg, &uploads)
        })
        .await;
        match saved {
            Ok(Ok(paths)) => body.spec.image_paths.extend(paths),
            Ok(Err(e)) => return json_error(StatusCode::BAD_REQUEST, e.to_string()),
            Err(e) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        }
    }
    match chat::start_stream(state.chat.clone(), state.env, body.spec, body.thread_id).await {
        Ok((_run_id, stream)) => Sse::new(stream)
            .keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
            .into_response(),
        Err(msg) => json_error(StatusCode::BAD_REQUEST, msg),
    }
}

async fn api_chat_runs(State(state): State<AppState>) -> Response {
    Json(json!({ "runs": state.chat.list_runs() })).into_response()
}

#[derive(Debug, Deserialize)]
struct ChatRunEventsQuery {
    #[serde(default)]
    from: usize,
}

async fn api_chat_run_events(
    State(state): State<AppState>,
    AxumPath(run_id): AxumPath<String>,
    Query(q): Query<ChatRunEventsQuery>,
) -> Response {
    match state.chat.subscribe(&run_id, q.from) {
        Some(stream) => Sse::new(stream)
            .keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
            .into_response(),
        None => json_error(StatusCode::NOT_FOUND, format!("run `{run_id}` not found")),
    }
}

#[derive(Debug, Deserialize)]
struct ChatStopBody {
    run_id: String,
}

async fn api_chat_stop(State(state): State<AppState>, Json(body): Json<ChatStopBody>) -> Response {
    let stopped = state.chat.stop(&body.run_id);
    Json(json!({ "stopped": stopped })).into_response()
}

async fn api_get_chat_prefs(State(state): State<AppState>) -> Response {
    let env = state.env;
    let res = run_core(move || Ok(Session::load(env)?.chat_prefs())).await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

async fn api_put_chat_prefs(
    State(state): State<AppState>,
    Json(prefs): Json<cissos_core::ChatPrefs>,
) -> Response {
    let env = state.env;
    let res = run_core(move || Session::load(env)?.save_chat_prefs(&prefs)).await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct ListChatsQuery {
    #[serde(default)]
    include_archived: bool,
}

async fn api_list_chats(
    State(state): State<AppState>,
    Query(q): Query<ListChatsQuery>,
) -> Response {
    let env = state.env;
    let include_archived = q.include_archived;
    let res = run_core(move || Session::load(env)?.list_chats(include_archived)).await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

async fn api_get_chat(State(state): State<AppState>, AxumPath(id): AxumPath<String>) -> Response {
    let env = state.env;
    let res = run_core(move || Session::load(env)?.get_chat(&id)).await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

async fn api_put_chat(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(mut thread): Json<cissos_core::ChatThread>,
) -> Response {
    thread.id = id;
    let env = state.env;
    let res = run_core(move || Session::load(env)?.save_chat(&thread)).await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct ArchiveChatBody {
    archived: bool,
}

async fn api_archive_chat(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<ArchiveChatBody>,
) -> Response {
    let env = state.env;
    let archived = body.archived;
    let res = run_core(move || Session::load(env)?.set_chat_archived(&id, archived)).await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

async fn api_delete_chat(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let env = state.env;
    let res = run_core(move || {
        let deleted = Session::load(env)?.delete_chat(&id)?;
        Ok(json!({ "deleted": deleted, "id": id }))
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct DeleteAllChatsBody {
    #[serde(default = "default_true")]
    include_archived: bool,
}

async fn api_delete_all_chats(
    State(state): State<AppState>,
    Json(body): Json<DeleteAllChatsBody>,
) -> Response {
    let env = state.env;
    let include_archived = body.include_archived;
    let res = run_core(move || {
        let session = Session::load(env)?;
        let deleted = session.delete_all_chats(include_archived)?;
        let remaining = session.list_chats(true)?.len();
        Ok(json!({ "deleted": deleted, "remaining": remaining }))
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct RestoreBody {
    project: String,
    path: String,
    id: String,
}

async fn api_context_restore(
    State(state): State<AppState>,
    Json(body): Json<RestoreBody>,
) -> Response {
    let project = match ProjectPath::from_untrusted_absolute(&body.project) {
        Ok(p) => p,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, e.to_string()),
    };
    let target = PathBuf::from(&body.path);
    if !target.is_absolute() {
        return json_error(StatusCode::BAD_REQUEST, "path must be absolute");
    }
    let env = state.env;
    let id = body.id;
    let res = run_core(move || {
        let (path, content) =
            Session::load(env)?.restore_context_snapshot(&project, &target, &id)?;
        let html = render_safe_markdown(&content);
        Ok(json!({ "path": path, "content": content, "html": html }))
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct FileQuery {
    path: String,
}

async fn api_get_file(State(state): State<AppState>, Query(q): Query<FileQuery>) -> Response {
    let env = state.env;
    let path = q.path.clone();
    let res = run_core(move || {
        let session = Session::load(env)?;
        let content = session.read_store_file(&q.path)?;
        Ok(json!({ "path": path, "content": content }))
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct PreviewRequest {
    markdown: String,
}

async fn api_preview_markdown(Json(body): Json<PreviewRequest>) -> Response {
    let html = render_safe_markdown(&body.markdown);
    Json(json!({ "html": html })).into_response()
}

// ----------------------------------------------------------- mutate API

#[derive(Debug, Deserialize)]
struct PlanBody {
    #[serde(default = "default_all")]
    agent: String,
    #[serde(default)]
    profile: Option<String>,
}

async fn api_plan(State(state): State<AppState>, Json(body): Json<PlanBody>) -> Response {
    let env = state.env;
    let res = run_core(move || {
        let session = Session::load(env)?;
        let agents: AgentSelection = body.agent.parse()?;
        let profile = body
            .profile
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(str::parse::<ProfileId>)
            .transpose()?;
        session.plan(profile.as_ref(), &agents, ApplyOptions::default())
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct ApplyBody {
    #[serde(default = "default_all")]
    agent: String,
    #[serde(default)]
    force: bool,
    #[serde(default)]
    profile: Option<String>,
}

async fn api_apply(State(state): State<AppState>, Json(body): Json<ApplyBody>) -> Response {
    let env = state.env;
    let res = run_core(move || {
        let session = Session::load(env)?;
        let agents: AgentSelection = body.agent.parse()?;
        let profile = body
            .profile
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(str::parse::<ProfileId>)
            .transpose()?;
        session.apply(
            profile.as_ref(),
            &agents,
            ApplyOptions {
                force: body.force,
                allow_symlink: false,
            },
        )
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct PullBody {
    target: String,
}

async fn api_pull(State(state): State<AppState>, Json(body): Json<PullBody>) -> Response {
    let env = state.env;
    let res = run_core(move || {
        let session = Session::load(env)?;
        let central_path = session.pull(std::path::Path::new(&body.target))?;
        Ok(json!({ "central_path": central_path }))
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct PutFileBody {
    path: String,
    content: String,
}

#[derive(Debug, Serialize)]
struct PutFileResponse {
    path: String,
}

async fn api_put_file(State(state): State<AppState>, Json(body): Json<PutFileBody>) -> Response {
    let env = state.env;
    let res = run_core(move || {
        let session = Session::load(env)?;
        let path = session.write_store_file(&body.path, &body.content)?;
        Ok(PutFileResponse { path })
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

#[derive(Debug, Deserialize)]
struct SyncBody {
    #[serde(default)]
    no_push: bool,
    #[serde(default)]
    message: Option<String>,
}

async fn api_sync(State(state): State<AppState>, Json(body): Json<SyncBody>) -> Response {
    let env = state.env;
    let res = run_core(move || {
        let session = Session::load(env)?;
        session.sync(body.no_push, body.message.as_deref())
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(r) => r,
    }
}

// --------------------------------------------------------- static files

async fn static_asset(uri: axum::http::Uri) -> Response {
    let raw = uri.path().trim_start_matches('/');
    let path = if raw.is_empty() { "index.html" } else { raw };
    let file = Assets::get(path).or_else(|| {
        if path.contains('.') {
            None
        } else {
            Assets::get("index.html")
        }
    });
    match file {
        Some(content) => {
            let effective = if path.contains('.') {
                path
            } else {
                "index.html"
            };
            let mime = if effective == "manifest.webmanifest" {
                "application/manifest+json".to_owned()
            } else {
                mime_guess::from_path(effective)
                    .first_or_octet_stream()
                    .as_ref()
                    .to_owned()
            };
            let cache_ctrl = if matches!(effective, "sw.js" | "version.json" | "index.html") {
                "no-store"
            } else {
                "public, max-age=31536000, immutable"
            };
            (
                [
                    (header::CONTENT_TYPE, mime),
                    (header::CACHE_CONTROL, cache_ctrl.to_owned()),
                ],
                content.data.into_owned(),
            )
                .into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

// ------------------------------------------------------- event stream (SSE)

const IGNORE_DIRS: [&str; 7] = [
    ".git",
    "node_modules",
    "target",
    "vendor",
    ".venv",
    "dist",
    "build",
];

fn event_is_relevant(event: &NotifyEvent) -> bool {
    if event.kind.is_access() {
        return false;
    }
    event.paths.iter().any(|p| {
        !p.components().any(|c| {
            c.as_os_str()
                .to_str()
                .is_some_and(|n| IGNORE_DIRS.contains(&n))
        })
    })
}

struct EventStream {
    rx: mpsc::Receiver<Event>,
    // Held alive only while the client stays connected; dropping releases OS watches.
    _watcher: Option<RecommendedWatcher>,
}

impl Stream for EventStream {
    type Item = Result<Event, Infallible>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.rx.poll_recv(cx).map(|opt| opt.map(Ok))
    }
}

#[derive(Debug, Deserialize)]
struct EventsQuery {
    project: String,
}

fn watch_if_exists(watcher: &mut RecommendedWatcher, path: &Path, mode: RecursiveMode) {
    if path.exists() {
        let _ = watcher.watch(path, mode);
    }
}

async fn api_events(
    State(state): State<AppState>,
    Query(q): Query<EventsQuery>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let (raw_tx, mut raw_rx) = mpsc::channel::<()>(16);
    let (sse_tx, sse_rx) = mpsc::channel::<Event>(8);

    let mut watcher = notify::recommended_watcher(move |res: notify::Result<NotifyEvent>| {
        if let Ok(ev) = res
            && event_is_relevant(&ev)
        {
            let _ = raw_tx.try_send(());
        }
    })
    .ok();

    if let Some(w) = watcher.as_mut() {
        let project = Path::new(&q.project);
        if project.is_absolute() {
            watch_if_exists(w, project, RecursiveMode::Recursive);
        }
        let cfg = state.env.config_dir();
        watch_if_exists(w, cfg, RecursiveMode::Recursive);
        let home = state.env.home();
        for sub in [".claude", ".codex", ".gemini", ".agents/skills"] {
            watch_if_exists(w, &home.join(sub), RecursiveMode::Recursive);
        }
    }

    // Coalesce OS bursts (250ms debounce) into a single SSE event; exits when client closes.
    tokio::spawn(async move {
        while raw_rx.recv().await.is_some() {
            tokio::time::sleep(Duration::from_millis(250)).await;
            while raw_rx.try_recv().is_ok() {}
            let ev = Event::default().event("change").data(r#"{"reason":"fs"}"#);
            if sse_tx.send(ev).await.is_err() {
                break;
            }
        }
    });

    Sse::new(EventStream {
        rx: sse_rx,
        _watcher: watcher,
    })
    .keep_alive(KeepAlive::new().interval(Duration::from_secs(30)))
}

/// Build the Axum router with all security middleware attached.
pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/auth/callback", get(auth_callback))
        .route("/api/events", get(api_events))
        .route("/api/projects", get(api_projects))
        .route("/api/profiles", post(api_create_profile))
        .route("/api/inspect", get(api_inspect))
        .route("/api/check", get(api_check))
        .route("/api/diff", get(api_diff))
        .route("/api/sync/status", get(api_sync_status))
        .route("/api/sync/remote", post(api_sync_remote))
        .route("/api/adopt", post(api_adopt))
        .route("/api/file", get(api_get_file).put(api_put_file))
        .route(
            "/api/context-file",
            get(api_get_context_file).put(api_put_context_file),
        )
        .route("/api/context-file/history", get(api_context_history))
        .route("/api/context-file/snapshot", get(api_context_snapshot))
        .route("/api/context-file/restore", post(api_context_restore))
        .route(
            "/api/context-entries/delete",
            post(api_delete_context_entries),
        )
        .route("/api/context-entries/source", post(api_set_entry_source))
        .route("/api/backups", get(api_list_backups))
        .route("/api/backups/file", get(api_get_backup_file))
        .route("/api/backups/delete", post(api_delete_backups))
        .route("/api/chat/providers", get(api_chat_providers))
        .route(
            "/api/chat/stream",
            post(api_chat_stream)
                .route_layer(axum::extract::DefaultBodyLimit::max(28 * 1024 * 1024)),
        )
        .route("/api/chat/runs", get(api_chat_runs))
        .route("/api/chat/runs/{run_id}/events", get(api_chat_run_events))
        .route("/api/chat/stop", post(api_chat_stop))
        .route(
            "/api/chat/prefs",
            get(api_get_chat_prefs).put(api_put_chat_prefs),
        )
        .route("/api/chats", get(api_list_chats))
        .route("/api/chats/delete-all", post(api_delete_all_chats))
        .route(
            "/api/chats/{id}",
            get(api_get_chat).put(api_put_chat).delete(api_delete_chat),
        )
        .route("/api/chats/{id}/archive", post(api_archive_chat))
        .route("/api/preview-markdown", post(api_preview_markdown))
        .route("/api/plan", post(api_plan))
        .route("/api/apply", post(api_apply))
        .route("/api/pull", post(api_pull))
        .route("/api/sync", post(api_sync))
        .fallback(static_asset)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            security_headers_and_guards,
        ))
        .with_state(state)
}

/// Start the hardened localhost server on `127.0.0.1:0` (ephemeral port).
/// Prints the single-use authenticated URL to `stdout` (flushed immediately),
/// optionally opens the default browser, and runs until interrupted.
///
/// # Errors
/// Returns [`ServerError`] if binding or serving fails.
pub fn run_ui(
    env: Env,
    fallback_project: Option<PathBuf>,
    no_open: bool,
) -> Result<(), ServerError> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| ServerError::Runtime(e.to_string()))?;

    runtime.block_on(async move {
        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).await?;
        let addr = listener.local_addr()?;
        let port = addr.port();
        let (state, token) = AppState::new(env, fallback_project, port);
        let url = format!("http://127.0.0.1:{port}/auth/callback?token={token}");
        {
            use std::io::Write as _;
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "{url}");
            let _ = out.flush();
        }
        if !no_open {
            open_browser(&url);
        }
        let app = build_router(state);
        axum::serve(listener, app).await?;
        Ok(())
    })
}

fn open_browser(url: &str) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    #[cfg(windows)]
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
}
