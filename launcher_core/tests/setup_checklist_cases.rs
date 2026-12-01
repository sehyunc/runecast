use launcher_core::action_panel::{ActionShortcut, ActionSymbol, LauncherAction};
use launcher_core::default_launcher::DefaultLauncherObservation;
use launcher_core::launcher_catalog::{
    ALL_LAUNCHER_COMMANDS, LAUNCHER_COMMANDS, LauncherCommand, catalog_items,
};
use launcher_core::launcher_navigation::{LauncherView, PanelStatus};
use launcher_core::launcher_reducer::apply;
use launcher_core::launcher_state::{
    Environment, KeyInput, LauncherConfiguration, LauncherEffect, LauncherEvent, LauncherState,
};
use launcher_core::setup_checklist::{
    DataDirectoryLocation, HotkeyObservation, LoginItemState, SetupAction, SetupObservation,
    SetupRequirement, presents_setup_at_first_hotkey, raycast_may_hold_chord, setup_items,
    setup_section_title, spotlight_holds_chord,
};
use launcher_core::view_state::{IconKey, RowKind, ViewState, view_state};
use launcher_core::view_state_decoding::parse_view_state_json;
use launcher_core::view_state_encoding::view_state_json;

const HIDDEN: PanelStatus = PanelStatus {
    visible: false,
    key: false,
};

fn healthy_observation() -> SetupObservation {
    SetupObservation {
        accessibility_trusted: true,
        start_at_login_requested: true,
        login_item: LoginItemState::Enabled,
        hotkey: HotkeyObservation {
            chord: "alt+space".to_owned(),
            registered: true,
            spotlight_holds_chord: false,
            raycast_running: false,
        },
        settings_path: "/Users/person/Library/Application Support/dev.runecast.app/settings.json"
            .to_owned(),
        settings_file_present: true,
        data_directory: "/Users/person/Library/Application Support/dev.runecast.app".to_owned(),
        data_directory_location: DataDirectoryLocation::Default,
        application_version: "0.1.0-beta.1 (57)".to_owned(),
        default_launcher: DefaultLauncherObservation::default(),
    }
}

fn first_run_observation() -> SetupObservation {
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
        settings_file_present: false,
        ..healthy_observation()
    }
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
        Session {
            state: Some(LauncherState::new(configuration)),
            environment: Environment {
                wall_seconds: 1_800_000_000,
                uptime_seconds: 1000.0,
                utc_offset_seconds: 0,
            },
        }
    }

    fn send(&mut self, event: LauncherEvent) -> Vec<LauncherEffect> {
        let state = self.state.take().expect("the session holds a state");
        let (next, effects) = apply(state, event, &self.environment);
        self.state = Some(next);
        effects
    }

    fn key(&mut self, key: KeyInput) -> Vec<LauncherEffect> {
        self.send(LauncherEvent::Key(key))
    }

    fn view_state(&self) -> ViewState {
        view_state(
            self.state.as_ref().expect("the session holds a state"),
            &self.environment,
        )
    }

    fn row_titles(&self) -> Vec<String> {
        self.view_state()
            .rows
            .iter()
            .map(|row| row.title.clone())
            .collect()
    }

    fn open_setup_from_search(&mut self) {
        self.send(LauncherEvent::SetupObserved(first_run_observation()));
        self.send(LauncherEvent::Hotkey(HIDDEN));
        self.key(KeyInput::QueryText("set up".to_owned()));
        assert_eq!(
            self.row_titles().first().map(String::as_str),
            Some("Set Up Runecast")
        );
        self.key(KeyInput::Enter);
        assert_eq!(self.view_state().view, LauncherView::Setup);
    }
}

#[test]
fn the_standard_catalog_keeps_two_commands_and_the_runecast_catalog_adds_setup() {
    let standard = catalog_items(&[]);
    assert_eq!(standard.len(), LAUNCHER_COMMANDS.len());
    let mut session = Session::new();
    session.send(LauncherEvent::Hotkey(HIDDEN));
    let state = session.view_state();
    assert_eq!(state.rows.len(), 3);
    let setup = &state.rows[2];
    assert_eq!(setup.title, "Set Up Runecast");
    assert_eq!(setup.subtitle, "Runecast");
    assert_eq!(setup.accessory, "Command");
    assert_eq!(setup.icon, IconKey::Command(LauncherCommand::SetUp));
    for query in ["set up runecast", "runecast"] {
        session.send(LauncherEvent::Key(KeyInput::QueryText(query.to_owned())));
        assert!(
            session
                .row_titles()
                .iter()
                .any(|title| title == "Set Up Runecast"),
            "{query}"
        );
    }
    assert_eq!(
        state
            .sections
            .last()
            .map(|section| section.header.title.as_str()),
        Some("Commands")
    );
    assert_eq!(
        LauncherCommand::from_identifier("command:set_up"),
        Some(LauncherCommand::SetUp)
    );
}

