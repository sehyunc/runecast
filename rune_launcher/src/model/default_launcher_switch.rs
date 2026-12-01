use crate::model::catalog::applescript_string;
use crate::model::launch_options::DEFAULT_HOTKEY;
use crate::model::launcher_settings::{LauncherSettings, SettingsSource};
use launcher_core::default_launcher::{DefaultLauncherReport, LoginItemRemoval};
use launcher_core::setup_checklist::SPOTLIGHT_CHORD;

pub const RAYCAST_LOGIN_ITEM_NAME: &str = "Raycast";
pub const APPLE_EVENT_NOT_PERMITTED_ERROR: i64 = -1743;
pub const APPLE_EVENT_USER_CANCELED_ERROR: i64 = -128;
pub const LOGIN_ITEM_REMOVED_RESULT: &str = "removed";
pub const LOGIN_ITEM_ABSENT_RESULT: &str = "absent";
pub const LOGIN_ITEM_ADDED_RESULT: &str = "added";
pub const LOGIN_ITEM_PRESENT_RESULT: &str = "present";

pub trait LauncherSwitchSystem {
    fn raycast_path(&mut self) -> Option<String>;
    fn quit_raycast(&mut self) -> Option<bool>;
    fn run_login_item_script(&mut self, script: &str) -> Result<String, i64>;
    fn write_settings(&mut self, settings: &LauncherSettings) -> bool;
    fn registered_hotkey(&mut self) -> Option<String>;
    fn open_application(&mut self, path: &str) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RestoreReport {
    pub raycast_login_item: Option<Result<bool, i64>>,
    pub raycast_opened: Option<bool>,
    pub settings_written: bool,
}

#[must_use]
pub fn login_item_removal_script(name: &str) -> String {
    assert!(!name.is_empty(), "a login item has a name");
    let literal = applescript_string(name);
    let script = format!(
        "tell application \"System Events\"\n\
         \tif not (exists login item {literal}) then return \"{LOGIN_ITEM_ABSENT_RESULT}\"\n\
         \tdelete (every login item whose name is {literal})\n\
         \treturn \"{LOGIN_ITEM_REMOVED_RESULT}\"\n\
         end tell"
    );
    assert!(
        script.contains("System Events"),
        "System Events owns login items"
    );
    assert!(script.contains(&literal), "the script names the item");
    script
}

#[must_use]
pub fn login_item_restore_script(name: &str, path: &str) -> String {
    assert!(!name.is_empty(), "a login item has a name");
    assert!(path.starts_with('/'), "a login item has an absolute path");
    let name_literal = applescript_string(name);
    let path_literal = applescript_string(path);
    let script = format!(
        "tell application \"System Events\"\n\
         \tif (exists login item {name_literal}) then return \"{LOGIN_ITEM_PRESENT_RESULT}\"\n\
         \tmake login item at end with properties {{path:{path_literal}, hidden:false}}\n\
         \treturn \"{LOGIN_ITEM_ADDED_RESULT}\"\n\
         end tell"
    );
    assert!(script.contains(&path_literal), "the script names the path");
    assert!(
        script.starts_with("tell"),
        "the script talks to System Events"
    );
    script
}

#[must_use]
pub fn login_item_removal(result: &Result<String, i64>) -> LoginItemRemoval {
    let removal = match result {
        Ok(text) if text == LOGIN_ITEM_REMOVED_RESULT => LoginItemRemoval::Removed,
        Ok(text) if text == LOGIN_ITEM_ABSENT_RESULT => LoginItemRemoval::Absent,
        Err(code)
            if *code == APPLE_EVENT_NOT_PERMITTED_ERROR
                || *code == APPLE_EVENT_USER_CANCELED_ERROR =>
        {
            LoginItemRemoval::Denied
        }
        Ok(_) | Err(_) => LoginItemRemoval::Failed,
    };
    assert!(
        removal != LoginItemRemoval::Denied || result.is_err(),
        "a denial is an error"
    );
    assert!(
        removal != LoginItemRemoval::Removed || result.is_ok(),
        "a removal succeeds"
    );
    removal
}

#[must_use]
pub fn settings_for_default_launcher(current: &LauncherSettings) -> LauncherSettings {
    let settings = LauncherSettings {
        source: SettingsSource::File,
        hotkey: SPOTLIGHT_CHORD.to_owned(),
        starts_at_login: true,
        ..current.clone()
    };
    assert_eq!(settings.hotkey, SPOTLIGHT_CHORD, "Runecast takes cmd+space");
    assert_eq!(
        settings.favorites, current.favorites,
        "the favorites are kept"
    );
    settings
}

#[must_use]
pub fn settings_for_restore(current: &LauncherSettings) -> LauncherSettings {
    let settings = LauncherSettings {
        source: SettingsSource::File,
        hotkey: DEFAULT_HOTKEY.to_owned(),
        starts_at_login: false,
        ..current.clone()
    };
    assert_eq!(
        settings.hotkey, DEFAULT_HOTKEY,
        "Runecast returns to alt+space"
    );
    assert!(!settings.starts_at_login, "Raycast starts at login again");
    settings
}

pub fn switch_to_runecast(
    system: &mut impl LauncherSwitchSystem,
    current: &LauncherSettings,
) -> DefaultLauncherReport {
    let raycast = system.raycast_path();
    let raycast_quit = raycast.as_ref().and_then(|_| system.quit_raycast());
    let raycast_login_item = raycast.as_ref().map(|_| {
        login_item_removal(
            &system.run_login_item_script(&login_item_removal_script(RAYCAST_LOGIN_ITEM_NAME)),
        )
    });
    let target = settings_for_default_launcher(current);
    let written = system.write_settings(&target);
    let hotkey_registered =
        written && system.registered_hotkey().as_deref() == Some(SPOTLIGHT_CHORD);
    let reverted = written && !hotkey_registered && {
        let previous = LauncherSettings {
            hotkey: current.hotkey.clone(),
            ..target.clone()
        };
        system.write_settings(&previous)
    };
    let report = DefaultLauncherReport {
        raycast_quit,
        raycast_login_item,
        hotkey_registered,
        start_at_login: hotkey_registered || reverted,
    };
    assert!(
        raycast.is_some() || report.raycast_login_item.is_none(),
        "only an installed Raycast has a login item step"
    );
    assert!(
        !report.hotkey_registered || written,
        "a registration follows a write"
    );
    report
}

pub fn restore_raycast(
    system: &mut impl LauncherSwitchSystem,
    current: &LauncherSettings,
) -> RestoreReport {
    let settings_written = system.write_settings(&settings_for_restore(current));
    let raycast = system.raycast_path();
    let raycast_login_item = raycast.as_ref().map(|path| {
        system
            .run_login_item_script(&login_item_restore_script(RAYCAST_LOGIN_ITEM_NAME, path))
            .map(|text| text == LOGIN_ITEM_ADDED_RESULT)
    });
    let raycast_opened = raycast.as_ref().map(|path| system.open_application(path));
    let report = RestoreReport {
        raycast_login_item,
        raycast_opened,
        settings_written,
    };
    assert_eq!(
        report.raycast_login_item.is_some(),
        report.raycast_opened.is_some(),
        "an installed Raycast gets both steps"
    );
    assert!(
        raycast.is_some() || report.raycast_opened.is_none(),
        "only Raycast opens"
    );
    report
}
