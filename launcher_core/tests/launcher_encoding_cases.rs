use launcher_core::clipboard::{ContentKind, HistoryEntry};
use launcher_core::clipboard_presentation::{
    CalendarDate, calendar_date, clock_text, clock_time, copied_text, day_title, local_day_number,
};
use launcher_core::launcher_catalog::{application_subtitle, favorite_titles};
use launcher_core::launcher_reducer::apply;
use launcher_core::launcher_state::{
    Environment, HideReason, KeyInput, LauncherConfiguration, LauncherEffect, LauncherEvent,
    LauncherState, PasteboardContent,
};
use launcher_core::view_state::{data_summary, view_state};
use launcher_core::view_state_encoding::{transition_json, view_state_json};

const WALL_SECONDS: i64 = 1_800_000_000;
const ENVIRONMENT: Environment = Environment {
    wall_seconds: WALL_SECONDS,
    uptime_seconds: 100.0,
    utc_offset_seconds: 0,
};

#[test]
fn the_view_state_document_names_every_field() {
    let state = LauncherState::new(LauncherConfiguration::standard());
    let text = view_state_json(&view_state(&state, &ENVIRONMENT));
    for name in [
        "\"panel_visible\":false",
        "\"view\":\"root\"",
        "\"query\":\"\"",
        "\"placeholder\":\"Search for apps or commands...\"",
        "\"filter_title\":null",
        concat!(
            "\"section_header\":{\"title\":\"Commands\",\"count\":null,",
            "\"count_is_lower_bound\":false,\"text\":\"Commands\"}"
        ),
        "\"sections\":[{\"header\":{\"title\":\"Commands\"",
        "\"query_selected\":false",
        "\"kind\":\"command\"",
        "\"icon\":\"command:clipboard_history\"",
        "\"calculation\":null",
        "\"selection\":0",
        "\"grid_columns\":0",
        "\"clipboard_detail\":null",
        "\"primary_action_title\":\"Open Command\"",
        "\"command\":null",
        "\"key_caps\":[\"\u{2318}\",\"K\"]",
    ] {
        assert!(text.contains(name), "the document contains {name}: {text}");
    }
}

#[test]
fn the_transition_document_lists_the_effects_in_order() {
    let state = LauncherState::new(LauncherConfiguration::standard());
    let (state, _) = apply(
        state,
        LauncherEvent::Key(KeyInput::QueryText("say \"hi\"\t".to_owned())),
        &ENVIRONMENT,
    );
    let effects = [
        LauncherEffect::ShowPanel,
        LauncherEffect::HidePanel(HideReason::ResignKey),
        LauncherEffect::WritePasteboard(PasteboardContent::Text("a\u{1}".to_owned())),
        LauncherEffect::WritePasteboard(PasteboardContent::ClipboardEntry(HistoryEntry {
            digest: 3,
            kind: ContentKind::Png,
            captured_seconds: 1,
            source: String::new(),
            preview: "Image (1x1)".to_owned(),
            byte_count: 0,
            copy_count: 1,
            first_captured_seconds: 0,
        })),
        LauncherEffect::PostPaste,
        LauncherEffect::ScanApplications,
    ];
    let text = transition_json(
        &effects,
        &data_summary(&state),
        &view_state(&state, &ENVIRONMENT),
    );
    let expected = "{\"version\":1,\"effects\":[{\"type\":\"show_panel\"},\
        {\"type\":\"hide_panel\",\"reason\":\"resign_key\"},\
        {\"type\":\"write_pasteboard\",\"content\":{\"kind\":\"text\",\"text\":\"a\\u0001\"}},\
        {\"type\":\"write_pasteboard\",\"content\":{\"kind\":\"clipboard_entry\",\
        \"digest\":\"0000000000000003\",\"content_code\":3,\"content_kind\":\"PNG Image\",\
        \"payload_extension\":\"png\",\"preview\":\"Image (1x1)\"}},\
        {\"type\":\"post_paste\"},{\"type\":\"scan_applications\"}],\
        \"data_summary\":{\"application_count\":0,\"catalog_item_count\":2,\
        \"clipboard_entry_count\":0,\"usage_record_count\":0,\
        \"favorite_count\":0,\"catalog_update_pending\":false},\"view_state\":{";
    assert!(text.starts_with(expected), "{text}");
    assert!(text.contains("\"query\":\"say \\\"hi\\\"\\t\""), "{text}");
}

