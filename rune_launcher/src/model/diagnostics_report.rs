use crate::model::data_location::{EXECUTABLE_NAME, PRODUCT_NAME};

pub const EVENT_LOG_FILE_NAME: &str = "events.tsv";
pub const PREVIOUS_EVENT_LOG_FILE_NAME: &str = "events.previous.tsv";
pub const EVENT_LOG_ROTATION_BYTE_COUNT: u64 = 1_048_576;
pub const DIAGNOSTIC_EVENT_LINE_COUNT: usize = 200;
pub const CRASH_REPORT_LINE_COUNT: usize = 60;
pub const CRASH_REPORT_DIRECTORY: &str = "Library/Logs/DiagnosticReports";
pub const CRASH_REPORT_EXTENSIONS: [&str; 2] = [".ips", ".crash"];
pub const CRASH_REPORT_CANDIDATE_COUNT_MAX: usize = 10_000;
pub const APPLICATION_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEVELOPMENT_BUILD_NUMBER: &str = "development";

#[must_use]
pub fn build_number() -> &'static str {
    let build = option_env!("RUNECAST_BUILD_NUMBER")
        .filter(|text| !text.trim().is_empty())
        .unwrap_or(DEVELOPMENT_BUILD_NUMBER);
    assert!(!build.is_empty(), "a build has a number");
    assert!(!build.contains('\n'), "a build number is one line");
    build
}

#[must_use]
pub fn version_text(version: &str, build: &str) -> String {
    assert!(!version.is_empty(), "a version has text");
    assert!(!build.is_empty(), "a build has a number");
    let text = format!("{version} (build {build})");
    assert!(text.starts_with(version), "the version leads");
    assert!(!text.contains('\n'), "a version is one line");
    text
}

#[must_use]
pub fn rotation_required(current_byte_count: u64, line_byte_count: u64) -> bool {
    let total = current_byte_count.saturating_add(line_byte_count);
    let required = current_byte_count > 0 && total > EVENT_LOG_ROTATION_BYTE_COUNT;
    assert!(
        !required || current_byte_count > 0,
        "an empty log never rotates"
    );
    assert!(
        required || current_byte_count == 0 || total <= EVENT_LOG_ROTATION_BYTE_COUNT,
        "a full log rotates"
    );
    required
}

#[must_use]
pub fn last_event_lines(previous_text: &str, current_text: &str, count: usize) -> Vec<String> {
    let lines: Vec<&str> = previous_text
        .lines()
        .chain(current_text.lines())
        .filter(|line| !line.trim().is_empty())
        .collect();
    let first = lines.len().saturating_sub(count);
    let kept: Vec<String> = lines[first..]
        .iter()
        .map(|line| (*line).to_owned())
        .collect();
    assert!(kept.len() <= count, "the lines are bounded");
    assert!(
        kept.len() == count || kept.len() == lines.len(),
        "the newest lines are kept"
    );
    kept
}

#[must_use]
pub fn first_lines(text: &str, count: usize) -> Vec<String> {
    let lines: Vec<String> = text.lines().take(count).map(str::to_owned).collect();
    assert!(lines.len() <= count, "the lines are bounded");
    assert!(
        lines.iter().all(|line| !line.contains('\n')),
        "each line is one line"
    );
    lines
}

#[must_use]
pub fn is_crash_report_name(name: &str) -> bool {
    let matches = name.starts_with(EXECUTABLE_NAME)
        && CRASH_REPORT_EXTENSIONS
            .iter()
            .any(|extension| name.ends_with(extension));
    assert!(
        !matches || name.len() > EXECUTABLE_NAME.len(),
        "a report has a suffix"
    );
    assert!(!matches || !name.contains('/'), "a report name is plain");
    matches
}

#[must_use]
pub fn newest_crash_report(candidates: &[(String, u64)]) -> Option<String> {
    let newest = candidates
        .iter()
        .filter(|(name, _)| is_crash_report_name(name))
        .max_by(|left, right| left.1.cmp(&right.1).then_with(|| left.0.cmp(&right.0)))
        .map(|(name, _)| name.clone());
    assert!(
        newest.as_deref().is_none_or(is_crash_report_name),
        "the newest report is a Runecast report"
    );
    assert!(
        newest.is_none() || !candidates.is_empty(),
        "a report comes from the candidates"
    );
    newest
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrashReportExcerpt {
    pub name: String,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticsReport {
    pub version: String,
    pub macos_version: String,
    pub architecture: String,
    pub translated: bool,
    pub hotkey_chord: String,
    pub hotkey_registered: bool,
    pub accessibility_trusted: bool,
    pub data_directory: String,
    pub event_lines: Vec<String>,
    pub crash_report: Option<CrashReportExcerpt>,
}

fn crash_report_section(crash_report: Option<&CrashReportExcerpt>) -> Vec<String> {
    let lines = match crash_report {
        None => vec!["newest crash report: none".to_owned()],
        Some(excerpt) => {
            let mut lines = vec![format!(
                "newest crash report: {} (first {} lines)",
                excerpt.name, CRASH_REPORT_LINE_COUNT
            )];
            lines.extend(excerpt.lines.iter().cloned());
            lines
        }
    };
    assert!(!lines.is_empty(), "the section has a heading");
    assert!(
        lines[0].starts_with("newest crash report"),
        "the heading leads"
    );
    lines
}

#[must_use]
pub fn diagnostics_text(report: &DiagnosticsReport) -> String {
    let registration = if report.hotkey_registered {
        "registered"
    } else {
        "not registered"
    };
    let accessibility = if report.accessibility_trusted {
        "granted"
    } else {
        "not granted"
    };
    let translation = if report.translated { " (Rosetta)" } else { "" };
    let mut lines = vec![
        format!("{PRODUCT_NAME} diagnostics"),
        format!("version: {}", report.version),
        format!("macOS: {}", report.macos_version),
        format!("architecture: {}{translation}", report.architecture),
        format!("hotkey: {} ({registration})", report.hotkey_chord),
        format!("accessibility: {accessibility}"),
        format!("data directory: {}", report.data_directory),
        String::new(),
        format!(
            "last {} events of {EVENT_LOG_FILE_NAME} ({} lines):",
            DIAGNOSTIC_EVENT_LINE_COUNT,
            report.event_lines.len()
        ),
    ];
    lines.extend(report.event_lines.iter().cloned());
    lines.push(String::new());
    lines.extend(crash_report_section(report.crash_report.as_ref()));
    let text = lines.join("\n") + "\n";
    assert!(
        text.starts_with(PRODUCT_NAME),
        "the report names the product"
    );
    assert!(text.ends_with('\n'), "the report ends with a line break");
    text
}
