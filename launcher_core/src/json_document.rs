pub const DOCUMENT_BYTES_MAX: usize = 64 * 1024 * 1024;
pub const NESTING_DEPTH_MAX: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub enum JsonValue {
    Null,
    Boolean(bool),
    Number(f64),
    Text(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    #[must_use]
    pub fn member(&self, name: &str) -> Option<&JsonValue> {
        assert!(!name.is_empty(), "a member has a name");
        let JsonValue::Object(members) = self else {
            return None;
        };
        let found = members
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value);
        if found.is_some() {
            assert!(
                members.iter().any(|(key, _)| key == name),
                "a found member is listed"
            );
        }
        found
    }

    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        let text = match self {
            JsonValue::Text(text) => Some(text.as_str()),
            _ => None,
        };
        assert!(
            text.is_some() == matches!(self, JsonValue::Text(_)),
            "only text has text"
        );
        assert!(
            text.is_none_or(|text| text.len() < usize::MAX),
            "a text is bounded"
        );
        text
    }

    #[must_use]
    pub fn as_number(&self) -> Option<f64> {
        let number = match self {
            JsonValue::Number(number) => Some(*number),
            _ => None,
        };
        assert!(number.is_none_or(f64::is_finite), "a number is finite");
        assert!(
            number.is_some() == matches!(self, JsonValue::Number(_)),
            "only a number has a number"
        );
        number
    }

    #[must_use]
    pub fn as_array(&self) -> Option<&[JsonValue]> {
        let items = match self {
            JsonValue::Array(items) => Some(items.as_slice()),
            _ => None,
        };
        assert!(
            items.is_some() == matches!(self, JsonValue::Array(_)),
            "only an array has items"
        );
        assert!(
            items.is_none_or(|items| items.len() < usize::MAX),
            "a list is bounded"
        );
        items
    }

    #[must_use]
    pub fn as_object(&self) -> Option<&[(String, JsonValue)]> {
        let members = match self {
            JsonValue::Object(members) => Some(members.as_slice()),
            _ => None,
        };
        assert!(
            members.is_some() == matches!(self, JsonValue::Object(_)),
            "only an object has members"
        );
        assert!(
            members.is_none_or(|members| members.len() < usize::MAX),
            "a mapping is bounded"
        );
        members
    }
}

#[derive(Debug)]
enum Token {
    OpenArray,
    CloseArray,
    OpenObject,
    CloseObject,
    Colon,
    Comma,
    Scalar(JsonValue),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Expectation {
    Value,
    ValueOrClose,
    KeyOrClose,
    Key,
    Colon,
    SeparatorOrClose,
    End,
}

enum Frame {
    Array(Vec<JsonValue>),
    Object {
        members: Vec<(String, JsonValue)>,
        key: Option<String>,
    },
}

struct Scanner<'text> {
    bytes: &'text [u8],
    position: usize,
}

fn hexadecimal_value(byte: u8) -> Option<u32> {
    let value = char::from(byte).to_digit(16);
    assert!(value.is_none_or(|digit| digit < 16), "a digit is below 16");
    if value.is_some() {
        assert!(byte.is_ascii_hexdigit(), "only hex digits");
    }
    value
}

