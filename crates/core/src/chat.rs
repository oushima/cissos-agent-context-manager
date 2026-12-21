//! Provider catalog discovery, safe CLI argument construction, and normalized
//! streaming event parsers for launching Antigravity (`agy`), Claude Code
//! (`claude`), and OpenAI Codex (`codex`) directly from the Cissos GUI/API.
//!
//! Security invariants:
//! - Only the three allowlisted provider binaries (`agy`, `claude`, `codex`)
//!   are ever resolved or invoked.
//! - Arguments are passed directly as an `argv` array (never through a shell).
//! - Model names, effort levels, and conversation IDs are strictly validated
//!   against leading dashes, control characters, and shell metacharacters.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::CoreError;
use crate::fsio;
use crate::lockfile::{self, StateLock};

const CHAT_PREFS_FILENAME: &str = "chat-prefs.json";
const CHAT_PREFS_SCHEMA: u32 = 1;
const CHATS_DIR_NAME: &str = "chats";
const MAX_CHAT_ID_LEN: usize = 80;

/// Stored tool invocation inside a persisted chat message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatStoredToolCall {
    /// Tool call identifier.
    pub id: String,
    /// Tool name.
    pub name: String,
    /// Short human-readable summary.
    #[serde(default)]
    pub summary: String,
    /// Whether the tool call has finished.
    #[serde(default)]
    pub done: bool,
    /// Whether the tool call succeeded.
    #[serde(default = "default_true")]
    pub ok: bool,
}

fn default_true() -> bool {
    true
}

/// Stored message inside a persisted [`ChatThread`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatStoredMessage {
    /// Message ID.
    pub id: String,
    /// `"user"` or `"assistant"`.
    pub role: String,
    /// Provider that handled this message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<ChatProviderId>,
    /// Model used for this message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Effort level used for this message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// Message text content.
    #[serde(default)]
    pub text: String,
    /// Reasoning/thinking text.
    #[serde(default)]
    pub thinking: String,
    /// Tool calls invoked during this message.
    #[serde(default)]
    pub tools: Vec<ChatStoredToolCall>,
    /// `"streaming"`, `"done"`, or `"error"`.
    #[serde(default = "default_msg_status")]
    pub status: String,
    /// Optional error message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_msg: Option<String>,
    /// Turn duration in ms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    /// Reported USD cost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
}

fn default_msg_status() -> String {
    "done".to_owned()
}

/// Full persisted chat thread saved at `<config_dir>/chats/<id>.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatThread {
    /// Safe unique thread ID.
    pub id: String,
    /// Display title (derived from the first user prompt).
    pub title: String,
    /// Active provider for this thread.
    pub provider: ChatProviderId,
    /// Selected model ID, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Selected effort level, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// Selected permission mode.
    #[serde(default)]
    pub permission: ChatPermissionMode,
    /// Active project path associated with this thread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_path: Option<String>,
    /// CLI conversation/session/thread ID for multi-turn resume.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    /// Whether this thread is archived.
    #[serde(default)]
    pub archived: bool,
    /// Creation time in Unix ms.
    pub created_ms: u64,
    /// Last update time in Unix ms.
    pub updated_ms: u64,
    /// Ordered messages in this thread.
    #[serde(default)]
    pub messages: Vec<ChatStoredMessage>,
}

/// Compact summary returned by chat listing endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatThreadSummary {
    /// Safe unique thread ID.
    pub id: String,
    /// Display title.
    pub title: String,
    /// Provider for this thread.
    pub provider: ChatProviderId,
    /// Selected model ID, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Selected effort level, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// Selected permission mode.
    #[serde(default)]
    pub permission: ChatPermissionMode,
    /// Associated project path, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_path: Option<String>,
    /// CLI conversation/session/thread ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    /// Whether archived.
    #[serde(default)]
    pub archived: bool,
    /// Creation time in Unix ms.
    pub created_ms: u64,
    /// Last update time in Unix ms.
    pub updated_ms: u64,
    /// Number of stored messages.
    pub message_count: usize,
}

impl ChatThread {
    /// Build a compact summary for list views.
    pub fn summary(&self) -> ChatThreadSummary {
        ChatThreadSummary {
            id: self.id.clone(),
            title: self.title.clone(),
            provider: self.provider,
            model: self.model.clone(),
            effort: self.effort.clone(),
            permission: self.permission,
            project_path: self.project_path.clone(),
            conversation_id: self.conversation_id.clone(),
            archived: self.archived,
            created_ms: self.created_ms,
            updated_ms: self.updated_ms,
            message_count: self.messages.len(),
        }
    }
}

fn chats_dir(config_dir: &Path) -> PathBuf {
    config_dir.join(CHATS_DIR_NAME)
}

fn validate_chat_id(id: &str) -> Result<(), CoreError> {
    if id.is_empty() || id.len() > MAX_CHAT_ID_LEN {
        return Err(CoreError::InvalidArgument(format!(
            "invalid chat id: must be 1..={MAX_CHAT_ID_LEN} characters"
        )));
    }
    if !id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(CoreError::InvalidArgument(format!(
            "invalid chat id `{id}`"
        )));
    }
    Ok(())
}

fn now_unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

/// List saved chat threads from `<config_dir>/chats/`, newest `updated_ms` first.
///
/// # Errors
/// Returns [`CoreError::Io`] if `<config_dir>/chats` exists and cannot be read.
pub fn list_chats(
    config_dir: &Path,
    include_archived: bool,
) -> Result<Vec<ChatThreadSummary>, CoreError> {
    let dir = chats_dir(config_dir);
    let mut out = Vec::new();
    match std::fs::read_dir(&dir) {
        Ok(entries) => {
            for entry in entries {
                let entry = entry.map_err(|e| CoreError::io(&dir, e))?;
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("json") {
                    continue;
                }
                let Ok(meta) = std::fs::symlink_metadata(&path) else {
                    continue;
                };
                if !meta.file_type().is_file() {
                    continue;
                }
                let Ok(raw) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let Ok(thread) = serde_json::from_str::<ChatThread>(&raw) else {
                    continue;
                };
                if include_archived || !thread.archived {
                    out.push(thread.summary());
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(CoreError::io(&dir, e)),
    }
    out.sort_by(|a, b| {
        b.updated_ms
            .cmp(&a.updated_ms)
            .then_with(|| b.id.cmp(&a.id))
    });
    Ok(out)
}

/// Load a single saved chat thread by ID.
///
/// # Errors
/// Rejects invalid IDs, symlinked files, or missing/corrupt threads.
pub fn get_chat(config_dir: &Path, id: &str) -> Result<ChatThread, CoreError> {
    validate_chat_id(id)?;
    let path = chats_dir(config_dir).join(format!("{id}.json"));
    let meta = std::fs::symlink_metadata(&path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            CoreError::InvalidArgument(format!("chat `{id}` not found"))
        } else {
            CoreError::io(&path, e)
        }
    })?;
    if !meta.file_type().is_file() {
        return Err(CoreError::Safety(
            "Refusing to read non-regular chat file.".to_owned(),
        ));
    }
    let raw = std::fs::read_to_string(&path).map_err(|e| CoreError::io(&path, e))?;
    serde_json::from_str::<ChatThread>(&raw).map_err(|e| CoreError::Json { path, source: e })
}

/// Persist (create or overwrite) a chat thread atomically under `state.lock`.
///
/// # Errors
/// Rejects invalid IDs or lock/serialization/I/O failures.
pub fn save_chat(config_dir: &Path, thread: &ChatThread) -> Result<ChatThread, CoreError> {
    validate_chat_id(&thread.id)?;
    let mut clean = thread.clone();
    let trimmed_title = clean.title.trim();
    clean.title = if trimmed_title.is_empty() {
        "New chat".to_owned()
    } else {
        trimmed_title.chars().take(120).collect()
    };
    let now = now_unix_ms();
    if clean.created_ms == 0 {
        clean.created_ms = now;
    }
    clean.updated_ms = now;
    let _guard = StateLock::exclusive(config_dir)?;
    let path = chats_dir(config_dir).join(format!("{}.json", clean.id));
    let bytes =
        serde_json::to_vec_pretty(&clean).map_err(|e| CoreError::InvalidArgument(e.to_string()))?;
    lockfile::atomic_write_bytes(&path, &bytes, false)?;
    Ok(clean)
}

/// Archive or unarchive a saved chat thread.
///
/// # Errors
/// Rejects invalid IDs, missing threads, or lock/I/O failures.
pub fn set_chat_archived(
    config_dir: &Path,
    id: &str,
    archived: bool,
) -> Result<ChatThreadSummary, CoreError> {
    validate_chat_id(id)?;
    let _guard = StateLock::exclusive(config_dir)?;
    let path = chats_dir(config_dir).join(format!("{id}.json"));
    let meta = std::fs::symlink_metadata(&path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            CoreError::InvalidArgument(format!("chat `{id}` not found"))
        } else {
            CoreError::io(&path, e)
        }
    })?;
    if !meta.file_type().is_file() {
        return Err(CoreError::Safety(
            "Refusing to modify non-regular chat file.".to_owned(),
        ));
    }
    let raw = std::fs::read_to_string(&path).map_err(|e| CoreError::io(&path, e))?;
    let mut thread = serde_json::from_str::<ChatThread>(&raw).map_err(|e| CoreError::Json {
        path: path.clone(),
        source: e,
    })?;
    thread.archived = archived;
    thread.updated_ms = now_unix_ms();
    let bytes = serde_json::to_vec_pretty(&thread)
        .map_err(|e| CoreError::InvalidArgument(e.to_string()))?;
    lockfile::atomic_write_bytes(&path, &bytes, false)?;
    Ok(thread.summary())
}

