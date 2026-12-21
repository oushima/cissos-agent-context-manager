//! Public engine facade: one [`Session`] per invocation, shared by the CLI,
//! the MCP server, and (later) the HTTP server.

use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;

use crate::adapter::{Adapter, AdapterSet};
use crate::central;
use crate::checks::{self, SecretScanner};
use crate::env::{Env, OsProbe, PlaceholderProbe};
use crate::error::CoreError;
use crate::fsio::{self, NodeKind, ReadOutcome};
use crate::git_sync::{self, SyncResult, SyncStatus};
use crate::gitignore::RepoIgnore;
use crate::lockfile::{self, StateLock};
use crate::render::{self, AdoptReport, ApplyOptions, ApplyReport, DiffReport, PlanReport};
use crate::repo_id;
use crate::report::{
    AdapterLimits, AdapterListReport, AdapterSummary, CheckReport, CheckSummary, ExplainReport,
    InspectReport, ProjectReport, Projection, REPORT_SCHEMA_VERSION, TraceLine,
};
use crate::resolver::{self, ProjectCtx, Resolution, ResolveInput};
use crate::schema::lock::LockFile;
use crate::schema::machine::MachineConfig;
use crate::schema::manifest::Manifest;
use crate::schema::{parse_versioned_json, parse_versioned_toml};
use crate::types::{AgentId, LoadMode, ProfileId, Severity, SyncState};

/// `--agent` selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentSelection {
    /// Every agent in `manifest.defaults.agents`.
    All,
    /// One agent.
    One(AgentId),
}

impl FromStr for AgentSelection {
    type Err = CoreError;
    fn from_str(s: &str) -> Result<Self, CoreError> {
        if s.eq_ignore_ascii_case("all") {
            Ok(Self::All)
        } else {
            AgentId::from_str(s)
                .map(Self::One)
                .map_err(|_| CoreError::UnknownAgent(s.to_owned()))
        }
    }
}

/// A validated, existing project directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectPath(PathBuf);

impl ProjectPath {
    fn existing_dir(path: &Path) -> Result<Self, CoreError> {
        match fsio::node_kind(path) {
            NodeKind::Dir | NodeKind::SymlinkToDir => Ok(Self(fsio::canonical_or_self(path))),
            NodeKind::Missing | NodeKind::BrokenSymlink => Err(CoreError::InvalidArgument(
                format!("project path `{}` does not exist", path.display()),
            )),
            _ => Err(CoreError::InvalidArgument(format!(
                "project path `{}` is not a directory",
                path.display()
            ))),
        }
    }

    /// CLI input: relative paths resolve against the current directory.
    ///
    /// # Errors
    /// Fails when the path does not exist or is not a directory.
    pub fn from_cli(path: impl AsRef<Path>) -> Result<Self, CoreError> {
        let path = path.as_ref();
        let abs = if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir()
                .map_err(|e| CoreError::io(path, e))?
                .join(path)
        };
        Self::existing_dir(&abs)
    }

    /// Untrusted input (MCP / HTTP): must be a non-empty absolute path to an
    /// existing directory.
    ///
    /// # Errors
    /// Fails for empty, relative, missing, or non-directory paths.
    pub fn from_untrusted_absolute(raw: &str) -> Result<Self, CoreError> {
        let raw = raw.trim();
        if raw.is_empty() {
            return Err(CoreError::InvalidArgument(
                "project_path is required".into(),
            ));
        }
        let path = Path::new(raw);
        if !path.is_absolute() {
            return Err(CoreError::InvalidArgument(
                "project_path must be absolute".into(),
            ));
        }
        Self::existing_dir(path)
    }

    /// Canonical path.
    pub fn as_path(&self) -> &Path {
        &self.0
    }
}

/// Parameters for [`Session::inspect`].
#[derive(Debug, Clone)]
pub struct InspectRequest {
    project: ProjectPath,
    agents: AgentSelection,
    projection: Projection,
}

impl InspectRequest {
    /// Inspect every default agent with no projection.
    pub fn new(project: ProjectPath) -> Self {
        Self {
            project,
            agents: AgentSelection::All,
            projection: Projection::default(),
        }
    }

    /// Select agents.
    #[must_use]
    pub fn agents(mut self, agents: AgentSelection) -> Self {
        self.agents = agents;
        self
    }

    /// Keep or drop entries that are not centrally managed.
    #[must_use]
    pub fn include_unmanaged(mut self, yes: bool) -> Self {
        self.projection.include_unmanaged = yes;
        self
    }

    /// Cap entries per agent.
    #[must_use]
    pub fn max_entries(mut self, max: Option<usize>) -> Self {
        self.projection.max_entries = max;
        self
    }

    /// Compact projection (no hashes or redundant canonical paths).
    #[must_use]
    pub fn compact(mut self, yes: bool) -> Self {
        self.projection.compact = yes;
        self
    }
}

/// Parameters for [`Session::check`].
#[derive(Debug, Clone)]
pub struct CheckRequest {
    project: ProjectPath,
    agents: AgentSelection,
    strict: bool,
}

impl CheckRequest {
    /// Check every default agent.
    pub fn new(project: ProjectPath) -> Self {
        Self {
            project,
            agents: AgentSelection::All,
            strict: false,
        }
    }

    /// Select agents.
    #[must_use]
    pub fn agents(mut self, agents: AgentSelection) -> Self {
        self.agents = agents;
        self
    }

    /// Treat warnings as failures.
    #[must_use]
    pub fn strict(mut self, yes: bool) -> Self {
        self.strict = yes;
        self
    }
}

/// Parameters for [`Session::explain`].
#[derive(Debug, Clone)]
pub struct ExplainRequest {
    project: ProjectPath,
    agent: AgentId,
    target: PathBuf,
}

