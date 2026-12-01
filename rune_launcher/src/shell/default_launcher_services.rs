use crate::shell::command_hotkey_registration::application_path_for_bundle_identifier;
use crate::shell::event_log::record_event;
use crate::shell::launcher_shell::LauncherShell;
use crate::shell::setup_services::spotlight_shortcut_enabled;
use launcher_core::default_launcher::DefaultLauncherObservation;
use launcher_core::setup_checklist::{SPOTLIGHT_CHORD, spotlight_holds_chord};
use objc2::msg_send;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, NSObject};
use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_foundation::{NSString, NSURL};
use rune::Tx;
use rune_launcher::model::default_launcher_switch::{
    LauncherSwitchSystem, restore_raycast, switch_to_runecast,
};
use rune_launcher::model::launcher_settings::LauncherSettings;
use rune_launcher::model::setup_policy::RAYCAST_BUNDLE_IDENTIFIER;
use std::time::Duration;

pub const RAYCAST_EXIT_POLL_MILLISECONDS: u64 = 50;
pub const RAYCAST_EXIT_POLL_COUNT_MAX: usize = 100;
pub const APPLE_SCRIPT_ERROR_NUMBER_KEY: &str = "NSAppleScriptErrorNumber";
pub const APPLE_SCRIPT_UNKNOWN_ERROR: i64 = -1;
pub const RUNNING_RAYCAST_COUNT_MAX: usize = 16;

unsafe extern "C" {
    fn kill(process: i32, signal: i32) -> i32;
}

fn process_exists(process: i32) -> bool {
    assert!(process > 0, "a process has an identifier");
    let exists = unsafe { kill(process, 0) } == 0;
    assert!(process < i32::MAX, "a process identifier is bounded");
    exists
}

fn running_raycast_processes() -> Vec<Retained<NSRunningApplication>> {
    let running = NSRunningApplication::runningApplicationsWithBundleIdentifier(
        &NSString::from_str(RAYCAST_BUNDLE_IDENTIFIER),
    );
    let applications: Vec<Retained<NSRunningApplication>> =
        running.iter().take(RUNNING_RAYCAST_COUNT_MAX).collect();
    assert!(
        applications.len() <= RUNNING_RAYCAST_COUNT_MAX,
        "the running copies are few"
    );
    assert!(running.count() < usize::MAX, "the list is finite");
    applications
}

pub fn quit_running_raycast() -> Option<bool> {
    let applications = running_raycast_processes();
    if applications.is_empty() {
        return None;
    }
    let processes: Vec<i32> = applications
        .iter()
        .map(|application| {
            let process: i32 = unsafe { msg_send![&**application, processIdentifier] };
            process
        })
        .filter(|process| *process > 0)
        .collect();
    for application in &applications {
        application.terminate();
    }
    let interval = Duration::from_millis(RAYCAST_EXIT_POLL_MILLISECONDS);
    for _ in 0..RAYCAST_EXIT_POLL_COUNT_MAX {
        if processes.iter().all(|process| !process_exists(*process)) {
            break;
        }
        std::thread::sleep(interval);
    }
    let exited = processes.iter().all(|process| !process_exists(*process));
    assert!(!applications.is_empty(), "a quit needs a running copy");
    assert!(processes.len() <= applications.len(), "one process each");
    Some(exited)
}

fn apple_script_error_number(error: Option<&NSObject>) -> i64 {
    let Some(error) = error else {
        return APPLE_SCRIPT_UNKNOWN_ERROR;
    };
    let key = NSString::from_str(APPLE_SCRIPT_ERROR_NUMBER_KEY);
    let number: Option<Retained<NSObject>> = unsafe { msg_send![error, objectForKey: &*key] };
    let code = number.map_or(APPLE_SCRIPT_UNKNOWN_ERROR, |number| {
        let value: isize = unsafe { msg_send![&*number, integerValue] };
        i64::try_from(value).unwrap_or(APPLE_SCRIPT_UNKNOWN_ERROR)
    });
    assert!(key.length() > 0, "the key has text");
    assert!(code != 0, "an error has a nonzero number");
    code
}

pub fn run_apple_script(source: &str) -> Result<String, i64> {
    assert!(!source.is_empty(), "a script has text");
    let class = AnyClass::get(c"NSAppleScript").ok_or(APPLE_SCRIPT_UNKNOWN_ERROR)?;
    let text = NSString::from_str(source);
    let allocated: Allocated<NSObject> = unsafe { msg_send![class, alloc] };
    let script: Option<Retained<NSObject>> =
        unsafe { msg_send![allocated, initWithSource: &*text] };
    let script = script.ok_or(APPLE_SCRIPT_UNKNOWN_ERROR)?;
    let mut error: Option<Retained<NSObject>> = None;
    let descriptor: Option<Retained<NSObject>> =
        unsafe { msg_send![&*script, executeAndReturnError: &mut error] };
    let result = match descriptor {
        Some(descriptor) => {
            let value: Option<Retained<NSString>> = unsafe { msg_send![&*descriptor, stringValue] };
            Ok(value.map(|value| value.to_string()).unwrap_or_default())
        }
        None => Err(apple_script_error_number(error.as_deref())),
    };
    assert!(text.length() > 0, "the script has text");
    assert!(
        result.as_ref().is_ok() || result != Err(0),
        "an error has a number"
    );
    result
}

