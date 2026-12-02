use launcher_core::approximate_matching::{
    edit_allowance, prefix_edit_distance, scattered_word_pieces, subsequence_gap_count,
    tolerated_prefix_edits, word_prefix_sequence,
};
use launcher_core::frecency::UsageTable;
use launcher_core::ranking::{CatalogEntry, catalog_entry, location_rank, rank};
use launcher_core::text_matching::{MatchQuality, MatchTier, match_quality, searchable_name};

const FIXED_NOW_SECONDS: i64 = 1_800_000_000;

fn characters(text: &str) -> Vec<char> {
    text.chars().collect()
}

fn synthetic_catalog(titles: &[&str]) -> Vec<CatalogEntry> {
    titles
        .iter()
        .map(|title| catalog_entry(title, &format!("/Applications/{title}.app")))
        .collect()
}

fn ranked_titles(catalog: &[CatalogEntry], query: &str, usage: &UsageTable) -> Vec<String> {
    rank(catalog, query, usage, FIXED_NOW_SECONDS, catalog.len())
        .iter()
        .map(|ranked| catalog[ranked.index].title.clone())
        .collect()
}

fn first_title(catalog: &[CatalogEntry], query: &str) -> Option<String> {
    ranked_titles(catalog, query, &UsageTable::new())
        .into_iter()
        .next()
}

#[test]
fn the_edit_allowance_grows_with_the_query_length() {
    assert_eq!(edit_allowance(3), 0);
    assert_eq!(edit_allowance(4), 1);
    assert_eq!(edit_allowance(7), 1);
    assert_eq!(edit_allowance(8), 2);
    assert_eq!(edit_allowance(20), 2);
}

#[test]
fn prefix_edit_distance_counts_each_kind_of_edit_once() {
    let word = characters("shortcuts");
    assert_eq!(prefix_edit_distance(&characters("shortcuts"), &word), 0);
    assert_eq!(prefix_edit_distance(&characters("short"), &word), 0);
    assert_eq!(prefix_edit_distance(&characters("shortcts"), &word), 1);
    assert_eq!(prefix_edit_distance(&characters("shorttcuts"), &word), 1);
    assert_eq!(prefix_edit_distance(&characters("shertcuts"), &word), 1);
    assert_eq!(prefix_edit_distance(&characters("shrotcuts"), &word), 1);
    assert_eq!(prefix_edit_distance(&characters("shrotcts"), &word), 2);
}

#[test]
fn short_queries_tolerate_no_edit_and_long_queries_tolerate_two() {
    assert_eq!(
        tolerated_prefix_edits(&characters("sfa"), &characters("safari")),
        None
    );
    assert_eq!(
        tolerated_prefix_edits(&characters("safri"), &characters("safari")),
        Some(1)
    );
    assert_eq!(
        tolerated_prefix_edits(&characters("sfrai"), &characters("safari")),
        None
    );
    assert_eq!(
        tolerated_prefix_edits(&characters("calculatr"), &characters("calculator")),
        Some(1)
    );
    assert_eq!(
        tolerated_prefix_edits(&characters("calcualtr"), &characters("calculator")),
        Some(2)
    );
}

#[test]
fn a_word_prefix_sequence_takes_pieces_of_successive_words() {
    let words = vec![characters("activity"), characters("monitor")];
    assert!(word_prefix_sequence(&characters("am"), &words));
    assert!(word_prefix_sequence(&characters("actmon"), &words));
    assert!(word_prefix_sequence(&characters("activitym"), &words));
    assert!(word_prefix_sequence(&characters("mon"), &words));
    assert!(!word_prefix_sequence(&characters("ma"), &words));
    assert!(!word_prefix_sequence(&characters("actx"), &words));
}

#[test]
fn subsequence_gaps_count_the_breaks_between_matched_runs() {
    let haystack = characters("terminal");
    assert_eq!(
        subsequence_gap_count(&characters("term"), &haystack),
        Some(0)
    );
    assert_eq!(
        subsequence_gap_count(&characters("tmn"), &haystack),
        Some(2)
    );
    assert_eq!(subsequence_gap_count(&characters("tx"), &haystack), None);
}

