use launcher_core::clipboard::{ContentKind, History, HistoryEntry};
use launcher_core::clipboard_presentation::image_preview_title;
use launcher_core::frecency::UsageTable;
use launcher_core::launcher_catalog::ApplicationRecord;
use launcher_core::launcher_navigation::{
    HOTKEY_CLOSE_AFTER_RESIGN_SECONDS, LauncherView, PanelStatus,
};
use launcher_core::launcher_reducer::{apply, handles_key, row_press_event};
use launcher_core::launcher_state::{
    Environment, HideReason, KeyInput, LauncherConfiguration, LauncherEffect, LauncherEvent,
    LauncherState, PasteboardContent, QUERY_LENGTH_MAX, RootRow,
};
use launcher_core::system_usage_prior::SystemUsageRecord;
use launcher_core::view_state::{IconKey, RowKind, ViewState, data_summary, view_state};

const WALL_SECONDS: i64 = 1_800_000_000;
const HIDDEN: PanelStatus = PanelStatus {
    visible: false,
    key: false,
};
const VISIBLE_KEY: PanelStatus = PanelStatus {
    visible: true,
    key: true,
};
const VISIBLE_NOT_KEY: PanelStatus = PanelStatus {
    visible: true,
    key: false,
};

struct Session {
    state: Option<LauncherState>,
    environment: Environment,
}

impl Session {
    fn new() -> Session {
        Session::with_configuration(LauncherConfiguration::standard())
    }

    fn with_configuration(configuration: LauncherConfiguration) -> Session {
        Session {
            state: Some(LauncherState::new(configuration)),
            environment: Environment {
                wall_seconds: WALL_SECONDS,
                uptime_seconds: 1000.0,
                utc_offset_seconds: 0,
            },
        }
    }

    fn with_catalog() -> Session {
        let mut session = Session::new();
        session.send(LauncherEvent::CatalogUpdated(applications()));
        session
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

    fn query(&mut self, text: &str) -> Vec<LauncherEffect> {
        self.key(KeyInput::QueryText(text.to_owned()))
    }

    fn show(&mut self) -> Vec<LauncherEffect> {
        self.send(LauncherEvent::Hotkey(HIDDEN))
    }

    fn advance(&mut self, seconds: f64) {
        self.environment.uptime_seconds += seconds;
    }

    fn state(&self) -> &LauncherState {
        self.state.as_ref().expect("the session holds a state")
    }

    fn view_state(&self) -> ViewState {
        view_state(self.state(), &self.environment)
    }

    fn row_titles(&self) -> Vec<String> {
        self.view_state()
            .rows
            .iter()
            .map(|row| row.title.clone())
            .collect()
    }

    fn enter_command(&mut self, title: &str) {
        self.query(title);
        assert_eq!(self.row_titles().first().map(String::as_str), Some(title));
        let effects = self.key(KeyInput::Enter);
        assert!(
            effects.iter().all(|effect| matches!(
                effect,
                LauncherEffect::RecordLaunch { .. } | LauncherEffect::PersistUsage { .. }
            )),
            "entering a command only records its use"
        );
    }
}

fn applications() -> Vec<ApplicationRecord> {
    [
        ("Safari", "/Applications/Safari.app"),
        ("Stocks", "/System/Applications/Stocks.app"),
        (
            "System Settings",
            "/System/Applications/System Settings.app",
        ),
        ("Notes", "/System/Applications/Notes.app"),
        ("Calendar", "/System/Applications/Calendar.app"),
    ]
    .iter()
    .map(|(title, path)| ApplicationRecord {
        title: (*title).to_owned(),
        path: (*path).to_owned(),
    })
    .collect()
}

fn entry(digest: u64, kind: ContentKind, captured_seconds: i64, preview: &str) -> HistoryEntry {
    HistoryEntry {
        digest,
        kind,
        captured_seconds,
        source: "Notes".to_owned(),
        preview: preview.to_owned(),
        byte_count: 0,
        copy_count: 1,
        first_captured_seconds: captured_seconds,
    }
}

fn sample_history() -> History {
    let mut history = History::new(500);
    history.record(entry(
        3,
        ContentKind::Png,
        WALL_SECONDS - 3 * 86_400,
        "Image (4x4)",
    ));
    history.record(entry(
        2,
        ContentKind::Html,
        WALL_SECONDS - 86_400,
        "Bold words",
    ));
    history.record(entry(
        1,
        ContentKind::Text,
        WALL_SECONDS - 60,
        "hello brave world",
    ));
    history
}

fn hide_reasons(effects: &[LauncherEffect]) -> Vec<HideReason> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            LauncherEffect::HidePanel(reason) => Some(*reason),
            _ => None,
        })
        .collect()
}

#[test]
fn a_new_launcher_is_hidden_at_the_root_with_no_favorites() {
    let session = Session::new();
    let projected = session.view_state();
    assert!(!projected.panel_visible);
    assert_eq!(projected.view, LauncherView::Root);
    assert_eq!(projected.placeholder, "Search for apps or commands...");
    assert_eq!(
        session.row_titles(),
        ["Clipboard History", "Search Emoji & Symbols"]
    );
    assert_eq!(
        projected.section_header.expect("a header").title,
        "Commands"
    );
    assert_eq!(projected.sections.len(), 1);
    assert!(session.state().favorite_titles().is_empty());
    assert_eq!(projected.selection, Some(0));
    assert_eq!(
        projected.primary_action_title.as_deref(),
        Some("Open Command")
    );
}

#[test]
fn the_hotkey_shows_a_hidden_panel_and_requests_the_first_scan() {
    let mut session = Session::new();
    let effects = session.show();
    assert_eq!(
        effects,
        [LauncherEffect::ShowPanel, LauncherEffect::ScanApplications]
    );
    assert!(session.state().panel_visible());
    let effects = session.send(LauncherEvent::Hotkey(VISIBLE_KEY));
    assert_eq!(effects, [LauncherEffect::HidePanel(HideReason::Hotkey)]);
    assert!(!session.state().panel_visible());
}

