use launcher_core::clipboard::{ContentKind, History, HistoryEntry};
use launcher_core::launcher_catalog::ApplicationRecord;
use launcher_core::launcher_navigation::{HotkeyOutcome, PanelStatus, hotkey_outcome};
use launcher_core::launcher_reducer::apply;
use launcher_core::launcher_state::{
    Environment, HideReason, KeyInput, LauncherConfiguration, LauncherEffect, LauncherEvent,
    LauncherState,
};
use launcher_core::view_state::{ViewState, data_summary, view_state};
use launcher_core::view_state_encoding::transition_json;

pub const WALL_SECONDS: i64 = 1_800_000_000;
pub const SEQUENCE_EVENT_COUNT: usize = 8;
pub const DEEP_SEQUENCE_EVENT_COUNT: usize = 120;
pub const SEQUENCE_EVENT_COUNT_MAX: usize = 100_000;
const _: () = assert!(SEQUENCE_EVENT_COUNT < DEEP_SEQUENCE_EVENT_COUNT);
const _: () = assert!(DEEP_SEQUENCE_EVENT_COUNT <= SEQUENCE_EVENT_COUNT_MAX);
pub const EXPLORER_COMMAND: &str = concat!(
    "cargo run --manifest-path launcher_core/Cargo.toml",
    " --example reducer_seed_explorer --"
);
pub const QUERIES: [&str; 10] = [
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
const SEED_INCREMENT: u64 = 0x9E37_79B9_7F4A_7C15;
const NONZERO_STATE: u64 = 0x2545_F491_4F6C_DD1D;

pub struct SequenceGenerator {
    state: u64,
}

impl SequenceGenerator {
    #[must_use]
    pub fn from_seed(seed: u64) -> SequenceGenerator {
        let mut mixed = seed.wrapping_add(SEED_INCREMENT);
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^= mixed >> 31;
        let state = if mixed == 0 { NONZERO_STATE } else { mixed };
        assert_ne!(state, 0, "a shift register needs a nonzero state");
        SequenceGenerator { state }
    }

    fn next(&mut self) -> u64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        self.state
    }

    pub fn below(&mut self, bound: usize) -> usize {
        let bound = u64::try_from(bound).expect("a bound fits 64 bits");
        usize::try_from(self.next() % bound).expect("a value below the bound fits")
    }

    fn flag(&mut self) -> bool {
        self.next().is_multiple_of(2)
    }

    pub fn panel_status(&mut self) -> PanelStatus {
        let visible = self.flag();
        PanelStatus {
            visible,
            key: visible && self.flag(),
        }
    }

    pub fn key(&mut self) -> KeyInput {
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

    pub fn event(&mut self) -> LauncherEvent {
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

struct ReproductionNotice {
    seed: u64,
    event_count: usize,
}

impl Drop for ReproductionNotice {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("{}", reproduction_command(self.seed, self.event_count));
        }
    }
}

#[must_use]
pub fn reproduction_command(seed: u64, event_count: usize) -> String {
    format!(
        "reproduction command: {EXPLORER_COMMAND} --seed {seed} --count 1 --events {event_count}"
    )
}

#[must_use]
pub fn initial_state() -> LauncherState {
    LauncherState::new(LauncherConfiguration::standard())
}

pub fn simulate_seed(initial: &LauncherState, seed: u64, event_count: usize) {
    assert!(event_count >= 1, "a sequence has an event");
    assert!(
        event_count <= SEQUENCE_EVENT_COUNT_MAX,
        "a sequence is bounded"
    );
    let notice = ReproductionNotice { seed, event_count };
    let mut generator = SequenceGenerator::from_seed(seed);
    let mut state = initial.clone();
    let mut environment = Environment {
        wall_seconds: WALL_SECONDS,
        uptime_seconds: 500.0,
        utc_offset_seconds: 3600,
    };
    for _ in 0..event_count {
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
        let transition = Transition {
            before_visible,
            event: &event,
            state: &next,
            effects: &effects,
            hotkey_outcome: expected_outcome,
        };
        check_transition(&transition, &environment);
        state = next;
    }
    assert_eq!(notice.seed, seed, "the notice names the simulated seed");
}

#[must_use]
pub fn applications(count: usize) -> Vec<ApplicationRecord> {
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

#[must_use]
pub fn history(count: usize) -> History {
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
    for byte in text.bytes() {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            } else if byte < 0x20 {
                return false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth -= 1,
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
    if outcome == HotkeyOutcome::KeepHidden {
        assert!(!panel.visible, "only a hidden panel stays hidden");
    }
    outcome
}

struct Transition<'a> {
    before_visible: bool,
    event: &'a LauncherEvent,
    state: &'a LauncherState,
    effects: &'a [LauncherEffect],
    hotkey_outcome: Option<HotkeyOutcome>,
}

fn check_visibility(transition: &Transition) {
    let Transition { state, effects, .. } = *transition;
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
    if let LauncherEvent::ResignKey(panel) = transition.event {
        if !panel.visible {
            assert_eq!(hides, 0, "a hidden panel never hides again");
        }
    } else if let LauncherEvent::Hotkey(_) = transition.event {
        let outcome = transition
            .hotkey_outcome
            .expect("a hotkey has an expected outcome");
        assert_eq!(
            state.panel_visible(),
            outcome == HotkeyOutcome::ShowPanel,
            "the hotkey shows the panel exactly when the outcome is a show"
        );
        if outcome == HotkeyOutcome::KeepHidden {
            assert_eq!(effects, [LauncherEffect::HidePanel(HideReason::Hotkey)]);
        }
    } else if !transition.before_visible {
        assert_eq!(hides + shows, 0, "only the hotkey shows a hidden panel");
    }
}

fn check_transition(transition: &Transition, environment: &Environment) {
    let Transition {
        event,
        state,
        effects,
        ..
    } = *transition;
    let projected = checked_projection(event, state, environment);
    check_visibility(transition);
    if effects.contains(&LauncherEffect::PostPaste) {
        assert!(effects.contains(&LauncherEffect::HidePanel(HideReason::PasteEmoji)));
        assert_eq!(
            effects.last(),
            Some(&LauncherEffect::PostPaste),
            "the paste comes last"
        );
    }
    let escape = matches!(event, LauncherEvent::Key(KeyInput::Escape));
    if escape && transition.before_visible && state.panel_visible() {
        assert!(
            state.query().is_empty() || state.query_selected(),
            "escape clears the query, returns to the root with the query selected, or hides"
        );
    }
    if state.catalog_update_pending() {
        assert!(
            state.panel_visible(),
            "a catalog update waits only while the panel is visible"
        );
    }
    assert!(
        json_is_balanced(&transition_json(effects, &data_summary(state), &projected)),
        "the transition encodes to balanced JSON"
    );
}
