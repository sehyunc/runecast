use launcher_core::default_launcher::{
    DEFAULT_LAUNCHER_TITLE, DefaultLauncherObservation, DefaultLauncherReport, LoginItemRemoval,
    default_launcher_step, is_default_launcher, report_detail,
};
use launcher_core::launcher_catalog::{ALL_LAUNCHER_COMMANDS, LauncherCommand};
use launcher_core::launcher_navigation::{LauncherView, PanelStatus};
use launcher_core::launcher_reducer::apply;
use launcher_core::launcher_state::{
    Environment, KeyInput, LauncherConfiguration, LauncherEffect, LauncherEvent, LauncherState,
};
use launcher_core::setup_checklist::{
    DataDirectoryLocation, HotkeyObservation, LoginItemState, SetupAction, SetupObservation,
    SetupRequirement,
};
use launcher_core::view_state::{ViewState, view_state};

const HIDDEN: PanelStatus = PanelStatus {
    visible: false,
    key: false,
};

fn observation(chord: &str, start_at_login: bool, raycast_installed: bool) -> SetupObservation {
    SetupObservation {
        accessibility_trusted: true,
        start_at_login_requested: start_at_login,
        login_item: LoginItemState::Enabled,
        hotkey: HotkeyObservation {
            chord: chord.to_owned(),
            registered: true,
            spotlight_holds_chord: false,
            raycast_running: raycast_installed,
        },
        settings_path: "/Users/person/data/settings.json".to_owned(),
        settings_file_present: true,
        data_directory: "/Users/person/data".to_owned(),
        data_directory_location: DataDirectoryLocation::Default,
        application_version: "0.1.0-beta.1 (57)".to_owned(),
        default_launcher: DefaultLauncherObservation {
            raycast_installed,
            spotlight_holds_command_space: false,
            report: None,
        },
    }
}

fn report(hotkey_registered: bool, removal: LoginItemRemoval) -> DefaultLauncherReport {
    DefaultLauncherReport {
        raycast_quit: Some(true),
        raycast_login_item: Some(removal),
        hotkey_registered,
        start_at_login: true,
    }
}

#[test]
fn a_raycast_user_is_offered_the_switch_and_others_see_it_as_optional() {
    let raycast = default_launcher_step(&observation("alt+space", false, true));
    assert!(!raycast.satisfied);
    assert_eq!(raycast.status, "Raycast Is Default");
    assert_eq!(raycast.action, SetupAction::MakeDefaultLauncher);
    assert_eq!(raycast.action_title, "Make Runecast Default");
    let plain = default_launcher_step(&observation("alt+space", false, false));
    assert!(plain.satisfied);
    assert_eq!(plain.status, "Optional");
    assert_eq!(plain.action, SetupAction::MakeDefaultLauncher);
}

#[test]
fn spotlight_on_command_space_asks_for_keyboard_shortcuts_first() {
    let mut held = observation("alt+space", true, true);
    held.default_launcher.spotlight_holds_command_space = true;
    held.default_launcher.report = Some(report(false, LoginItemRemoval::Removed));
    let step = default_launcher_step(&held);
    assert!(!step.satisfied);
    assert_eq!(step.action, SetupAction::OpenKeyboardShortcutsSettings);
    assert_eq!(step.action_title, "Open Keyboard Shortcuts");
    assert!(step.detail.contains("Show Spotlight search"));
    held.default_launcher.spotlight_holds_command_space = false;
    let retry = default_launcher_step(&held);
    assert_eq!(retry.action, SetupAction::MakeDefaultLauncher);
    assert_eq!(retry.action_title, "Try Again");
    assert_eq!(retry.status, "Not Default");
    assert!(
        retry.detail.contains("the previous hotkey stays"),
        "{}",
        retry.detail
    );
}

#[test]
fn the_default_state_reports_each_step_and_offers_the_restore() {
    let mut switched = observation("cmd+space", true, true);
    assert!(is_default_launcher(&switched));
    switched.default_launcher.report = Some(report(true, LoginItemRemoval::Denied));
    let step = default_launcher_step(&switched);
    assert!(step.satisfied);
    assert_eq!(step.status, "Default");
    assert_eq!(step.action, SetupAction::RestoreRaycast);
    assert_eq!(step.action_title, "Restore Raycast");
    assert_eq!(
        step.detail,
        "Raycast quit \u{00B7} remove Raycast in System Settings > General > Login Items \
         \u{00B7} \u{2318}Space registered \u{00B7} starts at login"
    );
    let without_raycast = default_launcher_step(&observation("cmd+space", true, false));
    assert_eq!(without_raycast.action_title, "Restore \u{2325}Space Hotkey");
    assert!(!is_default_launcher(&observation("cmd+space", false, true)));
    let skipped = DefaultLauncherReport {
        raycast_quit: None,
        raycast_login_item: None,
        hotkey_registered: true,
        start_at_login: true,
    };
    assert_eq!(
        report_detail(&skipped),
        "\u{2318}Space registered \u{00B7} starts at login"
    );
}

struct Session {
    state: Option<LauncherState>,
    environment: Environment,
}

