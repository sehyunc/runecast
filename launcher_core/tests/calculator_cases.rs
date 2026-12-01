use launcher_core::arithmetic::evaluate;
use launcher_core::calculation_presentation::calculation_presentation;
use launcher_core::calculator::{Answer, calculate};
use launcher_core::number_format::format_number;

const SUITE_ARITHMETIC: [(&str, &str); 6] = [
    ("12*7+3", "87"),
    ("(15+5)/4", "5"),
    ("2^10", "1024"),
    ("1.5*3.2", "4.8"),
    ("240 + 15%", "276"),
    ("15% of 240", "36"),
];

const EXTRA_ARITHMETIC: [(&str, &str); 12] = [
    ("sqrt(144)", "12"),
    ("log(1000)", "3"),
    ("-2^2", "-4"),
    ("2^3^2", "512"),
    ("10 - 2 - 3", "5"),
    ("100 / 8", "12.5"),
    ("240 - 15%", "204"),
    ("50%", "0.5"),
    ("2 x 3", "6"),
    ("3 \u{00D7} 4", "12"),
    ("1,000 + 1", "1001"),
    ("-(3+4)*2", "-14"),
];

const NOT_EXPRESSIONS: [&str; 14] = [
    "",
    "42",
    "safari",
    "fb",
    "time machine",
    "notes",
    "(1+2",
    "1/0",
    "2..3",
    "dcm",
    "e",
    "e-",
    "+",
    "safari+",
];

const PARTIAL_EXPRESSIONS: [(&str, &str, &str); 4] = [
    ("12*", "12", "Expression"),
    ("12*7+", "84", "Expression"),
    ("1+", "1", "Expression"),
    ("2^3 - ", "8", "Expression"),
];

fn answer(query: &str) -> Option<Answer> {
    calculate(query)
}

#[test]
fn suite_arithmetic_queries_give_the_expected_text() {
    for (query, expected) in SUITE_ARITHMETIC {
        let result = answer(query).unwrap_or_else(|| panic!("`{query}` is an expression"));
        assert_eq!(result.text, expected, "query `{query}`");
    }
}

#[test]
fn extra_arithmetic_queries_give_the_expected_text() {
    for (query, expected) in EXTRA_ARITHMETIC {
        let result = answer(query).unwrap_or_else(|| panic!("`{query}` is an expression"));
        assert_eq!(result.text, expected, "query `{query}`");
    }
}

#[test]
fn a_trailing_operator_shows_the_answer_of_the_complete_prefix() {
    for (query, expected, label) in PARTIAL_EXPRESSIONS {
        let result = answer(query).unwrap_or_else(|| panic!("`{query}` has a complete prefix"));
        assert_eq!(result.text, expected, "query `{query}`");
        let presentation = calculation_presentation(query, &result.text);
        assert_eq!(presentation.operation_label, label, "query `{query}`");
    }
}

#[test]
fn plain_words_and_broken_input_are_not_calculations() {
    for query in NOT_EXPRESSIONS {
        assert_eq!(answer(query), None, "query `{query}`");
    }
}

#[test]
fn number_text_has_no_trailing_zeros_and_no_negative_zero() {
    assert_eq!(format_number(0.1 + 0.2), "0.3");
    assert_eq!(format_number(-0.0), "0");
    assert_eq!(format_number(1.0 / 3.0), "0.3333333333");
    assert_eq!(format_number(2e20), "2e20");
}

#[test]
fn evaluation_counts_operations() {
    assert_eq!(evaluate("42").expect("a number").operation_count, 0);
    assert_eq!(evaluate("1+2*3").expect("an expression").operation_count, 2);
}

#[test]
fn currency_queries_are_not_calculations() {
    for query in [
        "100 usd in eur",
        "50 eur in gbp",
        "10000 jpy to usd",
        "2*50 USD as EUR",
    ] {
        assert_eq!(answer(query), None, "query `{query}`");
    }
}