#[test]
fn day_numbers_and_dates_follow_the_civil_calendar() {
    assert_eq!(
        calendar_date(0),
        CalendarDate {
            year: 1970,
            month: 1,
            day: 1
        }
    );
    assert_eq!(
        calendar_date(local_day_number(WALL_SECONDS, 0)),
        CalendarDate {
            year: 2027,
            month: 1,
            day: 15
        }
    );
    assert_eq!(
        calendar_date(local_day_number(951_782_400, 0)),
        CalendarDate {
            year: 2000,
            month: 2,
            day: 29
        }
    );
    assert_eq!(local_day_number(-1, 0), -1);
    assert_eq!(
        local_day_number(WALL_SECONDS, -9 * 3600),
        local_day_number(WALL_SECONDS, 0) - 1
    );
}

#[test]
fn copy_times_use_the_local_offset_and_a_twelve_hour_clock() {
    assert_eq!(clock_text(clock_time(0, 0)), "12:00:00 AM");
    assert_eq!(clock_text(clock_time(12 * 3600 + 5, 0)), "12:00:05 PM");
    assert_eq!(clock_text(clock_time(WALL_SECONDS, 3600)), "9:00:00 AM");
    assert_eq!(day_title(WALL_SECONDS, WALL_SECONDS, 0), "Today");
    assert_eq!(
        day_title(WALL_SECONDS - 86_400, WALL_SECONDS, 0),
        "Yesterday"
    );
    assert_eq!(
        day_title(WALL_SECONDS - 9 * 3600, WALL_SECONDS, 0),
        "Yesterday"
    );
    assert_eq!(
        day_title(WALL_SECONDS - 9 * 3600, WALL_SECONDS, 3600),
        "Today"
    );
    assert_eq!(
        day_title(WALL_SECONDS - 5 * 86_400, WALL_SECONDS, 0),
        "January 10, 2027"
    );
    assert_eq!(
        copied_text(WALL_SECONDS, WALL_SECONDS, 0),
        "Today at 8:00:00 AM"
    );
}

#[test]
fn the_favorites_file_holds_six_titles_at_most() {
    assert!(favorite_titles(None).is_empty());
    assert_eq!(favorite_titles(Some("Safari\n")), ["Safari"]);
    assert_eq!(
        application_subtitle("Safari", "/Applications/Safari.app"),
        ""
    );
    assert_eq!(
        application_subtitle("Terminal", "/System/Applications/Utilities/Terminal.app"),
        ""
    );
    assert_eq!(
        application_subtitle("Tool", "/Users/a/Applications/Tool.app"),
        ""
    );
    assert_eq!(
        application_subtitle("Finder", "/System/Library/CoreServices/Finder.app"),
        "/System/Library/CoreServices/Finder.app"
    );
    assert_eq!(
        application_subtitle(
            "Simulator",
            "/Library/Developer/Tools/Sample Kit.app/Contents/Applications/Simulator.app"
        ),
        "/Library/Developer/Tools/Sample Kit.app/Contents/Applications/Simulator.app"
    );
    assert_eq!(
        application_subtitle("Tool", "/Users/a/Downloads/Tool.app"),
        "/Users/a/Downloads/Tool.app"
    );
    assert_eq!(
        application_subtitle("Siri", "/System/Applications/Siri AI.app"),
        "/System/Applications/Siri AI.app"
    );
    assert_eq!(
        application_subtitle(
            "Recents",
            "/System/Library/CoreServices/Finder.app/Contents/Applications/All My Files.app"
        ),
        "/System/Library/CoreServices/Finder.app/Contents/Applications/All My Files.app"
    );
    let text = "a\n\n b \nc\nd\ne\nf\ng\n";
    assert_eq!(favorite_titles(Some(text)), ["a", "b", "c", "d", "e", "f"]);
}
