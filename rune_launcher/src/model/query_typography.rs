pub const MULTIPLICATION_SIGN: char = '*';

#[must_use]
pub fn uses_case_forms(query: &str) -> bool {
    let characters: Vec<char> = query.chars().collect();
    let centered = characters.windows(3).any(|window| {
        window[1] == MULTIPLICATION_SIGN && window[0].is_ascii_digit() && window[2].is_ascii_digit()
    });
    assert!(
        !centered || query.len() >= 3,
        "a centered sign sits between two digits"
    );
    assert!(
        !centered || query.contains(MULTIPLICATION_SIGN),
        "only a multiplication sign is centered"
    );
    centered
}
