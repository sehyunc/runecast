use crate::model::launch_options::{DEFAULT_HOTKEY, normalized_hotkey};
use launcher_core::command_hotkeys::{
    COMMAND_HOTKEY_COUNT_MAX, canonical_chord, chord_is_recordable,
};
use launcher_core::json_document::{JsonValue, parse_document};
use launcher_core::launcher_catalog::LauncherCommand;
use launcher_core::launcher_catalog::favorite_titles;
use launcher_core::view_state_encoding::JsonWriter;

pub const SETTINGS_FILE_NAME: &str = "settings.json";
pub const SETTINGS_FAVORITE_COUNT_MAX: usize = 64;
pub const SETTINGS_FILE_BYTE_COUNT_MAX: usize = 65_536;
pub const SETTINGS_KEY_NAMES: [&str; 5] = [
    "hotkey",
    "favorites",
    "appearance",
    "start_at_login",
    "command_hotkeys",
];
pub const COMMAND_IDENTIFIER_PREFIX: &str = "command:";
pub const COMMAND_HOTKEY_TARGET_LENGTH_MAX: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandHotkeySetting {
    pub target: String,
    pub chord: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppearancePreference {
    System,
    Light,
    Dark,
}

pub const APPEARANCE_PREFERENCES: [AppearancePreference; 3] = [
    AppearancePreference::System,
    AppearancePreference::Light,
    AppearancePreference::Dark,
];

impl AppearancePreference {
    #[must_use]
    pub fn name(self) -> &'static str {
        let name = match self {
            AppearancePreference::System => "system",
            AppearancePreference::Light => "light",
            AppearancePreference::Dark => "dark",
        };
        assert!(!name.is_empty(), "an appearance has a name");
        assert!(name.is_ascii(), "an appearance name is ASCII");
        name
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<AppearancePreference> {
        let found = APPEARANCE_PREFERENCES
            .into_iter()
            .find(|preference| preference.name() == text);
        assert!(
            found.is_none_or(|preference| preference.name() == text),
            "a parsed appearance keeps its name"
        );
        assert!(text.len() < usize::MAX, "a name is bounded");
        found
    }

    #[must_use]
    pub fn uses_dark_palette(self, system_dark: bool) -> bool {
        let dark = match self {
            AppearancePreference::System => system_dark,
            AppearancePreference::Light => false,
            AppearancePreference::Dark => true,
        };
        assert!(
            self != AppearancePreference::Dark || dark,
            "a dark preference draws dark"
        );
        assert!(
            self != AppearancePreference::Light || !dark,
            "a light preference draws light"
        );
        dark
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsSource {
    Absent,
    File,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LauncherSettings {
    pub source: SettingsSource,
    pub hotkey: String,
    pub favorites: Option<Vec<String>>,
    pub appearance: AppearancePreference,
    pub starts_at_login: bool,
    pub command_hotkeys: Vec<CommandHotkeySetting>,
}

impl LauncherSettings {
    #[must_use]
    pub fn absent() -> LauncherSettings {
        let settings = LauncherSettings {
            source: SettingsSource::Absent,
            hotkey: normalized_hotkey(DEFAULT_HOTKEY).expect("the default hotkey parses"),
            favorites: None,
            appearance: AppearancePreference::System,
            starts_at_login: false,
            command_hotkeys: Vec::new(),
        };
        assert!(
            !settings.starts_at_login,
            "an absent file never starts the launcher at login"
        );
        assert_eq!(
            settings.hotkey, DEFAULT_HOTKEY,
            "an absent file keeps the default hotkey"
        );
        settings
    }

    #[must_use]
    pub fn file_defaults() -> LauncherSettings {
        let settings = LauncherSettings {
            source: SettingsSource::File,
            ..LauncherSettings::absent()
        };
        assert_eq!(
            settings.source,
            SettingsSource::File,
            "the file defaults come from a file"
        );
        assert_eq!(settings.hotkey, DEFAULT_HOTKEY, "the default is alt+space");
        settings
    }

    #[must_use]
    pub fn favorite_titles(&self, favorites_file_text: Option<&str>) -> Vec<String> {
        let titles = self
            .favorites
            .clone()
            .unwrap_or_else(|| favorite_titles(favorites_file_text));
        assert!(
            titles.iter().all(|title| !title.is_empty()),
            "each favorite has a title"
        );
        assert!(
            self.favorites.as_ref().is_none_or(|list| *list == titles),
            "the settings favorites take precedence"
        );
        titles
    }
}

fn json_text(text: &str) -> String {
    let mut writer = JsonWriter::new();
    writer.open_array();
    writer.string(text);
    writer.close_array();
    let document = writer.finish();
    let literal = document[1..document.len() - 1].to_owned();
    assert!(literal.starts_with('"'), "a literal opens with a quote");
    assert!(literal.ends_with('"'), "a literal closes with a quote");
    literal
}

#[must_use]
pub fn settings_file_text(settings: &LauncherSettings) -> String {
    let mut members = vec![
        format!("  \"hotkey\": {}", json_text(&settings.hotkey)),
        format!(
            "  \"appearance\": {}",
            json_text(settings.appearance.name())
        ),
        format!("  \"start_at_login\": {}", settings.starts_at_login),
    ];
    if let Some(favorites) = &settings.favorites {
        let titles: Vec<String> = favorites.iter().map(|title| json_text(title)).collect();
        members.push(format!("  \"favorites\": [{}]", titles.join(", ")));
    }
    if !settings.command_hotkeys.is_empty() {
        let entries: Vec<String> = settings
            .command_hotkeys
            .iter()
            .map(|entry| {
                format!(
                    "    {}: {}",
                    json_text(&entry.target),
                    json_text(&entry.chord)
                )
            })
            .collect();
        members.push(format!(
            "  \"command_hotkeys\": {{\n{}\n  }}",
            entries.join(",\n")
        ));
    }
    let text = format!("{{\n{}\n}}\n", members.join(",\n"));
    assert!(text.starts_with('{'), "the file holds one object");
    assert!(
        members.len() <= SETTINGS_KEY_NAMES.len(),
        "each member is a known key"
    );
    text
}

pub type SettingReader = fn(&JsonValue, &mut LauncherSettings) -> Option<String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsReading {
    pub settings: LauncherSettings,
    pub diagnostics: Vec<String>,
}

#[must_use]
pub fn settings_diagnostic(message: &str) -> String {
    assert!(!message.is_empty(), "a diagnostic has a message");
    let line = format!("{SETTINGS_FILE_NAME}: {message}");
    assert!(!line.contains('\n'), "a diagnostic is one line");
    line
}

fn defaults_with(message: &str) -> SettingsReading {
    let reading = SettingsReading {
        settings: LauncherSettings::file_defaults(),
        diagnostics: vec![settings_diagnostic(message)],
    };
    assert_eq!(reading.diagnostics.len(), 1, "one diagnostic explains");
    assert_eq!(reading.settings.source, SettingsSource::File);
    reading
}

#[must_use]
pub fn read_settings(bytes: Option<&[u8]>) -> SettingsReading {
    let Some(bytes) = bytes else {
        return SettingsReading {
            settings: LauncherSettings::absent(),
            diagnostics: Vec::new(),
        };
    };
    if bytes.len() > SETTINGS_FILE_BYTE_COUNT_MAX {
        return defaults_with(&format!(
            "the file is larger than {SETTINGS_FILE_BYTE_COUNT_MAX} bytes; using the defaults"
        ));
    }
    let document = std::str::from_utf8(bytes)
        .map_err(|error| error.to_string())
        .and_then(parse_document);
    let Ok(document) = document else {
        return defaults_with("the file is not valid JSON; using the defaults");
    };
    let Some(members) = document.as_object() else {
        return defaults_with("the file must hold one JSON object; using the defaults");
    };
    let reading = read_members(members);
    assert_eq!(reading.settings.source, SettingsSource::File);
    assert!(
        reading
            .diagnostics
            .iter()
            .all(|line| line.starts_with(SETTINGS_FILE_NAME)),
        "each diagnostic names the file"
    );
    reading
}

fn unknown_key_diagnostics(members: &[(String, JsonValue)]) -> Vec<String> {
    let mut names: Vec<&str> = members
        .iter()
        .map(|(name, _)| name.as_str())
        .filter(|name| !SETTINGS_KEY_NAMES.contains(name))
        .collect();
    names.sort_unstable();
    names.dedup();
    let diagnostics: Vec<String> = names
        .iter()
        .map(|name| settings_diagnostic(&format!("unknown key \"{name}\" is ignored")))
        .collect();
    assert!(diagnostics.len() <= members.len(), "one line for each key");
    assert_eq!(diagnostics.len(), names.len(), "one line for each name");
    diagnostics
}

fn read_members(members: &[(String, JsonValue)]) -> SettingsReading {
    let mut settings = LauncherSettings::file_defaults();
    let mut diagnostics = unknown_key_diagnostics(members);
    let member = |name: &str| {
        members
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    };
    let readers: [(&str, SettingReader); 4] = [
        ("hotkey", read_hotkey),
        ("favorites", read_favorites),
        ("appearance", read_appearance),
        ("start_at_login", read_start_at_login),
    ];
    for (name, reader) in readers {
        if let Some(message) = member(name).and_then(|value| reader(value, &mut settings)) {
            diagnostics.push(settings_diagnostic(&message));
        }
    }
    if let Some(value) = member("command_hotkeys") {
        let messages = read_command_hotkeys(value, &mut settings);
        diagnostics.extend(messages.iter().map(|message| settings_diagnostic(message)));
    }
    assert_eq!(settings.source, SettingsSource::File);
    assert!(
        settings.command_hotkeys.len() <= COMMAND_HOTKEY_COUNT_MAX,
        "the command hotkeys stay few"
    );
    SettingsReading {
        settings,
        diagnostics,
    }
}

fn read_hotkey(value: &JsonValue, settings: &mut LauncherSettings) -> Option<String> {
    let chord = value.as_text().and_then(normalized_hotkey);
    let message = match chord {
        Some(chord) => {
            settings.hotkey = chord;
            None
        }
        None => Some(format!(
            "hotkey must be a chord such as \"alt+space\" or \"f18\"; using \
             \"{DEFAULT_HOTKEY}\""
        )),
    };
    assert!(!settings.hotkey.is_empty(), "the hotkey has a key");
    if message.is_some() {
        assert_eq!(settings.hotkey, DEFAULT_HOTKEY);
    }
    message
}

fn read_favorites(value: &JsonValue, settings: &mut LauncherSettings) -> Option<String> {
    let texts: Option<Vec<&str>> = value
        .as_array()
        .and_then(|items| items.iter().map(JsonValue::as_text).collect());
    let Some(texts) = texts else {
        return Some("favorites must be a list of application titles".to_owned());
    };
    let titles: Vec<String> = texts
        .iter()
        .map(|text| text.trim())
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .collect();
    let message = (titles.len() > SETTINGS_FAVORITE_COUNT_MAX).then(|| {
        format!(
            "favorites holds more than {SETTINGS_FAVORITE_COUNT_MAX} titles; the first \
             {SETTINGS_FAVORITE_COUNT_MAX} are used"
        )
    });
    let kept: Vec<String> = titles
        .into_iter()
        .take(SETTINGS_FAVORITE_COUNT_MAX)
        .collect();
    assert!(
        kept.len() <= SETTINGS_FAVORITE_COUNT_MAX,
        "favorites stay bounded"
    );
    assert!(
        kept.iter().all(|title| !title.is_empty()),
        "titles have text"
    );
    settings.favorites = Some(kept);
    message
}

fn read_appearance(value: &JsonValue, settings: &mut LauncherSettings) -> Option<String> {
    if let Some(appearance) = value.as_text().and_then(AppearancePreference::parse) {
        settings.appearance = appearance;
        return None;
    }
    let names: Vec<String> = APPEARANCE_PREFERENCES
        .iter()
        .map(|preference| format!("\"{}\"", preference.name()))
        .collect();
    let message = format!(
        "appearance must be one of {}; using \"system\"",
        names.join(", ")
    );
    assert_eq!(settings.appearance, AppearancePreference::System);
    assert_eq!(
        names.len(),
        APPEARANCE_PREFERENCES.len(),
        "every name is listed"
    );
    Some(message)
}

fn read_start_at_login(value: &JsonValue, settings: &mut LauncherSettings) -> Option<String> {
    let message = match value {
        JsonValue::Boolean(flag) => {
            settings.starts_at_login = *flag;
            None
        }
        _ => Some("start_at_login must be true or false; using false".to_owned()),
    };
    if message.is_some() {
        assert!(!settings.starts_at_login, "a refused value keeps false");
    }
    assert_eq!(message.is_some(), !matches!(value, JsonValue::Boolean(_)));
    message
}

#[must_use]
pub fn command_hotkey_target_is_valid(target: &str) -> bool {
    let bounded = !target.is_empty()
        && target.len() <= COMMAND_HOTKEY_TARGET_LENGTH_MAX
        && !target.chars().any(char::is_control);
    let valid = bounded
        && if let Some(rest) = target.strip_prefix(COMMAND_IDENTIFIER_PREFIX) {
            !rest.is_empty() && LauncherCommand::from_identifier(target).is_some()
        } else if target.starts_with('/') {
            true
        } else {
            target.contains('.') && !target.contains('/') && !target.contains(' ')
        };
    if valid {
        assert!(!target.is_empty(), "a valid target has text");
        assert!(
            target.len() <= COMMAND_HOTKEY_TARGET_LENGTH_MAX,
            "a valid target is bounded"
        );
    }
    valid
}

fn command_hotkey_problem(
    target: &str,
    value: &JsonValue,
    settings: &LauncherSettings,
) -> Result<String, String> {
    if !command_hotkey_target_is_valid(target) {
        return Err(format!(
            "command_hotkeys: \"{target}\" is not a command identifier such as \
             \"command:clipboard_history\", a bundle identifier or an absolute path; it is \
             ignored"
        ));
    }
    let chord = value
        .as_text()
        .and_then(normalized_hotkey)
        .and_then(|chord| canonical_chord(&chord))
        .filter(|chord| chord_is_recordable(chord))
        .ok_or_else(|| {
            format!(
                "command_hotkeys: \"{target}\" needs a chord such as \"ctrl+shift+e\" or \
                 \"f16\"; it is ignored"
            )
        })?;
    if canonical_chord(&settings.hotkey).as_deref() == Some(chord.as_str()) {
        return Err(format!(
            "command_hotkeys: \"{target}\" uses {chord}, the launcher hotkey; it is ignored"
        ));
    }
    if let Some(holder) = settings
        .command_hotkeys
        .iter()
        .find(|entry| entry.chord == chord)
    {
        return Err(format!(
            "command_hotkeys: \"{target}\" uses {chord}, which \"{}\" holds; it is ignored",
            holder.target
        ));
    }
    if settings
        .command_hotkeys
        .iter()
        .any(|entry| entry.target == target)
    {
        return Err(format!(
            "command_hotkeys: \"{target}\" is listed twice; the first chord is used"
        ));
    }
    assert!(chord_is_recordable(&chord), "a kept chord is recordable");
    assert!(!target.is_empty(), "a kept target has text");
    Ok(chord)
}

fn read_command_hotkeys(value: &JsonValue, settings: &mut LauncherSettings) -> Vec<String> {
    let Some(members) = value.as_object() else {
        return vec![
            "command_hotkeys must be an object of identifiers and chords, such as \
             {\"command:clipboard_history\": \"ctrl+shift+v\"}"
                .to_owned(),
        ];
    };
    let mut messages = Vec::new();
    for (target, chord_value) in members {
        if settings.command_hotkeys.len() >= COMMAND_HOTKEY_COUNT_MAX {
            messages.push(format!(
                "command_hotkeys holds more than {COMMAND_HOTKEY_COUNT_MAX} entries; the \
                 first {COMMAND_HOTKEY_COUNT_MAX} are used"
            ));
            break;
        }
        match command_hotkey_problem(target, chord_value, settings) {
            Ok(chord) => settings.command_hotkeys.push(CommandHotkeySetting {
                target: target.clone(),
                chord,
            }),
            Err(message) => messages.push(message),
        }
    }
    assert!(
        settings.command_hotkeys.len() <= COMMAND_HOTKEY_COUNT_MAX,
        "the command hotkeys stay few"
    );
    assert!(
        messages.len() <= members.len() + 1,
        "one message at most for each entry"
    );
    messages
}

#[must_use]
pub fn settings_with_command_hotkey(
    settings: &LauncherSettings,
    targets: &[String],
    assignment: Option<CommandHotkeySetting>,
) -> LauncherSettings {
    let mut updated = settings.clone();
    updated
        .command_hotkeys
        .retain(|entry| !targets.contains(&entry.target));
    if let Some(assignment) = assignment {
        assert!(
            command_hotkey_target_is_valid(&assignment.target),
            "an assignment names a valid target"
        );
        updated
            .command_hotkeys
            .retain(|entry| entry.chord != assignment.chord);
        updated.command_hotkeys.push(assignment);
    }
    updated.command_hotkeys.truncate(COMMAND_HOTKEY_COUNT_MAX);
    assert_eq!(
        updated.hotkey, settings.hotkey,
        "the launcher hotkey is kept"
    );
    assert_eq!(
        updated.favorites, settings.favorites,
        "the favorites are kept"
    );
    updated
}
