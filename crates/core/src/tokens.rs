//! Deterministic, dependency-free byte and CJK-aware token estimator.
//!
//! Estimates are labelled `est_tokens` everywhere; they are never exact
//! tokenizer counts.

/// Exact byte size plus estimated token count of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TokenEstimate {
    /// Exact UTF-8 byte length.
    pub bytes: u64,
    /// Deterministic token estimate.
    pub est_tokens: u64,
}

fn is_cjk(c: char) -> bool {
    matches!(
        u32::from(c),
        0x4E00..=0x9FFF      // CJK Unified Ideographs
        | 0x3400..=0x4DBF    // CJK Extension A
        | 0x3040..=0x309F    // Hiragana
        | 0x30A0..=0x30FF    // Katakana
        | 0xAC00..=0xD7AF    // Hangul syllables
        | 0x3000..=0x303F    // CJK symbols & punctuation
        | 0xFF00..=0xFFEF // Halfwidth & fullwidth forms
    )
}

/// Estimate tokens: `cjk_chars + ceil(other_bytes / 4)`.
pub fn estimate_tokens(text: &str) -> u64 {
    estimate(text).est_tokens
}

/// Exact bytes and estimated tokens for `text`.
pub fn estimate(text: &str) -> TokenEstimate {
    let mut cjk_chars: u64 = 0;
    let mut cjk_bytes: u64 = 0;
    for c in text.chars() {
        if is_cjk(c) {
            cjk_chars += 1;
            cjk_bytes += c.len_utf8() as u64;
        }
    }
    let total = text.len() as u64;
    let other_bytes = total - cjk_bytes;
    TokenEstimate {
        bytes: total,
        est_tokens: cjk_chars + other_bytes.div_ceil(4),
    }
}

/// Longest prefix of `text` that is at most `max_bytes` long and ends on a
/// `char` boundary.
pub fn prefix_within(text: &str, max_bytes: usize) -> &str {
    if max_bytes >= text.len() {
        return text;
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text.get(..end).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_rounds_up_per_four_bytes() {
        assert_eq!(estimate_tokens(""), 0);
        assert_eq!(estimate_tokens("abcd"), 1);
        assert_eq!(estimate_tokens("abcde"), 2);
        assert_eq!(estimate("hello world").bytes, 11);
    }

    #[test]
    fn japanese_and_chinese_count_per_character() {
        // 7 kana/kanji (3 bytes each) => 7 tokens, 21 bytes.
        let ja = estimate("日本語のテキス");
        assert_eq!(ja.bytes, 21);
        assert_eq!(ja.est_tokens, 7);
        // Mixed: 2 CJK chars + "ab" (2 bytes => 1 token).
        assert_eq!(estimate_tokens("中文ab"), 3);
        // Fullwidth punctuation counts as CJK.
        assert_eq!(estimate_tokens("！"), 1);
    }

    #[test]
    fn cjk_weighting_exceeds_byte_quarter() {
        let text = "これは日本語の文章です。";
        let e = estimate(text);
        assert!(e.est_tokens > e.bytes.div_ceil(4));
        assert_eq!(e.est_tokens, estimate(text).est_tokens, "deterministic");
    }

    #[test]
    fn prefix_respects_char_boundaries() {
        assert_eq!(prefix_within("日本", 4), "日");
        assert_eq!(prefix_within("abc", 10), "abc");
        assert_eq!(prefix_within("abc", 0), "");
    }
}