#[test]
fn the_scan_repeats_only_after_the_refresh_interval() {
    let mut session = Session::new();
    session.show();
    session.send(LauncherEvent::Hotkey(VISIBLE_KEY));
    session.advance(100.0);
    assert_eq!(session.show(), [LauncherEffect::ShowPanel]);
    session.send(LauncherEvent::Hotkey(VISIBLE_KEY));
    session.advance(20.0);
    assert_eq!(
        session.show(),
        [LauncherEffect::ShowPanel, LauncherEffect::ScanApplications]
    );
}

#[test]
fn a_catalog_from_the_shell_counts_as_a_fresh_scan() {
    let mut session = Session::with_catalog();
    assert_eq!(session.show(), [LauncherEffect::ShowPanel]);
    session.send(LauncherEvent::Hotkey(VISIBLE_KEY));
    session.advance(121.0);
    assert_eq!(
        session.show(),
        [LauncherEffect::ShowPanel, LauncherEffect::ScanApplications]
    );
}

#[test]
fn the_hotkey_toggle_follows_the_real_visibility_and_not_the_recorded_one() {
    let mut session = Session::new();
    session.show();
    assert!(session.state().panel_visible());
    let effects = session.send(LauncherEvent::Hotkey(HIDDEN));
    assert_eq!(effects.first(), Some(&LauncherEffect::ShowPanel));
    assert!(session.state().panel_visible());
    let mut hidden_session = Session::new();
    assert!(!hidden_session.state().panel_visible());
    let effects = hidden_session.send(LauncherEvent::Hotkey(VISIBLE_NOT_KEY));
    assert_eq!(effects, [LauncherEffect::HidePanel(HideReason::Hotkey)]);
    assert!(!hidden_session.state().panel_visible());
}

#[test]
fn a_query_ranks_the_catalog_and_names_the_results_section() {
    let mut session = Session::with_catalog();
    session.show();
    session.query("saf");
    let projected = session.view_state();
    assert_eq!(projected.rows[0].title, "Safari");
    assert_eq!(projected.rows[0].kind, RowKind::Application);
    assert_eq!(projected.rows[0].accessory, "Application");
    assert_eq!(
        projected.rows[0].icon,
        IconKey::Application {
            path: "/Applications/Safari.app".to_owned()
        }
    );
    assert_eq!(
        projected.rows[0].icon.key(),
        "application:/Applications/Safari.app"
    );
    assert_eq!(projected.section_header.expect("a header").title, "Results");
    assert_eq!(
        projected.primary_action_title.as_deref(),
        Some("Open Application")
    );
}

#[test]
fn an_expression_puts_the_calculator_row_first() {
    let mut session = Session::with_catalog();
    session.show();
    session.query("12*7+3");
    let projected = session.view_state();
    let row = &projected.rows[0];
    assert_eq!(row.kind, RowKind::Calculation);
    assert_eq!(row.title, "87");
    assert_eq!(row.subtitle, "12*7+3");
    let card = row.calculation.as_ref().expect("a card");
    assert_eq!(card.answer_text, "87");
    assert_eq!(card.operation_label, "Expression");
    assert_eq!(card.answer_label, "Eighty-Seven");
    let expression: String = card
        .expression_segments
        .iter()
        .map(|segment| segment.text.as_str())
        .collect();
    assert_eq!(expression, "12\u{00D7}7+3");
    assert_eq!(
        projected.section_header.expect("a header").title,
        "Calculator"
    );
    assert_eq!(
        projected.primary_action_title.as_deref(),
        Some("Copy Answer")
    );
    session.query("1200+34");
    let card = session.view_state().rows[0]
        .calculation
        .clone()
        .expect("a card");
    assert_eq!(card.answer_text, "1,234");
    assert_eq!(card.operation_label, "Sum");
}

#[test]
fn a_blank_query_without_usage_shows_only_the_commands() {
    let mut session = Session::with_catalog();
    session.query("   ");
    let projected = session.view_state();
    assert_eq!(projected.rows.len(), 2);
    assert_eq!(
        projected.section_header.expect("a header").title,
        "Commands"
    );
}

#[test]
fn the_escape_chain_returns_to_root_then_clears_then_hides() {
    let mut session = Session::with_catalog();
    session.show();
    session.enter_command("Search Emoji & Symbols");
    let glyph_count = session.view_state().rows.len();
    session.query("heart");
    assert_eq!(session.state().view(), LauncherView::EmojiPicker);
    assert!(session.view_state().rows.len() < glyph_count);
    assert!(session.key(KeyInput::Escape).is_empty());
    assert_eq!(session.state().view(), LauncherView::EmojiPicker);
    assert_eq!(session.state().query(), "");
    assert_eq!(session.view_state().rows.len(), glyph_count);
    assert!(session.key(KeyInput::Escape).is_empty());
    assert_eq!(session.state().view(), LauncherView::Root);
    assert_eq!(session.state().query(), "Search Emoji & Symbols");
    assert!(session.view_state().query_selected);
    session.query("saf");
    assert!(!session.view_state().query_selected);
    assert!(session.key(KeyInput::Escape).is_empty());
    assert_eq!(session.state().query(), "");
    assert!(session.state().panel_visible());
    let effects = session.key(KeyInput::Escape);
    assert_eq!(effects, [LauncherEffect::HidePanel(HideReason::Escape)]);
    assert!(!session.state().panel_visible());
}

#[test]
fn escape_in_a_sub_view_without_a_query_returns_to_root_and_stays_visible() {
    let mut session = Session::with_catalog();
    session.show();
    session.enter_command("Clipboard History");
    assert_eq!(session.state().query(), "");
    assert!(session.key(KeyInput::Escape).is_empty());
    assert_eq!(session.state().view(), LauncherView::Root);
    assert!(session.state().panel_visible());
}

#[test]
fn enter_on_a_command_opens_its_view() {
    let mut session = Session::with_catalog();
    session.show();
    session.enter_command("Clipboard History");
    let projected = session.view_state();
    assert_eq!(projected.view, LauncherView::ClipboardHistory);
    assert_eq!(projected.query, "");
    assert_eq!(projected.placeholder, "Type to filter entries...");
    assert_eq!(projected.filter_title.as_deref(), Some("All Types"));
    let command = projected.action_bar.command.expect("a command pill");
    assert_eq!(command.title, "Clipboard History");
    assert_eq!(command.icon.key(), "command:clipboard_history");
    session.key(KeyInput::Escape);
    session.enter_command("Search Emoji & Symbols");
    let projected = session.view_state();
    assert_eq!(projected.placeholder, "Search Emoji & Symbols...");
    assert_eq!(projected.filter_title.as_deref(), Some("All Categories"));
    assert_eq!(projected.grid_columns, 8);
}

