use launcher_core::default_launcher::{DefaultLauncherReport, LoginItemRemoval};
use rune_launcher::model::default_launcher_switch::{
    APPLE_EVENT_NOT_PERMITTED_ERROR, LOGIN_ITEM_ABSENT_RESULT, LOGIN_ITEM_REMOVED_RESULT,
    LauncherSwitchSystem, RestoreReport, login_item_removal, login_item_removal_script,
    login_item_restore_script, restore_raycast, switch_to_runecast,
};
use rune_launcher::model::launcher_settings::{
    LauncherSettings, read_settings, settings_file_text,
};

const RAYCAST: &str = "/Applications/Raycast.app";

struct FakeSystem {
    raycast: Option<String>,
    raycast_running: bool,
    script_result: Result<String, i64>,
    available_chords: Vec<String>,
    registered: Option<String>,
    written: Vec<LauncherSettings>,
    scripts: Vec<String>,
    opened: Vec<String>,
}

impl FakeSystem {
    fn new(raycast: bool, script_result: Result<String, i64>, available: &[&str]) -> FakeSystem {
        FakeSystem {
            raycast: raycast.then(|| RAYCAST.to_owned()),
            raycast_running: raycast,
            script_result,
            available_chords: available.iter().map(|chord| (*chord).to_owned()).collect(),
            registered: Some("alt+space".to_owned()),
            written: Vec::new(),
            scripts: Vec::new(),
            opened: Vec::new(),
        }
    }
}

impl LauncherSwitchSystem for FakeSystem {
    fn raycast_path(&mut self) -> Option<String> {
        self.raycast.clone()
    }

    fn quit_raycast(&mut self) -> Option<bool> {
        let running = self.raycast_running;
        self.raycast_running = false;
        running.then_some(true)
    }

    fn run_login_item_script(&mut self, script: &str) -> Result<String, i64> {
        self.scripts.push(script.to_owned());
        self.script_result.clone()
    }

    fn write_settings(&mut self, settings: &LauncherSettings) -> bool {
        let text = settings_file_text(settings);
        let reading = read_settings(Some(text.as_bytes()));
        assert!(reading.diagnostics.is_empty());
        if self.available_chords.contains(&settings.hotkey) {
            self.registered = Some(settings.hotkey.clone());
        }
        self.written.push(reading.settings);
        true
    }

    fn registered_hotkey(&mut self) -> Option<String> {
        self.registered.clone()
    }

    fn open_application(&mut self, path: &str) -> bool {
        self.opened.push(path.to_owned());
        true
    }
}

fn current() -> LauncherSettings {
    LauncherSettings {
        favorites: Some(vec!["Safari".to_owned()]),
        ..LauncherSettings::file_defaults()
    }
}

#[test]
fn the_switch_quits_raycast_removes_its_login_item_and_takes_command_space() {
    let mut system = FakeSystem::new(
        true,
        Ok(LOGIN_ITEM_REMOVED_RESULT.to_owned()),
        &["alt+space", "cmd+space"],
    );
    let report = switch_to_runecast(&mut system, &current());
    assert_eq!(
        report,
        DefaultLauncherReport {
            raycast_quit: Some(true),
            raycast_login_item: Some(LoginItemRemoval::Removed),
            hotkey_registered: true,
            start_at_login: true,
        }
    );
    assert!(!system.raycast_running);
    assert_eq!(system.written.len(), 1);
    assert_eq!(system.written[0].hotkey, "cmd+space");
    assert!(system.written[0].starts_at_login);
    assert_eq!(system.written[0].favorites, current().favorites);
    assert!(system.scripts[0].contains("delete (every login item whose name is \"Raycast\")"));
}

#[test]
fn a_held_command_space_keeps_the_previous_hotkey_and_a_denial_continues() {
    let mut system = FakeSystem::new(true, Err(APPLE_EVENT_NOT_PERMITTED_ERROR), &["alt+space"]);
    let report = switch_to_runecast(&mut system, &current());
    assert_eq!(report.raycast_login_item, Some(LoginItemRemoval::Denied));
    assert!(!report.hotkey_registered);
    assert!(report.start_at_login);
    assert_eq!(system.written.len(), 2);
    assert_eq!(system.written[1].hotkey, "alt+space");
    assert!(system.written[1].starts_at_login);
    assert_eq!(system.registered.as_deref(), Some("alt+space"));
}

#[test]
fn without_raycast_only_the_hotkey_and_the_login_change() {
    let mut system = FakeSystem::new(false, Ok(String::new()), &["alt+space", "cmd+space"]);
    let report = switch_to_runecast(&mut system, &current());
    assert_eq!(report.raycast_quit, None);
    assert_eq!(report.raycast_login_item, None);
    assert!(report.hotkey_registered);
    assert!(system.scripts.is_empty());
    let latest = system.written[0].clone();
    let restored = restore_raycast(&mut system, &latest);
    assert_eq!(
        restored,
        RestoreReport {
            raycast_login_item: None,
            raycast_opened: None,
            settings_written: true,
        }
    );
    assert!(system.opened.is_empty());
}

#[test]
fn the_restore_returns_alt_space_and_brings_raycast_back() {
    let mut system = FakeSystem::new(true, Ok("added".to_owned()), &["alt+space", "cmd+space"]);
    let switched = switch_to_runecast(&mut system, &current());
    assert!(switched.hotkey_registered);
    let latest = system.written.last().cloned().expect("a file is written");
    let restored = restore_raycast(&mut system, &latest);
    assert_eq!(restored.raycast_login_item, Some(Ok(true)));
    assert_eq!(restored.raycast_opened, Some(true));
    let last = system.written.last().expect("a file is written");
    assert_eq!(last.hotkey, "alt+space");
    assert!(!last.starts_at_login);
    assert_eq!(system.opened, [RAYCAST]);
    assert!(
        system
            .scripts
            .last()
            .is_some_and(|script| script.contains("make login item"))
    );
}

#[test]
fn script_results_map_to_removal_outcomes() {
    assert_eq!(
        login_item_removal(&Ok(LOGIN_ITEM_ABSENT_RESULT.to_owned())),
        LoginItemRemoval::Absent
    );
    assert_eq!(login_item_removal(&Err(-128)), LoginItemRemoval::Denied);
    assert_eq!(login_item_removal(&Err(-1728)), LoginItemRemoval::Failed);
    assert_eq!(
        login_item_removal(&Ok("other".to_owned())),
        LoginItemRemoval::Failed
    );
    let quoted = login_item_removal_script("Ray\"cast");
    assert!(quoted.contains("\"Ray\\\"cast\""));
    assert!(
        login_item_restore_script("Raycast", RAYCAST)
            .contains("path:\"/Applications/Raycast.app\"")
    );
}
