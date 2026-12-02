use crate::arithmetic::{EXPRESSION_LENGTH_MAX, evaluate};
use crate::number_format::format_number;

pub const TRAILING_OPERATORS: [char; 7] = ['+', '-', '*', '/', '^', '\u{00D7}', '\u{00F7}'];

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub value: f64,
    pub text: String,
}

#[must_use]
pub fn complete_prefix(expression: &str) -> Option<&str> {
    let prefix = expression
        .trim_end_matches(|character: char| {
            TRAILING_OPERATORS.contains(&character) || character.is_whitespace()
        })
        .trim_end();
    let partial = !prefix.is_empty() && prefix.len() < expression.trim_end().len();
    assert!(
        prefix.len() <= expression.len(),
        "a prefix is part of the expression"
    );
    if partial {
        assert!(
            expression.starts_with(prefix),
            "the prefix leads the expression"
        );
    }
    partial.then_some(prefix)
}

#[must_use]
pub fn calculate(query: &str) -> Option<Answer> {
    let trimmed = query.trim();
    if trimmed.is_empty() || trimmed.len() > EXPRESSION_LENGTH_MAX {
        return None;
    }
    let evaluation = match evaluate(trimmed) {
        Some(evaluation) if evaluation.operation_count > 0 => evaluation,
        Some(_) => return None,
        None => {
            let prefix = complete_prefix(trimmed)?;
            let evaluation = evaluate(prefix)?;
            let numeral = prefix
                .chars()
                .all(|character| character.is_ascii_digit() || character == '.');
            if evaluation.operation_count == 0 && !numeral {
                return None;
            }
            evaluation
        }
    };
    let answer = Answer {
        value: evaluation.value,
        text: format_number(evaluation.value),
    };
    assert!(answer.value.is_finite(), "an answer is finite");
    assert!(!answer.text.is_empty(), "an answer has text");
    Some(answer)
}
