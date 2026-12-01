pub const REVEAL_DEADLINE_MILLISECONDS: u64 = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RevealPhase {
    #[default]
    Open,
    AwaitingEncodedFrame,
    AwaitingPresentedFrame {
        sequence: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealEvent {
    ChangedContentShown,
    FrameEncoded { sequence: u64 },
    FramePresented { sequence: u64, reached_screen: bool },
    DeadlinePassed { generation: u64 },
    PanelHidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealEffect {
    Nothing,
    ConcealContent,
    RevealContent,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RevealGate {
    pub phase: RevealPhase,
    pub generation: u64,
}

impl RevealGate {
    #[must_use]
    pub fn is_open(self) -> bool {
        let open = self.phase == RevealPhase::Open;
        assert!(
            open || self.generation > 0,
            "a closed gate belongs to a counted show"
        );
        assert!(
            !matches!(self.phase, RevealPhase::AwaitingPresentedFrame { .. }) || !open,
            "an awaited frame keeps the gate closed"
        );
        open
    }

    pub fn step(&mut self, event: RevealEvent) -> RevealEffect {
        let was_open = self.is_open();
        let effect = match (self.phase, event) {
            (_, RevealEvent::ChangedContentShown) => {
                self.phase = RevealPhase::AwaitingEncodedFrame;
                self.generation = self.generation.wrapping_add(1).max(1);
                if was_open {
                    RevealEffect::ConcealContent
                } else {
                    RevealEffect::Nothing
                }
            }
            (RevealPhase::AwaitingEncodedFrame, RevealEvent::FrameEncoded { sequence }) => {
                self.phase = RevealPhase::AwaitingPresentedFrame { sequence };
                RevealEffect::Nothing
            }
            (
                RevealPhase::AwaitingPresentedFrame { sequence: awaited },
                RevealEvent::FramePresented {
                    sequence,
                    reached_screen: true,
                },
            ) if sequence >= awaited => self.open(),
            (RevealPhase::Open, _) => RevealEffect::Nothing,
            (_, RevealEvent::DeadlinePassed { generation }) if generation == self.generation => {
                self.open()
            }
            (_, RevealEvent::PanelHidden) => self.open(),
            _ => RevealEffect::Nothing,
        };
        assert!(
            effect != RevealEffect::ConcealContent || !self.is_open(),
            "a concealed panel waits for a frame"
        );
        assert!(
            effect != RevealEffect::RevealContent || (self.is_open() && !was_open),
            "only a closed gate opens"
        );
        effect
    }

    fn open(&mut self) -> RevealEffect {
        assert!(!self.is_open(), "only a closed gate opens");
        self.phase = RevealPhase::Open;
        assert!(self.is_open(), "the gate opens");
        RevealEffect::RevealContent
    }
}
