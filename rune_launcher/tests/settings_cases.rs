use rune_launcher::model::data_location::{BUNDLE_IDENTIFIER, default_data_directory};
use rune_launcher::model::launch_options::{LaunchRequest, help_text, parse_launch_options};
use rune_launcher::model::launcher_settings::{
    AppearancePreference, LauncherSettings, SETTINGS_FAVORITE_COUNT_MAX,
    SETTINGS_FILE_BYTE_COUNT_MAX, SETTINGS_KEY_NAMES, SettingsReading, SettingsSource,
    read_settings,
};
use rune_launcher::model::login_item_policy::{
    LoginItemAction, LoginItemStatus, application_bundle_path, login_item_action,
    manages_login_item,
};

fn read(text: &str) -> SettingsReading {
    read_settings(Some(text.as_bytes()))
}

fn options(values: &[&str]) -> rune_launcher::model::launch_options::LaunchOptions {
    let arguments: Vec<String> = values.iter().map(|value| (*value).to_owned()).collect();
    let LaunchRequest::Run(options) = parse_launch_options(&arguments) else {
        panic!("the options parse");
    };
    options
}

#[test]
fn an_absent_file_gives_alt_space_and_leaves_the_login_item() {
    let reading = read_settings(None);
    assert_eq!(reading.settings.source, SettingsSource::Absent);
    assert_eq!(reading.settings.hotkey, "alt+space");
    assert!(!reading.settings.starts_at_login);
    assert!(reading.diagnostics.is_empty());
}

#[test]
fn an_empty_object_gives_the_profile_defaults() {
    let reading = read("{}");
    assert_eq!(reading.settings, LauncherSettings::file_defaults());
    assert_eq!(reading.settings.hotkey, "alt+space");
    assert_eq!(reading.settings.appearance, AppearancePreference::System);
    assert_eq!(reading.settings.favorites, None);
    assert!(reading.diagnostics.is_empty());
}

#[test]
fn every_key_is_read() {
    let reading = read(
        r#"{"hotkey": "cmd+space", "favorites": [" Safari ", "", "Notes"],
            "appearance": "dark", "start_at_login": true}"#,
    );
    assert_eq!(reading.settings.hotkey, "cmd+space");
    assert_eq!(
        reading.settings.favorites,
        Some(vec!["Safari".to_owned(), "Notes".to_owned()])
    );
    assert_eq!(reading.settings.appearance, AppearancePreference::Dark);
    assert!(reading.settings.starts_at_login);
    assert!(reading.diagnostics.is_empty());
}

#[test]
fn invalid_values_keep_the_defaults_and_name_the_key() {
    let reading = read(
        r#"{"hotkey": "k", "favorites": "Safari", "appearance": "blue",
            "start_at_login": 1, "theme": "x", "command_hotkeys": 3}"#,
    );
    assert_eq!(reading.settings, LauncherSettings::file_defaults());
    assert_eq!(reading.diagnostics.len(), 6);
    let joined = reading.diagnostics.join("\n");
    for name in SETTINGS_KEY_NAMES
        .iter()
        .copied()
        .chain(["unknown key \"theme\""])
    {
        assert!(joined.contains(name), "{name}");
    }
    assert!(
        reading
            .diagnostics
            .iter()
            .all(|line| line.starts_with("settings.json: "))
    );
}

