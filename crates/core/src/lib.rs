//! # cissos-core
//!
//! Synchronous, deterministic engine behind **Cissos — Agent Context
//! Manager**. It discovers the rule, memory, and skill files that Claude
//! Code, OpenAI Codex, and Gemini Antigravity actually load, classifies them,
//! estimates their size, and checks them for parity, budget, collision, and
//! secret problems. It never calls an LLM and never writes in milestone 1.
//!
//! Front ends (`cissos-cli`, `cissos-mcp`) contain no business logic: they
//! build a [`Session`], call one of its methods, and serialize the returned
//! DTOs from [`report`].

pub mod adapter;
pub mod backups;
pub mod bundle;
pub mod central;
pub mod chat;
pub mod checks;
pub mod delete;
pub mod engine;
pub mod env;
pub mod error;
pub mod fence;
pub mod frontmatter;
pub mod git_sync;
pub mod hash;
pub mod history;
pub mod lockfile;
pub mod render;
pub mod repo_id;
pub mod report;
pub mod schema;
pub mod sources;
pub mod time;
pub mod tokens;
pub mod types;

mod fsio;
mod gitignore;
mod includes;
mod resolver;

pub use backups::{BackupFileEntry, BackupKind, BackupSet, BackupsReport, DeleteBackupsReport};
pub use central::{CentralLoadMode, CentralRule, CentralScope, CentralSkill};
pub use chat::{
    ChatFollowUpMode, ChatImageUpload, ChatModelOption, ChatPermissionMode, ChatPrefs,
    ChatProviderId, ChatProviderInfo, ChatProvidersReport, ChatRequestSpec, ChatStoredMessage,
    ChatStoredToolCall, ChatStreamEvent, ChatThread, ChatThreadSummary,
};
pub use delete::{DeleteEntriesReport, DeleteEntryItem, DeleteEntryTarget, DeleteItemStatus};
pub use engine::{
    AgentSelection, CheckRequest, ExplainRequest, InspectRequest, LoadedConfig, ProjectPath,
    Session,
};
pub use env::{Env, HostOs, OsProbe, PlaceholderProbe};
pub use error::{CoreError, ErrorKind, exit};
pub use git_sync::{SyncResult, SyncStatus};
pub use history::HistorySnapshot;
pub use lockfile::StateLock;
pub use render::{
    AdoptItem, AdoptReport, ApplyOptions, ApplyReport, DiffReport, PlanAction, PlanItem, PlanReport,
};
pub use report::{
    AdapterListReport, AgentReport, CheckReport, ContextEntry, ExplainReport, Finding,
    InspectReport, ProjectReport,
};
pub use sources::{SetEntrySourceReport, SourceOverride};
pub use types::{
    AgentId, EntryKind, LoadMode, Origin, ProfileId, Publisher, RenderKind, Scope, Severity,
    SyncState,
};
