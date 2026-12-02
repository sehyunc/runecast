use launcher_core::launcher_navigation::LauncherView;
use rune::Curve;
use rune_launcher::model::motion_plan::{
    CommitMotion, FOOTER_PILL_RETURN, MOTION_INVENTORY, POPOVER_ENTER, POPOVER_EXIT,
    POPOVER_ORIGIN, PresentationSnapshot, REDUCED_MOTION_FADE_SECONDS_MAX, SurfaceTransition,
    UI_MOTION_SECONDS_MAX, commit_motion, eased_progress, footer_pill_curves, motion_decision,
    popover_curves, popover_transition, settle_frame_count,
};

const fn snapshot(
    panel_visible: bool,
    view: LauncherView,
    action_panel_open: bool,
) -> PresentationSnapshot {
    PresentationSnapshot {
        panel_visible,
        view,
        action_panel_open,
    }
}

const ROOT_CLOSED: PresentationSnapshot = snapshot(true, LauncherView::Root, false);
const ROOT_OPEN: PresentationSnapshot = snapshot(true, LauncherView::Root, true);

#[test]
fn only_the_action_popover_toggle_animates_a_commit() {
    assert_eq!(
        commit_motion(ROOT_CLOSED, ROOT_OPEN),
        CommitMotion::Animated
    );
    assert_eq!(
        commit_motion(ROOT_OPEN, ROOT_CLOSED),
        CommitMotion::Animated
    );
    assert_eq!(
        commit_motion(ROOT_CLOSED, ROOT_CLOSED),
        CommitMotion::Instant
    );
    assert_eq!(commit_motion(ROOT_OPEN, ROOT_OPEN), CommitMotion::Instant);
}

#[test]
fn hiding_showing_and_view_changes_land_at_once() {
    let hidden = snapshot(false, LauncherView::Root, false);
    let clipboard = snapshot(true, LauncherView::ClipboardHistory, false);
    assert_eq!(commit_motion(ROOT_OPEN, hidden), CommitMotion::Instant);
    assert_eq!(commit_motion(hidden, ROOT_OPEN), CommitMotion::Instant);
    assert_eq!(commit_motion(ROOT_OPEN, clipboard), CommitMotion::Instant);
    assert_eq!(commit_motion(ROOT_CLOSED, clipboard), CommitMotion::Instant);
}

#[test]
fn the_popover_grows_from_its_trigger_and_leaves_faster() {
    let transition = popover_transition();
    assert_eq!(transition.insertion.anchor, POPOVER_ORIGIN);
    assert_eq!(transition.removal.anchor, POPOVER_ORIGIN);
    assert!(transition.insertion.scale >= 0.9);
    assert!(transition.insertion.scale < 1.0);
    assert!(transition.removal.scale > transition.insertion.scale);
    assert!(transition.insertion.opacity.abs() < f32::EPSILON);
    let (enter, exit) = popover_curves();
    assert!(exit.curve.logical_duration() < enter.curve.logical_duration());
    assert!(enter.curve.logical_duration() <= UI_MOTION_SECONDS_MAX);
}

#[test]
fn the_curves_use_the_strong_ease_out() {
    for curve in [POPOVER_ENTER, POPOVER_EXIT, FOOTER_PILL_RETURN] {
        let Curve::Tween { easing, .. } = curve else {
            panic!("the tokens are tweens");
        };
        assert!(
            easing.eval(0.1) > 0.39,
            "the first tenth covers two fifths of the way"
        );
        assert!(easing.eval(0.5) > 0.95, "the second half only settles");
    }
}

#[test]
fn the_first_frame_already_shows_the_popover() {
    let first_frame = eased_progress(POPOVER_ENTER, 1.0 / 60.0);
    assert!(
        first_frame > 0.4,
        "the first frame is legible: {first_frame}"
    );
    assert!(first_frame < 1.0, "the first frame still moves");
}

#[test]
fn the_settle_frame_counts_stay_short() {
    assert_eq!(settle_frame_count(POPOVER_ENTER), 7);
    assert_eq!(settle_frame_count(POPOVER_EXIT), 5);
    assert_eq!(settle_frame_count(rune::Spring::new(0.3, 0.0).into()), 23);
}

#[test]
fn reduce_motion_keeps_the_fades_at_their_length() {
    for curve in [POPOVER_ENTER, POPOVER_EXIT] {
        assert!(curve.logical_duration() < REDUCED_MOTION_FADE_SECONDS_MAX);
    }
    let rune_fade = rune::tok::motion::REDUCED_FADE.logical_duration();
    assert!((rune_fade - REDUCED_MOTION_FADE_SECONDS_MAX).abs() < f32::EPSILON);
}

#[test]
fn the_footer_pill_returns_with_the_popover_exit() {
    let (enter, exit) = footer_pill_curves();
    assert_eq!(enter.curve, POPOVER_EXIT);
    assert_eq!(exit.curve, Curve::Instant);
}

#[test]
fn the_inventory_decides_every_transition_once() {
    let animated: Vec<SurfaceTransition> = MOTION_INVENTORY
        .iter()
        .filter(|decision| decision.animated)
        .map(|decision| decision.transition)
        .collect();
    assert_eq!(
        animated,
        [
            SurfaceTransition::ActionPanelOpen,
            SurfaceTransition::ActionPanelClose,
            SurfaceTransition::FooterPillReturn,
            SurfaceTransition::CaretBlink,
        ]
    );
    for decision in MOTION_INVENTORY {
        let repeated = MOTION_INVENTORY
            .iter()
            .filter(|other| other.transition == decision.transition)
            .count();
        assert_eq!(repeated, 1, "{:?} is decided once", decision.transition);
        assert!(!decision.reason.is_empty());
        assert!(!decision.interruption.is_empty());
    }
    for keyboard in [
        SurfaceTransition::WindowShow,
        SurfaceTransition::ViewPush,
        SurfaceTransition::ListSelection,
        SurfaceTransition::ResultsWhileTyping,
        SurfaceTransition::ActionPanelFilterResize,
        SurfaceTransition::Scrolling,
    ] {
        assert!(
            !motion_decision(keyboard).animated,
            "{keyboard:?} stays instant"
        );
    }
}
