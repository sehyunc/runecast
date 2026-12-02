use crate::action_panel::{ActionPanel, ActionShortcut};
use crate::clipboard::{HISTORY_CAPACITY_DEFAULT, History, HistoryEntry};
use crate::clipboard_presentation::UTC_OFFSET_SECONDS_MAX;
use crate::command_hold::{CommandHold, RowShortcutEvent, VisibleRowSpan};
use crate::command_hotkeys::{COMMAND_HOTKEY_COUNT_MAX, CommandHotkey, HotkeyRecorder};
use crate::emoji::{Glyph, embedded_glyphs};
use crate::frecency::UsageTable;
use crate::launcher_catalog::{
    ALL_LAUNCHER_COMMANDS, ApplicationRecord, CatalogItem, LAUNCHER_COMMANDS, LauncherCommand,
    catalog_entries, catalog_items_with_commands, default_favorite_titles,
};
use crate::launcher_navigation::{LauncherView, PanelStatus};
use crate::list_sections::{RowSection, sections_are_contiguous};
use crate::ranking::CatalogEntry;
use crate::setup_checklist::{SetupAction, SetupItem, SetupObservation, SetupRequirement};
use crate::system_usage_prior::{SystemUsagePrior, SystemUsageRecord};
use std::sync::Arc;

pub const ROOT_RESULT_LIMIT: usize = 60;
pub const EMOJI_RESULT_LIMIT: usize = 4096;
pub const CLIPBOARD_RESULT_LIMIT: usize = 500;
pub const QUERY_LENGTH_MAX: usize = 4096;
const _: () = assert!(
    ROOT_RESULT_LIMIT < EMOJI_RESULT_LIMIT,
    "the root list with its calculation row fits the bound of every list"
);
const _: () = assert!(
    CLIPBOARD_RESULT_LIMIT <= EMOJI_RESULT_LIMIT,
    "the clipboard list fits the bound of every list"
);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Environment {
    pub wall_seconds: i64,
    pub uptime_seconds: f64,
    pub utc_offset_seconds: i32,
}

