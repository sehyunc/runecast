use crate::text_matching::fold;

pub const EMBEDDED_TABLE: &str = include_str!("../data/emoji_table.tsv");
pub const EMBEDDED_SYMBOL_TABLE: &str = include_str!("../data/symbol_table.tsv");
pub const GLYPH_COUNT_MAX: usize = 8192;
pub const UNCATEGORIZED_TITLE: &str = "Symbols";
pub const EMOJI_USAGE_PREFIX: &str = "emoji:";
pub const FACE_SUFFIX: &str = " face";
pub const UNRANKED_POPULARITY: u32 = u32::MAX;
pub const NAME_SUBSTRING_QUERY_LENGTH_MIN: usize = 2;
pub const CARD_SUIT_SUFFIX: &str = " suit";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub text: String,
    pub name: String,
    pub name_words: Vec<String>,
    pub keywords: Vec<String>,
    pub category: String,
    pub popularity_rank: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlyphCategory {
    pub title: String,
    pub first: usize,
    pub count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum GlyphTier {
    ExactName,
    NameWordsExact,
    KeywordsExact,
    NamePrefix,
    NameWords,
    Keywords,
    NameSubstring,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum GlyphMatchGroup {
    ExactName,
    WholeWords,
    WordPrefixes,
    NameSubstrings,
}

fn match_group(tier: GlyphTier) -> GlyphMatchGroup {
    let group = match tier {
        GlyphTier::ExactName => GlyphMatchGroup::ExactName,
        GlyphTier::NameWordsExact | GlyphTier::KeywordsExact => GlyphMatchGroup::WholeWords,
        GlyphTier::NamePrefix | GlyphTier::NameWords | GlyphTier::Keywords => {
            GlyphMatchGroup::WordPrefixes
        }
        GlyphTier::NameSubstring => GlyphMatchGroup::NameSubstrings,
    };
    assert!(
        (group == GlyphMatchGroup::ExactName) == (tier == GlyphTier::ExactName),
        "only an exact name leads"
    );
    assert!(
        group <= GlyphMatchGroup::NameSubstrings,
        "four groups exist"
    );
    group
}

fn popularity_rank(field: Option<&str>) -> u32 {
    let rank = field
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .and_then(|text| text.parse::<u32>().ok())
        .unwrap_or(UNRANKED_POPULARITY);
    assert!(
        rank == UNRANKED_POPULARITY || field.is_some(),
        "a rank comes from its field"
    );
    rank
}

#[must_use]
pub fn parse_table(text: &str) -> Vec<Glyph> {
    let mut glyphs = Vec::new();
    for line in text.lines().take(GLYPH_COUNT_MAX) {
        let fields: Vec<&str> = line.split('\t').collect();
        if !(3..=5).contains(&fields.len()) || fields[0].is_empty() || fields[1].is_empty() {
            continue;
        }
        let category = fields
            .get(3)
            .map(|text| text.trim())
            .filter(|text| !text.is_empty())
            .unwrap_or(UNCATEGORIZED_TITLE);
        let name = fold(fields[1]);
        glyphs.push(Glyph {
            text: fields[0].to_owned(),
            name_words: name.split(' ').map(str::to_owned).collect(),
            name,
            keywords: fold(fields[2])
                .split_whitespace()
                .map(str::to_owned)
                .collect(),
            category: category.to_owned(),
            popularity_rank: popularity_rank(fields.get(4).copied()),
        });
    }
    assert!(glyphs.len() <= GLYPH_COUNT_MAX, "the table stays bounded");
    assert!(
        glyphs.iter().all(|glyph| !glyph.text.is_empty()),
        "each glyph has text"
    );
    glyphs
}

#[must_use]
pub fn with_symbols(mut glyphs: Vec<Glyph>, symbols: Vec<Glyph>) -> Vec<Glyph> {
    let count = glyphs.len() + symbols.len();
    let insertion = glyphs
        .iter()
        .rposition(|glyph| glyph.category == UNCATEGORIZED_TITLE)
        .map_or(glyphs.len(), |last| last + 1);
    glyphs.splice(insertion..insertion, symbols);
    assert_eq!(glyphs.len(), count, "every symbol joins the table");
    assert!(
        glyph_categories(&glyphs)
            .iter()
            .filter(|category| category.title == UNCATEGORIZED_TITLE)
            .count()
            <= 1,
        "the symbols join the one Symbols section"
    );
    glyphs
}

#[must_use]
pub fn embedded_glyphs() -> Vec<Glyph> {
    let emoji = parse_table(EMBEDDED_TABLE);
    let symbols = parse_table(EMBEDDED_SYMBOL_TABLE);
    assert!(
        emoji.len() == EMBEDDED_TABLE.lines().count(),
        "every embedded emoji line parses"
    );
    assert!(
        symbols.len() == EMBEDDED_SYMBOL_TABLE.lines().count(),
        "every embedded symbol line parses"
    );
    let glyphs = with_symbols(emoji, symbols);
    assert!(!glyphs.is_empty(), "the embedded table has glyphs");
    glyphs
}

fn words_match(query_words: &[&str], candidates: &[&String]) -> bool {
    assert!(!query_words.is_empty(), "the query has a word");
    let matched = query_words.iter().all(|word| {
        candidates
            .iter()
            .any(|candidate| candidate.starts_with(word))
    });
    assert!(
        !matched || !candidates.is_empty(),
        "a match needs candidates"
    );
    matched
}

fn words_equal(query_words: &[&str], candidates: &[&String]) -> bool {
    assert!(!query_words.is_empty(), "the query has a word");
    let matched = query_words.iter().all(|word| {
        candidates
            .iter()
            .any(|candidate| candidate.as_str() == *word)
    });
    assert!(
        !matched || !candidates.is_empty(),
        "a match needs candidates"
    );
    matched
}

fn name_substring_tier(query: &str, glyph: &Glyph) -> Option<GlyphTier> {
    let long_enough = query.chars().count() >= NAME_SUBSTRING_QUERY_LENGTH_MIN;
    let tier = (long_enough && glyph.name.contains(query)).then_some(GlyphTier::NameSubstring);
    assert!(
        tier.is_none() || long_enough,
        "a substring needs two characters"
    );
    assert!(tier.is_none() || !query.is_empty(), "the query has text");
    tier
}

fn glyph_tier(query: &str, query_words: &[&str], glyph: &Glyph) -> Option<GlyphTier> {
    assert!(!query.is_empty(), "the query has text");
    let name_words: Vec<&String> = glyph.name_words.iter().collect();
    let all_words: Vec<&String> = name_words
        .iter()
        .copied()
        .chain(glyph.keywords.iter())
        .collect();
    let face_name = glyph.name.strip_suffix(FACE_SUFFIX);
    let tier = if glyph.name == query || face_name == Some(query) {
        Some(GlyphTier::ExactName)
    } else if words_equal(query_words, &name_words) {
        Some(GlyphTier::NameWordsExact)
    } else if words_equal(query_words, &all_words) {
        Some(GlyphTier::KeywordsExact)
    } else if glyph.name.starts_with(query) {
        Some(GlyphTier::NamePrefix)
    } else if words_match(query_words, &name_words) {
        Some(GlyphTier::NameWords)
    } else {
        words_match(query_words, &all_words)
            .then_some(GlyphTier::Keywords)
            .or_else(|| name_substring_tier(query, glyph))
    };
    assert!(
        tier != Some(GlyphTier::ExactName) || glyph.name == query || face_name == Some(query),
        "exact means equal or the face of the name"
    );
    tier
}

fn is_card_suit(glyph: &Glyph) -> bool {
    let suit = glyph.name.ends_with(CARD_SUIT_SUFFIX);
    assert!(!suit || !glyph.name.is_empty(), "a suit has a name");
    assert!(
        !suit || glyph.name.len() > CARD_SUIT_SUFFIX.len(),
        "a suit names its symbol"
    );
    suit
}

#[must_use]
pub fn search(glyphs: &[Glyph], query: &str, limit: usize) -> Vec<usize> {
    let folded = fold(query);
    if folded.is_empty() {
        let all: Vec<usize> = (0..glyphs.len().min(limit)).collect();
        assert!(all.len() <= limit, "the result respects the limit");
        return all;
    }
    let query_words: Vec<&str> = folded.split(' ').collect();
    let mut ranked: Vec<(GlyphMatchGroup, bool, u32, usize, usize)> = glyphs
        .iter()
        .enumerate()
        .filter_map(|(index, glyph)| {
            glyph_tier(&folded, &query_words, glyph).map(|tier| {
                (
                    match_group(tier),
                    is_card_suit(glyph),
                    glyph.popularity_rank,
                    glyph.name.len(),
                    index,
                )
            })
        })
        .collect();
    ranked.sort_unstable();
    let indices: Vec<usize> = ranked.iter().take(limit).map(|item| item.4).collect();
    assert!(indices.len() <= limit, "the result respects the limit");
    assert!(
        indices.iter().all(|index| *index < glyphs.len()),
        "indices point into the table"
    );
    indices
}

#[must_use]
pub fn glyph_categories(glyphs: &[Glyph]) -> Vec<GlyphCategory> {
    let mut categories: Vec<GlyphCategory> = Vec::new();
    for (index, glyph) in glyphs.iter().enumerate() {
        match categories.last_mut() {
            Some(last) if last.title == glyph.category => last.count += 1,
            _ => categories.push(GlyphCategory {
                title: glyph.category.clone(),
                first: index,
                count: 1,
            }),
        }
    }
    assert_eq!(
        categories
            .iter()
            .map(|category| category.count)
            .sum::<usize>(),
        glyphs.len(),
        "every glyph belongs to one category"
    );
    assert!(
        categories.iter().all(|category| category.count >= 1),
        "a category holds a glyph"
    );
    categories
}

#[must_use]
pub fn emoji_usage_identifier(text: &str) -> String {
    assert!(!text.is_empty(), "a glyph has text");
    let identifier = format!("{EMOJI_USAGE_PREFIX}{text}");
    assert!(
        identifier.starts_with(EMOJI_USAGE_PREFIX),
        "the identifier names a glyph"
    );
    identifier
}