/// Delete a saved chat thread by ID. Returns `true` if a file was removed.
///
/// # Errors
/// Rejects invalid IDs, symlinked files, or lock/I/O failures.
pub fn delete_chat(config_dir: &Path, id: &str) -> Result<bool, CoreError> {
    validate_chat_id(id)?;
    let _guard = StateLock::exclusive(config_dir)?;
    let path = chats_dir(config_dir).join(format!("{id}.json"));
    let meta = match std::fs::symlink_metadata(&path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(CoreError::io(&path, e)),
    };
    if !meta.file_type().is_file() {
        return Err(CoreError::Safety(
            "Refusing to delete non-regular chat file.".to_owned(),
        ));
    }
    std::fs::remove_file(&path).map_err(|e| CoreError::io(&path, e))?;
    Ok(true)
}

/// Delete all saved chat threads (optionally keeping archived chats).
///
/// Returns the number of chat files removed.
///
/// # Errors
/// Returns [`CoreError::Io`] or lock errors if `<config_dir>/chats` cannot be read or modified.
pub fn delete_all_chats(config_dir: &Path, include_archived: bool) -> Result<usize, CoreError> {
    let _guard = StateLock::exclusive(config_dir)?;
    let dir = chats_dir(config_dir);
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(CoreError::io(&dir, e)),
    };
    let mut removed = 0_usize;
    for entry in entries {
        let entry = entry.map_err(|e| CoreError::io(&dir, e))?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.file_type().is_file() {
            continue;
        }
        if !include_archived {
            let Ok(raw) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Ok(thread) = serde_json::from_str::<ChatThread>(&raw) else {
                continue;
            };
            if thread.archived {
                continue;
            }
        }
        std::fs::remove_file(&path).map_err(|e| CoreError::io(&path, e))?;
        removed += 1;
    }
    Ok(removed)
}

/// Approval / sandbox mode passed to the selected local CLI.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatPermissionMode {
    /// Automatic approval mode (`--mode auto` / `--permission-mode auto` / `--approve-for-me`).
    #[default]
    Auto,
    /// Auto-accept file edits while keeping stricter guards on commands.
    AcceptEdits,
    /// Read-only planning mode (`--mode plan` / `--permission-mode plan` / `-s read-only`).
    Plan,
    /// Skip all permission prompts and sandboxing (autonomous local execution).
    Bypass,
}

/// Default behavior when submitting a follow-up message while a turn is streaming.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatFollowUpMode {
    /// Queue the follow-up message and send it automatically when the current run finishes.
    #[default]
    Queue,
    /// Interrupt the current run immediately and continue with the follow-up message.
    Steer,
}

/// Persistent chat preferences stored in `<config_dir>/chat-prefs.json`.
///
/// Stored on disk (in addition to browser `IndexedDB`) so selections survive
/// browser refreshes, ephemeral port changes, server restarts, and LAN devices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatPrefs {
    /// Schema version (`1`).
    #[serde(default = "default_chat_prefs_schema")]
    pub schema_version: u32,
    /// Last selected provider.
    #[serde(default = "default_chat_provider")]
    pub provider: ChatProviderId,
    /// Saved model ID per provider.
    #[serde(default)]
    pub model_by_provider: BTreeMap<ChatProviderId, String>,
    /// Saved effort level per provider.
    #[serde(default)]
    pub effort_by_provider: BTreeMap<ChatProviderId, String>,
    /// Saved permission mode per provider.
    #[serde(default)]
    pub permission_by_provider: BTreeMap<ChatProviderId, ChatPermissionMode>,
    /// Default follow-up behavior (`queue` or `steer`) per provider while streaming.
    #[serde(default)]
    pub follow_up_by_provider: BTreeMap<ChatProviderId, ChatFollowUpMode>,
}

fn default_chat_prefs_schema() -> u32 {
    CHAT_PREFS_SCHEMA
}

fn default_chat_provider() -> ChatProviderId {
    ChatProviderId::Antigravity
}

impl Default for ChatPrefs {
    fn default() -> Self {
        Self {
            schema_version: CHAT_PREFS_SCHEMA,
            provider: default_chat_provider(),
            model_by_provider: BTreeMap::new(),
            effort_by_provider: BTreeMap::new(),
            permission_by_provider: BTreeMap::new(),
            follow_up_by_provider: BTreeMap::new(),
        }
    }
}

fn chat_prefs_path(config_dir: &Path) -> PathBuf {
    config_dir.join(CHAT_PREFS_FILENAME)
}

/// Load persisted chat preferences from `<config_dir>/chat-prefs.json`.
/// Never creates files on disk.
pub fn load_chat_prefs(config_dir: &Path) -> ChatPrefs {
    let path = chat_prefs_path(config_dir);
    let Ok(raw) = std::fs::read_to_string(path) else {
        return ChatPrefs::default();
    };
    serde_json::from_str::<ChatPrefs>(&raw).unwrap_or_default()
}

/// Validate and atomically save chat preferences to `<config_dir>/chat-prefs.json`.
///
/// # Errors
/// Rejects invalid model/effort values or lock/serialization/I/O failures.
pub fn save_chat_prefs(config_dir: &Path, prefs: &ChatPrefs) -> Result<ChatPrefs, CoreError> {
    let mut clean = ChatPrefs {
        schema_version: CHAT_PREFS_SCHEMA,
        provider: prefs.provider,
        model_by_provider: BTreeMap::new(),
        effort_by_provider: BTreeMap::new(),
        permission_by_provider: prefs.permission_by_provider.clone(),
        follow_up_by_provider: prefs.follow_up_by_provider.clone(),
    };
    for (prov, model) in &prefs.model_by_provider {
        let m = model.trim();
        if !m.is_empty() && m != "default" {
            validate_flag_value("model", m)?;
            clean.model_by_provider.insert(*prov, m.to_owned());
        }
    }
    for (prov, effort) in &prefs.effort_by_provider {
        let e = effort.trim();
        if !e.is_empty() && e != "default" {
            validate_flag_value("effort", e)?;
            clean.effort_by_provider.insert(*prov, e.to_owned());
        }
    }
    let _guard = StateLock::exclusive(config_dir)?;
    let bytes =
        serde_json::to_vec_pretty(&clean).map_err(|e| CoreError::InvalidArgument(e.to_string()))?;
    lockfile::atomic_write_bytes(&chat_prefs_path(config_dir), &bytes, false)?;
    Ok(clean)
}

/// Maximum number of images attached to one chat message.
pub const MAX_IMAGES_PER_TURN: usize = 8;
/// Maximum decoded byte size per attached image (10 MiB).
pub const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const CHAT_ATTACHMENTS_DIR: &str = "chat-attachments";

/// Base64-encoded image uploaded from the GUI (paste, file picker, or drag-and-drop).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatImageUpload {
    /// Display filename hint.
    #[serde(default)]
    pub name: String,
    /// Declared MIME type hint (format is verified strictly via magic bytes).
    #[serde(default)]
    pub mime: String,
    /// Raw base64 payload or `data:image/...;base64,...` URL.
    pub data_base64: String,
}

