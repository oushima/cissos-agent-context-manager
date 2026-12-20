//! Include-directive extraction (`@path` for Claude, `@[label](path)` for
//! Antigravity). Directives inside fenced code blocks and inline code spans
//! are ignored.

use std::sync::OnceLock;

use regex::Regex;

use crate::schema::adapter::IncludeSyntax;

/// An include directive found in a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IncludeRef {
    /// Raw target path as written.
    pub(crate) target: String,
    /// 1-based line number.
    pub(crate) line: usize,
}

fn claude_re() -> Option<&'static Regex> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?:^|[\s(\[])@((?:\\ |[^\s@`])+)").ok())
        .as_ref()
}

fn antigravity_re() -> Option<&'static Regex> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"@\[[^\]\n]*\]\(([^)\s]+)\)").ok())
        .as_ref()
}

/// Replace inline code spans with spaces (CommonMark backtick-run rules).
fn mask_inline_code(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut out = line.as_bytes().to_vec();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'`' {
            i += 1;
            continue;
        }
        let run_start = i;
        while i < bytes.len() && bytes[i] == b'`' {
            i += 1;
        }
        let run = i - run_start;
        // Find a closing run of exactly the same length.
        let mut j = i;
        let mut close = None;
        while j < bytes.len() {
            if bytes[j] == b'`' {
                let s = j;
                while j < bytes.len() && bytes[j] == b'`' {
                    j += 1;
                }
                if j - s == run {
                    close = Some(j);
                    break;
                }
            } else {
                j += 1;
            }
        }
        if let Some(end) = close {
            for b in &mut out[run_start..end] {
                *b = b' ';
            }
            i = end;
        }
    }
    // Only ASCII bytes were replaced, so the result is valid UTF-8.
    String::from_utf8(out).unwrap_or_default()
}

/// Fenced-code tracker: returns the fence marker if `line` opens/closes one.
fn fence_marker(line: &str) -> Option<(u8, usize)> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 3 {
        return None;
    }
    let first = *trimmed.as_bytes().first()?;
    if first != b'`' && first != b'~' {
        return None;
    }
    let count = trimmed.bytes().take_while(|b| *b == first).count();
    (count >= 3).then_some((first, count))
}

fn clean_claude_target(raw: &str) -> Option<String> {
    let t = raw.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}', '"', '\'']);
    let looks_like_path = t.contains('/') || t.contains('.') || t.starts_with('~');
    // Claude allows backslash-escaped spaces in import paths.
    (looks_like_path && !t.is_empty() && !t.contains("://")).then(|| t.replace("\\ ", " "))
}

/// Extract include directives from `text`.
pub(crate) fn find_includes(text: &str, syntax: IncludeSyntax) -> Vec<IncludeRef> {
    let re = match syntax {
        IncludeSyntax::None => return Vec::new(),
        IncludeSyntax::ClaudeAtInclude => claude_re(),
        IncludeSyntax::AntigravityAtLink => antigravity_re(),
    };
    let Some(re) = re else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut open_fence: Option<(u8, usize)> = None;
    for (idx, line) in text.lines().enumerate() {
        if let Some((ch, n)) = fence_marker(line) {
            match open_fence {
                None => {
                    open_fence = Some((ch, n));
                    continue;
                }
                Some((och, on)) if och == ch && n >= on => {
                    open_fence = None;
                    continue;
                }
                Some(_) => {}
            }
        }
        if open_fence.is_some() {
            continue;
        }
        let masked = mask_inline_code(line);
        for caps in re.captures_iter(&masked) {
            let Some(m) = caps.get(1) else { continue };
            let target = match syntax {
                IncludeSyntax::ClaudeAtInclude => clean_claude_target(m.as_str()),
                _ => Some(m.as_str().to_owned()),
            };
            if let Some(target) = target {
                out.push(IncludeRef {
                    target,
                    line: idx + 1,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets(text: &str, syntax: IncludeSyntax) -> Vec<String> {
        find_includes(text, syntax)
            .into_iter()
            .map(|r| r.target)
            .collect()
    }

    #[test]
    fn claude_imports_skip_code() {
        let text = "See @AGENTS.md.\n@~/My\\ Docs/core.md\nInline `@ignored.md` here\n```\n@also-ignored.md\n```\n- @docs/rules.md\nmail me at a@b.com\n@~/shared/x.md\n";
        assert_eq!(
            targets(text, IncludeSyntax::ClaudeAtInclude),
            vec![
                "AGENTS.md",
                "~/My Docs/core.md",
                "docs/rules.md",
                "~/shared/x.md"
            ]
        );
    }

    #[test]
    fn claude_ignores_handles_without_paths() {
        assert_eq!(
            targets("ping @someone please", IncludeSyntax::ClaudeAtInclude),
            Vec::<String>::new()
        );
    }

    #[test]
    fn antigravity_links_skip_code() {
        let text = "Use @[style](docs/style.md)\n~~~\n@[x](nope.md)\n~~~\n`@[y](nope2.md)`\n";
        assert_eq!(
            targets(text, IncludeSyntax::AntigravityAtLink),
            vec!["docs/style.md"]
        );
    }

    #[test]
    fn masks_double_backtick_spans() {
        assert_eq!(
            mask_inline_code("a ``b ` c`` d"),
            format!("a{}d", " ".repeat(11))
        );
    }
}