#[test]
fn misspelled_queries_find_the_intended_application() {
    let catalog = synthetic_catalog(&["Safari", "Shortcuts", "Terminal", "Stocks", "Stickies"]);
    assert_eq!(first_title(&catalog, "safri").as_deref(), Some("Safari"));
    assert_eq!(first_title(&catalog, "saafri").as_deref(), Some("Safari"));
    assert_eq!(first_title(&catalog, "sfaari").as_deref(), Some("Safari"));
    assert_eq!(
        first_title(&catalog, "shortcts").as_deref(),
        Some("Shortcuts")
    );
    assert_eq!(
        first_title(&catalog, "shrotcuts").as_deref(),
        Some("Shortcuts")
    );
    assert_eq!(
        first_title(&catalog, "termnal").as_deref(),
        Some("Terminal")
    );
    assert_eq!(
        first_title(&catalog, "temrinal").as_deref(),
        Some("Terminal")
    );
}

#[test]
fn a_typo_match_ranks_below_every_exact_match() {
    let catalog = synthetic_catalog(&["Calendar", "Calculator"]);
    let titles = ranked_titles(&catalog, "calc", &UsageTable::new());
    assert_eq!(titles, ["Calculator", "Calendar"]);
    let name = searchable_name("Calendar");
    assert_eq!(
        match_quality("calc", &name),
        Some(MatchQuality {
            tier: MatchTier::Typo,
            penalty: 1
        })
    );
}

#[test]
fn fewer_edits_rank_first_inside_the_typo_tier() {
    let catalog = synthetic_catalog(&["Workbooks", "Workflow"]);
    let titles = ranked_titles(&catalog, "workbaoks", &UsageTable::new());
    assert_eq!(titles, ["Workbooks"]);
    let near = match_quality("workbokks", &searchable_name("Workbooks"));
    let far = match_quality("workbooxx", &searchable_name("Workbooks"));
    assert!(near < far);
}

#[test]
fn a_misspelled_word_inside_a_multiword_query_still_matches() {
    let catalog = synthetic_catalog(&["Activity Monitor", "System Settings", "System Information"]);
    assert_eq!(
        first_title(&catalog, "system setings").as_deref(),
        Some("System Settings")
    );
    assert_eq!(
        first_title(&catalog, "activty monitor").as_deref(),
        Some("Activity Monitor")
    );
}

#[test]
fn word_initial_acronyms_match_names_with_several_words() {
    let catalog = synthetic_catalog(&["QuickTime Player", "Quick Look", "Photo Booth", "Podcasts"]);
    assert_eq!(
        first_title(&catalog, "qtp").as_deref(),
        Some("QuickTime Player")
    );
    assert_eq!(first_title(&catalog, "pb").as_deref(), Some("Photo Booth"));
    assert_eq!(
        match_quality("qp", &searchable_name("QuickTime Player")).map(|quality| quality.tier),
        Some(MatchTier::WordPrefixSequence)
    );
}

#[test]
fn concatenated_word_prefixes_match_as_an_abbreviation() {
    let catalog = synthetic_catalog(&["Activity Monitor", "Grand Central", "Grapher"]);
    assert_eq!(
        first_title(&catalog, "actmon").as_deref(),
        Some("Activity Monitor")
    );
    assert_eq!(
        first_title(&catalog, "grcen").as_deref(),
        Some("Grand Central")
    );
}