impl ExplainRequest {
    /// Explain `target` (relative paths resolve against the project).
    pub fn new(project: ProjectPath, agent: AgentId, target: impl AsRef<Path>) -> Self {
        Self {
            project,
            agent,
            target: target.as_ref().to_path_buf(),
        }
    }
}

/// Configuration loaded from disk (all optional; defaults when missing).
#[derive(Debug, Clone)]
pub struct LoadedConfig {
    /// `machine.toml`, if present.
    pub machine: Option<MachineConfig>,
    /// `manifest.toml` or built-in defaults.
    pub manifest: Manifest,
    /// `lock.json`, if present.
    pub lock: Option<LockFile>,
    /// Central store path.
    pub store_path: PathBuf,
}

fn read_optional(probe: &dyn PlaceholderProbe, path: &Path) -> Result<Option<String>, CoreError> {
    match fsio::read_text(probe, path) {
        ReadOutcome::Text { text, .. } => Ok(Some(text)),
        ReadOutcome::NotFound => Ok(None),
        ReadOutcome::Placeholder => Err(CoreError::CloudPlaceholder {
            path: path.to_path_buf(),
        }),
        ReadOutcome::TooLarge { .. } => Err(CoreError::invalid_config(path, "file is too large")),
        ReadOutcome::Error(e) => Err(CoreError::io(path, e)),
    }
}

impl LoadedConfig {
    /// Load without creating anything. Missing files ⇒ defaults; malformed
    /// files or unsupported `schema_version` ⇒ error (exit code 2).
    ///
    /// # Errors
    /// Returns config errors for malformed existing files.
    pub fn load(env: &Env, probe: &dyn PlaceholderProbe) -> Result<Self, CoreError> {
        let cfg = env.config_dir();
        let machine_path = cfg.join("machine.toml");
        let machine: Option<MachineConfig> = read_optional(probe, &machine_path)?
            .map(|t| parse_versioned_toml(&machine_path, &t))
            .transpose()?;
        let store_path = match machine.as_ref().and_then(|m| m.store_path.as_deref()) {
            Some(raw) if raw.starts_with("~/") || Path::new(raw).is_absolute() => {
                env.expand(raw, cfg)
            }
            Some(_) => {
                return Err(CoreError::invalid_config(
                    &machine_path,
                    "store_path must be absolute or start with `~/`",
                ));
            }
            None => cfg.join("store"),
        };
        let manifest_path = store_path.join("manifest.toml");
        let manifest: Manifest = read_optional(probe, &manifest_path)?
            .map(|t| parse_versioned_toml(&manifest_path, &t))
            .transpose()?
            .unwrap_or_default();
        let lock_path = cfg.join("lock.json");
        let lock: Option<LockFile> = read_optional(probe, &lock_path)?
            .map(|t| parse_versioned_json(&lock_path, &t))
            .transpose()?;
        Ok(Self {
            machine,
            manifest,
            lock,
            store_path,
        })
    }
}

/// One engine session: environment, probe, adapters, and config.
#[derive(Debug)]
pub struct Session {
    env: Env,
    probe: Arc<dyn PlaceholderProbe>,
    adapters: AdapterSet,
    config: LoadedConfig,
    scanner: SecretScanner,
}

impl Session {
    /// Load a session with the OS placeholder probe.
    ///
    /// # Errors
    /// Returns config errors for malformed config, manifest, lock, or patches.
    pub fn load(env: Env) -> Result<Self, CoreError> {
        Self::load_with_probe(env, Arc::new(OsProbe))
    }

    /// Load a session with a custom placeholder probe (tests).
    ///
    /// # Errors
    /// Returns config errors for malformed config, manifest, lock, or patches.
    pub fn load_with_probe(env: Env, probe: Arc<dyn PlaceholderProbe>) -> Result<Self, CoreError> {
        let adapters = AdapterSet::load(&env, probe.as_ref())?;
        let config = LoadedConfig::load(&env, probe.as_ref())?;
        let manifest_path = config.store_path.join("manifest.toml");
        for agent in &config.manifest.defaults.agents {
            if adapters.get(agent).is_none() {
                return Err(CoreError::invalid_config(
                    &manifest_path,
                    format!("defaults.agents lists unknown agent `{agent}`"),
                ));
            }
        }
        let scanner = SecretScanner::new(&config.manifest.secrets)?;
        Ok(Self {
            env,
            probe,
            adapters,
            config,
            scanner,
        })
    }

    /// Environment snapshot.
    pub fn env(&self) -> &Env {
        &self.env
    }

    /// Loaded configuration.
    pub fn config(&self) -> &LoadedConfig {
        &self.config
    }

    /// Loaded adapters.
    pub fn adapters(&self) -> &AdapterSet {
        &self.adapters
    }

    /// Agent ids targeted by `sel`, in report order.
    ///
    /// # Errors
    /// Returns [`CoreError::UnknownAgent`] for unknown agents.
    pub fn selected_agents(&self, sel: &AgentSelection) -> Result<Vec<AgentId>, CoreError> {
        Ok(self
            .select(sel)?
            .into_iter()
            .map(|a| a.id().clone())
            .collect())
    }

    fn select(&self, sel: &AgentSelection) -> Result<Vec<&Adapter>, CoreError> {
        match sel {
            AgentSelection::One(id) => self
                .adapters
                .get(id)
                .map(|a| vec![a])
                .ok_or_else(|| CoreError::UnknownAgent(id.to_string())),
            AgentSelection::All => Ok(self
                .config
                .manifest
                .defaults
                .agents
                .iter()
                .filter_map(|id| self.adapters.get(id))
                .collect()),
        }
    }

