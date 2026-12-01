use launcher_core::action_panel::ActionShortcut;
use launcher_core::clipboard::{ContentKind, History, HistoryEntry};
use launcher_core::event_encoding::{
    decode_event, encode_activate_action, encode_favorites_editable, encode_key,
    encode_running_applications,
};
use launcher_core::launcher_catalog::{ApplicationRecord, favorite_titles};
use launcher_core::launcher_navigation::{LauncherView, PanelStatus};
use launcher_core::launcher_reducer::{apply, handles_key};
use launcher_core::launcher_state::{
    Environment, HideReason, KeyInput, LauncherConfiguration, LauncherEffect, LauncherEvent,
    LauncherState, PasteboardContent,
};
use launcher_core::view_state::{ActionPanelView, ViewState, view_state};

const WALL_SECONDS: i64 = 1_800_000_000;
const SAFARI: &str = "/Applications/Safari.app";
const HIDDEN: PanelStatus = PanelStatus {
    visible: false,
    key: false,
};
const VISIBLE_KEY: PanelStatus = PanelStatus {
    visible: true,
    key: true,
};

struct Session {
    state: Option<LauncherState>,
    environment: Environment,
}

impl Session {
    fn new() -> Session {
        let mut session = Session {
            state: Some(LauncherState::new(LauncherConfiguration::standard())),
            environment: Environment {
                wall_seconds: WALL_SECONDS,
                uptime_seconds: 1000.0,
                utc_offset_seconds: 0,
            },
        };
        session.send(LauncherEvent::CatalogUpdated(applications()));
        session.send(LauncherEvent::Hotkey(HIDDEN));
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

    fn query(&mut self, text: &str) {
        let effects = self.key(KeyInput::QueryText(text.to_owned()));
        assert!(effects.is_empty(), "a query has no effect");
    }

    fn state(&self) -> &LauncherState {
        self.state.as_ref().expect("the session holds a state")
    }

    fn view_state(&self) -> ViewState {
        view_state(self.state(), &self.environment)
    }

    fn panel(&self) -> ActionPanelView {
        self.view_state()
            .action_panel
            .expect("the action panel is open")
    }

    fn action_titles(&self) -> Vec<String> {
        self.panel().rows.into_iter().map(|row| row.title).collect()
    }

    fn row_titles(&self) -> Vec<String> {
        self.view_state()
            .rows
            .into_iter()
            .map(|row| row.title)
            .collect()
    }

    fn enter_clipboard_history(&mut self) {
        self.send(LauncherEvent::ClipboardHistoryUpdated(sample_history()));
        self.query("Clipboard History");
        self.key(KeyInput::Enter);
        assert_eq!(self.view_state().view, LauncherView::ClipboardHistory);
    }

    fn enter_emoji_picker(&mut self) {
        self.query("Search Emoji");
        self.key(KeyInput::Enter);
        assert_eq!(self.view_state().view, LauncherView::EmojiPicker);
    }
}

fn applications() -> Vec<ApplicationRecord> {
    [
        ("Safari", SAFARI),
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

fn sample_history() -> History {
    let mut history = History::new(500);
    for (digest, preview) in [(3, "third item"), (2, "second item"), (1, "first item")] {
        history.record(HistoryEntry {
            digest,
            kind: ContentKind::Text,
            captured_seconds: WALL_SECONDS - 60,
            source: "Notes".to_owned(),
            preview: preview.to_owned(),
            byte_count: 0,
            copy_count: 1,
            first_captured_seconds: 0,
        });
    }
    history
}

fn caps(glyphs: &[&str]) -> Vec<String> {
    glyphs.iter().map(|glyph| (*glyph).to_owned()).collect()
}

#[test]
fn command_k_lists_the_application_actions_with_their_shortcuts() {
    let mut session = Session::new();
    session.query("safari");
    assert!(session.view_state().action_panel.is_none());
    assert!(session.key(KeyInput::CommandK).is_empty());
    let panel = session.panel();
    assert_eq!(panel.placeholder, "Search for actions...");
    assert_eq!(panel.query, "");
    assert_eq!(panel.selection, Some(0));
    assert_eq!(panel.title, None);
    let rows: Vec<(String, Vec<String>)> = panel
        .rows
        .into_iter()
        .map(|row| (row.title, row.key_caps))
        .collect();
    assert_eq!(
        rows,
        [
            ("Open Application".to_owned(), caps(&["\u{21B5}"])),
            ("Show in Finder".to_owned(), caps(&["\u{2318}", "\u{21B5}"])),
            ("Show Info in Finder".to_owned(), caps(&["\u{2318}", "I"])),
            (
                "Show Package Contents".to_owned(),
                caps(&["\u{2325}", "\u{2318}", "I"])
            ),
            ("Copy Path".to_owned(), caps(&["\u{21E7}", "\u{2318}", "C"])),
            (
                "Add to Favorites".to_owned(),
                caps(&["\u{21E7}", "\u{2318}", "F"])
            ),
            ("Set Hotkey\u{2026}".to_owned(), Vec::new()),
        ]
    );
    assert_eq!(session.view_state().query, "safari");
}

#[test]
fn a_running_application_row_is_marked_running() {
    let mut session = Session::new();
    session.query("safari");
    assert!(!session.view_state().rows[0].running);
    session.send(LauncherEvent::RunningApplicationsUpdated(vec![
        SAFARI.to_owned(),
    ]));
    let rows = session.view_state().rows;
    assert_eq!(rows[0].title, "Safari");
    assert!(rows[0].running);
    assert!(rows.iter().skip(1).all(|row| !row.running));
}

#[test]
fn a_running_application_offers_quit_and_the_quit_keeps_the_launcher_open() {
    let mut session = Session::new();
    session.send(LauncherEvent::RunningApplicationsUpdated(vec![
        SAFARI.to_owned(),
        "relative/path.app".to_owned(),
    ]));
    session.query("safari");
    session.key(KeyInput::CommandK);
    let panel = session.panel();
    let quit = panel.rows.last().expect("the quit action is last");
    assert_eq!(quit.title, "Quit Application");
    assert_eq!(quit.key_caps, caps(&["\u{2325}", "\u{2318}", "Q"]));
    assert!(quit.destructive);
    for _ in 0..7 {
        session.key(KeyInput::Down);
    }
    let effects = session.key(KeyInput::Enter);
    assert_eq!(
        effects,
        [LauncherEffect::QuitApplication {
            path: SAFARI.to_owned()
        }]
    );
    assert!(session.state().panel_visible());
    assert!(session.view_state().action_panel.is_none());
    session.key(KeyInput::CommandK);
    assert!(
        !session
            .action_titles()
            .contains(&"Quit Application".to_owned())
    );
}

#[test]
fn the_quit_shortcut_runs_without_the_panel_only_for_a_running_application() {
    let mut session = Session::new();
    session.query("safari");
    let quit = KeyInput::Shortcut(ActionShortcut::CommandOptionQ);
    assert!(session.key(quit.clone()).is_empty());
    session.send(LauncherEvent::RunningApplicationsUpdated(vec![
        SAFARI.to_owned(),
    ]));
    assert_eq!(
        session.key(quit),
        [LauncherEffect::QuitApplication {
            path: SAFARI.to_owned()
        }]
    );
}

#[test]
fn command_return_shows_the_application_in_finder_without_the_panel() {
    let mut session = Session::new();
    session.query("safari");
    let effects = session.key(KeyInput::Shortcut(ActionShortcut::CommandReturn));
    assert_eq!(
        effects,
        [
            LauncherEffect::RevealInFinder {
                path: SAFARI.to_owned()
            },
            LauncherEffect::HidePanel(HideReason::ShowInFinder),
        ]
    );
    assert!(!session.state().panel_visible());
    assert_eq!(session.state().query(), "");
    assert_eq!(session.state().view(), LauncherView::Root);
}

#[test]
fn copy_path_writes_the_path_and_hides() {
    let mut session = Session::new();
    session.query("safari");
    session.key(KeyInput::CommandK);
    session.key(KeyInput::ActionQueryText("path".to_owned()));
    assert_eq!(session.action_titles(), ["Copy Path"]);
    let effects = session.key(KeyInput::Enter);
    assert_eq!(
        effects,
        [
            LauncherEffect::WritePasteboard(PasteboardContent::Text(SAFARI.to_owned())),
            LauncherEffect::HidePanel(HideReason::CopyPath),
        ]
    );
    assert!(HideReason::CopyPath.follows_action());
}

#[test]
fn add_to_favorites_persists_the_list_and_the_root_shows_the_application() {
    let mut session = Session::new();
    session.query("safari");
    let effects = session.key(KeyInput::Shortcut(ActionShortcut::CommandShiftF));
    let text = "Safari\n";
    assert_eq!(
        effects,
        [LauncherEffect::PersistFavorites {
            text: text.to_owned()
        }]
    );
    assert_eq!(
        favorite_titles(Some(text)),
        session.state().favorite_titles()
    );
    assert!(session.state().panel_visible());
    session.query("");
    assert_eq!(
        session.row_titles(),
        ["Safari", "Clipboard History", "Search Emoji & Symbols"]
    );
    session.key(KeyInput::CommandK);
    assert!(
        session
            .action_titles()
            .contains(&"Remove from Favorites".to_owned())
    );
}

#[test]
fn remove_from_favorites_drops_the_row_from_the_root() {
    let mut session = Session::new();
    session.send(LauncherEvent::FavoritesUpdated(vec![
        "Safari".to_owned(),
        "Notes".to_owned(),
    ]));
    assert_eq!(
        session.row_titles(),
        [
            "Safari",
            "Notes",
            "Clipboard History",
            "Search Emoji & Symbols"
        ]
    );
    session.key(KeyInput::CommandK);
    session.key(KeyInput::ActionQueryText("remove".to_owned()));
    let effects = session.key(KeyInput::Enter);
    assert_eq!(
        effects,
        [LauncherEffect::PersistFavorites {
            text: "Notes\n".to_owned()
        }]
    );
    assert_eq!(
        session.row_titles(),
        ["Notes", "Clipboard History", "Search Emoji & Symbols"]
    );
    assert_eq!(session.view_state().selection, Some(0));
}

#[test]
fn settings_favorites_remove_the_favorite_actions_and_a_full_list_offers_no_add() {
    let mut session = Session::new();
    session.send(LauncherEvent::FavoritesEditableChanged(false));
    session.query("safari");
    session.key(KeyInput::CommandK);
    assert_eq!(
        session.action_titles(),
        [
            "Open Application",
            "Show in Finder",
            "Show Info in Finder",
            "Show Package Contents",
            "Copy Path",
            "Set Hotkey\u{2026}"
        ]
    );
    assert!(
        session
            .key(KeyInput::Shortcut(ActionShortcut::CommandShiftF))
            .is_empty()
    );
    session.send(LauncherEvent::FavoritesEditableChanged(true));
    let six: Vec<String> = ["A", "B", "C", "D", "E", "F"]
        .iter()
        .map(|title| (*title).to_owned())
        .collect();
    session.send(LauncherEvent::FavoritesUpdated(six));
    session.query("safari");
    session.key(KeyInput::CommandK);
    assert!(
        !session
            .action_titles()
            .contains(&"Add to Favorites".to_owned())
    );
}

#[test]
fn a_command_row_offers_open_and_enter_runs_it() {
    let mut session = Session::new();
    session.key(KeyInput::CommandK);
    let panel = session.panel();
    assert_eq!(panel.rows.len(), 2);
    assert_eq!(panel.rows[0].title, "Open Command");
    assert_eq!(panel.rows[1].title, "Set Hotkey\u{2026}");
    assert_eq!(panel.rows[0].key_caps, caps(&["\u{21B5}"]));
    let effects = session.key(KeyInput::Enter);
    assert_eq!(
        effects.first(),
        Some(&LauncherEffect::RecordLaunch {
            identifier: "command:clipboard_history".to_owned(),
            now_seconds: WALL_SECONDS,
        })
    );
    assert_eq!(session.state().view(), LauncherView::ClipboardHistory);
    assert!(session.view_state().action_panel.is_none());
}

#[test]
fn a_clipboard_entry_offers_copy_paste_and_deletion() {
    let mut session = Session::new();
    session.enter_clipboard_history();
    session.send(LauncherEvent::FrontmostApplicationChanged(Some(
        "TextEdit".to_owned(),
    )));
    session.key(KeyInput::CommandK);
    let rows: Vec<(String, Vec<String>, bool)> = session
        .panel()
        .rows
        .into_iter()
        .map(|row| (row.title, row.key_caps, row.destructive))
        .collect();
    assert_eq!(
        rows,
        [
            ("Copy to Clipboard".to_owned(), caps(&["\u{21B5}"]), false),
            (
                "Paste to TextEdit".to_owned(),
                caps(&["\u{2318}", "\u{21B5}"]),
                false
            ),
            ("Delete Entry".to_owned(), caps(&["\u{2303}", "X"]), true),
            (
                "Delete All Entries".to_owned(),
                caps(&["\u{2303}", "\u{21E7}", "X"]),
                true
            ),
        ]
    );
}

#[test]
fn paste_to_the_active_application_writes_hides_and_pastes() {
    let mut session = Session::new();
    session.enter_clipboard_history();
    session.key(KeyInput::CommandK);
    assert_eq!(session.action_titles()[1], "Paste to Active App");
    let entry = session.state().history().entries()[0].clone();
    let effects = session.key(KeyInput::Shortcut(ActionShortcut::CommandReturn));
    assert_eq!(
        effects,
        [
            LauncherEffect::WritePasteboard(PasteboardContent::ClipboardEntry(entry)),
            LauncherEffect::HidePanel(HideReason::PasteClipboard),
            LauncherEffect::PostPaste,
        ]
    );
}

#[test]
fn delete_entry_removes_the_selected_entry_and_keeps_the_position() {
    let mut session = Session::new();
    session.enter_clipboard_history();
    session.key(KeyInput::Down);
    assert_eq!(session.row_titles()[1], "second item");
    let effects = session.key(KeyInput::Shortcut(ActionShortcut::ControlX));
    let mut expected_history = sample_history();
    expected_history.remove(2);
    assert_eq!(
        effects,
        [
            LauncherEffect::DeleteClipboardPayloads(vec![2]),
            LauncherEffect::PersistClipboardHistory {
                text: expected_history.serialize()
            },
        ]
    );
    assert_eq!(session.row_titles(), ["first item", "third item"]);
    assert_eq!(session.view_state().selection, Some(1));
    assert!(session.state().panel_visible());
}

#[test]
fn delete_all_entries_asks_for_a_confirmation_in_the_panel() {
    let mut session = Session::new();
    session.enter_clipboard_history();
    session.key(KeyInput::CommandK);
    session.key(KeyInput::ActionQueryText("all".to_owned()));
    assert!(session.key(KeyInput::Enter).is_empty());
    let panel = session.panel();
    assert_eq!(
        panel.title.as_deref(),
        Some("Delete all clipboard entries?")
    );
    assert_eq!(panel.query, "");
    assert_eq!(session.action_titles(), ["Delete All Entries", "Cancel"]);
    assert!(panel.rows[0].destructive);
    assert_eq!(panel.rows[1].key_caps, caps(&["\u{238B}"]));
    session.key(KeyInput::Escape);
    assert_eq!(session.panel().title, None);
    assert_eq!(session.action_titles().len(), 4);
    assert_eq!(session.state().history().entries().len(), 3);
    session.key(KeyInput::Shortcut(ActionShortcut::ControlShiftX));
    assert_eq!(session.action_titles(), ["Delete All Entries", "Cancel"]);
    session.key(KeyInput::Down);
    assert!(session.key(KeyInput::Enter).is_empty());
    assert_eq!(session.panel().title, None);
    session.key(KeyInput::CommandK);
    session.key(KeyInput::Shortcut(ActionShortcut::ControlShiftX));
    let effects = session.key(KeyInput::Enter);
    assert_eq!(
        effects,
        [
            LauncherEffect::DeleteClipboardPayloads(vec![1, 2, 3]),
            LauncherEffect::PersistClipboardHistory {
                text: String::new()
            },
        ]
    );
    assert!(session.state().history().entries().is_empty());
    assert!(session.row_titles().is_empty());
    assert!(session.view_state().action_panel.is_none());
}

#[test]
fn an_emoji_offers_paste_and_copy() {
    let mut session = Session::new();
    session.enter_emoji_picker();
    session.send(LauncherEvent::FrontmostApplicationChanged(Some(
        "Notes".to_owned(),
    )));
    session.key(KeyInput::CommandK);
    assert_eq!(
        session.action_titles(),
        ["Paste to Notes", "Copy to Clipboard"]
    );
    assert!(!handles_key(session.state(), &KeyInput::Left));
    let glyph = session.view_state().rows[0].title.clone();
    session.key(KeyInput::Down);
    let effects = session.key(KeyInput::Enter);
    assert_eq!(
        effects[effects.len() - 2..],
        [
            LauncherEffect::WritePasteboard(PasteboardContent::Text(glyph)),
            LauncherEffect::HidePanel(HideReason::CopyEmoji),
        ]
    );
    assert!(matches!(
        effects.first(),
        Some(LauncherEffect::RecordLaunch { .. })
    ));
}

#[test]
fn a_calculation_offers_copy_paste_and_the_expression() {
    let mut session = Session::new();
    session.query("2+3");
    session.key(KeyInput::CommandK);
    assert_eq!(
        session.action_titles(),
        ["Copy Answer", "Paste Answer", "Copy Expression"]
    );
    let effects = session.key(KeyInput::Shortcut(ActionShortcut::CommandShiftC));
    assert_eq!(
        effects,
        [
            LauncherEffect::WritePasteboard(PasteboardContent::Text("2+3".to_owned())),
            LauncherEffect::HidePanel(HideReason::CopyExpression),
        ]
    );
    session.send(LauncherEvent::Hotkey(HIDDEN));
    session.query("2+3");
    let effects = session.key(KeyInput::Shortcut(ActionShortcut::CommandReturn));
    assert_eq!(
        effects,
        [
            LauncherEffect::WritePasteboard(PasteboardContent::Text("5".to_owned())),
            LauncherEffect::HidePanel(HideReason::PasteAnswer),
            LauncherEffect::PostPaste,
        ]
    );
    assert_eq!(session.state().query(), "");
}

#[test]
fn the_action_query_filters_by_every_word() {
    let mut session = Session::new();
    session.query("safari");
    session.key(KeyInput::CommandK);
    session.key(KeyInput::ActionQueryText("FIN".to_owned()));
    assert_eq!(
        session.action_titles(),
        ["Show in Finder", "Show Info in Finder"]
    );
    session.key(KeyInput::ActionQueryText("package".to_owned()));
    assert_eq!(session.action_titles(), ["Show Package Contents"]);
    session.key(KeyInput::ActionQueryText("copy pa".to_owned()));
    assert_eq!(session.action_titles(), ["Copy Path"]);
    session.key(KeyInput::ActionQueryText("zzz".to_owned()));
    let panel = session.panel();
    assert!(panel.rows.is_empty());
    assert_eq!(panel.selection, None);
    assert!(session.key(KeyInput::Enter).is_empty());
    assert!(session.state().panel_visible());
    session.key(KeyInput::ActionQueryText(String::new()));
    assert_eq!(session.action_titles().len(), 7);
}

#[test]
fn arrows_and_the_vim_keys_move_in_the_panel_not_in_the_list() {
    let mut session = Session::new();
    session.query("sa");
    let list_selection = session.view_state().selection;
    session.key(KeyInput::CommandK);
    session.key(KeyInput::ControlJ);
    session.key(KeyInput::Down);
    assert_eq!(session.panel().selection, Some(2));
    session.key(KeyInput::ControlK);
    assert_eq!(session.panel().selection, Some(1));
    session.key(KeyInput::Up);
    session.key(KeyInput::Up);
    assert_eq!(session.panel().selection, Some(0));
    for _ in 0..10 {
        session.key(KeyInput::Down);
    }
    assert_eq!(session.panel().selection, Some(6));
    assert_eq!(session.view_state().selection, list_selection);
}

#[test]
fn command_k_and_escape_close_the_panel_before_anything_else() {
    let mut session = Session::new();
    session.query("safari");
    session.key(KeyInput::CommandK);
    session.key(KeyInput::CommandK);
    assert!(session.view_state().action_panel.is_none());
    session.key(KeyInput::CommandK);
    assert!(session.key(KeyInput::Escape).is_empty());
    assert!(session.view_state().action_panel.is_none());
    assert_eq!(session.view_state().query, "safari");
    session.key(KeyInput::Escape);
    assert_eq!(session.view_state().query, "");
    assert!(session.state().panel_visible());
    assert_eq!(
        session.key(KeyInput::Escape),
        [LauncherEffect::HidePanel(HideReason::Escape)]
    );
}

#[test]
fn a_new_query_or_a_pressed_row_closes_the_panel() {
    let mut session = Session::new();
    session.query("s");
    session.key(KeyInput::CommandK);
    session.query("sa");
    assert!(session.view_state().action_panel.is_none());
    session.query("s");
    session.key(KeyInput::CommandK);
    session.send(LauncherEvent::SelectRow(1));
    assert!(session.view_state().action_panel.is_none());
    assert_eq!(session.view_state().selection, Some(1));
}

#[test]
fn a_pressed_action_row_runs_that_action() {
    let mut session = Session::new();
    session.query("safari");
    session.key(KeyInput::CommandK);
    assert!(session.send(LauncherEvent::ActivateAction(9)).is_empty());
    let effects = session.send(LauncherEvent::ActivateAction(1));
    assert_eq!(
        effects[1],
        LauncherEffect::HidePanel(HideReason::ShowInFinder)
    );
}

#[test]
fn the_hotkey_closes_the_panel_and_the_launcher_pops_to_root_after_90_seconds() {
    let mut session = Session::new();
    session.query("safari");
    session.key(KeyInput::CommandK);
    session.send(LauncherEvent::Hotkey(VISIBLE_KEY));
    assert!(session.state().action_panel().is_none());
    session.environment.uptime_seconds += 30.0;
    session.send(LauncherEvent::Hotkey(HIDDEN));
    assert_eq!(session.view_state().query, "safari");
    assert!(session.view_state().action_panel.is_none());
    session.key(KeyInput::CommandK);
    session.send(LauncherEvent::ResignKey(PanelStatus {
        visible: true,
        key: false,
    }));
    assert!(session.state().action_panel().is_none());
    session.environment.uptime_seconds += 91.0;
    session.send(LauncherEvent::ClockTick);
    session.send(LauncherEvent::Hotkey(HIDDEN));
    assert_eq!(session.view_state().query, "");
    assert!(session.view_state().action_panel.is_none());
}

#[test]
fn command_digits_run_the_primary_action_of_a_visible_row() {
    let mut session = Session::new();
    session.query("s");
    let titles = session.row_titles();
    assert!(titles.len() >= 2);
    let effects = session.key(KeyInput::CommandDigit(2));
    let second_is_application = effects
        .iter()
        .any(|effect| matches!(effect, LauncherEffect::OpenApplication { .. }));
    assert!(second_is_application || session.state().view() != LauncherView::Root);
    let mut session = Session::new();
    assert!(session.key(KeyInput::CommandDigit(9)).is_empty());
    assert!(session.key(KeyInput::CommandDigit(0)).is_empty());
    session.key(KeyInput::CommandDigit(1));
    assert_eq!(session.state().view(), LauncherView::ClipboardHistory);
}

#[test]
fn command_digits_copy_a_clipboard_entry_and_paste_an_emoji_cell() {
    let mut session = Session::new();
    session.enter_clipboard_history();
    let third = session.state().history().entries()[2].clone();
    let effects = session.key(KeyInput::CommandDigit(3));
    assert_eq!(
        effects[0],
        LauncherEffect::WritePasteboard(PasteboardContent::ClipboardEntry(third))
    );
    let mut session = Session::new();
    session.enter_emoji_picker();
    let glyph = session.view_state().rows[4].title.clone();
    let effects = session.key(KeyInput::CommandDigit(5));
    assert_eq!(
        effects[2..],
        [
            LauncherEffect::WritePasteboard(PasteboardContent::Text(glyph)),
            LauncherEffect::HidePanel(HideReason::PasteEmoji),
            LauncherEffect::PostPaste,
        ]
    );
}

#[test]
fn the_first_nine_rows_show_their_command_digit() {
    let mut session = Session::new();
    session.enter_emoji_picker();
    let hints: Vec<Option<String>> = session
        .view_state()
        .rows
        .into_iter()
        .take(10)
        .map(|row| row.shortcut)
        .collect();
    assert_eq!(hints[0].as_deref(), Some("\u{2318}1"));
    assert_eq!(hints[8].as_deref(), Some("\u{2318}9"));
    assert_eq!(hints[9], None);
}

#[test]
fn a_digit_does_nothing_while_the_panel_is_open() {
    let mut session = Session::new();
    session.key(KeyInput::CommandK);
    assert!(session.key(KeyInput::CommandDigit(1)).is_empty());
    assert_eq!(session.state().view(), LauncherView::Root);
    assert!(session.view_state().action_panel.is_some());
}

#[test]
fn the_new_events_round_trip_through_the_encoding() {
    let keys = [
        KeyInput::CommandK,
        KeyInput::CommandDigit(7),
        KeyInput::Shortcut(ActionShortcut::ControlShiftX),
        KeyInput::ActionQueryText("copy".to_owned()),
    ];
    for key in keys {
        assert_eq!(
            decode_event(&encode_key(&key)),
            Some(LauncherEvent::Key(key))
        );
    }
    assert_eq!(
        decode_event(&encode_activate_action(3)),
        Some(LauncherEvent::ActivateAction(3))
    );
    assert_eq!(
        decode_event(&encode_running_applications(&[SAFARI.to_owned()])),
        Some(LauncherEvent::RunningApplicationsUpdated(vec![
            SAFARI.to_owned()
        ]))
    );
    assert_eq!(
        decode_event(&encode_favorites_editable(false)),
        Some(LauncherEvent::FavoritesEditableChanged(false))
    );
    let mut digit = encode_key(&KeyInput::CommandDigit(1));
    digit[2] = 0;
    assert_eq!(decode_event(&digit), None);
    for shortcut in launcher_core::action_panel::ACTION_SHORTCUTS {
        assert_eq!(ActionShortcut::from_name(shortcut.name()), Some(shortcut));
    }
}

#[test]
fn escape_clears_the_action_filter_before_it_closes_the_panel() {
    let mut session = Session::new();
    session.query("safari");
    session.key(KeyInput::CommandK);
    session.key(KeyInput::ActionQueryText("fin".to_owned()));
    assert_eq!(
        session.action_titles(),
        ["Show in Finder", "Show Info in Finder"]
    );
    assert!(session.key(KeyInput::Escape).is_empty());
    assert_eq!(session.panel().query, "");
    assert_eq!(session.panel().selection, Some(0));
    assert_eq!(session.action_titles().len(), 7);
    assert!(!session.view_state().query_selected);
    assert!(session.key(KeyInput::Escape).is_empty());
    assert!(session.view_state().action_panel.is_none());
    assert_eq!(session.state().query(), "safari");
    assert!(session.view_state().query_selected);
}

#[test]
fn the_information_and_package_actions_open_finder_views_and_hide() {
    for (shortcut, expected, reason) in [
        (
            "cmd+i",
            LauncherEffect::ShowInformationWindow {
                path: SAFARI.to_owned(),
            },
            HideReason::ShowInfoInFinder,
        ),
        (
            "cmd+alt+i",
            LauncherEffect::OpenPackageContents {
                path: SAFARI.to_owned(),
            },
            HideReason::ShowPackageContents,
        ),
    ] {
        let mut session = Session::new();
        session.query("safari");
        session.key(KeyInput::CommandK);
        let titles = session.action_titles();
        let position = session
            .panel()
            .rows
            .iter()
            .position(|row| {
                ActionShortcut::from_name(shortcut)
                    .is_some_and(|wanted| row.key_caps == wanted.key_caps())
            })
            .expect("the shortcut names an action");
        assert!(position < titles.len());
        for _ in 0..position {
            session.key(KeyInput::Down);
        }
        let effects = session.key(KeyInput::Enter);
        assert_eq!(effects[0], expected);
        assert!(effects.contains(&LauncherEffect::HidePanel(reason)));
    }
}

#[test]
fn the_application_actions_draw_one_separator_before_the_favorites() {
    let mut session = Session::new();
    session.query("safari");
    session.key(KeyInput::CommandK);
    let groups: Vec<usize> = session.panel().rows.iter().map(|row| row.group).collect();
    assert_eq!(groups, [0, 0, 0, 0, 0, 2, 2]);
}