#[test]
fn multiword_queries_match_words_in_order_before_words_in_any_order() {
    let catalog = synthetic_catalog(&["Code Studio", "Studio Code"]);
    let titles = ranked_titles(&catalog, "studio code", &UsageTable::new());
    assert_eq!(titles, ["Studio Code", "Code Studio"]);
    assert_eq!(
        match_quality("editor sample", &searchable_name("Sample Editor (Nightly)")),
        Some(MatchQuality {
            tier: MatchTier::WordPrefix,
            penalty: 1
        })
    );
    assert_eq!(
        first_title(
            &synthetic_catalog(&["Sample Editor (Nightly)", "TextEdit"]),
            "sample editor"
        )
        .as_deref(),
        Some("Sample Editor (Nightly)")
    );
}

#[test]
fn a_prefix_of_any_word_matches_the_name() {
    let catalog = synthetic_catalog(&["Digital Color Meter", "Disk Utility", "Mail"]);
    assert_eq!(
        first_title(&catalog, "colo").as_deref(),
        Some("Digital Color Meter")
    );
    assert_eq!(
        first_title(&catalog, "util").as_deref(),
        Some("Disk Utility")
    );
    assert_eq!(
        match_quality("met", &searchable_name("Digital Color Meter")).map(|quality| quality.tier),
        Some(MatchTier::WordPrefix)
    );
}

#[test]
fn the_compact_query_matches_a_name_typed_without_spaces() {
    let name = searchable_name("Activity Monitor");
    assert_eq!(
        match_quality("activitymon", &name).map(|quality| quality.tier),
        Some(MatchTier::NamePrefix)
    );
}

#[test]
fn ties_prefer_primary_locations_then_shorter_then_alphabetical_titles() {
    let catalog = vec![
        catalog_entry(
            "DVD Player",
            "/System/Library/CoreServices/Applications/DVD Player.app",
        ),
        catalog_entry(
            "QuickTime Player",
            "/System/Applications/QuickTime Player.app",
        ),
        catalog_entry("Media Player", "/Applications/Media Player.app"),
        catalog_entry("Audio Player", "/Applications/Audio Player.app"),
    ];
    let titles = ranked_titles(&catalog, "player", &UsageTable::new());
    assert_eq!(
        titles,
        [
            "Audio Player",
            "Media Player",
            "QuickTime Player",
            "DVD Player"
        ]
    );
    assert_eq!(
        location_rank("/System/Library/CoreServices/Applications/DVD Player.app"),
        1
    );
    assert_eq!(location_rank("/System/Library/CoreServices/Finder.app"), 0);
}

#[test]
fn frecency_outranks_location_and_length_inside_one_tier() {
    let catalog = vec![
        catalog_entry(
            "DVD Player",
            "/System/Library/CoreServices/Applications/DVD Player.app",
        ),
        catalog_entry(
            "QuickTime Player",
            "/System/Applications/QuickTime Player.app",
        ),
    ];
    let mut usage = UsageTable::new();
    assert!(usage.record_launch(
        "/System/Library/CoreServices/Applications/DVD Player.app",
        FIXED_NOW_SECONDS
    ));
    let titles = ranked_titles(&catalog, "player", &usage);
    assert_eq!(titles, ["DVD Player", "QuickTime Player"]);
}

#[test]
fn frecency_never_lifts_a_typo_match_above_an_exact_match() {
    let catalog = synthetic_catalog(&["Calendar", "Calculator"]);
    let mut usage = UsageTable::new();
    for offset in 0..20 {
        assert!(usage.record_launch("/Applications/Calendar.app", FIXED_NOW_SECONDS - offset));
    }
    let titles = ranked_titles(&catalog, "calc", &usage);
    assert_eq!(titles, ["Calculator", "Calendar"]);
}

#[test]
fn unrelated_queries_still_match_nothing() {
    let catalog = synthetic_catalog(&["Safari", "Shortcuts", "Terminal"]);
    assert_eq!(
        ranked_titles(&catalog, "zqxjv", &UsageTable::new()),
        Vec::<String>::new()
    );
    assert_eq!(
        ranked_titles(&catalog, "xyz", &UsageTable::new()),
        Vec::<String>::new()
    );
}

