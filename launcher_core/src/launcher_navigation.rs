pub const POP_TO_ROOT_SECONDS: f64 = 90.0;
pub const CATALOG_REFRESH_SECONDS: f64 = 120.0;
pub const HOTKEY_CLOSE_AFTER_RESIGN_SECONDS: f64 = 0.25;
pub const EMOJI_COLUMNS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LauncherView {
    Root,
    ClipboardHistory,
    EmojiPicker,
    Setup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscapeOutcome {
    HidePanel,
    ReturnToRoot,
    ClearQuery,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyOutcome {
    ShowPanel,
    HidePanel,
    KeepHidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelStatus {
    pub visible: bool,
    pub key: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridDirection {
    Left,
    Right,
    Up,
    Down,
}

impl LauncherView {
    #[must_use]
    pub fn name(self) -> &'static str {
        let name = match self {
            LauncherView::Root => "root",
            LauncherView::ClipboardHistory => "clipboard_history",
            LauncherView::EmojiPicker => "emoji_picker",
            LauncherView::Setup => "setup",
        };
        assert!(!name.is_empty(), "a view has a name");
        assert!(name.is_ascii(), "a view name is ASCII");
        name
    }
}

#[must_use]
pub fn escape_outcome(view: LauncherView, query_is_empty: bool) -> EscapeOutcome {
    let outcome = if !query_is_empty {
        EscapeOutcome::ClearQuery
    } else if view != LauncherView::Root {
        EscapeOutcome::ReturnToRoot
    } else {
        EscapeOutcome::HidePanel
    };
    assert!(
        outcome != EscapeOutcome::HidePanel || view == LauncherView::Root,
        "only the root view hides"
    );
    assert!(
        outcome != EscapeOutcome::ReturnToRoot || query_is_empty,
        "a sub view clears its query before it returns to the root"
    );
    assert!(
        outcome != EscapeOutcome::ClearQuery || !query_is_empty,
        "a clear needs a query"
    );
    outcome
}

#[must_use]
pub fn hotkey_outcome(
    panel: PanelStatus,
    resign_hidden_at_seconds: Option<f64>,
    now_seconds: f64,
) -> HotkeyOutcome {
    let closes_resigned_panel = resign_hidden_at_seconds
        .is_some_and(|hidden_at_seconds| hidden_at_seconds <= now_seconds)
        && !elapsed_at_least(
            resign_hidden_at_seconds,
            now_seconds,
            HOTKEY_CLOSE_AFTER_RESIGN_SECONDS,
        );
    let outcome = if panel.visible {
        HotkeyOutcome::HidePanel
    } else if closes_resigned_panel {
        HotkeyOutcome::KeepHidden
    } else {
        HotkeyOutcome::ShowPanel
    };
    assert_eq!(
        outcome == HotkeyOutcome::HidePanel,
        panel.visible,
        "the hotkey hides exactly a visible panel"
    );
    assert!(
        outcome != HotkeyOutcome::KeepHidden || resign_hidden_at_seconds.is_some(),
        "a hidden panel stays hidden only right after a resign hides it"
    );
    outcome
}

#[must_use]
pub fn hides_on_resign_key(panel: PanelStatus) -> bool {
    let hides = panel.visible && !panel.key;
    if hides {
        assert!(panel.visible, "only a visible panel hides");
        assert!(!panel.key, "a key panel stays visible");
    }
    hides
}

#[must_use]
pub fn elapsed_at_least(since_seconds: Option<f64>, now_seconds: f64, interval: f64) -> bool {
    assert!(now_seconds.is_finite(), "the clock reads a finite time");
    assert!(interval > 0.0, "an interval has a duration");
    let Some(since_seconds) = since_seconds else {
        return false;
    };
    now_seconds - since_seconds >= interval
}

#[must_use]
pub fn resets_on_show(hidden_at_seconds: Option<f64>, now_seconds: f64) -> bool {
    let resets = elapsed_at_least(hidden_at_seconds, now_seconds, POP_TO_ROOT_SECONDS);
    if resets {
        assert!(hidden_at_seconds.is_some(), "a reset needs a hide");
        assert!(
            hidden_at_seconds.is_some_and(|hidden| hidden <= now_seconds),
            "a reset needs time to pass"
        );
    }
    resets
}

#[must_use]
pub fn catalog_is_stale(scanned_at_seconds: Option<f64>, now_seconds: f64) -> bool {
    let stale = scanned_at_seconds.is_none()
        || elapsed_at_least(scanned_at_seconds, now_seconds, CATALOG_REFRESH_SECONDS);
    assert!(
        scanned_at_seconds.is_some() || stale,
        "a catalog that was never scanned is stale"
    );
    assert!(now_seconds.is_finite(), "the clock reads a finite time");
    stale
}

#[must_use]
pub fn moved_selection(current: Option<usize>, offset: isize, count: usize) -> Option<usize> {
    assert!(offset != 0, "a move has a direction");
    if count == 0 {
        return None;
    }
    let start = current.unwrap_or(0).min(count - 1);
    let next = start.saturating_add_signed(offset).min(count - 1);
    assert!(next < count, "the selection stays in the list");
    assert!(
        next.abs_diff(start) <= offset.unsigned_abs(),
        "the selection moves at most the offset"
    );
    Some(next)
}

#[must_use]
pub fn moved_grid_selection(
    current: Option<usize>,
    direction: GridDirection,
    columns: usize,
    count: usize,
) -> Option<usize> {
    assert!(columns > 0, "a grid has columns");
    if count == 0 {
        return None;
    }
    let start = current.unwrap_or(0).min(count - 1);
    let next = match direction {
        GridDirection::Left => start.saturating_sub(1),
        GridDirection::Right => (start + 1).min(count - 1),
        GridDirection::Up => start.checked_sub(columns).unwrap_or(start),
        GridDirection::Down => (start + columns).min(count - 1),
    };
    assert!(next < count, "the selection stays in the grid");
    assert!(
        next.abs_diff(start) <= columns,
        "a move crosses one row at most"
    );
    Some(next)
}
