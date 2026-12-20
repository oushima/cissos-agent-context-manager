//! Typed errors for `cissos-core` with stable exit-code classification.

use std::path::PathBuf;

/// Standard process exit codes shared by every Cissos front end.
pub mod exit {
    /// Success / all checks passed.
    pub const OK: u8 = 0;
    /// Check failure, budget truncation, parity violation, or drift.
    pub const CHECK_FAILED: u8 = 1;
    /// Invalid arguments, malformed config/adapter, unsupported `schema_version`.
    pub const INVALID: u8 = 2;
    /// Safety halt (drift without `--force`, symlink refusal, placeholder, ...).
    pub const SAFETY: u8 = 3;
}

/// Stable classification of a [`CoreError`], used to map errors onto CLI exit
/// codes and MCP / HTTP status codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The caller passed an invalid argument or identifier.
    InvalidInput,
    /// A config, manifest, lock, or adapter file is malformed or unsupported.
    Config,
    /// An unexpected I/O failure.
    Io,
    /// A safety guard refused to continue.
    Safety,
}

impl ErrorKind {
    /// Process exit code for this error kind.
    pub fn exit_code(self) -> u8 {
        match self {
            Self::InvalidInput | Self::Config | Self::Io => exit::INVALID,
            Self::Safety => exit::SAFETY,
        }
    }
}

/// Errors returned by `cissos-core`.
///
/// Messages never interpolate file contents or token values.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CoreError {
    /// An identifier failed validation.
    #[error("invalid {kind} `{value}`: {reason}")]
    InvalidId {
        /// Identifier kind (for example `agent id`).
        kind: &'static str,
        /// Rejected value.
        value: String,
        /// Why it was rejected.
        reason: &'static str,
    },
    /// A caller-supplied argument is invalid.
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    /// The requested agent has no loaded adapter.
    #[error("unknown agent `{0}` (run `cissos inspect --list-adapters`)")]
    UnknownAgent(String),
    /// An I/O operation failed.
    #[error("I/O error at {}", path.display())]
    Io {
        /// Path involved.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
    /// A TOML file is malformed.
    #[error("malformed TOML in {}", path.display())]
    Toml {
        /// Path (or `<built-in>/<name>`) of the TOML document.
        path: PathBuf,
        /// Underlying parse error.
        #[source]
        source: toml::de::Error,
    },
    /// A JSON file is malformed.
    #[error("malformed JSON in {}", path.display())]
    Json {
        /// Path of the JSON document.
        path: PathBuf,
        /// Underlying parse error.
        #[source]
        source: serde_json::Error,
    },
    /// A config file declares an unsupported `schema_version`.
    #[error("unsupported schema_version {found} in {} (supported: 1)", path.display())]
    UnsupportedSchema {
        /// Path of the document.
        path: PathBuf,
        /// Declared version.
        found: i64,
    },
    /// A config file is structurally valid but semantically invalid.
    #[error("invalid configuration in {}: {message}", path.display())]
    InvalidConfig {
        /// Path of the document.
        path: PathBuf,
        /// What is wrong.
        message: String,
    },
    /// A required config file is a cloud placeholder that is not downloaded.
    #[error("{} is a cloud placeholder (not downloaded locally); download it first", path.display())]
    CloudPlaceholder {
        /// Path of the placeholder.
        path: PathBuf,
    },
    /// The user's home directory could not be determined.
    #[error("the home directory could not be determined (set HOME)")]
    NoHomeDir,
}

impl CoreError {
    /// Stable classification of this error.
    pub fn kind(&self) -> ErrorKind {
        match self {
            Self::InvalidId { .. } | Self::InvalidArgument(_) | Self::UnknownAgent(_) => {
                ErrorKind::InvalidInput
            }
            Self::Toml { .. }
            | Self::Json { .. }
            | Self::UnsupportedSchema { .. }
            | Self::InvalidConfig { .. }
            | Self::NoHomeDir => ErrorKind::Config,
            Self::Io { .. } => ErrorKind::Io,
            Self::CloudPlaceholder { .. } => ErrorKind::Safety,
        }
    }

    /// Process exit code for this error.
    pub fn exit_code(&self) -> u8 {
        self.kind().exit_code()
    }

    pub(crate) fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }

    pub(crate) fn invalid_config(path: impl Into<PathBuf>, message: impl Into<String>) -> Self {
        Self::InvalidConfig {
            path: path.into(),
            message: message.into(),
        }
    }
}