#[test]
fn enter_on_an_application_records_persists_hides_and_opens() {
    let mut session = Session::with_catalog();
    session.show();
    session.query("stoc");
    let effects = session.key(KeyInput::Enter);
    let path = "/System/Applications/Stocks.app".to_owned();
    assert_eq!(effects.len(), 4);
    assert_eq!(
        effects[0],
        LauncherEffect::RecordLaunch {
            identifier: path.clone(),
            now_seconds: WALL_SECONDS
        }
    );
    let LauncherEffect::PersistUsage { text } = &effects[1] else {
        panic!("the usage is persisted");
    };
    assert!(text.starts_with("/System/Applications/Stocks.app\t1\t"));
    assert_eq!(
        effects[2],
        LauncherEffect::HidePanel(HideReason::OpenApplication)
    );
    assert_eq!(
        effects[3],
        LauncherEffect::OpenApplication { path: path.clone() }
    );
    assert_eq!(
        session
            .state()
            .usage()
            .record(&path)
            .map(|record| record.count),
        Some(1)
    );
    assert_eq!(session.state().query(), "");
    assert_eq!(session.state().view(), LauncherView::Root);
}

#[test]
fn enter_on_the_calculator_copies_the_answer_and_clears_the_query() {
    let mut session = Session::with_catalog();
    session.show();
    session.query("12*7+3");
    let effects = session.key(KeyInput::Enter);
    assert_eq!(
        effects,
        [
            LauncherEffect::WritePasteboard(PasteboardContent::Text("87".to_owned())),
            LauncherEffect::HidePanel(HideReason::CopyAnswer),
        ]
    );
    session.show();
    session.query("2^10");
    let effects = session.key(KeyInput::Enter);
    assert_eq!(
        effects.first(),
        Some(&LauncherEffect::WritePasteboard(PasteboardContent::Text(
            "1,024".to_owned()
        )))
    );
    assert_eq!(session.state().query(), "");
    assert!(!session.state().panel_visible());
}

#[test]
fn enter_on_a_clipboard_item_copies_without_a_paste_and_keeps_the_view() {
    let mut session = Session::with_catalog();
    session.send(LauncherEvent::ClipboardHistoryUpdated(sample_history()));
    session.show();
    session.enter_command("Clipboard History");
    session.query("brave");
    let effects = session.key(KeyInput::Enter);
    assert_eq!(
        effects,
        [
            LauncherEffect::WritePasteboard(PasteboardContent::ClipboardEntry(entry(
                1,
                ContentKind::Text,
                WALL_SECONDS - 60,
                "hello brave world"
            ))),
            LauncherEffect::HidePanel(HideReason::CopyClipboard),
        ]
    );
    assert!(!effects.contains(&LauncherEffect::PostPaste));
    assert_eq!(session.state().view(), LauncherView::ClipboardHistory);
    assert_eq!(session.state().query(), "brave");
}

#[test]
fn enter_on_an_emoji_writes_hides_and_then_pastes() {
    let mut session = Session::with_catalog();
    session.show();
    session.enter_command("Search Emoji & Symbols");
    session.query("grinning");
    let effects = session.key(KeyInput::Enter);
    assert_eq!(
        effects.first(),
        Some(&LauncherEffect::RecordLaunch {
            identifier: "emoji:\u{1F600}".to_owned(),
            now_seconds: WALL_SECONDS,
        })
    );
    assert_eq!(
        effects[effects.len() - 3..],
        [
            LauncherEffect::WritePasteboard(PasteboardContent::Text("\u{1F600}".to_owned())),
            LauncherEffect::HidePanel(HideReason::PasteEmoji),
            LauncherEffect::PostPaste,
        ]
    );
    assert_eq!(session.state().view(), LauncherView::EmojiPicker);
    assert_eq!(session.state().query(), "grinning");
}

#[test]
fn enter_without_a_selection_does_nothing() {
    let mut session = Session::with_catalog();
    session.show();
    session.enter_command("Clipboard History");
    assert_eq!(session.state().selection(), None);
    assert!(session.key(KeyInput::Enter).is_empty());
    assert!(session.state().panel_visible());
    session.key(KeyInput::Escape);
    session.query("zzzzqqq");
    assert!(session.key(KeyInput::Enter).is_empty());
}

#[test]
fn a_hotkey_hide_retains_the_view_and_query_within_ninety_seconds() {
    let mut session = Session::with_catalog();
    session.show();
    session.enter_command("Search Emoji & Symbols");
    session.query("heart");
    session.send(LauncherEvent::Hotkey(VISIBLE_KEY));
    session.advance(89.9);
    session.show();
    assert_eq!(session.state().view(), LauncherView::EmojiPicker);
    assert_eq!(session.state().query(), "heart");
}

#[test]
fn a_show_after_ninety_seconds_pops_to_the_root() {
    let mut session = Session::with_catalog();
    session.show();
    session.enter_command("Search Emoji & Symbols");
    session.query("heart");
    session.send(LauncherEvent::Hotkey(VISIBLE_KEY));
    session.advance(90.0);
    session.show();
    assert_eq!(session.state().view(), LauncherView::Root);
    assert_eq!(session.state().query(), "");
}

#[test]
fn the_state_after_an_action_is_retained_until_the_pop_to_root() {
    let mut session = Session::with_catalog();
    session.send(LauncherEvent::ClipboardHistoryUpdated(sample_history()));
    session.show();
    session.enter_command("Clipboard History");
    session.query("brave");
    session.key(KeyInput::Enter);
    session.advance(10.0);
    session.show();
    assert_eq!(session.state().view(), LauncherView::ClipboardHistory);
    assert_eq!(session.state().query(), "brave");
    session.send(LauncherEvent::Hotkey(VISIBLE_KEY));
    session.advance(95.0);
    session.show();
    assert_eq!(session.state().view(), LauncherView::Root);
}

