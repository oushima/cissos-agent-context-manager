//! Markdown YAML frontmatter splitting and typed parsing (`serde-saphyr`).

use serde::Deserialize;
use serde::de::DeserializeOwned;

/// Maximum accepted frontmatter size (parse budget on top of the parser's
/// own event budgets).
const MAX_FRONTMATTER_BYTES: usize = 64 * 1024;

/// A Markdown document split into optional YAML frontmatter and body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Split<'a> {
    /// Raw YAML between the `---` fences (without the fences).
    pub yaml: Option<&'a str>,
    /// Body after the closing fence (or the whole document).
    pub body: &'a str,
    /// Bytes occupied by the frontmatter block including both fences.
    pub frontmatter_bytes: usize,
}

/// Split `text` into frontmatter and body. A document has frontmatter only if
/// its first line is exactly `---` and a later line is `---` or `...`.
pub fn split(text: &str) -> Split<'_> {
    let bom = if text.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let doc = text.get(bom..).unwrap_or(text);
    let none = Split {
        yaml: None,
        body: text,
        frontmatter_bytes: 0,
    };
    let Some(first_end) = doc.find('\n') else {
        return none;
    };
    if doc[..first_end].trim_end() != "---" {
        return none;
    }
    let yaml_start = first_end + 1;
    let mut pos = yaml_start;
    while pos <= doc.len() {
        let line_end = doc[pos..].find('\n').map_or(doc.len(), |i| pos + i);
        let line = doc[pos..line_end].trim_end();
        if line == "---" || line == "..." {
            let body_start = (line_end + 1).min(doc.len());
            return Split {
                yaml: Some(&doc[yaml_start..pos]),
                body: &doc[body_start..],
                frontmatter_bytes: bom + body_start,
            };
        }
        if line_end >= doc.len() {
            break;
        }
        pos = line_end + 1;
    }
    none
}

/// Error parsing frontmatter.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum FrontmatterError {
    /// The YAML block is larger than the parse budget.
    #[error("frontmatter exceeds {MAX_FRONTMATTER_BYTES} bytes")]
    TooLarge,
    /// The YAML is malformed or has the wrong shape.
    #[error("malformed YAML frontmatter: {0}")]
    Malformed(String),
}

/// Parse YAML frontmatter into `T`. Empty frontmatter yields `T::default()`.
///
/// # Errors
/// Returns [`FrontmatterError`] for oversized or malformed YAML.
pub fn parse<T: DeserializeOwned + Default>(yaml: &str) -> Result<T, FrontmatterError> {
    if yaml.len() > MAX_FRONTMATTER_BYTES {
        return Err(FrontmatterError::TooLarge);
    }
    if yaml.trim().is_empty() {
        return Ok(T::default());
    }
    serde_saphyr::from_str::<Option<T>>(yaml)
        .map(Option::unwrap_or_default)
        .map_err(|e| {
            let msg = e.to_string();
            let first = msg.lines().next().unwrap_or("parse error").trim();
            FrontmatterError::Malformed(first.chars().take(160).collect())
        })
}

/// A YAML value that may be a single string or a list of strings.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum StringOrList {
    /// `key: "a, b"`.
    One(String),
    /// `key: [a, b]`.
    Many(Vec<String>),
}

impl StringOrList {
    /// Flatten into trimmed, non-empty items (single strings split on `,`).
    pub fn into_items(self) -> Vec<String> {
        let raw = match self {
            Self::One(s) => s.split(',').map(str::to_owned).collect(),
            Self::Many(v) => v,
        };
        raw.into_iter()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect()
    }
}

/// Agent-native rule frontmatter (Claude `paths:`, Antigravity `trigger:`).
/// Unknown keys are ignored.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct AgentRuleFrontmatter {
    /// Human description.
    pub description: Option<String>,
    /// Antigravity trigger (`always_on`, `glob`, `model_decision`, `manual`).
    pub trigger: Option<String>,
    /// Antigravity globs.
    pub globs: Option<StringOrList>,
    /// Claude conditional paths.
    pub paths: Option<StringOrList>,
}

/// `SKILL.md` frontmatter. Unknown keys are ignored.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct SkillFrontmatter {
    /// Skill name.
    pub name: Option<String>,
    /// Skill description (what the model sees).
    pub description: Option<String>,
    /// Claude: skill can only be invoked manually.
    #[serde(rename = "disable-model-invocation")]
    pub disable_model_invocation: Option<bool>,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn splits_frontmatter_and_body() {
        let s = split("---\nname: x\n---\nBody\n");
        assert_eq!(s.yaml, Some("name: x\n"));
        assert_eq!(s.body, "Body\n");
        assert_eq!(s.frontmatter_bytes, 16);
    }

    #[test]
    fn no_frontmatter_without_closing_fence() {
        let s = split("---\nname: x\nBody\n");
        assert_eq!(s.yaml, None);
        assert_eq!(s.body, "---\nname: x\nBody\n");
    }

    #[test]
    fn handles_crlf_and_bom() {
        let s = split("\u{feff}---\r\ndescription: d\r\n---\r\nBody");
        assert_eq!(s.yaml, Some("description: d\r\n"));
        assert_eq!(s.body, "Body");
    }

    #[test]
    fn parses_skill_frontmatter() {
        let fm: SkillFrontmatter =
            parse("name: demo\ndescription: Does things\ndisable-model-invocation: true\n")
                .unwrap();
        assert_eq!(fm.name.as_deref(), Some("demo"));
        assert_eq!(fm.disable_model_invocation, Some(true));
    }

    #[test]
    fn globs_accept_string_or_list() {
        let fm: AgentRuleFrontmatter = parse("trigger: glob\nglobs: \"*.rs, *.ts\"\n").unwrap();
        assert_eq!(fm.globs.unwrap().into_items(), vec!["*.rs", "*.ts"]);
        let fm: AgentRuleFrontmatter = parse("paths:\n  - \"src/**/*.rs\"\n").unwrap();
        assert_eq!(fm.paths.unwrap().into_items(), vec!["src/**/*.rs"]);
    }

    #[test]
    fn malformed_yaml_is_an_error_not_a_panic() {
        let err = parse::<SkillFrontmatter>("name: [unclosed\n").unwrap_err();
        assert!(matches!(err, FrontmatterError::Malformed(_)));
    }
}
