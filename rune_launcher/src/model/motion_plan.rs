use launcher_core::launcher_navigation::LauncherView;
use rune::{Anim, Curve, Easing, Effect, Transition, Vec2};

pub const DISPLAY_FRAME_SECONDS: f32 = 1.0 / 60.0;
pub const EASE_OUT_STRONG: Easing = Easing::cubic(0.23, 1.0, 0.32, 1.0);
pub const POPOVER_ENTER_SECONDS: f32 = 0.15;
pub const POPOVER_EXIT_SECONDS: f32 = 0.1;
pub const POPOVER_ENTER_SCALE: f32 = 0.96;
pub const POPOVER_EXIT_SCALE: f32 = 0.98;
pub const POPOVER_ORIGIN: Vec2 = Vec2 { x: 1.0, y: 1.0 };
pub const POPOVER_ENTER: Curve = Curve::tween(POPOVER_ENTER_SECONDS, EASE_OUT_STRONG);
pub const POPOVER_EXIT: Curve = Curve::tween(POPOVER_EXIT_SECONDS, EASE_OUT_STRONG);
pub const FOOTER_PILL_RETURN: Curve = POPOVER_EXIT;
pub const REDUCED_MOTION_FADE_SECONDS_MAX: f32 = 0.18;
pub const UI_MOTION_SECONDS_MAX: f32 = 0.3;
pub const VISIBLE_PROGRESS_REMAINDER: f32 = 1.0 / 255.0;
pub const SETTLE_FRAME_COUNT_MAX: usize = 120;
const _: () = assert!(
    POPOVER_EXIT_SECONDS < POPOVER_ENTER_SECONDS,
    "an exit is faster than its entrance"
);
const _: () = assert!(
    POPOVER_ENTER_SECONDS < REDUCED_MOTION_FADE_SECONDS_MAX,
    "Reduce Motion keeps the entrance as a fade of the same length"
);
const _: () = assert!(
    POPOVER_ENTER_SCALE >= 0.9,
    "the popover grows from a visible size and leaves with a smaller move"
);
const _: () = assert!(
    POPOVER_ENTER_SCALE < POPOVER_EXIT_SCALE,
    "the popover grows from a visible size and leaves with a smaller move"
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitMotion {
    Instant,
    Animated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresentationSnapshot {
    pub panel_visible: bool,
    pub view: LauncherView,
    pub action_panel_open: bool,
}

#[must_use]
pub fn commit_motion(before: PresentationSnapshot, after: PresentationSnapshot) -> CommitMotion {
    let popover_toggled = before.action_panel_open != after.action_panel_open;
    let same_surface = before.panel_visible && after.panel_visible && before.view == after.view;
    let motion = if popover_toggled && same_surface {
        CommitMotion::Animated
    } else {
        CommitMotion::Instant
    };
    assert!(
        motion == CommitMotion::Instant || after.panel_visible,
        "a hidden panel never animates"
    );
    assert!(
        motion == CommitMotion::Instant || before.view == after.view,
        "a view change lands in one frame"
    );
    motion
}

#[must_use]
pub fn popover_transition() -> Transition {
    let insertion = Effect {
        scale: POPOVER_ENTER_SCALE,
        anchor: POPOVER_ORIGIN,
        opacity: 0.0,
        ..Effect::IDENTITY
    };
    let removal = Effect {
        scale: POPOVER_EXIT_SCALE,
        ..insertion
    };
    let transition = Transition {
        insertion,
        removal,
        ..Transition::opacity()
    };
    assert!(transition.insertion.scale < 1.0, "the popover grows in");
    assert!(
        transition.removal.anchor == transition.insertion.anchor,
        "the popover leaves toward the trigger it came from"
    );
    transition
}

#[must_use]
pub fn popover_curves() -> (Anim, Anim) {
    let curves = (Anim::new(POPOVER_ENTER), Anim::new(POPOVER_EXIT));
    assert!(
        curves.0.curve.logical_duration() > curves.1.curve.logical_duration(),
        "the exit is shorter"
    );
    assert!(curves.0.delay <= 0.0, "the entrance starts at once");
    curves
}

#[must_use]
pub fn footer_pill_curves() -> (Anim, Anim) {
    let curves = (Anim::new(FOOTER_PILL_RETURN), Anim::INSTANT);
    assert!(
        (curves.0.curve.logical_duration() - POPOVER_EXIT_SECONDS).abs() < f32::EPSILON,
        "the pill returns together with the popover exit"
    );
    assert!(curves.1.delay <= 0.0, "the pill leaves at once");
    curves
}

#[must_use]
pub fn eased_progress(curve: Curve, seconds: f32) -> f32 {
    assert!(seconds >= 0.0, "time runs forward");
    let progress = match curve {
        Curve::Tween { duration, easing } if duration > 0.0 => {
            easing.eval((seconds / duration).clamp(0.0, 1.0))
        }
        Curve::Spring(spring) => spring.sample(0.0, 0.0, 1.0, seconds).0,
        _ => 1.0,
    };
    assert!(progress.is_finite(), "a progress is a number");
    progress
}

#[must_use]
pub fn settle_frame_count(curve: Curve) -> usize {
    let settled = (1..=SETTLE_FRAME_COUNT_MAX).find(|frame| {
        let seconds = DISPLAY_FRAME_SECONDS * f32_of_count(*frame);
        (1.0 - eased_progress(curve, seconds)).abs() < VISIBLE_PROGRESS_REMAINDER
    });
    let count = settled.unwrap_or(SETTLE_FRAME_COUNT_MAX);
    assert!(count >= 1, "a settle takes one frame at least");
    assert!(count <= SETTLE_FRAME_COUNT_MAX, "a settle is bounded");
    count
}

fn f32_of_count(count: usize) -> f32 {
    let narrow = u16::try_from(count).expect("a frame count is small");
    let value = f32::from(narrow);
    assert!(value >= 0.0, "a count is not negative");
    assert!(value.is_finite(), "a count is finite");
    value
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceTransition {
    WindowShow,
    WindowHide,
    ViewPush,
    ViewPop,
    ActionPanelOpen,
    ActionPanelClose,
    ActionPanelFilterResize,
    FooterPillReturn,
    ListSelection,
    EmojiGridSelection,
    CommandHoldKeyCaps,
    FooterLabelChange,
    CalculatorCard,
    ResultsWhileTyping,
    Scrolling,
    CaretBlink,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionDecision {
    pub transition: SurfaceTransition,
    pub animated: bool,
    pub property: &'static str,
    pub curve: Option<Curve>,
    pub origin: &'static str,
    pub interruption: &'static str,
    pub reason: &'static str,
}

const fn instant(
    transition: SurfaceTransition,
    interruption: &'static str,
    reason: &'static str,
) -> MotionDecision {
    MotionDecision {
        transition,
        animated: false,
        property: "none",
        curve: None,
        origin: "none",
        interruption,
        reason,
    }
}

pub const MOTION_INVENTORY: &[MotionDecision] = &[
    instant(
        SurfaceTransition::WindowShow,
        "each hotkey press shows the current state at once",
        "hotkey action used hundreds of times a day; any entrance delays the first keystroke",
    ),
    instant(
        SurfaceTransition::WindowHide,
        "the window orders out in the frame of the key",
        "the user has already decided to leave; an exit only delays focus return",
    ),
    instant(
        SurfaceTransition::ViewPush,
        "a key during the switch acts on the new view",
        "keyboard command used tens of times a day; the new view must take keys at once",
    ),
    instant(
        SurfaceTransition::ViewPop,
        "Escape lands the root view in one frame",
        "keyboard action; a crossfade of two dense lists reads as a double image",
    ),
    MotionDecision {
        transition: SurfaceTransition::ActionPanelOpen,
        animated: true,
        property: "scale 0.96 to 1 and opacity 0 to 1",
        curve: Some(POPOVER_ENTER),
        origin: "bottom trailing corner, the Actions key caps",
        interruption: "Escape or Command K retargets from the presented value",
        reason: "a popover anchored to its trigger grows from it in about 140 ms",
    },
    MotionDecision {
        transition: SurfaceTransition::ActionPanelClose,
        animated: true,
        property: "scale 1 to 0.98 and opacity 1 to 0",
        curve: Some(POPOVER_EXIT),
        origin: "bottom trailing corner, the Actions key caps",
        interruption: "Command K during the exit revives the popover from its presented value",
        reason: "the exit is shorter than the entrance and leaves toward its trigger",
    },
    instant(
        SurfaceTransition::ActionPanelFilterResize,
        "each keystroke lands the new height",
        "typing result; an animated height lags behind each keystroke",
    ),
    MotionDecision {
        transition: SurfaceTransition::FooterPillReturn,
        animated: true,
        property: "opacity 0 to 1",
        curve: Some(FOOTER_PILL_RETURN),
        origin: "in place",
        interruption: "Command K removes the pill at once",
        reason: "the pill returns together with the popover exit, so no two states overlap",
    },
    instant(
        SurfaceTransition::ListSelection,
        "each arrow key lands the highlight on its row",
        "keyboard navigation; a sliding highlight lags behind repeated keys",
    ),
    instant(
        SurfaceTransition::EmojiGridSelection,
        "each arrow key lands the highlight on its cell",
        "keyboard navigation with a per glyph tinted face",
    ),
    instant(
        SurfaceTransition::CommandHoldKeyCaps,
        "release of Command removes the caps at once",
        "a modifier hint must be legible the moment it shows and swaps with the accessory",
    ),
    instant(
        SurfaceTransition::FooterLabelChange,
        "follows the selection in the same frame",
        "follows each keystroke",
    ),
    instant(
        SurfaceTransition::CalculatorCard,
        "follows each keystroke",
        "typing result",
    ),
    instant(
        SurfaceTransition::ResultsWhileTyping,
        "each keystroke lands its results",
        "typing results never animate",
    ),
    instant(
        SurfaceTransition::Scrolling,
        "the reveal of a selected row lands at once",
        "the scroll follows the hand or the selection exactly",
    ),
    MotionDecision {
        transition: SurfaceTransition::CaretBlink,
        animated: true,
        property: "caret visibility, drawn by the Rune renderer with no view commit",
        curve: None,
        origin: "in place",
        interruption: "a keystroke or a caret move shows the caret solid and restarts the blink",
        reason: "the system blink period of NSTextInsertionPointBlinkPeriodOn and Off",
    },
];

#[must_use]
pub fn motion_decision(transition: SurfaceTransition) -> MotionDecision {
    let decision = MOTION_INVENTORY
        .iter()
        .find(|decision| decision.transition == transition)
        .copied()
        .expect("every transition has a decision");
    assert_eq!(decision.transition, transition, "the decision names it");
    assert!(
        decision.animated || decision.curve.is_none(),
        "an instant transition has no curve"
    );
    decision
}
