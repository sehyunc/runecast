pub const ONE_EDIT_QUERY_LENGTH_MIN: usize = 4;
pub const TWO_EDIT_QUERY_LENGTH_MIN: usize = 8;
pub const COMPARED_LENGTH_MAX: usize = 64;
pub const SCATTERED_WORD_COUNT_MAX: usize = 8;
const _: () = assert!(
    ONE_EDIT_QUERY_LENGTH_MIN < TWO_EDIT_QUERY_LENGTH_MIN,
    "a longer query tolerates more edits"
);
const _: () = assert!(
    TWO_EDIT_QUERY_LENGTH_MIN <= COMPARED_LENGTH_MAX,
    "a compared query can tolerate two edits"
);

#[must_use]
pub fn edit_allowance(query_length: usize) -> usize {
    let allowance = if query_length >= TWO_EDIT_QUERY_LENGTH_MIN {
        2
    } else {
        usize::from(query_length >= ONE_EDIT_QUERY_LENGTH_MIN)
    };
    assert!(allowance <= 2, "at most two edits are tolerated");
    assert!(
        allowance == 0 || query_length >= ONE_EDIT_QUERY_LENGTH_MIN,
        "short queries tolerate no edit"
    );
    allowance
}

fn next_distance_row(
    query_character: char,
    previous_query_character: Option<char>,
    rows: (&[usize], &[usize]),
    word: &[char],
) -> Vec<usize> {
    let (before_previous, previous) = rows;
    assert_eq!(previous.len(), word.len() + 1, "a row spans the word");
    let mut row = vec![previous[0] + 1; word.len() + 1];
    for column in 1..=word.len() {
        let substitution = usize::from(word[column - 1] != query_character);
        let mut best = (previous[column] + 1)
            .min(row[column - 1] + 1)
            .min(previous[column - 1] + substitution);
        let transposed = column >= 2
            && previous_query_character == Some(word[column - 1])
            && word[column - 2] == query_character;
        if transposed && !before_previous.is_empty() {
            best = best.min(before_previous[column - 2] + 1);
        }
        row[column] = best;
    }
    assert_eq!(row.len(), previous.len(), "rows keep one width");
    row
}

#[must_use]
pub fn prefix_edit_distance(query: &[char], word: &[char]) -> usize {
    let query = &query[..query.len().min(COMPARED_LENGTH_MAX)];
    let word = &word[..word.len().min(COMPARED_LENGTH_MAX)];
    let mut before_previous: Vec<usize> = Vec::new();
    let mut previous: Vec<usize> = (0..=word.len()).collect();
    for (index, &character) in query.iter().enumerate() {
        let prior = index.checked_sub(1).map(|position| query[position]);
        let row = next_distance_row(character, prior, (&before_previous, &previous), word);
        before_previous = std::mem::replace(&mut previous, row);
    }
    let distance = previous.iter().copied().min().unwrap_or(query.len());
    assert!(
        distance <= query.len(),
        "deleting the query bounds the distance"
    );
    assert_eq!(
        previous.len(),
        word.len() + 1,
        "the last row spans the word"
    );
    distance
}

#[must_use]
pub fn tolerated_prefix_edits(query: &[char], word: &[char]) -> Option<usize> {
    let allowance = edit_allowance(query.len());
    if allowance == 0 || word.is_empty() {
        return None;
    }
    let distance = prefix_edit_distance(query, word);
    let tolerated = (distance <= allowance).then_some(distance);
    assert!(
        tolerated.is_none_or(|edits| edits <= 2),
        "at most two edits are tolerated"
    );
    if tolerated.is_some() {
        assert!(
            query.len() >= ONE_EDIT_QUERY_LENGTH_MIN,
            "only long queries tolerate edits"
        );
    }
    tolerated
}

#[must_use]
pub fn word_prefix_sequence(query: &[char], words: &[Vec<char>]) -> bool {
    if query.is_empty() || words.is_empty() || query.len() > COMPARED_LENGTH_MAX {
        return false;
    }
    let mut reachable = vec![vec![false; words.len() + 1]; query.len() + 1];
    reachable[0][0] = true;
    for consumed in 0..=query.len() {
        for word_index in 0..words.len() {
            if !reachable[consumed][word_index] {
                continue;
            }
            reachable[consumed][word_index + 1] = true;
            let word = &words[word_index];
            let shared = word
                .iter()
                .zip(&query[consumed..])
                .take_while(|(left, right)| left == right)
                .count();
            for taken in 1..=shared {
                reachable[consumed + taken][word_index + 1] = true;
            }
        }
    }
    let complete = reachable[query.len()].iter().any(|&state| state);
    assert!(reachable[0][0], "the empty prefix is reachable");
    if complete {
        assert!(
            query.len() <= words.iter().map(Vec::len).sum::<usize>(),
            "the words cover the query"
        );
    }
    complete
}

#[must_use]
pub fn subsequence_gap_count(needle: &[char], haystack: &[char]) -> Option<usize> {
    let mut position = 0usize;
    let mut previous_match: Option<usize> = None;
    let mut gaps = 0usize;
    for &wanted in needle {
        let offset = haystack[position..]
            .iter()
            .position(|&candidate| candidate == wanted)?;
        let found = position + offset;
        if previous_match.is_some_and(|last| found != last + 1) {
            gaps += 1;
        }
        previous_match = Some(found);
        position = found + 1;
    }
    assert!(position <= haystack.len(), "the scan stays in the haystack");
    assert!(gaps <= needle.len(), "each gap follows a matched character");
    Some(gaps)
}

fn piece_end(query: &[char], consumed: usize, word: &[char]) -> usize {
    assert!(consumed <= query.len(), "the piece starts inside the query");
    let mut end = consumed;
    for &character in word {
        if end < query.len() && query[end] == character {
            end += 1;
        }
    }
    assert!(end >= consumed, "a piece never moves back");
    assert!(end - consumed <= word.len(), "a piece fits in its word");
    end
}

#[must_use]
pub fn scattered_word_pieces(query: &[char], words: &[Vec<char>]) -> Option<usize> {
    if query.is_empty() || query.len() > COMPARED_LENGTH_MAX {
        return None;
    }
    let words = &words[..words.len().min(SCATTERED_WORD_COUNT_MAX)];
    let mut consumed_by_selection: Vec<Option<usize>> = vec![None; 1 << words.len()];
    consumed_by_selection[0] = Some(0);
    let mut fewest: Option<usize> = None;
    for selection in 0..consumed_by_selection.len() {
        let Some(consumed) = consumed_by_selection[selection] else {
            continue;
        };
        let pieces = selection.count_ones() as usize;
        if consumed == query.len() {
            fewest = Some(fewest.map_or(pieces, |best| best.min(pieces)));
            continue;
        }
        for (index, word) in words.iter().enumerate() {
            let anchored = selection != 0 || word.first() == Some(&query[0]);
            let end = piece_end(query, consumed, word);
            if selection & (1 << index) != 0 || !anchored || end == consumed {
                continue;
            }
            let next = &mut consumed_by_selection[selection | (1 << index)];
            *next = Some(next.map_or(end, |known| known.max(end)));
        }
    }
    assert!(
        fewest.is_none_or(|pieces| pieces >= 1 && pieces <= words.len()),
        "each piece takes a distinct word"
    );
    assert_eq!(
        consumed_by_selection[0],
        Some(0),
        "no word consumes nothing"
    );
    fewest
}
