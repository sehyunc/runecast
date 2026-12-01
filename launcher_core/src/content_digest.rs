pub const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[must_use]
pub fn fnv1a_digest(kind_tag: u8, bytes: &[u8]) -> u64 {
    let mut state = FNV_OFFSET_BASIS;
    state ^= u64::from(kind_tag);
    state = state.wrapping_mul(FNV_PRIME);
    for byte in bytes {
        state ^= u64::from(*byte);
        state = state.wrapping_mul(FNV_PRIME);
    }
    assert!(
        state != FNV_OFFSET_BASIS || bytes.is_empty(),
        "the digest mixes the bytes"
    );
    assert!(bytes.len() < usize::MAX, "the input is bounded");
    state
}

#[must_use]
pub fn digest_text(digest: u64) -> String {
    let text = format!("{digest:016x}");
    assert_eq!(text.len(), 16, "a digest has sixteen hexadecimal digits");
    assert!(
        text.chars().all(|character| character.is_ascii_hexdigit()),
        "hexadecimal"
    );
    text
}

#[must_use]
pub fn parse_digest_text(text: &str) -> Option<u64> {
    if text.len() != 16 || !text.chars().all(|character| character.is_ascii_hexdigit()) {
        return None;
    }
    let digest = u64::from_str_radix(text, 16).ok()?;
    assert_eq!(
        digest_text(digest),
        text.to_ascii_lowercase(),
        "the text form round trips"
    );
    assert!(text.is_ascii(), "a digest text is ASCII");
    Some(digest)
}