#[test]
fn one_letter_queries_match_word_starts_only() {
    assert_eq!(
        match_quality("c", &searchable_name("VoiceOver Utility")),
        None
    );
    assert_eq!(
        match_quality("c", &searchable_name("iCloud Drive")).map(|quality| quality.tier),
        Some(MatchTier::WordPrefix)
    );
    assert_eq!(
        match_quality("ou", &searchable_name("Audio Out")).map(|quality| quality.tier),
        Some(MatchTier::WordPrefix)
    );
}

#[test]
fn two_letter_queries_add_substrings_and_compact_subsequences_below_word_starts() {
    assert_eq!(
        match_quality("gh", &searchable_name("Sample Editor (Nightly)"))
            .map(|quality| quality.tier),
        Some(MatchTier::Substring)
    );
    assert_eq!(
        match_quality("sa", &searchable_name("Startup Disk")),
        Some(MatchQuality {
            tier: MatchTier::Subsequence,
            penalty: 1
        })
    );
    assert_eq!(
        match_quality("sa", &searchable_name("System Settings")),
        None
    );
    let catalog = synthetic_catalog(&["Startup Disk", "Messages", "Safari", "Siri AI", "Chess"]);
    assert_eq!(
        ranked_titles(&catalog, "sa", &UsageTable::new()),
        ["Safari", "Siri AI", "Messages", "Startup Disk"]
    );
}

#[test]
fn a_longer_query_never_matches_more_names() {
    let catalog = synthetic_catalog(&[
        "Safari",
        "Sharing",
        "Startup Disk",
        "Screen Sharing",
        "Spacebar",
        "Storage",
        "Messages",
        "Search Emoji & Symbols",
        "System Settings",
        "Terminal",
        "Telegraph Room",
        "Workbooks",
        "Shortcuts",
    ]);
    let typed = [
        "search emoji & symbols",
        "safari",
        "terminal",
        "termnal",
        "temrinal",
        "shortcts",
        "shrotcuts",
        "workbokks",
        "system setings",
    ];
    for text in typed {
        let characters: Vec<char> = text.chars().collect();
        let mut previous = usize::MAX;
        for length in 2..=characters.len() {
            let query: String = characters[..length].iter().collect();
            let count = ranked_titles(&catalog, &query, &UsageTable::new()).len();
            assert!(
                count <= previous,
                "{query} matches {count} after {previous}"
            );
            previous = count;
        }
    }
}

#[test]
fn a_compact_loose_match_outranks_a_scattered_match_that_starts_at_a_word() {
    let tier = |query: &str, title: &str| {
        match_quality(query, &searchable_name(title)).map(|quality| quality.tier)
    };
    assert_eq!(
        tier("sea", "Spacebar"),
        Some(MatchTier::ScatteredSubsequence)
    );
    assert_eq!(tier("tel", "Telegraph Room"), Some(MatchTier::NamePrefix));
    assert_eq!(
        tier("trm", "Telegraph Room"),
        Some(MatchTier::ScatteredSubsequence)
    );
    assert_eq!(tier("term", "Telegraph Room"), None);
    assert_eq!(tier("siri", "System Information"), None);
    assert_eq!(tier("sea", "USB File Manager"), None);
    assert_eq!(tier("term", "System Information"), None);
    assert_eq!(
        tier("dgtl", "Digital Color Meter"),
        Some(MatchTier::Subsequence)
    );
    assert_eq!(
        tier("clrmt", "Digital Color Meter"),
        Some(MatchTier::Subsequence)
    );
    assert!(MatchTier::Subsequence < MatchTier::ScatteredSubsequence);
}

