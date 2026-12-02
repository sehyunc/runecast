use crate::action_panel::{COMMAND_KEY_CAP, CONTROL_KEY_CAP, OPTION_KEY_CAP, SHIFT_KEY_CAP};

pub const COMMAND_HOTKEY_COUNT_MAX: usize = 64;
pub const CHORD_LENGTH_MAX: usize = 64;
pub const FUNCTION_KEY_NUMBER_MAX: u8 = 20;
pub const CHORD_MODIFIERS: [(&str, &str); 4] = [
    ("ctrl", CONTROL_KEY_CAP),
    ("alt", OPTION_KEY_CAP),
    ("shift", SHIFT_KEY_CAP),
    ("cmd", COMMAND_KEY_CAP),
];
pub const SPACE_KEY_NAME: &str = "space";
pub const SPACE_KEY_CAP: &str = "Space";
pub const DELETE_KEY_CAP: &str = "\u{232B}";
pub const HOTKEY_RECORDER_PLACEHOLDER: &str = "Press a shortcut\u{2026}";
pub const PRODUCT_TITLE: &str = "Runecast";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandHotkey {
    pub identifier: String,
    pub chord: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecorderMessage {
    Prompt,
    UnsupportedKey,
    NeedsModifier,
    LauncherHotkey(String),
    AssignedElsewhere { chord: String, title: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyRecorder {
    pub identifier: String,
    pub title: String,
    pub message: RecorderMessage,
}

#[must_use]
pub fn is_chord_key(name: &str) -> bool {
    let function_number = name
        .strip_prefix('f')
        .filter(|digits| !digits.is_empty() && digits.len() <= 2)
        .and_then(|digits| digits.parse::<u8>().ok());
    let function =
        function_number.is_some_and(|number| (1..=FUNCTION_KEY_NUMBER_MAX).contains(&number));
    let mut characters = name.chars();
    let single = matches!(
        (characters.next(), characters.next()),
        (Some(character), None) if character.is_ascii_lowercase() || character.is_ascii_digit()
    );
    let known = function || single || name == SPACE_KEY_NAME;
    if known {
        assert!(!name.is_empty(), "a key has a name");
        assert!(name.is_ascii(), "a key name is ASCII");
    }
    known
}

#[must_use]
pub fn is_function_key_name(name: &str) -> bool {
    let function = name.len() >= 2 && name.starts_with('f') && is_chord_key(name);
    if function {
        assert!(name.len() <= 3, "a function key name is short");
        assert!(is_chord_key(name), "a function key is a key");
    }
    function
}

#[must_use]
pub fn canonical_chord(text: &str) -> Option<String> {
    if text.is_empty() || text.len() > CHORD_LENGTH_MAX {
        return None;
    }
    let lowered = text.to_ascii_lowercase();
    let parts: Vec<&str> = lowered.split('+').map(str::trim).collect();
    let (key, modifiers) = parts.split_last()?;
    if !is_chord_key(key) {
        return None;
    }
    if modifiers
        .iter()
        .any(|name| !CHORD_MODIFIERS.iter().any(|(known, _)| known == name))
    {
        return None;
    }
    let mut names: Vec<&str> = CHORD_MODIFIERS
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| modifiers.contains(name))
        .collect();
    names.push(key);
    let chord = names.join("+");
    assert!(chord.ends_with(key), "the chord ends with its key");
    assert!(chord.len() <= lowered.len(), "duplicates collapse");
    Some(chord)
}

fn chord_parts(chord: &str) -> (Vec<&str>, &str) {
    let parts: Vec<&str> = chord.split('+').collect();
    let (key, modifiers) = parts
        .split_last()
        .map_or(("", Vec::new()), |(key, rest)| (*key, rest.to_vec()));
    assert!(modifiers.len() < parts.len().max(1), "the key is last");
    assert!(!key.contains('+'), "a key is one part");
    (modifiers, key)
}

#[must_use]
pub fn chord_is_recordable(chord: &str) -> bool {
    let (modifiers, key) = chord_parts(chord);
    let recordable = is_chord_key(key) && (!modifiers.is_empty() || is_function_key_name(key));
    if recordable {
        assert!(!key.is_empty(), "a recordable chord has a key");
        assert!(
            modifiers.len() <= CHORD_MODIFIERS.len(),
            "the modifiers are few"
        );
    }
    recordable
}

fn key_cap(key: &str) -> String {
    let cap = if key == SPACE_KEY_NAME {
        SPACE_KEY_CAP.to_owned()
    } else {
        key.to_ascii_uppercase()
    };
    assert!(!cap.is_empty(), "a key cap has a glyph");
    assert!(cap.len() <= SPACE_KEY_CAP.len(), "a key cap is short");
    cap
}

#[must_use]
pub fn chord_key_caps(chord: &str) -> Vec<String> {
    let (modifiers, key) = chord_parts(chord);
    let mut caps: Vec<String> = CHORD_MODIFIERS
        .iter()
        .filter(|(name, _)| modifiers.contains(name))
        .map(|(_, cap)| (*cap).to_owned())
        .collect();
    if !key.is_empty() {
        caps.push(key_cap(key));
    }
    assert!(
        caps.len() <= CHORD_MODIFIERS.len() + 1,
        "a chord has few caps"
    );
    assert!(caps.iter().all(|cap| !cap.is_empty()), "a cap has a glyph");
    caps
}

#[must_use]
pub fn chord_display(chord: &str) -> String {
    let caps = chord_key_caps(chord);
    let display = caps.concat();
    assert!(!display.contains('+'), "the display shows glyphs");
    assert!(display.len() >= caps.len(), "every cap is shown");
    display
}

impl RecorderMessage {
    #[must_use]
    pub fn text(&self, subject_title: &str) -> String {
        assert!(!subject_title.is_empty(), "a recorder names its subject");
        let text = match self {
            RecorderMessage::Prompt => format!("Press a shortcut for {subject_title}"),
            RecorderMessage::UnsupportedKey => {
                "This key cannot be a hotkey; press another shortcut".to_owned()
            }
            RecorderMessage::NeedsModifier => {
                "Hold \u{2303}, \u{2325}, \u{21E7} or \u{2318} with the key, or press F1 to F20"
                    .to_owned()
            }
            RecorderMessage::LauncherHotkey(chord) => format!(
                "{} opens {PRODUCT_TITLE}; press another shortcut",
                chord_display(chord)
            ),
            RecorderMessage::AssignedElsewhere { chord, title } => format!(
                "{} opens {title}; press another shortcut",
                chord_display(chord)
            ),
        };
        assert!(!text.is_empty(), "a message has text");
        assert!(!text.contains('\n'), "a message is one line");
        text
    }
}

#[must_use]
pub fn assigned_chord<'list>(
    assignments: &'list [CommandHotkey],
    identifier: &str,
) -> Option<&'list str> {
    let chord = assignments
        .iter()
        .find(|assignment| assignment.identifier == identifier)
        .map(|assignment| assignment.chord.as_str());
    assert!(
        chord.is_none_or(|text| !text.is_empty()),
        "a chord has text"
    );
    assert!(!identifier.is_empty(), "an identifier has text");
    chord
}

