use crate::shell::application_scanner::bundle_identifier;
use objc2::rc::Retained;
use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_foundation::{NSArray, NSString, NSURL};
use rune_launcher::model::catalog::{information_window_script, settings_pane_url};
use std::io::Write;
use std::process::{Command, Stdio};

pub const RUNNING_APPLICATION_COUNT_MAX: usize = 4096;

fn bundle_path(application: &NSRunningApplication) -> Option<String> {
    let path = application.bundleURL()?.path()?.to_string();
    assert!(!path.contains('\0'), "a path is a C string");
    assert!(path.len() < 65_536, "a bundle path is short");
    path.starts_with('/').then_some(path)
}

fn running_applications() -> Vec<Retained<NSRunningApplication>> {
    let applications: Vec<Retained<NSRunningApplication>> = NSWorkspace::sharedWorkspace()
        .runningApplications()
        .iter()
        .take(RUNNING_APPLICATION_COUNT_MAX)
        .collect();
    assert!(
        applications.len() <= RUNNING_APPLICATION_COUNT_MAX,
        "the running list stays bounded"
    );
    assert!(applications.len() < usize::MAX, "the list is finite");
    applications
}

pub fn running_application_paths() -> Vec<String> {
    let paths: Vec<String> = running_applications()
        .iter()
        .filter_map(|application| bundle_path(application))
        .collect();
    assert!(
        paths.len() <= RUNNING_APPLICATION_COUNT_MAX,
        "the running list stays bounded"
    );
    assert!(
        paths.iter().all(|path| path.starts_with('/')),
        "a bundle path is absolute"
    );
    paths
}

pub fn reveal_in_finder(path: &str) -> bool {
    assert!(path.starts_with('/'), "a revealed path is absolute");
    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    let urls = NSArray::from_retained_slice(&[url]);
    NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&urls);
    assert_eq!(urls.count(), 1, "one item is revealed");
    true
}

pub const PACKAGE_CONTENTS_FOLDER: &str = "Contents";
pub const SCRIPT_RUNNER_PATH: &str = "/usr/bin/osascript";

pub fn package_contents_path(path: &str) -> String {
    assert!(path.starts_with('/'), "a package path is absolute");
    let contents = format!("{}/{PACKAGE_CONTENTS_FOLDER}", path.trim_end_matches('/'));
    assert!(
        contents.ends_with(PACKAGE_CONTENTS_FOLDER),
        "the contents folder ends the path"
    );
    contents
}

pub fn open_settings_pane(path: &str) -> bool {
    assert!(path.starts_with('/'), "a pane path is absolute");
    let url = bundle_identifier(path)
        .and_then(|identifier| settings_pane_url(&identifier))
        .and_then(|text| NSURL::URLWithString(&NSString::from_str(&text)));
    let opened = url.is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url));
    assert!(!path.is_empty(), "a pane has a path");
    opened
}

pub fn open_url(text: &str) -> bool {
    assert!(!text.is_empty(), "a URL has text");
    let url = NSURL::URLWithString(&NSString::from_str(text));
    let opened = url.is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url));
    assert!(text.contains(':'), "a URL has a scheme");
    opened
}

pub fn application_is_running(bundle_identifier: &str) -> bool {
    assert!(!bundle_identifier.is_empty(), "an identifier has text");
    let running = NSRunningApplication::runningApplicationsWithBundleIdentifier(
        &NSString::from_str(bundle_identifier),
    );
    let count = running.count();
    assert!(
        bundle_identifier.contains('.'),
        "an identifier is reverse DNS"
    );
    assert!(count < usize::MAX, "the count is bounded");
    count > 0
}

pub fn show_information_window(path: &str) -> bool {
    assert!(path.starts_with('/'), "an inspected path is absolute");
    let script = information_window_script(path);
    let spawned = std::thread::Builder::new()
        .name("rune_launcher.information_window".to_owned())
        .spawn(move || run_script(&script));
    assert!(path.len() < 65_536, "a bundle path is short");
    spawned.is_ok()
}

fn run_script(script: &str) -> bool {
    let child = Command::new(SCRIPT_RUNNER_PATH)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return false;
    };
    let written = child
        .stdin
        .take()
        .is_some_and(|mut input| input.write_all(script.as_bytes()).is_ok());
    let finished = child.wait().is_ok_and(|status| status.success());
    assert!(!script.is_empty(), "a script has text");
    assert!(child.stdin.is_none(), "the script input is closed");
    written && finished
}

pub fn terminate_application(path: &str) -> bool {
    assert!(
        path.starts_with('/'),
        "a quit application has an absolute path"
    );
    let own_application = NSRunningApplication::currentApplication();
    let mut requested = false;
    for application in running_applications() {
        if application != own_application && bundle_path(&application).as_deref() == Some(path) {
            requested = application.terminate() || requested;
        }
    }
    assert!(!path.is_empty(), "a path names the application");
    requested
}