#[test]
fn a_one_letter_query_lists_system_settings_first_and_mixes_in_panes() {
    let catalog = vec![
        catalog_entry("Siri", "/System/Applications/Siri.app"),
        catalog_entry("Safari", "/Applications/Safari.app"),
        catalog_entry("Stocks", "/System/Applications/Stocks.app"),
        catalog_entry(
            "System Settings",
            "/System/Applications/System Settings.app",
        ),
        catalog_entry(
            "Sound",
            "/System/Library/ExtensionKit/Extensions/Sound.appex",
        ),
    ];
    assert_eq!(
        ranked_titles(&catalog, "s", &UsageTable::new()),
        ["System Settings", "Siri", "Sound", "Safari", "Stocks"]
    );
    assert_eq!(
        ranked_titles(&catalog, "so", &UsageTable::new()),
        ["Sound", "Stocks"]
    );
    assert_eq!(
        ranked_titles(&catalog, "si", &UsageTable::new()),
        ["Siri", "System Settings", "Safari"]
    );
    assert_eq!(
        ranked_titles(&catalog, "ss", &UsageTable::new()),
        ["System Settings", "Stocks"]
    );
}

fn word_characters(title: &str) -> Vec<Vec<char>> {
    searchable_name(title).word_characters
}

#[test]
fn scattered_pieces_start_at_a_word_and_take_distinct_words_in_any_order() {
    assert_eq!(
        scattered_word_pieces(&characters("saf"), &word_characters("Folder Actions Setup")),
        Some(3)
    );
    assert_eq!(
        scattered_word_pieces(&characters("cli"), &word_characters("ColorSync Utility")),
        Some(2)
    );
    assert_eq!(
        scattered_word_pieces(&characters("sea"), &word_characters("Spacebar")),
        Some(1)
    );
    assert_eq!(
        scattered_word_pieces(&characters("saf"), &word_characters("Feedback Assistant")),
        None
    );
    assert_eq!(
        scattered_word_pieces(&characters("ss"), &word_characters("Safari")),
        None
    );
    assert_eq!(scattered_word_pieces(&[], &word_characters("Safari")), None);
}

#[test]
fn a_three_letter_query_tolerates_a_different_final_letter() {
    let typo = |query: &str, title: &str| match_quality(query, &searchable_name(title));
    let one_edit = Some(MatchQuality {
        tier: MatchTier::Typo,
        penalty: 1,
    });
    assert_eq!(typo("cli", "Classroom"), one_edit);
    assert_eq!(typo("sea", "System Settings"), one_edit);
    assert_eq!(typo("sea", "Send to Kindle"), one_edit);
    assert_eq!(typo("cli", "Cl"), None);
    assert_eq!(
        tolerated_prefix_edits(&characters("sfa"), &characters("safari")),
        None
    );
    assert_ne!(
        typo("sfa", "Safari").map(|quality| quality.tier),
        Some(MatchTier::Typo)
    );
}

#[test]
fn a_short_query_fills_the_list_below_the_strong_matches() {
    let catalog = synthetic_catalog(&[
        "Clipboard History",
        "Classroom",
        "Clock",
        "ColorSync Utility",
        "iCloud Drive",
        "Search Emoji & Symbols",
        "System Settings",
        "Send to Kindle",
        "Screen Sharing",
        "Safari",
        "Folder Actions Setup",
        "Chess",
    ]);
    let usage = UsageTable::new();
    let cli = ranked_titles(&catalog, "Cli", &usage);
    assert_eq!(cli.first().map(String::as_str), Some("Clipboard History"));
    assert_eq!(cli.len(), 5);
    let sea = ranked_titles(&catalog, "Sea", &usage);
    assert_eq!(
        sea.first().map(String::as_str),
        Some("Search Emoji & Symbols")
    );
    assert_eq!(sea.len(), 5);
    assert_eq!(
        ranked_titles(&catalog, "saf", &usage),
        ["Safari", "Folder Actions Setup"]
    );
    for typed in ["clipboard history", "search emoji & symbols", "safari"] {
        let characters: Vec<char> = typed.chars().collect();
        let mut previous = usize::MAX;
        for length in 1..=characters.len() {
            let query: String = characters[..length].iter().collect();
            let count = ranked_titles(&catalog, &query, &usage).len();
            assert!(
                count <= previous,
                "{query} matches {count} after {previous}"
            );
            previous = count;
        }
    }
}
