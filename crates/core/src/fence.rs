//! Managed fenced-block parser (read-only in M1; the patcher lands in M2).
//!
//! ```text
//! <!-- cissos:begin id="<fence_id>" -->
//! <managed payload>
//! <!-- cissos:end id="<fence_id>" -->
//! ```

use std::collections::HashSet;

use crate::hash::{normalize_lf, sha256_bytes};
use crate::types::Sha256Hex;

/// A well-formed managed block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FenceBlock {
    /// Fence id.
    pub id: String,
    /// LF-normalized payload between the marker lines.
    pub payload: String,
    /// 1-based line of the begin marker.
    pub begin_line: usize,
    /// 1-based line of the end marker.
    pub end_line: usize,
}

impl FenceBlock {
    /// SHA-256 of the LF-normalized payload.
    pub fn payload_sha256(&self) -> Sha256Hex {
        sha256_bytes(self.payload.as_bytes())
    }
}

/// Structural fence corruption (writes refuse with exit code 3).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum FenceError {
    /// A second `begin` for an id that was already used.
    #[error("duplicate begin marker for fence `{id}` at line {line}")]
    DuplicateBegin {
        /// Fence id.
        id: String,
        /// 1-based line.
        line: usize,
    },
    /// A `begin` while another fence is open.
    #[error("nested begin marker for fence `{id}` at line {line}")]
    Nested {
        /// Fence id.
        id: String,
        /// 1-based line.
        line: usize,
    },
    /// An `end` without a matching `begin`.
    #[error("unmatched end marker for fence `{id}` at line {line}")]
    UnmatchedEnd {
        /// Fence id.
        id: String,
        /// 1-based line.
        line: usize,
    },
    /// A `begin` that is never closed.
    #[error("unclosed begin marker for fence `{id}` at line {line}")]
    Unclosed {
        /// Fence id.
        id: String,
        /// 1-based line.
        line: usize,
    },
}

impl FenceError {
    /// 1-based line of the offending marker.
    pub fn line(&self) -> usize {
        match self {
            Self::DuplicateBegin { line, .. }
            | Self::Nested { line, .. }
            | Self::UnmatchedEnd { line, .. }
            | Self::Unclosed { line, .. } => *line,
        }
    }
}

enum Marker<'a> {
    Begin(&'a str),
    End(&'a str),
}

fn marker(line: &str) -> Option<Marker<'_>> {
    let inner = line
        .trim()
        .strip_prefix("<!-- cissos:")?
        .strip_suffix("-->")?
        .trim_end();
    let (kind, rest) = inner.split_once(' ')?;
    let id = rest.trim().strip_prefix("id=\"")?.strip_suffix('"')?;
    if id.is_empty() || id.contains('"') {
        return None;
    }
    match kind {
        "begin" => Some(Marker::Begin(id)),
        "end" => Some(Marker::End(id)),
        _ => None,
    }
}

/// `true` if `text` mentions any Cissos fence marker.
pub fn has_markers(text: &str) -> bool {
    text.contains("<!-- cissos:begin") || text.contains("<!-- cissos:end")
}

/// Parse all managed blocks in `text`.
///
/// # Errors
/// Returns the first structural [`FenceError`].
pub fn parse(text: &str) -> Result<Vec<FenceBlock>, FenceError> {
    let text = normalize_lf(text);
    let mut blocks = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut open: Option<(String, usize, Vec<&str>)> = None;
    for (idx, line) in text.split('\n').enumerate() {
        let n = idx + 1;
        match (marker(line), open.as_mut()) {
            (Some(Marker::Begin(id)), Some(_)) => {
                return Err(FenceError::Nested {
                    id: id.to_owned(),
                    line: n,
                });
            }
            (Some(Marker::Begin(id)), None) => {
                if !seen.insert(id.to_owned()) {
                    return Err(FenceError::DuplicateBegin {
                        id: id.to_owned(),
                        line: n,
                    });
                }
                open = Some((id.to_owned(), n, Vec::new()));
            }
            (Some(Marker::End(id)), Some((open_id, _, _))) if open_id == id => {
                if let Some((id, begin_line, lines)) = open.take() {
                    blocks.push(FenceBlock {
                        id,
                        payload: lines.join("\n"),
                        begin_line,
                        end_line: n,
                    });
                }
            }
            (Some(Marker::End(id)), _) => {
                return Err(FenceError::UnmatchedEnd {
                    id: id.to_owned(),
                    line: n,
                });
            }
            (None, Some((_, _, lines))) => lines.push(line),
            (None, None) => {}
        }
    }
    match open {
        Some((id, line, _)) => Err(FenceError::Unclosed { id, line }),
        None => Ok(blocks),
    }
}

/// Render the exact marker-wrapped fenced block (LF endings).
pub fn format_block(fence_id: &str, payload: &str) -> String {
    let payload = normalize_lf(payload);
    let trimmed_end = payload.strip_suffix('\n').unwrap_or(payload.as_ref());
    if trimmed_end.is_empty() {
        format!("<!-- cissos:begin id=\"{fence_id}\" -->\n\n<!-- cissos:end id=\"{fence_id}\" -->")
    } else {
        format!(
            "<!-- cissos:begin id=\"{fence_id}\" -->\n{trimmed_end}\n<!-- cissos:end id=\"{fence_id}\" -->"
        )
    }
}

