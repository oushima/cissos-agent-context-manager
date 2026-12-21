//! Validated domain newtypes and finite-state enums.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

fn validate_id(kind: &'static str, value: &str) -> Result<(), CoreError> {
    let reject = |reason: &'static str| CoreError::InvalidId {
        kind,
        value: value.to_owned(),
        reason,
    };
    if value.is_empty() {
        return Err(reject("must not be empty"));
    }
    if value.len() > 128 {
        return Err(reject("must be at most 128 bytes"));
    }
    if value.contains('/') || value.contains('\\') {
        return Err(reject("must not contain path separators"));
    }
    if value.contains("..") {
        return Err(reject("must not contain `..`"));
    }
    if value.starts_with('.') {
        return Err(reject("must not start with `.`"));
    }
    if !value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(reject(
            "may only contain ASCII letters, digits, `-`, `_`, `.`",
        ));
    }
    Ok(())
}

macro_rules! id_newtype {
    ($(#[$meta:meta])* $name:ident, $kind:literal) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// Borrow the validated identifier.
            pub fn as_str(&self) -> &str {
                &self.0
            }

            /// Construct from a compile-time literal that is known to be
            /// valid (checked in debug builds and by unit tests).
            #[allow(dead_code)]
            pub(crate) fn from_static(value: &'static str) -> Self {
                debug_assert!(validate_id($kind, value).is_ok());
                Self(value.to_owned())
            }
        }

        impl TryFrom<String> for $name {
            type Error = CoreError;
            fn try_from(value: String) -> Result<Self, CoreError> {
                validate_id($kind, &value)?;
                Ok(Self(value))
            }
        }

        impl FromStr for $name {
            type Err = CoreError;
            fn from_str(value: &str) -> Result<Self, CoreError> {
                Self::try_from(value.to_owned())
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> String {
                value.0
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

id_newtype!(
    /// Agent identifier (for example `claude`, `codex`, `antigravity`).
    AgentId,
    "agent id"
);
id_newtype!(
    /// Central rule identifier (`store/rules/<id>.md`).
    RuleId,
    "rule id"
);
id_newtype!(
    /// Central skill identifier (`store/skills/<id>/`).
    SkillId,
    "skill id"
);
id_newtype!(
    /// Profile identifier (`[profiles.<id>]`).
    ProfileId,
    "profile id"
);

/// Lowercase, 64-character hex SHA-256 digest.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Sha256Hex(String);

impl Sha256Hex {
    /// Borrow the hex digest.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn from_digest_bytes(bytes: &[u8]) -> Self {
        Self(hex::encode(bytes))
    }
}

impl TryFrom<String> for Sha256Hex {
    type Error = CoreError;
    fn try_from(value: String) -> Result<Self, CoreError> {
        if value.len() == 64
            && value
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            Ok(Self(value))
        } else {
            Err(CoreError::InvalidId {
                kind: "sha256",
                value,
                reason: "must be 64 lowercase hex characters",
            })
        }
    }
}

impl FromStr for Sha256Hex {
    type Err = CoreError;
    fn from_str(value: &str) -> Result<Self, CoreError> {
        Self::try_from(value.to_owned())
    }
}

impl From<Sha256Hex> for String {
    fn from(value: Sha256Hex) -> String {
        value.0
    }
}

impl fmt::Display for Sha256Hex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Portable, normalized Git remote fingerprint (for example
/// `github.com/org/repo`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RepoFingerprint(String);

impl RepoFingerprint {
    /// Borrow the fingerprint.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for RepoFingerprint {
    type Error = CoreError;
    fn try_from(value: String) -> Result<Self, CoreError> {
        let valid = !value.is_empty()
            && value.contains('/')
            && !value.chars().any(|c| c.is_whitespace() || c.is_control())
            && !value.split('/').any(|seg| seg.is_empty() || seg == "..");
        if valid {
            Ok(Self(value))
        } else {
            Err(CoreError::InvalidId {
                kind: "repo fingerprint",
                value,
                reason: "must look like `host/org/repo`",
            })
        }
    }
}

impl FromStr for RepoFingerprint {
    type Err = CoreError;
    fn from_str(value: &str) -> Result<Self, CoreError> {
        Self::try_from(value.to_owned())
    }
}

impl From<RepoFingerprint> for String {
    fn from(value: RepoFingerprint) -> String {
        value.0
    }
}

impl fmt::Display for RepoFingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where a discovered context file comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Origin {
    /// Recorded in `lock.json` (rendered by Cissos).
    CentralManaged,
    /// Inside the repo and `*.local.md` or ignored by `.gitignore`.
    RepoLocal,
    /// Inside the repo root and committed.
    RepoCommitted,
    /// Outside the repo root (ancestor or global) and not in `lock.json`.
    UnmanagedSurprise,
}

/// Verified on-disk publisher or vendor of a discovered context file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Publisher {
    /// Official Anthropic plugin marketplace cache (`claude-plugins-official`).
    Anthropic,
    /// Official OpenAI Codex built-in system skills (`.codex/skills/.system`).
    Openai,
    /// Official Google Antigravity built-in skills (`.gemini/antigravity/builtin`).
    Google,
    /// Official Apple-authored skill guidance (verified opening attribution in `SKILL.md`).
    Apple,
    /// Third-party plugin directory (`*/plugins/<name>/`).
    Plugin,
    /// Third-party/community item with verified local provenance (skill lockfile, frontmatter, or Git origin).
    ThirdParty,
    /// Explicitly tagged as created by the user via Cissos GUI or MCP.
    Custom,
    /// Local, custom, or repo-authored file without a verified external publisher marker.
    #[default]
    Local,
}

impl Publisher {
    /// Whether this publisher is the default unattributed local classification.
    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes `&T`.
    pub fn is_local(&self) -> bool {
        matches!(self, Self::Local)
    }

    /// Whether this publisher is an official vendor or plugin cache (read-only upstream).
    pub fn is_vendor_or_plugin(&self) -> bool {
        matches!(
            self,
            Self::Anthropic | Self::Openai | Self::Google | Self::Apple | Self::Plugin
        )
    }
}

/// How an agent loads a discovered file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum LoadMode {
    /// Always loaded at session start.
    AlwaysOn,
    /// Loaded only when a matching file is touched.
    ConditionalGlob,
    /// Loaded lazily (subdirectory memory, model decision, manual).
    ConditionalLazy,
    /// Only frontmatter metadata is loaded (skills).
    MetadataOnly,
    /// Partially loaded because a byte budget was exceeded.
    Truncated,
    /// Not loaded because a higher-precedence file won.
    Shadowed,
    /// Replaced by a pointer because an aggregate budget was exceeded.
    DemotedToPointer,
}

impl LoadMode {
    /// Whether this mode contributes to session-start context totals.
    pub fn is_eager(self) -> bool {
        matches!(self, Self::AlwaysOn | Self::Truncated | Self::MetadataOnly)
    }
}

/// Relationship between disk state and `lock.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SyncState {
    /// Disk hash equals the lock hash.
    Verified,
    /// In `lock.json`, but the disk hash differs.
    Drifted,
    /// Central source changed since the last render (M2).
    Outdated,
    /// In `lock.json`, but missing on disk.
    Missing,
    /// Not recorded in `lock.json`.
    Unmanaged,
    /// Cloud placeholder; contents intentionally not read.
    CloudPlaceholder,
}

/// Rendered target kind recorded in `lock.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum RenderKind {
    /// One central rule rendered to one target file.
    #[serde(rename = "file_1to1")]
    File1to1,
    /// Several rules compiled into one target file.
    #[serde(rename = "file_compiled")]
    FileCompiled,
    /// A managed fenced block inside a user-owned file.
    #[serde(rename = "fenced_block")]
    FencedBlock,
    /// A skill bundle directory.
    #[serde(rename = "skill_bundle")]
    SkillBundle,
}