impl Scanner<'_> {
    fn skip_whitespace(&mut self) {
        let start = self.position;
        while self.position < self.bytes.len()
            && matches!(self.bytes[self.position], b' ' | b'\n' | b'\r' | b'\t')
        {
            self.position += 1;
        }
        assert!(self.position >= start, "the scanner moves forward");
        assert!(
            self.position <= self.bytes.len(),
            "the scanner stays in the text"
        );
    }

    fn error(&self, message: &str) -> String {
        assert!(!message.is_empty(), "an error has a message");
        let text = format!("byte {}: {message}", self.position);
        assert!(text.starts_with("byte"), "an error names the position");
        text
    }

    fn literal(&mut self, word: &str, value: JsonValue) -> Result<Token, String> {
        assert!(!word.is_empty(), "a literal has letters");
        let end = self.position + word.len();
        if end > self.bytes.len() || &self.bytes[self.position..end] != word.as_bytes() {
            return Err(self.error("unknown literal"));
        }
        self.position = end;
        assert!(
            self.position <= self.bytes.len(),
            "the literal is in the text"
        );
        Ok(Token::Scalar(value))
    }

    fn number(&mut self) -> Result<Token, String> {
        let start = self.position;
        while self.position < self.bytes.len()
            && matches!(
                self.bytes[self.position],
                b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
            )
        {
            self.position += 1;
        }
        let text = std::str::from_utf8(&self.bytes[start..self.position])
            .map_err(|_| self.error("a number is ASCII"))?;
        let value: f64 = text.parse().map_err(|_| self.error("malformed number"))?;
        if !value.is_finite() {
            return Err(self.error("a number must be finite"));
        }
        assert!(self.position > start, "a number has digits");
        assert!(
            self.position <= self.bytes.len(),
            "the number is in the text"
        );
        Ok(Token::Scalar(JsonValue::Number(value)))
    }

    fn code_unit(&mut self) -> Result<u32, String> {
        let end = self.position + 4;
        if end > self.bytes.len() {
            return Err(self.error("a unicode escape needs four digits"));
        }
        let mut unit = 0;
        for byte in &self.bytes[self.position..end] {
            let digit = hexadecimal_value(*byte).ok_or_else(|| self.error("bad hex digit"))?;
            unit = unit * 16 + digit;
        }
        self.position = end;
        assert!(unit <= 0xFFFF, "a code unit has 16 bits");
        assert!(
            self.position <= self.bytes.len(),
            "the escape is in the text"
        );
        Ok(unit)
    }

    fn unicode_escape(&mut self) -> Result<char, String> {
        let first = self.code_unit()?;
        let scalar = if (0xD800..0xDC00).contains(&first) {
            if self.bytes.get(self.position..self.position + 2) != Some(b"\\u".as_slice()) {
                return Err(self.error("a high surrogate needs a low surrogate"));
            }
            self.position += 2;
            let second = self.code_unit()?;
            if !(0xDC00..0xE000).contains(&second) {
                return Err(self.error("a low surrogate is expected"));
            }
            0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
        } else {
            first
        };
        let character = char::from_u32(scalar).ok_or_else(|| self.error("bad scalar"))?;
        assert!(u32::from(character) == scalar, "the scalar round trips");
        assert!(
            !(0xD800..0xE000).contains(&scalar),
            "a surrogate never stands alone"
        );
        Ok(character)
    }

    fn escape(&mut self) -> Result<char, String> {
        assert!(
            self.position <= self.bytes.len(),
            "the scanner is in the text"
        );
        let Some(byte) = self.bytes.get(self.position).copied() else {
            return Err(self.error("an escape is incomplete"));
        };
        self.position += 1;
        let character = match byte {
            b'"' => '"',
            b'\\' => '\\',
            b'/' => '/',
            b'b' => '\u{0008}',
            b'f' => '\u{000C}',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => self.unicode_escape()?,
            _ => return Err(self.error("unknown escape")),
        };
        assert!(
            self.position <= self.bytes.len(),
            "the escape is in the text"
        );
        Ok(character)
    }

    fn text(&mut self) -> Result<String, String> {
        assert!(
            self.position < self.bytes.len(),
            "a string starts in the text"
        );
        assert_eq!(
            self.bytes[self.position], b'"',
            "a string opens with a quote"
        );
        self.position += 1;
        let mut text = String::new();
        let mut run_start = self.position;
        while self.position < self.bytes.len() {
            match self.bytes[self.position] {
                b'"' => {
                    text.push_str(self.run(run_start)?);
                    self.position += 1;
                    return Ok(text);
                }
                b'\\' => {
                    text.push_str(self.run(run_start)?);
                    self.position += 1;
                    text.push(self.escape()?);
                    run_start = self.position;
                }
                byte if byte < 0x20 => return Err(self.error("a control byte in a string")),
                _ => self.position += 1,
            }
        }
        Err(self.error("a string is not closed"))
    }

    fn run(&self, start: usize) -> Result<&str, String> {
        assert!(start <= self.position, "a run ends after it starts");
        let run = std::str::from_utf8(&self.bytes[start..self.position])
            .map_err(|_| self.error("a string is not UTF-8"))?;
        assert!(run.len() == self.position - start, "the run has every byte");
        Ok(run)
    }

    fn next_token(&mut self) -> Result<Option<Token>, String> {
        self.skip_whitespace();
        assert!(
            self.position <= self.bytes.len(),
            "the scanner stays in the text"
        );
        let Some(byte) = self.bytes.get(self.position).copied() else {
            return Ok(None);
        };
        let token = match byte {
            b'[' | b']' | b'{' | b'}' | b':' | b',' => {
                self.position += 1;
                match byte {
                    b'[' => Token::OpenArray,
                    b']' => Token::CloseArray,
                    b'{' => Token::OpenObject,
                    b'}' => Token::CloseObject,
                    b':' => Token::Colon,
                    _ => Token::Comma,
                }
            }
            b'"' => Token::Scalar(JsonValue::Text(self.text()?)),
            b't' => self.literal("true", JsonValue::Boolean(true))?,
            b'f' => self.literal("false", JsonValue::Boolean(false))?,
            b'n' => self.literal("null", JsonValue::Null)?,
            b'-' | b'0'..=b'9' => self.number()?,
            _ => return Err(self.error("unexpected character")),
        };
        assert!(
            self.position <= self.bytes.len(),
            "the token is in the text"
        );
        Ok(Some(token))
    }
}

