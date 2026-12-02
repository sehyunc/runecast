pub const FRACTION_DIGITS_MAX: usize = 10;
pub const PLAIN_MAGNITUDE_MAX: f64 = 1e15;
pub const PLAIN_MAGNITUDE_MIN: f64 = 1e-9;
const _: () = assert!(
    PLAIN_MAGNITUDE_MIN < PLAIN_MAGNITUDE_MAX,
    "the plain notation covers a range of magnitudes"
);

fn trim_fraction(text: &str) -> String {
    assert!(!text.is_empty(), "a number has digits");
    let trimmed = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        text
    };
    assert!(!trimmed.is_empty(), "trimming keeps the integer part");
    trimmed.to_owned()
}

#[must_use]
pub fn format_number(value: f64) -> String {
    assert!(value.is_finite(), "only finite numbers have a text form");
    let magnitude = value.abs();
    let text = if magnitude == 0.0 {
        "0".to_owned()
    } else if !(PLAIN_MAGNITUDE_MIN..PLAIN_MAGNITUDE_MAX).contains(&magnitude) {
        format!("{value:e}")
    } else {
        let fixed = trim_fraction(&format!("{value:.FRACTION_DIGITS_MAX$}"));
        if fixed == "-0" { "0".to_owned() } else { fixed }
    };
    assert!(!text.is_empty(), "the text has digits");
    assert!(text != "-0", "negative zero prints as zero");
    text
}
