use crate::shell::data_directory::{DataDirectory, value_or_report};
use crate::shell::launcher_shell::LauncherShell;
use crate::shell::secure_input_observation::observe_secure_input;
use crate::shell::system_services::{PasteboardContent, accessibility_trusted, write_pasteboard};
use rune_launcher::model::diagnostics_report::{
    APPLICATION_VERSION, CRASH_REPORT_CANDIDATE_COUNT_MAX, CRASH_REPORT_DIRECTORY,
    CRASH_REPORT_LINE_COUNT, CrashReportExcerpt, DIAGNOSTIC_EVENT_LINE_COUNT, DiagnosticsReport,
    EVENT_LOG_FILE_NAME, PREVIOUS_EVENT_LOG_FILE_NAME, build_number, diagnostics_text, first_lines,
    last_event_lines, newest_crash_report, version_text,
};
use std::ffi::{CStr, c_char, c_void};
use std::path::Path;

pub const SYSTEM_VALUE_BYTE_COUNT_MAX: usize = 256;

unsafe extern "C" {
    fn sysctlbyname(
        name: *const c_char,
        value: *mut c_void,
        length: *mut usize,
        new_value: *mut c_void,
        new_length: usize,
    ) -> i32;
}

fn system_text(name: &CStr) -> Option<String> {
    let mut buffer = [0_u8; SYSTEM_VALUE_BYTE_COUNT_MAX];
    let mut length = buffer.len();
    let status = unsafe {
        sysctlbyname(
            name.as_ptr(),
            buffer.as_mut_ptr().cast(),
            &raw mut length,
            std::ptr::null_mut(),
            0,
        )
    };
    if status != 0 || length == 0 || length > buffer.len() {
        return None;
    }
    let text = String::from_utf8_lossy(&buffer[..length])
        .trim_end_matches('\0')
        .trim()
        .to_owned();
    assert!(
        text.len() <= SYSTEM_VALUE_BYTE_COUNT_MAX,
        "the value is bounded"
    );
    assert!(!name.is_empty(), "a system value has a name");
    Some(text)
}

pub fn process_translated() -> bool {
    let mut value: i32 = 0;
    let mut length = std::mem::size_of::<i32>();
    let status = unsafe {
        sysctlbyname(
            c"sysctl.proc_translated".as_ptr(),
            (&raw mut value).cast(),
            &raw mut length,
            std::ptr::null_mut(),
            0,
        )
    };
    let translated = status == 0 && value == 1;
    assert!(
        length <= std::mem::size_of::<i32>(),
        "the value is an integer"
    );
    assert!(!translated || status == 0, "a translation is read");
    translated
}

pub fn macos_version() -> String {
    let product = system_text(c"kern.osproductversion").unwrap_or_else(|| "unknown".to_owned());
    let build = system_text(c"kern.osversion").unwrap_or_else(|| "unknown".to_owned());
    let text = format!("{product} ({build})");
    assert!(!text.is_empty(), "a version has text");
    assert!(!text.contains('\n'), "a version is one line");
    text
}

pub fn application_version_text() -> String {
    let text = version_text(APPLICATION_VERSION, build_number());
    assert!(!text.is_empty(), "a version has text");
    assert!(text.starts_with(APPLICATION_VERSION), "the version leads");
    text
}

fn event_lines(data_directory: &DataDirectory) -> Vec<String> {
    let read =
        |name: &str| DataDirectory::read_text(&data_directory.file(name)).unwrap_or_default();
    let lines = last_event_lines(
        &read(PREVIOUS_EVENT_LOG_FILE_NAME),
        &read(EVENT_LOG_FILE_NAME),
        DIAGNOSTIC_EVENT_LINE_COUNT,
    );
    assert!(
        lines.len() <= DIAGNOSTIC_EVENT_LINE_COUNT,
        "the lines are bounded"
    );
    assert!(
        data_directory.root.is_absolute(),
        "the data directory is absolute"
    );
    lines
}

fn modified_seconds(entry: &std::fs::DirEntry) -> u64 {
    let path = entry.path();
    let modified = entry.metadata().and_then(|metadata| metadata.modified());
    let seconds = value_or_report(modified, "read the modification time of", &path)
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |duration| duration.as_secs());
    assert!(seconds < u64::MAX, "a time is bounded");
    assert!(entry.path().is_absolute(), "an entry path is absolute");
    seconds
}

fn crash_report(home: &Path) -> Option<CrashReportExcerpt> {
    assert!(home.is_absolute(), "the home directory is absolute");
    let directory = home.join(CRASH_REPORT_DIRECTORY);
    let entries = value_or_report(
        std::fs::read_dir(&directory),
        "list the crash reports in",
        &directory,
    )?;
    let candidates: Vec<(String, u64)> = entries
        .take(CRASH_REPORT_CANDIDATE_COUNT_MAX)
        .filter_map(Result::ok)
        .filter_map(|entry| {
            Some((
                entry.file_name().into_string().ok()?,
                modified_seconds(&entry),
            ))
        })
        .collect();
    let name = newest_crash_report(&candidates)?;
    let text = DataDirectory::read_text(&directory.join(&name))?;
    let excerpt = CrashReportExcerpt {
        lines: first_lines(&text, CRASH_REPORT_LINE_COUNT),
        name,
    };
    assert!(
        excerpt.lines.len() <= CRASH_REPORT_LINE_COUNT,
        "the excerpt is bounded"
    );
    assert!(!excerpt.name.is_empty(), "a report has a name");
    Some(excerpt)
}

impl LauncherShell {
    pub fn diagnostics_report(&self) -> DiagnosticsReport {
        let observation = self.observe_setup();
        let home = Path::new(&self.home_directory);
        let report = DiagnosticsReport {
            version: application_version_text(),
            macos_version: macos_version(),
            architecture: std::env::consts::ARCH.to_owned(),
            translated: process_translated(),
            hotkey_chord: observation.hotkey.chord,
            hotkey_registered: observation.hotkey.registered,
            accessibility_trusted: accessibility_trusted(false),
            secure_input: observe_secure_input(),
            data_directory: self.data_directory.root.display().to_string(),
            event_lines: event_lines(&self.data_directory),
            crash_report: if home.is_absolute() {
                crash_report(home)
            } else {
                None
            },
        };
        assert!(!report.hotkey_chord.is_empty(), "a hotkey has a chord");
        assert!(!report.version.is_empty(), "a version has text");
        report
    }

    pub fn copy_diagnostics(&self) -> bool {
        let text = diagnostics_text(&self.diagnostics_report());
        let copied = write_pasteboard(&PasteboardContent::Text(text.clone()));
        assert!(!text.is_empty(), "the diagnostics have text");
        assert!(
            text.ends_with('\n'),
            "the diagnostics end with a line break"
        );
        copied
    }
}