#[test]
fn a_clock_tick_pops_a_long_hidden_panel_to_the_root() {
    let mut session = Session::with_catalog();
    session.show();
    session.query("saf");
    session.send(LauncherEvent::ClockTick);
    assert_eq!(session.state().query(), "saf");
    session.send(LauncherEvent::Hotkey(VISIBLE_KEY));
    session.advance(30.0);
    assert!(session.send(LauncherEvent::ClockTick).is_empty());
    assert_eq!(session.state().query(), "saf");
    session.advance(60.0);
    assert!(session.send(LauncherEvent::ClockTick).is_empty());
    assert_eq!(session.state().query(), "");
    assert!(!session.state().panel_visible());
}

#[test]
fn a_resign_hides_only_a_visible_panel_that_lost_the_key_status() {
    let mut session = Session::new();
    assert!(session.send(LauncherEvent::ResignKey(HIDDEN)).is_empty());
    session.show();
    assert!(
        session
            .send(LauncherEvent::ResignKey(VISIBLE_KEY))
            .is_empty()
    );
    assert!(session.state().panel_visible());
    let effects = session.send(LauncherEvent::ResignKey(VISIBLE_NOT_KEY));
    assert_eq!(effects, [LauncherEffect::HidePanel(HideReason::ResignKey)]);
    assert!(!session.state().panel_visible());
}

#[test]
fn a_hotkey_right_after_a_resign_hide_closes_the_panel() {
    let mut session = Session::new();
    session.show();
    session.send(LauncherEvent::ResignKey(VISIBLE_NOT_KEY));
    assert!(session.state().resign_hidden_at_uptime().is_some());
    session.advance(0.002);
    let effects = session.send(LauncherEvent::Hotkey(HIDDEN));
    assert_eq!(effects, [LauncherEffect::HidePanel(HideReason::Hotkey)]);
    assert!(!session.state().panel_visible());
    assert!(session.state().resign_hidden_at_uptime().is_none());
    session.advance(0.002);
    let effects = session.send(LauncherEvent::Hotkey(HIDDEN));
    assert_eq!(effects.first(), Some(&LauncherEffect::ShowPanel));
    assert!(session.state().panel_visible());
}

#[test]
fn a_hotkey_long_after_a_resign_hide_shows_the_panel() {
    let mut session = Session::new();
    session.show();
    session.send(LauncherEvent::ResignKey(VISIBLE_NOT_KEY));
    session.advance(HOTKEY_CLOSE_AFTER_RESIGN_SECONDS);
    let effects = session.send(LauncherEvent::Hotkey(HIDDEN));
    assert_eq!(effects.first(), Some(&LauncherEffect::ShowPanel));
    assert!(session.state().panel_visible());
    assert!(session.state().resign_hidden_at_uptime().is_none());
}

#[test]
fn a_hotkey_after_an_escape_hide_shows_the_panel_at_once() {
    let mut session = Session::new();
    session.show();
    session.send(LauncherEvent::Key(KeyInput::Escape));
    assert!(!session.state().panel_visible());
    assert!(session.state().resign_hidden_at_uptime().is_none());
    session.advance(0.002);
    let effects = session.send(LauncherEvent::Hotkey(HIDDEN));
    assert_eq!(effects.first(), Some(&LauncherEffect::ShowPanel));
}

#[test]
fn the_list_selection_moves_with_arrows_and_control_keys_and_stops_at_the_ends() {
    let mut session = Session::with_catalog();
    session.show();
    session.query("s");
    let count = session.view_state().rows.len();
    assert!(count >= 3);
    session.key(KeyInput::Up);
    assert_eq!(session.state().selection(), Some(0));
    session.key(KeyInput::Down);
    assert_eq!(session.state().selection(), Some(1));
    session.key(KeyInput::ControlJ);
    assert_eq!(session.state().selection(), Some(2));
    session.key(KeyInput::ControlK);
    assert_eq!(session.state().selection(), Some(1));
    for _ in 0..count + 2 {
        session.key(KeyInput::Down);
    }
    assert_eq!(session.state().selection(), Some(count - 1));
    session.query("sa");
    assert_eq!(session.state().selection(), Some(0));
}

#[test]
fn the_emoji_grid_moves_by_cells_and_rows_of_eight() {
    let mut session = Session::with_catalog();
    session.show();
    session.enter_command("Search Emoji & Symbols");
    let count = session.view_state().rows.len();
    assert!(count > 16);
    session.key(KeyInput::Right);
    assert_eq!(session.state().selection(), Some(1));
    session.key(KeyInput::Down);
    assert_eq!(session.state().selection(), Some(9));
    session.key(KeyInput::ControlJ);
    assert_eq!(session.state().selection(), Some(17));
    session.key(KeyInput::Up);
    assert_eq!(session.state().selection(), Some(9));
    session.key(KeyInput::Left);
    assert_eq!(session.state().selection(), Some(8));
    session.key(KeyInput::ControlK);
    assert_eq!(session.state().selection(), Some(0));
    session.key(KeyInput::Up);
    assert_eq!(session.state().selection(), Some(0));
    session.key(KeyInput::Left);
    assert_eq!(session.state().selection(), Some(0));
    session.query("rocket");
    let found = session.view_state().rows.len();
    for _ in 0..found + 2 {
        session.key(KeyInput::Right);
    }
    assert_eq!(session.state().selection(), Some(found - 1));
    session.key(KeyInput::Down);
    assert_eq!(session.state().selection(), Some(found - 1));
}

#[test]
fn horizontal_keys_pass_to_the_text_field_outside_the_emoji_grid() {
    let mut session = Session::with_catalog();
    session.show();
    session.query("s");
    assert!(!handles_key(session.state(), &KeyInput::Left));
    assert!(!handles_key(session.state(), &KeyInput::Right));
    assert!(handles_key(session.state(), &KeyInput::Down));
    session.key(KeyInput::Right);
    assert_eq!(session.state().selection(), Some(0));
    assert_eq!(session.view_state().grid_columns, 0);
    session.key(KeyInput::Escape);
    session.enter_command("Search Emoji & Symbols");
    assert!(handles_key(session.state(), &KeyInput::Left));
}

#[test]
fn keys_other_than_the_query_text_do_nothing_while_hidden() {
    let mut session = Session::with_catalog();
    session.query("stoc");
    assert!(session.key(KeyInput::Enter).is_empty());
    assert!(session.key(KeyInput::Escape).is_empty());
    session.key(KeyInput::Down);
    assert_eq!(session.state().selection(), Some(0));
    assert_eq!(session.state().query(), "stoc");
}