    fn project_ctx(&self, project: &ProjectPath) -> ProjectCtx<'_> {
        let identity = repo_id::identify(project.as_path(), self.probe.as_ref());
        let classify_root = identity
            .repo_root
            .clone()
            .unwrap_or_else(|| identity.canonical_path.clone());
        let ignore = RepoIgnore::new(
            &classify_root,
            identity.git_dir.as_deref(),
            self.probe.as_ref(),
        );
        ProjectCtx {
            identity,
            classify_root,
            ignore,
        }
    }

    fn resolve(
        &self,
        project: &ProjectPath,
        sel: &AgentSelection,
    ) -> Result<(ProjectReport, Vec<Resolution>), CoreError> {
        let adapters = self.select(sel)?;
        let ctx = self.project_ctx(project);
        let input = ResolveInput {
            env: &self.env,
            probe: Arc::clone(&self.probe),
            project: &ctx,
            lock: self.config.lock.as_ref(),
            per_file_warn_override: self.config.manifest.budgets.per_file_warn_bytes,
        };
        let resolutions = adapters
            .into_iter()
            .map(|a| resolver::resolve_agent(&input, a))
            .collect();
        let id = &ctx.identity;
        let project = ProjectReport {
            path: fsio::path_string(&id.canonical_path),
            repo_root: id.repo_root.as_deref().map(fsio::path_string),
            repo_fingerprint: id.fingerprint.as_ref().map(|f| f.as_str().to_owned()),
            monorepo_subpath: id.monorepo_subpath.clone(),
        };
        Ok((project, resolutions))
    }

    /// Resolve effective context for the selected agents.
    ///
    /// # Errors
    /// Returns [`CoreError::UnknownAgent`] for unknown agents.
    pub fn inspect(&self, req: &InspectRequest) -> Result<InspectReport, CoreError> {
        let (project, resolutions) = self.resolve(&req.project, &req.agents)?;
        let report = InspectReport {
            schema_version: REPORT_SCHEMA_VERSION,
            project,
            agents: resolutions.into_iter().map(|r| r.report).collect(),
        };
        Ok(report.project(&req.projection))
    }

    /// Run parity, budget, case-collision, fence, and secret checks.
    ///
    /// # Errors
    /// Returns [`CoreError::UnknownAgent`] for unknown agents.
    pub fn check(&self, req: &CheckRequest) -> Result<CheckReport, CoreError> {
        let (_, resolutions) = self.resolve(&req.project, &req.agents)?;
        let findings = checks::run_checks(&resolutions, &self.config.manifest, &self.scanner);
        let errors = findings
            .iter()
            .filter(|f| f.severity == Severity::Error)
            .count();
        let warnings = findings.len() - errors;
        Ok(CheckReport {
            ok: errors == 0 && !(req.strict && warnings > 0),
            summary: CheckSummary { errors, warnings },
            findings,
        })
    }

    /// Explain why one file is (or is not) part of an agent's context.
    ///
    /// # Errors
    /// Returns [`CoreError::UnknownAgent`] for unknown agents.
    pub fn explain(&self, req: &ExplainRequest) -> Result<ExplainReport, CoreError> {
        let (_, mut resolutions) =
            self.resolve(&req.project, &AgentSelection::One(req.agent.clone()))?;
        let res = resolutions
            .pop()
            .ok_or_else(|| CoreError::UnknownAgent(req.agent.to_string()))?;
        let target = if req.target.is_absolute() {
            req.target.clone()
        } else {
            req.project.as_path().join(&req.target)
        };
        Ok(explain_in(&res, &self.env, &target))
    }

    /// Loaded adapters, applied patches, and active limits.
    pub fn list_adapters(&self) -> AdapterListReport {
        let adapters = self
            .adapters
            .iter()
            .map(|a| {
                let spec = a.spec();
                let home = a.home(&self.env);
                let (project_total, source) =
                    if spec.config_reader == crate::schema::adapter::ConfigReader::CodexToml {
                        let (cfg, _) = resolver::read_codex_config(self.probe.as_ref(), &home);
                        match (cfg.project_doc_max_bytes, cfg.source) {
                            (Some(v), Some(src)) => (v, fsio::path_string(&src)),
                            _ => (spec.limits.project_total_max_bytes, "adapter".to_owned()),
                        }
                    } else {
                        (spec.limits.project_total_max_bytes, "adapter".to_owned())
                    };
                let overflow = serde_json::to_value(spec.limits.on_overflow)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default();
                AdapterSummary {
                    id: spec.id.clone(),
                    display_name: spec.display_name.clone(),
                    source: "built-in".into(),
                    patches: a.patches().to_vec(),
                    home: fsio::path_string(&home),
                    home_env: spec.home_env.clone(),
                    global_files: spec.rules.global_files.clone(),
                    project_files: spec.rules.project_files.clone(),
                    global_skill_dirs: spec.skills.global_dirs.clone(),
                    project_skill_dirs: spec.skills.project_dirs.clone(),
                    limits: AdapterLimits {
                        per_file_max_bytes: spec.limits.per_file_max_bytes,
                        per_file_warn_bytes: self
                            .config
                            .manifest
                            .budgets
                            .per_file_warn_bytes
                            .unwrap_or(spec.limits.per_file_warn_bytes),
                        project_total_max_bytes: project_total,
                        project_total_source: source,
                        aggregate_rules_max_tokens: spec.limits.aggregate_rules_max_tokens,
                        on_overflow: overflow,
                    },
                }
            })
            .collect();
        AdapterListReport {
            schema_version: REPORT_SCHEMA_VERSION,
            adapters,
        }
    }

    /// Resolve the active profile (`override` → `machine.active_profile` →
    /// `manifest.defaults.profile`).
    pub fn active_profile(&self, override_profile: Option<&ProfileId>) -> ProfileId {
        override_profile
            .cloned()
            .or_else(|| {
                self.config
                    .machine
                    .as_ref()
                    .and_then(|m| m.active_profile.clone())
            })
            .unwrap_or_else(|| self.config.manifest.defaults.profile.clone())
    }

    /// List all known profiles (declared `[profiles.<id>]` plus default/active),
    /// sorted deterministically with duplicates removed.
    pub fn list_profiles(&self) -> Vec<ProfileId> {
        let mut set = std::collections::BTreeSet::new();
        set.insert(self.config.manifest.defaults.profile.clone());
        set.insert(self.active_profile(None));
        for id in self.config.manifest.profiles.keys() {
            set.insert(id.clone());
        }
        set.into_iter().collect()
    }

    /// Add a new profile entry to `<store>/manifest.toml` atomically under
    /// `state.lock`, creating the store and manifest if absent.
    ///
    /// # Errors
    /// Returns lock, serialization, or I/O errors.
    pub fn create_profile(&self, id: &ProfileId) -> Result<Vec<ProfileId>, CoreError> {
        let _guard = StateLock::exclusive(self.env.config_dir())?;
        let manifest_path = self.config.store_path.join("manifest.toml");
        let mut manifest = self.config.manifest.clone();
        manifest
            .profiles
            .entry(self.config.manifest.defaults.profile.clone())
            .or_default();
        manifest.profiles.entry(id.clone()).or_default();
        let text = toml::to_string_pretty(&manifest).map_err(|e| {
            CoreError::InvalidArgument(format!("could not serialize manifest: {e}"))
        })?;
        let normalized = crate::hash::normalize_lf(&text);
        lockfile::atomic_write_bytes(&manifest_path, normalized.as_bytes(), false)?;

        let mut set = std::collections::BTreeSet::new();
        set.insert(manifest.defaults.profile);
        set.insert(self.active_profile(None));
        for key in manifest.profiles.into_keys() {
            set.insert(key);
        }
        Ok(set.into_iter().collect())
    }

    /// Initialize Git (if needed) and set the central store `origin` remote URL.
    ///
    /// # Errors
    /// Returns lock, validation, or Git errors.
    pub fn configure_git_remote(&self, remote_url: &str) -> Result<SyncStatus, CoreError> {
        let _guard = StateLock::exclusive(self.env.config_dir())?;
        let settings = self
            .config
            .machine
            .as_ref()
            .map_or_else(Default::default, |m| m.git.clone());
        git_sync::configure_remote(&self.config.store_path, &settings, remote_url)
    }

    /// Compute a deterministic render/prune plan without touching disk.
    ///
    /// # Errors
    /// Returns config, safety, or unknown-agent errors.
    pub fn plan(
        &self,
        profile: Option<&ProfileId>,
        agents: &AgentSelection,
        opts: ApplyOptions,
    ) -> Result<PlanReport, CoreError> {
        let selected = self.selected_agents(agents)?;
        let active = self.active_profile(profile);
        let lock = lockfile::read_lock(self.env.config_dir())?;
        render::compute_plan(
            &self.env,
            &self.adapters,
            &selected,
            &self.config.manifest,
            &self.config.store_path,
            &active,
            &lock,
            self.probe.as_ref(),
            opts,
        )
    }

    /// Apply the computed render/prune plan atomically under `state.lock`.
    /// Never runs network Git commands.
    ///
    /// # Errors
    /// Returns [`CoreError::LockTimeout`], [`CoreError::Drift`],
    /// [`CoreError::Fence`], [`CoreError::Safety`], or I/O errors.
    pub fn apply(
        &self,
        profile: Option<&ProfileId>,
        agents: &AgentSelection,
        opts: ApplyOptions,
    ) -> Result<ApplyReport, CoreError> {
        let selected = self.selected_agents(agents)?;
        let active = self.active_profile(profile);
        render::apply_plan(
            &self.env,
            &self.adapters,
            &selected,
            &self.config.manifest,
            &self.config.store_path,
            &active,
            self.probe.as_ref(),
            opts,
        )
    }

    /// Pull body edits from a 1:1 target back into the central store.
    ///
    /// # Errors
    /// Refuses compiled/fenced targets or unmanaged paths.
    pub fn pull(&self, target: &Path) -> Result<String, CoreError> {
        render::pull_target(
            &self.env,
            &self.config.store_path,
            &self.config.manifest,
            target,
            self.probe.as_ref(),
        )
    }

    /// Diff a target file against the expected rendered content.
    ///
    /// # Errors
    /// Returns config or I/O errors.
    pub fn diff(
        &self,
        target: &Path,
        profile: Option<&ProfileId>,
    ) -> Result<DiffReport, CoreError> {
        let active = self.active_profile(profile);
        let lock = lockfile::read_lock(self.env.config_dir())?;
        render::diff_target(
            &self.env,
            &self.adapters,
            &self.config.manifest,
            &self.config.store_path,
            &active,
            &lock,
            target,
            self.probe.as_ref(),
        )
    }

    /// Adopt unmanaged global rules and skills into the central store.
    /// Dry-run by default (`apply = false`).
    ///
    /// # Errors
    /// Returns lock, safety, or I/O errors.
    pub fn adopt(
        &self,
        agents: &AgentSelection,
        backup_dir: Option<&Path>,
        apply: bool,
    ) -> Result<AdoptReport, CoreError> {
        let selected = self.selected_agents(agents)?;
        render::adopt(
            &self.env,
            &self.adapters,
            &selected,
            &self.config.store_path,
            backup_dir,
            self.probe.as_ref(),
            apply,
        )
    }

    /// Non-network Git sync status of the central store.
    pub fn sync_status(&self) -> SyncStatus {
        let settings = self
            .config
            .machine
            .as_ref()
            .map_or_else(Default::default, |m| m.git.clone());
        git_sync::status(&self.config.store_path, &settings)
    }

    /// Decoupled Git sync (secret gate → commit → fetch → pull --rebase → push).
    ///
    /// # Errors
    /// Returns [`CoreError::SecretGate`], [`CoreError::GitConflict`], or
    /// [`CoreError::Git`].
    pub fn sync(&self, no_push: bool, message: Option<&str>) -> Result<SyncResult, CoreError> {
        let _guard = StateLock::exclusive(self.env.config_dir())?;
        let settings = self
            .config
            .machine
            .as_ref()
            .map_or_else(Default::default, |m| m.git.clone());
        git_sync::sync(
            &self.config.store_path,
            &settings,
            &self.scanner,
            no_push,
            message,
        )
    }

    /// List markdown and TOML files in the central store as POSIX relative paths.
    pub fn list_store_files(&self) -> Vec<String> {
        let mut out = Vec::new();
        let store = &self.config.store_path;
        if !matches!(
            fsio::node_kind(store),
            NodeKind::Dir | NodeKind::SymlinkToDir
        ) {
            return out;
        }
        let walker = ignore::WalkBuilder::new(store)
            .standard_filters(false)
            .hidden(false)
            .follow_links(false)
            .filter_entry(|e| !(e.depth() > 0 && e.file_name() == ".git"))
            .build();
        for entry in walker.filter_map(Result::ok) {
            if !entry.file_type().is_some_and(|t| t.is_file()) {
                continue;
            }
            let p = entry.path();
            if matches!(p.extension().and_then(|e| e.to_str()), Some("md" | "toml"))
                && let Ok(rel) = p.strip_prefix(store)
            {
                let rel_posix = rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");
                out.push(rel_posix);
            }
        }
        out.sort();
        out
    }

    /// Read a discovered agent context file strictly allowlisted by the active
    /// project's resolved context entries (prevents arbitrary file reads).
    ///
    /// # Errors
    /// Rejects paths not present in the active project's context, cloud
    /// placeholders, or unreadable files.
    pub fn read_context_file(
        &self,
        project: &ProjectPath,
        target: &Path,
    ) -> Result<(String, String, bool), CoreError> {
        let req = InspectRequest::new(project.clone());
        let report = self.inspect(&req)?;
        let requested = fsio::path_string(target);
        let req_canon = std::fs::canonicalize(target).ok();

        for agent in &report.agents {
            for entry in &agent.entries {
                let matches = entry.path == requested
                    || entry.canonical_path.as_deref() == Some(requested.as_str())
                    || req_canon.as_ref().is_some_and(|c| {
                        let cs = fsio::path_string(c);
                        entry.canonical_path.as_deref() == Some(cs.as_str()) || entry.path == cs
                    });
                if !matches {
                    continue;
                }
                if entry.sync_state == SyncState::CloudPlaceholder {
                    return Err(CoreError::Safety(
                        "Cannot read a cloud-only placeholder file without downloading it first."
                            .to_owned(),
                    ));
                }
                let actual = entry
                    .canonical_path
                    .as_deref()
                    .map_or_else(|| PathBuf::from(&entry.path), PathBuf::from);
                let ReadOutcome::Text { text, bytes: _ } =
                    fsio::read_text(self.probe.as_ref(), &actual)
                else {
                    return Err(CoreError::Safety(
                        "File is missing, binary, or unavailable locally.".to_owned(),
                    ));
                };
                let writable = entry.scope != crate::types::Scope::ManagedPolicy
                    && std::fs::metadata(&actual).is_ok_and(|m| !m.permissions().readonly());
                return Ok((entry.path.clone(), text, writable));
            }
        }
        Err(CoreError::Safety(
            "File is not part of the active project's discovered agent context.".to_owned(),
        ))
    }

    /// Atomically write an edited agent context file strictly allowlisted by
    /// the active project's resolved context entries.
    ///
    /// # Errors
    /// Rejects non-allowlisted paths, read-only managed policies, cloud
    /// placeholders, or lock contention.
    pub fn write_context_file(
        &self,
        project: &ProjectPath,
        target: &Path,
        content: &str,
    ) -> Result<String, CoreError> {
        let req = InspectRequest::new(project.clone());
        let report = self.inspect(&req)?;
        let requested = fsio::path_string(target);
        let req_canon = std::fs::canonicalize(target).ok();

        for agent in &report.agents {
            for entry in &agent.entries {
                let matches = entry.path == requested
                    || entry.canonical_path.as_deref() == Some(requested.as_str())
                    || req_canon.as_ref().is_some_and(|c| {
                        let cs = fsio::path_string(c);
                        entry.canonical_path.as_deref() == Some(cs.as_str()) || entry.path == cs
                    });
                if !matches {
                    continue;
                }
                if entry.scope == crate::types::Scope::ManagedPolicy {
                    return Err(CoreError::Safety(
                        "Managed policy files are read-only.".to_owned(),
                    ));
                }
                if entry.sync_state == SyncState::CloudPlaceholder {
                    return Err(CoreError::Safety(
                        "Cannot edit a cloud-only placeholder file.".to_owned(),
                    ));
                }
                let actual = entry
                    .canonical_path
                    .as_deref()
                    .map_or_else(|| PathBuf::from(&entry.path), PathBuf::from);
                let _guard = StateLock::exclusive(self.env.config_dir())?;
                if let Ok(prev_bytes) = std::fs::read(&actual) {
                    let _ = crate::history::record_snapshot(
                        self.env.config_dir(),
                        &actual,
                        &prev_bytes,
                    );
                }
                let normalized = crate::hash::normalize_lf(content);
                lockfile::atomic_write_bytes(&actual, normalized.as_bytes(), false)?;
                return Ok(fsio::path_string(&actual));
            }
        }
        Err(CoreError::Safety(
            "File is not part of the active project's discovered agent context.".to_owned(),
        ))
    }

    fn resolve_allowlisted_actual(
        &self,
        project: &ProjectPath,
        target: &Path,
    ) -> Result<(String, PathBuf, bool), CoreError> {
        let req = InspectRequest::new(project.clone());
        let report = self.inspect(&req)?;
        let requested = fsio::path_string(target);
        let req_canon = std::fs::canonicalize(target).ok();
        for agent in &report.agents {
            for entry in &agent.entries {
                let matches = entry.path == requested
                    || entry.canonical_path.as_deref() == Some(requested.as_str())
                    || req_canon.as_ref().is_some_and(|c| {
                        let cs = fsio::path_string(c);
                        entry.canonical_path.as_deref() == Some(cs.as_str()) || entry.path == cs
                    });
                if !matches {
                    continue;
                }
                let actual = entry
                    .canonical_path
                    .as_deref()
                    .map_or_else(|| PathBuf::from(&entry.path), PathBuf::from);
                let writable = entry.scope != crate::types::Scope::ManagedPolicy
                    && entry.sync_state != SyncState::CloudPlaceholder;
                return Ok((entry.path.clone(), actual, writable));
            }
        }
        Err(CoreError::Safety(
            "File is not part of the active project's discovered agent context.".to_owned(),
        ))
    }

    /// List 30-day Time Machine snapshots for an allowlisted context file.
    ///
    /// # Errors
    /// Rejects paths not in the active project's discovered context.
    pub fn list_context_history(
        &self,
        project: &ProjectPath,
        target: &Path,
    ) -> Result<Vec<crate::history::HistorySnapshot>, CoreError> {
        let (_, actual, _) = self.resolve_allowlisted_actual(project, target)?;
        crate::history::list_snapshots(self.env.config_dir(), &actual)
    }

    /// Read a specific Time Machine snapshot for an allowlisted context file.
    ///
    /// # Errors
    /// Rejects non-allowlisted paths or invalid/expired snapshot IDs.
    pub fn read_context_snapshot(
        &self,
        project: &ProjectPath,
        target: &Path,
        snapshot_id: &str,
    ) -> Result<String, CoreError> {
        let (_, actual, _) = self.resolve_allowlisted_actual(project, target)?;
        crate::history::read_snapshot(self.env.config_dir(), &actual, snapshot_id)
    }

    /// Restore a 30-day Time Machine snapshot to disk atomically (first
    /// snapshotting the current file so even a restore can be undone).
    ///
    /// # Errors
    /// Rejects non-allowlisted/read-only paths, missing snapshots, or lock errors.
    pub fn restore_context_snapshot(
        &self,
        project: &ProjectPath,
        target: &Path,
        snapshot_id: &str,
    ) -> Result<(String, String), CoreError> {
        let (display_path, actual, writable) = self.resolve_allowlisted_actual(project, target)?;
        if !writable {
            return Err(CoreError::Safety(
                "This file is read-only and cannot be restored.".to_owned(),
            ));
        }
        let _guard = StateLock::exclusive(self.env.config_dir())?;
        let restored = crate::history::read_snapshot(self.env.config_dir(), &actual, snapshot_id)?;
        if let Ok(prev_bytes) = std::fs::read(&actual) {
            let _ = crate::history::record_snapshot(self.env.config_dir(), &actual, &prev_bytes);
        }
        let normalized = crate::hash::normalize_lf(&restored);
        lockfile::atomic_write_bytes(&actual, normalized.as_bytes(), false)?;
        Ok((display_path, normalized.into_owned()))
    }

    /// Preview or delete one or more allowlisted context entries across one or
    /// more providers, saving local backups before removing files or skill folders.
    ///
    /// # Errors
    /// Returns [`CoreError`] when project inspection fails, backups cannot be
    /// written, or `state.lock` cannot be acquired.
    pub fn delete_context_entries(
        &self,
        project: &ProjectPath,
        targets: &[crate::delete::DeleteEntryTarget],
        dry_run: bool,
        allow_shared: bool,
    ) -> Result<crate::delete::DeleteEntriesReport, CoreError> {
        crate::delete::delete_context_entries(self, project, targets, dry_run, allow_shared)
    }

    /// Set or clear a persistent source attribution override for an allowlisted
    /// context entry without modifying the file itself.
    ///
    /// # Errors
    /// Rejects non-absolute or non-allowlisted paths, or lock/I/O failures.
    pub fn set_entry_source(
        &self,
        project: &ProjectPath,
        target: &Path,
        publisher: Option<crate::types::Publisher>,
        name: Option<&str>,
    ) -> Result<crate::sources::SetEntrySourceReport, CoreError> {
        crate::sources::set_entry_source(self, project, target, publisher, name)
    }

    /// List all local backup sets inside `<config_dir>/backups/`, newest first.
    ///
    /// # Errors
    /// Returns [`CoreError::Io`] if `<config_dir>/backups` cannot be read.
    pub fn list_backups(&self) -> Result<crate::backups::BackupsReport, CoreError> {
        crate::backups::list_backups(self.env().config_dir())
    }

    /// Read a single file inside a backup set for previewing without modifying disk.
    ///
    /// # Errors
    /// Rejects invalid IDs, path traversal, symlinks, files over 2 MiB, or missing files.
    pub fn read_backup_file(&self, id: &str, relative_path: &str) -> Result<String, CoreError> {
        crate::backups::read_backup_file(self.env().config_dir(), id, relative_path)
    }

    /// Delete selected backup sets or all backups inside `<config_dir>/backups/` under `state.lock`.
    ///
    /// # Errors
    /// Rejects empty selection when `delete_all` is `false`, invalid IDs, symlinks, or lock/I/O failures.
    pub fn delete_backups(
        &self,
        ids: &[String],
        delete_all: bool,
    ) -> Result<crate::backups::DeleteBackupsReport, CoreError> {
        crate::backups::delete_backups(self.env().config_dir(), ids, delete_all)
    }

    /// Load persistent chat preferences (`provider`, `model`, `effort`, `permission`).
    pub fn chat_prefs(&self) -> crate::chat::ChatPrefs {
        crate::chat::load_chat_prefs(self.env().config_dir())
    }

    /// Validate and persist chat preferences atomically under `state.lock`.
    ///
    /// # Errors
    /// Rejects invalid model/effort strings or lock/I/O failures.
    pub fn save_chat_prefs(
        &self,
        prefs: &crate::chat::ChatPrefs,
    ) -> Result<crate::chat::ChatPrefs, CoreError> {
        crate::chat::save_chat_prefs(self.env().config_dir(), prefs)
    }

    /// List persisted chat threads (optionally including archived ones).
    ///
    /// # Errors
    /// Returns [`CoreError::Io`] if `<config_dir>/chats` cannot be read.
    pub fn list_chats(
        &self,
        include_archived: bool,
    ) -> Result<Vec<crate::chat::ChatThreadSummary>, CoreError> {
        crate::chat::list_chats(self.env().config_dir(), include_archived)
    }

    /// Load a single persisted chat thread by ID.
    ///
    /// # Errors
    /// Rejects invalid IDs, symlinks, or missing/corrupt threads.
    pub fn get_chat(&self, id: &str) -> Result<crate::chat::ChatThread, CoreError> {
        crate::chat::get_chat(self.env().config_dir(), id)
    }

    /// Save (create or update) a persisted chat thread under `state.lock`.
    ///
    /// # Errors
    /// Rejects invalid IDs or lock/I/O failures.
    pub fn save_chat(
        &self,
        thread: &crate::chat::ChatThread,
    ) -> Result<crate::chat::ChatThread, CoreError> {
        crate::chat::save_chat(self.env().config_dir(), thread)
    }

    /// Archive or unarchive a persisted chat thread.
    ///
    /// # Errors
    /// Rejects invalid IDs, missing threads, or lock/I/O failures.
    pub fn set_chat_archived(
        &self,
        id: &str,
        archived: bool,
    ) -> Result<crate::chat::ChatThreadSummary, CoreError> {
        crate::chat::set_chat_archived(self.env().config_dir(), id, archived)
    }

    /// Delete a persisted chat thread by ID.
    ///
    /// # Errors
    /// Rejects invalid IDs, symlinks, or lock/I/O failures.
    pub fn delete_chat(&self, id: &str) -> Result<bool, CoreError> {
        crate::chat::delete_chat(self.env().config_dir(), id)
    }

    /// Delete all persisted chat threads (optionally keeping archived chats).
    ///
    /// # Errors
    /// Returns [`CoreError::Io`] or lock failures if the chat directory cannot be modified.
    pub fn delete_all_chats(&self, include_archived: bool) -> Result<usize, CoreError> {
        crate::chat::delete_all_chats(self.env().config_dir(), include_archived)
    }

    /// Read a text file strictly inside the central store.
    ///
    /// # Errors
    /// Rejects path traversal, symlinks, or missing files.
    pub fn read_store_file(&self, rel_path: &str) -> Result<String, CoreError> {
        if !central::is_safe_rel_path(rel_path) {
            return Err(CoreError::InvalidArgument(format!(
                "invalid store-relative path `{rel_path}`"
            )));
        }
        let target = self.config.store_path.join(rel_path);
        match fsio::read_text(self.probe.as_ref(), &target) {
            ReadOutcome::Text { text, .. } => Ok(text),
            ReadOutcome::Placeholder => Err(CoreError::CloudPlaceholder { path: target }),
            ReadOutcome::NotFound => Err(CoreError::InvalidArgument(format!(
                "store file `{rel_path}` not found"
            ))),
            ReadOutcome::TooLarge { .. } => Err(CoreError::Safety("file is too large".to_owned())),
            ReadOutcome::Error(e) => Err(CoreError::io(&target, e)),
        }
    }

    /// Atomically write a text file strictly inside the central store under
    /// `state.lock`. Never triggers network Git operations.
    ///
    /// # Errors
    /// Rejects path traversal, symlinks, or lock contention.
    pub fn write_store_file(&self, rel_path: &str, content: &str) -> Result<String, CoreError> {
        if !central::is_safe_rel_path(rel_path) {
            return Err(CoreError::InvalidArgument(format!(
                "invalid store-relative path `{rel_path}`"
            )));
        }
        let _guard = StateLock::exclusive(self.env.config_dir())?;
        let target = self.config.store_path.join(rel_path);
        if matches!(
            fsio::node_kind(&target),
            NodeKind::SymlinkToFile | NodeKind::SymlinkToDir | NodeKind::BrokenSymlink
        ) {
            return Err(CoreError::Safety(format!(
                "refusing to overwrite symlink `{}`",
                target.display()
            )));
        }
        let normalized = crate::hash::normalize_lf(content);
        lockfile::atomic_write_bytes(&target, normalized.as_bytes(), false)?;
        Ok(fsio::path_string(&target))
    }

    /// Discover known projects from `machine.toml` bindings and
    /// `workspace_roots`, optionally prepending `fallback` when it is not
    /// already listed.
    pub fn list_projects_with_fallback(&self, fallback: Option<&Path>) -> Vec<ProjectReport> {
        let mut projects = self.list_projects();
        if let Some(fb) = fallback
            && fb.is_dir()
        {
            let fb_id = repo_id::identify(fb, self.probe.as_ref());
            let fb_str = fsio::path_string(&fb_id.canonical_path);
            if !projects.iter().any(|p| p.path == fb_str) {
                projects.insert(
                    0,
                    ProjectReport {
                        path: fb_str,
                        repo_root: fb_id.repo_root.as_deref().map(fsio::path_string),
                        repo_fingerprint: fb_id.fingerprint.map(|f| f.as_str().to_owned()),
                        monorepo_subpath: fb_id.monorepo_subpath,
                    },
                );
            }
        }
        projects
    }

    /// Discover known projects from `machine.toml` bindings and
    /// `workspace_roots` (shallow scan of direct child git repos).
    pub fn list_projects(&self) -> Vec<ProjectReport> {
        let mut seen = std::collections::BTreeSet::new();
        let mut out = Vec::new();
        let mut push_path = |p: &Path| {
            if !matches!(fsio::node_kind(p), NodeKind::Dir | NodeKind::SymlinkToDir) {
                return;
            }
            let id = repo_id::identify(p, self.probe.as_ref());
            let key = fsio::path_string(&id.canonical_path);
            if seen.insert(key.clone()) {
                out.push(ProjectReport {
                    path: key,
                    repo_root: id.repo_root.as_deref().map(fsio::path_string),
                    repo_fingerprint: id.fingerprint.as_ref().map(|f| f.as_str().to_owned()),
                    monorepo_subpath: id.monorepo_subpath,
                });
            }
        };
        if let Some(m) = &self.config.machine {
            for binding in &m.projects {
                push_path(&binding.canonical_path);
            }
            for raw_root in &m.workspace_roots {
                let root = self.env.expand(raw_root, self.env.home());
                if let Ok(entries) = std::fs::read_dir(&root) {
                    let mut children: Vec<PathBuf> =
                        entries.filter_map(Result::ok).map(|e| e.path()).collect();
                    children.sort();
                    for child in children {
                        if matches!(fsio::node_kind(&child), NodeKind::Dir)
                            && child.join(".git").exists()
                        {
                            push_path(&child);
                        }
                    }
                }
            }
        }
        out
    }
}

