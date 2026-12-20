//! Public engine facade: one [`Session`] per invocation, shared by the CLI,
//! the MCP server, and (later) the HTTP server.

use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;

use crate::adapter::{Adapter, AdapterSet};
use crate::checks::{self, SecretScanner};
use crate::env::{Env, OsProbe, PlaceholderProbe};
use crate::error::CoreError;
use crate::fsio::{self, NodeKind, ReadOutcome};
use crate::gitignore::RepoIgnore;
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
use crate::types::{AgentId, LoadMode, Severity, SyncState};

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
