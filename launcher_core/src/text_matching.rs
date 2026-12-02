use crate::approximate_matching::{
    scattered_word_pieces, subsequence_gap_count, tolerated_prefix_edits, word_prefix_sequence,
};

pub const QUERY_LENGTH_MAX: usize = 256;
pub const UNORDERED_WORDS_PENALTY: usize = 1;
pub const CONTAINED_QUERY_LENGTH_MIN: usize = 2;
pub const SUBSEQUENCE_SKIPPED_CHARACTER_MAX: usize = 3;
pub const FINAL_SUBSTITUTION_QUERY_LENGTH: usize = 3;
pub const SCATTERED_QUERY_LENGTH_MAX: usize = 3;
const _: () = assert!(
    CONTAINED_QUERY_LENGTH_MIN <= SCATTERED_QUERY_LENGTH_MAX,
    "some query lengths match scattered letters"
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MatchTier {
    ExactName,
    ExactInitials,
    NamePrefix,
    WordPrefix,
    InitialsPrefix,
    WordPrefixSequence,
    Substring,
    Typo,
    Subsequence,
    ScatteredSubsequence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MatchQuality {
    pub tier: MatchTier,
    pub penalty: usize,
}

struct PreparedQuery {
    folded: String,
    compact: String,
    words: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchableName {
    pub folded: String,
    pub words: Vec<String>,
    pub initials: String,
    pub compact: String,
    pub word_characters: Vec<Vec<char>>,
    pub compact_characters: Vec<char>,
}

#[must_use]
pub fn fold(text: &str) -> String {
    let lowered = text.to_lowercase();
    let folded = lowered.split_whitespace().collect::<Vec<&str>>().join(" ");
    assert!(!folded.starts_with(' '), "folded text has no leading space");
    assert!(!folded.contains("  "), "folded text has single spaces");
    folded
}

fn starts_new_word(previous: Option<char>, current: char, next: Option<char>) -> bool {
    assert!(
        current.is_alphanumeric(),
        "only letters and digits start words"
    );
    let Some(previous) = previous else {
        return false;
    };
    let lower_to_upper = previous.is_lowercase() && current.is_uppercase();
    let digit_to_upper = previous.is_ascii_digit() && current.is_uppercase();
    let acronym_end =
        previous.is_uppercase() && current.is_uppercase() && next.is_some_and(char::is_lowercase);
    let boundary = lower_to_upper || digit_to_upper || acronym_end;
    if boundary {
        assert!(current.is_uppercase(), "a word starts with a capital");
    }
    boundary
}

#[must_use]
pub fn split_words(name: &str) -> Vec<String> {
    let characters: Vec<char> = name.chars().collect();
    let mut words: Vec<String> = Vec::new();
    let mut current = String::new();
    for (index, &character) in characters.iter().enumerate() {
        if !character.is_alphanumeric() {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
            continue;
        }
        let previous = index.checked_sub(1).map(|position| characters[position]);
        let next = characters.get(index + 1).copied();
        let previous_alphanumeric = previous.is_some_and(char::is_alphanumeric);
        if previous_alphanumeric && starts_new_word(previous, character, next) {
            words.push(std::mem::take(&mut current));
        }
        current.extend(character.to_lowercase());
    }
    if !current.is_empty() {
        words.push(current);
    }
    assert!(
        words.iter().all(|word| !word.is_empty()),
        "no word is empty"
    );
    assert!(words.len() <= characters.len(), "each word has a character");
    words
}

#[must_use]
pub fn searchable_name(name: &str) -> SearchableName {
    let words = split_words(name);
    let initials: String = words
        .iter()
        .filter_map(|word| word.chars().next())
        .collect();
    let folded = fold(name);
    let compact: String = folded
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect();
    assert_eq!(
        initials.chars().count(),
        words.len(),
        "one initial for each word"
    );
    assert!(
        compact.len() <= folded.len(),
        "the compact form has no spaces"
    );
    let word_characters = words.iter().map(|word| word.chars().collect()).collect();
    let compact_characters = compact.chars().collect();
    SearchableName {
        folded,
        words,
        initials,
        compact,
        word_characters,
        compact_characters,
    }
}

fn prepare_query(query: &str) -> Option<PreparedQuery> {
    let folded = fold(query);
    if folded.is_empty() || folded.len() > QUERY_LENGTH_MAX {
        return None;
    }
    let compact: String = folded.split(' ').collect();
    let words: Vec<String> = folded.split(' ').flat_map(split_words).collect();
    assert!(!compact.contains(' '), "the compact query has no space");
    assert!(
        words.iter().all(|word| !word.is_empty()),
        "no query word is empty"
    );
    Some(PreparedQuery {
        folded,
        compact,
        words,
    })
}

fn words_prefix_in_order(query_words: &[String], name_words: &[String]) -> bool {
    assert!(!query_words.is_empty(), "the query has a word");
    let mut name_index = 0;
    for query_word in query_words {
        let Some(offset) = name_words[name_index..]
            .iter()
            .position(|candidate| candidate.starts_with(query_word.as_str()))
        else {
            return false;
        };
        name_index += offset + 1;
    }
    assert!(name_index <= name_words.len(), "the scan stays in the name");
    assert!(
        name_index >= query_words.len(),
        "each query word uses a name word"
    );
    true
}

fn words_prefix_in_any_order(query_words: &[String], name_words: &[String]) -> bool {
    assert!(!query_words.is_empty(), "the query has a word");
    let mut used = vec![false; name_words.len()];
    for query_word in query_words {
        let Some(position) = name_words
            .iter()
            .enumerate()
            .position(|(index, candidate)| {
                !used[index] && candidate.starts_with(query_word.as_str())
            })
        else {
            return false;
        };
        used[position] = true;
    }
    let used_count = used.iter().filter(|&&state| state).count();
    assert_eq!(
        used_count,
        query_words.len(),
        "one name word for each query word"
    );
    assert!(used_count <= name_words.len(), "the name has enough words");
    true
}

fn word_prefix_penalty(query_words: &[String], name_words: &[String]) -> Option<usize> {
    if query_words.is_empty() || name_words.is_empty() {
        return None;
    }
    let penalty = if words_prefix_in_order(query_words, name_words) {
        0
    } else if words_prefix_in_any_order(query_words, name_words) {
        UNORDERED_WORDS_PENALTY
    } else {
        return None;
    };
    assert!(penalty <= UNORDERED_WORDS_PENALTY, "the penalty is small");
    assert!(
        query_words.len() <= name_words.len(),
        "the name has enough words"
    );
    Some(penalty)
}

fn word_edits(query_word: &[char], candidate: &[char]) -> Option<usize> {
    let exact = candidate.starts_with(query_word);
    let edits = if exact {
        Some(0)
    } else {
        tolerated_prefix_edits(query_word, candidate)
    };
    if exact {
        assert!(edits == Some(0), "an exact prefix needs no edit");
    }
    assert!(
        edits.is_none_or(|count| count <= 2),
        "at most two edits for each word"
    );
    edits
}

fn typo_edits_in_order(query_words: &[String], name: &SearchableName) -> Option<usize> {
    let mut name_index = 0;
    let mut total = 0;
    for query_word in query_words {
        let characters: Vec<char> = query_word.chars().collect();
        let (offset, edits) = name.word_characters[name_index..]
            .iter()
            .enumerate()
            .find_map(|(offset, candidate)| {
                word_edits(&characters, candidate).map(|edits| (offset, edits))
            })?;
        name_index += offset + 1;
        total += edits;
    }
    assert!(name_index <= name.words.len(), "the scan stays in the name");
    assert!(
        total <= 2 * query_words.len(),
        "each word tolerates two edits at most"
    );
    Some(total)
}

fn final_character_substitution(query: &PreparedQuery, name: &SearchableName) -> Option<usize> {
    let characters: Vec<char> = query.compact.chars().collect();
    if query.words.len() != 1 || characters.len() != FINAL_SUBSTITUTION_QUERY_LENGTH {
        return None;
    }
    let stem = &characters[..FINAL_SUBSTITUTION_QUERY_LENGTH - 1];
    let substituted = name
        .word_characters
        .iter()
        .any(|word| word.len() >= FINAL_SUBSTITUTION_QUERY_LENGTH && word.starts_with(stem));
    assert_eq!(stem.len(), 2, "the stem keeps two characters");
    assert!(
        !query.compact.contains(' '),
        "the compact query has no space"
    );
    substituted.then_some(1)
}

fn typo_edits(query: &PreparedQuery, name: &SearchableName) -> Option<usize> {
    let word_total = if query.words.is_empty() {
        None
    } else {
        typo_edits_in_order(&query.words, name)
    }
    .or_else(|| final_character_substitution(query, name));
    let compact_characters: Vec<char> = query.compact.chars().collect();
    let compact_total = tolerated_prefix_edits(&compact_characters, &name.compact_characters);
    let edits = match (word_total, compact_total) {
        (Some(left), Some(right)) => Some(left.min(right)),
        (left, right) => left.or(right),
    };
    assert!(
        edits.is_none() || word_total.is_some() || compact_total.is_some(),
        "an edit count comes from a comparison"
    );
    assert!(!query.compact.is_empty(), "a prepared query has text");
    edits
}

fn acronym_matches(query: &PreparedQuery, name: &SearchableName) -> bool {
    let letters: Vec<char> = query.words.iter().flat_map(|word| word.chars()).collect();
    let matches = letters.len() >= 2 && word_prefix_sequence(&letters, &name.word_characters);
    if matches {
        assert!(!name.words.is_empty(), "an acronym needs a word");
        assert!(letters.len() >= 2, "an acronym has two letters");
    }
    matches
}

fn exact_quality(query: &PreparedQuery, name: &SearchableName) -> Option<MatchTier> {
    let tier = if name.folded == query.folded {
        MatchTier::ExactName
    } else if name.words.len() >= 2 && query.compact.len() >= 2 && name.initials == query.compact {
        MatchTier::ExactInitials
    } else if name.folded.starts_with(&query.folded) || name.compact.starts_with(&query.compact) {
        MatchTier::NamePrefix
    } else {
        return None;
    };
    assert!(
        tier <= MatchTier::NamePrefix,
        "an exact tier leads the order"
    );
    assert!(!query.folded.is_empty(), "the query has text");
    Some(tier)
}

fn word_start_quality(query: &PreparedQuery, name: &SearchableName) -> Option<MatchQuality> {
    let quality = |tier, penalty| Some(MatchQuality { tier, penalty });
    let compact_length = query.compact.chars().count();
    if let Some(penalty) = word_prefix_penalty(&query.words, &name.words) {
        return quality(MatchTier::WordPrefix, penalty);
    }
    if compact_length >= 2 && name.initials.starts_with(&query.compact) {
        return quality(MatchTier::InitialsPrefix, 0);
    }
    if acronym_matches(query, name) {
        return quality(MatchTier::WordPrefixSequence, 0);
    }
    assert!(compact_length >= 1, "a prepared query has a character");
    assert!(!name.compact.contains(' '), "the compact name has no space");
    None
}

fn contained_quality(query: &PreparedQuery, name: &SearchableName) -> Option<MatchQuality> {
    let compact_length = query.compact.chars().count();
    if compact_length < CONTAINED_QUERY_LENGTH_MIN {
        return None;
    }
    if name.folded.contains(&query.folded) || name.compact.contains(&query.compact) {
        return Some(MatchQuality {
            tier: MatchTier::Substring,
            penalty: 0,
        });
    }
    let compact_characters: Vec<char> = query.compact.chars().collect();
    assert_eq!(
        compact_length,
        compact_characters.len(),
        "one count for the query"
    );
    assert!(
        compact_length >= CONTAINED_QUERY_LENGTH_MIN,
        "a loose match needs two characters"
    );
    compact_subsequence_gaps(&compact_characters, name).map(|gaps| MatchQuality {
        tier: MatchTier::Subsequence,
        penalty: gaps,
    })
}

fn approximate_quality(query: &PreparedQuery, name: &SearchableName) -> Option<MatchQuality> {
    let quality = word_start_quality(query, name).or_else(|| contained_quality(query, name));
    assert!(
        quality.is_none_or(|found| found.tier >= MatchTier::WordPrefix),
        "an approximate tier follows the exact tiers"
    );
    assert!(!query.compact.is_empty(), "a prepared query has text");
    quality
}

fn subsequence_span(needle: &[char], haystack: &[char]) -> Option<usize> {
    let mut position = 0usize;
    for &wanted in needle {
        let offset = haystack[position..]
            .iter()
            .position(|&candidate| candidate == wanted)?;
        position += offset + 1;
    }
    assert!(position <= haystack.len(), "the scan stays in the haystack");
    assert!(position >= needle.len(), "each character takes a place");
    Some(position)
}

fn compact_subsequence_gaps(query: &[char], name: &SearchableName) -> Option<usize> {
    assert!(!query.is_empty(), "the query has a character");
    let span_max = query.len() + SUBSEQUENCE_SKIPPED_CHARACTER_MAX;
    let mut best: Option<usize> = None;
    for start in 0..name.word_characters.len() {
        if name.word_characters[start].first() != query.first() {
            continue;
        }
        let tail: Vec<char> = name.word_characters[start..].concat();
        let compact = subsequence_span(query, &tail).is_some_and(|span| span <= span_max);
        let gaps = subsequence_gap_count(query, &tail).filter(|_| compact);
        best = match (best, gaps) {
            (Some(left), Some(right)) => Some(left.min(right)),
            (left, right) => left.or(right),
        };
    }
    assert!(
        best.is_none_or(|gaps| gaps <= SUBSEQUENCE_SKIPPED_CHARACTER_MAX),
        "each gap skips a character"
    );
    assert!(span_max > query.len(), "the span holds the query");
    best
}

fn query_prefixes(folded: &str) -> Vec<String> {
    let characters: Vec<char> = folded.chars().collect();
    let prefixes: Vec<String> = (1..=characters.len())
        .map(|length| characters[..length].iter().collect())
        .collect();
    assert_eq!(
        prefixes.len(),
        characters.len(),
        "one prefix for each length"
    );
    assert!(
        prefixes.last().is_none_or(|whole| whole == folded),
        "the longest prefix is the query"
    );
    prefixes
}

fn typo_chain_quality(query: &PreparedQuery, name: &SearchableName) -> Option<MatchQuality> {
    let mut previous_matched = false;
    let mut edits_found: Option<usize> = None;
    for prefix in query_prefixes(&query.folded) {
        let Some(prepared) = prepare_query(&prefix) else {
            previous_matched = false;
            continue;
        };
        let strict = exact_quality(&prepared, name).is_some()
            || approximate_quality(&prepared, name).is_some();
        edits_found = typo_edits(&prepared, name).filter(|_| previous_matched);
        previous_matched = strict || edits_found.is_some();
    }
    let quality = edits_found.map(|edits| MatchQuality {
        tier: MatchTier::Typo,
        penalty: edits,
    });
    if quality.is_some() {
        assert!(previous_matched, "a typo match extends a matched prefix");
    }
    assert!(
        quality.is_none_or(|found| found.penalty <= 2),
        "at most two edits for each word"
    );
    quality
}

fn scattered_quality(query: &PreparedQuery, name: &SearchableName) -> Option<MatchQuality> {
    let characters: Vec<char> = query.compact.chars().collect();
    if !(CONTAINED_QUERY_LENGTH_MIN..=SCATTERED_QUERY_LENGTH_MAX).contains(&characters.len()) {
        return None;
    }
    let quality =
        scattered_word_pieces(&characters, &name.word_characters).map(|pieces| MatchQuality {
            tier: MatchTier::ScatteredSubsequence,
            penalty: pieces,
        });
    assert!(
        quality.is_none_or(|found| found.penalty >= 1),
        "a scattered match uses a word"
    );
    assert!(!name.compact.contains(' '), "the compact name has no space");
    quality
}

#[must_use]
pub fn match_quality(query: &str, name: &SearchableName) -> Option<MatchQuality> {
    let prepared = prepare_query(query)?;
    let quality = match exact_quality(&prepared, name) {
        Some(tier) => Some(MatchQuality { tier, penalty: 0 }),
        None => approximate_quality(&prepared, name)
            .or_else(|| typo_chain_quality(&prepared, name))
            .or_else(|| scattered_quality(&prepared, name)),
    };
    assert!(
        quality.is_none_or(
            |found| found.tier != MatchTier::ExactName || name.folded == prepared.folded
        ),
        "an exact tier means equal names"
    );
    assert!(
        !prepared.folded.is_empty(),
        "an empty query matches nothing"
    );
    quality
}

#[must_use]
pub fn match_tier(query: &str, name: &SearchableName) -> Option<MatchTier> {
    let tier = match_quality(query, name).map(|quality| quality.tier);
    if tier.is_some() {
        assert!(!fold(query).is_empty(), "an empty query matches nothing");
        assert!(
            fold(query).len() <= QUERY_LENGTH_MAX,
            "a long query matches nothing"
        );
    }
    tier
}
