use crate::shell::launcher_shell::{LauncherShell, uptime_seconds};
use crate::shell::launcher_view::{FOOTER_CLEARANCE, list_row_extents};
use launcher_core::command_hold::{
    CommandHold, HeldModifiers, ModifierKey, RowShortcutEvent, VisibleRowSpan,
};
use launcher_core::launcher_navigation::{EMOJI_COLUMNS, LauncherView};
use launcher_core::launcher_state::LauncherEvent;
use launcher_core::view_state::section_grid_lines;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, NSObject};
use objc2_foundation::NSString;
use rune::{Mods, TextEdit, Tx};
use rune_launcher::model::caret_blink::CaretBlinkTiming;
use rune_launcher::model::panel_geometry::visible_row_span;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

pub const BLINK_PERIOD_ON_DEFAULTS_KEY: &str = "NSTextInsertionPointBlinkPeriodOn";
pub const BLINK_PERIOD_OFF_DEFAULTS_KEY: &str = "NSTextInsertionPointBlinkPeriodOff";

pub type EditSignature = [usize; 6];

#[derive(Clone, Debug, PartialEq)]
pub struct CaretBlinkClock {
    pub timing: CaretBlinkTiming,
    pub restarted_at_seconds: f64,
    pub opacity: f32,
    pub edit_signature: EditSignature,
    pub running: bool,
}

impl Default for CaretBlinkClock {
    fn default() -> CaretBlinkClock {
        CaretBlinkClock::new(CaretBlinkTiming::SYSTEM_DEFAULT)
    }
}