#[test]
fn the_paste_title_names_the_frontmost_application() {
    let mut session = Session::with_catalog();
    session.show();
    session.enter_command("Search Emoji & Symbols");
    assert_eq!(
        session.view_state().primary_action_title.as_deref(),
        Some("Paste Emoji")
    );
    session.send(LauncherEvent::FrontmostApplicationChanged(Some(
        "Notes".to_owned(),
    )));
    assert_eq!(
        session.view_state().primary_action_title.as_deref(),
        Some("Paste to Notes")
    );
    session.send(LauncherEvent::FrontmostApplicationChanged(Some(
        "  ".to_owned(),
    )));
    assert_eq!(
        session.view_state().primary_action_title.as_deref(),
        Some("Paste Emoji")
    );
    session.query("zzzzqqqq");
    let projected = session.view_state();
    assert_eq!(projected.primary_action_title, None);
    assert_eq!(projected.action_bar.primary, None);
    assert_eq!(projected.action_bar.actions, None);
    assert_eq!(projected.section_header, None);
}

#[test]
fn the_clipboard_view_projects_rows_headers_and_information() {
    let mut session = Session::with_catalog();
    session.send(LauncherEvent::ClipboardHistoryUpdated(sample_history()));
    session.show();
    session.enter_command("Clipboard History");
    let projected = session.view_state();
    assert_eq!(
        session.row_titles(),
        ["hello brave world", "Untitled", "Image (4x4)"]
    );
    assert_eq!(projected.rows[0].accessory, "Text");
    assert_eq!(projected.rows[0].icon, IconKey::ClipboardText);
    assert_eq!(projected.rows[1].icon, IconKey::ClipboardMarkup);
    assert_eq!(
        projected.rows[2].icon.key(),
        "clipboard_image:0000000000000003.png"
    );
    assert_eq!(projected.section_header.expect("a header").title, "Today");
    assert_eq!(
        projected.primary_action_title.as_deref(),
        Some("Copy to Clipboard")
    );
    let detail = projected.clipboard_detail.expect("a detail");
    assert_eq!(detail.preview_text, "hello brave world");
    assert_eq!(detail.image, IconKey::None);
    assert_eq!(detail.information_title, "Information");
    let labels: Vec<&str> = detail
        .information
        .iter()
        .map(|row| row.label.as_str())
        .collect();
    assert_eq!(
        labels,
        [
            "Source",
            "Type",
            "Characters",
            "Words",
            "Times copied",
            "Last copied"
        ]
    );
    let values: Vec<&str> = detail
        .information
        .iter()
        .map(|row| row.value.as_str())
        .collect();
    assert_eq!(values[..5], ["Notes", "Text", "17", "3", "1"]);
    assert_eq!(values[5], "Today at 7:59:00 AM");
    session.key(KeyInput::Down);
    let detail = session.view_state().clipboard_detail.expect("a detail");
    assert_eq!(detail.information.len(), 3);
    assert_eq!(detail.information[1].label, "Times copied");
    assert_eq!(detail.information[2].value, "Yesterday at 8:00:00 AM");
    assert_eq!(detail.image, IconKey::ClipboardMarkup);
    assert_eq!(detail.preview_text, "");
    session.key(KeyInput::Down);
    let detail = session.view_state().clipboard_detail.expect("a detail");
    assert_eq!(detail.image.key(), "clipboard_image:0000000000000003.png");
    assert_eq!(detail.information[1].value, "Image");
    assert_eq!(detail.information[2].label, "Dimensions");
    assert_eq!(detail.information[2].value, "4\u{00D7}4");
    assert_eq!(
        detail.information[4].value,
        "January 12, 2027 at 8:00:00 AM"
    );
}

#[test]
fn the_clipboard_view_follows_history_updates_and_the_filter() {
    let mut session = Session::with_catalog();
    session.show();
    session.enter_command("Clipboard History");
    assert!(session.view_state().rows.is_empty());
    assert_eq!(session.view_state().clipboard_detail, None);
    session.send(LauncherEvent::ClipboardHistoryUpdated(sample_history()));
    assert_eq!(session.view_state().rows.len(), 3);
    session.query("bold");
    assert_eq!(session.row_titles(), ["Untitled"]);
    let mut history = sample_history();
    history.record(entry(4, ContentKind::Text, WALL_SECONDS, "bold claim"));
    session.send(LauncherEvent::ClipboardHistoryUpdated(history));
    assert_eq!(session.row_titles(), ["bold claim", "Untitled"]);
    assert_eq!(session.state().selection(), Some(0));
}

#[test]
fn a_catalog_update_drops_invalid_and_repeated_titles_and_keeps_the_commands() {
    let mut session = Session::new();
    let mut records = applications();
    records.push(ApplicationRecord {
        title: "safari".to_owned(),
        path: "/Other/Safari.app".to_owned(),
    });
    records.push(ApplicationRecord {
        title: "Relative".to_owned(),
        path: "Relative.app".to_owned(),
    });
    session.send(LauncherEvent::CatalogUpdated(records));
    let titles: Vec<&str> = session
        .state()
        .catalog_items()
        .iter()
        .map(|item| item.title.as_str())
        .collect();
    assert_eq!(
        titles,
        [
            "Safari",
            "Stocks",
            "System Settings",
            "Notes",
            "Calendar",
            "Clipboard History",
            "Search Emoji & Symbols"
        ]
    );
}

#[test]
fn the_favorites_follow_their_order_and_skip_unknown_titles() {
    let mut session = Session::with_catalog();
    session.send(LauncherEvent::FavoritesUpdated(vec![
        "notes".to_owned(),
        "Missing".to_owned(),
        " Safari ".to_owned(),
    ]));
    assert_eq!(
        session.row_titles(),
        [
            "Notes",
            "Safari",
            "Clipboard History",
            "Search Emoji & Symbols"
        ]
    );
    let titles: Vec<String> = session
        .view_state()
        .sections
        .iter()
        .map(|section| section.header.title.clone())
        .collect();
    assert_eq!(titles, ["Suggestions", "Commands"]);
    assert!(
        session
            .state()
            .root_rows()
            .iter()
            .all(|row| matches!(row, RootRow::Entry(_)))
    );
}

