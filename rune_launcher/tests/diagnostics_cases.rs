use rune_launcher::model::diagnostics_report::{
    APPLICATION_VERSION, CrashReportExcerpt, DiagnosticsReport, EVENT_LOG_ROTATION_BYTE_COUNT,
    SecureInputHolder, SecureInputObservation, application_name_of_executable, build_number,
    diagnostics_text, first_lines, is_crash_report_name, last_event_lines, newest_crash_report,
    rotation_required, secure_input_text, version_text,
};

fn report() -> DiagnosticsReport {
    DiagnosticsReport {
        version: version_text("0.1.0-beta.1", "57"),
        macos_version: "27.2.1 (26B131)".to_owned(),
        architecture: "aarch64".to_owned(),
        translated: false,
        hotkey_chord: "alt+space".to_owned(),
        hotkey_registered: true,
        accessibility_trusted: false,
        secure_input: SecureInputObservation {
            enabled: false,
            holder: None,
        },
        data_directory: "/Users/friend/Library/Application Support/dev.runecast.app".to_owned(),
        event_lines: vec![
            "10.000\tlaunched\tpid=1 hotkey=alt+space".to_owned(),
            "12.000\thotkey_registration\tstatus=registered".to_owned(),
        ],
        crash_report: None,
    }
}

#[test]
fn the_version_comes_from_the_package_and_the_build_number() {
    assert!(APPLICATION_VERSION.starts_with("0.1.0-beta."));
    assert_eq!(
        version_text("0.1.0-beta.1", "57"),
        "0.1.0-beta.1 (build 57)"
    );
    assert!(!build_number().is_empty());
}

#[test]
fn the_event_log_rotates_at_one_megabyte() {
    assert!(!rotation_required(0, EVENT_LOG_ROTATION_BYTE_COUNT + 10));
    assert!(!rotation_required(EVENT_LOG_ROTATION_BYTE_COUNT - 10, 10));
    assert!(rotation_required(EVENT_LOG_ROTATION_BYTE_COUNT - 10, 11));
    assert!(rotation_required(EVENT_LOG_ROTATION_BYTE_COUNT, 1));
    assert_eq!(EVENT_LOG_ROTATION_BYTE_COUNT, 1_048_576);
}

#[test]
fn the_last_event_lines_span_the_earlier_file() {
    let previous = "1\ta\t\n2\tb\t\n3\tc\t\n";
    let current = "4\td\t\n\n5\te\t\n";
    assert_eq!(
        last_event_lines(previous, current, 3),
        vec!["3\tc\t", "4\td\t", "5\te\t"]
    );
    assert_eq!(last_event_lines("", current, 200).len(), 2);
    assert!(last_event_lines("", "", 200).is_empty());
    assert_eq!(first_lines("a\nb\nc\n", 2), vec!["a", "b"]);
}

#[test]
fn the_newest_runecast_crash_report_is_chosen() {
    let candidates = vec![
        ("runecast-2026-11-29-101010.ips".to_owned(), 100),
        ("runecast-2026-11-30-101010.ips".to_owned(), 200),
        ("Safari-2026-11-30-121212.ips".to_owned(), 300),
        ("runecast.diag".to_owned(), 400),
    ];
    assert_eq!(
        newest_crash_report(&candidates).as_deref(),
        Some("runecast-2026-11-30-101010.ips")
    );
    assert!(is_crash_report_name("runecast_2026-11-30.crash"));
    assert!(!is_crash_report_name("rune_launcher-2026-11-30.ips"));
    assert_eq!(newest_crash_report(&candidates[2..]), None);
}

#[test]
fn the_diagnostics_name_every_field_and_no_clipboard_or_query() {
    let text = diagnostics_text(&report());
    assert!(text.starts_with("Runecast diagnostics\nversion: 0.1.0-beta.1 (build 57)\n"));
    assert!(text.contains("macOS: 27.2.1 (26B131)\n"));
    assert!(text.contains("architecture: aarch64\n"));
    assert!(text.contains("hotkey: alt+space (registered)\n"));
    assert!(text.contains("accessibility: not granted\n"));
    assert!(text.contains("last 200 events of events.tsv (2 lines):\n10.000\tlaunched"));
    assert!(text.ends_with("newest crash report: none\n"));
    assert!(!text.contains("clipboard_history"));
    let translated = DiagnosticsReport {
        translated: true,
        architecture: "x86_64".to_owned(),
        crash_report: Some(CrashReportExcerpt {
            name: "runecast-2026-11-30-101010.ips".to_owned(),
            lines: vec!["{\"app_name\":\"runecast\"}".to_owned()],
        }),
        ..report()
    };
    let text = diagnostics_text(&translated);
    assert!(text.contains("architecture: x86_64 (Rosetta)\n"));
    assert!(text.contains(
        "newest crash report: runecast-2026-11-30-101010.ips (first 60 lines)\n{\"app_name\""
    ));
}

#[test]
fn the_report_names_the_holder_of_secure_event_input() {
    let held = DiagnosticsReport {
        secure_input: SecureInputObservation {
            enabled: true,
            holder: Some(SecureInputHolder {
                process_identifier: 412,
                name: Some("Terminal".to_owned()),
            }),
        },
        ..report()
    };
    assert!(
        diagnostics_text(&held).contains("secure event input: on, held by Terminal (pid 412)\n")
    );
    assert!(diagnostics_text(&report()).contains("secure event input: off\n"));
    let unknown = SecureInputObservation {
        enabled: true,
        holder: None,
    };
    assert_eq!(secure_input_text(&unknown), "on, holder unknown");
}

#[test]
fn the_application_name_is_the_outermost_bundle() {
    assert_eq!(
        application_name_of_executable(
            "/System/Applications/Utilities/Terminal.app/Contents/MacOS/Terminal"
        )
        .as_deref(),
        Some("Terminal")
    );
    assert_eq!(
        application_name_of_executable(
            "/Applications/Safari.app/Contents/Frameworks/Helper.app/Contents/MacOS/Helper"
        )
        .as_deref(),
        Some("Safari")
    );
    assert_eq!(
        application_name_of_executable("/usr/libexec/securityd").as_deref(),
        Some("securityd")
    );
}