fn chat_attachments_dir(config_dir: &Path) -> PathBuf {
    config_dir.join(CHAT_ATTACHMENTS_DIR)
}

fn sniff_image_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

fn decode_base64_char(b: u8) -> Result<u8, CoreError> {
    match b {
        b'A'..=b'Z' => Ok(b - b'A'),
        b'a'..=b'z' => Ok(b - b'a' + 26),
        b'0'..=b'9' => Ok(b - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(CoreError::InvalidArgument(
            "invalid base64 character in image upload".to_owned(),
        )),
    }
}

fn decode_base64_strict(input: &str) -> Result<Vec<u8>, CoreError> {
    let raw = input.as_bytes();
    let mut clean = Vec::with_capacity(raw.len());
    for &b in raw {
        if !b.is_ascii_whitespace() {
            clean.push(b);
        }
    }
    if clean.is_empty() || !clean.len().is_multiple_of(4) {
        return Err(CoreError::InvalidArgument(
            "invalid base64 image payload length".to_owned(),
        ));
    }
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for chunk in clean.as_chunks::<4>().0 {
        let a = decode_base64_char(chunk[0])?;
        let b = decode_base64_char(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = decode_base64_char(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = decode_base64_char(chunk[3])?;
                out.push((c << 6) | d);
            }
        } else if chunk[3] != b'=' {
            return Err(CoreError::InvalidArgument(
                "invalid base64 padding in image upload".to_owned(),
            ));
        }
        if out.len() > MAX_IMAGE_BYTES {
            return Err(CoreError::InvalidArgument(
                "attached image exceeds 10 MiB limit".to_owned(),
            ));
        }
    }
    Ok(out)
}

/// Validate and persist uploaded browser images under `<config_dir>/chat-attachments/`.
///
/// # Errors
/// Rejects too many images, oversized images, invalid base64, non-image magic bytes, or I/O errors.
pub fn save_chat_images(
    config_dir: &Path,
    uploads: &[ChatImageUpload],
) -> Result<Vec<String>, CoreError> {
    if uploads.is_empty() {
        return Ok(Vec::new());
    }
    if uploads.len() > MAX_IMAGES_PER_TURN {
        return Err(CoreError::InvalidArgument(format!(
            "at most {MAX_IMAGES_PER_TURN} images may be attached per message"
        )));
    }
    let dir = chat_attachments_dir(config_dir);
    let ts = now_unix_ms();
    let mut paths = Vec::with_capacity(uploads.len());
    for (idx, upload) in uploads.iter().enumerate() {
        let payload = upload
            .data_base64
            .split_once(";base64,")
            .map_or(upload.data_base64.as_str(), |(_, rest)| rest);
        let bytes = decode_base64_strict(payload)?;
        let Some(ext) = sniff_image_ext(&bytes) else {
            return Err(CoreError::InvalidArgument(
                "unsupported image format (use PNG, JPEG, WebP, or GIF)".to_owned(),
            ));
        };
        let digest = sha2_hex_prefix(&bytes);
        let file = dir.join(format!("img-{ts}-{idx}-{digest}.{ext}"));
        lockfile::atomic_write_bytes(&file, &bytes, false)?;
        let canon = dunce::canonicalize(&file).unwrap_or(file);
        paths.push(canon.to_string_lossy().into_owned());
    }
    Ok(paths)
}

fn sha2_hex_prefix(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(bytes);
    hex::encode(&hash[..4])
}

/// Validate existing local image paths for MCP or server-staged chat turns.
///
/// # Errors
/// Rejects empty/relative paths, symlinks, non-regular files, oversized files, or non-image content.
pub fn validate_image_paths(paths: &[String]) -> Result<Vec<String>, CoreError> {
    if paths.len() > MAX_IMAGES_PER_TURN {
        return Err(CoreError::InvalidArgument(format!(
            "at most {MAX_IMAGES_PER_TURN} images may be attached per message"
        )));
    }
    let mut out = Vec::with_capacity(paths.len());
    for raw in paths {
        let trimmed = raw.trim();
        let p = Path::new(trimmed);
        if trimmed.is_empty() || !p.is_absolute() || trimmed.contains('\0') {
            return Err(CoreError::InvalidArgument(
                "image path must be a non-empty absolute path".to_owned(),
            ));
        }
        let meta = std::fs::symlink_metadata(p).map_err(|e| CoreError::io(p, e))?;
        if !meta.file_type().is_file() {
            return Err(CoreError::Safety(
                "Refusing to attach symlink or non-regular image file.".to_owned(),
            ));
        }
        if meta.len() > MAX_IMAGE_BYTES as u64 {
            return Err(CoreError::InvalidArgument(
                "attached image exceeds 10 MiB limit".to_owned(),
            ));
        }
        let mut header = [0_u8; 16];
        let mut f = std::fs::File::open(p).map_err(|e| CoreError::io(p, e))?;
        let n = std::io::Read::read(&mut f, &mut header).map_err(|e| CoreError::io(p, e))?;
        if sniff_image_ext(&header[..n]).is_none() {
            return Err(CoreError::InvalidArgument(
                "attached file is not a valid PNG, JPEG, WebP, or GIF image".to_owned(),
            ));
        }
        out.push(trimmed.to_owned());
    }
    Ok(out)
}

/// Maximum prompt size accepted per chat turn (256 KiB).
pub const MAX_PROMPT_BYTES: usize = 256 * 1024;
const MAX_FLAG_VAL_LEN: usize = 128;

/// Supported local agent CLI providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatProviderId {
    /// Google Antigravity CLI (`agy`).
    Antigravity,
    /// Anthropic Claude Code CLI (`claude`).
    Claude,
    /// OpenAI Codex / `ChatGPT` CLI (`codex`).
    Codex,
}

impl ChatProviderId {
    /// Canonical executable name searched on `PATH`.
    pub const fn binary_name(self) -> &'static str {
        match self {
            Self::Antigravity => "agy",
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }

    /// Human-friendly display name.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Antigravity => "Antigravity",
            Self::Claude => "Claude",
            Self::Codex => "ChatGPT / Codex",
        }
    }

    /// All supported providers in display order.
    pub const fn all() -> [Self; 3] {
        [Self::Antigravity, Self::Claude, Self::Codex]
    }
}

/// One selectable model entry for a provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatModelOption {
    /// Model identifier or base display name.
    pub id: String,
    /// Friendly label shown in the dropdown.
    pub label: String,
    /// Optional brief description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Reasoning effort levels supported by this model.
    #[serde(default)]
    pub efforts: Vec<String>,
    /// Preferred default effort level for this model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_effort: Option<String>,
    /// Maps lowercase effort level -> exact CLI model variant string (Antigravity).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variant_map: BTreeMap<String, String>,
}

/// Installed status, defaults, and model catalog for one CLI provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatProviderInfo {
    /// Provider identifier.
    pub id: ChatProviderId,
    /// Friendly display name.
    pub display_name: String,
    /// Whether the CLI binary was found on the host.
    pub available: bool,
    /// Resolved executable path when installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_path: Option<String>,
    /// Detected CLI version string, if readable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Currently configured or recommended default model ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,
    /// Currently configured or recommended default effort level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_effort: Option<String>,
    /// Baseline effort options available across models for this provider.
    #[serde(default)]
    pub efforts: Vec<String>,
    /// Selectable models discovered for this provider.
    #[serde(default)]
    pub models: Vec<ChatModelOption>,
}

/// Full report returned by `GET /api/chat/providers` and MCP `list_chat_providers`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatProvidersReport {
    /// One entry per supported provider.
    pub providers: Vec<ChatProviderInfo>,
}

/// Validated request to start or continue a chat turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatRequestSpec {
    /// Target provider CLI.
    pub provider: ChatProviderId,
    /// Optional model ID (`None` or `"default"` uses the CLI default).
    #[serde(default)]
    pub model: Option<String>,
    /// Optional effort level (`None` or `"default"` uses the CLI default).
    #[serde(default)]
    pub effort: Option<String>,
    /// User message prompt.
    pub prompt: String,
    /// Optional active project absolute directory used as `cwd`.
    #[serde(default)]
    pub project_path: Option<String>,
    /// Optional existing conversation/session/thread ID to resume.
    #[serde(default)]
    pub conversation_id: Option<String>,
    /// Approval / sandbox mode for this turn (defaults to `auto`).
    #[serde(default)]
    pub permission: ChatPermissionMode,
    /// Validated absolute local image file paths attached to this turn.
    #[serde(default)]
    pub image_paths: Vec<String>,
}