impl Environment {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let valid = self.wall_seconds > 0
            && self.uptime_seconds.is_finite()
            && self.uptime_seconds >= 0.0
            && self.utc_offset_seconds.unsigned_abs() <= UTC_OFFSET_SECONDS_MAX.unsigned_abs();
        if valid {
            assert!(self.wall_seconds > 0, "the clock is after 1970");
            assert!(self.uptime_seconds.is_finite(), "the uptime is finite");
        }
        valid
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyInput {
    QueryText(String),
    Escape,
    Enter,
    Up,
    Down,
    Left,
    Right,
    ControlJ,
    ControlK,
    CommandK,
    CommandDigit(u8),
    Shortcut(ActionShortcut),
    ActionQueryText(String),
    RecordedChord(String),
    Delete,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LauncherEvent {
    Hotkey(PanelStatus),
    Key(KeyInput),
    ResignKey(PanelStatus),
    ClockTick,
    CatalogUpdated(Vec<ApplicationRecord>),
    ClipboardHistoryUpdated(History),
    FrontmostApplicationChanged(Option<String>),
    UsageUpdated(UsageTable),
    SystemUsageUpdated(Vec<SystemUsageRecord>),
    FavoritesUpdated(Vec<String>),
    SelectRow(usize),
    ActivateRow(usize),
    ActivateAction(usize),
    RunningApplicationsUpdated(Vec<String>),
    FavoritesEditableChanged(bool),
    SetupObserved(SetupObservation),
    OpenCommand(LauncherCommand),
    RowShortcut(RowShortcutEvent),
    CommandHotkeysUpdated {
        launcher_hotkey: String,
        assignments: Vec<CommandHotkey>,
    },
    CommandHotkey {
        identifier: String,
        panel: PanelStatus,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HideReason {
    Escape,
    Hotkey,
    ResignKey,
    OpenApplication,
    OpenSettingsPane,
    CopyAnswer,
    CopyClipboard,
    PasteEmoji,
    ShowInFinder,
    ShowInfoInFinder,
    ShowPackageContents,
    CopyPath,
    PasteClipboard,
    CopyEmoji,
    PasteAnswer,
    CopyExpression,
}

impl HideReason {
    #[must_use]
    pub fn name(self) -> &'static str {
        let name = match self {
            HideReason::Escape => "escape",
            HideReason::Hotkey => "hotkey",
            HideReason::ResignKey => "resign_key",
            HideReason::OpenApplication => "open_application",
            HideReason::OpenSettingsPane => "open_settings_pane",
            HideReason::CopyAnswer => "copy_answer",
            HideReason::CopyClipboard => "copy_clipboard",
            HideReason::PasteEmoji => "paste_emoji",
            HideReason::ShowInFinder => "show_in_finder",
            HideReason::ShowInfoInFinder => "show_info_in_finder",
            HideReason::ShowPackageContents => "show_package_contents",
            HideReason::CopyPath => "copy_path",
            HideReason::PasteClipboard => "paste_clipboard",
            HideReason::CopyEmoji => "copy_emoji",
            HideReason::PasteAnswer => "paste_answer",
            HideReason::CopyExpression => "copy_expression",
        };
        assert!(!name.is_empty(), "each hide has a reason");
        assert!(name.is_ascii(), "a reason name is ASCII");
        name
    }

    #[must_use]
    pub fn follows_action(self) -> bool {
        let action = !matches!(
            self,
            HideReason::Escape | HideReason::Hotkey | HideReason::ResignKey
        );
        if action {
            assert!(self != HideReason::Escape, "escape is not an action");
            assert!(self != HideReason::Hotkey, "the hotkey is not an action");
        }
        action
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PasteboardContent {
    Text(String),
    ClipboardEntry(HistoryEntry),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LauncherEffect {
    ShowPanel,
    HidePanel(HideReason),
    OpenApplication {
        path: String,
    },
    WritePasteboard(PasteboardContent),
    PostPaste,
    RecordLaunch {
        identifier: String,
        now_seconds: i64,
    },
    PersistUsage {
        text: String,
    },
    ScanApplications,
    RevealInFinder {
        path: String,
    },
    ShowInformationWindow {
        path: String,
    },
    OpenSettingsPane {
        path: String,
    },
    OpenPackageContents {
        path: String,
    },
    QuitApplication {
        path: String,
    },
    PersistFavorites {
        text: String,
    },
    DeleteClipboardPayloads(Vec<u64>),
    PersistClipboardHistory {
        text: String,
    },
    PerformSetupAction(SetupAction),
    AssignCommandHotkey {
        identifier: String,
        chord: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RootRow {
    Calculation { expression: String, answer: String },
    Entry(usize),
}

#[derive(Clone, Debug)]
pub struct LauncherConfiguration {
    pub glyphs: Vec<Glyph>,
    pub favorite_titles: Vec<String>,
    pub usage: UsageTable,
    pub history: History,
    pub favorites_editable: bool,
    pub commands: Vec<LauncherCommand>,
}

impl LauncherConfiguration {
    #[must_use]
    pub fn standard() -> LauncherConfiguration {
        let configuration = LauncherConfiguration {
            glyphs: embedded_glyphs(),
            favorite_titles: default_favorite_titles(),
            usage: UsageTable::new(),
            history: History::new(HISTORY_CAPACITY_DEFAULT),
            favorites_editable: true,
            commands: LAUNCHER_COMMANDS.to_vec(),
        };
        assert!(
            !configuration.glyphs.is_empty(),
            "the core knows the emoji table"
        );
        assert!(
            configuration.history.entries().is_empty(),
            "a new history is empty"
        );
        configuration
    }
}

#[derive(Clone, Debug)]
pub struct LauncherState {
    pub(crate) view: LauncherView,
    pub(crate) query: String,
    pub(crate) panel_visible: bool,
    pub(crate) hidden_at_uptime: Option<f64>,
    pub(crate) resign_hidden_at_uptime: Option<f64>,
    pub(crate) catalog_scanned_at_uptime: Option<f64>,
    pub(crate) catalog_items: Vec<CatalogItem>,
    pub(crate) catalog_entries: Vec<CatalogEntry>,
    pub(crate) pending_catalog: Option<Vec<ApplicationRecord>>,
    pub(crate) favorite_titles: Vec<String>,
    pub(crate) usage: UsageTable,
    pub(crate) system_usage: SystemUsagePrior,
    pub(crate) glyphs: Arc<[Glyph]>,
    pub(crate) history: History,
    pub(crate) frontmost_application: Option<String>,
    pub(crate) root_rows: Vec<RootRow>,
    pub(crate) clipboard_rows: Vec<usize>,
    pub(crate) emoji_rows: Vec<usize>,
    pub(crate) selection: Option<usize>,
    pub(crate) action_panel: Option<ActionPanel>,
    pub(crate) running_applications: Vec<String>,
    pub(crate) favorites_editable: bool,
    pub(crate) root_query: String,
    pub(crate) query_selected: bool,
    pub(crate) row_sections: Vec<RowSection>,
    pub(crate) commands: Vec<LauncherCommand>,
    pub(crate) setup_observation: Option<SetupObservation>,
    pub(crate) setup_items: Vec<SetupItem>,
    pub(crate) command_hold: CommandHold,
    pub(crate) visible_rows: VisibleRowSpan,
    pub(crate) command_hotkeys: Vec<CommandHotkey>,
    pub(crate) launcher_hotkey: String,
    pub(crate) setup_focus: Option<SetupRequirement>,
}

impl LauncherState {
    #[must_use]
    pub fn new(configuration: LauncherConfiguration) -> LauncherState {
        assert!(
            configuration
                .commands
                .iter()
                .all(|command| ALL_LAUNCHER_COMMANDS.contains(command)),
            "each configured command is known"
        );
        let items = catalog_items_with_commands(&[], &configuration.commands);
        let entries = catalog_entries(&items);
        let mut state = LauncherState {
            view: LauncherView::Root,
            query: String::new(),
            panel_visible: false,
            hidden_at_uptime: None,
            resign_hidden_at_uptime: None,
            catalog_scanned_at_uptime: None,
            catalog_items: items,
            catalog_entries: entries,
            pending_catalog: None,
            favorite_titles: configuration.favorite_titles,
            usage: configuration.usage,
            system_usage: SystemUsagePrior::default(),
            glyphs: Arc::from(configuration.glyphs),
            history: configuration.history,
            frontmost_application: None,
            root_rows: Vec::new(),
            clipboard_rows: Vec::new(),
            emoji_rows: Vec::new(),
            selection: None,
            action_panel: None,
            running_applications: Vec::new(),
            favorites_editable: configuration.favorites_editable,
            root_query: String::new(),
            query_selected: false,
            row_sections: Vec::new(),
            commands: configuration.commands,
            setup_observation: None,
            setup_items: Vec::new(),
            command_hold: CommandHold::Released,
            visible_rows: VisibleRowSpan::UNMEASURED,
            command_hotkeys: Vec::new(),
            launcher_hotkey: String::new(),
            setup_focus: None,
        };
        state.refresh_rows(1);
        assert!(!state.panel_visible, "a new launcher starts hidden");
        assert!(state.is_consistent(), "a new state is consistent");
        state
    }

    #[must_use]
    pub fn view(&self) -> LauncherView {
        assert!(
            self.query.len() <= QUERY_LENGTH_MAX,
            "the query stays bounded"
        );
        assert!(
            self.view == LauncherView::Root || !self.catalog_items.is_empty(),
            "a sub view is entered from the catalog"
        );
        self.view
    }

    #[must_use]
    pub fn query(&self) -> &str {
        assert!(
            self.query.len() <= QUERY_LENGTH_MAX,
            "the query stays bounded"
        );
        assert!(!self.query.contains('\n'), "the query is one line");
        &self.query
    }

    #[must_use]
    pub fn command_hold(&self) -> CommandHold {
        assert!(
            self.panel_visible || self.command_hold == CommandHold::Released,
            "a hidden panel holds no command"
        );
        assert!(self.is_consistent(), "the state is consistent");
        self.command_hold
    }

    #[must_use]
    pub fn visible_rows(&self) -> VisibleRowSpan {
        assert!(
            self.visible_rows.first == 0 || self.visible_rows.first < self.row_count(),
            "the first visible row is a row"
        );
        assert!(
            self.row_count() <= EMOJI_RESULT_LIMIT,
            "the list is bounded"
        );
        self.visible_rows
    }

    #[must_use]
    pub fn row_shortcuts_visible(&self) -> bool {
        let list_view = matches!(
            self.view,
            LauncherView::Root | LauncherView::Setup | LauncherView::ClipboardHistory
        );
        let visible = self.panel_visible
            && list_view
            && self.action_panel.is_none()
            && self.row_count() > 0
            && self.command_hold.reveals_shortcuts();
        if visible {
            assert!(self.panel_visible, "a hidden panel shows no keys");
            assert!(
                self.action_panel.is_none(),
                "the action panel hides the row shortcuts"
            );
        }
        visible
    }

    #[must_use]
    pub fn query_selected(&self) -> bool {
        if self.query_selected {
            assert!(!self.query.is_empty(), "only a query with text is selected");
        }
        assert!(
            self.root_query.len() <= QUERY_LENGTH_MAX,
            "the saved query stays bounded"
        );
        self.query_selected
    }

    #[must_use]
    pub fn row_sections(&self) -> &[RowSection] {
        assert!(
            self.row_sections.is_empty()
                || sections_are_contiguous(&self.row_sections, self.row_count()),
            "the sections tile the rows"
        );
        assert!(
            self.row_sections.len() <= self.row_count(),
            "each section holds a row"
        );
        &self.row_sections
    }

    #[must_use]
    pub fn panel_visible(&self) -> bool {
        assert!(
            self.panel_visible || self.selection.is_none_or(|row| row < self.row_count()),
            "the selection is valid while hidden"
        );
        if self.panel_visible {
            assert!(
                self.selection.is_none_or(|row| row < self.row_count()),
                "the selection is valid while visible"
            );
        }
        self.panel_visible
    }

    #[must_use]
    pub fn selection(&self) -> Option<usize> {
        let count = self.row_count();
        assert!(
            self.selection.is_none_or(|row| row < count),
            "the selection is in the list"
        );
        assert!(
            count == 0 || self.selection.is_some(),
            "a list with rows has a selection"
        );
        self.selection
    }

    #[must_use]
    pub fn action_panel(&self) -> Option<&ActionPanel> {
        if self.action_panel.is_some() {
            assert!(
                self.panel_visible,
                "an action panel shows on a visible launcher"
            );
            assert!(
                self.selection.is_some(),
                "an action panel acts on a selected row"
            );
        }
        self.action_panel.as_ref()
    }

    #[must_use]
    pub fn favorite_titles(&self) -> &[String] {
        assert!(
            self.favorite_titles.len() <= crate::launcher_catalog::FAVORITE_COUNT_MAX,
            "favorites stay few"
        );
        assert!(
            self.favorite_titles.iter().all(|title| !title.is_empty()),
            "each favorite has a title"
        );
        &self.favorite_titles
    }

    #[must_use]
    pub fn hidden_at_uptime(&self) -> Option<f64> {
        assert!(
            self.hidden_at_uptime.is_none_or(f64::is_finite),
            "a hide time is finite"
        );
        assert!(
            self.hidden_at_uptime.is_none_or(|uptime| uptime >= 0.0),
            "a hide time is not negative"
        );
        self.hidden_at_uptime
    }

    #[must_use]
    pub fn resign_hidden_at_uptime(&self) -> Option<f64> {
        assert!(
            self.resign_hidden_at_uptime.is_none_or(f64::is_finite),
            "a resign time is finite"
        );
        if self.resign_hidden_at_uptime.is_some() {
            assert!(
                !self.panel_visible,
                "only a hidden panel holds a resign time"
            );
        }
        self.resign_hidden_at_uptime
    }

    #[must_use]
    pub fn catalog_items(&self) -> &[CatalogItem] {
        assert_eq!(
            self.catalog_items.len(),
            self.catalog_entries.len(),
            "the catalog is aligned"
        );
        assert!(
            !self.catalog_items.is_empty(),
            "the commands are always listed"
        );
        &self.catalog_items
    }

    #[must_use]
    pub fn root_rows(&self) -> &[RootRow] {
        assert!(
            self.root_rows.len() <= ROOT_RESULT_LIMIT + 1,
            "the root list stays bounded"
        );
        assert!(
            self.root_rows
                .iter()
                .skip(1)
                .all(|row| matches!(row, RootRow::Entry(_))),
            "only the first row is a calculation"
        );
        &self.root_rows
    }

    #[must_use]
    pub fn catalog_update_pending(&self) -> bool {
        let pending = self.pending_catalog.is_some();
        if pending {
            assert!(
                self.panel_visible,
                "a catalog waits only while the panel is visible"
            );
        }
        assert!(
            self.pending_catalog
                .as_ref()
                .is_none_or(|records| records.len() <= crate::ranking::CATALOG_ENTRY_COUNT_MAX),
            "a waiting catalog stays bounded"
        );
        pending
    }

    #[must_use]
    pub fn usage(&self) -> &UsageTable {
        assert!(
            self.usage.len() <= crate::frecency::RECORD_COUNT_MAX,
            "the usage table stays bounded"
        );
        assert!(self.query.len() <= QUERY_LENGTH_MAX, "the state is intact");
        &self.usage
    }

    #[must_use]
    pub fn history(&self) -> &History {
        assert!(
            self.clipboard_rows
                .iter()
                .all(|index| *index < self.history.entries().len()),
            "clipboard rows name entries"
        );
        assert!(self.history.capacity() >= 1, "a history holds one entry");
        &self.history
    }

    #[must_use]
    pub fn setup_items(&self) -> &[SetupItem] {
        assert!(
            self.setup_items.len() <= crate::setup_checklist::SETUP_REQUIREMENT_COUNT,
            "one item at most for each requirement"
        );
        assert!(
            self.setup_items.is_empty() || self.setup_observation.is_some(),
            "the items follow an observation"
        );
        &self.setup_items
    }

    #[must_use]
    pub fn setup_observation(&self) -> Option<&SetupObservation> {
        assert!(
            self.setup_items.is_empty() || self.setup_observation.is_some(),
            "the items follow an observation"
        );
        assert!(
            self.commands.len() <= ALL_LAUNCHER_COMMANDS.len(),
            "each command once"
        );
        self.setup_observation.as_ref()
    }

    #[must_use]
    pub fn command_hotkeys(&self) -> &[CommandHotkey] {
        assert!(
            self.command_hotkeys.len() <= COMMAND_HOTKEY_COUNT_MAX,
            "the hotkeys stay few"
        );
        assert!(
            self.command_hotkeys
                .iter()
                .all(|assignment| !assignment.chord.is_empty()),
            "each hotkey has a chord"
        );
        &self.command_hotkeys
    }

    #[must_use]
    pub fn hotkey_recorder(&self) -> Option<&HotkeyRecorder> {
        let recorder = self
            .action_panel
            .as_ref()
            .and_then(|panel| panel.recorder.as_ref());
        if recorder.is_some() {
            assert!(self.panel_visible, "a recorder shows on a visible panel");
        }
        assert!(
            recorder.is_none_or(|found| !found.identifier.is_empty()),
            "a recorder names its subject"
        );
        recorder
    }

    #[must_use]
    pub fn row_count(&self) -> usize {
        let count = match self.view {
            LauncherView::Root => self.root_rows.len(),
            LauncherView::ClipboardHistory => self.clipboard_rows.len(),
            LauncherView::EmojiPicker => self.emoji_rows.len(),
            LauncherView::Setup => self.setup_items.len(),
        };
        assert!(count <= EMOJI_RESULT_LIMIT, "every list is bounded");
        assert!(
            self.view != LauncherView::Root || count <= ROOT_RESULT_LIMIT + 1,
            "the root list stays bounded"
        );
        count
    }

    #[must_use]
    pub fn is_consistent(&self) -> bool {
        let count = self.row_count();
        let consistent = self.selection.is_none_or(|row| row < count)
            && (count == 0) == self.selection.is_none()
            && self.catalog_items.len() == self.catalog_entries.len()
            && self.root_rows.iter().all(|row| match row {
                RootRow::Entry(index) => *index < self.catalog_items.len(),
                RootRow::Calculation { answer, .. } => !answer.is_empty(),
            })
            && self
                .clipboard_rows
                .iter()
                .all(|index| *index < self.history.entries().len())
            && self
                .emoji_rows
                .iter()
                .all(|index| *index < self.glyphs.len())
            && (self.action_panel.is_none() || (self.panel_visible && self.selection.is_some()))
            && (self.row_sections.is_empty() || sections_are_contiguous(&self.row_sections, count))
            && (!self.query_selected || !self.query.is_empty())
            && (self.resign_hidden_at_uptime.is_none() || !self.panel_visible)
            && (self.visible_rows.first == 0 || self.visible_rows.first < count)
            && (self.command_hold == CommandHold::Released || self.panel_visible);
        assert!(count <= EMOJI_RESULT_LIMIT, "every list is bounded");
        assert!(
            self.query.len() <= QUERY_LENGTH_MAX,
            "the query stays bounded"
        );
        consistent
    }
}
