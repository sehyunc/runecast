use launcher_core::clipboard::{ContentKind, History, HistoryEntry};
use launcher_core::event_encoding::{
    decode_event, encode_clock_tick, encode_frontmost_application, encode_hotkey, encode_key,
    encode_resign_key,
};
use launcher_core::launcher_catalog::ApplicationRecord;
use launcher_core::launcher_navigation::{
    HotkeyOutcome, LauncherView, PanelStatus, hotkey_outcome,
};
use launcher_core::launcher_reducer::apply;
use launcher_core::launcher_state::{
    Environment, HideReason, KeyInput, LauncherConfiguration, LauncherEffect, LauncherEvent,
    LauncherState,
};
use launcher_core::view_state::{ViewState, data_summary, view_state};
use launcher_core::view_state_encoding::transition_json;

const WALL_SECONDS: i64 = 1_800_000_000;
const SEQUENCE_COUNT: usize = 40;
const EVENT_COUNT: usize = 120;
const QUERIES: [&str; 10] = [
    "",
    "s",
    "saf",
    "clip",
    "search emoji",
    "12*7+3",
    "heart",
    "brave",
    "zzzzqqq",
    "   ",
];

struct SequenceGenerator {
    seed: u64,
}

impl SequenceGenerator {
    fn next(&mut self) -> u64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        self.seed
    }

    fn below(&mut self, bound: usize) -> usize {
        let bound = u64::try_from(bound).expect("a bound fits 64 bits");
        usize::try_from(self.next() % bound).expect("a value below the bound fits")
    }

    fn flag(&mut self) -> bool {
        self.next().is_multiple_of(2)
    }

    fn panel_status(&mut self) -> PanelStatus {
        let visible = self.flag();
        PanelStatus {
            visible,
            key: visible && self.flag(),
        }
    }

    fn key(&mut self) -> KeyInput {
        match self.below(10) {
            0 => KeyInput::QueryText(QUERIES[self.below(QUERIES.len())].to_owned()),
            1 => KeyInput::Escape,
            2 => KeyInput::Enter,
            3 => KeyInput::Up,
            4 => KeyInput::Down,
            5 => KeyInput::Left,
            6 => KeyInput::Right,
            7 => KeyInput::ControlJ,
            8 => KeyInput::ControlK,
            _ => KeyInput::QueryText(String::new()),
        }
    }

    fn event(&mut self) -> LauncherEvent {
        match self.below(14) {
            0 => LauncherEvent::Hotkey(self.panel_status()),
            1 => LauncherEvent::ResignKey(self.panel_status()),
            2 => LauncherEvent::ClockTick,
            3 => LauncherEvent::CatalogUpdated(applications(self.below(4))),
            4 => LauncherEvent::ClipboardHistoryUpdated(history(self.below(5))),
            5 => {
                LauncherEvent::FrontmostApplicationChanged(self.flag().then(|| "Notes".to_owned()))
            }
            6 => LauncherEvent::SelectRow(self.below(30)),
            7 => LauncherEvent::ActivateRow(self.below(30)),
            _ => LauncherEvent::Key(self.key()),
        }
    }
}

fn applications(count: usize) -> Vec<ApplicationRecord> {
    [
        ("Safari", "/Applications/Safari.app"),
        ("Stocks", "/System/Applications/Stocks.app"),
        (
            "System Settings",
            "/System/Applications/System Settings.app",
        ),
    ]
    .iter()
    .take(count)
    .map(|(title, path)| ApplicationRecord {
        title: (*title).to_owned(),
        path: (*path).to_owned(),
    })
    .collect()
}

fn history(count: usize) -> History {
    let mut history = History::new(500);
    for index in 0..count {
        let digest = u64::try_from(index + 1).expect("a digest fits 64 bits");
        let offset = i64::try_from(index).expect("an offset fits 64 bits") * 40_000;
        history.record(HistoryEntry {
            digest,
            kind: if index % 3 == 2 {
                ContentKind::Png
            } else {
                ContentKind::Text
            },
            captured_seconds: WALL_SECONDS - offset,
            source: String::new(),
            preview: format!("brave entry {index}"),
            byte_count: 0,
            copy_count: 1,
            first_captured_seconds: 0,
        });
    }
    history
}