/// Normalized streaming event emitted to the web UI across all three CLIs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChatStreamEvent {
    /// Emitted once a run starts or the CLI reports its session/thread ID.
    Session {
        /// Server-assigned run identifier used for cancellation.
        run_id: String,
        /// Provider handling this run.
        provider: ChatProviderId,
        /// CLI conversation/session/thread ID for multi-turn resume.
        conversation_id: String,
    },
    /// Incremental assistant text chunk.
    TextDelta {
        /// Text fragment to append to the active assistant message.
        text: String,
    },
    /// Complete assistant message text (used when CLI emits full messages instead of deltas).
    Text {
        /// Full assistant message text.
        text: String,
    },
    /// Assistant reasoning / thinking snippet.
    Thinking {
        /// Reasoning text.
        text: String,
    },
    /// Tool invocation started.
    ToolCall {
        /// Tool call identifier.
        id: String,
        /// Tool name (e.g. `set_entry_source`, `Read`, `shell`).
        name: String,
        /// Short human-readable summary of arguments.
        summary: String,
    },
    /// Tool invocation finished.
    ToolResult {
        /// Tool call identifier.
        id: String,
        /// Tool name, when known.
        name: String,
        /// Whether the tool succeeded.
        ok: bool,
        /// Short human-readable output excerpt.
        summary: String,
    },
    /// Informational status message.
    Status {
        /// Status description.
        message: String,
    },
    /// Non-fatal or terminal error message.
    Error {
        /// Error description.
        message: String,
    },
    /// Terminal event signalling end of turn.
    Done {
        /// Final conversation/session/thread ID for follow-up turns.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        conversation_id: Option<String>,
        /// Whether the turn completed successfully.
        ok: bool,
        /// Total turn duration in milliseconds, when reported.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        duration_ms: Option<u64>,
        /// Reported USD cost, when reported.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cost_usd: Option<f64>,
    },
}

fn is_safe_flag_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric()
        || matches!(
            ch,
            '-' | '_' | '.' | '(' | ')' | ' ' | '[' | ']' | ':' | '+' | '/'
        )
}

/// Validate a model name, effort level, or conversation ID against flag injection.
///
/// # Errors
/// Returns [`CoreError::InvalidArgument`] when empty, too long, starts with `-`,
/// or contains disallowed characters.
pub fn validate_flag_value(kind: &str, value: &str) -> Result<(), CoreError> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_FLAG_VAL_LEN {
        return Err(CoreError::InvalidArgument(format!(
            "invalid {kind}: must be 1..={MAX_FLAG_VAL_LEN} characters"
        )));
    }
    if trimmed.starts_with('-') || !trimmed.chars().all(is_safe_flag_char) {
        return Err(CoreError::InvalidArgument(format!(
            "invalid {kind} `{trimmed}`"
        )));
    }
    Ok(())
}

/// Validate an incoming chat request before spawning any CLI process.
///
/// # Errors
/// Returns [`CoreError::InvalidArgument`] if the prompt is empty/oversized or
/// any optional flag parameter is unsafe.
pub fn validate_request(spec: &ChatRequestSpec) -> Result<(), CoreError> {
    let prompt = spec.prompt.trim();
    if prompt.is_empty() && spec.image_paths.is_empty() {
        return Err(CoreError::InvalidArgument(
            "prompt must not be empty".to_owned(),
        ));
    }
    if spec.prompt.len() > MAX_PROMPT_BYTES {
        return Err(CoreError::InvalidArgument(
            "prompt exceeds maximum length (256 KiB)".to_owned(),
        ));
    }
    if !spec.image_paths.is_empty() {
        validate_image_paths(&spec.image_paths)?;
    }
    if let Some(m) = spec.model.as_deref().map(str::trim)
        && !m.is_empty()
        && m != "default"
    {
        validate_flag_value("model", m)?;
    }
    if let Some(e) = spec.effort.as_deref().map(str::trim)
        && !e.is_empty()
        && e != "default"
    {
        validate_flag_value("effort", e)?;
    }
    if let Some(cid) = spec.conversation_id.as_deref().map(str::trim)
        && !cid.is_empty()
    {
        validate_flag_value("conversation_id", cid)?;
    }
    Ok(())
}

/// Find the executable for a provider CLI across `PATH` and common user bin dirs.
pub fn find_binary(provider: ChatProviderId) -> Option<PathBuf> {
    let name = provider.binary_name();
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    if let Some(home) = cissos_platform::home_dir() {
        dirs.push(home.join(".local/bin"));
        dirs.push(home.join(".cargo/bin"));
        dirs.push(home.join(".npm-global/bin"));
    }
    dirs.push(PathBuf::from("/opt/homebrew/bin"));
    dirs.push(PathBuf::from("/usr/local/bin"));

    for dir in dirs {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
        #[cfg(windows)]
        {
            for ext in ["exe", "cmd", "bat"] {
                let win_cand = dir.join(format!("{name}.{ext}"));
                if win_cand.is_file() {
                    return Some(win_cand);
                }
            }
        }
    }
    None
}

fn read_cli_version(bin: &Path) -> Option<String> {
    let out = Command::new(bin).arg("--version").output().ok()?;
    let text = if out.stdout.is_empty() {
        String::from_utf8_lossy(&out.stderr).into_owned()
    } else {
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(|l| l.chars().take(80).collect())
}

/// Parse Antigravity's `Available models:` listing into grouped base models with effort variants.
pub fn parse_agy_model_lines(raw: &str) -> Vec<ChatModelOption> {
    let mut in_list = false;
    let mut groups: Vec<(String, Vec<(String, String)>)> = Vec::new();
    let mut index_by_base: BTreeMap<String, usize> = BTreeMap::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("Available models:") {
            in_list = true;
            continue;
        }
        if !in_list || trimmed.is_empty() {
            continue;
        }
        let (base, effort_opt) = split_trailing_effort(trimmed);
        let idx = if let Some(&existing) = index_by_base.get(&base) {
            existing
        } else {
            let next = groups.len();
            index_by_base.insert(base.clone(), next);
            groups.push((base.clone(), Vec::new()));
            next
        };
        if let Some(group) = groups.get_mut(idx) {
            let effort_key = effort_opt.unwrap_or_default();
            group.1.push((effort_key, trimmed.to_owned()));
        }
    }

    let order = ["none", "low", "medium", "high", "xhigh", "max"];
    groups
        .into_iter()
        .map(|(base, variants)| {
            let mut variant_map = BTreeMap::new();
            let mut effort_set = BTreeSet::new();
            for (eff, full) in variants {
                if !eff.is_empty() {
                    effort_set.insert(eff.clone());
                    variant_map.insert(eff, full);
                }
            }
            let mut efforts: Vec<String> = order
                .iter()
                .filter(|e| effort_set.contains(**e))
                .map(|e| (*e).to_owned())
                .collect();
            for e in effort_set {
                if !efforts.contains(&e) {
                    efforts.push(e);
                }
            }
            let default_effort = if efforts.iter().any(|e| e == "high") {
                Some("high".to_owned())
            } else if efforts.iter().any(|e| e == "medium") {
                Some("medium".to_owned())
            } else {
                efforts.first().cloned()
            };
            ChatModelOption {
                id: base.clone(),
                label: base,
                description: None,
                efforts,
                default_effort,
                variant_map,
            }
        })
        .collect()
}

fn split_trailing_effort(name: &str) -> (String, Option<String>) {
    let known = ["low", "medium", "high", "xhigh", "max", "none"];
    if let Some(open) = name.rfind(" (")
        && let Some(inner) = name.get(open + 2..name.len().saturating_sub(1))
        && name.ends_with(')')
    {
        let lower = inner.trim().to_ascii_lowercase();
        if known.contains(&lower.as_str()) {
            let base = name.get(..open).unwrap_or(name).trim().to_owned();
            return (base, Some(lower));
        }
    }
    (name.to_owned(), None)
}

