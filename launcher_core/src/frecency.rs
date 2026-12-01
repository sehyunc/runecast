use std::collections::HashMap;

pub const HALF_LIFE_SECONDS: f64 = 7.0 * 24.0 * 3600.0;
pub const RECENT_BONUS_SECONDS: i64 = 3600;
pub const RECORD_COUNT_MAX: usize = 4096;
pub const LAUNCH_COUNT_MAX: u32 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaunchRecord {
    pub count: u32,
    pub last_seconds: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct UsageTable {
    records: HashMap<String, LaunchRecord>,
}

fn identifier_is_valid(identifier: &str) -> bool {
    let valid = !identifier.is_empty()
        && !identifier.contains('\t')
        && !identifier.contains('\n')
        && !identifier.contains('\r');
    assert!(
        !valid || !identifier.is_empty(),
        "a valid identifier has text"
    );
    assert!(
        !valid || !identifier.contains('\n'),
        "a valid identifier is one line"
    );
    valid
}

impl UsageTable {
    #[must_use]
    pub fn new() -> UsageTable {
        let table = UsageTable {
            records: HashMap::new(),
        };
        assert!(table.records.is_empty(), "a new table has no records");
        assert_eq!(table.len(), 0, "a new table is empty");
        table
    }

    #[must_use]
    pub fn len(&self) -> usize {
        let count = self.records.len();
        assert!(count <= RECORD_COUNT_MAX, "the table stays bounded");
        assert_eq!(
            count == 0,
            self.records.is_empty(),
            "the count agrees with emptiness"
        );
        count
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        let empty = self.records.is_empty();
        assert_eq!(empty, self.len() == 0, "emptiness agrees with the count");
        assert!(
            !empty || self.records.keys().next().is_none(),
            "an empty table has no key"
        );
        empty
    }

    #[must_use]
    pub fn record(&self, identifier: &str) -> Option<LaunchRecord> {
        assert!(!identifier.is_empty(), "a lookup has an identifier");
        let found = self.records.get(identifier).copied();
        assert!(
            found.is_none_or(|record| record.count >= 1),
            "a record has a launch"
        );
        found
    }

    pub fn record_launch(&mut self, identifier: &str, now_seconds: i64) -> bool {
        if !identifier_is_valid(identifier) {
            return false;
        }
        if !self.records.contains_key(identifier) && self.records.len() >= RECORD_COUNT_MAX {
            self.evict_oldest();
        }
        let entry = self
            .records
            .entry(identifier.to_owned())
            .or_insert(LaunchRecord {
                count: 0,
                last_seconds: now_seconds,
            });
        entry.count = entry.count.saturating_add(1).min(LAUNCH_COUNT_MAX);
        entry.last_seconds = entry.last_seconds.max(now_seconds);
        assert!(entry.count >= 1, "a recorded launch counts");
        assert!(
            self.records.len() <= RECORD_COUNT_MAX,
            "the table stays bounded"
        );
        true
    }

    fn evict_oldest(&mut self) {
        assert!(!self.records.is_empty(), "eviction needs a record");
        let oldest = self
            .records
            .iter()
            .min_by_key(|(identifier, record)| (record.last_seconds, (*identifier).clone()))
            .map(|(identifier, _)| identifier.clone());
        if let Some(identifier) = oldest {
            self.records.remove(&identifier);
        }
        assert!(
            self.records.len() < RECORD_COUNT_MAX,
            "eviction frees a slot"
        );
    }

    #[must_use]
    pub fn score(&self, identifier: &str, now_seconds: i64) -> f64 {
        let Some(record) = self.records.get(identifier) else {
            return 0.0;
        };
        let age_seconds = (now_seconds - record.last_seconds).max(0);
        let age = f64::from(i32::try_from(age_seconds.min(i64::from(i32::MAX))).unwrap_or(0));
        let decay = (-age / HALF_LIFE_SECONDS * std::f64::consts::LN_2).exp();
        let recent_bonus = if age_seconds <= RECENT_BONUS_SECONDS {
            1.0
        } else {
            0.0
        };
        let score = f64::from(record.count) * decay + recent_bonus;
        assert!(score.is_finite(), "a score is finite");
        assert!(score >= 0.0, "a score is not negative");
        score
    }

    #[must_use]
    pub fn recent_identifiers(&self) -> Vec<String> {
        let mut records: Vec<(&String, &LaunchRecord)> = self.records.iter().collect();
        records.sort_by(|left, right| {
            right
                .1
                .last_seconds
                .cmp(&left.1.last_seconds)
                .then_with(|| left.0.cmp(right.0))
        });
        let identifiers: Vec<String> = records
            .into_iter()
            .map(|(identifier, _)| identifier.clone())
            .collect();
        assert_eq!(identifiers.len(), self.records.len(), "one for each record");
        assert!(
            identifiers.iter().all(|identifier| !identifier.is_empty()),
            "each identifier has text"
        );
        identifiers
    }

    #[must_use]
    pub fn frequent_identifiers(&self, prefix: &str, now_seconds: i64) -> Vec<String> {
        assert!(!prefix.is_empty(), "a prefix selects a kind of record");
        let mut scored: Vec<(f64, i64, &String)> = self
            .records
            .iter()
            .filter(|(identifier, _)| identifier.starts_with(prefix))
            .map(|(identifier, record)| {
                (
                    self.score(identifier, now_seconds),
                    record.last_seconds,
                    identifier,
                )
            })
            .collect();
        scored.sort_by(|left, right| {
            right
                .0
                .total_cmp(&left.0)
                .then_with(|| right.1.cmp(&left.1))
                .then_with(|| left.2.cmp(right.2))
        });
        let identifiers: Vec<String> = scored
            .into_iter()
            .map(|(_, _, identifier)| identifier.clone())
            .collect();
        assert!(
            identifiers.len() <= self.records.len(),
            "a subset of the records"
        );
        assert!(
            identifiers
                .iter()
                .all(|identifier| identifier.starts_with(prefix)),
            "each identifier has the prefix"
        );
        identifiers
    }

    #[must_use]
    pub fn serialize(&self) -> String {
        let mut identifiers: Vec<&String> = self.records.keys().collect();
        identifiers.sort();
        let mut text = String::new();
        for identifier in &identifiers {
            let record = self.records[*identifier];
            let line = [
                (*identifier).clone(),
                record.count.to_string(),
                record.last_seconds.to_string(),
            ]
            .join("\t");
            text.push_str(&line);
            text.push('\n');
        }
        assert_eq!(
            text.lines().count(),
            self.records.len(),
            "one line for each record"
        );
        assert!(
            text.is_empty() || text.ends_with('\n'),
            "the text ends with a line break"
        );
        text
    }

    #[must_use]
    pub fn parse(text: &str) -> UsageTable {
        let mut table = UsageTable::new();
        for line in text.lines().take(RECORD_COUNT_MAX) {
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() != 3 || !identifier_is_valid(fields[0]) {
                continue;
            }
            let (Ok(count), Ok(last_seconds)) =
                (fields[1].parse::<u32>(), fields[2].parse::<i64>())
            else {
                continue;
            };
            if count == 0 {
                continue;
            }
            let record = LaunchRecord {
                count: count.min(LAUNCH_COUNT_MAX),
                last_seconds,
            };
            table.records.insert(fields[0].to_owned(), record);
        }
        assert!(
            table.records.len() <= RECORD_COUNT_MAX,
            "the parsed table stays bounded"
        );
        assert!(
            table.records.values().all(|record| record.count >= 1),
            "each record counts"
        );
        table
    }
}
