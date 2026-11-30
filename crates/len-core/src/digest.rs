//! Content digests. An artifact, a record and the inputs of a run are each
//! identified by the SHA-256 of their bytes, written `sha256:<hex>` (LEN-0007).

use sha2::{Digest, Sha256};

/// The digest of `bytes`, as `sha256:<64 hex digits>`.
pub fn sha256(bytes: &[u8]) -> String {
    let mut text = String::from("sha256:");
    for byte in Sha256::digest(bytes) {
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

/// The hex digits of a digest written `sha256:<hex>`, if it is one.
pub fn hex(digest: &str) -> Option<&str> {
    let hex = digest.strip_prefix("sha256:")?;
    (hex.len() == 64
        && hex
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
    .then_some(hex)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digests_are_sha256() {
        // The published test vector for the empty input.
        assert_eq!(
            sha256(b""),
            "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert!(hex(&sha256(b"abc")).is_some());
        assert!(hex("sha256:abc").is_none());
        assert!(hex("md5:e3b0").is_none());
    }
}
