use launcher_core::emoji::{
    EMBEDDED_SYMBOL_TABLE, EMBEDDED_TABLE, UNRANKED_POPULARITY, embedded_glyphs, glyph_categories,
    parse_table, search,
};

const SUITE_EXPECTATIONS: [(&str, &str); 5] = [
    ("thumbs up", "\u{1F44D}"),
    ("grinning", "\u{1F600}"),
    ("red heart", "\u{2764}\u{FE0F}"),
    ("rocket", "\u{1F680}"),
    ("check mark", "\u{2714}\u{FE0F}"),
];

#[test]
fn suite_queries_put_the_expected_glyph_first() {
    let glyphs = embedded_glyphs();
    for (query, expected) in SUITE_EXPECTATIONS {
        let results = search(&glyphs, query, 64);
        let first = results.first().map(|index| glyphs[*index].text.as_str());
        assert_eq!(first, Some(expected), "query `{query}`");
    }
}

#[test]
fn keywords_find_glyphs_whose_name_differs() {
    let glyphs = embedded_glyphs();
    let results = search(&glyphs, "tada", 64);
    let texts: Vec<&str> = results
        .iter()
        .map(|index| glyphs[*index].text.as_str())
        .collect();
    assert!(texts.contains(&"\u{1F389}"));
    let names = search(&glyphs, "heart", 400);
    assert!(names.len() > 10);
}

#[test]
fn the_embedded_table_has_unique_glyphs_and_names() {
    let glyphs = embedded_glyphs();
    assert!(glyphs.len() > 1000);
    let mut texts: Vec<&str> = glyphs.iter().map(|glyph| glyph.text.as_str()).collect();
    texts.sort_unstable();
    texts.dedup();
    assert_eq!(texts.len(), glyphs.len());
    let emoji = parse_table(EMBEDDED_TABLE);
    let mut names: Vec<&str> = emoji.iter().map(|glyph| glyph.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), emoji.len());
}

#[test]
fn the_symbols_join_the_end_of_the_symbols_section() {
    let glyphs = embedded_glyphs();
    let symbols = parse_table(EMBEDDED_SYMBOL_TABLE);
    assert!(symbols.len() > 300);
    assert_eq!(
        glyphs.len(),
        parse_table(EMBEDDED_TABLE).len() + symbols.len()
    );
    let categories = glyph_categories(&glyphs);
    let titles: Vec<&str> = categories
        .iter()
        .map(|category| category.title.as_str())
        .collect();
    assert_eq!(titles.last(), Some(&"Flags"));
    assert_eq!(
        titles.iter().filter(|title| **title == "Symbols").count(),
        1
    );
    let white_heart_suit = glyphs
        .iter()
        .position(|glyph| glyph.text == "\u{2661}")
        .expect("the white heart suit is listed");
    assert_eq!(glyphs[white_heart_suit].category, "Symbols");
    assert!(search(&glyphs, "heart", 200).contains(&white_heart_suit));
}

#[test]
fn the_empty_query_lists_the_table_in_order_up_to_the_limit() {
    let glyphs = embedded_glyphs();
    assert_eq!(search(&glyphs, "", 5), [0, 1, 2, 3, 4]);
    assert!(search(&glyphs, "zqxjv", 64).is_empty());
}

#[test]
fn parsing_skips_malformed_lines() {
    let glyphs = parse_table("A\talpha\tfirst\nbroken\n\tempty\tglyph\nB\tBeta Two\t\n");
    assert_eq!(glyphs.len(), 2);
    assert_eq!(glyphs[1].name, "beta two");
    assert_eq!(glyphs[1].name_words, ["beta", "two"]);
    assert!(glyphs[1].keywords.is_empty());
}

#[test]
fn grinning_finds_the_grinning_faces_and_the_star_struck_and_zany_faces() {
    let glyphs = embedded_glyphs();
    let texts: Vec<&str> = search(&glyphs, "grinning", 64)
        .iter()
        .map(|index| glyphs[*index].text.as_str())
        .collect();
    assert_eq!(texts.first(), Some(&"\u{1F600}"));
    let expected = [
        "\u{1F600}",
        "\u{1F605}",
        "\u{1F603}",
        "\u{1F604}",
        "\u{1F63A}",
        "\u{1F606}",
        "\u{1F638}",
        "\u{1F601}",
        "\u{1F92A}",
        "\u{1F929}",
    ];
    assert!(expected.iter().all(|text| texts.contains(text)));
    assert!(texts.len() <= expected.len() + 1);
}