pub struct ShellLauncherSwitch<'shell, 'transaction> {
    pub shell: &'shell mut LauncherShell,
    pub tx: &'transaction mut Tx,
}

impl LauncherSwitchSystem for ShellLauncherSwitch<'_, '_> {
    fn raycast_path(&mut self) -> Option<String> {
        let path = application_path_for_bundle_identifier(RAYCAST_BUNDLE_IDENTIFIER);
        assert!(
            path.as_ref().is_none_or(|path| path.starts_with('/')),
            "an application path is absolute"
        );
        assert!(
            !RAYCAST_BUNDLE_IDENTIFIER.is_empty(),
            "Raycast has an identifier"
        );
        path
    }

    fn quit_raycast(&mut self) -> Option<bool> {
        let quit = quit_running_raycast();
        record_event(
            &mut self.shell.event_log,
            "default_launcher_step",
            &format!("step=quit_raycast result={quit:?}").to_ascii_lowercase(),
        );
        assert!(self.shell.state.is_some(), "the state is present");
        assert!(
            !RAYCAST_BUNDLE_IDENTIFIER.is_empty(),
            "Raycast has an identifier"
        );
        quit
    }

    fn run_login_item_script(&mut self, script: &str) -> Result<String, i64> {
        assert!(
            script.contains("System Events"),
            "the script addresses System Events"
        );
        let result = run_apple_script(script);
        assert!(result != Err(0), "an error has a number");
        record_event(
            &mut self.shell.event_log,
            "default_launcher_step",
            &format!("step=raycast_login_item result={result:?}").to_ascii_lowercase(),
        );
        result
    }

    fn write_settings(&mut self, settings: &LauncherSettings) -> bool {
        assert!(!settings.hotkey.is_empty(), "the settings name a hotkey");
        let written = self.shell.write_settings_file(settings);
        if written {
            self.shell.reload_settings_if_changed(self.tx);
        }
        assert!(self.shell.state.is_some(), "the state is present");
        written
    }

    fn registered_hotkey(&mut self) -> Option<String> {
        let chord = self
            .shell
            .settings
            .hotkey
            .as_ref()
            .map(|hotkey| hotkey.chord.clone());
        assert!(
            chord.as_ref().is_none_or(|chord| !chord.is_empty()),
            "a registered hotkey has a chord"
        );
        assert!(self.shell.state.is_some(), "the state is present");
        chord
    }

    fn open_application(&mut self, path: &str) -> bool {
        assert!(path.starts_with('/'), "an application path is absolute");
        let url = NSURL::fileURLWithPath(&NSString::from_str(path));
        let opened = NSWorkspace::sharedWorkspace().openURL(&url);
        assert!(url.isFileURL(), "the application is a file");
        opened
    }
}

impl LauncherShell {
    pub fn observe_default_launcher(&self) -> DefaultLauncherObservation {
        let observation = DefaultLauncherObservation {
            raycast_installed: application_path_for_bundle_identifier(RAYCAST_BUNDLE_IDENTIFIER)
                .is_some(),
            spotlight_holds_command_space: spotlight_holds_chord(
                SPOTLIGHT_CHORD,
                spotlight_shortcut_enabled(),
            ),
            report: self.settings.default_launcher_report,
        };
        assert!(
            observation.report == self.settings.default_launcher_report,
            "the last report is shown"
        );
        assert!(!SPOTLIGHT_CHORD.is_empty(), "Spotlight has a chord");
        observation
    }

    pub fn make_default_launcher(&mut self, tx: &mut Tx) -> bool {
        let current = self.current_persisted_settings();
        let report = switch_to_runecast(&mut ShellLauncherSwitch { shell: self, tx }, &current);
        self.settings.default_launcher_report = Some(report);
        record_event(
            &mut self.event_log,
            "default_launcher_switched",
            &format!(
                "raycast_quit={:?} raycast_login_item={} hotkey_registered={} start_at_login={}",
                report.raycast_quit,
                report
                    .raycast_login_item
                    .map_or("skipped", |removal| removal.name()),
                report.hotkey_registered,
                report.start_at_login
            )
            .to_ascii_lowercase(),
        );
        assert!(
            self.settings.default_launcher_report.is_some(),
            "the report is kept"
        );
        assert!(self.state.is_some(), "the state is present");
        report.hotkey_registered
    }

    pub fn restore_previous_launcher(&mut self, tx: &mut Tx) -> bool {
        let current = self.current_persisted_settings();
        let report = restore_raycast(&mut ShellLauncherSwitch { shell: self, tx }, &current);
        self.settings.default_launcher_report = None;
        record_event(
            &mut self.event_log,
            "default_launcher_restored",
            &format!(
                "settings_written={} raycast_login_item={:?} raycast_opened={:?}",
                report.settings_written, report.raycast_login_item, report.raycast_opened
            )
            .to_ascii_lowercase(),
        );
        assert!(
            self.settings.default_launcher_report.is_none(),
            "the report is cleared"
        );
        assert!(self.state.is_some(), "the state is present");
        report.settings_written
    }
}
