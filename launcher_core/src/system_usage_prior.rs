use std::collections::HashMap;

pub const PRIOR_HALF_LIFE_SECONDS: f64 = 14.0 * 24.0 * 3600.0;
pub const PRIOR_SCORE_MAX: f64 = 1.0;
pub const PRIOR_USE_COUNT_SATURATION: u32 = 1000;
pub const PRIOR_RECORD_COUNT_MAX: usize = 8192;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemUsageRecord {
    pub identifier: String,
    pub last_used_seconds: i64,
    pub use_count: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SystemUsagePrior {
    records: HashMap<String, SystemUsageRecord>,
}

fn record_is_valid(record: &SystemUsageRecord) -> bool {
    let valid = record.identifier.starts_with('/')
        && !record.identifier.contains('\n')
        && !record.identifier.contains('\t')
        && record.last_used_seconds > 0;
    if valid {
        assert!(
            !record.identifier.is_empty(),
            "a valid record has an identifier"
        );
        assert!(record.last_used_seconds > 0, "a valid date is after 1970");
    }
    valid
}

fn frequency_weight(use_count: Option<u32>) -> f64 {
    let count = use_count.unwrap_or(1).clamp(1, PRIOR_USE_COUNT_SATURATION);
    let weight =
        (1.0 + f64::from(count).ln_1p()) / (1.0 + f64::from(PRIOR_USE_COUNT_SATURATION).ln_1p());
    assert!(weight > 0.0, "a used application has weight");
    assert!(weight <= 1.0, "the weight saturates");
    weight
}

impl SystemUsagePrior {
    #[must_use]
    pub fn from_records(records: Vec<SystemUsageRecord>) -> SystemUsagePrior {
        let mut table: HashMap<String, SystemUsageRecord> = HashMap::new();
        for record in records.into_iter().take(PRIOR_RECORD_COUNT_MAX) {
            if record_is_valid(&record) {
                table.insert(record.identifier.clone(), record);
            }
        }
        assert!(
            table.len() <= PRIOR_RECORD_COUNT_MAX,
            "the prior stays bounded"
        );
        assert!(
            table.values().all(record_is_valid),
            "every kept record is valid"
        );
        SystemUsagePrior { records: table }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        let count = self.records.len();
        assert!(count <= PRIOR_RECORD_COUNT_MAX, "the prior stays bounded");
        assert_eq!(count == 0, self.records.is_empty(), "the count agrees");
        count
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        let empty = self.records.is_empty();
        assert_eq!(empty, self.len() == 0, "emptiness agrees with the count");
        if empty {
            assert!(self.records.keys().next().is_none(), "no key");
        }
        empty
    }

    #[must_use]
    pub fn score(&self, identifier: &str, now_seconds: i64) -> f64 {
        let Some(record) = self.records.get(identifier) else {
            return 0.0;
        };
        let age_seconds = (now_seconds - record.last_used_seconds).clamp(0, i64::from(i32::MAX));
        let age = f64::from(i32::try_from(age_seconds).expect("the age is clamped"));
        let decay = (-age / PRIOR_HALF_LIFE_SECONDS * std::f64::consts::LN_2).exp();
        let score = PRIOR_SCORE_MAX * decay * frequency_weight(record.use_count);
        assert!(score.is_finite(), "a prior is finite");
        assert!(
            (0.0..=PRIOR_SCORE_MAX).contains(&score),
            "a prior stays below one launch"
        );
        score
    }

    #[must_use]
    pub fn recent_identifiers(&self) -> Vec<String> {
        let mut records: Vec<&SystemUsageRecord> = self.records.values().collect();
        records.sort_by(|left, right| {
            right
                .last_used_seconds
                .cmp(&left.last_used_seconds)
                .then_with(|| left.identifier.cmp(&right.identifier))
        });
        let identifiers: Vec<String> = records
            .into_iter()
            .map(|record| record.identifier.clone())
            .collect();
        assert_eq!(identifiers.len(), self.records.len(), "one for each record");
        assert!(
            identifiers
                .iter()
                .all(|identifier| identifier.starts_with('/')),
            "each identifier is a path"
        );
        identifiers
    }
}
