mod reducer_simulation;

use launcher_core::launcher_navigation::{LauncherView, PanelStatus};
use launcher_core::launcher_reducer::apply;
use launcher_core::launcher_state::{Environment, LauncherEffect, LauncherEvent};
use reducer_simulation::{
    DEEP_SEQUENCE_EVENT_COUNT, SEQUENCE_EVENT_COUNT, SequenceGenerator, WALL_SECONDS,
    initial_state, reproduction_command, simulate_seed,
};

const SWEEP_SEED_FIRST: u64 = 0;
const SWEEP_SEED_COUNT: u64 = 2000;
const DEEP_SEED_COUNT: u64 = 40;
const SEQUENCE_COUNT: usize = 40;
const REGRESSION_SEED_DIRECTORY: &str = "tests/reducer_regression_seeds";
const REGRESSION_SEED_HEADER: &str = "seed";

fn regression_seeds() -> Vec<u64> {
    let directory =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(REGRESSION_SEED_DIRECTORY);
    let mut paths: Vec<std::path::PathBuf> = std::fs::read_dir(&directory)
        .expect("the regression seed directory exists")
        .map(|entry| entry.expect("a directory entry reads").path())
        .collect();
    paths.sort();
    let mut seeds = Vec::new();
    for path in &paths {
        let text = std::fs::read_to_string(path).expect("a regression seed file reads");
        let mut lines = text.lines();
        assert_eq!(
            lines.next(),
            Some(REGRESSION_SEED_HEADER),
            "a regression seed file starts with its header"
        );
        for line in lines {
            seeds.push(
                line.parse::<u64>()
                    .expect("a regression seed is a decimal u64"),
            );
        }
    }
    assert!(
        !paths.is_empty(),
        "the regression seed directory has a file"
    );
    seeds
}

#[test]
fn every_sweep_seed_keeps_every_invariant() {
    let initial = initial_state();
    for seed in SWEEP_SEED_FIRST..SWEEP_SEED_FIRST + SWEEP_SEED_COUNT {
        simulate_seed(&initial, seed, SEQUENCE_EVENT_COUNT);
    }
}

#[test]
fn every_deep_seed_keeps_every_invariant_over_a_long_sequence() {
    let initial = initial_state();
    for seed in SWEEP_SEED_FIRST..SWEEP_SEED_FIRST + DEEP_SEED_COUNT {
        simulate_seed(&initial, seed, DEEP_SEQUENCE_EVENT_COUNT);
    }
}

#[test]
fn every_saved_regression_seed_keeps_every_invariant() {
    let seeds = regression_seeds();
    assert!(!seeds.is_empty(), "at least one regression seed is saved");
    let initial = initial_state();
    for seed in seeds {
        simulate_seed(&initial, seed, SEQUENCE_EVENT_COUNT);
        simulate_seed(&initial, seed, DEEP_SEQUENCE_EVENT_COUNT);
    }
}

#[test]
fn a_reproduction_command_names_one_seed() {
    let command = reproduction_command(42, 120);
    assert!(
        command.ends_with("--example reducer_seed_explorer -- --seed 42 --count 1 --events 120")
    );
    assert_eq!(command.lines().count(), 1, "the command is one line");
}

#[test]
fn a_show_always_resets_after_ninety_hidden_seconds() {
    let mut generator = SequenceGenerator::from_seed(7);
    let initial = initial_state();
    for _ in 0..SEQUENCE_COUNT {
        let mut state = initial.clone();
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
