use launcher_core::frecency::UsageTable;
use launcher_core::launcher_catalog::{
    ApplicationRecord, CatalogItem, CatalogItemKind, catalog_entries, catalog_items,
};
use launcher_core::ranking::{CatalogEntry, catalog_entry, parse_catalog, rank};
use launcher_core::text_matching::{MatchTier, match_tier, searchable_name, split_words};

const FIXED_NOW_SECONDS: i64 = 1_800_000_000;

const APPLICATION_TITLES: [&str; 64] = [
    "Clock",
    "Activity Monitor",
    "App Store",
    "Apps",
    "AirPort Utility",
    "Audio MIDI Setup",
    "Automator",
    "Bluetooth File Exchange",
    "Books",
    "Calculator",
    "Calendar",
    "Chess",
    "Clipboard History",
    "ColorSync Utility",
    "Console",
    "Contacts",
    "Dictionary",
    "Digital Color Meter",
    "Disk Utility",
    "FaceTime",
    "Find My",
    "Finder",
    "Font Book",
    "Freeform",
    "Screen Sharing",
    "Script Editor",
    "Time Machine",
    "Grapher",
    "Home",
    "Image Capture",
    "Image Playground",
    "Journal",
    "Keychain Access",
    "Mail",
    "Maps",
    "Messages",
    "Migration Assistant",
    "Mission Control",
    "Music",
    "News",
    "Notes",
    "Voice Memos",
    "Passwords",
    "Phone",
    "Photo Booth",
    "Photos",
    "Podcasts",
    "Preview",
    "QuickTime Player",
    "Reminders",
    "Safari",
    "Screenshot",
    "Search Emoji & Symbols",
    "Shortcuts",
    "Stocks",
    "Stickies",
    "System Information",
    "System Settings",
    "Sample Editor (Nightly)",
    "Terminal",
    "TextEdit",
    "Tips",
    "VoiceOver Utility",
    "Weather",
];

const SUITE_EXPECTATIONS: [(&str, &str); 23] = [
    ("safari", "Safari"),
    ("system settings", "System Settings"),
    ("activity monitor", "Activity Monitor"),
    ("time machine", "Time Machine"),
    ("voice memos", "Voice Memos"),
    ("weather", "Weather"),
    ("script editor", "Script Editor"),
    ("saf", "Safari"),
    ("term", "Terminal"),
    ("sto", "Stocks"),
    ("gr", "Grapher"),
    ("pre", "Preview"),
    ("calc", "Calculator"),
    ("vu", "VoiceOver Utility"),
    ("dcm", "Digital Color Meter"),
    ("qtp", "QuickTime Player"),
    ("du", "Disk Utility"),
    ("fb", "Font Book"),
    ("monitor", "Activity Monitor"),
    ("player", "QuickTime Player"),
    ("sample editor", "Sample Editor (Nightly)"),
    ("TEXTEDIT", "TextEdit"),
    ("Clipboard History", "Clipboard History"),
];

const TYPO_EXPECTATIONS: [(&str, &str); 3] = [
    ("safri", "Safari"),
    ("weathr", "Weather"),
    ("termnal", "Terminal"),
];

fn fixed_catalog() -> Vec<CatalogEntry> {
    APPLICATION_TITLES
        .iter()
        .map(|title| catalog_entry(title, &format!("/Applications/{title}.app")))
        .collect()
}

fn first_title(catalog: &[CatalogEntry], query: &str, usage: &UsageTable) -> Option<String> {
    rank(catalog, query, usage, FIXED_NOW_SECONDS, 10)
        .first()
        .map(|ranked| catalog[ranked.index].title.clone())
}

#[test]
fn suite_queries_rank_the_expected_application_first() {
    let catalog = fixed_catalog();
    let usage = UsageTable::new();
    for (query, expected) in SUITE_EXPECTATIONS {
        let first = first_title(&catalog, query, &usage);
        assert_eq!(first.as_deref(), Some(expected), "query `{query}`");
    }
}

#[test]
fn typo_queries_rank_the_expected_application_first() {
    let catalog = fixed_catalog();
    let usage = UsageTable::new();
    for (query, expected) in TYPO_EXPECTATIONS {
        let first = first_title(&catalog, query, &usage);
        assert_eq!(first.as_deref(), Some(expected), "query `{query}`");
    }
}

#[test]
fn every_prefix_of_a_full_name_keeps_the_application_in_the_results() {
    let catalog = fixed_catalog();
    let usage = UsageTable::new();
    for title in APPLICATION_TITLES {
        let characters: Vec<char> = title.chars().collect();
        for length in 1..=characters.len() {
            let query: String = characters[..length].iter().collect();
            if query.trim().is_empty() {
                continue;
            }
            let ranked = rank(&catalog, &query, &usage, FIXED_NOW_SECONDS, catalog.len());
            let found = ranked.iter().any(|item| catalog[item.index].title == title);
            assert!(found, "prefix `{query}` of `{title}`");
        }
    }
}