pub fn recording_outcome(
    chord_text: &str,
    identifier: &str,
    launcher_hotkey: &str,
    assignments: &[CommandHotkey],
) -> Result<String, RecorderMessage> {
    assert!(!identifier.is_empty(), "a recorder names its subject");
    let Some(chord) = canonical_chord(chord_text) else {
        return Err(RecorderMessage::UnsupportedKey);
    };
    if !chord_is_recordable(&chord) {
        return Err(RecorderMessage::NeedsModifier);
    }
    if canonical_chord(launcher_hotkey).as_deref() == Some(chord.as_str()) {
        return Err(RecorderMessage::LauncherHotkey(chord));
    }
    let holder = assignments
        .iter()
        .find(|assignment| assignment.chord == chord && assignment.identifier != identifier);
    if let Some(holder) = holder {
        return Err(RecorderMessage::AssignedElsewhere {
            chord,
            title: holder.identifier.clone(),
        });
    }
    assert!(
        chord_is_recordable(&chord),
        "an accepted chord is recordable"
    );
    assert!(chord.len() <= CHORD_LENGTH_MAX, "a chord is short");
    Ok(chord)
}

#[must_use]
pub fn assignments_with(
    assignments: &[CommandHotkey],
    identifier: &str,
    chord: Option<&str>,
) -> Vec<CommandHotkey> {
    assert!(!identifier.is_empty(), "an assignment names its subject");
    let mut updated: Vec<CommandHotkey> = assignments
        .iter()
        .filter(|assignment| assignment.identifier != identifier)
        .cloned()
        .collect();
    if let Some(chord) = chord {
        updated.push(CommandHotkey {
            identifier: identifier.to_owned(),
            chord: chord.to_owned(),
        });
    }
    updated.truncate(COMMAND_HOTKEY_COUNT_MAX);
    assert!(
        updated.len() <= assignments.len() + 1,
        "one assignment at most is added"
    );
    assert!(
        chord.is_none()
            || assigned_chord(&updated, identifier) == chord
            || updated.len() == COMMAND_HOTKEY_COUNT_MAX,
        "the assignment is kept"
    );
    updated
}
