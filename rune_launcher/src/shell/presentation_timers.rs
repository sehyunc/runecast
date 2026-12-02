use crate::shell::launcher_shell::{LauncherShell, uptime_seconds};
use crate::shell::launcher_view::{FOOTER_CLEARANCE, list_row_extents};
use launcher_core::command_hold::{
    CommandHold, HeldModifiers, ModifierKey, RowShortcutEvent, VisibleRowSpan,
};
use launcher_core::launcher_navigation::{EMOJI_COLUMNS, LauncherView};
use launcher_core::launcher_state::LauncherEvent;
use launcher_core::view_state::section_grid_lines;
use rune::{Mods, Tx};
use rune_launcher::model::panel_geometry::visible_row_span;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ListScroll {
    pub offset: f32,
    pub viewport_height: f32,
}

#[derive(Clone, Debug, Default)]
pub struct PresentationTimers {
    pub list_scroll: Rc<Cell<ListScroll>>,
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

    pub fn poll_presentation_timers(&mut self, tx: &mut Tx) -> bool {
        if !self.state().panel_visible() {
            return false;
        }
        let rescrolled = self.view_state.row_shortcuts_visible && self.synchronize_visible_rows(tx);
        let revealed = self.advance_command_hold(tx) || rescrolled;
        assert!(self.state().panel_visible(), "only a shown panel polls");
        assert!(self.state.is_some(), "the state is present");
        revealed
    }
}