#[test]
fn frecency_breaks_ties_inside_one_tier() {
    let catalog = fixed_catalog();
    let mut usage = UsageTable::new();
    assert_eq!(
        first_title(&catalog, "pho", &usage).as_deref(),
        Some("Phone")
    );
    for offset in 0..3 {
        assert!(usage.record_launch("/Applications/Photos.app", FIXED_NOW_SECONDS - offset));
    }
    assert_eq!(
        first_title(&catalog, "pho", &usage).as_deref(),
        Some("Photos")
    );
}

#[test]
fn frecency_never_lifts_a_worse_tier() {
    let catalog = fixed_catalog();
    let mut usage = UsageTable::new();
    for offset in 0..50 {
        assert!(usage.record_launch("/Applications/Stocks.app", FIXED_NOW_SECONDS - offset));
    }
    assert_eq!(
        first_title(&catalog, "safari", &usage).as_deref(),
        Some("Safari")
    );
}

#[test]
fn the_empty_query_and_a_nonsense_query_match_nothing() {
    let catalog = fixed_catalog();
    let usage = UsageTable::new();
    assert!(rank(&catalog, "", &usage, FIXED_NOW_SECONDS, 10).is_empty());
    assert!(rank(&catalog, "   ", &usage, FIXED_NOW_SECONDS, 10).is_empty());
    assert!(rank(&catalog, "zqxjv", &usage, FIXED_NOW_SECONDS, 10).is_empty());
}

#[test]
fn word_splitting_handles_camel_case_digits_and_punctuation() {
    assert_eq!(split_words("QuickTime Player"), ["quick", "time", "player"]);
    assert_eq!(split_words("2Factor Codes"), ["2", "factor", "codes"]);
    assert_eq!(split_words("HTMLEditor"), ["html", "editor"]);
    assert_eq!(
        split_words("Sample V2 (Nightly)"),
        ["sample", "v2", "nightly"]
    );
    assert_eq!(
        split_words("Search Emoji & Symbols"),
        ["search", "emoji", "symbols"]
    );
}

#[test]
fn match_tiers_follow_the_documented_order() {
    let name = searchable_name("Digital Color Meter");
    assert_eq!(
        match_tier("digital color meter", &name),
        Some(MatchTier::ExactName)
    );
    assert_eq!(match_tier("dcm", &name), Some(MatchTier::ExactInitials));
    assert_eq!(match_tier("digi", &name), Some(MatchTier::NamePrefix));
    assert_eq!(match_tier("col met", &name), Some(MatchTier::WordPrefix));
    assert_eq!(match_tier("dc", &name), Some(MatchTier::InitialsPrefix));
    assert_eq!(match_tier("olor", &name), Some(MatchTier::Substring));
    assert_eq!(match_tier("dgtl", &name), Some(MatchTier::Subsequence));
    assert_eq!(match_tier("xyz", &name), None);
}

#[test]
fn the_catalog_text_form_parses_titles_and_identifiers() {
    let entries = parse_catalog("Safari\t/Applications/Safari.app\n\nbroken\nNotes\tnotes\n");
    let titles: Vec<&str> = entries.iter().map(|entry| entry.title.as_str()).collect();
    assert_eq!(titles, ["Safari", "Notes"]);
    assert_eq!(entries[0].identifier, "/Applications/Safari.app");
}

#[test]
fn usage_tables_round_trip_through_text() {
    let mut usage = UsageTable::new();
    assert!(usage.record_launch("/Applications/Safari.app", FIXED_NOW_SECONDS));
    assert!(usage.record_launch("/Applications/Safari.app", FIXED_NOW_SECONDS + 5));
    assert!(usage.record_launch("/Applications/Notes.app", FIXED_NOW_SECONDS));
    assert!(!usage.record_launch("bad\tidentifier", FIXED_NOW_SECONDS));
    let parsed = UsageTable::parse(&usage.serialize());
    assert_eq!(parsed, usage);
    let record = parsed
        .record("/Applications/Safari.app")
        .expect("the record survives");
    assert_eq!(record.count, 2);
    assert_eq!(record.last_seconds, FIXED_NOW_SECONDS + 5);
}

#[test]
fn usage_scores_decay_with_age() {
    let mut usage = UsageTable::new();
    assert!(usage.record_launch("app", FIXED_NOW_SECONDS));
    let fresh = usage.score("app", FIXED_NOW_SECONDS);
    let week_old = usage.score("app", FIXED_NOW_SECONDS + 7 * 24 * 3600);
    assert!(fresh > week_old);
    assert!((week_old - 0.5).abs() < 1e-9);
    assert!(usage.score("unknown", FIXED_NOW_SECONDS).abs() < f64::EPSILON);
}