#[test]
fn popular_glyphs_lead_the_prefix_matches() {
    let glyphs = embedded_glyphs();
    for query in ["h", "hea", "heart"] {
        let first = search(&glyphs, query, 64)
            .first()
            .map(|index| glyphs[*index].text.as_str());
        assert_eq!(first, Some("\u{2764}\u{FE0F}"), "query `{query}`");
    }
    let heart: Vec<&str> = search(&glyphs, "heart", 64)
        .iter()
        .map(|index| glyphs[*index].text.as_str())
        .collect();
    assert_eq!(heart.get(1), Some(&"\u{1F60D}"));
}

#[test]
fn keywords_symbols_and_name_substrings_widen_the_matches() {
    let glyphs = embedded_glyphs();
    let he = search(&glyphs, "he", 4096).len();
    let hea = search(&glyphs, "hea", 4096).len();
    let heart = search(&glyphs, "heart", 4096).len();
    assert!(he > 200, "he finds {he}");
    assert!((115..=125).contains(&hea), "hea finds {hea}");
    assert!((40..=47).contains(&heart), "heart finds {heart}");
    assert!(search(&glyphs, "h", 4096).len() > 200);
}

#[test]
fn name_substrings_rank_after_every_word_prefix_match() {
    let table = parse_table(
        "A	sheaf of rice		Food	1
B	heavy mark		Symbols	9
",
    );
    assert_eq!(search(&table, "hea", 8), [1, 0]);
    assert_eq!(search(&table, "h", 8), [1]);
}

#[test]
fn the_fifth_field_ranks_popularity_and_may_be_empty() {
    let glyphs = parse_table("A\talpha\t\tSymbols\t7\nB\tbeta\t\tSymbols\t\nC\tgamma\t\n");
    assert_eq!(glyphs.len(), 3);
    assert_eq!(glyphs[0].popularity_rank, 7);
    assert_eq!(glyphs[1].popularity_rank, UNRANKED_POPULARITY);
    assert_eq!(glyphs[2].popularity_rank, UNRANKED_POPULARITY);
    let table = parse_table("A\talpha one\t\tSymbols\t9\nB\talpha two\t\tSymbols\t3\n");
    assert_eq!(search(&table, "al", 8), [1, 0]);
}

#[test]
fn whole_word_matches_rank_first_and_shorter_names_lead() {
    let glyphs = embedded_glyphs();
    let texts: Vec<&str> = search(&glyphs, "heart", 64)
        .iter()
        .map(|index| glyphs[*index].text.as_str())
        .collect();
    assert_eq!(texts.first(), Some(&"\u{2764}\u{FE0F}"));
    let red = texts.iter().position(|text| *text == "\u{2764}\u{FE0F}");
    let exclamation = texts.iter().position(|text| *text == "\u{2763}\u{FE0F}");
    assert!(red < exclamation);
    assert_eq!(
        texts
            .iter()
            .filter(|text| **text == "\u{2764}\u{FE0F}")
            .count(),
        1
    );
}

#[test]
fn the_embedded_table_lists_the_categories_in_picker_order() {
    let glyphs = embedded_glyphs();
    let titles: Vec<String> = glyph_categories(&glyphs)
        .into_iter()
        .map(|category| category.title)
        .collect();
    assert_eq!(
        titles,
        [
            "Smileys & People",
            "Animals & Nature",
            "Food & Drink",
            "Activities",
            "Travel & Places",
            "Objects",
            "Symbols",
            "Flags"
        ]
    );
    assert_eq!(glyphs[0].text, "\u{1F600}");
}

#[test]
fn hear_finds_the_ear_after_the_monkey() {
    let glyphs = embedded_glyphs();
    let texts: Vec<&str> = search(&glyphs, "hear", 64)
        .iter()
        .map(|index| glyphs[*index].text.as_str())
        .collect();
    assert_eq!(texts[..3], ["\u{1F649}", "\u{1F442}", "\u{1F9CF}"]);
}

#[test]
fn card_suits_rank_below_every_heart_emoji() {
    let glyphs = embedded_glyphs();
    let texts: Vec<&str> = search(&glyphs, "heart", 64)
        .iter()
        .map(|index| glyphs[*index].text.as_str())
        .collect();
    let suit = texts
        .iter()
        .position(|text| *text == "\u{2665}\u{FE0F}")
        .expect("the black heart suit matches");
    let pink = texts
        .iter()
        .position(|text| *text == "\u{1FA77}")
        .expect("the pink heart matches");
    assert_ne!(texts[2], "\u{2665}\u{FE0F}");
    assert!(pink < suit, "the pink heart leads the suit");
}