fn json_is_balanced(text: &str) -> bool {
    let mut depth: i64 = 0;
    let mut in_string = false;
    let mut escaped = false;
    for character in text.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == '"' {
                in_string = false;
            } else if u32::from(character) < 0x20 {
                return false;
            }
            continue;
        }
        match character {
            '"' => in_string = true,
            '{' | '[' => depth += 1,
            '}' | ']' => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return false;
        }
    }
    depth == 0 && !in_string
}

fn checked_projection(
    event: &LauncherEvent,
    state: &LauncherState,
    environment: &Environment,
) -> ViewState {
    assert!(
        state.is_consistent(),
        "the state stays consistent after {event:?}"
    );
    let projected = view_state(state, environment);
    assert!(
        projected
            .selection
            .is_none_or(|row| row < projected.rows.len()),
        "the selection stays within the rows"
    );
    assert_eq!(projected.selection.is_some(), !projected.rows.is_empty());
    assert_eq!(
        projected.primary_action_title.is_some(),
        projected.selection.is_some()
    );
    assert_eq!(
        projected.section_header.is_some(),
        !projected.rows.is_empty()
    );
    projected
}

fn expected_hotkey_outcome(
    state: &LauncherState,
    panel: PanelStatus,
    now_seconds: f64,
) -> HotkeyOutcome {
    let resign_hidden_at = state.resign_hidden_at_uptime().filter(|_| !panel.visible);
    let outcome = hotkey_outcome(panel, resign_hidden_at, now_seconds);
    assert!(
        outcome != HotkeyOutcome::KeepHidden || !panel.visible,
        "only a hidden panel stays hidden"
    );
    outcome
}

fn check_transition(
    before_visible: bool,
    event: &LauncherEvent,
    state: &LauncherState,
    effects: &[LauncherEffect],
    environment: &Environment,
    hotkey_outcome: Option<HotkeyOutcome>,
) {
    let projected = checked_projection(event, state, environment);
    let hides = effects
        .iter()
        .filter(|effect| matches!(effect, LauncherEffect::HidePanel(_)))
        .count();
    let shows = effects
        .iter()
        .filter(|effect| matches!(effect, LauncherEffect::ShowPanel))
        .count();
    assert!(hides + shows <= 1, "one visibility change at most");
    if hides == 1 {
        assert!(
            !state.panel_visible(),
            "a hide always leaves the panel invisible"
        );
    }
    if shows == 1 {
        assert!(state.panel_visible(), "a show leaves the panel visible");
    }
    if let LauncherEvent::ResignKey(panel) = event {
        if !panel.visible {
            assert_eq!(hides, 0, "a hidden panel never hides again");
        }
    } else if let LauncherEvent::Hotkey(_) = event {
        let outcome = hotkey_outcome.expect("a hotkey has an expected outcome");
        assert_eq!(
            state.panel_visible(),
            outcome == HotkeyOutcome::ShowPanel,
            "the hotkey shows the panel exactly when the outcome is a show"
        );
        if outcome == HotkeyOutcome::KeepHidden {
            assert_eq!(effects, [LauncherEffect::HidePanel(HideReason::Hotkey)]);
        }
    } else if !before_visible {
        assert_eq!(hides + shows, 0, "only the hotkey shows a hidden panel");
    }
    if effects.contains(&LauncherEffect::PostPaste) {
        assert!(effects.contains(&LauncherEffect::HidePanel(HideReason::PasteEmoji)));
        assert_eq!(
            effects.last(),
            Some(&LauncherEffect::PostPaste),
            "the paste comes last"
        );
    }
    if matches!(event, LauncherEvent::Key(KeyInput::Escape)) && before_visible {
        assert!(
            !state.panel_visible() || state.query().is_empty() || state.query_selected(),
            "escape clears the query, returns to the root with the query selected, or hides"
        );
    }
    assert!(!state.catalog_update_pending() || state.panel_visible());
    assert!(json_is_balanced(&transition_json(
        effects,
        &data_summary(state),
        &projected
    )));
}

