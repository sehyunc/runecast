use rune_launcher::model::reveal_gate::{RevealEffect, RevealEvent, RevealGate, RevealPhase};

fn shown_gate() -> RevealGate {
    let mut gate = RevealGate::default();
    assert_eq!(
        gate.step(RevealEvent::ChangedContentShown),
        RevealEffect::ConcealContent
    );
    gate
}

#[test]
fn a_changed_show_conceals_the_content_until_a_later_frame_reaches_the_screen() {
    let mut gate = shown_gate();
    assert_eq!(
        gate.step(RevealEvent::FramePresented {
            sequence: 4,
            reached_screen: true
        }),
        RevealEffect::Nothing,
        "a frame encoded before the show does not open the gate"
    );
    assert_eq!(
        gate.step(RevealEvent::FrameEncoded { sequence: 5 }),
        RevealEffect::Nothing
    );
    assert_eq!(
        gate.step(RevealEvent::FrameEncoded { sequence: 6 }),
        RevealEffect::Nothing
    );
    assert_eq!(
        gate.phase,
        RevealPhase::AwaitingPresentedFrame { sequence: 5 }
    );
    assert_eq!(
        gate.step(RevealEvent::FramePresented {
            sequence: 4,
            reached_screen: true
        }),
        RevealEffect::Nothing
    );
    assert_eq!(
        gate.step(RevealEvent::FramePresented {
            sequence: 5,
            reached_screen: false
        }),
        RevealEffect::Nothing,
        "a frame the system skipped does not open the gate"
    );
    assert_eq!(
        gate.step(RevealEvent::FramePresented {
            sequence: 6,
            reached_screen: true
        }),
        RevealEffect::RevealContent
    );
    assert!(gate.is_open());
    assert_eq!(
        gate.step(RevealEvent::FramePresented {
            sequence: 7,
            reached_screen: true
        }),
        RevealEffect::Nothing
    );
}

#[test]
fn the_deadline_of_the_current_show_opens_the_gate() {
    let mut gate = shown_gate();
    let first = gate.generation;
    assert_eq!(
        gate.step(RevealEvent::PanelHidden),
        RevealEffect::RevealContent
    );
    assert_eq!(
        gate.step(RevealEvent::ChangedContentShown),
        RevealEffect::ConcealContent
    );
    assert_eq!(
        gate.step(RevealEvent::DeadlinePassed { generation: first }),
        RevealEffect::Nothing,
        "the deadline of an earlier show is stale"
    );
    let current = gate.generation;
    assert_eq!(
        gate.step(RevealEvent::DeadlinePassed {
            generation: current
        }),
        RevealEffect::RevealContent
    );
    assert_eq!(
        gate.step(RevealEvent::DeadlinePassed {
            generation: current
        }),
        RevealEffect::Nothing
    );
}

#[test]
fn a_hide_opens_the_gate_and_an_open_gate_ignores_frames() {
    let mut gate = RevealGate::default();
    assert_eq!(gate.step(RevealEvent::PanelHidden), RevealEffect::Nothing);
    assert_eq!(
        gate.step(RevealEvent::FrameEncoded { sequence: 1 }),
        RevealEffect::Nothing
    );
    assert!(gate.is_open());
    let mut concealed = shown_gate();
    assert_eq!(
        concealed.step(RevealEvent::ChangedContentShown),
        RevealEffect::Nothing,
        "a second show keeps the content concealed"
    );
    assert_eq!(
        concealed.step(RevealEvent::PanelHidden),
        RevealEffect::RevealContent
    );
}