/// Parse `~/.codex/models_cache.json` into selectable Codex model options.
pub fn parse_codex_models_json(raw: &str) -> Vec<ChatModelOption> {
    let Ok(val) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let Some(models) = val.get("models").and_then(Value::as_array) else {
        return Vec::new();
    };
    models
        .iter()
        .filter_map(|m| {
            let slug = m.get("slug")?.as_str()?.trim();
            if slug.is_empty() {
                return None;
            }
            let label = m
                .get("display_name")
                .and_then(Value::as_str)
                .unwrap_or(slug)
                .trim()
                .to_owned();
            let description = m
                .get("description")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty());
            let efforts: Vec<String> = m
                .get("supported_reasoning_levels")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|l| l.get("effort").and_then(Value::as_str).map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let default_effort = m
                .get("default_reasoning_level")
                .and_then(Value::as_str)
                .map(str::to_owned);
            Some(ChatModelOption {
                id: slug.to_owned(),
                label,
                description,
                efforts,
                default_effort,
                variant_map: BTreeMap::new(),
            })
        })
        .collect()
}

fn read_toml_string_key(content: &str, key: &str) -> Option<String> {
    let parsed = content.parse::<toml::Table>().ok()?;
    parsed.get(key)?.as_str().map(str::to_owned)
}

fn discover_agy_models(bin: &Path) -> Vec<ChatModelOption> {
    let Ok(out) = Command::new(bin)
        .args(["--model", "__cissos_list__", "-p=x"])
        .output()
    else {
        return Vec::new();
    };
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    parse_agy_model_lines(&combined)
}

fn default_claude_models(configured_default: Option<&str>) -> Vec<ChatModelOption> {
    let standard_efforts = vec![
        "low".to_owned(),
        "medium".to_owned(),
        "high".to_owned(),
        "xhigh".to_owned(),
        "max".to_owned(),
    ];
    let mut models = Vec::new();
    let mut seen = BTreeSet::new();

    if let Some(cfg) = configured_default.map(str::trim).filter(|s| !s.is_empty()) {
        seen.insert(cfg.to_owned());
        models.push(ChatModelOption {
            id: cfg.to_owned(),
            label: format!("{cfg} (default)"),
            description: Some("Configured in Claude settings".to_owned()),
            efforts: standard_efforts.clone(),
            default_effort: Some("high".to_owned()),
            variant_map: BTreeMap::new(),
        });
    }

    for (id, label, desc) in [
        ("opus", "Opus 5.5", "Most capable Claude model"),
        ("fable[1m]", "Fable 5.2", "Extended 1M context reasoning"),
        ("sonnet", "Sonnet 5.5", "Balanced speed and reasoning"),
        ("haiku", "Haiku 5.5", "Fastest lightweight Claude model"),
    ] {
        if seen.insert(id.to_owned()) {
            models.push(ChatModelOption {
                id: id.to_owned(),
                label: label.to_owned(),
                description: Some(desc.to_owned()),
                efforts: standard_efforts.clone(),
                default_effort: Some("medium".to_owned()),
                variant_map: BTreeMap::new(),
            });
        }
    }
    models
}

/// Discover installed agent CLIs, versions, defaults, and available models/efforts.
pub fn discover_providers(home: &Path) -> ChatProvidersReport {
    let mut providers = Vec::with_capacity(3);
    for id in ChatProviderId::all() {
        let bin = find_binary(id);
        let version = bin.as_deref().and_then(read_cli_version);
        let (models, default_model, default_effort, efforts) = match id {
            ChatProviderId::Antigravity => {
                let models = bin.as_deref().map(discover_agy_models).unwrap_or_default();
                let default_model = models.first().map(|m| m.id.clone());
                let default_effort = models
                    .first()
                    .and_then(|m| m.default_effort.clone())
                    .or_else(|| Some("high".to_owned()));
                let efforts = vec![
                    "low".to_owned(),
                    "medium".to_owned(),
                    "high".to_owned(),
                    "xhigh".to_owned(),
                ];
                (models, default_model, default_effort, efforts)
            }
            ChatProviderId::Claude => {
                let settings_model = std::fs::read_to_string(home.join(".claude/settings.json"))
                    .ok()
                    .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                    .and_then(|v| v.get("model")?.as_str().map(str::to_owned));
                let models = default_claude_models(settings_model.as_deref());
                let default_model = models.first().map(|m| m.id.clone());
                let default_effort = Some("high".to_owned());
                let efforts = vec![
                    "low".to_owned(),
                    "medium".to_owned(),
                    "high".to_owned(),
                    "xhigh".to_owned(),
                    "max".to_owned(),
                ];
                (models, default_model, default_effort, efforts)
            }
            ChatProviderId::Codex => {
                let cfg_raw = std::fs::read_to_string(home.join(".codex/config.toml")).ok();
                let cfg_model = cfg_raw
                    .as_deref()
                    .and_then(|c| read_toml_string_key(c, "model"));
                let cfg_effort = cfg_raw
                    .as_deref()
                    .and_then(|c| read_toml_string_key(c, "model_reasoning_effort"));
                let models = std::fs::read_to_string(home.join(".codex/models_cache.json"))
                    .ok()
                    .map(|raw| parse_codex_models_json(&raw))
                    .unwrap_or_default();
                let default_model = cfg_model.or_else(|| models.first().map(|m| m.id.clone()));
                let default_effort = cfg_effort
                    .or_else(|| {
                        models
                            .iter()
                            .find(|m| default_model.as_deref() == Some(m.id.as_str()))
                            .and_then(|m| m.default_effort.clone())
                    })
                    .or_else(|| Some("medium".to_owned()));
                let efforts = vec![
                    "low".to_owned(),
                    "medium".to_owned(),
                    "high".to_owned(),
                    "xhigh".to_owned(),
                    "max".to_owned(),
                ];
                (models, default_model, default_effort, efforts)
            }
        };

        providers.push(ChatProviderInfo {
            id,
            display_name: id.display_name().to_owned(),
            available: bin.is_some(),
            binary_path: bin.as_deref().map(fsio::path_string),
            version,
            default_model,
            default_effort,
            efforts,
            models,
        });
    }
    ChatProvidersReport { providers }
}

