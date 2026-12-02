use launcher_core::launcher_navigation::LauncherView;
use launcher_core::view_state::{ActionPanelView, ViewState};

pub const LISTBOX_ROLE: &str = "listbox";
pub const OPTION_ROLE: &str = "option";
pub const ROOT_ROW_KEY_PREFIX: &str = "root_row_";
pub const ROOT_OPTION_KEY_PREFIX: &str = "root_option_";
pub const CLIPBOARD_OPTION_KEY_PREFIX: &str = "clipboard_option_";
pub const ACTION_OPTION_KEY_PREFIX: &str = "action_row_";

#[must_use]
pub fn root_option_key(projection: &ViewState, row_index: usize) -> String {
    assert!(row_index < projection.rows.len(), "the option is a row");
    let prefix = if projection.rows[row_index].calculation.is_some() {
        ROOT_ROW_KEY_PREFIX
    } else {
        ROOT_OPTION_KEY_PREFIX
    };
    let key = format!("{prefix}{row_index}");
    assert!(key.len() > prefix.len(), "an option key names its row");
    key
}

#[must_use]
pub fn clipboard_option_key(row_index: usize) -> String {
    let key = format!("{CLIPBOARD_OPTION_KEY_PREFIX}{row_index}");
    assert!(
        key.starts_with(CLIPBOARD_OPTION_KEY_PREFIX),
        "a clipboard option key"
    );
    assert!(
        key.len() > CLIPBOARD_OPTION_KEY_PREFIX.len(),
        "the key names its row"
    );
    key
}

#[must_use]
pub fn action_option_key(index: usize) -> String {
    let key = format!("{ACTION_OPTION_KEY_PREFIX}{index}");
    assert!(
        key.starts_with(ACTION_OPTION_KEY_PREFIX),
        "an action option key"
    );
    assert!(
        key.len() > ACTION_OPTION_KEY_PREFIX.len(),
        "the key names its row"
    );
    key
}

#[must_use]
pub fn active_option_key(projection: &ViewState) -> String {
    let key = match (projection.view, projection.selection) {
        (_, None) | (LauncherView::EmojiPicker, Some(_)) => String::new(),
        (_, Some(index)) if index >= projection.rows.len() => String::new(),
        (LauncherView::Root | LauncherView::Setup, Some(index)) => {
            root_option_key(projection, index)
        }
        (LauncherView::ClipboardHistory, Some(index)) => clipboard_option_key(index),
    };
    assert!(
        key.is_empty() || projection.selection.is_some(),
        "an active option is the selection"
    );
    assert!(!key.contains(' '), "a key is one word");
    key
}

#[must_use]
pub fn active_action_key(panel: &ActionPanelView) -> String {
    let key = panel
        .selection
        .filter(|index| *index < panel.rows.len())
        .map_or_else(String::new, action_option_key);
    assert!(
        key.is_empty() || panel.selection.is_some(),
        "an active action is the selection"
    );
    assert!(!key.contains(' '), "a key is one word");
    key
}
