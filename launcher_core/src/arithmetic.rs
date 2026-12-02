pub const EXPRESSION_LENGTH_MAX: usize = 512;
pub const TOKEN_COUNT_MAX: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Function {
    SquareRoot,
    Logarithm,
    NaturalLogarithm,
    Absolute,
    Sine,
    Cosine,
    Tangent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
    PercentOf,
    Negate,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Token {
    Number(f64),
    Operator(Operator),
    Percent,
    Function(Function),
    OpenParenthesis,
    CloseParenthesis,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum RpnItem {
    Number(f64),
    Operator(Operator),
    Percent,
    Function(Function),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum StackItem {
    Operator(Operator),
    Function(Function),
    OpenParenthesis,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Operand {
    magnitude: f64,
    is_percent: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Evaluation {
    pub value: f64,
    pub operation_count: usize,
}

fn word_token(word: &str) -> Option<Token> {
    assert!(!word.is_empty(), "a word has letters");
    let token = match word {
        "sqrt" => Token::Function(Function::SquareRoot),
        "log" => Token::Function(Function::Logarithm),
        "ln" => Token::Function(Function::NaturalLogarithm),
        "abs" => Token::Function(Function::Absolute),
        "sin" => Token::Function(Function::Sine),
        "cos" => Token::Function(Function::Cosine),
        "tan" => Token::Function(Function::Tangent),
        "of" => Token::Operator(Operator::PercentOf),
        "pi" => Token::Number(std::f64::consts::PI),
        "e" => Token::Number(std::f64::consts::E),
        _ => return None,
    };
    assert!(
        word.chars().all(|character| character.is_ascii_lowercase()),
        "words are lowercase"
    );
    Some(token)
}

fn symbol_token(character: char) -> Option<Token> {
    let token = match character {
        '+' => Token::Operator(Operator::Add),
        '-' | '\u{2212}' => Token::Operator(Operator::Subtract),
        '*' | 'x' | '\u{00D7}' => Token::Operator(Operator::Multiply),
        '/' | '\u{00F7}' => Token::Operator(Operator::Divide),
        '^' => Token::Operator(Operator::Power),
        '%' => Token::Percent,
        '(' => Token::OpenParenthesis,
        ')' => Token::CloseParenthesis,
        _ => return None,
    };
    assert!(!character.is_ascii_digit(), "a symbol is not a digit");
    assert!(!character.is_whitespace(), "a symbol is not a space");
    Some(token)
}

fn expects_operand(previous: Option<&Token>) -> bool {
    let expects = matches!(
        previous,
        None | Some(Token::Operator(_) | Token::OpenParenthesis | Token::Function(_))
    );
    if expects {
        assert!(
            !matches!(previous, Some(Token::Number(_))),
            "a number ends an operand"
        );
        assert!(
            !matches!(previous, Some(Token::Percent)),
            "a percent ends an operand"
        );
    }
    expects
}

fn is_group_separator(characters: &[char], position: usize) -> bool {
    assert!(
        position < characters.len(),
        "the separator is inside the text"
    );
    let digits = (1..=3).all(|offset| {
        characters
            .get(position + offset)
            .is_some_and(char::is_ascii_digit)
    });
    let ends = !characters
        .get(position + 4)
        .is_some_and(char::is_ascii_digit);
    let preceded = position > 0 && characters[position - 1].is_ascii_digit();
    if digits && ends && preceded {
        assert!(characters[position] == ',', "a comma groups");
    }
    digits && ends && preceded
}

fn scan_number(characters: &[char], start: usize) -> Option<(f64, usize)> {
    assert!(start < characters.len(), "the scan starts inside the text");
    let mut end = start;
    let mut dot_count = 0;
    let mut text = String::new();
    while end < characters.len() {
        let character = characters[end];
        if character == ',' && dot_count == 0 && is_group_separator(characters, end) {
            end += 1;
            continue;
        }
        if !character.is_ascii_digit() && character != '.' {
            break;
        }
        if character == '.' {
            dot_count += 1;
        }
        text.push(character);
        end += 1;
    }
    assert!(
        end > start || !characters[start].is_ascii_digit(),
        "a digit starts a number"
    );
    if dot_count > 1 || text == "." {
        return None;
    }
    text.parse::<f64>().ok().map(|value| (value, end))
}

fn scan_word(characters: &[char], start: usize) -> (String, usize) {
    assert!(start < characters.len(), "the scan starts inside the text");
    let mut end = start;
    while end < characters.len() && characters[end].is_ascii_alphabetic() {
        end += 1;
    }
    let word: String = characters[start..end]
        .iter()
        .collect::<String>()
        .to_lowercase();
    assert!(end > start, "a word has a letter");
    (word, end)
}

#[must_use]
pub fn tokenize(text: &str) -> Option<Vec<Token>> {
    if text.len() > EXPRESSION_LENGTH_MAX {
        return None;
    }
    let characters: Vec<char> = text.chars().collect();
    let mut tokens: Vec<Token> = Vec::new();
    let mut index = 0;
    while index < characters.len() && tokens.len() < TOKEN_COUNT_MAX {
        let character = characters[index];
        if character.is_whitespace() || character == ',' {
            index += 1;
        } else if character.is_ascii_digit() || character == '.' {
            let (value, end) = scan_number(&characters, index)?;
            tokens.push(Token::Number(value));
            index = end;
        } else if character.is_ascii_alphabetic() && character != 'x' {
            let (word, end) = scan_word(&characters, index);
            tokens.push(word_token(&word)?);
            index = end;
        } else {
            let mut token = symbol_token(character)?;
            if token == Token::Operator(Operator::Subtract) && expects_operand(tokens.last()) {
                token = Token::Operator(Operator::Negate);
            }
            tokens.push(token);
            index += 1;
        }
    }
    if index < characters.len() {
        return None;
    }
    assert!(
        tokens.len() <= TOKEN_COUNT_MAX,
        "the token list stays bounded"
    );
    assert!(index == characters.len(), "the scan consumed the text");
    Some(tokens)
}

fn precedence(operator: Operator) -> u8 {
    let level = match operator {
        Operator::Add | Operator::Subtract => 1,
        Operator::Multiply | Operator::Divide | Operator::PercentOf => 2,
        Operator::Negate => 3,
        Operator::Power => 4,
    };
    assert!(level >= 1, "each operator binds");
    assert!(level <= 4, "power binds tightest");
    level
}

fn is_right_associative(operator: Operator) -> bool {
    let right = matches!(operator, Operator::Power | Operator::Negate);
    if right {
        assert!(
            precedence(operator) >= 3,
            "only tight operators associate right"
        );
    }
    assert!(
        right || precedence(operator) <= 2,
        "loose operators associate left"
    );
    right
}

fn pops_before(top: StackItem, incoming: Operator) -> bool {
    let pops = match top {
        StackItem::Function(_) => true,
        StackItem::OpenParenthesis => false,
        StackItem::Operator(Operator::Negate) if incoming == Operator::Power => false,
        StackItem::Operator(operator) => {
            let top_level = precedence(operator);
            let incoming_level = precedence(incoming);
            top_level > incoming_level
                || (top_level == incoming_level && !is_right_associative(incoming))
        }
    };
    if pops {
        assert!(
            top != StackItem::OpenParenthesis,
            "a parenthesis waits for its pair"
        );
    }
    assert!(precedence(incoming) >= 1, "the incoming operator binds");
    pops
}

fn stack_to_rpn(item: StackItem) -> Option<RpnItem> {
    let converted = match item {
        StackItem::Operator(operator) => Some(RpnItem::Operator(operator)),
        StackItem::Function(function) => Some(RpnItem::Function(function)),
        StackItem::OpenParenthesis => None,
    };
    assert!(
        converted.is_some() || item == StackItem::OpenParenthesis,
        "only parentheses fail"
    );
    assert!(
        converted != Some(RpnItem::Percent),
        "percent never waits on the stack"
    );
    converted
}

fn close_parenthesis(stack: &mut Vec<StackItem>, output: &mut Vec<RpnItem>) -> Option<()> {
    assert!(stack.len() <= TOKEN_COUNT_MAX, "the stack stays bounded");
    let mut found = false;
    while let Some(top) = stack.pop() {
        if top == StackItem::OpenParenthesis {
            found = true;
            break;
        }
        output.push(stack_to_rpn(top)?);
    }
    if !found {
        return None;
    }
    if let Some(StackItem::Function(function)) = stack.last().copied() {
        stack.pop();
        output.push(RpnItem::Function(function));
    }
    assert!(
        output.len() <= 2 * TOKEN_COUNT_MAX,
        "the output stays bounded"
    );
    Some(())
}

fn to_rpn(tokens: &[Token]) -> Option<Vec<RpnItem>> {
    assert!(
        tokens.len() <= TOKEN_COUNT_MAX,
        "the token list stays bounded"
    );
    let mut output: Vec<RpnItem> = Vec::with_capacity(tokens.len());
    let mut stack: Vec<StackItem> = Vec::new();
    for token in tokens {
        match *token {
            Token::Number(value) => output.push(RpnItem::Number(value)),
            Token::Percent => output.push(RpnItem::Percent),
            Token::Function(function) => stack.push(StackItem::Function(function)),
            Token::OpenParenthesis => stack.push(StackItem::OpenParenthesis),
            Token::CloseParenthesis => close_parenthesis(&mut stack, &mut output)?,
            Token::Operator(operator) => {
                while let Some(&top) = stack.last() {
                    if operator == Operator::Negate || !pops_before(top, operator) {
                        break;
                    }
                    stack.pop();
                    output.push(stack_to_rpn(top)?);
                }
                stack.push(StackItem::Operator(operator));
            }
        }
    }
    while let Some(top) = stack.pop() {
        output.push(stack_to_rpn(top)?);
    }
    assert!(stack.is_empty(), "every stacked item reaches the output");
    assert!(
        output.len() <= tokens.len(),
        "parentheses do not reach the output"
    );
    Some(output)
}

fn apply_function(function: Function, argument: f64) -> f64 {
    assert!(argument.is_finite(), "a function argument is finite");
    let value = match function {
        Function::SquareRoot => argument.sqrt(),
        Function::Logarithm => argument.log10(),
        Function::NaturalLogarithm => argument.ln(),
        Function::Absolute => argument.abs(),
        Function::Sine => argument.sin(),
        Function::Cosine => argument.cos(),
        Function::Tangent => argument.tan(),
    };
    assert!(
        function != Function::Absolute || value >= 0.0,
        "an absolute value is positive"
    );
    value
}

fn apply_binary(operator: Operator, left: Operand, right: Operand) -> f64 {
    assert!(operator != Operator::Negate, "negate takes one operand");
    let left_value = left.magnitude;
    let right_value = right.magnitude;
    let value = match (operator, right.is_percent) {
        (Operator::Add, true) => left_value * (1.0 + right_value),
        (Operator::Subtract, true) => left_value * (1.0 - right_value),
        (Operator::Add, false) => left_value + right_value,
        (Operator::Subtract, false) => left_value - right_value,
        (Operator::Multiply | Operator::PercentOf, _) => left_value * right_value,
        (Operator::Divide, _) => left_value / right_value,
        (Operator::Power | Operator::Negate, _) => left_value.powf(right_value),
    };
    assert!(precedence(operator) <= 4, "the operator is binary");
    value
}

fn evaluate_rpn(items: &[RpnItem]) -> Option<f64> {
    assert!(items.len() <= TOKEN_COUNT_MAX, "the program stays bounded");
    let mut stack: Vec<Operand> = Vec::with_capacity(items.len());
    for item in items {
        let operand = match *item {
            RpnItem::Number(value) => Operand {
                magnitude: value,
                is_percent: false,
            },
            RpnItem::Percent => {
                let inner = stack.pop()?;
                Operand {
                    magnitude: inner.magnitude / 100.0,
                    is_percent: true,
                }
            }
            RpnItem::Function(function) => Operand {
                magnitude: apply_function(function, stack.pop()?.magnitude),
                is_percent: false,
            },
            RpnItem::Operator(Operator::Negate) => Operand {
                magnitude: -stack.pop()?.magnitude,
                is_percent: false,
            },
            RpnItem::Operator(operator) => {
                let right = stack.pop()?;
                let left = stack.pop()?;
                Operand {
                    magnitude: apply_binary(operator, left, right),
                    is_percent: false,
                }
            }
        };
        if !operand.magnitude.is_finite() {
            return None;
        }
        stack.push(operand);
    }
    assert!(
        stack.len() <= items.len(),
        "the stack never outgrows the program"
    );
    if stack.len() != 1 {
        return None;
    }
    stack.pop().map(|operand| operand.magnitude)
}

#[must_use]
pub fn evaluate(text: &str) -> Option<Evaluation> {
    let tokens = tokenize(text)?;
    if tokens.is_empty() {
        return None;
    }
    let operation_count = tokens
        .iter()
        .filter(|token| {
            matches!(
                token,
                Token::Operator(_) | Token::Percent | Token::Function(_)
            )
        })
        .count();
    let program = to_rpn(&tokens)?;
    let value = evaluate_rpn(&program)?;
    assert!(value.is_finite(), "a result is finite");
    assert!(operation_count <= tokens.len(), "operations are tokens");
    Some(Evaluation {
        value,
        operation_count,
    })
}