fn complete(
    stack: &mut [Frame],
    root: &mut Option<JsonValue>,
    value: JsonValue,
) -> Result<Expectation, String> {
    assert!(root.is_none(), "a document has one root value");
    let expectation = match stack.last_mut() {
        None => {
            *root = Some(value);
            Expectation::End
        }
        Some(Frame::Array(items)) => {
            items.push(value);
            Expectation::SeparatorOrClose
        }
        Some(Frame::Object { members, key }) => {
            let name = key.take().ok_or_else(|| "a member has no key".to_owned())?;
            members.push((name, value));
            Expectation::SeparatorOrClose
        }
    };
    assert!(
        expectation == Expectation::End || !stack.is_empty(),
        "only the root ends the document"
    );
    Ok(expectation)
}

fn open(stack: &mut Vec<Frame>, frame: Frame) -> Result<(), String> {
    if stack.len() >= NESTING_DEPTH_MAX {
        return Err(format!("the nesting exceeds {NESTING_DEPTH_MAX} levels"));
    }
    stack.push(frame);
    assert!(stack.len() <= NESTING_DEPTH_MAX, "the nesting is bounded");
    assert!(!stack.is_empty(), "a frame is open");
    Ok(())
}

fn close(
    stack: &mut Vec<Frame>,
    root: &mut Option<JsonValue>,
    closes_array: bool,
) -> Result<Expectation, String> {
    let value = match (stack.pop(), closes_array) {
        (Some(Frame::Array(items)), true) => JsonValue::Array(items),
        (Some(Frame::Object { members, key: None }), false) => JsonValue::Object(members),
        _ => return Err("a closing bracket does not match".to_owned()),
    };
    assert!(
        stack.len() < NESTING_DEPTH_MAX,
        "a closed frame leaves room"
    );
    assert!(
        matches!(value, JsonValue::Array(_) | JsonValue::Object(_)),
        "a close completes a container"
    );
    complete(stack, root, value)
}

fn advance(
    stack: &mut Vec<Frame>,
    root: &mut Option<JsonValue>,
    expectation: Expectation,
    token: Token,
) -> Result<Expectation, String> {
    use Expectation as E;
    let next = match (expectation, token) {
        (E::Value | E::ValueOrClose, Token::OpenArray) => {
            open(stack, Frame::Array(Vec::new()))?;
            E::ValueOrClose
        }
        (E::Value | E::ValueOrClose, Token::OpenObject) => {
            let frame = Frame::Object {
                members: Vec::new(),
                key: None,
            };
            open(stack, frame)?;
            E::KeyOrClose
        }
        (E::Value | E::ValueOrClose, Token::Scalar(value)) => complete(stack, root, value)?,
        (E::ValueOrClose | E::SeparatorOrClose, Token::CloseArray) => close(stack, root, true)?,
        (E::KeyOrClose | E::SeparatorOrClose, Token::CloseObject) => close(stack, root, false)?,
        (E::KeyOrClose | E::Key, Token::Scalar(JsonValue::Text(name))) => {
            let Some(Frame::Object { key, .. }) = stack.last_mut() else {
                return Err("a key outside an object".to_owned());
            };
            *key = Some(name);
            E::Colon
        }
        (E::Colon, Token::Colon) => E::Value,
        (E::SeparatorOrClose, Token::Comma) => match stack.last() {
            Some(Frame::Array(_)) => E::Value,
            Some(Frame::Object { .. }) => E::Key,
            None => return Err("a comma outside a container".to_owned()),
        },
        (state, token) => return Err(format!("unexpected {token:?} where {state:?} is due")),
    };
    assert!(stack.len() <= NESTING_DEPTH_MAX, "the nesting is bounded");
    assert!(
        next != E::End || stack.is_empty(),
        "the document ends at the root"
    );
    Ok(next)
}

pub fn parse_document(text: &str) -> Result<JsonValue, String> {
    if text.len() > DOCUMENT_BYTES_MAX {
        return Err(format!("a document exceeds {DOCUMENT_BYTES_MAX} bytes"));
    }
    let mut scanner = Scanner {
        bytes: text.as_bytes(),
        position: 0,
    };
    let mut stack: Vec<Frame> = Vec::new();
    let mut root: Option<JsonValue> = None;
    let mut expectation = Expectation::Value;
    let mut token_count = 0;
    while token_count <= text.len() {
        token_count += 1;
        let Some(token) = scanner.next_token()? else {
            break;
        };
        expectation = advance(&mut stack, &mut root, expectation, token)
            .map_err(|message| scanner.error(&message))?;
    }
    assert!(token_count <= text.len() + 1, "each token has a byte");
    assert!(
        scanner.position <= text.len(),
        "the scanner stays in the text"
    );
    match (root, expectation) {
        (Some(value), Expectation::End) => Ok(value),
        _ => Err("the document is incomplete".to_owned()),
    }
}