/// Insert or replace the fenced block `fence_id` in `existing`, preserving
/// every byte outside the fence (including unmanaged user notes).
///
/// If `existing` does not contain `fence_id`, appends `\n\n` + block (or just
/// the block + `\n` when `existing` is empty).
///
/// # Errors
/// Returns [`FenceError`] if `existing` has duplicate, unclosed, unmatched, or
/// nested fence markers.
pub fn upsert(existing: &str, fence_id: &str, payload: &str) -> Result<String, FenceError> {
    let existing_blocks = parse(existing)?;
    let replacement = format_block(fence_id, payload);
    if let Some(block) = existing_blocks.into_iter().find(|b| b.id == fence_id) {
        let mut out = String::with_capacity(existing.len() + replacement.len());
        let mut start_byte = 0usize;
        let mut end_byte = existing.len();
        let mut offset = 0usize;
        for (idx, segment) in existing.split_inclusive('\n').enumerate() {
            let line_no = idx + 1;
            if line_no == block.begin_line {
                start_byte = offset;
            }
            if line_no == block.end_line {
                end_byte = offset + segment.trim_end_matches(['\r', '\n']).len();
                break;
            }
            offset += segment.len();
        }
        out.push_str(&existing[..start_byte]);
        out.push_str(&replacement);
        out.push_str(&existing[end_byte..]);
        return Ok(out);
    }
    if existing.is_empty() {
        return Ok(format!("{replacement}\n"));
    }
    let sep = if existing.ends_with("\n\n") || existing.ends_with("\r\n\r\n") {
        ""
    } else if existing.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    Ok(format!("{existing}{sep}{replacement}\n"))
}

/// Remove the fenced block `fence_id` from `existing`, preserving surrounding
/// unmanaged text. Returns `Ok(None)` if removing it leaves the file empty
/// (whitespace only).
///
/// # Errors
/// Returns [`FenceError`] on structural fence corruption.
pub fn remove(existing: &str, fence_id: &str) -> Result<Option<String>, FenceError> {
    let existing_blocks = parse(existing)?;
    let Some(block) = existing_blocks.into_iter().find(|b| b.id == fence_id) else {
        return Ok(Some(existing.to_owned()));
    };
    let mut start_byte = 0usize;
    let mut end_byte = existing.len();
    let mut offset = 0usize;
    for (idx, segment) in existing.split_inclusive('\n').enumerate() {
        let line_no = idx + 1;
        if line_no == block.begin_line {
            start_byte = offset;
        }
        if line_no == block.end_line {
            end_byte = offset + segment.len();
            break;
        }
        offset += segment.len();
    }
    let mut out = String::with_capacity(existing.len());
    out.push_str(&existing[..start_byte]);
    out.push_str(&existing[end_byte..]);
    if out.trim().is_empty() {
        Ok(None)
    } else {
        Ok(Some(out))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_payload_between_markers() {
        let t = "user text\n<!-- cissos:begin id=\"global-rules\" -->\nA\nB\n<!-- cissos:end id=\"global-rules\" -->\nmore\n";
        let blocks = parse(t).unwrap();
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].payload, "A\nB");
        assert_eq!((blocks[0].begin_line, blocks[0].end_line), (2, 5));
    }

    #[test]
    fn upsert_inserts_and_replaces_preserving_unmanaged_text() {
        let initial = "user header\n";
        let inserted = upsert(initial, "global-rules", "one\ntwo").unwrap();
        assert!(inserted.starts_with("user header\n\n<!-- cissos:begin id=\"global-rules\" -->\n"));
        assert!(inserted.ends_with("<!-- cissos:end id=\"global-rules\" -->\n"));
        let replaced =
            upsert(&format!("{inserted}user footer\n"), "global-rules", "three").unwrap();
        assert!(replaced.starts_with("user header\n\n"));
        assert!(replaced.ends_with("user footer\n"));
        let blocks = parse(&replaced).unwrap();
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].payload, "three");
        assert_eq!(
            blocks[0].payload_sha256(),
            sha256_bytes(b"three"),
            "hash matches payload only"
        );
    }

    #[test]
    fn detects_corruption() {
        let dup = "<!-- cissos:begin id=\"a\" -->\n<!-- cissos:end id=\"a\" -->\n<!-- cissos:begin id=\"a\" -->\n<!-- cissos:end id=\"a\" -->\n";
        assert!(matches!(
            parse(dup),
            Err(FenceError::DuplicateBegin { line: 3, .. })
        ));
        let unclosed = "<!-- cissos:begin id=\"a\" -->\nx\n";
        assert!(matches!(
            parse(unclosed),
            Err(FenceError::Unclosed { line: 1, .. })
        ));
        let stray = "x\n<!-- cissos:end id=\"a\" -->\n";
        assert!(matches!(
            parse(stray),
            Err(FenceError::UnmatchedEnd { line: 2, .. })
        ));
        let nested = "<!-- cissos:begin id=\"a\" -->\n<!-- cissos:begin id=\"b\" -->\n";
        assert!(matches!(
            parse(nested),
            Err(FenceError::Nested { line: 2, .. })
        ));
    }
}
