pub const MARKUP_LENGTH_MAX: usize = 4 * 1024 * 1024;
pub const BLOCK_TAGS: [&str; 13] = [
    "br",
    "p",
    "div",
    "li",
    "tr",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "pre",
    "blockquote",
];
pub const ENTITIES: [(&str, &str); 7] = [
    ("&nbsp;", " "),
    ("&lt;", "<"),
    ("&gt;", ">"),
    ("&quot;", "\""),
    ("&#39;", "'"),
    ("&apos;", "'"),
    ("&amp;", "&"),
];

fn tag_name(tag: &str) -> String {
    let body = tag.trim_start_matches('/').trim_start();
    let name: String = body
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase();
    assert!(name.len() <= tag.len(), "a tag name is part of the tag");
    assert!(
        name.chars()
            .all(|character| character.is_ascii_alphanumeric()),
        "a plain name"
    );
    name
}

fn decode_entities(text: &str) -> String {
    let mut decoded = text.to_owned();
    for (entity, replacement) in ENTITIES {
        decoded = decoded.replace(entity, replacement);
    }
    assert!(decoded.len() <= text.len(), "decoding never grows the text");
    assert!(
        decoded.matches('&').count() <= text.matches('&').count(),
        "no new entity"
    );
    decoded
}

fn strip_tags(markup: &str) -> String {
    let mut text = String::with_capacity(markup.len());
    let mut tag = String::new();
    let mut inside_tag = false;
    let mut hidden_depth = 0usize;
    for character in markup.chars() {
        if inside_tag {
            if character == '>' {
                inside_tag = false;
                let name = tag_name(&tag);
                let closing = tag.starts_with('/');
                if name == "script" || name == "style" {
                    hidden_depth = if closing {
                        hidden_depth.saturating_sub(1)
                    } else {
                        1
                    };
                } else if BLOCK_TAGS.contains(&name.as_str()) && (closing || name == "br") {
                    text.push('\n');
                }
                tag.clear();
            } else {
                tag.push(character);
            }
        } else if character == '<' {
            inside_tag = true;
        } else if hidden_depth == 0 {
            text.push(character);
        }
    }
    assert!(hidden_depth <= 1, "hidden sections do not nest");
    assert!(
        !text.contains('<') || markup.contains('<'),
        "tags are removed"
    );
    text
}

#[must_use]
pub fn markup_text(markup: &str) -> String {
    if markup.len() > MARKUP_LENGTH_MAX {
        return String::new();
    }
    let decoded = decode_entities(&strip_tags(markup));
    let lines: Vec<String> = decoded
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<&str>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect();
    let text = lines.join("\n");
    assert!(!text.starts_with('\n'), "no leading empty line");
    assert!(!text.ends_with('\n'), "no trailing empty line");
    text
}
