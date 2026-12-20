//! Embedded adapter loader and additive `adapters.d/*.patch.toml` merger.

use std::path::{Path, PathBuf};

use crate::env::{Env, PlaceholderProbe};
use crate::error::CoreError;
use crate::fsio::{self, ReadOutcome};
use crate::schema::adapter::{AdapterSpec, Selection};
use crate::schema::parse_versioned_toml;
use crate::schema::patch::AdapterPatch;
use crate::types::AgentId;

/// Built-in adapters, embedded at compile time.
const BUILTIN: [(&str, &str); 3] = [
    ("claude", include_str!("../../../adapters/claude.toml")),
    ("codex", include_str!("../../../adapters/codex.toml")),
    (
        "antigravity",
        include_str!("../../../adapters/antigravity.toml"),
    ),
];

/// A loaded adapter plus the patches applied to it.
#[derive(Debug, Clone)]
pub struct Adapter {
    spec: AdapterSpec,
    patches: Vec<String>,
}

impl Adapter {
    /// Effective spec (after patches).
    pub fn spec(&self) -> &AdapterSpec {
        &self.spec
    }

    /// Agent id.
    pub fn id(&self) -> &AgentId {
        &self.spec.id
    }

    /// File names of applied `adapters.d` patches.
    pub fn patches(&self) -> &[String] {
        &self.patches
    }

    /// Agent home: `$<home_env>` when set, else `$HOME/<default_home_subdir>`.
    pub fn home(&self, env: &Env) -> PathBuf {
        if let Some(var) = self.spec.home_env.as_deref()
            && let Some(value) = env.var(var)
        {
            return env.expand(value, env.home());
        }
        env.home().join(&self.spec.default_home_subdir)
    }

    fn apply_patch(&mut self, name: &str, patch: AdapterPatch) {
        let rules = &mut self.spec.rules;
        rules.global_files.extend(patch.add_global_files);
        rules.project_files.extend(patch.add_project_files);
        let skills = &mut self.spec.skills;
        skills.global_dirs.extend(patch.add_global_skill_dirs);
        skills.project_dirs.extend(patch.add_project_skill_dirs);
        if let Some(v) = patch.per_file_max_bytes {
            self.spec.limits.per_file_max_bytes = v;
        }
        if let Some(v) = patch.project_total_max_bytes {
            self.spec.limits.project_total_max_bytes = v;
        }
        self.patches.push(name.to_owned());
    }
}

/// The ordered set of loaded adapters.
#[derive(Debug, Clone)]
pub struct AdapterSet {
    adapters: Vec<Adapter>,
}

fn validate_spec(path: &Path, spec: &AdapterSpec, expected_id: &str) -> Result<(), CoreError> {
    let bad = |m: &str| Err(CoreError::invalid_config(path, m));
    if spec.id.as_str() != expected_id {
        return bad("adapter `id` must match its file name");
    }
    if spec.rules.global_selection == Selection::FirstMatchPerDir {
        return bad("rules.global_selection must be `all` or `first_match`");
    }
    if spec.rules.project_selection == Selection::FirstMatch {
        return bad("rules.project_selection must be `all` or `first_match_per_dir`");
    }
    if spec.rules.include_max_depth > 16 {
        return bad("rules.include_max_depth must be at most 16");
    }
    if spec.skills.manifest_filename.is_empty()
        || spec.skills.manifest_filename.contains(['/', '\\'])
    {
        return bad("skills.manifest_filename must be a plain file name");
    }
    Ok(())
}

impl AdapterSet {
    /// Built-in adapters only.
    ///
    /// # Errors
    /// Returns a config error if an embedded adapter is invalid (a build bug).
    pub fn builtin() -> Result<Self, CoreError> {
        let mut adapters = Vec::with_capacity(BUILTIN.len());
        for (name, text) in BUILTIN {
            let path = PathBuf::from(format!("<built-in>/adapters/{name}.toml"));
            let spec: AdapterSpec = parse_versioned_toml(&path, text)?;
            validate_spec(&path, &spec, name)?;
            adapters.push(Adapter {
                spec,
                patches: Vec::new(),
            });
        }
        Ok(Self { adapters })
    }