#[test]
fn a_currency_query_falls_through_to_the_search() {
    let mut session = Session::with_catalog();
    session.show();
    session.query("100 usd in eur");
    assert!(
        session
            .view_state()
            .rows
            .iter()
            .all(|row| row.calculation.is_none())
    );
    assert_ne!(
        session
            .view_state()
            .section_header
            .map(|header| header.title)
            .as_deref(),
        Some("Calculator")
    );
}

#[test]
fn the_usage_table_reorders_the_ranking() {
    let mut session = Session::with_catalog();
    session.query("s");
    let before = session.row_titles();
    let mut usage = UsageTable::new();
    for offset in 0..5 {
        usage.record_launch("/System/Applications/Stocks.app", WALL_SECONDS - offset);
    }
    session.send(LauncherEvent::UsageUpdated(usage));
    let after = session.row_titles();
    assert_eq!(after[0], "Stocks");
    assert_ne!(before, after);
}

#[test]
fn the_action_bar_shows_the_command_and_the_actions_pills() {
    let mut session = Session::with_catalog();
    session.show();
    let bar = session.view_state().action_bar;
    assert_eq!(bar.command, None);
    let primary = bar.primary.expect("a primary pill");
    assert_eq!(primary.title, "Open Command");
    assert_eq!(primary.key_caps, ["\u{21B5}"]);
    let actions = bar.actions.expect("an actions pill");
    assert_eq!(actions.title, "Actions");
    assert_eq!(actions.key_caps, ["\u{2318}", "K"]);
    session.enter_command("Search Emoji & Symbols");
    let bar = session.view_state().action_bar;
    assert_eq!(
        bar.command.expect("a command").title,
        "Search Emoji & Symbols"
    );
}

#[test]
fn the_emoji_section_counts_its_results_and_names_the_glyphs() {
    let mut session = Session::with_catalog();
    session.show();
    session.enter_command("Search Emoji & Symbols");
    session.query("grinning face");
    let projected = session.view_state();
    let header = projected.section_header.expect("a header");
    assert_eq!(header.title, "Results");
    assert_eq!(header.count, Some(projected.rows.len()));
    assert_eq!(header.text(), format!("Results  {}", projected.rows.len()));
    assert_eq!(projected.rows[0].kind, RowKind::Emoji);
    assert_eq!(projected.rows[0].title, "\u{1F600}");
    assert_eq!(projected.rows[0].subtitle, "Grinning Face");
}

#[test]
fn a_hide_of_a_hidden_panel_emits_nothing() {
    let mut session = Session::new();
    assert!(session.send(LauncherEvent::ResignKey(HIDDEN)).is_empty());
    assert!(session.key(KeyInput::Escape).is_empty());
    assert!(session.state().hidden_at_uptime().is_none());
}

#[test]
fn the_query_is_one_bounded_line() {
    let mut session = Session::with_catalog();
    session.query("saf\nari");
    assert_eq!(session.state().query(), "saf ari");
    let long = "\u{00E9}".repeat(QUERY_LENGTH_MAX);
    session.query(&long);
    assert!(session.state().query().len() <= QUERY_LENGTH_MAX);
    assert!(
        session
            .state()
            .query()
            .chars()
            .all(|character| character == '\u{00E9}')
    );
}

#[test]
fn the_reasons_after_an_action_name_the_action() {
    let mut session = Session::with_catalog();
    session.show();
    session.query("2^10");
    let reasons = hide_reasons(&session.key(KeyInput::Enter));
    assert_eq!(reasons, [HideReason::CopyAnswer]);
    assert!(reasons.iter().all(|reason| reason.follows_action()));
    assert_eq!(HideReason::CopyAnswer.name(), "copy_answer");
    assert!(!HideReason::Escape.follows_action());
    assert!(!HideReason::ResignKey.follows_action());
}

#[test]
fn a_press_selects_a_row_and_a_press_on_the_selected_row_activates_it() {
    assert_eq!(row_press_event(Some(0), 2, 1), LauncherEvent::SelectRow(2));
    assert_eq!(
        row_press_event(Some(2), 2, 1),
        LauncherEvent::ActivateRow(2)
    );
    assert_eq!(
        row_press_event(Some(0), 2, 2),
        LauncherEvent::ActivateRow(2)
    );
    assert_eq!(row_press_event(None, 0, 1), LauncherEvent::SelectRow(0));
    let mut session = Session::with_catalog();
    session.show();
    session.query("s");
    assert!(session.view_state().rows.len() >= 3);
    assert!(session.send(LauncherEvent::SelectRow(2)).is_empty());
    assert_eq!(session.state().selection(), Some(2));
    assert!(session.state().panel_visible());
    let path = match &session.view_state().rows[2].icon {
        IconKey::Application { path } => path.clone(),
        other => panic!("the third row is an application: {other:?}"),
    };
    let effects = session.send(LauncherEvent::ActivateRow(2));
    assert!(effects.contains(&LauncherEffect::OpenApplication { path }));
    assert_eq!(hide_reasons(&effects), [HideReason::OpenApplication]);
    assert!(!session.state().panel_visible());
}

#[test]
fn a_press_selects_and_activates_an_emoji_cell_by_index() {
    let mut session = Session::with_catalog();
    session.show();
    session.enter_command("Search Emoji & Symbols");
    assert!(session.view_state().rows.len() > 20);
    session.send(LauncherEvent::SelectRow(17));
    assert_eq!(session.state().selection(), Some(17));
    session.key(KeyInput::Down);
    assert_eq!(session.state().selection(), Some(25));
    let glyph = session.view_state().rows[3].title.clone();
    let effects = session.send(LauncherEvent::ActivateRow(3));
    assert!(
        effects.contains(&LauncherEffect::WritePasteboard(PasteboardContent::Text(
            glyph
        )))
    );
    assert_eq!(effects.last(), Some(&LauncherEffect::PostPaste));
}

