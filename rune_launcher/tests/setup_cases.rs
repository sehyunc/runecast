use launcher_core::default_launcher::DefaultLauncherObservation;
use launcher_core::launcher_catalog::{ALL_LAUNCHER_COMMANDS, LauncherCommand};
use launcher_core::launcher_navigation::{LauncherView, PanelStatus};
use launcher_core::launcher_reducer::apply;
use launcher_core::launcher_state::{
    Environment, LauncherConfiguration, LauncherEvent, LauncherState,
};
use launcher_core::setup_checklist::{
    DataDirectoryLocation, HotkeyObservation, LoginItemState, SetupObservation,
};
use launcher_core::view_state::{ViewState, view_state};
use launcher_core::view_state_decoding::parse_view_state_json;
use rune_launcher::model::launcher_settings::{
    AppearancePreference, LauncherSettings, SettingsSource, read_settings, settings_file_text,
};
use rune_launcher::model::login_item_policy::LoginItemStatus;
use rune_launcher::model::setup_policy::{
    UNKNOWN_HOTKEY_HOLDER, hotkey_conflict_message, hotkey_holder, login_item_state,
    persisted_settings,
};

const SETUP_RENDER_STATE_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/setup_checklist_view_state.json"
);

fn render_observation() -> SetupObservation {
    SetupObservation {
        accessibility_trusted: false,
        start_at_login_requested: false,
        login_item: LoginItemState::NotRegistered,
        hotkey: HotkeyObservation {
            chord: "cmd+space".to_owned(),
            registered: true,
            spotlight_holds_chord: true,
            raycast_running: false,
        },
        settings_path: concat!(
            "/Users/evaluator/Library/Application Support/",
            "dev.runecast.app/settings.json"
        )
        .to_owned(),
        settings_file_present: false,
        data_directory: "/Users/evaluator/Library/Application Support/dev.runecast.app".to_owned(),
        data_directory_location: DataDirectoryLocation::Default,
        application_version: "0.1.0-beta.1 (build 57)".to_owned(),
        default_launcher: DefaultLauncherObservation::default(),
    }
}

fn setup_view_state() -> ViewState {
    let environment = Environment {
        wall_seconds: 1_800_000_000,
        uptime_seconds: 1000.0,
        utc_offset_seconds: 0,
    };
    let configuration = LauncherConfiguration {
        commands: ALL_LAUNCHER_COMMANDS.to_vec(),
        ..LauncherConfiguration::standard()
    };
    let mut state = LauncherState::new(configuration);
    let hidden = PanelStatus {
        visible: false,
        key: false,
    };
    for event in [
        LauncherEvent::SetupObserved(render_observation()),
        LauncherEvent::Hotkey(hidden),
        LauncherEvent::OpenCommand(LauncherCommand::SetUp),
    ] {
        state = apply(state, event, &environment).0;
    }
    view_state(&state, &environment)
}

#[test]
fn the_setup_render_state_matches_the_core_projection() {
    let projected = setup_view_state();
    assert_eq!(projected.view, LauncherView::Setup);
    assert!(projected.panel_visible);
    let text = std::fs::read_to_string(SETUP_RENDER_STATE_PATH).expect("the fixture exists");
    let stored = parse_view_state_json(&text).expect("the fixture parses");
    assert_eq!(stored, projected);
}

#[test]
fn the_login_item_state_follows_the_service_inside_a_bundle_only() {
    assert_eq!(
        login_item_state(true, Some(LoginItemStatus::Enabled)),
        LoginItemState::Enabled
    );
    assert_eq!(
        login_item_state(true, Some(LoginItemStatus::RequiresApproval)),
        LoginItemState::RequiresApproval
    );
    assert_eq!(
        login_item_state(true, Some(LoginItemStatus::NotFound)),
        LoginItemState::NotRegistered
    );
    assert_eq!(
        login_item_state(false, Some(LoginItemStatus::Enabled)),
        LoginItemState::Unavailable
    );
    assert_eq!(login_item_state(true, None), LoginItemState::Unavailable);
}

#[test]
fn a_created_settings_file_keeps_the_current_values() {
    let absent = LauncherSettings {
        appearance: AppearancePreference::Dark,
        ..LauncherSettings::absent()
    };
    let persisted = persisted_settings(&absent, "cmd+space");
    assert_eq!(persisted.hotkey, "cmd+space");
    assert_eq!(persisted.source, SettingsSource::File);
    let from_file = LauncherSettings {
        hotkey: "alt+space".to_owned(),
        favorites: Some(vec!["Safari".to_owned(), "Notes \"Work\"".to_owned()]),
        starts_at_login: true,
        ..LauncherSettings::file_defaults()
    };
    let kept = persisted_settings(&from_file, "f19");
    assert_eq!(kept.hotkey, "alt+space", "a launch option is not persisted");
    let reading = read_settings(Some(settings_file_text(&kept).as_bytes()));
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
    assert_eq!(reading.settings, kept);
    let dark = read_settings(Some(settings_file_text(&persisted).as_bytes()));
    assert_eq!(dark.settings, persisted);
    assert_eq!(dark.settings.favorites, None);
}

#[test]
fn the_conflict_message_names_raycast_and_the_chord() {
    let (message, detail) = hotkey_conflict_message("alt+space");
    assert!(message.contains("Raycast"));
    assert!(message.contains("alt+space"));
    assert!(detail.contains("settings file"));
    assert!(!detail.contains("quit"), "the launcher never quits Raycast");
}

#[test]
fn the_hotkey_holder_names_a_known_owner_or_a_general_holder() {
    assert_eq!(hotkey_holder(Some("Spotlight")), "Spotlight");
    assert_eq!(hotkey_holder(Some("  ")), UNKNOWN_HOTKEY_HOLDER);
    assert_eq!(hotkey_holder(None), UNKNOWN_HOTKEY_HOLDER);
    assert_eq!(hotkey_holder(Some(&"x".repeat(65))), UNKNOWN_HOTKEY_HOLDER);
}