#[test]
fn warnings_lead_the_checklist_in_requirement_order() {
    let items = setup_items(&first_run_observation());
    let order: Vec<SetupRequirement> = items.iter().map(|item| item.requirement).collect();
    assert_eq!(
        order,
        vec![
            SetupRequirement::Accessibility,
            SetupRequirement::Hotkey,
            SetupRequirement::DefaultLauncher,
            SetupRequirement::StartAtLogin,
            SetupRequirement::SettingsFile,
            SetupRequirement::ClipboardHistory,
        ]
    );
    let warned: Vec<bool> = items.iter().map(|item| !item.satisfied).collect();
    assert_eq!(warned, vec![true, true, false, false, false, false]);
    assert_eq!(items[0].action, SetupAction::RequestAccessibility);
    assert_eq!(items[0].action_title, "Grant Accessibility");
    assert_eq!(items[1].action, SetupAction::OpenKeyboardShortcutsSettings);
    assert_eq!(items[4].action_title, "Create and Show Settings File");
}

#[test]
fn a_healthy_setup_shows_every_requirement_met() {
    let items = setup_items(&healthy_observation());
    assert!(items.iter().all(|item| item.satisfied));
    assert!(
        items
            .iter()
            .all(|item| item.status_symbol() == ActionSymbol::StatusSatisfied)
    );
    let login = items
        .iter()
        .find(|item| item.requirement == SetupRequirement::StartAtLogin)
        .expect("the login item is listed");
    assert_eq!(login.action, SetupAction::DisableStartAtLogin);
    assert_eq!(login.status, "On");
}

#[test]
fn the_hotkey_row_names_each_conflict() {
    let raycast = SetupObservation {
        hotkey: HotkeyObservation {
            raycast_running: true,
            ..healthy_observation().hotkey
        },
        ..healthy_observation()
    };
    let hotkey = setup_items(&raycast)
        .into_iter()
        .find(|item| item.requirement == SetupRequirement::Hotkey)
        .expect("the hotkey is listed");
    assert!(!hotkey.satisfied);
    assert_eq!(hotkey.action, SetupAction::ExplainHotkeyConflict);
    assert!(hotkey.detail.contains("Raycast"));
    let failed = SetupObservation {
        hotkey: HotkeyObservation {
            chord: "f19".to_owned(),
            registered: false,
            ..healthy_observation().hotkey
        },
        ..healthy_observation()
    };
    let hotkey = setup_items(&failed)
        .into_iter()
        .find(|item| item.requirement == SetupRequirement::Hotkey)
        .expect("the hotkey is listed");
    assert_eq!(hotkey.status, "Not Registered");
    assert_eq!(hotkey.action, SetupAction::RevealSettingsFile);
}

#[test]
fn the_login_item_warns_only_when_requested() {
    let approval = SetupObservation {
        login_item: LoginItemState::RequiresApproval,
        ..healthy_observation()
    };
    let item = setup_items(&approval)
        .into_iter()
        .next()
        .expect("a warning leads");
    assert_eq!(item.requirement, SetupRequirement::StartAtLogin);
    assert_eq!(item.action, SetupAction::OpenLoginItemsSettings);
    let declined = SetupObservation {
        start_at_login_requested: false,
        login_item: LoginItemState::Unavailable,
        ..healthy_observation()
    };
    assert!(setup_items(&declined).iter().all(|item| item.satisfied));
}

#[test]
fn spotlight_and_raycast_decisions() {
    assert!(spotlight_holds_chord("cmd+space", None));
    assert!(spotlight_holds_chord("cmd+space", Some(true)));
    assert!(!spotlight_holds_chord("cmd+space", Some(false)));
    assert!(!spotlight_holds_chord("alt+space", Some(true)));
    assert!(raycast_may_hold_chord("alt+space", true, true));
    assert!(raycast_may_hold_chord("f19", false, true));
    assert!(!raycast_may_hold_chord("f19", true, true));
    assert!(!raycast_may_hold_chord("alt+space", false, false));
}

#[test]
fn the_first_run_decision_shows_the_setup_view_once() {
    assert!(presents_setup_at_first_hotkey(false, false, true));
    assert!(!presents_setup_at_first_hotkey(true, false, true));
    assert!(!presents_setup_at_first_hotkey(false, true, true));
    assert!(!presents_setup_at_first_hotkey(false, false, false));
}

#[test]
fn the_setup_view_lists_rows_runs_actions_and_returns_on_escape() {
    let mut session = Session::new();
    session.open_setup_from_search();
    let state = session.view_state();
    assert_eq!(state.rows.len(), 6);
    assert_eq!(state.rows[0].kind, RowKind::SetupRequirement);
    assert_eq!(state.rows[0].accessory, "Not Granted");
    assert_eq!(
        state.rows[0].icon,
        IconKey::Symbol(ActionSymbol::StatusWarning)
    );
    assert_eq!(
        state.primary_action_title.as_deref(),
        Some("Grant Accessibility")
    );
    assert_eq!(
        state
            .action_bar
            .command
            .as_ref()
            .map(|pill| pill.title.as_str()),
        Some("Set Up Runecast")
    );
    let effects = session.key(KeyInput::Enter);
    assert_eq!(
        effects,
        vec![LauncherEffect::PerformSetupAction(
            SetupAction::RequestAccessibility
        )]
    );
    assert!(
        session.view_state().panel_visible,
        "the checklist stays open"
    );
    session.key(KeyInput::Escape);
    let root = session.view_state();
    assert_eq!(root.view, LauncherView::Root);
    assert_eq!(root.query, "set up");
}