impl CaretBlinkClock {
    #[must_use]
    pub fn new(timing: CaretBlinkTiming) -> CaretBlinkClock {
        let clock = CaretBlinkClock {
            timing,
            restarted_at_seconds: 0.0,
            opacity: 1.0,
            edit_signature: [0; 6],
            running: false,
        };
        assert!(clock.opacity >= 1.0, "a new caret is solid");
        assert!(!clock.running, "a new caret waits for a shown panel");
        clock
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ListScroll {
    pub offset: f32,
    pub viewport_height: f32,
}

#[derive(Clone, Debug, Default)]
pub struct PresentationTimers {
    pub caret: CaretBlinkClock,
    pub list_scroll: Rc<Cell<ListScroll>>,
}

fn user_default_milliseconds(key: &str) -> Option<f64> {
    assert!(!key.is_empty(), "a defaults key has text");
    let defaults_class = AnyClass::get(c"NSUserDefaults")?;
    let defaults: Option<Retained<NSObject>> =
        unsafe { msg_send![defaults_class, standardUserDefaults] };
    let name = NSString::from_str(key);
    let value: Option<Retained<NSObject>> = unsafe { msg_send![&*defaults?, objectForKey: &*name] };
    let value = value?;
    let responds: bool =
        unsafe { msg_send![&*value, respondsToSelector: objc2::sel!(doubleValue)] };
    let milliseconds = if responds {
        let number: f64 = unsafe { msg_send![&*value, doubleValue] };
        Some(number)
    } else {
        None
    };
    assert!(name.length() > 0, "the key is a string");
    assert!(
        milliseconds.is_none_or(|number| !number.is_nan()),
        "a period is a number"
    );
    milliseconds
}

#[must_use]
pub fn system_caret_blink_timing() -> CaretBlinkTiming {
    let timing = CaretBlinkTiming::from_user_defaults(
        user_default_milliseconds(BLINK_PERIOD_ON_DEFAULTS_KEY),
        user_default_milliseconds(BLINK_PERIOD_OFF_DEFAULTS_KEY),
    );
    assert!(timing.on_seconds > 0.0, "the caret shows for a while");
    assert!(timing.off_seconds > 0.0, "the caret hides for a while");
    timing
}

#[must_use]
pub fn held_modifiers(mods: Mods) -> HeldModifiers {
    let held = HeldModifiers::NONE
        .with(ModifierKey::Command, mods.cmd)
        .with(ModifierKey::Shift, mods.shift)
        .with(ModifierKey::Option, mods.alt)
        .with(ModifierKey::Control, mods.ctrl);
    assert_eq!(held.command(), mods.cmd, "the command key carries over");
    assert_eq!(
        held.holds(ModifierKey::Shift),
        mods.shift,
        "the shift key carries over"
    );
    held
}

#[must_use]
pub fn edit_signature(query: &TextEdit, action_query: &TextEdit) -> EditSignature {
    let signature = [
        query.text.len(),
        query.anchor,
        query.focus,
        action_query.text.len(),
        action_query.anchor,
        action_query.focus,
    ];
    assert!(signature[1] <= signature[0], "the anchor is in the query");
    assert!(
        signature[4] <= signature[3],
        "the anchor is in the action query"
    );
    signature
}

fn wake_after_seconds(tx: &mut Tx, seconds: f64) {
    assert!(seconds.is_finite(), "a wake time is finite");
    let delay = Duration::from_secs_f64(seconds.max(0.0));
    tx.wake_after(delay);
    assert!(delay.as_secs() < 60, "a presentation wake is near");
}

impl LauncherShell {
    pub fn receive_modifiers(&mut self, mods: Mods, tx: &mut Tx) {
        let held = held_modifiers(mods);
        let before = self.state().command_hold();
        let relevant =
            self.state().panel_visible() && (held.command() || before != CommandHold::Released);
        if relevant {
            self.dispatch(
                LauncherEvent::RowShortcut(RowShortcutEvent::ModifiersChanged(held)),
                tx,
            );
            self.finish_callback();
            if let Some(due) = self.state().command_hold().reveal_due_uptime_seconds() {
                wake_after_seconds(tx, due - uptime_seconds());
            }
        }
        assert!(
            held.command() || self.state().command_hold() == CommandHold::Released,
            "a released command ends the hold"
        );
        assert!(
            !self.view_state.row_shortcuts_visible || held.command_alone(),
            "the row shortcuts show only for a lone command key"
        );
    }

    pub fn interrupt_command_hold(&mut self, tx: &mut Tx) {
        if self.state().command_hold() == CommandHold::Released {
            return;
        }
        self.dispatch(
            LauncherEvent::RowShortcut(RowShortcutEvent::UnmappedKeyPressed),
            tx,
        );
        self.finish_callback();
        assert!(
            !self.view_state.row_shortcuts_visible,
            "a key hides the row shortcuts"
        );
        assert!(
            self.state().command_hold() == CommandHold::Interrupted,
            "a key interrupts a held command"
        );
    }

    #[must_use]
    pub fn visible_rows_at_scroll(&self) -> VisibleRowSpan {
        let projection = &self.view_state;
        let scroll = self.presentation_timers.list_scroll.get();
        let span = match projection.view {
            LauncherView::EmojiPicker => VisibleRowSpan {
                first: section_grid_lines(&projection.sections, EMOJI_COLUMNS)
                    .get(self.emoji_first_row)
                    .map_or(0, |line| line.first),
                ..VisibleRowSpan::UNMEASURED
            },
            LauncherView::Root | LauncherView::Setup | LauncherView::ClipboardHistory
                if scroll.viewport_height > FOOTER_CLEARANCE =>
            {
                visible_row_span(
                    &list_row_extents(projection),
                    scroll.offset,
                    scroll.viewport_height - FOOTER_CLEARANCE,
                )
            }
            LauncherView::Root | LauncherView::Setup | LauncherView::ClipboardHistory => {
                VisibleRowSpan::UNMEASURED
            }
        };
        assert!(
            span.first == 0 || span.first < projection.rows.len(),
            "the first visible row is a row"
        );
        assert!(projection.rows.len() < usize::MAX, "the rows are bounded");
        span
    }

    pub fn synchronize_visible_rows(&mut self, tx: &mut Tx) -> bool {
        let span = self.visible_rows_at_scroll();
        let changed = self.state().panel_visible() && span != self.state().visible_rows();
        if changed {
            self.dispatch(
                LauncherEvent::RowShortcut(RowShortcutEvent::ListScrolled(span)),
                tx,
            );
            self.finish_callback();
        }
        assert!(
            !changed || self.state().visible_rows().first == span.first || span.first > 0,
            "the core numbers the rows from the first visible row"
        );
        assert!(self.state.is_some(), "the state is present");
        changed
    }

    fn advance_command_hold(&mut self, tx: &mut Tx) -> bool {
        let Some(due) = self.state().command_hold().reveal_due_uptime_seconds() else {
            return false;
        };
        let now = uptime_seconds();
        if now < due {
            wake_after_seconds(tx, due - now);
            return false;
        }
        self.synchronize_visible_rows(tx);
        self.dispatch(LauncherEvent::ClockTick, tx);
        self.finish_callback();
        assert!(
            self.state().command_hold() == CommandHold::Revealed,
            "a held command reveals after its delay"
        );
        assert!(self.state().panel_visible(), "a revealed hold shows");
        true
    }

    fn advance_caret_blink(&mut self, clock: f64) -> f64 {
        assert!(clock.is_finite(), "the frame clock is finite");
        let signature = edit_signature(&self.edit, &self.action_edit);
        let caret = &mut self.presentation_timers.caret;
        if !caret.running || caret.edit_signature != signature {
            caret.running = true;
            caret.edit_signature = signature;
            caret.restarted_at_seconds = clock;
        }
        let phase = caret.timing.phase(clock - caret.restarted_at_seconds);
        caret.opacity = phase.opacity;
        assert!(caret.running, "a shown panel runs the caret");
        assert!(
            (0.0..=1.0).contains(&caret.opacity),
            "an opacity is a fraction"
        );
        phase.seconds_to_next_change
    }

    pub fn poll_presentation_timers(&mut self, clock: f64, tx: &mut Tx) -> bool {
        if !self.state().panel_visible() {
            self.presentation_timers.caret.running = false;
            self.presentation_timers.caret.opacity = 1.0;
            return false;
        }
        let rescrolled = self.view_state.row_shortcuts_visible && self.synchronize_visible_rows(tx);
        let revealed = self.advance_command_hold(tx) || rescrolled;
        let opacity_before = self.presentation_timers.caret.opacity;
        let next_change = self.advance_caret_blink(clock);
        wake_after_seconds(tx, next_change);
        let blinked = self.presentation_timers.caret.opacity.to_bits() != opacity_before.to_bits();
        assert!(self.state().panel_visible(), "only a shown panel blinks");
        assert!(next_change > 0.0, "the next blink is ahead");
        revealed || blinked
    }
}
