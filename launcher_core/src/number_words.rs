pub const UNIT_WORDS: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];

pub const TENS_WORDS: [&str; 10] = [
    "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

pub const SCALE_WORDS: [&str; 5] = ["", "thousand", "million", "billion", "trillion"];

pub const INTEGER_DIGIT_COUNT_MAX: usize = 15;

fn index_of(value: u64) -> usize {
    assert!(value < 1000, "a digit group is below one thousand");
    let index = usize::try_from(value).expect("a digit group fits a usize");
    assert!(index < 1000, "the index keeps the value");
    index
}

#[must_use]
pub fn group_words(value: u64) -> String {
    assert!(value > 0, "an empty group has no words");
    assert!(value < 1000, "a group is below one thousand");
    let hundreds = value / 100;
    let rest = value % 100;
    let mut words: Vec<String> = Vec::new();
    if hundreds > 0 {
        words.push(format!("{} hundred", UNIT_WORDS[index_of(hundreds)]));
    }
    if rest >= 20 {
        let tens = TENS_WORDS[index_of(rest / 10)];
        if rest.is_multiple_of(10) {
            words.push(tens.to_owned());
        } else {
            words.push(format!("{tens}-{}", UNIT_WORDS[index_of(rest % 10)]));
        }
    } else if rest > 0 {
        words.push(UNIT_WORDS[index_of(rest)].to_owned());
    }
    words.join(" ")
}

#[must_use]
pub fn integer_words(value: u64) -> String {
    assert!(
        value < 10u64.pow(15),
        "the integer has fifteen digits at most"
    );
    if value == 0 {
        return UNIT_WORDS[0].to_owned();
    }
    let mut groups: Vec<String> = Vec::new();
    let mut remaining = value;
    let mut scale = 0;
    while remaining > 0 && scale < SCALE_WORDS.len() {
        let group = remaining % 1000;
        if group > 0 {
            let words = group_words(group);
            if scale == 0 {
                groups.push(words);
            } else {
                groups.push(format!("{words} {}", SCALE_WORDS[scale]));
            }
        }
        remaining /= 1000;
        scale += 1;
    }
    assert!(remaining == 0, "every group has a scale word");
    groups.reverse();
    let text = groups.join(" ");
    assert!(!text.is_empty(), "a number has words");
    text
}

#[must_use]
pub fn spelled_number(text: &str) -> Option<String> {
    let (negative, unsigned) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (integer_text, fraction_text) = match unsigned.split_once('.') {
        Some((integer, fraction)) => (integer, Some(fraction)),
        None => (unsigned, None),
    };
    let valid_digits =
        |digits: &str| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    if !valid_digits(integer_text) || integer_text.len() > INTEGER_DIGIT_COUNT_MAX {
        return None;
    }
    if fraction_text.is_some_and(|fraction| !valid_digits(fraction)) {
        return None;
    }
    let integer: u64 = integer_text.parse().ok()?;
    let mut words = integer_words(integer);
    if let Some(fraction) = fraction_text {
        let digits: Vec<&str> = fraction
            .bytes()
            .map(|digit| UNIT_WORDS[usize::from(digit - b'0')])
            .collect();
        words = format!("{words} point {}", digits.join(" "));
    }
    if negative {
        words = format!("minus {words}");
    }
    assert!(!words.is_empty(), "a spelled number has words");
    assert!(words.is_ascii(), "the words are ASCII");
    Some(words)
}

#[must_use]
pub fn title_case(words: &str) -> String {
    let mut result = String::with_capacity(words.len());
    let mut starts_word = true;
    for character in words.chars() {
        if starts_word {
            result.extend(character.to_uppercase());
        } else {
            result.push(character);
        }
        starts_word = character == ' ' || character == '-';
    }
    assert!(
        result.chars().count() >= words.chars().count(),
        "title case keeps every character"
    );
    assert!(
        result.to_lowercase() == words.to_lowercase(),
        "title case changes only the case"
    );
    result
}
