use crate::action_panel::{
    ACTION_PANEL_PLACEHOLDER, ActionPanelItem, ActionShortcut, ActionSymbol, CANCEL_TITLE,
    ESCAPE_KEY_CAP, LauncherAction, row_shortcut_hint,
};
use crate::calculation_presentation::{
    CalculationSegment, SECTION_TITLE, calculation_presentation,
};
use crate::clipboard::{ContentKind, HistoryEntry};
use crate::clipboard_presentation::{
    INFORMATION_TITLE, InformationRow, content_kind_label, day_title, information_rows, is_image,
    list_title, payload_extension,
};
use crate::command_hotkeys::{
    DELETE_KEY_CAP, HOTKEY_RECORDER_PLACEHOLDER, assigned_chord, chord_key_caps,
};
use crate::launcher_catalog::{CatalogItem, CatalogItemKind, LauncherCommand};
use crate::launcher_navigation::{EMOJI_COLUMNS, LauncherView};
use crate::launcher_state::{Environment, LauncherState, RootRow};
use crate::list_sections::{GridLine, RowSection, grid_lines};
pub use crate::list_sections::{RESULTS_TITLE, SUGGESTIONS_TITLE};
use crate::number_words::title_case;
use crate::setup_checklist::setup_section_title;

pub const ROOT_PLACEHOLDER: &str = "Search for apps or commands...";
pub const CLIPBOARD_PLACEHOLDER: &str = "Type to filter entries...";
pub const EMOJI_PLACEHOLDER: &str = "Search Emoji & Symbols...";
pub const SETUP_PLACEHOLDER: &str = "Filter setup steps...";
pub const FALLBACK_PASTE_TITLE: &str = "Paste Emoji";
pub const COPY_ANSWER_TITLE: &str = "Copy Answer";
pub const OPEN_COMMAND_TITLE: &str = "Open Command";
pub const OPEN_APPLICATION_TITLE: &str = "Open Application";
pub const OPEN_SETTINGS_PANE_TITLE: &str = "Open System Setting";
pub const COPY_TO_CLIPBOARD_TITLE: &str = "Copy to Clipboard";
pub const ACTIONS_TITLE: &str = "Actions";
pub const PRIMARY_KEY_CAPS: [&str; 1] = ["\u{21B5}"];
pub const ACTIONS_KEY_CAPS: [&str; 2] = ["\u{2318}", "K"];
pub const CLIPBOARD_FILTER_TITLE: &str = "All Types";
pub const EMOJI_FILTER_TITLE: &str = "All Categories";
pub const CONFIRM_DELETE_ALL_TITLE: &str = "Delete all clipboard entries?";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RowKind {
    Application,
    SettingsPane,
    Command,
    Calculation,
    ClipboardEntry,
    Emoji,
    SetupRequirement,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum IconKey {
    None,
    Application {
        path: String,
    },
    Command(LauncherCommand),
    ClipboardImage {
        digest: u64,
        extension: &'static str,
    },
    ClipboardText,
    ClipboardMarkup,
    Symbol(ActionSymbol),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalculationCard {
    pub expression_segments: Vec<CalculationSegment>,
    pub answer_text: String,
    pub operation_label: String,
    pub answer_label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewRow {
    pub kind: RowKind,
    pub title: String,
    pub subtitle: String,
    pub accessory: String,
    pub icon: IconKey,
    pub calculation: Option<CalculationCard>,
    pub shortcut: Option<String>,
    pub running: bool,
    pub hotkey: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionHeader {
    pub title: String,
    pub count: Option<usize>,
    pub count_is_lower_bound: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewSection {
    pub header: SectionHeader,
    pub first_row: usize,
    pub row_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardDetail {
    pub preview_text: String,
    pub image: IconKey,
    pub information_title: String,
    pub information: Vec<InformationRow>,
    pub source_icon: IconKey,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionPill {
    pub title: String,
    pub key_caps: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandPill {
    pub title: String,
    pub icon: IconKey,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionBarState {
    pub command: Option<CommandPill>,
    pub primary: Option<ActionPill>,
    pub actions: Option<ActionPill>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionPanelRow {
    pub title: String,
    pub key_caps: Vec<String>,
    pub destructive: bool,
    pub icon: IconKey,
    pub group: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionPanelView {
    pub title: Option<String>,
    pub query: String,
    pub placeholder: String,
    pub rows: Vec<ActionPanelRow>,
    pub selection: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewState {
    pub panel_visible: bool,
    pub view: LauncherView,
    pub query: String,
    pub placeholder: String,
    pub filter_title: Option<String>,
    pub section_header: Option<SectionHeader>,
    pub sections: Vec<ViewSection>,
    pub query_selected: bool,
    pub rows: Vec<ViewRow>,
    pub selection: Option<usize>,
    pub grid_columns: usize,
    pub clipboard_detail: Option<ClipboardDetail>,
    pub primary_action_title: Option<String>,
    pub action_bar: ActionBarState,
    pub action_panel: Option<ActionPanelView>,
    pub row_shortcuts_visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DataSummary {
    pub application_count: usize,
    pub catalog_item_count: usize,
    pub clipboard_entry_count: usize,
    pub usage_record_count: usize,
    pub favorite_count: usize,
    pub catalog_update_pending: bool,
}

impl RowKind {
    #[must_use]
    pub fn name(self) -> &'static str {
        let name = match self {
            RowKind::Application => "application",
            RowKind::SettingsPane => "settings_pane",
            RowKind::Command => "command",
            RowKind::Calculation => "calculation",
            RowKind::ClipboardEntry => "clipboard_entry",
            RowKind::Emoji => "emoji",
            RowKind::SetupRequirement => "setup_requirement",
        };
        assert!(!name.is_empty(), "a row kind has a name");
        assert!(name.is_ascii(), "a row kind name is ASCII");
        name
    }
}

impl IconKey {
    #[must_use]
    pub fn key(&self) -> String {
        let key = match self {
            IconKey::None => String::new(),
            IconKey::Application { path } => format!("application:{path}"),
            IconKey::Command(command) => command.identifier().to_owned(),
            IconKey::ClipboardImage { digest, extension } => {
                format!("clipboard_image:{digest:016x}.{extension}")
            }
            IconKey::ClipboardText => "clipboard_text".to_owned(),
            IconKey::ClipboardMarkup => "clipboard_markup".to_owned(),
            IconKey::Symbol(symbol) => format!("symbol:{}", symbol.system_name()),
        };
        assert_eq!(
            key.is_empty(),
            *self == IconKey::None,
            "only no icon has no key"
        );
        assert!(!key.contains('\n'), "a key is one line");
        key
    }
}

impl SectionHeader {
    #[must_use]
    pub fn count_text(&self) -> Option<String> {
        let text = self.count.map(|count| {
            if self.count_is_lower_bound {
                format!("{count}+")
            } else {
                count.to_string()
            }
        });
        assert!(
            text.as_ref().is_none_or(|shown| !shown.is_empty()),
            "a count has digits"
        );
        if self.count_is_lower_bound {
            assert!(self.count.is_some(), "only a count is a lower bound");
        }
        text
    }

    #[must_use]
    pub fn text(&self) -> String {
        let text = match self.count_text() {
            Some(count) => format!("{}  {count}", self.title),
            None => self.title.clone(),
        };
        assert!(text.starts_with(&self.title), "the title leads the header");
        assert!(!text.is_empty(), "a header has text");
        text
    }
}

#[must_use]
pub fn paste_title(application_name: Option<&str>) -> String {
    let name = application_name.map_or("", str::trim);
    let title = if name.is_empty() {
        FALLBACK_PASTE_TITLE.to_owned()
    } else {
        format!("Paste to {name}")
    };
    assert!(title.starts_with("Paste"), "the action pastes");
    assert!(!title.ends_with(' '), "the title has no trailing space");
    title
}

#[must_use]
pub fn placeholder(view: LauncherView) -> &'static str {
    let placeholder = match view {
        LauncherView::Root => ROOT_PLACEHOLDER,
        LauncherView::ClipboardHistory => CLIPBOARD_PLACEHOLDER,
        LauncherView::EmojiPicker => EMOJI_PLACEHOLDER,
        LauncherView::Setup => SETUP_PLACEHOLDER,
    };
    assert!(!placeholder.is_empty(), "a field has a placeholder");
    assert!(placeholder.is_ascii(), "a placeholder is ASCII");
    placeholder
}

#[must_use]
pub fn clipboard_icon(entry: &HistoryEntry) -> IconKey {
    let icon = match entry.kind {
        ContentKind::Text => IconKey::ClipboardText,
        ContentKind::Html => IconKey::ClipboardMarkup,
        ContentKind::Png | ContentKind::Jpeg => IconKey::ClipboardImage {
            digest: entry.digest,
            extension: payload_extension(entry.kind),
        },
    };
    assert!(icon != IconKey::None, "every entry has an icon");
    assert_eq!(
        matches!(icon, IconKey::ClipboardImage { .. }),
        is_image(entry.kind),
        "only images show a picture"
    );
    icon
}

fn entry_row(item: &CatalogItem, running_applications: &[String]) -> ViewRow {
    let running = matches!(
        &item.kind,
        CatalogItemKind::Application { path } if running_applications.contains(path)
    );
    let (kind, icon) = match &item.kind {
        CatalogItemKind::Application { path } => (
            RowKind::Application,
            IconKey::Application { path: path.clone() },
        ),
        CatalogItemKind::SettingsPane { path } => (
            RowKind::SettingsPane,
            IconKey::Application { path: path.clone() },
        ),
        CatalogItemKind::Command(command) => (RowKind::Command, IconKey::Command(*command)),
    };
    let row = ViewRow {
        kind,
        title: item.title.clone(),
        subtitle: item.subtitle(),
        accessory: item.accessory().to_owned(),
        icon,
        calculation: None,
        shortcut: None,
        running,
        hotkey: Vec::new(),
    };
    assert!(!row.title.is_empty(), "an entry has a title");
    assert!(!row.accessory.is_empty(), "an entry has an accessory");
    if row.running {
        assert!(row.kind == RowKind::Application, "only an application runs");
    }
    row
}

fn calculation_row(expression: &str, answer: &str) -> ViewRow {
    assert!(!answer.is_empty(), "an answer has text");
    let presentation = calculation_presentation(expression, answer);
    let card = CalculationCard {
        expression_segments: presentation.expression_segments,
        answer_text: presentation.answer_text,
        operation_label: presentation.operation_label,
        answer_label: presentation.answer_label,
    };
    let row = ViewRow {
        kind: RowKind::Calculation,
        title: answer.to_owned(),
        subtitle: expression.to_owned(),
        accessory: String::new(),
        icon: IconKey::None,
        calculation: Some(card),
        shortcut: None,
        running: false,
        hotkey: Vec::new(),
    };
    assert!(row.calculation.is_some(), "a calculation row has a card");
    row
}

fn root_view_rows(state: &LauncherState) -> Vec<ViewRow> {
    let rows: Vec<ViewRow> = state
        .root_rows
        .iter()
        .map(|row| match row {
            RootRow::Calculation { expression, answer } => calculation_row(expression, answer),
            RootRow::Entry(index) => {
                entry_row(&state.catalog_items[*index], &state.running_applications)
            }
        })
        .collect();
    assert_eq!(rows.len(), state.root_rows.len(), "one row for each result");
    assert!(
        rows.iter()
            .skip(1)
            .all(|row| row.kind != RowKind::Calculation),
        "only the first row is a calculation"
    );
    rows
}

fn clipboard_view_rows(state: &LauncherState) -> Vec<ViewRow> {
    let entries = state.history.entries();
    let rows: Vec<ViewRow> = state
        .clipboard_rows
        .iter()
        .map(|index| {
            let entry = &entries[*index];
            ViewRow {
                kind: RowKind::ClipboardEntry,
                title: list_title(entry),
                subtitle: String::new(),
                accessory: content_kind_label(entry.kind).to_owned(),
                icon: clipboard_icon(entry),
                calculation: None,
                shortcut: None,
                running: false,
                hotkey: Vec::new(),
            }
        })
        .collect();
    assert_eq!(
        rows.len(),
        state.clipboard_rows.len(),
        "one row for each match"
    );
    assert!(
        rows.iter().all(|row| row.kind == RowKind::ClipboardEntry),
        "the history lists entries"
    );
    rows
}

fn emoji_view_rows(state: &LauncherState) -> Vec<ViewRow> {
    let rows: Vec<ViewRow> = state
        .emoji_rows
        .iter()
        .map(|index| {
            let glyph = &state.glyphs[*index];
            ViewRow {
                kind: RowKind::Emoji,
                title: glyph.text.clone(),
                subtitle: title_case(&glyph.name),
                accessory: String::new(),
                icon: IconKey::None,
                calculation: None,
                shortcut: None,
                running: false,
                hotkey: Vec::new(),
            }
        })
        .collect();
    assert_eq!(
        rows.len(),
        state.emoji_rows.len(),
        "one cell for each glyph"
    );
    assert!(
        rows.iter().all(|row| !row.title.is_empty()),
        "a cell shows a glyph"
    );
    rows
}

fn setup_view_rows(state: &LauncherState) -> Vec<ViewRow> {
    let rows: Vec<ViewRow> = state
        .setup_items
        .iter()
        .map(|item| ViewRow {
            kind: RowKind::SetupRequirement,
            title: item.title.clone(),
            subtitle: item.detail.clone(),
            accessory: item.status.clone(),
            icon: IconKey::Symbol(item.status_symbol()),
            calculation: None,
            shortcut: None,
            running: false,
            hotkey: Vec::new(),
        })
        .collect();
    assert_eq!(
        rows.len(),
        state.setup_items.len(),
        "one row for each requirement"
    );
    assert!(
        rows.iter().all(|row| !row.accessory.is_empty()),
        "each requirement shows its status"
    );
    rows
}

#[must_use]
pub fn section_grid_lines(sections: &[ViewSection], columns: usize) -> Vec<GridLine> {
    let spans: Vec<RowSection> = sections
        .iter()
        .map(|section| RowSection::new(&section.header.title, section.first_row, section.row_count))
        .collect();
    let lines = grid_lines(&spans, columns);
    assert!(lines.len() >= sections.len(), "each section holds a line");
    assert!(
        lines.iter().all(|line| line.section < sections.len()),
        "each line belongs to a section"
    );
    lines
}

fn view_section(section: &RowSection) -> ViewSection {
    let view = ViewSection {
        header: SectionHeader {
            title: section.title.clone(),
            count: section.item_count,
            count_is_lower_bound: section.count_is_lower_bound,
        },
        first_row: section.first_row,
        row_count: section.row_count,
    };
    assert!(!view.header.title.is_empty(), "a section has a title");
    assert!(view.row_count >= 1, "a section holds a row");
    view
}

fn view_sections(state: &LauncherState, environment: &Environment) -> Vec<ViewSection> {
    let sections: Vec<ViewSection> = if state.row_sections().is_empty() {
        section_header(state, environment)
            .map(|header| ViewSection {
                header,
                first_row: 0,
                row_count: state.row_count(),
            })
            .into_iter()
            .collect()
    } else {
        state.row_sections().iter().map(view_section).collect()
    };
    assert_eq!(
        sections.is_empty(),
        state.row_count() == 0,
        "rows sit in sections"
    );
    assert!(
        sections
            .iter()
            .map(|section| section.row_count)
            .sum::<usize>()
            == state.row_count(),
        "the sections hold every row"
    );
    sections
}

fn section_header(state: &LauncherState, environment: &Environment) -> Option<SectionHeader> {
    if state.row_count() == 0 {
        return None;
    }
    let header = match state.view {
        LauncherView::Root => {
            let title = if state.query.is_empty() {
                SUGGESTIONS_TITLE
            } else if matches!(state.root_rows.first(), Some(RootRow::Calculation { .. })) {
                SECTION_TITLE
            } else {
                RESULTS_TITLE
            };
            SectionHeader {
                title: title.to_owned(),
                count: None,
                count_is_lower_bound: false,
            }
        }
        LauncherView::ClipboardHistory => {
            let first = &state.history.entries()[state.clipboard_rows[0]];
            SectionHeader {
                title: day_title(
                    first.captured_seconds.max(0),
                    environment.wall_seconds,
                    environment.utc_offset_seconds,
                ),
                count: None,
                count_is_lower_bound: false,
            }
        }
        LauncherView::EmojiPicker => SectionHeader {
            title: RESULTS_TITLE.to_owned(),
            count: Some(state.emoji_rows.len()),
            count_is_lower_bound: false,
        },
        LauncherView::Setup => SectionHeader {
            title: setup_section_title(
                state
                    .setup_observation
                    .as_ref()
                    .map_or("", |observation| observation.application_version.as_str()),
            ),
            count: None,
            count_is_lower_bound: false,
        },
    };
    assert!(!header.title.is_empty(), "a section has a title");
    assert_eq!(
        header.count.is_some(),
        state.view == LauncherView::EmojiPicker,
        "only the emoji section counts"
    );
    Some(header)
}

#[must_use]
pub fn source_application_icon(state: &LauncherState, source: &str) -> IconKey {
    let icon = state
        .catalog_items
        .iter()
        .find_map(|item| match &item.kind {
            CatalogItemKind::Application { path } if item.title == source => {
                Some(IconKey::Application { path: path.clone() })
            }
            _ => None,
        })
        .unwrap_or(IconKey::None);
    assert!(
        matches!(icon, IconKey::None | IconKey::Application { .. }),
        "a source shows an application icon or none"
    );
    assert!(
        !matches!(&icon, IconKey::Application { path } if !path.starts_with('/')),
        "an application path is absolute"
    );
    icon
}

fn clipboard_detail(state: &LauncherState, environment: &Environment) -> Option<ClipboardDetail> {
    if state.view != LauncherView::ClipboardHistory {
        return None;
    }
    let row = state.selection?;
    let entry = &state.history.entries()[state.clipboard_rows[row]];
    let image = if is_image(entry.kind) {
        clipboard_icon(entry)
    } else if entry.kind == ContentKind::Html {
        IconKey::ClipboardMarkup
    } else {
        IconKey::None
    };
    let preview_text = if entry.kind == ContentKind::Html {
        String::new()
    } else {
        entry.preview.clone()
    };
    let detail = ClipboardDetail {
        preview_text,
        image,
        information_title: INFORMATION_TITLE.to_owned(),
        information: information_rows(
            entry,
            environment.wall_seconds,
            environment.utc_offset_seconds,
        ),
        source_icon: source_application_icon(state, &entry.source),
    };
    assert!(detail.information.len() >= 3, "every item has information");
    assert!(
        detail.image == IconKey::None || entry.kind != ContentKind::Text,
        "text shows no picture"
    );
    Some(detail)
}

#[must_use]
pub fn primary_action_title(state: &LauncherState) -> Option<String> {
    let row = state.selection.filter(|row| *row < state.row_count())?;
    let title = match state.view {
        LauncherView::Root => match &state.root_rows[row] {
            RootRow::Calculation { .. } => COPY_ANSWER_TITLE.to_owned(),
            RootRow::Entry(index) => match state.catalog_items[*index].kind {
                CatalogItemKind::Command(_) => OPEN_COMMAND_TITLE.to_owned(),
                CatalogItemKind::Application { .. } => OPEN_APPLICATION_TITLE.to_owned(),
                CatalogItemKind::SettingsPane { .. } => OPEN_SETTINGS_PANE_TITLE.to_owned(),
            },
        },
        LauncherView::ClipboardHistory => COPY_TO_CLIPBOARD_TITLE.to_owned(),
        LauncherView::EmojiPicker => paste_title(state.frontmost_application.as_deref()),
        LauncherView::Setup => state.setup_items[row].action_title.clone(),
    };
    assert!(!title.is_empty(), "an action has a title");
    assert!(!title.contains('\n'), "an action title is one line");
    Some(title)
}

fn key_caps(caps: &[&str]) -> Vec<String> {
    let owned: Vec<String> = caps.iter().map(|cap| (*cap).to_owned()).collect();
    assert_eq!(owned.len(), caps.len(), "one cap for each glyph");
    assert!(owned.iter().all(|cap| !cap.is_empty()), "a cap has a glyph");
    owned
}

#[must_use]
pub fn action_bar(view: LauncherView, primary_title: Option<&str>) -> ActionBarState {
    let command = LauncherCommand::of_view(view).map(|command| CommandPill {
        title: command.title().to_owned(),
        icon: IconKey::Command(command),
    });
    let primary = primary_title.map(|title| ActionPill {
        title: title.to_owned(),
        key_caps: key_caps(&PRIMARY_KEY_CAPS),
    });
    let actions = primary_title.map(|_| ActionPill {
        title: ACTIONS_TITLE.to_owned(),
        key_caps: key_caps(&ACTIONS_KEY_CAPS),
    });
    let bar = ActionBarState {
        command,
        primary,
        actions,
    };
    assert_eq!(
        bar.command.is_none(),
        view == LauncherView::Root,
        "the root has no command"
    );
    assert_eq!(
        bar.primary.is_some(),
        bar.actions.is_some(),
        "the actions follow"
    );
    bar
}

fn action_key_caps(action: LauncherAction, hotkey_caps: &[String], recording: bool) -> Vec<String> {
    let caps = match action {
        LauncherAction::SetHotkey => hotkey_caps.to_vec(),
        LauncherAction::RemoveHotkey if recording => vec![DELETE_KEY_CAP.to_owned()],
        _ => action
            .shortcut()
            .map_or_else(Vec::new, ActionShortcut::key_caps),
    };
    if caps.is_empty() {
        assert!(
            matches!(
                action,
                LauncherAction::SetHotkey | LauncherAction::RemoveHotkey
            ),
            "an action with a shortcut shows its keys"
        );
    }
    assert!(caps.len() <= 5, "a shortcut has few keys");
    caps
}

fn action_panel_row(
    item: ActionPanelItem,
    titles: &[(LauncherAction, String)],
    filtered: bool,
    (hotkey_caps, recording): (&[String], bool),
) -> ActionPanelRow {
    let title_of = |wanted: LauncherAction| {
        titles
            .iter()
            .find(|(action, _)| *action == wanted)
            .map_or_else(String::new, |(_, title)| title.clone())
    };
    let row = match item {
        ActionPanelItem::Run(action) => ActionPanelRow {
            title: title_of(action),
            key_caps: action_key_caps(action, hotkey_caps, recording),
            destructive: action.is_destructive(),
            icon: IconKey::Symbol(action.symbol()),
            group: if filtered { 0 } else { action.group() },
        },
        ActionPanelItem::Confirm(action) => ActionPanelRow {
            title: title_of(action),
            key_caps: ActionShortcut::Return.key_caps(),
            destructive: true,
            icon: IconKey::Symbol(action.symbol()),
            group: 0,
        },
        ActionPanelItem::Cancel => ActionPanelRow {
            title: CANCEL_TITLE.to_owned(),
            key_caps: vec![ESCAPE_KEY_CAP.to_owned()],
            destructive: false,
            icon: IconKey::Symbol(ActionSymbol::Cancel),
            group: 0,
        },
    };
    assert!(
        matches!(row.icon, IconKey::Symbol(_)),
        "an action row shows a system symbol"
    );
    assert!(!row.title.is_empty(), "an action row has a title");
    if row.key_caps.is_empty() {
        assert!(
            matches!(
                item,
                ActionPanelItem::Run(LauncherAction::SetHotkey | LauncherAction::RemoveHotkey)
            ),
            "an action row shows its keys"
        );
    }
    if filtered {
        assert!(row.group == 0, "a filtered action list is one group");
    }
    row
}

#[must_use]
pub fn action_panel_view(state: &LauncherState) -> Option<ActionPanelView> {
    let panel = state.action_panel()?;
    let titles = state.available_actions();
    let filtered = !panel.query.is_empty();
    let hotkey_caps = state
        .subject_hotkey()
        .map_or_else(Vec::new, |chord| chord_key_caps(&chord));
    let recorder = state.hotkey_recorder();
    let rows: Vec<ActionPanelRow> = state
        .action_panel_items()
        .into_iter()
        .map(|item| action_panel_row(item, &titles, filtered, (&hotkey_caps, recorder.is_some())))
        .collect();
    let title = match recorder {
        Some(recorder) => Some(recorder.message.text(&recorder.title)),
        None => panel
            .confirming
            .map(|_| CONFIRM_DELETE_ALL_TITLE.to_owned()),
    };
    let placeholder = if recorder.is_some() {
        HOTKEY_RECORDER_PLACEHOLDER
    } else {
        ACTION_PANEL_PLACEHOLDER
    };
    let view = ActionPanelView {
        title,
        query: panel.query.clone(),
        placeholder: placeholder.to_owned(),
        selection: panel.selection,
        rows,
    };
    assert!(
        view.selection.is_none_or(|index| index < view.rows.len()),
        "the panel selection is a row"
    );
    assert_eq!(
        view.selection.is_some(),
        !view.rows.is_empty(),
        "a panel with rows has a selection"
    );
    Some(view)
}

#[must_use]
pub fn view_state(state: &LauncherState, environment: &Environment) -> ViewState {
    assert!(
        environment.is_valid(),
        "the shell passes a valid environment"
    );
    let mut rows = match state.view {
        LauncherView::Root => root_view_rows(state),
        LauncherView::ClipboardHistory => clipboard_view_rows(state),
        LauncherView::EmojiPicker => emoji_view_rows(state),
        LauncherView::Setup => setup_view_rows(state),
    };
    let visible_rows = state.visible_rows();
    for (index, row) in rows.iter_mut().enumerate() {
        row.shortcut = visible_rows
            .digit_of_row(index)
            .and_then(|digit| row_shortcut_hint(digit - 1));
    }
    if state.view == LauncherView::Root {
        for (row, root_row) in rows.iter_mut().zip(&state.root_rows) {
            if let RootRow::Entry(index) = root_row {
                let identifier = state.catalog_items[*index].identifier();
                row.hotkey = assigned_chord(state.command_hotkeys(), identifier)
                    .map_or_else(Vec::new, chord_key_caps);
            }
        }
    }
    let primary = primary_action_title(state);
    let filter_title = match state.view {
        LauncherView::Root | LauncherView::Setup => None,
        LauncherView::ClipboardHistory => Some(CLIPBOARD_FILTER_TITLE.to_owned()),
        LauncherView::EmojiPicker => Some(EMOJI_FILTER_TITLE.to_owned()),
    };
    let sections = view_sections(state, environment);
    let projected = ViewState {
        panel_visible: state.panel_visible,
        view: state.view,
        query: state.query.clone(),
        placeholder: placeholder(state.view).to_owned(),
        filter_title,
        section_header: sections.first().map(|section| section.header.clone()),
        sections,
        query_selected: state.query_selected(),
        selection: state.selection,
        grid_columns: if state.view == LauncherView::EmojiPicker {
            EMOJI_COLUMNS
        } else {
            0
        },
        clipboard_detail: clipboard_detail(state, environment),
        action_bar: action_bar(state.view, primary.as_deref()),
        primary_action_title: primary,
        action_panel: action_panel_view(state),
        row_shortcuts_visible: state.row_shortcuts_visible(),
        rows,
    };
    assert!(
        projected
            .selection
            .is_none_or(|row| row < projected.rows.len()),
        "the selection is in the rows"
    );
    assert_eq!(
        projected.section_header.is_some(),
        !projected.rows.is_empty(),
        "a header shows over rows"
    );
    projected
}

#[must_use]
pub fn data_summary(state: &LauncherState) -> DataSummary {
    let application_count = state
        .catalog_items
        .iter()
        .filter(|item| matches!(item.kind, CatalogItemKind::Application { .. }))
        .count();
    let summary = DataSummary {
        application_count,
        catalog_item_count: state.catalog_items.len(),
        clipboard_entry_count: state.history.entries().len(),
        usage_record_count: state.usage.len(),
        favorite_count: state.favorite_titles.len(),
        catalog_update_pending: state.catalog_update_pending(),
    };
    assert!(
        summary.application_count < summary.catalog_item_count,
        "the catalog lists the commands after the applications"
    );
    assert!(
        summary.favorite_count <= crate::launcher_catalog::FAVORITE_COUNT_MAX,
        "favorites stay few"
    );
    summary
}