fn contested_catalog() -> Vec<CatalogEntry> {
    [
        ("Siri AI", "/System/Applications/Siri AI.app"),
        ("Safari", "/Applications/Safari.app"),
        ("Chess", "/System/Applications/Chess.app"),
        ("Clipboard History", "command:clipboard_history"),
        (
            "Digital Color Meter",
            "/System/Applications/Utilities/Digital Color Meter.app",
        ),
        ("Calculator", "/System/Applications/Calculator.app"),
    ]
    .iter()
    .map(|(title, identifier)| catalog_entry(title, identifier))
    .collect()
}

#[test]
fn a_name_prefix_ranks_before_initials_and_a_command_before_an_application() {
    let catalog = contested_catalog();
    let usage = UsageTable::new();
    assert_eq!(
        first_title(&catalog, "sa", &usage).as_deref(),
        Some("Safari")
    );
    assert_eq!(
        first_title(&catalog, "c", &usage).as_deref(),
        Some("Clipboard History")
    );
    assert_eq!(
        first_title(&catalog, "siri ai", &usage).as_deref(),
        Some("Siri AI")
    );
}

#[test]
fn frequent_use_lifts_a_word_prefix_above_a_name_prefix() {
    let catalog = contested_catalog();
    let mut usage = UsageTable::new();
    assert!(usage.record_launch(
        "/System/Applications/Utilities/Digital Color Meter.app",
        FIXED_NOW_SECONDS - 60
    ));
    assert_eq!(
        first_title(&catalog, "c", &usage).as_deref(),
        Some("Digital Color Meter")
    );
    assert_eq!(
        first_title(&catalog, "chess", &usage).as_deref(),
        Some("Chess")
    );
}

fn record(title: &str, path: &str) -> ApplicationRecord {
    ApplicationRecord {
        title: title.to_owned(),
        path: path.to_owned(),
    }
}

fn application_paths(items: &[CatalogItem]) -> Vec<&str> {
    items
        .iter()
        .filter(|item| matches!(item.kind, CatalogItemKind::Application { .. }))
        .map(CatalogItem::identifier)
        .collect()
}

#[test]
fn a_renamed_bundle_claims_its_display_name_once() {
    let siri = record("Siri", "/System/Applications/Siri.app");
    let siri_ai = record("Siri", "/System/Applications/Siri AI.app");
    for records in [
        [siri.clone(), siri_ai.clone()],
        [siri_ai.clone(), siri.clone()],
    ] {
        let items = catalog_items(&records);
        assert_eq!(
            application_paths(&items),
            ["/System/Applications/Siri AI.app"]
        );
        assert_eq!(items[0].title, "Siri");
        assert_eq!(items[0].subtitle(), "/System/Applications/Siri AI.app");
    }
    let finder = "/System/Library/CoreServices/Finder.app/Contents/Applications";
    let all_my_files = format!("{finder}/All My Files.app");
    let items = catalog_items(&[
        record("Recents", &format!("{finder}/Recents.app")),
        record("Recents", &all_my_files),
        record("Safari", "/Applications/Safari.app"),
        record("Safari", "/Applications/Safari.app"),
    ]);
    assert_eq!(
        application_paths(&items),
        [all_my_files.as_str(), "/Applications/Safari.app"]
    );
    assert_eq!(items[1].subtitle(), "");
}

#[test]
fn the_file_name_of_a_renamed_bundle_is_searchable() {
    let items = catalog_items(&[
        record("Safari", "/Applications/Safari.app"),
        record("Siri", "/System/Applications/Siri AI.app"),
    ]);
    let entries = catalog_entries(&items);
    assert!(entries[0].file_name.is_none());
    assert!(entries[1].file_name.is_some());
    let usage = UsageTable::new();
    let titles: Vec<&str> = rank(&entries, "sa", &usage, FIXED_NOW_SECONDS, 8)
        .iter()
        .map(|ranked| entries[ranked.index].title.as_str())
        .collect();
    assert_eq!(titles[..2], ["Safari", "Siri"]);
    assert_eq!(
        rank(&entries, "siri ai", &usage, FIXED_NOW_SECONDS, 8).len(),
        1
    );
}

#[test]
fn a_settings_pane_with_the_title_of_an_application_is_not_listed() {
    let items = catalog_items(&[
        record(
            "Siri",
            "/System/Library/ExtensionKit/Extensions/SiriPreferenceExtension.appex",
        ),
        record("Siri", "/System/Applications/Siri.app"),
        record(
            "Sound",
            "/System/Library/ExtensionKit/Extensions/Sound.appex",
        ),
    ]);
    let paths: Vec<&str> = items.iter().map(CatalogItem::identifier).collect();
    assert_eq!(
        paths[..2],
        [
            "/System/Applications/Siri.app",
            "/System/Library/ExtensionKit/Extensions/Sound.appex"
        ]
    );
}