/// Build the exact safe `argv` list for invoking the selected CLI provider.
///
/// # Errors
/// Returns [`CoreError::InvalidArgument`] if any request field fails validation.
#[allow(clippy::too_many_lines)]
pub fn build_command_args(
    spec: &ChatRequestSpec,
    provider_models: &[ChatModelOption],
) -> Result<Vec<String>, CoreError> {
    validate_request(spec)?;
    let model = spec
        .model
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "default");
    let effort = spec
        .effort
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "default");
    let conv_id = spec
        .conversation_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let base_prompt = if spec.prompt.trim().is_empty() && !spec.image_paths.is_empty() {
        "Inspect the attached image(s)."
    } else {
        spec.prompt.trim()
    };
    let with_images = if !spec.image_paths.is_empty() && spec.provider != ChatProviderId::Codex {
        format!(
            "{base_prompt}\n\n[Attached image(s): {}]",
            spec.image_paths.join(", ")
        )
    } else {
        base_prompt.to_owned()
    };
    let effective_prompt = if conv_id.is_none() {
        if let Some(proj) = spec.project_path.as_deref().filter(|s| !s.is_empty()) {
            format!(
                "[Cissos active project: {proj}. Use the `cissos` MCP tools when inspecting or changing Cissos context, sources, sync, or backups.]\n\n{with_images}"
            )
        } else {
            with_images
        }
    } else {
        with_images
    };

    let mut args = Vec::new();
    match spec.provider {
        ChatProviderId::Antigravity => {
            args.push("--output-format".to_owned());
            args.push("stream-json".to_owned());
            match spec.permission {
                ChatPermissionMode::Auto => {
                    args.push("--mode".to_owned());
                    args.push("auto".to_owned());
                }
                ChatPermissionMode::AcceptEdits => {
                    args.push("--mode".to_owned());
                    args.push("accept-edits".to_owned());
                }
                ChatPermissionMode::Plan => {
                    args.push("--mode".to_owned());
                    args.push("plan".to_owned());
                }
                ChatPermissionMode::Bypass => {
                    args.push("--dangerously-skip-permissions".to_owned());
                }
            }
            if let Some(m) = model {
                // Resolve base model + effort to the exact Antigravity variant label when present.
                let matched_opt = provider_models.iter().find(|opt| opt.id == m);
                if let Some(eff) = effort
                    && let Some(exact) =
                        matched_opt.and_then(|opt| opt.variant_map.get(&eff.to_ascii_lowercase()))
                {
                    args.push("--model".to_owned());
                    args.push(exact.clone());
                } else if let Some(opt) = matched_opt
                    && !opt.variant_map.is_empty()
                    && let Some(def_eff) = opt.default_effort.as_deref()
                    && let Some(exact) = opt.variant_map.get(def_eff)
                {
                    args.push("--model".to_owned());
                    args.push(exact.clone());
                } else {
                    args.push("--model".to_owned());
                    args.push(m.to_owned());
                    if let Some(eff) = effort {
                        args.push("--effort".to_owned());
                        args.push(eff.to_owned());
                    }
                }
            } else if let Some(eff) = effort {
                args.push("--effort".to_owned());
                args.push(eff.to_owned());
            }
            if let Some(cid) = conv_id {
                args.push("--conversation".to_owned());
                args.push(cid.to_owned());
            }
            // Attach prompt directly to `-p=` so leading dashes/flags inside prompts never confuse the parser.
            args.push(format!("-p={effective_prompt}"));
        }
        ChatProviderId::Claude => {
            args.push("-p".to_owned());
            args.push("--output-format".to_owned());
            args.push("stream-json".to_owned());
            args.push("--verbose".to_owned());
            args.push("--include-partial-messages".to_owned());
            match spec.permission {
                ChatPermissionMode::Auto => {
                    args.push("--permission-mode".to_owned());
                    args.push("auto".to_owned());
                }
                ChatPermissionMode::AcceptEdits => {
                    args.push("--permission-mode".to_owned());
                    args.push("acceptEdits".to_owned());
                }
                ChatPermissionMode::Plan => {
                    args.push("--permission-mode".to_owned());
                    args.push("plan".to_owned());
                }
                ChatPermissionMode::Bypass => {
                    args.push("--dangerously-skip-permissions".to_owned());
                }
            }
            if let Some(m) = model {
                args.push("--model".to_owned());
                args.push(m.to_owned());
            }
            if let Some(eff) = effort {
                args.push("--effort".to_owned());
                args.push(eff.to_owned());
            }
            if let Some(cid) = conv_id {
                args.push("--resume".to_owned());
                args.push(cid.to_owned());
            }
            let mut seen_dirs = std::collections::BTreeSet::new();
            for img in &spec.image_paths {
                if let Some(parent) = Path::new(img).parent() {
                    let s = parent.to_string_lossy().into_owned();
                    if seen_dirs.insert(s.clone()) {
                        args.push("--add-dir".to_owned());
                        args.push(s);
                    }
                }
            }
            args.push("--".to_owned());
            args.push(effective_prompt);
        }
        ChatProviderId::Codex => {
            args.push("exec".to_owned());
            if let Some(cid) = conv_id {
                args.push("resume".to_owned());
                args.push("--json".to_owned());
                args.push("--skip-git-repo-check".to_owned());
                if spec.permission == ChatPermissionMode::Bypass {
                    args.push("--dangerously-bypass-approvals-and-sandbox".to_owned());
                }
                if let Some(m) = model {
                    args.push("-m".to_owned());
                    args.push(m.to_owned());
                }
                if let Some(eff) = effort {
                    args.push("-c".to_owned());
                    args.push(format!("model_reasoning_effort={eff}"));
                }
                for img in &spec.image_paths {
                    args.push("-i".to_owned());
                    args.push(img.clone());
                }
                args.push(cid.to_owned());
                args.push(effective_prompt);
            } else {
                args.push("--json".to_owned());
                args.push("--skip-git-repo-check".to_owned());
                match spec.permission {
                    ChatPermissionMode::Auto => args.push("--approve-for-me".to_owned()),
                    ChatPermissionMode::AcceptEdits => {
                        args.push("-s".to_owned());
                        args.push("workspace-write".to_owned());
                    }
                    ChatPermissionMode::Plan => {
                        args.push("-s".to_owned());
                        args.push("read-only".to_owned());
                    }
                    ChatPermissionMode::Bypass => {
                        args.push("--dangerously-bypass-approvals-and-sandbox".to_owned());
                    }
                }
                if let Some(proj) = spec.project_path.as_deref().filter(|s| !s.is_empty()) {
                    args.push("-C".to_owned());
                    args.push(proj.to_owned());
                }
                if let Some(m) = model {
                    args.push("-m".to_owned());
                    args.push(m.to_owned());
                }
                if let Some(eff) = effort {
                    args.push("-c".to_owned());
                    args.push(format!("model_reasoning_effort={eff}"));
                }
                for img in &spec.image_paths {
                    args.push("-i".to_owned());
                    args.push(img.clone());
                }
                args.push("--".to_owned());
                args.push(effective_prompt);
            }
        }
    }
    Ok(args)
}

fn compact_summary(v: &Value) -> String {
    let raw = match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => serde_json::to_string(other).unwrap_or_default(),
    };
    let single = raw.replace(['\r', '\n'], " ");
    single.trim().chars().take(160).collect()
}

/// Parse one NDJSON stdout line from `agy --output-format stream-json`.
pub fn parse_agy_event_line(run_id: &str, line: &str) -> Vec<ChatStreamEvent> {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    match v.get("event").and_then(Value::as_str) {
        Some("init") => {
            if let Some(cid) = v.get("conversation_id").and_then(Value::as_str) {
                out.push(ChatStreamEvent::Session {
                    run_id: run_id.to_owned(),
                    provider: ChatProviderId::Antigravity,
                    conversation_id: cid.to_owned(),
                });
            }
        }
        Some("step_update") => {
            if let Some(step) = v.get("step_update") {
                let step_type = step.get("step_type").and_then(Value::as_str).unwrap_or("");
                let state = step.get("state").and_then(Value::as_str).unwrap_or("");
                let idx = step
                    .get("step_index")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    .to_string();
                if step_type == "agent_response" {
                    if let Some(delta) = step.get("text_delta").and_then(Value::as_str)
                        && !delta.is_empty()
                    {
                        out.push(ChatStreamEvent::TextDelta {
                            text: delta.to_owned(),
                        });
                    }
                } else if step_type.contains("thinking") || step_type.contains("thought") {
                    if let Some(delta) = step.get("text_delta").and_then(Value::as_str)
                        && !delta.is_empty()
                    {
                        out.push(ChatStreamEvent::Thinking {
                            text: delta.to_owned(),
                        });
                    }
                } else if step_type != "user_input" && !step_type.is_empty() {
                    let name = step
                        .get("tool_name")
                        .or_else(|| step.get("name"))
                        .and_then(Value::as_str)
                        .unwrap_or(step_type)
                        .to_owned();
                    let summary = step
                        .get("summary")
                        .or_else(|| step.get("tool_summary"))
                        .or_else(|| step.get("input"))
                        .map(compact_summary)
                        .unwrap_or_default();
                    if state == "ACTIVE" || state == "PENDING" {
                        out.push(ChatStreamEvent::ToolCall {
                            id: idx,
                            name,
                            summary,
                        });
                    } else if state == "DONE" || state == "FAILED" || state == "ERROR" {
                        out.push(ChatStreamEvent::ToolResult {
                            id: idx,
                            name,
                            ok: state == "DONE",
                            summary,
                        });
                    }
                }
            }
        }
        Some("result") => {
            if let Some(res) = v.get("result") {
                let cid = res
                    .get("conversation_id")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let status = res.get("status").and_then(Value::as_str).unwrap_or("");
                let ok = status.eq_ignore_ascii_case("SUCCESS") || status.is_empty();
                let duration_ms = res
                    .get("duration_seconds")
                    .and_then(Value::as_f64)
                    .filter(|d| d.is_finite() && *d >= 0.0)
                    .map(|d| {
                        let ms = d * 1000.0;
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        {
                            ms.round() as u64
                        }
                    });
                out.push(ChatStreamEvent::Done {
                    conversation_id: cid,
                    ok,
                    duration_ms,
                    cost_usd: None,
                });
            }
        }
        _ => {}
    }
    out
}

