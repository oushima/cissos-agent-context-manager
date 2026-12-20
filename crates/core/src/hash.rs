//! LF normalization and SHA-256 hashing.

use std::borrow::Cow;

use sha2::{Digest, Sha256};

use crate::types::Sha256Hex;

/// Normalize `\r\n` and lone `\r` to `\n`.
pub fn normalize_lf(text: &str) -> Cow<'_, str> {
    if text.contains('\r') {
        Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        Cow::Borrowed(text)
    }
}

/// SHA-256 of raw bytes.
pub fn sha256_bytes(bytes: &[u8]) -> Sha256Hex {
    Sha256Hex::from_digest_bytes(&Sha256::digest(bytes))
}

/// SHA-256 of LF-normalized text (used for every `.md` file).
pub fn sha256_text_lf(text: &str) -> Sha256Hex {
    sha256_bytes(normalize_lf(text).as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_digest_matches_known_value() {
        assert_eq!(
            sha256_bytes(b"").as_str(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn crlf_and_lf_hash_identically() {
        assert_eq!(sha256_text_lf("a\r\nb\rc\n"), sha256_text_lf("a\nb\nc\n"));
    }
}