    /// Built-in adapters plus every `<config_dir>/adapters.d/*.patch.toml`
    /// (applied in file-name order). A missing directory is not an error.
    ///
    /// # Errors
    /// Returns a config error for malformed or unknown-target patches.
    pub fn load(env: &Env, probe: &dyn PlaceholderProbe) -> Result<Self, CoreError> {
        let mut set = Self::builtin()?;
        let dir = env.config_dir().join("adapters.d");
        if fsio::node_kind(&dir) != fsio::NodeKind::Dir {
            return Ok(set);
        }
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map_err(|e| CoreError::io(&dir, e))?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.ends_with(".patch.toml"))
            })
            .collect();
        files.sort();
        for path in files {
            let text = match fsio::read_text(probe, &path) {
                ReadOutcome::Text { text, .. } => text,
                ReadOutcome::Placeholder => return Err(CoreError::CloudPlaceholder { path }),
                ReadOutcome::NotFound => continue,
                ReadOutcome::TooLarge { .. } => {
                    return Err(CoreError::invalid_config(&path, "patch file is too large"));
                }
                ReadOutcome::Error(e) => return Err(CoreError::io(&path, e)),
            };
            let patch: AdapterPatch = parse_versioned_toml(&path, &text)?;
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let Some(adapter) = set
                .adapters
                .iter_mut()
                .find(|a| a.spec.id == patch.target_agent)
            else {
                return Err(CoreError::invalid_config(
                    &path,
                    format!("unknown target_agent `{}`", patch.target_agent),
                ));
            };
            adapter.apply_patch(&name, patch);
        }
        Ok(set)
    }

    /// Look up an adapter.
    pub fn get(&self, id: &AgentId) -> Option<&Adapter> {
        self.adapters.iter().find(|a| &a.spec.id == id)
    }

    /// Iterate in built-in order.
    pub fn iter(&self) -> impl Iterator<Item = &Adapter> {
        self.adapters.iter()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::env::OsProbe;
    use crate::schema::adapter::{IncludeSyntax, StopAt};

    #[test]
    fn builtin_adapters_parse_and_match_plan_limits() {
        let set = AdapterSet::builtin().unwrap();
        let ids: Vec<&str> = set.iter().map(|a| a.id().as_str()).collect();
        assert_eq!(ids, ["claude", "codex", "antigravity"]);
        let codex = set.get(&"codex".parse().unwrap()).unwrap().spec();
        assert_eq!(codex.limits.project_total_max_bytes, 32768);
        assert_eq!(codex.rules.stop_at, StopAt::GitRoot);
        let ag = set.get(&"antigravity".parse().unwrap()).unwrap().spec();
        assert_eq!(ag.limits.per_file_max_bytes, 24000);
        assert_eq!(ag.limits.aggregate_rules_max_tokens, 20000);
        assert_eq!(ag.rules.include_syntax, IncludeSyntax::AntigravityAtLink);
        let claude = set.get(&"claude".parse().unwrap()).unwrap().spec();
        assert_eq!(claude.rules.include_max_depth, 5);
    }

    #[test]
    fn patches_append_and_override_limits() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("cfg");
        std::fs::create_dir_all(cfg.join("adapters.d")).unwrap();
        std::fs::write(
            cfg.join("adapters.d/10-codex.patch.toml"),
            "schema_version = 1\ntarget_agent = \"codex\"\nadd_project_files = [\"TEAM.md\"]\nproject_total_max_bytes = 1000\n",
        )
        .unwrap();
        let env = Env::new(tmp.path(), &cfg);
        let set = AdapterSet::load(&env, &OsProbe).unwrap();
        let codex = set.get(&"codex".parse().unwrap()).unwrap();
        assert!(
            codex
                .spec()
                .rules
                .project_files
                .contains(&"TEAM.md".to_owned())
        );
        assert_eq!(codex.spec().limits.project_total_max_bytes, 1000);
        assert_eq!(codex.patches(), ["10-codex.patch.toml"]);
    }

    #[test]
    fn patches_reject_full_replacement_and_bad_versions() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("cfg");
        std::fs::create_dir_all(cfg.join("adapters.d")).unwrap();
        let p = cfg.join("adapters.d/x.patch.toml");
        std::fs::write(
            &p,
            "schema_version = 1\ntarget_agent = \"codex\"\n[rules]\nwalk = \"root_to_cwd\"\n",
        )
        .unwrap();
        let env = Env::new(tmp.path(), &cfg);
        assert_eq!(AdapterSet::load(&env, &OsProbe).unwrap_err().exit_code(), 2);
        std::fs::write(&p, "schema_version = 2\ntarget_agent = \"codex\"\n").unwrap();
        assert!(matches!(
            AdapterSet::load(&env, &OsProbe).unwrap_err(),
            CoreError::UnsupportedSchema { found: 2, .. }
        ));
    }

    #[test]
    fn home_env_overrides_default_home() {
        let set = AdapterSet::builtin().unwrap();
        let codex = set.get(&"codex".parse().unwrap()).unwrap();
        let env = Env::new("/h", "/c");
        assert_eq!(codex.home(&env), PathBuf::from("/h/.codex"));
        let env = env.with_var("CODEX_HOME", "/elsewhere/codex");
        assert_eq!(codex.home(&env), PathBuf::from("/elsewhere/codex"));
    }
}
