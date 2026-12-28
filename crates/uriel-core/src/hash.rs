//! Deterministic content hashing for deduplication and idempotency.

/// Compute a canonical Blake3 hex hash of text after collapsing ASCII whitespace.
#[must_use]
pub fn content_hash(text: &str) -> String {
    let mut hasher = blake3::Hasher::new();
    let mut first = true;
    for token in text.split_whitespace() {
        if !first {
            hasher.update(b" ");
        }
        hasher.update(token.as_bytes());
        first = false;
    }
    hasher.finalize().to_hex().to_string()
}

#[cfg(test)]
mod tests {
    use super::content_hash;

    #[test]
    fn normalizes_whitespace() {
        let a = content_hash("hello   world\n\tfrom uriel");
        let b = content_hash("hello world from uriel");
        assert_eq!(a, b);
    }

    #[test]
    fn distinguishes_content() {
        assert_ne!(content_hash("alpha"), content_hash("beta"));
    }
}
