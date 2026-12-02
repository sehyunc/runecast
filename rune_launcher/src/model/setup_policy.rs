use crate::model::launcher_settings::{LauncherSettings, SettingsSource};
use crate::model::login_item_policy::LoginItemStatus;
use launcher_core::setup_checklist::LoginItemState;

pub const ACCESSIBILITY_SETTINGS_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";
pub const KEYBOARD_SHORTCUTS_SETTINGS_URL: &str =
    "x-apple.systempreferences:com.apple.preference.keyboard?Shortcuts";
pub const LOGIN_ITEMS_SETTINGS_URL: &str =
    "x-apple.systempreferences:com.apple.LoginItems-Settings.extension";
pub const RAYCAST_BUNDLE_IDENTIFIER: &str = "com.raycast.macos";
pub const SYMBOLIC_HOTKEY_DOMAIN: &str = "com.apple.symbolichotkeys";
pub const SYMBOLIC_HOTKEYS_KEY: &str = "AppleSymbolicHotKeys";
pub const SPOTLIGHT_SYMBOLIC_HOTKEY_IDENTIFIER: &str = "64";
pub const SYMBOLIC_HOTKEY_ENABLED_KEY: &str = "enabled";
pub const SETUP_PRESENTATION_FILE_NAME: &str = "setup_presented";
pub const UNKNOWN_HOTKEY_HOLDER: &str = "Another application or another launcher copy";
pub const HOTKEY_HOLDER_LENGTH_MAX: usize = 64;

#[must_use]
pub fn login_item_state(bundle_managed: bool, status: Option<LoginItemStatus>) -> LoginItemState {
    let state = match status.filter(|_| bundle_managed) {
        None => LoginItemState::Unavailable,
        Some(LoginItemStatus::Enabled) => LoginItemState::Enabled,
        Some(LoginItemStatus::RequiresApproval) => LoginItemState::RequiresApproval,
        Some(LoginItemStatus::NotRegistered | LoginItemStatus::NotFound) => {
            LoginItemState::NotRegistered
        }
    };
    assert!(
        bundle_managed || state == LoginItemState::Unavailable,
        "only a bundle has a login item"
    );
    assert!(
        status.is_some() || state == LoginItemState::Unavailable,
        "a missing service is unavailable"
    );
    state
}

#[must_use]
pub fn persisted_settings(settings: &LauncherSettings, effective_hotkey: &str) -> LauncherSettings {
    assert!(!effective_hotkey.is_empty(), "a hotkey has a chord");
    let hotkey = if settings.source == SettingsSource::File {
        settings.hotkey.clone()
    } else {
        effective_hotkey.to_owned()
    };
    let persisted = LauncherSettings {
        source: SettingsSource::File,
        hotkey,
        ..settings.clone()
    };
    assert_eq!(persisted.source, SettingsSource::File, "a file holds them");
    assert_eq!(
        persisted.starts_at_login, settings.starts_at_login,
        "the login choice is kept"
    );
    persisted
}

#[must_use]
pub fn hotkey_conflict_message(chord: &str) -> (String, String) {
    assert!(!chord.is_empty(), "a hotkey has a chord");
    let message = format!("Raycast may hold the hotkey {chord}");
    let detail = format!(
        "Raycast is running. When Raycast and Runecast use the same hotkey, only one of them \
         opens. Change the Raycast hotkey in the Raycast settings, or set another \"hotkey\" in \
         the Runecast settings file. The current Runecast hotkey is {chord}."
    );
    assert!(message.contains(chord), "the message names the chord");
    assert!(!detail.contains('\0'), "the detail is a C string");
    (message, detail)
}

#[must_use]
pub fn hotkey_holder(owner: Option<&str>) -> String {
    let holder = owner
        .map(str::trim)
        .filter(|name| !name.is_empty() && name.len() <= HOTKEY_HOLDER_LENGTH_MAX)
        .map_or_else(|| UNKNOWN_HOTKEY_HOLDER.to_owned(), str::to_owned);
    assert!(!holder.is_empty(), "a holder has a name");
    assert!(
        holder.len() <= HOTKEY_HOLDER_LENGTH_MAX.max(UNKNOWN_HOTKEY_HOLDER.len()),
        "a holder name is short"
    );
    holder
}