fn status_of(mode: LoadMode, sync: SyncState) -> &'static str {
    if sync == SyncState::CloudPlaceholder {
        return "cloud_placeholder";
    }
    match mode {
        LoadMode::AlwaysOn => "loaded",
        LoadMode::ConditionalGlob | LoadMode::ConditionalLazy => "conditional",
        LoadMode::MetadataOnly => "metadata_only",
        LoadMode::Truncated => "truncated",
        LoadMode::Shadowed => "shadowed",
        LoadMode::DemotedToPointer => "demoted",
    }
}

fn explain_in(res: &Resolution, env: &Env, target: &Path) -> ExplainReport {
    let canonical = fsio::canonical_or_self(target);
    let target_str = fsio::path_string(target);
    let found = res
        .report
        .entries
        .iter()
        .zip(&res.meta)
        .position(|(e, m)| m.canonical == canonical || e.path == target_str)
        .or_else(|| {
            // The target may be a skill directory rather than its SKILL.md.
            res.meta.iter().position(|m| {
                m.skill_dir_name.is_some() && m.canonical.parent() == Some(canonical.as_path())
            })
        });
    let agent = res.report.agent.clone();
    let Some(idx) = found else {
        let parent = target.parent().map(fsio::path_string);
        let mut search: Vec<TraceLine> = res
            .trace
            .iter()
            .filter(|t| {
                parent
                    .as_ref()
                    .is_some_and(|p| t.path.starts_with(p.as_str()))
            })
            .cloned()
            .collect();
        if search.is_empty() {
            search = res.trace.iter().take(50).cloned().collect();
        }
        return ExplainReport {
            agent: agent.clone(),
            target: target_str,
            status: "not_discovered".into(),
            summary: format!(
                "{} is not in any search location for {agent} (or is excluded by a hard-skipped directory)",
                env.display_path(target)
            ),
            entry: None,
            precedence: Vec::new(),
            include_chain: Vec::new(),
            budget: None,
            search_locations: search,
        };
    };
    let entry = res.report.entries[idx].clone();
    let meta = &res.meta[idx];
    let precedence = meta
        .group
        .as_ref()
        .map(|g| {
            res.report
                .entries
                .iter()
                .zip(&res.meta)
                .filter(|(_, m)| m.group.as_ref() == Some(g))
                .map(|(e, _)| TraceLine {
                    path: e.path.clone(),
                    outcome: status_of(e.load_mode, e.sync_state).into(),
                    detail: e.reason.clone(),
                })
                .collect()
        })
        .unwrap_or_default();
    let mut include_chain = Vec::new();
    let mut cur = Some(idx);
    while let Some(i) = cur {
        include_chain.push(res.report.entries[i].path.clone());
        cur = res.meta[i].parent;
    }
    include_chain.reverse();
    if include_chain.len() < 2 {
        include_chain.clear();
    }
    let status = status_of(entry.load_mode, entry.sync_state);
    let summary = format!(
        "{} is {status} for {agent}: {} ({} bytes on disk, {} loaded, ~{} est. tokens)",
        env.display_path(target),
        entry.reason,
        entry.bytes,
        entry.loaded_bytes,
        entry.est_tokens
    );
    ExplainReport {
        agent,
        target: target_str,
        status: status.into(),
        summary,
        entry: Some(entry),
        precedence,
        include_chain,
        budget: meta.budget.clone(),
        search_locations: Vec::new(),
    }
}
