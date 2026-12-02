use crate::action_panel::ROW_SHORTCUT_COUNT;

pub const COMMAND_HOLD_REVEAL_DELAY_SECONDS: f64 = 0.150;
const _: () = assert!(
    COMMAND_HOLD_REVEAL_DELAY_SECONDS > 0.1,
    "the delay outlasts a chord"
);
const _: () = assert!(
    COMMAND_HOLD_REVEAL_DELAY_SECONDS < 0.2,
    "the delay stays below a noticeable pause"
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModifierKey {
    Control,
    Option,
    Shift,
    Command,
}

pub const MODIFIER_KEYS: [ModifierKey; 4] = [
    ModifierKey::Control,
    ModifierKey::Option,
    ModifierKey::Shift,
    ModifierKey::Command,
];

impl ModifierKey {
    #[must_use]
    pub fn name(self) -> &'static str {
        let name = match self {
            ModifierKey::Control => "ctrl",
            ModifierKey::Option => "alt",
            ModifierKey::Shift => "shift",
            ModifierKey::Command => "cmd",
        };
        assert!(!name.is_empty(), "a modifier has a name");
        assert!(name.is_ascii(), "a modifier name is ASCII");
        name
    }

    #[must_use]
    pub fn bit(self) -> u8 {
        let bit: u8 = match self {
            ModifierKey::Control => 1,
            ModifierKey::Option => 2,
            ModifierKey::Shift => 4,
            ModifierKey::Command => 8,
        };
        assert!(bit.is_power_of_two(), "a modifier is one bit");
        assert!(bit <= 8, "four modifiers exist");
        bit
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeldModifiers {
    bits: u8,
}

impl HeldModifiers {
    pub const NONE: HeldModifiers = HeldModifiers { bits: 0 };
    pub const COMMAND: HeldModifiers = HeldModifiers { bits: 8 };

    #[must_use]
    pub fn with(self, key: ModifierKey, held: bool) -> HeldModifiers {
        let bits = if held {
            self.bits | key.bit()
        } else {
            self.bits & !key.bit()
        };
        let next = HeldModifiers { bits };
        assert_eq!(next.holds(key), held, "the key takes its state");
        assert!(next.bits < 16, "four modifiers exist");
        next
    }

    #[must_use]
    pub fn holds(self, key: ModifierKey) -> bool {
        let held = self.bits & key.bit() != 0;
        assert!(self.bits < 16, "four modifiers exist");
        assert!(!held || self.bits != 0, "a held key sets a bit");
        held
    }

    #[must_use]
    pub fn command(self) -> bool {
        self.holds(ModifierKey::Command)
    }

    #[must_use]
    pub fn command_alone(self) -> bool {
        let alone = self == HeldModifiers::COMMAND;
        assert!(!alone || self.command(), "a lone command holds command");
        assert!(
            !alone || !self.holds(ModifierKey::Shift),
            "a lone command holds no shift"
        );
        alone
    }

    #[must_use]
    pub fn name(self) -> String {
        let parts: Vec<&str> = MODIFIER_KEYS
            .iter()
            .filter(|key| self.holds(**key))
            .map(|key| key.name())
            .collect();
        let name = if parts.is_empty() {
            "none".to_owned()
        } else {
            parts.join("+")
        };
        assert!(!name.is_empty(), "a modifier set has a name");
        assert!(name.is_ascii(), "a modifier name is ASCII");
        name
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<HeldModifiers> {
        if name == "none" {
            return Some(HeldModifiers::NONE);
        }
        let mut held = HeldModifiers::NONE;
        for part in name.split('+') {
            let key = MODIFIER_KEYS.iter().find(|key| key.name() == part)?;
            if held.holds(*key) {
                return None;
            }
            held = held.with(*key, true);
        }
        assert!(held != HeldModifiers::NONE, "a named set holds a modifier");
        assert_eq!(held.name().split('+').count(), name.split('+').count());
        Some(held)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowShortcutEvent {
    ModifiersChanged(HeldModifiers),
    UnmappedKeyPressed,
    ListScrolled(VisibleRowSpan),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum CommandHold {
    #[default]
    Released,
    Pending {
        since_uptime_seconds: f64,
    },
    Revealed,
    Interrupted,
}

impl CommandHold {
    #[must_use]
    pub fn after_modifiers(self, held: HeldModifiers, uptime_seconds: f64) -> CommandHold {
        assert!(uptime_seconds.is_finite(), "the uptime is finite");
        let next = if !held.command() {
            CommandHold::Released
        } else if !held.command_alone() {
            CommandHold::Interrupted
        } else if self == CommandHold::Released {
            CommandHold::Pending {
                since_uptime_seconds: uptime_seconds,
            }
        } else {
            self
        };
        assert!(
            held.command() || next == CommandHold::Released,
            "a released command ends the hold"
        );
        assert!(
            held.command_alone() || !next.reveals_shortcuts(),
            "another modifier hides the shortcuts"
        );
        next
    }

    #[must_use]
    pub fn after_clock(self, uptime_seconds: f64) -> CommandHold {
        assert!(uptime_seconds.is_finite(), "the uptime is finite");
        let next = match self.reveal_due_uptime_seconds() {
            Some(due) if uptime_seconds >= due => CommandHold::Revealed,
            _ => self,
        };
        assert!(
            matches!(self, CommandHold::Pending { .. }) || next == self,
            "only a pending hold changes with time"
        );
        assert!(
            next == self || next == CommandHold::Revealed,
            "time only reveals"
        );
        next
    }

    #[must_use]
    pub fn after_key(self) -> CommandHold {
        let next = if self == CommandHold::Released {
            CommandHold::Released
        } else {
            CommandHold::Interrupted
        };
        assert!(!next.reveals_shortcuts(), "a key hides the shortcuts");
        assert!(
            (self == CommandHold::Released) == (next == CommandHold::Released),
            "a key keeps the command key held"
        );
        next
    }

    #[must_use]
    pub fn reveal_due_uptime_seconds(self) -> Option<f64> {
        let due = match self {
            CommandHold::Pending {
                since_uptime_seconds,
            } => Some(since_uptime_seconds + COMMAND_HOLD_REVEAL_DELAY_SECONDS),
            _ => None,
        };
        assert!(due.is_none_or(f64::is_finite), "a due time is finite");
        assert_eq!(
            due.is_some(),
            matches!(self, CommandHold::Pending { .. }),
            "only a pending hold waits"
        );
        due
    }

    #[must_use]
    pub fn reveals_shortcuts(self) -> bool {
        let reveals = self == CommandHold::Revealed;
        assert!(
            !reveals || self.reveal_due_uptime_seconds().is_none(),
            "a revealed hold waits for nothing"
        );
        assert!(
            !reveals || self != CommandHold::Released,
            "a released hold reveals nothing"
        );
        reveals
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisibleRowSpan {
    pub first: usize,
    pub count: usize,
}

impl VisibleRowSpan {
    pub const UNMEASURED: VisibleRowSpan = VisibleRowSpan {
        first: 0,
        count: ROW_SHORTCUT_COUNT,
    };

    #[must_use]
    pub fn shortcut_count(self) -> usize {
        let count = self.count.min(ROW_SHORTCUT_COUNT);
        assert!(count <= ROW_SHORTCUT_COUNT, "nine digits name rows");
        assert!(count <= self.count, "only visible rows have a digit");
        count
    }

    #[must_use]
    pub fn row_of_digit(self, digit: u8) -> Option<usize> {
        let row = usize::from(digit)
            .checked_sub(1)
            .filter(|offset| *offset < self.shortcut_count())
            .map(|offset| self.first + offset);
        assert!(
            row.is_none() || (1..=9).contains(&digit),
            "a row digit is 1 to 9"
        );
        assert!(
            row.is_none_or(|row| row >= self.first),
            "a digit names a visible row"
        );
        row
    }

    #[must_use]
    pub fn digit_of_row(self, row: usize) -> Option<usize> {
        let digit = row
            .checked_sub(self.first)
            .filter(|offset| *offset < self.shortcut_count())
            .map(|offset| offset + 1);
        assert!(
            digit.is_none_or(|digit| (1..=9).contains(&digit)),
            "a digit is 1 to 9"
        );
        assert!(
            digit.is_none() || row >= self.first,
            "a numbered row is visible"
        );
        digit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: f64 = 1_000.0;

    #[test]
    fn a_lone_command_reveals_after_the_delay() {
        let hold = CommandHold::Released.after_modifiers(HeldModifiers::COMMAND, START);
        assert!(!hold.after_clock(START + 0.149).reveals_shortcuts());
        assert!(hold.after_clock(START + 0.150).reveals_shortcuts());
    }

    #[test]
    fn a_key_before_the_delay_keeps_the_shortcuts_hidden_until_release() {
        let hold = CommandHold::Released
            .after_modifiers(HeldModifiers::COMMAND, START)
            .after_key()
            .after_clock(START + 1.0);
        assert_eq!(hold, CommandHold::Interrupted);
        let released = hold.after_modifiers(HeldModifiers::NONE, START + 1.1);
        assert_eq!(released, CommandHold::Released);
    }

    #[test]
    fn another_modifier_hides_the_shortcuts() {
        let shift_command = HeldModifiers::COMMAND.with(ModifierKey::Shift, true);
        let hold = CommandHold::Revealed.after_modifiers(shift_command, START);
        assert_eq!(hold, CommandHold::Interrupted);
        let back = hold.after_modifiers(HeldModifiers::COMMAND, START + 0.5);
        assert_eq!(back.after_clock(START + 2.0), CommandHold::Interrupted);
    }

    #[test]
    fn the_digits_number_only_the_visible_rows() {
        let span = VisibleRowSpan { first: 3, count: 8 };
        assert_eq!(span.row_of_digit(1), Some(3));
        assert_eq!(span.row_of_digit(8), Some(10));
        assert_eq!(span.row_of_digit(9), None);
        assert_eq!(span.row_of_digit(0), None);
        assert_eq!(span.digit_of_row(2), None);
        assert_eq!(span.digit_of_row(10), Some(8));
        assert_eq!(span.digit_of_row(11), None);
        let tall = VisibleRowSpan {
            first: 0,
            count: 14,
        };
        assert_eq!(tall.digit_of_row(9), None);
    }

    #[test]
    fn modifier_names_round_trip() {
        for name in ["none", "cmd", "shift+cmd", "ctrl+alt+shift+cmd"] {
            let held = HeldModifiers::from_name(name).expect("the name is known");
            assert_eq!(held.name(), name);
        }
        assert_eq!(HeldModifiers::from_name("cmd+cmd"), None);
        assert_eq!(HeldModifiers::from_name("fn"), None);
    }
}
