use launcher_core::launcher_catalog::{CatalogItemKind, catalog_items};
use rune_launcher::model::catalog::{
    applescript_string, application_records, application_title, declares_settings_extension,
    information_window_script, settings_pane_records, settings_pane_title, settings_pane_url,
};

fn paths(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[test]
fn application_titles_drop_the_bundle_suffix() {
    assert_eq!(
        application_title("/Applications/Safari.app", "").as_deref(),
        Some("Safari")
    );
    assert_eq!(application_title("/Applications/Utilities", ""), None);
    assert_eq!(application_title("/Applications/.app", "Name"), None);
    assert_eq!(
        application_title("/System/Applications/Siri AI.app", "Siri.app").as_deref(),
        Some("Siri")
    );
    assert_eq!(
        application_title("/Applications/Tool.app", "a/b").as_deref(),
        Some("Tool")
    );
}

#[test]
fn application_records_keep_absolute_bundles() {
    let records = application_records(
        &paths(&[
            "/Applications/Safari.app",
            "relative/Notes.app",
            "/Applications/Utilities",
            "/System/Applications/Notes.app",
        ]),
        &[],
    );
    let titles: Vec<&str> = records.iter().map(|record| record.title.as_str()).collect();
    assert_eq!(titles, ["Safari", "Notes"]);
    assert_eq!(records[1].path, "/System/Applications/Notes.app");
}

#[test]
fn the_core_catalog_adds_the_commands_once_per_title() {
    let records = application_records(
        &paths(&[
            "/Applications/Safari.app",
            "/Users/someone/Applications/Safari.app",
        ]),
        &[],
    );
    let items = catalog_items(&records);
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].title, "Safari");
}

#[test]
fn display_names_title_the_records_and_the_core_keeps_the_renamed_bundle() {
    let records = application_records(
        &paths(&[
            "/System/Applications/Siri.app",
            "/System/Applications/Siri AI.app",
        ]),
        &paths(&["Siri.app", "Siri.app"]),
    );
    let items = catalog_items(&records);
    assert_eq!(items[0].title, "Siri");
    assert_eq!(items[0].identifier(), "/System/Applications/Siri AI.app");
    assert_eq!(items.len(), 3);
}

#[test]
fn settings_panes_keep_their_localized_names_and_open_by_identifier() {
    assert!(declares_settings_extension(
        "<key>EXExtensionPointIdentifier</key>\n<string>com.apple.Settings.extension.ui</string>"
    ));
    assert!(!declares_settings_extension(
        "<string>com.apple.widgetkit-extension</string>"
    ));
    assert_eq!(
        settings_pane_title("Software Update").as_deref(),
        Some("Software Update")
    );
    assert_eq!(
        settings_pane_title("Wallet &\u{a0}Apple Pay").as_deref(),
        Some("Wallet & Apple Pay")
    );
    assert_eq!(settings_pane_title("HeadphoneSettingsExtension"), None);
    assert_eq!(settings_pane_title("PowerPreferences"), None);
    assert_eq!(settings_pane_title(""), None);
    assert_eq!(
        settings_pane_url("com.apple.settings.Storage").as_deref(),
        Some("x-apple.systempreferences:com.apple.settings.Storage")
    );
    assert_eq!(settings_pane_url("a b"), None);
    let panes = paths(&[
        "/System/Library/ExtensionKit/Extensions/Storage.appex",
        "/System/Library/ExtensionKit/Extensions/SiriPreferenceExtension.appex",
        "/System/Library/ExtensionKit/Extensions/Other.appex",
    ]);
    let mut records = application_records(
        &paths(&["/System/Applications/Siri AI.app"]),
        &paths(&["Siri.app"]),
    );
    records.extend(settings_pane_records(
        &panes,
        &paths(&["Storage", "Siri", "Storage"]),
    ));
    let items = catalog_items(&records);
    let kinds: Vec<(&str, bool)> = items
        .iter()
        .map(|item| {
            (
                item.title.as_str(),
                matches!(item.kind, CatalogItemKind::SettingsPane { .. }),
            )
        })
        .collect();
    assert_eq!(kinds[..2], [("Siri", false), ("Storage", true)]);
    assert!(!kinds.contains(&("Siri", true)));
    assert_eq!(items[1].subtitle(), "System Settings");
    assert_eq!(items[1].accessory(), "System Setting");
}

#[test]
fn the_information_script_quotes_the_path() {
    assert_eq!(applescript_string("a\"b\\c"), "\"a\\\"b\\\\c\"");
    let script = information_window_script("/Applications/Safari.app");
    assert!(script.contains("POSIX file \"/Applications/Safari.app\" as alias"));
}