/// Scope of a discovered entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Scope {
    /// OS-level managed policy (read-only).
    ManagedPolicy,
    /// User-global (agent home or user home).
    Global,
    /// Project chain, descendants, or project skills.
    Project,
}

/// Kind of a discovered entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum EntryKind {
    /// A rule / memory / instructions file.
    Rule,
    /// A file pulled in by an include directive.
    Include,
    /// A skill bundle (`SKILL.md`).
    Skill,
}

/// Finding severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Severity {
    /// Advisory.
    Warning,
    /// Fails `cissos check`.
    Error,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn ids_reject_traversal_and_separators() {
        for bad in [
            "",
            "..",
            "a/b",
            "a\\b",
            "../x",
            ".hidden",
            "with space",
            "a..b",
        ] {
            assert!(
                AgentId::from_str(bad).is_err(),
                "{bad:?} should be rejected"
            );
        }
        assert_eq!(AgentId::from_str("codex").unwrap().as_str(), "codex");
        assert!(RuleId::from_str("rust-standards").is_ok());
        assert!(ProfileId::from_str("work_2").is_ok());
        assert!(SkillId::from_str("my.skill").is_ok());
    }

    #[test]
    fn sha256_requires_lowercase_hex() {
        let ok = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert!(Sha256Hex::from_str(ok).is_ok());
        assert!(Sha256Hex::from_str(&ok.to_uppercase()).is_err());
        assert!(Sha256Hex::from_str("abc").is_err());
    }

    #[test]
    fn enums_serialize_snake_case() {
        assert_eq!(
            serde_json::to_string(&LoadMode::DemotedToPointer).unwrap(),
            "\"demoted_to_pointer\""
        );
        assert_eq!(
            serde_json::to_string(&RenderKind::File1to1).unwrap(),
            "\"file_1to1\""
        );
        assert_eq!(
            serde_json::to_string(&Origin::UnmanagedSurprise).unwrap(),
            "\"unmanaged_surprise\""
        );
    }
}
