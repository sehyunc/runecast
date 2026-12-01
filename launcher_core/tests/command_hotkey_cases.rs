use launcher_core::action_panel::LauncherAction;
use launcher_core::command_hotkeys::{
    CommandHotkey, HOTKEY_RECORDER_PLACEHOLDER, RecorderMessage, canonical_chord, chord_display,
    chord_is_recordable, chord_key_caps, recording_outcome,
};
use launcher_core::launcher_catalog::{ApplicationRecord, LauncherCommand};
use launcher_core::launcher_navigation::{LauncherView, PanelStatus};
use launcher_core::launcher_reducer::{apply, handles_key};
use launcher_core::launcher_state::{
    Environment, HideReason, KeyInput, LauncherConfiguration, LauncherEffect, LauncherEvent,
    LauncherState,
};
use launcher_core::view_state::{ActionPanelView, ViewState, view_state};

const WALL_SECONDS: i64 = 1_800_000_000;
const SAFARI: &str = "/Applications/Safari.app";
const CLIPBOARD: &str = "command:clipboard_history";
const EMOJI: &str = "command:emoji_picker";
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
        session.send(LauncherEvent::CatalogUpdated(vec![ApplicationRecord {
            title: "Safari".to_owned(),
            path: SAFARI.to_owned(),
        }]));
        session.send(LauncherEvent::CommandHotkeysUpdated {
            launcher_hotkey: "alt+space".to_owned(),
            assignments: vec![CommandHotkey {
                identifier: EMOJI.to_owned(),
                chord: "cmd+ctrl+space".to_owned(),
            }],
        });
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

    fn chord(&mut self, chord: &str) -> Vec<LauncherEffect> {
        self.key(KeyInput::RecordedChord(chord.to_owned()))
    }

    fn fire(&mut self, identifier: &str) -> Vec<LauncherEffect> {
        let panel = self.panel_status();
        self.send(LauncherEvent::CommandHotkey {
            identifier: identifier.to_owned(),
            panel,
        })
    }

    fn panel_status(&self) -> PanelStatus {
        if self.state().panel_visible() {
            VISIBLE_KEY
        } else {
            HIDDEN
        }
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

    fn open_recorder_for(&mut self, query: &str) {
        self.send(LauncherEvent::Hotkey(HIDDEN));
        self.key(KeyInput::QueryText(query.to_owned()));
        self.key(KeyInput::CommandK);
        self.key(KeyInput::ActionQueryText("hotkey".to_owned()));
        let set = self
            .panel()
            .rows
            .iter()
            .position(|row| row.title == "Set Hotkey\u{2026}")
            .expect("the panel offers Set Hotkey");
        self.send(LauncherEvent::ActivateAction(set));
        assert!(self.state().hotkey_recorder().is_some());
    }
}

fn texts(caps: &[&str]) -> Vec<String> {
    caps.iter().map(|cap| (*cap).to_owned()).collect()
}

#[test]
fn chords_take_the_macos_modifier_order_and_glyphs() {
    assert_eq!(
        canonical_chord("cmd+ctrl+space").as_deref(),
        Some("ctrl+cmd+space")
    );
    assert_eq!(
        canonical_chord("Shift+Cmd+Alt+Ctrl+K").as_deref(),
        Some("ctrl+alt+shift+cmd+k")
    );
    assert_eq!(canonical_chord("f17").as_deref(), Some("f17"));
    assert_eq!(canonical_chord("ctrl+f21"), None);
    assert_eq!(canonical_chord("hyper+k"), None);
    assert_eq!(canonical_chord("ctrl+enter"), None);
    assert_eq!(
        chord_key_caps("ctrl+alt+shift+cmd+k"),
        texts(&["\u{2303}", "\u{2325}", "\u{21E7}", "\u{2318}", "K"])
    );
    assert_eq!(
        chord_key_caps("ctrl+cmd+space"),
        texts(&["\u{2303}", "\u{2318}", "Space"])
    );
    assert_eq!(chord_display("ctrl+shift+f17"), "\u{2303}\u{21E7}F17");
    assert!(chord_is_recordable("f5"));
    assert!(!chord_is_recordable("k"));
    assert!(chord_is_recordable("alt+k"));
}

