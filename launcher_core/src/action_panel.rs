use crate::command_hotkeys::HotkeyRecorder;
use crate::text_matching::fold;

pub const ACTION_PANEL_PLACEHOLDER: &str = "Search for actions...";
pub const ACTION_QUERY_LENGTH_MAX: usize = 256;
pub const ROW_SHORTCUT_COUNT: usize = 9;
pub const ACTION_COUNT_MAX: usize = 10;
pub const PASTE_TO_ACTIVE_APPLICATION_TITLE: &str = "Paste to Active App";
pub const CANCEL_TITLE: &str = "Cancel";
pub const COMMAND_KEY_CAP: &str = "\u{2318}";
pub const SHIFT_KEY_CAP: &str = "\u{21E7}";
pub const OPTION_KEY_CAP: &str = "\u{2325}";
pub const CONTROL_KEY_CAP: &str = "\u{2303}";
pub const RETURN_KEY_CAP: &str = "\u{21B5}";
pub const ESCAPE_KEY_CAP: &str = "\u{238B}";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActionShortcut {
    Return,
    CommandReturn,
    CommandI,
    CommandOptionI,
    CommandShiftC,
    CommandShiftF,
    CommandOptionQ,
    ControlX,
    ControlShiftX,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LauncherAction {
    OpenApplication,
    OpenSettingsPane,
    ShowInFinder,
    ShowInfoInFinder,
    ShowPackageContents,
    CopyPath,
    AddToFavorites,
    RemoveFromFavorites,
    QuitApplication,
    OpenCommand,
    CopyClipboardEntry,
    PasteClipboardEntry,
    DeleteClipboardEntry,
    DeleteAllClipboardEntries,
    PasteEmoji,
    CopyEmoji,
    CopyAnswer,
    PasteAnswer,
    CopyExpression,
    RunSetupAction,
    ShowDataDirectory,
    CopyDiagnostics,
    SetHotkey,
    RemoveHotkey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActionSymbol {
    ListRectangle,
    Finder,
    Folder,
    CopyDocument,
    PasteClipboard,
    Star,
    StarRemoval,
    QuitCircle,
    Trash,
    Cancel,
    Gear,
    StatusSatisfied,
    StatusWarning,
    Keyboard,
    DeleteLeft,
}

pub const ACTION_SYMBOLS: [ActionSymbol; 15] = [
    ActionSymbol::ListRectangle,
    ActionSymbol::Finder,
    ActionSymbol::Folder,
    ActionSymbol::CopyDocument,
    ActionSymbol::PasteClipboard,
    ActionSymbol::Star,
    ActionSymbol::StarRemoval,
    ActionSymbol::QuitCircle,
    ActionSymbol::Trash,
    ActionSymbol::Cancel,
    ActionSymbol::Gear,
    ActionSymbol::StatusSatisfied,
    ActionSymbol::StatusWarning,
    ActionSymbol::Keyboard,
    ActionSymbol::DeleteLeft,
];

impl ActionSymbol {
    #[must_use]
    pub fn system_name(self) -> &'static str {
        let name = match self {
            ActionSymbol::ListRectangle => "list.bullet.rectangle",
            ActionSymbol::Finder => "finder",
            ActionSymbol::Folder => "folder",
            ActionSymbol::CopyDocument => "doc.on.doc",
            ActionSymbol::PasteClipboard => "doc.on.clipboard",
            ActionSymbol::Star => "star",
            ActionSymbol::StarRemoval => "star.slash",
            ActionSymbol::QuitCircle => "xmark.circle",
            ActionSymbol::Trash => "trash",
            ActionSymbol::Cancel => "arrow.uturn.backward",
            ActionSymbol::Gear => "gearshape",
            ActionSymbol::StatusSatisfied => "checkmark.circle.fill",
            ActionSymbol::StatusWarning => "exclamationmark.triangle.fill",
            ActionSymbol::Keyboard => "keyboard",
            ActionSymbol::DeleteLeft => "delete.left",
        };
        assert!(!name.is_empty(), "a symbol has a system name");
        assert!(
            name.bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte == b'.'),
            "a system symbol name is lowercase words joined by periods"
        );
        name
    }

    #[must_use]
    pub fn from_system_name(name: &str) -> Option<ActionSymbol> {
        let symbol = ACTION_SYMBOLS
            .iter()
            .copied()
            .find(|symbol| symbol.system_name() == name);
        assert!(
            symbol.is_none_or(|found| found.system_name() == name),
            "the name round trips"
        );
        assert!(symbol.is_none() || name.is_ascii(), "a name is ASCII");
        symbol
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionSubject {
    Application {
        favorite: bool,
        favorites_editable: bool,
        favorites_full: bool,
        running: bool,
    },
    Command,
    SettingsPane,
    Calculation,
    ClipboardEntry,
    Emoji,
    SetupRequirement,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionPanelItem {
    Run(LauncherAction),
    Confirm(LauncherAction),
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionPanel {
    pub query: String,
    pub selection: Option<usize>,
    pub confirming: Option<LauncherAction>,
    pub recorder: Option<HotkeyRecorder>,
}

impl ActionShortcut {
    #[must_use]
    pub fn key_caps(self) -> Vec<String> {
        let caps: &[&str] = match self {
            ActionShortcut::Return => &[RETURN_KEY_CAP],
            ActionShortcut::CommandReturn => &[COMMAND_KEY_CAP, RETURN_KEY_CAP],
            ActionShortcut::CommandI => &[COMMAND_KEY_CAP, "I"],
            ActionShortcut::CommandOptionI => &[OPTION_KEY_CAP, COMMAND_KEY_CAP, "I"],
            ActionShortcut::CommandShiftC => &[SHIFT_KEY_CAP, COMMAND_KEY_CAP, "C"],
            ActionShortcut::CommandShiftF => &[SHIFT_KEY_CAP, COMMAND_KEY_CAP, "F"],
            ActionShortcut::CommandOptionQ => &[OPTION_KEY_CAP, COMMAND_KEY_CAP, "Q"],
            ActionShortcut::ControlX => &[CONTROL_KEY_CAP, "X"],
            ActionShortcut::ControlShiftX => &[CONTROL_KEY_CAP, SHIFT_KEY_CAP, "X"],
        };
        let owned: Vec<String> = caps.iter().map(|cap| (*cap).to_owned()).collect();
        assert!(!owned.is_empty(), "a shortcut has a key");
        assert!(owned.len() <= 3, "a shortcut has few keys");
        owned
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        let name = match self {
            ActionShortcut::Return => "enter",
            ActionShortcut::CommandReturn => "cmd+enter",
            ActionShortcut::CommandI => "cmd+i",
            ActionShortcut::CommandOptionI => "cmd+alt+i",
            ActionShortcut::CommandShiftC => "cmd+shift+c",
            ActionShortcut::CommandShiftF => "cmd+shift+f",
            ActionShortcut::CommandOptionQ => "cmd+alt+q",
            ActionShortcut::ControlX => "ctrl+x",
            ActionShortcut::ControlShiftX => "ctrl+shift+x",
        };
        assert!(!name.is_empty(), "a shortcut has a name");
        assert!(name.is_ascii(), "a shortcut name is ASCII");
        name
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<ActionShortcut> {
        let shortcut = ACTION_SHORTCUTS
            .iter()
            .copied()
            .find(|shortcut| shortcut.name() == name);
        assert!(
            shortcut.is_none_or(|found| found.name() == name),
            "the name round trips"
        );
        assert!(shortcut.is_none() || name.is_ascii(), "a name is ASCII");
        shortcut
    }
}

pub const ACTION_SHORTCUTS: [ActionShortcut; 9] = [
    ActionShortcut::Return,
    ActionShortcut::CommandReturn,
    ActionShortcut::CommandI,
    ActionShortcut::CommandOptionI,
    ActionShortcut::CommandShiftC,
    ActionShortcut::CommandShiftF,
    ActionShortcut::CommandOptionQ,
    ActionShortcut::ControlX,
    ActionShortcut::ControlShiftX,
];

impl LauncherAction {
    #[must_use]
    pub fn shortcut(self) -> Option<ActionShortcut> {
        let shortcut = match self {
            LauncherAction::SetHotkey | LauncherAction::RemoveHotkey => return None,
            LauncherAction::OpenApplication
            | LauncherAction::OpenSettingsPane
            | LauncherAction::OpenCommand
            | LauncherAction::CopyClipboardEntry
            | LauncherAction::PasteEmoji
            | LauncherAction::CopyAnswer
            | LauncherAction::RunSetupAction => ActionShortcut::Return,
            LauncherAction::ShowDataDirectory
            | LauncherAction::ShowInFinder
            | LauncherAction::PasteClipboardEntry
            | LauncherAction::CopyEmoji
            | LauncherAction::PasteAnswer => ActionShortcut::CommandReturn,
            LauncherAction::ShowInfoInFinder => ActionShortcut::CommandI,
            LauncherAction::ShowPackageContents => ActionShortcut::CommandOptionI,
            LauncherAction::CopyPath
            | LauncherAction::CopyExpression
            | LauncherAction::CopyDiagnostics => ActionShortcut::CommandShiftC,
            LauncherAction::AddToFavorites | LauncherAction::RemoveFromFavorites => {
                ActionShortcut::CommandShiftF
            }
            LauncherAction::QuitApplication => ActionShortcut::CommandOptionQ,
            LauncherAction::DeleteClipboardEntry => ActionShortcut::ControlX,
            LauncherAction::DeleteAllClipboardEntries => ActionShortcut::ControlShiftX,
        };
        assert!(
            (shortcut == ActionShortcut::Return) == self.is_primary(),
            "only a primary action takes Return"
        );
        assert!(!shortcut.name().is_empty(), "a shortcut has a name");
        Some(shortcut)
    }

    #[must_use]
    pub fn symbol(self) -> ActionSymbol {
        let symbol = match self {
            LauncherAction::OpenApplication
            | LauncherAction::OpenSettingsPane
            | LauncherAction::OpenCommand => ActionSymbol::ListRectangle,
            LauncherAction::ShowInFinder
            | LauncherAction::ShowInfoInFinder
            | LauncherAction::ShowDataDirectory => ActionSymbol::Finder,
            LauncherAction::RunSetupAction => ActionSymbol::Gear,
            LauncherAction::ShowPackageContents => ActionSymbol::Folder,
            LauncherAction::CopyPath
            | LauncherAction::CopyClipboardEntry
            | LauncherAction::CopyEmoji
            | LauncherAction::CopyAnswer
            | LauncherAction::CopyExpression
            | LauncherAction::CopyDiagnostics => ActionSymbol::CopyDocument,
            LauncherAction::PasteClipboardEntry
            | LauncherAction::PasteEmoji
            | LauncherAction::PasteAnswer => ActionSymbol::PasteClipboard,
            LauncherAction::AddToFavorites => ActionSymbol::Star,
            LauncherAction::RemoveFromFavorites => ActionSymbol::StarRemoval,
            LauncherAction::QuitApplication => ActionSymbol::QuitCircle,
            LauncherAction::DeleteClipboardEntry | LauncherAction::DeleteAllClipboardEntries => {
                ActionSymbol::Trash
            }
            LauncherAction::SetHotkey => ActionSymbol::Keyboard,
            LauncherAction::RemoveHotkey => ActionSymbol::DeleteLeft,
        };
        assert!(
            symbol != ActionSymbol::Cancel,
            "only the cancel row shows the cancel symbol"
        );
        assert!(
            !self.is_destructive() || symbol != ActionSymbol::CopyDocument,
            "a destructive action does not show a copy symbol"
        );
        symbol
    }

    #[must_use]
    pub fn group(self) -> usize {
        let group = match self {
            LauncherAction::OpenApplication
            | LauncherAction::OpenSettingsPane
            | LauncherAction::ShowInFinder
            | LauncherAction::ShowInfoInFinder
            | LauncherAction::ShowPackageContents
            | LauncherAction::CopyPath
            | LauncherAction::OpenCommand
            | LauncherAction::CopyClipboardEntry
            | LauncherAction::PasteClipboardEntry
            | LauncherAction::PasteEmoji
            | LauncherAction::CopyEmoji
            | LauncherAction::CopyAnswer
            | LauncherAction::PasteAnswer
            | LauncherAction::RunSetupAction
            | LauncherAction::ShowDataDirectory => 0,
            LauncherAction::CopyExpression
            | LauncherAction::CopyDiagnostics
            | LauncherAction::DeleteClipboardEntry
            | LauncherAction::DeleteAllClipboardEntries => 1,
            LauncherAction::AddToFavorites
            | LauncherAction::RemoveFromFavorites
            | LauncherAction::SetHotkey
            | LauncherAction::RemoveHotkey => 2,
            LauncherAction::QuitApplication => 3,
        };
        assert!(group < ACTION_COUNT_MAX, "the groups are few");
        assert!(
            !self.is_primary() || group == 0,
            "the primary action leads the first group"
        );
        group
    }

    #[must_use]
    pub fn is_primary(self) -> bool {
        let primary = matches!(
            self,
            LauncherAction::OpenApplication
                | LauncherAction::OpenSettingsPane
                | LauncherAction::OpenCommand
                | LauncherAction::CopyClipboardEntry
                | LauncherAction::PasteEmoji
                | LauncherAction::CopyAnswer
                | LauncherAction::RunSetupAction
        );
        assert!(
            !primary || !self.needs_confirmation(),
            "a primary action runs at once"
        );
        assert!(
            !primary || !self.is_destructive(),
            "a primary action is safe"
        );
        primary
    }

    #[must_use]
    pub fn needs_confirmation(self) -> bool {
        let needs = self == LauncherAction::DeleteAllClipboardEntries;
        assert!(!needs || self.is_destructive(), "only a deletion confirms");
        assert!(
            !needs || self.shortcut_is_modified(),
            "a confirmed action has a modified shortcut"
        );
        needs
    }

    fn shortcut_is_modified(self) -> bool {
        let modified = !matches!(
            self,
            LauncherAction::OpenApplication
                | LauncherAction::OpenSettingsPane
                | LauncherAction::OpenCommand
                | LauncherAction::CopyClipboardEntry
                | LauncherAction::PasteEmoji
                | LauncherAction::CopyAnswer
                | LauncherAction::RunSetupAction
        );
        assert!(
            modified || self != LauncherAction::DeleteAllClipboardEntries,
            "a deletion has a modifier"
        );
        assert!(
            modified || self != LauncherAction::QuitApplication,
            "a quit has a modifier"
        );
        modified
    }

    #[must_use]
    pub fn is_destructive(self) -> bool {
        let destructive = matches!(
            self,
            LauncherAction::DeleteClipboardEntry
                | LauncherAction::DeleteAllClipboardEntries
                | LauncherAction::QuitApplication
        );
        assert!(
            !destructive || self != LauncherAction::OpenApplication,
            "an open is safe"
        );
        assert!(
            !destructive || self != LauncherAction::CopyPath,
            "a copy is safe"
        );
        destructive
    }

    #[must_use]
    pub fn title(self, paste_target: Option<&str>, emoji_paste_title: &str) -> String {
        let title = match self {
            LauncherAction::OpenApplication => "Open Application".to_owned(),
            LauncherAction::OpenSettingsPane => "Open System Setting".to_owned(),
            LauncherAction::ShowInFinder => "Show in Finder".to_owned(),
            LauncherAction::ShowInfoInFinder => "Show Info in Finder".to_owned(),
            LauncherAction::ShowPackageContents => "Show Package Contents".to_owned(),
            LauncherAction::CopyPath => "Copy Path".to_owned(),
            LauncherAction::AddToFavorites => "Add to Favorites".to_owned(),
            LauncherAction::RemoveFromFavorites => "Remove from Favorites".to_owned(),
            LauncherAction::QuitApplication => "Quit Application".to_owned(),
            LauncherAction::OpenCommand => "Open Command".to_owned(),
            LauncherAction::CopyClipboardEntry | LauncherAction::CopyEmoji => {
                "Copy to Clipboard".to_owned()
            }
            LauncherAction::PasteClipboardEntry => clipboard_paste_title(paste_target),
            LauncherAction::DeleteClipboardEntry => "Delete Entry".to_owned(),
            LauncherAction::DeleteAllClipboardEntries => "Delete All Entries".to_owned(),
            LauncherAction::PasteEmoji => emoji_paste_title.to_owned(),
            LauncherAction::CopyAnswer => "Copy Answer".to_owned(),
            LauncherAction::PasteAnswer => "Paste Answer".to_owned(),
            LauncherAction::CopyExpression => "Copy Expression".to_owned(),
            LauncherAction::RunSetupAction => "Run Setup Action".to_owned(),
            LauncherAction::ShowDataDirectory => "Show Data Directory in Finder".to_owned(),
            LauncherAction::CopyDiagnostics => "Copy Diagnostics".to_owned(),
            LauncherAction::SetHotkey => "Set Hotkey\u{2026}".to_owned(),
            LauncherAction::RemoveHotkey => "Remove Hotkey".to_owned(),
        };
        assert!(!title.is_empty(), "an action has a title");
        assert!(!title.contains('\n'), "an action title is one line");
        title
    }
}

#[must_use]
pub fn clipboard_paste_title(paste_target: Option<&str>) -> String {
    let name = paste_target.map_or("", str::trim);
    let title = if name.is_empty() {
        PASTE_TO_ACTIVE_APPLICATION_TITLE.to_owned()
    } else {
        format!("Paste to {name}")
    };
    assert!(title.starts_with("Paste to "), "the action pastes");
    assert!(!title.ends_with(' '), "the title has no trailing space");
    title
}

fn application_actions(subject: ActionSubject) -> Vec<LauncherAction> {
    let ActionSubject::Application {
        favorite,
        favorites_editable,
        favorites_full,
        running,
    } = subject
    else {
        return Vec::new();
    };
    let mut actions = vec![
        LauncherAction::OpenApplication,
        LauncherAction::ShowInFinder,
        LauncherAction::ShowInfoInFinder,
        LauncherAction::ShowPackageContents,
        LauncherAction::CopyPath,
    ];
    if favorites_editable && favorite {
        actions.push(LauncherAction::RemoveFromFavorites);
    } else if favorites_editable && !favorites_full {
        actions.push(LauncherAction::AddToFavorites);
    }
    if running {
        actions.push(LauncherAction::QuitApplication);
    }
    assert!(
        actions.len() >= 3,
        "an application opens, reveals and copies"
    );
    assert!(actions.len() <= ACTION_COUNT_MAX, "the actions stay few");
    actions
}

#[must_use]
pub fn subject_actions(subject: ActionSubject) -> Vec<LauncherAction> {
    let actions = match subject {
        ActionSubject::Application { .. } => application_actions(subject),
        ActionSubject::Command => vec![LauncherAction::OpenCommand],
        ActionSubject::SettingsPane => vec![LauncherAction::OpenSettingsPane],
        ActionSubject::Calculation => vec![
            LauncherAction::CopyAnswer,
            LauncherAction::PasteAnswer,
            LauncherAction::CopyExpression,
        ],
        ActionSubject::ClipboardEntry => vec![
            LauncherAction::CopyClipboardEntry,
            LauncherAction::PasteClipboardEntry,
            LauncherAction::DeleteClipboardEntry,
            LauncherAction::DeleteAllClipboardEntries,
        ],
        ActionSubject::Emoji => vec![LauncherAction::PasteEmoji, LauncherAction::CopyEmoji],
        ActionSubject::SetupRequirement => vec![
            LauncherAction::RunSetupAction,
            LauncherAction::ShowDataDirectory,
            LauncherAction::CopyDiagnostics,
        ],
    };
    assert!(
        actions.first().is_some_and(|action| action.is_primary()),
        "the primary action leads"
    );
    assert!(
        actions.iter().skip(1).all(|action| !action.is_primary()),
        "one primary action"
    );
    actions
}

#[must_use]
pub fn title_matches(title: &str, query: &str) -> bool {
    let folded_title = fold(title);
    let folded_query = fold(query);
    let matches = folded_query
        .split(' ')
        .filter(|word| !word.is_empty())
        .all(|word| folded_title.contains(word));
    assert!(
        !folded_query.is_empty() || matches,
        "an empty query matches every action"
    );
    assert!(!folded_title.starts_with(' '), "a folded title is trimmed");
    matches
}

#[must_use]
pub fn bounded_action_query(text: &str) -> String {
    let mut query: String = text
        .chars()
        .filter(|character| *character != '\n' && *character != '\r')
        .collect();
    if query.len() > ACTION_QUERY_LENGTH_MAX {
        let mut end = ACTION_QUERY_LENGTH_MAX;
        while end > 0 && !query.is_char_boundary(end) {
            end -= 1;
        }
        query.truncate(end);
    }
    assert!(
        query.len() <= ACTION_QUERY_LENGTH_MAX,
        "the action query stays bounded"
    );
    assert!(!query.contains('\n'), "the action query is one line");
    query
}

#[must_use]
pub fn row_shortcut_hint(row: usize) -> Option<String> {
    let hint = (row < ROW_SHORTCUT_COUNT).then(|| format!("{COMMAND_KEY_CAP}{}", row + 1));
    assert!(
        hint.is_some() == (row < ROW_SHORTCUT_COUNT),
        "the first nine rows have a shortcut"
    );
    assert!(
        hint.as_ref().is_none_or(|text| text.chars().count() == 2),
        "a hint is a modifier and a digit"
    );
    hint
}

impl ActionPanel {
    #[must_use]
    pub fn new(confirming: Option<LauncherAction>) -> ActionPanel {
        let panel = ActionPanel {
            query: String::new(),
            selection: None,
            confirming,
            recorder: None,
        };
        assert!(panel.query.is_empty(), "a new panel has an empty query");
        assert!(
            panel
                .confirming
                .is_none_or(LauncherAction::needs_confirmation),
            "only a confirmed action waits"
        );
        panel
    }

    #[must_use]
    pub fn items(&self, actions: &[(LauncherAction, String)]) -> Vec<ActionPanelItem> {
        let items: Vec<ActionPanelItem> = match self.confirming {
            _ if self.recorder.is_some() => actions
                .iter()
                .filter(|(action, _)| *action == LauncherAction::RemoveHotkey)
                .map(|(action, _)| ActionPanelItem::Run(*action))
                .chain([ActionPanelItem::Cancel])
                .collect(),
            Some(action) => vec![ActionPanelItem::Confirm(action), ActionPanelItem::Cancel],
            None => actions
                .iter()
                .filter(|(_, title)| title_matches(title, &self.query))
                .map(|(action, _)| ActionPanelItem::Run(*action))
                .collect(),
        };
        assert!(items.len() <= actions.len().max(2), "the items stay few");
        assert!(
            self.confirming.is_none() || items.len() == 2,
            "a confirmation offers two choices"
        );
        items
    }
}
