use crate::frecency::UsageTable;
use crate::launcher_catalog::{bundle_file_title, is_settings_pane_path};
use crate::system_usage_prior::SystemUsagePrior;
use crate::text_matching::{
    MatchQuality, MatchTier, SearchableName, match_quality, searchable_name,
};
use std::cmp::Ordering;

pub const CATALOG_ENTRY_COUNT_MAX: usize = 8192;
pub const SECONDARY_LOCATION_PREFIXES: [&str; 1] = ["/System/Library/CoreServices/Applications/"];
pub const COMMAND_IDENTIFIER_PREFIX: &str = "command:";
pub const PROMINENT_APPLICATION_PATHS: [&str; 1] = ["/System/Applications/System Settings.app"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MatchBand {
    Exact,
    Prefix,
    Contained,
    Approximate,
    Scattered,
}

#[must_use]
pub fn match_band(tier: MatchTier) -> MatchBand {
    let band = match tier {
        MatchTier::ExactName => MatchBand::Exact,
        MatchTier::NamePrefix
        | MatchTier::ExactInitials
        | MatchTier::WordPrefix
        | MatchTier::InitialsPrefix => MatchBand::Prefix,
        MatchTier::WordPrefixSequence | MatchTier::Substring => MatchBand::Contained,
        MatchTier::Typo | MatchTier::Subsequence => MatchBand::Approximate,
        MatchTier::ScatteredSubsequence => MatchBand::Scattered,
    };
    assert!(
        (band == MatchBand::Exact) == (tier == MatchTier::ExactName),
        "only an equal name is exact"
    );
    assert!(band <= MatchBand::Scattered, "five bands exist");
    band
}

#[must_use]
pub fn order_inside_band(tier: MatchTier) -> u8 {
    let order = match tier {
        MatchTier::ExactName
        | MatchTier::NamePrefix
        | MatchTier::WordPrefixSequence
        | MatchTier::Typo
        | MatchTier::ScatteredSubsequence => 0,
        MatchTier::ExactInitials | MatchTier::Substring | MatchTier::Subsequence => 1,
        MatchTier::WordPrefix => 2,
        MatchTier::InitialsPrefix => 3,
    };
    assert!(order <= 3, "a band holds four tiers at most");
    assert!(
        tier != MatchTier::NamePrefix || order == 0,
        "a name prefix leads its band"
    );
    order
}

#[must_use]
pub fn kind_rank(tier: MatchTier, identifier: &str, single_character_query: bool) -> u8 {
    let prefers_commands = match_band(tier) <= MatchBand::Prefix;
    let rank = if !prefers_commands || identifier.starts_with(COMMAND_IDENTIFIER_PREFIX) {
        0
    } else if is_settings_pane_path(identifier) && !single_character_query {
        2
    } else {
        1
    };
    assert!(rank <= 2, "three kinds exist");
    assert!(
        rank < 2 || !single_character_query,
        "a one-character query mixes panes with applications"
    );
    assert!(!identifier.is_empty(), "an entry has an identifier");
    rank
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogEntry {
    pub title: String,
    pub identifier: String,
    pub name: SearchableName,
    pub file_name: Option<SearchableName>,
    pub location_rank: u8,
}

impl CatalogEntry {
    #[must_use]
    pub fn match_quality(&self, query: &str) -> Option<MatchQuality> {
        let title_quality = match_quality(query, &self.name);
        let file_quality = self
            .file_name
            .as_ref()
            .and_then(|name| match_quality(query, name));
        let quality = match (title_quality, file_quality) {
            (Some(title), Some(file)) => Some(title.min(file)),
            (title, file) => title.or(file),
        };
        assert!(
            quality.is_none() || title_quality.is_some() || self.file_name.is_some(),
            "a file name match needs a file name"
        );
        assert!(
            title_quality.is_none_or(|title| quality.is_some_and(|best| best <= title)),
            "the title match is never lost"
        );
        quality
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RankedEntry {
    pub index: usize,
    pub tier: MatchTier,
    pub penalty: usize,
    pub usage_score: f64,
}

#[must_use]
pub fn location_rank(identifier: &str) -> u8 {
    let secondary = SECONDARY_LOCATION_PREFIXES
        .iter()
        .any(|prefix| identifier.starts_with(prefix));
    let rank = u8::from(secondary);
    assert!(rank <= 1, "two location ranks exist");
    assert!(
        !secondary || identifier.starts_with('/'),
        "a location is a path"
    );
    rank
}

#[must_use]
pub fn prominence_rank(identifier: &str) -> u8 {
    let prominent = PROMINENT_APPLICATION_PATHS.contains(&identifier);
    let rank = u8::from(!prominent);
    assert!(rank <= 1, "two prominence ranks exist");
    assert!(
        !prominent || identifier.starts_with('/'),
        "a prominent entry is a path"
    );
    rank
}

#[must_use]
pub fn catalog_entry(title: &str, identifier: &str) -> CatalogEntry {
    assert!(!title.is_empty(), "an entry has a title");
    assert!(!identifier.is_empty(), "an entry has an identifier");
    let file_name = bundle_file_title(identifier)
        .filter(|file_title| identifier.starts_with('/') && !file_title.eq_ignore_ascii_case(title))
        .map(searchable_name);
    CatalogEntry {
        title: title.to_owned(),
        identifier: identifier.to_owned(),
        name: searchable_name(title),
        file_name,
        location_rank: location_rank(identifier),
    }
}

#[must_use]
pub fn parse_catalog(text: &str) -> Vec<CatalogEntry> {
    let mut entries = Vec::new();
    for line in text.lines().take(CATALOG_ENTRY_COUNT_MAX) {
        let mut fields = line.split('\t');
        let (Some(title), Some(identifier)) = (fields.next(), fields.next()) else {
            continue;
        };
        if title.trim().is_empty() || identifier.is_empty() {
            continue;
        }
        entries.push(catalog_entry(title.trim(), identifier));
    }
    assert!(
        entries.len() <= CATALOG_ENTRY_COUNT_MAX,
        "the catalog stays bounded"
    );
    assert!(
        entries.iter().all(|entry| !entry.title.is_empty()),
        "each entry has a title"
    );
    entries
}

fn compare_ranked(
    left: &RankedEntry,
    right: &RankedEntry,
    entries: &[CatalogEntry],
    single_character_query: bool,
) -> Ordering {
    assert!(left.index < entries.len(), "the left entry exists");
    assert!(right.index < entries.len(), "the right entry exists");
    let left_entry = &entries[left.index];
    let right_entry = &entries[right.index];
    let left_title = &left_entry.name.folded;
    let right_title = &right_entry.name.folded;
    match_band(left.tier)
        .cmp(&match_band(right.tier))
        .then_with(|| right.usage_score.total_cmp(&left.usage_score))
        .then_with(|| order_inside_band(left.tier).cmp(&order_inside_band(right.tier)))
        .then_with(|| {
            kind_rank(left.tier, &left_entry.identifier, single_character_query).cmp(&kind_rank(
                right.tier,
                &right_entry.identifier,
                single_character_query,
            ))
        })
        .then_with(|| left.penalty.cmp(&right.penalty))
        .then_with(|| {
            prominence_rank(&left_entry.identifier).cmp(&prominence_rank(&right_entry.identifier))
        })
        .then_with(|| left_entry.location_rank.cmp(&right_entry.location_rank))
        .then_with(|| left_title.len().cmp(&right_title.len()))
        .then_with(|| left_title.cmp(right_title))
        .then_with(|| left.index.cmp(&right.index))
}

#[must_use]
pub fn rank(
    entries: &[CatalogEntry],
    query: &str,
    usage: &UsageTable,
    now_seconds: i64,
    limit: usize,
) -> Vec<RankedEntry> {
    let prior = SystemUsagePrior::default();
    let ranked = rank_with_prior(entries, query, (usage, &prior), now_seconds, limit);
    assert!(prior.is_empty(), "no prior is given");
    assert!(ranked.len() <= limit, "the result respects the limit");
    ranked
}

#[must_use]
pub fn usage_score(
    identifier: &str,
    usage: &UsageTable,
    prior: &SystemUsagePrior,
    now_seconds: i64,
) -> f64 {
    let score = if usage.record(identifier).is_some() {
        usage.score(identifier, now_seconds)
    } else {
        prior.score(identifier, now_seconds)
    };
    assert!(score.is_finite(), "a score is finite");
    assert!(score >= 0.0, "a score is not negative");
    score
}

#[must_use]
pub fn rank_with_prior(
    entries: &[CatalogEntry],
    query: &str,
    (usage, prior): (&UsageTable, &SystemUsagePrior),
    now_seconds: i64,
    limit: usize,
) -> Vec<RankedEntry> {
    assert!(
        entries.len() <= CATALOG_ENTRY_COUNT_MAX,
        "the catalog stays bounded"
    );
    let mut ranked: Vec<RankedEntry> = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            entry.match_quality(query).map(|quality| RankedEntry {
                index,
                tier: quality.tier,
                penalty: quality.penalty,
                usage_score: usage_score(&entry.identifier, usage, prior, now_seconds),
            })
        })
        .collect();
    let single_character_query = query.trim().chars().count() == 1;
    ranked.sort_by(|left, right| compare_ranked(left, right, entries, single_character_query));
    ranked.truncate(limit);
    assert!(ranked.len() <= limit, "the result respects the limit");
    assert!(
        ranked
            .windows(2)
            .all(|pair| match_band(pair[0].tier) <= match_band(pair[1].tier)),
        "better bands come first"
    );
    ranked
}