/// Parse one NDJSON stdout line from `claude -p --output-format stream-json --verbose --include-partial-messages`.
#[allow(clippy::too_many_lines)]
pub fn parse_claude_event_line(
    run_id: &str,
    line: &str,
    saw_delta: &mut bool,
) -> Vec<ChatStreamEvent> {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    match v.get("type").and_then(Value::as_str) {
        Some("system") => {
            if v.get("subtype").and_then(Value::as_str) == Some("init")
                && let Some(sid) = v.get("session_id").and_then(Value::as_str)
            {
                out.push(ChatStreamEvent::Session {
                    run_id: run_id.to_owned(),
                    provider: ChatProviderId::Claude,
                    conversation_id: sid.to_owned(),
                });
            }
        }
        Some("stream_event") => {
            if let Some(ev) = v.get("event")
                && ev.get("type").and_then(Value::as_str) == Some("content_block_delta")
                && let Some(delta) = ev.get("delta")
            {
                match delta.get("type").and_then(Value::as_str) {
                    Some("text_delta") => {
                        if let Some(t) = delta.get("text").and_then(Value::as_str)
                            && !t.is_empty()
                        {
                            *saw_delta = true;
                            out.push(ChatStreamEvent::TextDelta { text: t.to_owned() });
                        }
                    }
                    Some("thinking_delta") => {
                        if let Some(t) = delta.get("thinking").and_then(Value::as_str)
                            && !t.is_empty()
                        {
                            out.push(ChatStreamEvent::Thinking { text: t.to_owned() });
                        }
                    }
                    _ => {}
                }
            }
        }
        Some("assistant") => {
            if let Some(blocks) = v
                .get("message")
                .and_then(|m| m.get("content"))
                .and_then(Value::as_array)
            {
                for b in blocks {
                    match b.get("type").and_then(Value::as_str) {
                        Some("tool_use") => {
                            let id = b
                                .get("id")
                                .and_then(Value::as_str)
                                .unwrap_or("tool")
                                .to_owned();
                            let name = b
                                .get("name")
                                .and_then(Value::as_str)
                                .unwrap_or("tool")
                                .to_owned();
                            let summary = b.get("input").map(compact_summary).unwrap_or_default();
                            out.push(ChatStreamEvent::ToolCall { id, name, summary });
                        }
                        Some("thinking") => {
                            if let Some(t) = b.get("thinking").and_then(Value::as_str)
                                && !t.is_empty()
                            {
                                out.push(ChatStreamEvent::Thinking { text: t.to_owned() });
                            }
                        }
                        Some("text") if !*saw_delta => {
                            if let Some(t) = b.get("text").and_then(Value::as_str)
                                && !t.is_empty()
                            {
                                out.push(ChatStreamEvent::Text { text: t.to_owned() });
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        Some("user") => {
            if let Some(blocks) = v
                .get("message")
                .and_then(|m| m.get("content"))
                .and_then(Value::as_array)
            {
                for b in blocks {
                    if b.get("type").and_then(Value::as_str) == Some("tool_result") {
                        let id = b
                            .get("tool_use_id")
                            .and_then(Value::as_str)
                            .unwrap_or("tool")
                            .to_owned();
                        let ok = !b.get("is_error").and_then(Value::as_bool).unwrap_or(false);
                        let summary = b.get("content").map(compact_summary).unwrap_or_default();
                        out.push(ChatStreamEvent::ToolResult {
                            id,
                            name: String::new(),
                            ok,
                            summary,
                        });
                    }
                }
            }
        }
        Some("result") => {
            let cid = v
                .get("session_id")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let is_error = v.get("is_error").and_then(Value::as_bool).unwrap_or(false);
            let duration_ms = v.get("duration_ms").and_then(Value::as_u64);
            let cost_usd = v.get("total_cost_usd").and_then(Value::as_f64);
            if is_error
                && let Some(msg) = v.get("result").and_then(Value::as_str)
                && !msg.is_empty()
            {
                out.push(ChatStreamEvent::Error {
                    message: msg.to_owned(),
                });
            }
            out.push(ChatStreamEvent::Done {
                conversation_id: cid,
                ok: !is_error,
                duration_ms,
                cost_usd,
            });
        }
        _ => {}
    }
    out
}

/// Parse one NDJSON stdout line from `codex exec --json`.
#[allow(clippy::too_many_lines)]
pub fn parse_codex_event_line(run_id: &str, line: &str) -> Vec<ChatStreamEvent> {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    match v.get("type").and_then(Value::as_str) {
        Some("thread.started") => {
            if let Some(tid) = v.get("thread_id").and_then(Value::as_str) {
                out.push(ChatStreamEvent::Session {
                    run_id: run_id.to_owned(),
                    provider: ChatProviderId::Codex,
                    conversation_id: tid.to_owned(),
                });
            }
        }
        Some("item.started") => {
            if let Some(item) = v.get("item") {
                let itype = item.get("type").and_then(Value::as_str).unwrap_or("");
                let id = item
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("item")
                    .to_owned();
                if matches!(itype, "mcp_tool_call" | "command_execution" | "file_change") {
                    let name = item
                        .get("tool")
                        .or_else(|| item.get("name"))
                        .and_then(Value::as_str)
                        .unwrap_or(itype)
                        .to_owned();
                    let summary = item
                        .get("command")
                        .or_else(|| item.get("arguments"))
                        .map(compact_summary)
                        .unwrap_or_default();
                    out.push(ChatStreamEvent::ToolCall { id, name, summary });
                }
            }
        }
        Some("item.completed") => {
            if let Some(item) = v.get("item") {
                let itype = item.get("type").and_then(Value::as_str).unwrap_or("");
                let id = item
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("item")
                    .to_owned();
                match itype {
                    "agent_message" => {
                        if let Some(text) = item.get("text").and_then(Value::as_str)
                            && !text.is_empty()
                        {
                            out.push(ChatStreamEvent::Text {
                                text: text.to_owned(),
                            });
                        }
                    }
                    "reasoning" => {
                        if let Some(text) = item.get("text").and_then(Value::as_str)
                            && !text.is_empty()
                        {
                            out.push(ChatStreamEvent::Thinking {
                                text: text.to_owned(),
                            });
                        }
                    }
                    "mcp_tool_call" | "command_execution" | "file_change" => {
                        let name = item
                            .get("tool")
                            .or_else(|| item.get("name"))
                            .and_then(Value::as_str)
                            .unwrap_or(itype)
                            .to_owned();
                        let status = item
                            .get("status")
                            .and_then(Value::as_str)
                            .unwrap_or("completed");
                        let ok = status != "failed" && item.get("error").is_none();
                        let summary = item
                            .get("error")
                            .or_else(|| item.get("aggregated_output"))
                            .or_else(|| item.get("result"))
                            .map(compact_summary)
                            .unwrap_or_default();
                        out.push(ChatStreamEvent::ToolResult {
                            id,
                            name,
                            ok,
                            summary,
                        });
                    }
                    "error" => {
                        let sev = item.get("severity").and_then(Value::as_str).unwrap_or("");
                        if sev != "warning"
                            && let Some(msg) = item.get("message").and_then(Value::as_str)
                        {
                            out.push(ChatStreamEvent::Error {
                                message: msg.to_owned(),
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
        Some("turn.completed") => {
            out.push(ChatStreamEvent::Done {
                conversation_id: None,
                ok: true,
                duration_ms: None,
                cost_usd: None,
            });
        }
        Some("turn.failed" | "error") => {
            let msg = v
                .get("error")
                .and_then(|e| e.get("message").or(Some(e)))
                .or_else(|| v.get("message"))
                .map_or_else(|| "Codex turn failed".to_owned(), compact_summary);
            out.push(ChatStreamEvent::Error { message: msg });
            out.push(ChatStreamEvent::Done {
                conversation_id: None,
                ok: false,
                duration_ms: None,
                cost_usd: None,
            });
        }
        _ => {}
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_agy_models_and_resolves_variant_args() {
        let raw = "error: invalid\nAvailable models:\n  Gemini Neon (High)\n  Gemini Neon (Low)\n  Orchestrator (Neon)\n";
        let models = parse_agy_model_lines(raw);
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].id, "Gemini Neon");
        assert_eq!(models[0].efforts, vec!["low", "high"]);
        assert_eq!(models[1].id, "Orchestrator (Neon)");
        assert_eq!(models[1].efforts, Vec::<String>::new());

        let args = build_command_args(
            &ChatRequestSpec {
                provider: ChatProviderId::Antigravity,
                model: Some("Gemini Neon".to_owned()),
                effort: Some("low".to_owned()),
                prompt: "--not-a-flag hello".to_owned(),
                project_path: None,
                conversation_id: Some("conv-123".to_owned()),
                permission: ChatPermissionMode::Bypass,
                image_paths: Vec::new(),
            },
            &models,
        )
        .unwrap();
        assert!(args.contains(&"Gemini Neon (Low)".to_owned()));
        assert!(args.contains(&"--dangerously-skip-permissions".to_owned()));
        assert!(args.contains(&"--conversation".to_owned()));
        assert_eq!(args.last().unwrap(), "-p=--not-a-flag hello");
    }

    #[test]
    fn parses_codex_models_and_builds_safe_args() {
        let raw = r#"{"models":[{"slug":"gpt-6.3-astra","display_name":"GPT-6.3-Astra","default_reasoning_level":"medium","supported_reasoning_levels":[{"effort":"low"},{"effort":"high"}]}]}"#;
        let models = parse_codex_models_json(raw);
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "gpt-6.3-astra");
        assert_eq!(models[0].efforts, vec!["low", "high"]);

        let args = build_command_args(
            &ChatRequestSpec {
                provider: ChatProviderId::Codex,
                model: Some("gpt-6.3-astra".to_owned()),
                effort: Some("high".to_owned()),
                prompt: "list backups".to_owned(),
                project_path: Some("/tmp/proj".to_owned()),
                conversation_id: None,
                permission: ChatPermissionMode::Plan,
                image_paths: Vec::new(),
            },
            &models,
        )
        .unwrap();
        assert_eq!(args[0], "exec");
        assert!(args.contains(&"model_reasoning_effort=high".to_owned()));
        assert!(args.contains(&"-s".to_owned()));
        assert!(args.contains(&"read-only".to_owned()));
        assert!(args.contains(&"-C".to_owned()));
    }

    #[test]
    fn rejects_flag_injection_in_model_effort_and_conversation_id() {
        assert!(validate_flag_value("model", "").is_err());
        for bad in ["--evil", "bad;cmd", "a\nb"] {
            assert!(
                validate_request(&ChatRequestSpec {
                    provider: ChatProviderId::Claude,
                    model: Some(bad.to_owned()),
                    effort: None,
                    prompt: "hi".to_owned(),
                    project_path: None,
                    conversation_id: None,
                    permission: ChatPermissionMode::Auto,
                    image_paths: Vec::new(),
                })
                .is_err()
            );
        }
    }

    #[test]
    fn saves_and_attaches_images_safely() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("cissos");
        // Reject non-image bytes.
        let bad = save_chat_images(
            &cfg,
            &[ChatImageUpload {
                name: "evil.png".to_owned(),
                mime: "image/png".to_owned(),
                data_base64: "ZWNobyBoaQ==".to_owned(),
            }],
        );
        assert!(bad.is_err());

        // 1x1 PNG magic bytes payload.
        let png_b64 = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";
        let saved = save_chat_images(
            &cfg,
            &[ChatImageUpload {
                name: "shot.png".to_owned(),
                mime: "image/png".to_owned(),
                data_base64: png_b64.to_owned(),
            }],
        )
        .unwrap();
        assert_eq!(saved.len(), 1);
        assert!(
            std::path::Path::new(&saved[0])
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        );

        let codex_args = build_command_args(
            &ChatRequestSpec {
                provider: ChatProviderId::Codex,
                model: None,
                effort: None,
                prompt: String::new(),
                project_path: None,
                conversation_id: None,
                permission: ChatPermissionMode::Auto,
                image_paths: saved.clone(),
            },
            &[],
        )
        .unwrap();
        assert!(codex_args.contains(&"-i".to_owned()));
        assert!(codex_args.contains(&saved[0]));

        let claude_args = build_command_args(
            &ChatRequestSpec {
                provider: ChatProviderId::Claude,
                model: None,
                effort: None,
                prompt: "What is wrong here?".to_owned(),
                project_path: None,
                conversation_id: None,
                permission: ChatPermissionMode::Auto,
                image_paths: saved.clone(),
            },
            &[],
        )
        .unwrap();
        assert!(claude_args.contains(&"--add-dir".to_owned()));
        assert!(claude_args.last().unwrap().contains(&saved[0]));
    }

    #[test]
    fn saves_and_loads_chat_prefs_round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("cissos");
        let mut prefs = ChatPrefs {
            provider: ChatProviderId::Claude,
            ..ChatPrefs::default()
        };
        prefs
            .model_by_provider
            .insert(ChatProviderId::Claude, "opus".to_owned());
        prefs
            .effort_by_provider
            .insert(ChatProviderId::Claude, "xhigh".to_owned());
        prefs
            .permission_by_provider
            .insert(ChatProviderId::Claude, ChatPermissionMode::Bypass);
        prefs
            .follow_up_by_provider
            .insert(ChatProviderId::Codex, ChatFollowUpMode::Steer);

        let saved = save_chat_prefs(&cfg, &prefs).unwrap();
        assert_eq!(saved.provider, ChatProviderId::Claude);
        let loaded = load_chat_prefs(&cfg);
        assert_eq!(loaded, saved);
    }

    #[test]
    fn lists_archives_and_deletes_chat_threads_safely() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("cissos");
        let thread = ChatThread {
            id: "chat-001".to_owned(),
            title: "Tag unknown sources".to_owned(),
            provider: ChatProviderId::Antigravity,
            model: Some("Gemini Neon".to_owned()),
            effort: Some("high".to_owned()),
            permission: ChatPermissionMode::Auto,
            project_path: Some("/tmp/proj".to_owned()),
            conversation_id: Some("conv-99".to_owned()),
            archived: false,
            created_ms: 1000,
            updated_ms: 1000,
            messages: vec![ChatStoredMessage {
                id: "m1".to_owned(),
                role: "user".to_owned(),
                provider: None,
                model: None,
                effort: None,
                text: "Tag all unknown sources".to_owned(),
                thinking: String::new(),
                tools: Vec::new(),
                status: "done".to_owned(),
                error_msg: None,
                duration_ms: None,
                cost_usd: None,
            }],
        };

        assert!(get_chat(&cfg, "../escape").is_err());
        let saved = save_chat(&cfg, &thread).unwrap();
        assert_eq!(saved.id, "chat-001");
        assert_eq!(list_chats(&cfg, false).unwrap().len(), 1);

        let arch = set_chat_archived(&cfg, "chat-001", true).unwrap();
        assert!(arch.archived);
        assert_eq!(list_chats(&cfg, false).unwrap(), Vec::new());
        assert_eq!(list_chats(&cfg, true).unwrap().len(), 1);

        assert!(delete_chat(&cfg, "chat-001").unwrap());
        assert!(!delete_chat(&cfg, "chat-001").unwrap());
        assert_eq!(list_chats(&cfg, true).unwrap(), Vec::new());

        let mut active = thread.clone();
        active.id = "chat-active".to_owned();
        active.archived = false;
        let mut archived = thread;
        archived.id = "chat-archived".to_owned();
        archived.archived = true;
        save_chat(&cfg, &active).unwrap();
        save_chat(&cfg, &archived).unwrap();

        assert_eq!(delete_all_chats(&cfg, false).unwrap(), 1);
        assert_eq!(list_chats(&cfg, false).unwrap(), Vec::new());
        assert_eq!(list_chats(&cfg, true).unwrap().len(), 1);

        assert_eq!(delete_all_chats(&cfg, true).unwrap(), 1);
        assert_eq!(list_chats(&cfg, true).unwrap(), Vec::new());
        assert_eq!(delete_all_chats(&cfg, true).unwrap(), 0);
    }

    #[test]
    fn parses_stream_events_for_all_three_providers() {
        let agy_ev = parse_agy_event_line(
            "r1",
            r#"{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"agent_response","text_delta":"Hi"}}"#,
        );
        assert_eq!(
            agy_ev,
            vec![ChatStreamEvent::TextDelta { text: "Hi".into() }]
        );

        let mut saw_delta = false;
        let claude_ev = parse_claude_event_line(
            "r1",
            r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Yo"}}}"#,
            &mut saw_delta,
        );
        assert!(saw_delta);
        assert_eq!(
            claude_ev,
            vec![ChatStreamEvent::TextDelta { text: "Yo".into() }]
        );

        let codex_ev = parse_codex_event_line(
            "r1",
            r#"{"type":"item.completed","item":{"id":"i1","type":"agent_message","text":"Done!"}}"#,
        );
        assert_eq!(
            codex_ev,
            vec![ChatStreamEvent::Text {
                text: "Done!".into()
            }]
        );
    }
}
