pub const SYSTEM_BLINK_ON_SECONDS: f64 = 0.5;
pub const SYSTEM_BLINK_OFF_SECONDS: f64 = 0.5;
pub const BLINK_FADE_SECONDS: f64 = 0.15;
pub const BLINK_FRAME_SECONDS: f64 = 1.0 / 60.0;
pub const BLINK_PERIOD_MILLISECONDS_MIN: f64 = 100.0;
pub const BLINK_PERIOD_MILLISECONDS_MAX: f64 = 10_000.0;
const _: () = assert!(
    BLINK_FADE_SECONDS * 2.0 < SYSTEM_BLINK_ON_SECONDS,
    "a fade leaves a steady part of the phase"
);
const _: () = assert!(
    BLINK_PERIOD_MILLISECONDS_MIN / 1_000.0 > BLINK_FADE_SECONDS / 2.0,
    "the shortest phase still holds a fade"
);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CaretBlinkTiming {
    pub on_seconds: f64,
    pub off_seconds: f64,
    pub fade_seconds: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CaretPhase {
    pub opacity: f32,
    pub seconds_to_next_change: f64,
}

fn period_seconds(milliseconds: Option<f64>, default_seconds: f64) -> f64 {
    let seconds = milliseconds
        .filter(|value| value.is_finite())
        .filter(|value| {
            (BLINK_PERIOD_MILLISECONDS_MIN..=BLINK_PERIOD_MILLISECONDS_MAX).contains(value)
        })
        .map_or(default_seconds, |value| value / 1_000.0);
    assert!(seconds > 0.0, "a blink phase has a length");
    assert!(seconds.is_finite(), "a blink phase is finite");
    seconds
}

fn smooth_step(fraction: f64) -> f64 {
    let clamped = fraction.clamp(0.0, 1.0);
    let eased = clamped * clamped * (3.0 - 2.0 * clamped);
    assert!((0.0..=1.0).contains(&eased), "an eased value is a fraction");
    assert!(eased <= 1.0, "an eased value stays below one");
    eased
}

fn opacity_of(level: f64) -> f32 {
    assert!((0.0..=1.0).contains(&level), "an opacity is a fraction");
    let opacity = format!("{level:.3}")
        .parse::<f32>()
        .expect("a formatted opacity parses");
    assert!(
        (0.0..=1.0).contains(&opacity),
        "a rounded opacity is a fraction"
    );
    opacity
}

impl CaretBlinkTiming {
    pub const SYSTEM_DEFAULT: CaretBlinkTiming = CaretBlinkTiming {
        on_seconds: SYSTEM_BLINK_ON_SECONDS,
        off_seconds: SYSTEM_BLINK_OFF_SECONDS,
        fade_seconds: BLINK_FADE_SECONDS,
    };

    #[must_use]
    pub fn from_user_defaults(
        on_milliseconds: Option<f64>,
        off_milliseconds: Option<f64>,
    ) -> CaretBlinkTiming {
        let on_seconds = period_seconds(on_milliseconds, SYSTEM_BLINK_ON_SECONDS);
        let off_seconds = period_seconds(off_milliseconds, SYSTEM_BLINK_OFF_SECONDS);
        let timing = CaretBlinkTiming {
            on_seconds,
            off_seconds,
            fade_seconds: BLINK_FADE_SECONDS
                .min(on_seconds / 2.0)
                .min(off_seconds / 2.0),
        };
        assert!(timing.fade_seconds > 0.0, "a blink fades");
        assert!(
            timing.fade_seconds * 2.0 <= timing.on_seconds.min(timing.off_seconds),
            "a fade fits its phase"
        );
        timing
    }

    #[must_use]
    pub fn phase(self, seconds_since_restart: f64) -> CaretPhase {
        assert!(
            seconds_since_restart.is_finite(),
            "the elapsed time is finite"
        );
        let elapsed = seconds_since_restart.max(0.0);
        let period = self.on_seconds + self.off_seconds;
        let (level, until_change) = if elapsed < self.on_seconds {
            (1.0, self.on_seconds - elapsed)
        } else {
            let cycle = (elapsed - self.on_seconds) % period;
            let fade_in_end = self.off_seconds + self.fade_seconds;
            if cycle < self.fade_seconds {
                (
                    1.0 - smooth_step(cycle / self.fade_seconds),
                    BLINK_FRAME_SECONDS,
                )
            } else if cycle < self.off_seconds {
                (0.0, self.off_seconds - cycle)
            } else if cycle < fade_in_end {
                let fraction = (cycle - self.off_seconds) / self.fade_seconds;
                (smooth_step(fraction), BLINK_FRAME_SECONDS)
            } else {
                (1.0, period - cycle)
            }
        };
        let phase = CaretPhase {
            opacity: opacity_of(level),
            seconds_to_next_change: until_change.clamp(BLINK_FRAME_SECONDS / 4.0, period),
        };
        assert!(
            phase.seconds_to_next_change > 0.0,
            "the next change is ahead"
        );
        assert!(
            elapsed >= self.on_seconds || phase.opacity >= 1.0,
            "the caret is solid right after a restart"
        );
        phase
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_caret_is_solid_after_a_restart_and_then_blinks() {
        let timing = CaretBlinkTiming::SYSTEM_DEFAULT;
        assert!(timing.phase(0.0).opacity >= 1.0);
        assert!(timing.phase(0.49).opacity >= 1.0);
        assert!(timing.phase(0.8).opacity <= 0.0);
        assert!(timing.phase(1.3).opacity >= 1.0);
        let fading = timing.phase(0.5 + BLINK_FADE_SECONDS / 2.0).opacity;
        assert!(fading > 0.0 && fading < 1.0);
    }

    #[test]
    fn the_user_defaults_override_the_periods() {
        let timing = CaretBlinkTiming::from_user_defaults(Some(200.0), Some(1_000.0));
        assert!((timing.on_seconds - 0.2).abs() < 1e-9);
        assert!((timing.off_seconds - 1.0).abs() < 1e-9);
        assert!((timing.fade_seconds - 0.1).abs() < 1e-9);
        let fallback = CaretBlinkTiming::from_user_defaults(Some(-5.0), None);
        assert_eq!(fallback, CaretBlinkTiming::SYSTEM_DEFAULT);
    }

    #[test]
    fn a_steady_phase_waits_until_its_end() {
        let timing = CaretBlinkTiming::SYSTEM_DEFAULT;
        let phase = timing.phase(0.1);
        assert!((phase.seconds_to_next_change - 0.4).abs() < 1e-9);
        let off = timing.phase(0.8);
        assert!((off.seconds_to_next_change - 0.2).abs() < 1e-9);
    }
}