#[test]
fn a_recorded_chord_is_checked_against_the_launcher_and_the_other_commands() {
    let assignments = [CommandHotkey {
        identifier: EMOJI.to_owned(),
        chord: "ctrl+cmd+space".to_owned(),
    }];
    let outcome = |text: &str| recording_outcome(text, CLIPBOARD, "alt+space", &assignments);
    assert_eq!(outcome("shift+ctrl+f17"), Ok("ctrl+shift+f17".to_owned()));
    assert_eq!(
        outcome("alt+space"),
        Err(RecorderMessage::LauncherHotkey("alt+space".to_owned()))
    );
    assert_eq!(
        outcome("cmd+ctrl+space"),
        Err(RecorderMessage::AssignedElsewhere {
            chord: "ctrl+cmd+space".to_owned(),
            title: EMOJI.to_owned()
        })
    );
    assert_eq!(outcome("v"), Err(RecorderMessage::NeedsModifier));
    assert_eq!(outcome("ctrl+tab"), Err(RecorderMessage::UnsupportedKey));
    assert_eq!(
        recording_outcome("ctrl+cmd+space", EMOJI, "alt+space", &assignments),
        Ok("ctrl+cmd+space".to_owned())
    );
}

#[test]
fn a_row_with_a_hotkey_shows_its_key_caps() {
    let mut session = Session::new();
    session.send(LauncherEvent::Hotkey(HIDDEN));
    session.key(KeyInput::QueryText("emoji".to_owned()));
    let rows = session.view_state().rows;
    assert_eq!(rows[0].title, "Search Emoji & Symbols");
    assert_eq!(rows[0].hotkey, texts(&["\u{2303}", "\u{2318}", "Space"]));
    session.key(KeyInput::QueryText("safari".to_owned()));
    assert!(session.view_state().rows[0].hotkey.is_empty());
}

#[test]
fn set_hotkey_records_a_chord_saves_it_and_shows_it() {
    let mut session = Session::new();
    session.open_recorder_for("clipboard history");
    let panel = session.panel();
    assert_eq!(
        panel.title.as_deref(),
        Some("Press a shortcut for Clipboard History")
    );
    assert_eq!(panel.placeholder, HOTKEY_RECORDER_PLACEHOLDER);
    assert_eq!(
        panel
            .rows
            .iter()
            .map(|row| row.title.as_str())
            .collect::<Vec<_>>(),
        ["Cancel"]
    );
    assert!(handles_key(session.state(), &KeyInput::Left));
    let effects = session.chord("ctrl+shift+f17");
    assert_eq!(
        effects,
        [LauncherEffect::AssignCommandHotkey {
            identifier: CLIPBOARD.to_owned(),
            chord: Some("ctrl+shift+f17".to_owned())
        }]
    );
    assert!(session.view_state().action_panel.is_none());
    assert_eq!(
        session.view_state().rows[0].hotkey,
        texts(&["\u{2303}", "\u{21E7}", "F17"])
    );
    session.key(KeyInput::CommandK);
    let rows = session.panel().rows;
    let set = rows
        .iter()
        .find(|row| row.title == "Set Hotkey\u{2026}")
        .expect("the panel offers Set Hotkey");
    assert_eq!(set.key_caps, texts(&["\u{2303}", "\u{21E7}", "F17"]));
    assert!(rows.iter().any(|row| row.title == "Remove Hotkey"));
}

#[test]
fn a_conflicting_chord_shows_a_message_and_keeps_recording() {
    let mut session = Session::new();
    session.open_recorder_for("clipboard history");
    assert!(session.chord("alt+space").is_empty());
    assert_eq!(
        session.panel().title.as_deref(),
        Some("\u{2325}Space opens Runecast; press another shortcut")
    );
    assert!(session.chord("ctrl+cmd+space").is_empty());
    assert_eq!(
        session.panel().title.as_deref(),
        Some("\u{2303}\u{2318}Space opens Search Emoji & Symbols; press another shortcut")
    );
    assert!(session.chord("k").is_empty());
    assert!(session.state().hotkey_recorder().is_some());
    assert!(session.key(KeyInput::Escape).is_empty());
    assert!(session.state().hotkey_recorder().is_none());
    assert!(session.view_state().action_panel.is_none());
    assert!(session.state().panel_visible());
}

#[test]
fn delete_removes_the_hotkey_while_recording() {
    let mut session = Session::new();
    session.open_recorder_for("emoji");
    let titles: Vec<String> = session
        .panel()
        .rows
        .into_iter()
        .map(|row| row.title)
        .collect();
    assert_eq!(titles, ["Remove Hotkey", "Cancel"]);
    assert_eq!(session.panel().rows[0].key_caps, texts(&["\u{232B}"]));
    let effects = session.key(KeyInput::Delete);
    assert_eq!(
        effects,
        [LauncherEffect::AssignCommandHotkey {
            identifier: EMOJI.to_owned(),
            chord: None
        }]
    );
    assert!(session.state().command_hotkeys().is_empty());
    assert!(session.view_state().rows[0].hotkey.is_empty());
}