impl Session {
    fn new() -> Session {
        let configuration = LauncherConfiguration {
            commands: ALL_LAUNCHER_COMMANDS.to_vec(),
            ..LauncherConfiguration::standard()
        };
        let mut session = Session {
            state: Some(LauncherState::new(configuration)),
            environment: Environment {
                wall_seconds: 1_800_000_000,
                uptime_seconds: 1000.0,
                utc_offset_seconds: 0,
            },
        };
        session.send(LauncherEvent::Hotkey(HIDDEN));
        session
    }

    fn send(&mut self, event: LauncherEvent) -> Vec<LauncherEffect> {
        let state = self.state.take().expect("the session holds a state");
        let (next, effects) = apply(state, event, &self.environment);
        self.state = Some(next);
        effects
    }

    fn view_state(&self) -> ViewState {
        view_state(
            self.state.as_ref().expect("the session holds a state"),
            &self.environment,
        )
    }

    fn first_title(&mut self, query: &str) -> String {
        self.send(LauncherEvent::Key(KeyInput::QueryText(query.to_owned())));
        self.view_state()
            .rows
            .first()
            .map(|row| row.title.clone())
            .unwrap_or_default()
    }
}

#[test]
fn the_root_command_is_found_by_its_title_and_its_keywords() {
    let mut session = Session::new();
    for query in ["default", "raycast", "cmd space", "make runecast"] {
        assert_eq!(
            session.first_title(query),
            DEFAULT_LAUNCHER_TITLE,
            "{query}"
        );
    }
    let root_titles: Vec<String> = {
        session.send(LauncherEvent::Key(KeyInput::QueryText(String::new())));
        session
            .view_state()
            .rows
            .into_iter()
            .map(|row| row.title)
            .collect()
    };
    assert!(!root_titles.contains(&DEFAULT_LAUNCHER_TITLE.to_owned()));
    assert_eq!(
        LauncherCommand::from_identifier("command:default_launcher"),
        Some(LauncherCommand::DefaultLauncher)
    );
}

#[test]
fn the_root_command_opens_the_checklist_on_the_default_launcher_step() {
    let mut session = Session::new();
    let mut needs_accessibility = observation("alt+space", false, false);
    needs_accessibility.accessibility_trusted = false;
    session.send(LauncherEvent::SetupObserved(needs_accessibility));
    session.first_title("raycast");
    session.send(LauncherEvent::Key(KeyInput::Enter));
    let state = session.view_state();
    assert_eq!(state.view, LauncherView::Setup);
    assert_eq!(state.rows[0].title, DEFAULT_LAUNCHER_TITLE);
    assert_eq!(state.selection, Some(0));
    assert_eq!(
        state.primary_action_title.as_deref(),
        Some("Make Runecast Default")
    );
    let effects = session.send(LauncherEvent::Key(KeyInput::Enter));
    assert_eq!(
        effects,
        [LauncherEffect::PerformSetupAction(
            SetupAction::MakeDefaultLauncher
        )]
    );
    session.send(LauncherEvent::Key(KeyInput::Escape));
    session.send(LauncherEvent::OpenCommand(LauncherCommand::SetUp));
    let checklist = session.view_state();
    assert_eq!(checklist.rows[0].title, "Accessibility");
    assert_eq!(
        SetupRequirement::DefaultLauncher.title(),
        DEFAULT_LAUNCHER_TITLE
    );
}

impl Session {
    fn row_titles(&self) -> Vec<String> {
        self.view_state()
            .rows
            .into_iter()
            .map(|row| row.title)
            .collect()
    }
}

#[test]
fn the_root_command_leaves_search_once_runecast_is_the_default_launcher() {
    let mut session = Session::new();
    session.send(LauncherEvent::SetupObserved(observation(
        "alt+space",
        false,
        true,
    )));
    assert_eq!(session.first_title("raycast"), DEFAULT_LAUNCHER_TITLE);
    session.send(LauncherEvent::Key(KeyInput::Enter));
    session.send(LauncherEvent::Key(KeyInput::Escape));
    session.send(LauncherEvent::SetupObserved(observation(
        "cmd+space",
        true,
        true,
    )));
    for query in ["", "default", "raycast", "make runecast"] {
        session.send(LauncherEvent::Key(KeyInput::QueryText(query.to_owned())));
        assert!(
            !session
                .row_titles()
                .contains(&DEFAULT_LAUNCHER_TITLE.to_owned()),
            "{query}"
        );
    }
    session.send(LauncherEvent::OpenCommand(LauncherCommand::SetUp));
    let checklist = session.view_state();
    let step = checklist
        .rows
        .iter()
        .find(|row| row.title == DEFAULT_LAUNCHER_TITLE)
        .expect("the checklist keeps the step");
    assert_eq!(step.accessory, "Default");
    session.send(LauncherEvent::Key(KeyInput::Escape));
    session.send(LauncherEvent::Key(KeyInput::QueryText(
        "default".to_owned(),
    )));
    session.send(LauncherEvent::SetupObserved(observation(
        "alt+space",
        false,
        true,
    )));
    assert_eq!(
        session.row_titles().first().map(String::as_str),
        Some(DEFAULT_LAUNCHER_TITLE)
    );
}