#[test]
fn a_press_on_a_missing_row_or_a_hidden_panel_does_nothing() {
    let mut session = Session::with_catalog();
    session.query("s");
    assert!(session.send(LauncherEvent::ActivateRow(1)).is_empty());
    assert!(session.send(LauncherEvent::SelectRow(1)).is_empty());
    assert_eq!(session.state().selection(), Some(0));
    session.show();
    let count = session.view_state().rows.len();
    assert!(session.send(LauncherEvent::SelectRow(count)).is_empty());
    assert!(session.send(LauncherEvent::ActivateRow(count)).is_empty());
    assert_eq!(session.state().selection(), Some(0));
    assert!(session.state().panel_visible());
}

#[test]
fn a_press_on_a_command_row_opens_its_view() {
    let mut session = Session::with_catalog();
    session.show();
    session.query("clip");
    assert_eq!(
        session.row_titles().first().map(String::as_str),
        Some("Clipboard History")
    );
    let effects = session.send(LauncherEvent::ActivateRow(0));
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, LauncherEffect::HidePanel(_)))
    );
    assert_eq!(session.state().view(), LauncherView::ClipboardHistory);
}

fn applications_with_stickies() -> Vec<ApplicationRecord> {
    let mut records = applications();
    records.push(ApplicationRecord {
        title: "Stickies".to_owned(),
        path: "/System/Applications/Stickies.app".to_owned(),
    });
    records
}

#[test]
fn a_catalog_that_arrives_while_the_panel_is_visible_waits_for_the_hide() {
    let mut session = Session::with_catalog();
    session.show();
    session.query("s");
    session.send(LauncherEvent::SelectRow(2));
    let titles_before = session.row_titles();
    session.send(LauncherEvent::CatalogUpdated(applications_with_stickies()));
    assert!(session.state().catalog_update_pending());
    assert!(data_summary(session.state()).catalog_update_pending);
    assert_eq!(session.state().selection(), Some(2));
    assert_eq!(session.row_titles(), titles_before);
    session.send(LauncherEvent::ClockTick);
    assert_eq!(session.state().selection(), Some(2));
    session.send(LauncherEvent::Hotkey(VISIBLE_KEY));
    assert!(!session.state().catalog_update_pending());
    assert!(session.row_titles().iter().any(|title| title == "Stickies"));
    session.advance(121.0);
    assert_eq!(
        session.show(),
        [LauncherEffect::ShowPanel, LauncherEffect::ScanApplications]
    );
}

#[test]
fn a_waiting_catalog_applies_at_the_next_query_change() {
    let mut session = Session::with_catalog();
    session.show();
    session.query("stick");
    assert!(session.row_titles().iter().all(|title| title != "Stickies"));
    session.send(LauncherEvent::CatalogUpdated(applications_with_stickies()));
    assert!(session.state().catalog_update_pending());
    assert!(session.row_titles().iter().all(|title| title != "Stickies"));
    session.query("stic");
    assert!(!session.state().catalog_update_pending());
    assert_eq!(
        session.row_titles().first().map(String::as_str),
        Some("Stickies")
    );
    assert_eq!(session.state().selection(), Some(0));
}

#[test]
fn the_data_summary_counts_the_loaded_tables() {
    let mut session = Session::with_catalog();
    let summary = data_summary(session.state());
    assert_eq!(summary.application_count, 5);
    assert_eq!(summary.catalog_item_count, 7);
    assert!(!summary.catalog_update_pending);
    session.send(LauncherEvent::ClipboardHistoryUpdated(sample_history()));
    let summary = data_summary(session.state());
    assert_eq!(
        summary.clipboard_entry_count,
        sample_history().entries().len()
    );
}

#[test]
fn escape_in_the_clipboard_history_clears_the_filter_then_returns_then_hides() {
    let mut session = Session::with_catalog();
    session.send(LauncherEvent::ClipboardHistoryUpdated(sample_history()));
    session.show();
    session.enter_command("Clipboard History");
    let entry_count = session.view_state().rows.len();
    session.query("brave");
    assert!(session.view_state().rows.len() < entry_count);
    assert!(session.key(KeyInput::Escape).is_empty());
    assert_eq!(session.state().view(), LauncherView::ClipboardHistory);
    assert_eq!(
        session.view_state().placeholder,
        "Type to filter entries..."
    );
    assert_eq!(session.view_state().rows.len(), entry_count);
    assert!(session.key(KeyInput::Escape).is_empty());
    assert_eq!(session.state().view(), LauncherView::Root);
    assert_eq!(session.state().query(), "Clipboard History");
    assert!(session.state().panel_visible());
    assert!(session.key(KeyInput::Escape).is_empty());
    assert_eq!(session.state().query(), "");
    let effects = session.key(KeyInput::Escape);
    assert_eq!(effects, [LauncherEffect::HidePanel(HideReason::Escape)]);
}

#[test]
fn an_image_title_uses_a_lowercase_x_between_the_dimensions() {
    assert_eq!(image_preview_title(240, 160), "Image (240x160)");
    let mut history = History::new(10);
    history.record(entry(
        9,
        ContentKind::Png,
        WALL_SECONDS,
        "Image (240\u{00D7}160)",
    ));
    let mut session = Session::with_catalog();
    session.send(LauncherEvent::ClipboardHistoryUpdated(history));
    session.show();
    session.enter_command("Clipboard History");
    assert_eq!(session.row_titles(), ["Image (240x160)"]);
}

fn section_titles(projected: &ViewState) -> Vec<String> {
    projected
        .sections
        .iter()
        .map(|section| section.header.title.clone())
        .collect()
}

#[test]
fn the_root_suggests_recent_items_and_then_lists_the_commands() {
    let mut usage = UsageTable::new();
    assert!(usage.record_launch("/System/Applications/Stocks.app", WALL_SECONDS - 100));
    assert!(usage.record_launch("/Applications/Safari.app", WALL_SECONDS - 10));
    assert!(usage.record_launch("emoji:\u{1F600}", WALL_SECONDS));
    let mut configuration = LauncherConfiguration::standard();
    configuration.favorite_titles = vec!["Notes".to_owned()];
    configuration.usage = usage;
    let mut session = Session::with_configuration(configuration);
    session.send(LauncherEvent::CatalogUpdated(applications()));
    assert_eq!(
        session.row_titles(),
        [
            "Notes",
            "Safari",
            "Stocks",
            "Clipboard History",
            "Search Emoji & Symbols"
        ]
    );
    let projected = session.view_state();
    assert_eq!(section_titles(&projected), ["Suggestions", "Commands"]);
    assert_eq!(projected.sections[1].first_row, 3);
    assert_eq!(projected.sections[1].row_count, 2);
    session.show();
    session.enter_command("Clipboard History");
    session.key(KeyInput::Escape);
    session.query("");
    assert_eq!(session.row_titles()[1], "Clipboard History");
    assert_eq!(session.row_titles().len(), 5);
}