#[test]
fn remove_hotkey_in_the_action_panel_removes_it() {
    let mut session = Session::new();
    session.send(LauncherEvent::Hotkey(HIDDEN));
    session.key(KeyInput::QueryText("emoji".to_owned()));
    session.key(KeyInput::CommandK);
    let index = session
        .panel()
        .rows
        .iter()
        .position(|row| row.title == "Remove Hotkey")
        .expect("an assigned hotkey can be removed");
    let effects = session.send(LauncherEvent::ActivateAction(index));
    assert_eq!(
        effects,
        [LauncherEffect::AssignCommandHotkey {
            identifier: EMOJI.to_owned(),
            chord: None
        }]
    );
}

#[test]
fn no_hotkey_fires_while_recording() {
    let mut session = Session::new();
    session.open_recorder_for("clipboard history");
    assert!(session.send(LauncherEvent::Hotkey(VISIBLE_KEY)).is_empty());
    assert!(session.state().panel_visible());
    assert!(session.fire(EMOJI).is_empty());
    assert_eq!(session.state().view(), LauncherView::Root);
    assert!(session.state().hotkey_recorder().is_some());
}

#[test]
fn a_command_hotkey_opens_its_view_and_toggles_it() {
    let mut session = Session::new();
    let effects = session.fire(CLIPBOARD);
    assert!(effects.contains(&LauncherEffect::ShowPanel));
    assert_eq!(session.state().view(), LauncherView::ClipboardHistory);
    assert_eq!(session.state().query(), "");
    let effects = session.fire(EMOJI);
    assert!(effects.is_empty());
    assert_eq!(session.state().view(), LauncherView::EmojiPicker);
    assert!(session.state().panel_visible());
    let effects = session.fire(EMOJI);
    assert_eq!(effects, [LauncherEffect::HidePanel(HideReason::Hotkey)]);
    assert!(!session.state().panel_visible());
}

#[test]
fn a_command_hotkey_right_after_a_resign_keeps_its_view_hidden() {
    let mut session = Session::new();
    session.fire(CLIPBOARD);
    session.send(LauncherEvent::ResignKey(PanelStatus {
        visible: true,
        key: false,
    }));
    assert!(!session.state().panel_visible());
    let effects = session.fire(CLIPBOARD);
    assert_eq!(effects, [LauncherEffect::HidePanel(HideReason::Hotkey)]);
    assert!(!session.state().panel_visible());
}

#[test]
fn an_application_hotkey_opens_it_without_the_panel() {
    let mut session = Session::new();
    let effects = session.fire(SAFARI);
    assert!(!effects.contains(&LauncherEffect::ShowPanel));
    assert!(effects.contains(&LauncherEffect::OpenApplication {
        path: SAFARI.to_owned()
    }));
    assert!(!session.state().panel_visible());
    let pane = "/System/Library/ExtensionKit/Extensions/Wallpaper.appex";
    let effects = session.fire(pane);
    assert!(effects.contains(&LauncherEffect::OpenSettingsPane {
        path: pane.to_owned()
    }));
    assert!(session.fire("command:unknown").is_empty());
}

#[test]
fn an_application_hotkey_over_the_visible_panel_keeps_the_panel_until_it_resigns_key() {
    let mut session = Session::new();
    session.send(LauncherEvent::Hotkey(HIDDEN));
    assert!(session.state().panel_visible());
    for path in [
        SAFARI,
        "/System/Library/ExtensionKit/Extensions/Wallpaper.appex",
    ] {
        let effects = session.fire(path);
        assert!(
            !effects
                .iter()
                .any(|effect| matches!(effect, LauncherEffect::HidePanel(_))),
            "{path}"
        );
        assert!(session.state().panel_visible(), "{path}");
    }
    session.send(LauncherEvent::ResignKey(PanelStatus {
        visible: true,
        key: false,
    }));
    assert!(!session.state().panel_visible());
}

#[test]
fn deletion_keys_reach_the_text_field_outside_the_recorder() {
    let session = Session::new();
    assert!(!handles_key(session.state(), &KeyInput::Delete));
    assert!(!handles_key(
        session.state(),
        &KeyInput::RecordedChord("ctrl+k".to_owned())
    ));
    assert_eq!(LauncherAction::SetHotkey.shortcut(), None);
    assert_eq!(
        LauncherCommand::from_identifier(CLIPBOARD),
        Some(LauncherCommand::ClipboardHistory)
    );
}
