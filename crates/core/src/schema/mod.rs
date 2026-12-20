//! Exact file schemas (`schema_version = 1`) for `manifest.toml`,
//! `machine.toml`, `lock.json`, adapter specs, and adapter patches.

pub mod adapter;
pub mod lock;
pub mod machine;
pub mod manifest;
pub mod patch;

use std::path::Path;

use serde::de::DeserializeOwned;

use crate::error::CoreError;

/// The only supported schema version.
pub const SCHEMA_VERSION: u32 = 1;

fn check_version(path: &Path, version: Option<i64>) -> Result<(), CoreError> {
    match version {
        None => Err(CoreError::invalid_config(path, "missing `schema_version`")),
        Some(v) if v == i64::from(SCHEMA_VERSION) => Ok(()),
        Some(found) => Err(CoreError::UnsupportedSchema {
            path: path.to_path_buf(),
            found,
        }),
    }
}

/// Parse a versioned TOML document: `schema_version` is checked *before*
/// strict deserialization so future versions report a clear error.
pub(crate) fn parse_versioned_toml<T: DeserializeOwned>(
    path: &Path,
    text: &str,
) -> Result<T, CoreError> {
    let table: toml::Table = toml::from_str(text).map_err(|source| CoreError::Toml {
        path: path.to_path_buf(),
        source,
    })?;
    check_version(
        path,
        table
            .get("schema_version")
            .and_then(toml::Value::as_integer),
    )?;
    toml::from_str(text).map_err(|source| CoreError::Toml {
        path: path.to_path_buf(),
        source,
    })
}

/// Parse a versioned JSON document (see [`parse_versioned_toml`]).
pub(crate) fn parse_versioned_json<T: DeserializeOwned>(
    path: &Path,
    text: &str,
) -> Result<T, CoreError> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|source| CoreError::Json {
            path: path.to_path_buf(),
            source,
        })?;
    check_version(
        path,
        value
            .get("schema_version")
            .and_then(serde_json::Value::as_i64),
    )?;
    serde_json::from_value(value).map_err(|source| CoreError::Json {
        path: path.to_path_buf(),
        source,
    })
}