#[test]
fn the_emoji_picker_lists_frequent_glyphs_and_then_the_categories() {
    let mut usage = UsageTable::new();
    assert!(usage.record_launch("emoji:\u{2764}\u{FE0F}", WALL_SECONDS - 60));
    assert!(usage.record_launch("emoji:\u{2764}\u{FE0F}", WALL_SECONDS - 30));
    assert!(usage.record_launch("emoji:\u{1F680}", WALL_SECONDS - 30));
    let mut configuration = LauncherConfiguration::standard();
    configuration.usage = usage;
    let mut session = Session::with_configuration(configuration);
    session.send(LauncherEvent::CatalogUpdated(applications()));
    session.show();
    session.enter_command("Search Emoji & Symbols");
    let titles = session.row_titles();
    assert_eq!(titles[..3], ["\u{2764}\u{FE0F}", "\u{1F680}", "\u{1F600}"]);
    let projected = session.view_state();
    assert_eq!(
        section_titles(&projected)[..3],
        ["Frequently Used", "Smileys & People", "Animals & Nature"]
    );
    assert_eq!(projected.sections[0].header.text(), "Frequently Used  2");
    assert_eq!(projected.sections[1].first_row, 2);
    session.key(KeyInput::Right);
    assert_eq!(session.state().selection(), Some(1));
    session.key(KeyInput::Down);
    assert_eq!(session.state().selection(), Some(3));
    session.key(KeyInput::Up);
    assert_eq!(session.state().selection(), Some(1));
    session.key(KeyInput::Up);
    assert_eq!(session.state().selection(), Some(1));
}

#[test]
fn an_emoji_search_shows_two_hundred_results_and_a_lower_bound() {
    let mut session = Session::with_catalog();
    session.show();
    session.enter_command("Search Emoji & Symbols");
    session.query("s");
    let projected = session.view_state();
    assert_eq!(projected.rows.len(), 200);
    let header = projected.section_header.expect("a header");
    assert_eq!(header.text(), "Results  200+");
    session.query("heart");
    let projected = session.view_state();
    assert_eq!(projected.rows[0].title, "\u{2764}\u{FE0F}");
    assert!(
        !projected
            .section_header
            .expect("a header")
            .count_is_lower_bound
    );
}

#[test]
fn escape_from_a_sub_view_restores_the_root_query_selected() {
    let mut session = Session::with_catalog();
    session.show();
    session.enter_command("Clipboard History");
    assert_eq!(session.state().query(), "");
    session.key(KeyInput::Escape);
    let projected = session.view_state();
    assert_eq!(projected.view, LauncherView::Root);
    assert_eq!(projected.query, "Clipboard History");
    assert!(projected.query_selected);
    assert_eq!(projected.rows[0].title, "Clipboard History");
    session.query("Clipboard Historyx");
    assert!(!session.view_state().query_selected);
}

#[test]
fn a_trailing_operator_keeps_the_calculator_card() {
    let mut session = Session::with_catalog();
    session.show();
    session.query("12*");
    let card = session.view_state().rows[0]
        .calculation
        .clone()
        .expect("a card");
    assert_eq!(card.answer_text, "12");
    assert_eq!(card.operation_label, "Expression");
    assert_eq!(
        session.view_state().primary_action_title.as_deref(),
        Some("Copy Answer")
    );
}

#[test]
fn a_reopened_panel_selects_the_retained_query_so_typing_replaces_it() {
    let mut session = Session::with_catalog();
    session.show();
    session.query("saf");
    assert!(!session.view_state().query_selected);
    session.send(LauncherEvent::Hotkey(VISIBLE_KEY));
    session.advance(1.0);
    session.show();
    assert_eq!(session.state().query(), "saf");
    assert!(session.view_state().query_selected);
    session.query("c");
    assert!(!session.view_state().query_selected);
    session.send(LauncherEvent::Hotkey(VISIBLE_KEY));
    session.advance(91.0);
    session.show();
    assert_eq!(session.state().query(), "");
    assert!(!session.view_state().query_selected);
}

fn system_usage_record(path: &str, days_ago: i64, use_count: u32) -> SystemUsageRecord {
    SystemUsageRecord {
        identifier: path.to_owned(),
        last_used_seconds: WALL_SECONDS - days_ago * 86_400,
        use_count: Some(use_count),
    }
}

#[test]
fn the_system_last_used_dates_rank_applications_without_own_usage() {
    let mut session = Session::with_catalog();
    session.query("s");
    assert_eq!(session.row_titles()[0], "Search Emoji & Symbols");
    session.send(LauncherEvent::SystemUsageUpdated(vec![
        system_usage_record("/System/Applications/Stocks.app", 1, 200),
        system_usage_record("/Applications/Safari.app", 40, 3),
    ]));
    assert_eq!(session.row_titles()[..2], ["Stocks", "Safari"]);
    let mut usage = UsageTable::new();
    usage.record_launch("/Applications/Safari.app", WALL_SECONDS);
    session.send(LauncherEvent::UsageUpdated(usage));
    assert_eq!(session.row_titles()[..2], ["Safari", "Stocks"]);
}

#[test]
fn a_fresh_install_suggests_the_most_recently_used_applications() {
    let mut session = Session::with_catalog();
    session.send(LauncherEvent::SystemUsageUpdated(vec![
        system_usage_record("/System/Applications/Notes.app", 9, 4),
        system_usage_record("/System/Applications/Stocks.app", 1, 200),
        system_usage_record("/Applications/Missing.app", 0, 9),
        system_usage_record("/System/Applications/Calendar.app", 3, 20),
    ]));
    session.query("");
    let projected = session.view_state();
    let titles = session.row_titles();
    assert_eq!(titles[..3], ["Stocks", "Calendar", "Notes"]);
    assert_eq!(
        projected.section_header.expect("a header").title,
        "Suggestions"
    );
}