#[test]
fn random_event_sequences_keep_every_invariant() {
    let mut generator = SequenceGenerator {
        seed: 0x9E37_79B9_7F4A_7C15,
    };
    for _ in 0..SEQUENCE_COUNT {
        let mut state = LauncherState::new(LauncherConfiguration::standard());
        let mut environment = Environment {
            wall_seconds: WALL_SECONDS,
            uptime_seconds: 500.0,
            utc_offset_seconds: 3600,
        };
        for _ in 0..EVENT_COUNT {
            let event = generator.event();
            let elapsed = [0.0, 1.0, 30.0, 95.0][generator.below(4)];
            environment.uptime_seconds += elapsed;
            let before_visible = state.panel_visible();
            let expected_outcome = match event {
                LauncherEvent::Hotkey(panel) => Some(expected_hotkey_outcome(
                    &state,
                    panel,
                    environment.uptime_seconds,
                )),
                _ => None,
            };
            let (next, effects) = apply(state, event.clone(), &environment);
            check_transition(
                before_visible,
                &event,
                &next,
                &effects,
                &environment,
                expected_outcome,
            );
            state = next;
        }
    }
}

#[test]
fn a_show_always_resets_after_ninety_hidden_seconds() {
    let mut generator = SequenceGenerator { seed: 7 };
    for _ in 0..SEQUENCE_COUNT {
        let mut state = LauncherState::new(LauncherConfiguration::standard());
        let mut environment = Environment {
            wall_seconds: WALL_SECONDS,
            uptime_seconds: 10.0,
            utc_offset_seconds: 0,
        };
        for _ in 0..20 {
            let (next, _) = apply(state, generator.event(), &environment);
            state = next;
        }
        let hidden = PanelStatus {
            visible: false,
            key: false,
        };
        let (hidden_state, _) = apply(state, LauncherEvent::ResignKey(hidden), &environment);
        environment.uptime_seconds += 90.0;
        let (shown, effects) = apply(hidden_state, LauncherEvent::Hotkey(hidden), &environment);
        assert_eq!(effects.first(), Some(&LauncherEffect::ShowPanel));
        if shown.hidden_at_uptime().is_some() {
            assert_eq!(shown.view(), LauncherView::Root);
            assert_eq!(shown.query(), "");
        }
    }
}

#[test]
fn encoded_events_decode_to_the_same_event() {
    let mut generator = SequenceGenerator { seed: 11 };
    for _ in 0..500 {
        let key = generator.key();
        assert_eq!(
            decode_event(&encode_key(&key)),
            Some(LauncherEvent::Key(key))
        );
        let panel = generator.panel_status();
        assert_eq!(
            decode_event(&encode_hotkey(panel)),
            Some(LauncherEvent::Hotkey(panel))
        );
        assert_eq!(
            decode_event(&encode_resign_key(panel)),
            Some(LauncherEvent::ResignKey(panel))
        );
    }
    assert_eq!(
        decode_event(&encode_clock_tick()),
        Some(LauncherEvent::ClockTick)
    );
    assert_eq!(
        decode_event(&encode_frontmost_application(Some("Notes"))),
        Some(LauncherEvent::FrontmostApplicationChanged(Some(
            "Notes".to_owned()
        )))
    );
}

#[test]
fn truncated_or_extended_events_are_rejected() {
    let mut generator = SequenceGenerator { seed: 13 };
    for _ in 0..200 {
        let bytes = encode_key(&KeyInput::QueryText(
            QUERIES[generator.below(QUERIES.len())].to_owned(),
        ));
        for length in 0..bytes.len() {
            assert_eq!(decode_event(&bytes[..length]), None);
        }
        let mut extended = bytes.clone();
        extended.push(0);
        assert_eq!(decode_event(&extended), None);
    }
    assert_eq!(decode_event(&[0]), None);
    assert_eq!(decode_event(&[99]), None);
    assert_eq!(decode_event(&[1, 2, 0]), None);
}