#[test]
fn the_action_panel_names_the_row_action_and_reveals_the_data_directory() {
    let mut session = Session::new();
    session.open_setup_from_search();
    session.key(KeyInput::Down);
    session.key(KeyInput::CommandK);
    let panel = session
        .view_state()
        .action_panel
        .expect("the action panel opens");
    let titles: Vec<&str> = panel.rows.iter().map(|row| row.title.as_str()).collect();
    assert_eq!(
        titles,
        vec![
            "Open Keyboard Shortcuts",
            "Show Data Directory in Finder",
            "Copy Diagnostics"
        ]
    );
    let effects = session.key(KeyInput::Down);
    assert!(effects.is_empty());
    let effects = session.key(KeyInput::Enter);
    assert_eq!(
        effects,
        vec![LauncherEffect::PerformSetupAction(
            SetupAction::RevealDataDirectory
        )]
    );
    assert_eq!(LauncherAction::RunSetupAction.symbol(), ActionSymbol::Gear);
}

#[test]
fn copy_diagnostics_runs_from_the_action_panel_and_its_shortcut() {
    let mut session = Session::new();
    session.open_setup_from_search();
    session.key(KeyInput::CommandK);
    session.key(KeyInput::ActionQueryText("diagnostics".to_owned()));
    let effects = session.key(KeyInput::Enter);
    assert_eq!(
        effects,
        vec![LauncherEffect::PerformSetupAction(
            SetupAction::CopyDiagnostics
        )]
    );
    let effects = session.key(KeyInput::Shortcut(ActionShortcut::CommandShiftC));
    assert_eq!(
        effects,
        vec![LauncherEffect::PerformSetupAction(
            SetupAction::CopyDiagnostics
        )]
    );
    assert_eq!(
        SetupAction::from_name("copy_diagnostics"),
        Some(SetupAction::CopyDiagnostics)
    );
    assert_eq!(
        LauncherAction::CopyDiagnostics.symbol(),
        ActionSymbol::CopyDocument
    );
}

#[test]
fn the_checklist_header_shows_the_runecast_version() {
    let mut session = Session::new();
    session.open_setup_from_search();
    let state = session.view_state();
    assert_eq!(
        state.section_header.map(|header| header.title),
        Some("Checklist - Runecast 0.1.0-beta.1 (57)".to_owned())
    );
    assert_eq!(setup_section_title(""), "Checklist");
    assert_eq!(setup_section_title("  "), "Checklist");
}

#[test]
fn a_new_observation_keeps_the_selected_requirement_and_the_open_panel() {
    let mut session = Session::new();
    session.open_setup_from_search();
    session.key(KeyInput::Down);
    session.key(KeyInput::CommandK);
    let granted = SetupObservation {
        accessibility_trusted: true,
        ..first_run_observation()
    };
    session.send(LauncherEvent::SetupObserved(granted));
    let state = session.view_state();
    assert_eq!(state.rows[0].title, "Hotkey");
    assert_eq!(state.selection, Some(0));
    assert!(state.action_panel.is_some(), "the panel stays open");
    assert_eq!(state.rows[1].title, "Make Runecast your default launcher");
    assert_eq!(state.rows[2].title, "Accessibility");
    assert_eq!(state.rows[2].accessory, "Granted");
}

#[test]
fn open_command_shows_the_setup_view_only_on_a_visible_panel() {
    let mut session = Session::new();
    session.send(LauncherEvent::SetupObserved(first_run_observation()));
    session.send(LauncherEvent::OpenCommand(LauncherCommand::SetUp));
    assert_eq!(session.view_state().view, LauncherView::Root);
    session.send(LauncherEvent::Hotkey(HIDDEN));
    session.send(LauncherEvent::OpenCommand(LauncherCommand::SetUp));
    assert_eq!(session.view_state().view, LauncherView::Setup);
    let mut standard = Session::new();
    standard.state = Some(LauncherState::new(LauncherConfiguration::standard()));
    standard.send(LauncherEvent::Hotkey(HIDDEN));
    standard.send(LauncherEvent::OpenCommand(LauncherCommand::SetUp));
    assert_eq!(standard.view_state().view, LauncherView::Root);
}

#[test]
fn the_setup_view_state_round_trips_through_json() {
    let mut session = Session::new();
    session.open_setup_from_search();
    let state = session.view_state();
    let decoded = parse_view_state_json(&view_state_json(&state)).expect("the document parses");
    assert_eq!(decoded, state);
}
