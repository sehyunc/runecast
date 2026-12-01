use crate::action_panel::ActionSymbol;
use crate::default_launcher::{
    DEFAULT_LAUNCHER_TITLE, DefaultLauncherObservation, default_launcher_step,
};

pub const SPOTLIGHT_CHORD: &str = "cmd+space";
pub const RAYCAST_DEFAULT_CHORD: &str = "alt+space";
pub const SETUP_REQUIREMENT_COUNT: usize = 6;
pub const SETUP_SECTION_TITLE: &str = "Checklist";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SetupRequirement {
    DefaultLauncher,
    Accessibility,
    StartAtLogin,
    Hotkey,
    SettingsFile,
    ClipboardHistory,
}

pub const SETUP_REQUIREMENTS: [SetupRequirement; SETUP_REQUIREMENT_COUNT] = [
    SetupRequirement::DefaultLauncher,
    SetupRequirement::Accessibility,
    SetupRequirement::StartAtLogin,
    SetupRequirement::Hotkey,
    SetupRequirement::SettingsFile,
    SetupRequirement::ClipboardHistory,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SetupAction {
    RequestAccessibility,
    EnableStartAtLogin,
    DisableStartAtLogin,
    OpenLoginItemsSettings,
    OpenKeyboardShortcutsSettings,
    ExplainHotkeyConflict,
    RevealSettingsFile,
    RevealDataDirectory,
    CopyDiagnostics,
    MakeDefaultLauncher,
    RestoreRaycast,
}

pub const SETUP_ACTIONS: [SetupAction; 11] = [
    SetupAction::RequestAccessibility,
    SetupAction::EnableStartAtLogin,
    SetupAction::DisableStartAtLogin,
    SetupAction::OpenLoginItemsSettings,
    SetupAction::OpenKeyboardShortcutsSettings,
    SetupAction::ExplainHotkeyConflict,
    SetupAction::RevealSettingsFile,
    SetupAction::RevealDataDirectory,
    SetupAction::CopyDiagnostics,
    SetupAction::MakeDefaultLauncher,
    SetupAction::RestoreRaycast,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LoginItemState {
    Enabled,
    RequiresApproval,
    NotRegistered,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DataDirectoryLocation {
    Default,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyObservation {
    pub chord: String,
    pub registered: bool,
    pub spotlight_holds_chord: bool,
    pub raycast_running: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupObservation {
    pub accessibility_trusted: bool,
    pub start_at_login_requested: bool,
    pub login_item: LoginItemState,
    pub hotkey: HotkeyObservation,
    pub settings_path: String,
    pub settings_file_present: bool,
    pub data_directory: String,
    pub data_directory_location: DataDirectoryLocation,
    pub application_version: String,
    pub default_launcher: DefaultLauncherObservation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupItem {
    pub requirement: SetupRequirement,
    pub satisfied: bool,
    pub title: String,
    pub detail: String,
    pub status: String,
    pub action: SetupAction,
    pub action_title: String,
}

impl SetupRequirement {
    #[must_use]
    pub fn title(self) -> &'static str {
        let title = match self {
            SetupRequirement::DefaultLauncher => DEFAULT_LAUNCHER_TITLE,
            SetupRequirement::Accessibility => "Accessibility",
            SetupRequirement::StartAtLogin => "Start at Login",
            SetupRequirement::Hotkey => "Hotkey",
            SetupRequirement::SettingsFile => "Settings File",
            SetupRequirement::ClipboardHistory => "Clipboard History",
        };
        assert!(!title.is_empty(), "a requirement has a title");
        assert!(title.is_ascii(), "a requirement title is ASCII");
        title
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        let name = match self {
            SetupRequirement::DefaultLauncher => "default_launcher",
            SetupRequirement::Accessibility => "accessibility",
            SetupRequirement::StartAtLogin => "start_at_login",
            SetupRequirement::Hotkey => "hotkey",
            SetupRequirement::SettingsFile => "settings_file",
            SetupRequirement::ClipboardHistory => "clipboard_history",
        };
        assert!(!name.is_empty(), "a requirement has a name");
        assert!(!name.contains(' '), "a requirement name is one word");
        name
    }
}

impl SetupAction {
    #[must_use]
    pub fn name(self) -> &'static str {
        let name = match self {
            SetupAction::RequestAccessibility => "request_accessibility",
            SetupAction::EnableStartAtLogin => "enable_start_at_login",
            SetupAction::DisableStartAtLogin => "disable_start_at_login",
            SetupAction::OpenLoginItemsSettings => "open_login_items_settings",
            SetupAction::OpenKeyboardShortcutsSettings => "open_keyboard_shortcuts_settings",
            SetupAction::ExplainHotkeyConflict => "explain_hotkey_conflict",
            SetupAction::RevealSettingsFile => "reveal_settings_file",
            SetupAction::RevealDataDirectory => "reveal_data_directory",
            SetupAction::CopyDiagnostics => "copy_diagnostics",
            SetupAction::MakeDefaultLauncher => "make_default_launcher",
            SetupAction::RestoreRaycast => "restore_raycast",
        };
        assert!(!name.is_empty(), "an action has a name");
        assert!(!name.contains(' '), "an action name is one word");
        name
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<SetupAction> {
        let action = SETUP_ACTIONS
            .iter()
            .copied()
            .find(|action| action.name() == name);
        assert!(
            action.is_none_or(|found| found.name() == name),
            "the name round trips"
        );
        assert!(action.is_none() || name.is_ascii(), "a name is ASCII");
        action
    }
}

impl SetupItem {
    #[must_use]
    pub fn status_symbol(&self) -> ActionSymbol {
        let symbol = if self.satisfied {
            ActionSymbol::StatusSatisfied
        } else {
            ActionSymbol::StatusWarning
        };
        assert!(
            symbol != ActionSymbol::StatusWarning || !self.satisfied,
            "only an unmet requirement warns"
        );
        assert!(!self.title.is_empty(), "an item has a title");
        symbol
    }
}

#[must_use]
pub fn setup_section_title(application_version: &str) -> String {
    let version = application_version.trim();
    let title = if version.is_empty() {
        SETUP_SECTION_TITLE.to_owned()
    } else {
        format!("{SETUP_SECTION_TITLE} - Runecast {version}")
    };
    assert!(
        title.starts_with(SETUP_SECTION_TITLE),
        "the title names the checklist"
    );
    assert!(!title.contains('\n'), "a section title is one line");
    title
}

#[must_use]
pub fn spotlight_holds_chord(chord: &str, spotlight_entry_enabled: Option<bool>) -> bool {
    let holds = chord == SPOTLIGHT_CHORD && spotlight_entry_enabled.unwrap_or(true);
    assert!(
        !holds || chord == SPOTLIGHT_CHORD,
        "Spotlight holds cmd+space only"
    );
    assert!(
        !holds || spotlight_entry_enabled != Some(false),
        "a disabled Spotlight shortcut holds nothing"
    );
    holds
}

#[must_use]
pub fn raycast_may_hold_chord(chord: &str, registered: bool, raycast_running: bool) -> bool {
    let shared = chord == SPOTLIGHT_CHORD || chord == RAYCAST_DEFAULT_CHORD;
    let conflict = raycast_running && (shared || !registered);
    assert!(!conflict || raycast_running, "a conflict needs Raycast");
    assert!(
        !conflict || shared || !registered,
        "a conflict needs a shared chord or a failed registration"
    );
    conflict
}

#[must_use]
pub fn presents_setup_at_first_hotkey(
    accessibility_trusted: bool,
    presentation_recorded: bool,
    default_data_directory: bool,
) -> bool {
    let presents = !accessibility_trusted && !presentation_recorded && default_data_directory;
    assert!(
        !presents || !accessibility_trusted,
        "a trusted process needs no setup"
    );
    assert!(
        !presents || !presentation_recorded,
        "the setup view shows once"
    );
    presents
}

fn item(
    requirement: SetupRequirement,
    satisfied: bool,
    detail: &str,
    status: &str,
    action: (SetupAction, &str),
) -> SetupItem {
    assert!(!status.is_empty(), "an item shows a status");
    assert!(!action.1.is_empty(), "an action has a title");
    SetupItem {
        requirement,
        satisfied,
        title: requirement.title().to_owned(),
        detail: detail.replace('\n', " "),
        status: status.to_owned(),
        action: action.0,
        action_title: action.1.to_owned(),
    }
}

fn default_launcher_item(observation: &SetupObservation) -> SetupItem {
    let step = default_launcher_step(observation);
    let result = item(
        SetupRequirement::DefaultLauncher,
        step.satisfied,
        &step.detail,
        step.status,
        (step.action, step.action_title),
    );
    assert_eq!(result.action, step.action, "the step decides the action");
    assert_eq!(
        result.title, DEFAULT_LAUNCHER_TITLE,
        "the step has its title"
    );
    result
}

fn accessibility_item(observation: &SetupObservation) -> SetupItem {
    let trusted = observation.accessibility_trusted;
    let (detail, status, action_title) = if trusted {
        (
            "Paste posts Command-V",
            "Granted",
            "Open Accessibility Settings",
        )
    } else {
        (
            "Paste needs this permission",
            "Not Granted",
            "Grant Accessibility",
        )
    };
    let result = item(
        SetupRequirement::Accessibility,
        trusted,
        detail,
        status,
        (SetupAction::RequestAccessibility, action_title),
    );
    assert_eq!(result.satisfied, trusted, "the trust decides the status");
    assert_eq!(result.action, SetupAction::RequestAccessibility);
    result
}

fn start_at_login_item(observation: &SetupObservation) -> SetupItem {
    let requested = observation.start_at_login_requested;
    let (satisfied, detail, status, action) = match (requested, observation.login_item) {
        (false, _) => (
            true,
            "The launcher starts when you open it",
            "Off",
            (SetupAction::EnableStartAtLogin, "Turn On Start at Login"),
        ),
        (true, LoginItemState::Enabled) => (
            true,
            "The launcher starts when you log in",
            "On",
            (SetupAction::DisableStartAtLogin, "Turn Off Start at Login"),
        ),
        (true, LoginItemState::RequiresApproval) => (
            false,
            "Approve the launcher in Login Items",
            "Needs Approval",
            (
                SetupAction::OpenLoginItemsSettings,
                "Open Login Items Settings",
            ),
        ),
        (true, LoginItemState::NotRegistered | LoginItemState::Unavailable) => (
            false,
            "The login item is not registered",
            "Not Registered",
            (SetupAction::EnableStartAtLogin, "Register Login Item"),
        ),
    };
    let result = item(
        SetupRequirement::StartAtLogin,
        satisfied,
        detail,
        status,
        action,
    );
    assert!(requested || result.satisfied, "an unrequested item is met");
    assert!(
        result.satisfied || requested,
        "only a requested login item warns"
    );
    result
}

fn hotkey_item(observation: &SetupObservation) -> SetupItem {
    let chord = observation.hotkey.chord.as_str();
    let raycast = raycast_may_hold_chord(
        chord,
        observation.hotkey.registered,
        observation.hotkey.raycast_running,
    );
    let (satisfied, detail, status, action) = if observation.hotkey.spotlight_holds_chord {
        (
            false,
            format!("{chord} - Spotlight holds this shortcut"),
            "Spotlight Conflict",
            (
                SetupAction::OpenKeyboardShortcutsSettings,
                "Open Keyboard Shortcuts",
            ),
        )
    } else if raycast {
        (
            false,
            format!("{chord} - Raycast is running and may hold it"),
            "Raycast Conflict",
            (SetupAction::ExplainHotkeyConflict, "Show Raycast Conflict"),
        )
    } else if !observation.hotkey.registered {
        (
            false,
            format!("{chord} - another application holds it"),
            "Not Registered",
            (
                SetupAction::RevealSettingsFile,
                "Change Hotkey in Settings File",
            ),
        )
    } else {
        (
            true,
            chord.to_owned(),
            "Registered",
            (
                SetupAction::RevealSettingsFile,
                "Change Hotkey in Settings File",
            ),
        )
    };
    let result = item(SetupRequirement::Hotkey, satisfied, &detail, status, action);
    assert!(!chord.is_empty(), "a hotkey has a chord");
    assert!(
        !result.satisfied || observation.hotkey.registered,
        "a met hotkey is registered"
    );
    result
}

fn settings_file_item(observation: &SetupObservation) -> SetupItem {
    let present = observation.settings_file_present;
    let (status, action_title) = if present {
        ("Present", "Show Settings File in Finder")
    } else {
        ("Not Created", "Create and Show Settings File")
    };
    let result = item(
        SetupRequirement::SettingsFile,
        true,
        &observation.settings_path,
        status,
        (SetupAction::RevealSettingsFile, action_title),
    );
    assert!(result.satisfied, "the defaults apply without a file");
    assert!(
        observation.settings_path.starts_with('/'),
        "the settings path is absolute"
    );
    result
}

fn clipboard_history_item(observation: &SetupObservation) -> SetupItem {
    let status = match observation.data_directory_location {
        DataDirectoryLocation::Default => "Default",
        DataDirectoryLocation::Custom => "Custom",
    };
    let result = item(
        SetupRequirement::ClipboardHistory,
        true,
        &observation.data_directory,
        status,
        (
            SetupAction::RevealDataDirectory,
            "Show Data Directory in Finder",
        ),
    );
    assert!(result.satisfied, "the history works in every directory");
    assert!(
        observation.data_directory.starts_with('/'),
        "the data directory is absolute"
    );
    result
}

#[must_use]
pub fn setup_items(observation: &SetupObservation) -> Vec<SetupItem> {
    let ordered: Vec<SetupItem> = SETUP_REQUIREMENTS
        .iter()
        .map(|requirement| match requirement {
            SetupRequirement::DefaultLauncher => default_launcher_item(observation),
            SetupRequirement::Accessibility => accessibility_item(observation),
            SetupRequirement::StartAtLogin => start_at_login_item(observation),
            SetupRequirement::Hotkey => hotkey_item(observation),
            SetupRequirement::SettingsFile => settings_file_item(observation),
            SetupRequirement::ClipboardHistory => clipboard_history_item(observation),
        })
        .collect();
    let (warnings, satisfied): (Vec<SetupItem>, Vec<SetupItem>) =
        ordered.into_iter().partition(|entry| !entry.satisfied);
    let items: Vec<SetupItem> = warnings.into_iter().chain(satisfied).collect();
    assert_eq!(
        items.len(),
        SETUP_REQUIREMENT_COUNT,
        "one item for each requirement"
    );
    assert!(
        items
            .windows(2)
            .all(|pair| !pair[0].satisfied || pair[1].satisfied),
        "the warnings lead the checklist"
    );
    items
}