#[test]
fn one_invalid_value_keeps_the_other_values() {
    let reading = read(r#"{"hotkey": "f19", "appearance": 3}"#);
    assert_eq!(reading.settings.hotkey, "f19");
    assert_eq!(reading.settings.appearance, AppearancePreference::System);
    assert_eq!(reading.diagnostics.len(), 1);
}

#[test]
fn the_removed_refresh_interval_is_an_unknown_key() {
    let reading = read(r#"{"hotkey": "f19", "currency_refresh_hours": 6}"#);
    assert_eq!(reading.settings.hotkey, "f19");
    assert_eq!(reading.diagnostics.len(), 1);
    assert!(reading.diagnostics[0].contains("unknown key \"currency_refresh_hours\""));
}

#[test]
fn malformed_files_give_the_profile_defaults() {
    for text in ["{", "[1]", "\"text\"", ""] {
        let reading = read(text);
        assert_eq!(
            reading.settings,
            LauncherSettings::file_defaults(),
            "{text}"
        );
        assert_eq!(reading.diagnostics.len(), 1, "{text}");
    }
    let large = vec![b' '; SETTINGS_FILE_BYTE_COUNT_MAX + 1];
    assert_eq!(read_settings(Some(&large)).diagnostics.len(), 1);
    assert_eq!(read_settings(Some(&[0xFF, 0xFE])).diagnostics.len(), 1);
}

#[test]
fn favorites_are_bounded() {
    let titles: Vec<String> = (0..=SETTINGS_FAVORITE_COUNT_MAX)
        .map(|index| format!("\"App {index}\""))
        .collect();
    let reading = read(&format!("{{\"favorites\": [{}]}}", titles.join(",")));
    assert_eq!(
        reading.settings.favorites.map(|list| list.len()),
        Some(SETTINGS_FAVORITE_COUNT_MAX)
    );
    assert_eq!(reading.diagnostics.len(), 1);
}

#[test]
fn the_settings_favorites_take_precedence_over_the_favorites_file() {
    let mut settings = LauncherSettings::file_defaults();
    assert_eq!(
        settings.favorite_titles(Some("Mail\nNotes\n")),
        ["Mail", "Notes"]
    );
    assert!(settings.favorite_titles(None).is_empty());
    assert!(LauncherSettings::absent().favorite_titles(None).is_empty());
    settings.favorites = Some(vec!["Safari".to_owned()]);
    assert_eq!(settings.favorite_titles(Some("Mail\n")), ["Safari"]);
}

#[test]
fn command_line_options_override_the_settings_file() {
    let settings = read(r#"{"hotkey": "cmd+space"}"#).settings;
    assert_eq!(options(&[]).effective_hotkey(&settings), "cmd+space");
    assert_eq!(
        options(&["--hotkey", "f18"]).effective_hotkey(&settings),
        "f18"
    );
    assert_eq!(
        options(&[]).effective_hotkey(&LauncherSettings::absent()),
        "alt+space"
    );
    assert_eq!(
        options(&[]).effective_hotkey(&read("{\"appearance\": \"dark\"}").settings),
        "alt+space"
    );
    assert_eq!(
        options(&["--hotkey", "F16"]).effective_hotkey(&LauncherSettings::absent()),
        "f16"
    );
}

#[test]
fn the_rates_file_option_is_refused() {
    let arguments = vec!["--rates-file".to_owned(), "/tmp/rates.tsv".to_owned()];
    assert!(!matches!(
        parse_launch_options(&arguments),
        LaunchRequest::Run(_)
    ));
}

#[test]
fn the_help_text_describes_the_settings_file() {
    let help = help_text();
    for name in
        SETTINGS_KEY_NAMES
            .iter()
            .copied()
            .chain(["settings.json", "no network requests", "Cmd+K"])
    {
        assert!(help.contains(name), "{name}");
    }
    for removed in ["--rates-file", "http", "currency_refresh_hours"] {
        assert!(!help.contains(removed), "{removed}");
    }
}

#[test]
fn the_appearance_overrides_the_system_palette() {
    assert!(AppearancePreference::System.uses_dark_palette(true));
    assert!(!AppearancePreference::System.uses_dark_palette(false));
    assert!(AppearancePreference::Dark.uses_dark_palette(false));
    assert!(!AppearancePreference::Light.uses_dark_palette(true));
}

#[test]
fn only_a_settings_file_in_an_application_bundle_manages_the_login_item() {
    let bundle = "/Applications/Runecast.app";
    assert!(manages_login_item(SettingsSource::File, bundle));
    assert!(!manages_login_item(SettingsSource::Absent, bundle));
    assert!(!manages_login_item(
        SettingsSource::File,
        "/tmp/target/release"
    ));
}

#[test]
fn the_bundle_path_comes_from_the_executable_path() {
    assert_eq!(
        application_bundle_path("/Applications/Runecast.app/Contents/MacOS/runecast"),
        "/Applications/Runecast.app"
    );
    assert_eq!(
        application_bundle_path("/tmp/target/release/rune_launcher"),
        "/tmp/target/release"
    );
    assert_eq!(application_bundle_path("/rune_launcher"), "/");
}

#[test]
fn the_action_follows_the_setting_and_the_status() {
    let expected = [
        (
            true,
            LoginItemStatus::NotRegistered,
            LoginItemAction::Register,
        ),
        (true, LoginItemStatus::NotFound, LoginItemAction::Register),
        (true, LoginItemStatus::Enabled, LoginItemAction::Nothing),
        (
            true,
            LoginItemStatus::RequiresApproval,
            LoginItemAction::AwaitApproval,
        ),
        (false, LoginItemStatus::Enabled, LoginItemAction::Unregister),
        (
            false,
            LoginItemStatus::RequiresApproval,
            LoginItemAction::Unregister,
        ),
        (
            false,
            LoginItemStatus::NotRegistered,
            LoginItemAction::Nothing,
        ),
        (false, LoginItemStatus::NotFound, LoginItemAction::Nothing),
    ];
    for (requested, status, action) in expected {
        assert_eq!(
            login_item_action(requested, status),
            action,
            "{requested} {status:?}"
        );
    }
    assert_eq!(
        LoginItemStatus::from_service_code(2),
        LoginItemStatus::RequiresApproval
    );
    assert_eq!(
        LoginItemStatus::from_service_code(9),
        LoginItemStatus::NotFound
    );
}

#[test]
fn the_data_directory_is_named_for_runecast() {
    let home = std::path::Path::new("/Users/operator");
    assert_eq!(
        default_data_directory(home),
        std::path::Path::new("/Users/operator/Library/Application Support/dev.runecast.app")
    );
    assert_eq!(BUNDLE_IDENTIFIER, "dev.runecast.app");
}

#[test]
fn the_help_text_names_runecast_and_its_data_directory() {
    let help = help_text();
    assert!(help.starts_with("usage: runecast "));
    assert!(help.contains("\nRunecast is a keyboard launcher"));
    assert!(help.contains("dev.runecast.app"));
    assert!(!help.contains("local."));
    assert!(help.contains("default alt+space when no"));
    assert!(help.contains("events.tsv"));
    assert!(!help.contains("default f16"));
    assert!(!help.contains("usage: rune_launcher"));
}
