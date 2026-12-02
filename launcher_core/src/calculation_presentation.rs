use crate::number_words::{spelled_number, title_case};

pub const SECTION_TITLE: &str = "Calculator";
pub const CONNECTOR_WORDS: [&str; 4] = ["in", "to", "as", "of"];
pub const OPERATOR_CHARACTERS: [char; 7] = ['+', '-', '\u{00D7}', '\u{00F7}', '^', '(', ')'];
pub const ARITHMETIC_OPERATORS: [char; 5] = ['+', '-', '\u{00D7}', '\u{00F7}', '^'];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalculationSegment {
    pub text: String,
    pub is_operator: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CharacterClass {
    Operand,
    Symbol,
    Letter,
    Space,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalculationPresentation {
    pub expression_segments: Vec<CalculationSegment>,
    pub answer_text: String,
    pub operation_label: String,
    pub answer_label: String,
}

#[must_use]
pub fn display_expression(expression: &str) -> String {
    let display = expression.replace('*', "\u{00D7}").replace('/', "\u{00F7}");
    assert!(!display.contains('*'), "no asterisk is shown");
    assert_eq!(
        display.chars().count(),
        expression.chars().count(),
        "each character maps to one character"
    );
    display
}

#[must_use]
pub fn character_class(character: char) -> CharacterClass {
    let class = if OPERATOR_CHARACTERS.contains(&character) {
        CharacterClass::Symbol
    } else if character.is_whitespace() {
        CharacterClass::Space
    } else if character.is_alphabetic() {
        CharacterClass::Letter
    } else {
        CharacterClass::Operand
    };
    assert!(
        class != CharacterClass::Symbol || !character.is_ascii_digit(),
        "a digit is not an operator"
    );
    assert!(
        class != CharacterClass::Letter || character.is_alphabetic(),
        "a letter class holds letters"
    );
    class
}

fn character_runs(display: &str) -> Vec<(String, CharacterClass)> {
    let mut runs: Vec<(String, CharacterClass)> = Vec::new();
    for character in display.chars() {
        let class = character_class(character);
        match runs.last_mut() {
            Some((text, last)) if *last == class && class != CharacterClass::Symbol => {
                text.push(character);
            }
            _ => runs.push((character.to_string(), class)),
        }
    }
    assert!(
        runs.len() <= display.chars().count(),
        "a run holds one character at least"
    );
    assert!(
        runs.iter().all(|(text, _)| !text.is_empty()),
        "a run has text"
    );
    runs
}

#[must_use]
pub fn segments(display: &str) -> Vec<CalculationSegment> {
    let runs = character_runs(display);
    let mut result: Vec<CalculationSegment> = Vec::new();
    for (text, class) in &runs {
        let is_operator = *class == CharacterClass::Symbol
            || (*class == CharacterClass::Letter
                && CONNECTOR_WORDS.contains(&text.to_lowercase().as_str()));
        match result.last_mut() {
            Some(last) if last.is_operator == is_operator => last.text.push_str(text),
            _ => result.push(CalculationSegment {
                text: text.clone(),
                is_operator,
            }),
        }
    }
    let joined: String = result.iter().map(|segment| segment.text.as_str()).collect();
    assert_eq!(joined, display, "the segments keep every character");
    assert!(result.len() <= runs.len(), "merging never adds segments");
    result
}

#[must_use]
pub fn operation_label(display: &str) -> String {
    let mut operators: Vec<char> = display
        .chars()
        .filter(|character| ARITHMETIC_OPERATORS.contains(character))
        .collect();
    operators.sort_unstable();
    operators.dedup();
    let ends_with_operator = display
        .trim_end()
        .ends_with(|character| ARITHMETIC_OPERATORS.contains(&character));
    let label = if display.contains('%') {
        "Percentage"
    } else if display.contains('(') || operators.len() != 1 || ends_with_operator {
        "Expression"
    } else {
        match operators[0] {
            '\u{00D7}' => "Product",
            '\u{00F7}' => "Quotient",
            '+' => "Sum",
            '-' => "Difference",
            '^' => "Power",
            _ => "Expression",
        }
    };
    assert!(!label.is_empty(), "an operation has a label");
    assert!(
        operators.len() <= ARITHMETIC_OPERATORS.len(),
        "five operators are known"
    );
    label.to_owned()
}

#[must_use]
pub fn is_plain_number(answer: &str) -> bool {
    let digits = answer.strip_prefix('-').unwrap_or(answer);
    let point_count = digits.bytes().filter(|byte| *byte == b'.').count();
    let plain = !digits.is_empty()
        && digits
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
        && point_count <= 1
        && !digits.starts_with('.')
        && !digits.ends_with('.');
    assert!(
        answer.len() - digits.len() <= 1,
        "a number has one sign at most"
    );
    if plain {
        assert!(!digits.is_empty(), "a plain number has digits");
    }
    plain
}

#[must_use]
pub fn grouped_answer(answer: &str) -> String {
    assert!(!answer.is_empty(), "an answer has text");
    if !is_plain_number(answer) {
        return answer.to_owned();
    }
    let (sign, unsigned) = match answer.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", answer),
    };
    let (integer, fraction) = match unsigned.split_once('.') {
        Some((integer, fraction)) => (integer, format!(".{fraction}")),
        None => (unsigned, String::new()),
    };
    let digits: Vec<char> = integer.chars().collect();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (offset, digit) in digits.iter().enumerate() {
        if offset > 0 && (digits.len() - offset).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(*digit);
    }
    let result = format!("{sign}{grouped}{fraction}");
    assert_eq!(
        result.replace(',', ""),
        answer,
        "grouping only adds separators"
    );
    assert!(
        result.len() >= answer.len(),
        "grouping never removes characters"
    );
    result
}

#[must_use]
pub fn spelled_answer(answer: &str) -> String {
    assert!(!answer.is_empty(), "an answer has text");
    if !is_plain_number(answer) {
        return answer.to_owned();
    }
    let result =
        spelled_number(answer).map_or_else(|| answer.to_owned(), |words| title_case(&words));
    assert!(!result.is_empty(), "a spelled number has words");
    result
}

#[must_use]
pub fn calculation_presentation(expression: &str, answer: &str) -> CalculationPresentation {
    assert!(!answer.is_empty(), "an answer has text");
    let display = display_expression(expression);
    let presentation = CalculationPresentation {
        expression_segments: segments(&display),
        answer_text: grouped_answer(answer),
        operation_label: operation_label(&display),
        answer_label: spelled_answer(answer),
    };
    assert!(!presentation.answer_text.is_empty(), "the answer is shown");
    assert!(
        !presentation.operation_label.is_empty(),
        "both chips have text"
    );
    assert!(
        !presentation.answer_label.is_empty(),
        "both chips have text"
    );
    presentation
}
