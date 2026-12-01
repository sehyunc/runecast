use rune_launcher::model::launcher_settings::{
    CommandHotkeySetting, LauncherSettings, SettingsReading, command_hotkey_target_is_valid,
    read_settings, settings_file_text, settings_with_command_hotkey,
};

fn read(text: &str) -> SettingsReading {
    read_settings(Some(text.as_bytes()))
}

fn setting(target: &str, chord: &str) -> CommandHotkeySetting {
    CommandHotkeySetting {
        target: target.to_owned(),
        chord: chord.to_owned(),
    }
}

#[test]
fn command_hotkeys_are_read_in_the_canonical_chord_order() {
    let reading = read(
        r#"{"command_hotkeys": {"command:clipboard_history": "shift+ctrl+f17",
            "com.apple.Safari": "Cmd+Option+S",
            "/System/Applications/Notes.app": "f16"}}"#,
    );
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
    assert_eq!(
        reading.settings.command_hotkeys,
        [
            setting("command:clipboard_history", "ctrl+shift+f17"),
            setting("com.apple.Safari", "alt+cmd+s"),
            setting("/System/Applications/Notes.app", "f16"),
        ]
    );
}

#[test]
fn problems_in_command_hotkeys_write_one_line_each_and_keep_the_rest() {
    let reading = read(
        r#"{"hotkey": "ctrl+alt+space",
            "command_hotkeys": {"command:clipboard_history": "ctrl+shift+v",
            "command:emoji_picker": "shift+ctrl+v",
            "command:unknown": "ctrl+shift+u",
            "com.apple.Notes": "alt+ctrl+space",
            "com.apple.Safari": "s",
            "relative/path.app": "f15",
            "com.apple.Mail": 7}}"#,
    );
    assert_eq!(
        reading.settings.command_hotkeys,
        [setting("command:clipboard_history", "ctrl+shift+v")]
    );
    assert_eq!(reading.diagnostics.len(), 6, "{:?}", reading.diagnostics);
    let joined = reading.diagnostics.join("\n");
    assert!(joined.contains("which \"command:clipboard_history\" holds"));
    assert!(joined.contains("the launcher hotkey"));
    assert!(joined.contains("\"command:unknown\" is not a command identifier"));
    assert!(joined.contains("\"com.apple.Safari\" needs a chord"));
    assert!(
        reading
            .diagnostics
            .iter()
            .all(|line| line.starts_with("settings.json: command_hotkeys:"))
    );
    let refused = read(r#"{"command_hotkeys": ["ctrl+k"]}"#);
    assert_eq!(refused.diagnostics.len(), 1);
    assert!(refused.settings.command_hotkeys.is_empty());
}

#[test]
fn the_written_file_round_trips_every_member() {
    let settings = LauncherSettings {
        hotkey: "f19".to_owned(),
        favorites: Some(vec!["Safari".to_owned()]),
        starts_at_login: true,
        command_hotkeys: vec![
            setting("command:clipboard_history", "ctrl+shift+f17"),
            setting("com.apple.Safari", "ctrl+alt+s"),
        ],
        ..LauncherSettings::file_defaults()
    };
    let text = settings_file_text(&settings);
    assert!(text.contains("\"command_hotkeys\": {"));
    let reading = read(&text);
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
    assert_eq!(reading.settings, settings);
    let without = settings_file_text(&LauncherSettings::file_defaults());
    assert!(!without.contains("command_hotkeys"));
}

#[test]
fn an_assignment_replaces_the_target_and_the_chord_holder() {
    let settings = LauncherSettings {
        command_hotkeys: vec![
            setting("com.apple.Safari", "ctrl+alt+s"),
            setting("command:emoji_picker", "ctrl+cmd+space"),
        ],
        ..LauncherSettings::file_defaults()
    };
    let targets = [
        "com.apple.Safari".to_owned(),
        "/Applications/Safari.app".to_owned(),
    ];
    let updated = settings_with_command_hotkey(
        &settings,
        &targets,
        Some(setting("com.apple.Safari", "ctrl+cmd+space")),
    );
    assert_eq!(
        updated.command_hotkeys,
        [setting("com.apple.Safari", "ctrl+cmd+space")]
    );
    let removed = settings_with_command_hotkey(&settings, &targets, None);
    assert_eq!(
        removed.command_hotkeys,
        [setting("command:emoji_picker", "ctrl+cmd+space")]
    );
    assert!(command_hotkey_target_is_valid("command:set_up"));
    assert!(!command_hotkey_target_is_valid("command:"));
    assert!(!command_hotkey_target_is_valid("Safari"));
}
