use crate::launcher_navigation::GridDirection;
use crate::launcher_state::{EMOJI_RESULT_LIMIT, ROOT_RESULT_LIMIT};

pub const SUGGESTIONS_TITLE: &str = "Suggestions";
pub const COMMANDS_TITLE: &str = "Commands";
pub const RESULTS_TITLE: &str = "Results";
pub const FREQUENTLY_USED_TITLE: &str = "Frequently Used";
pub const SUGGESTION_ROW_COUNT: usize = 5;
pub const FREQUENT_EMOJI_COUNT_MAX: usize = 16;
pub const EMOJI_SEARCH_RESULT_LIMIT: usize = 200;
const _: () = assert!(
    SUGGESTION_ROW_COUNT <= ROOT_RESULT_LIMIT,
    "the suggestions fit the root list"
);
const _: () = assert!(
    FREQUENT_EMOJI_COUNT_MAX <= EMOJI_RESULT_LIMIT,
    "the frequent emoji fit the emoji list"
);
const _: () = assert!(
    EMOJI_SEARCH_RESULT_LIMIT <= EMOJI_RESULT_LIMIT,
    "the shown emoji results are a part of the searched results"
);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowSection {
    pub title: String,
    pub first_row: usize,
    pub row_count: usize,
    pub item_count: Option<usize>,
    pub count_is_lower_bound: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridLine {
    pub section: usize,
    pub first: usize,
    pub count: usize,
}

impl RowSection {
    #[must_use]
    pub fn new(title: &str, first_row: usize, row_count: usize) -> RowSection {
        assert!(!title.is_empty(), "a section has a title");
        assert!(row_count >= 1, "a section holds a row");
        RowSection {
            title: title.to_owned(),
            first_row,
            row_count,
            item_count: None,
            count_is_lower_bound: false,
        }
    }

    #[must_use]
    pub fn counted(mut self, item_count: usize, count_is_lower_bound: bool) -> RowSection {
        assert!(item_count >= 1, "a counted section holds an item");
        if count_is_lower_bound {
            assert!(
                item_count == self.row_count,
                "a bound counts the shown rows"
            );
        }
        self.item_count = Some(item_count);
        self.count_is_lower_bound = count_is_lower_bound;
        self
    }
}

#[must_use]
pub fn consecutive_sections(parts: &[(&str, usize)]) -> Vec<RowSection> {
    let mut sections: Vec<RowSection> = Vec::new();
    let mut first_row = 0;
    for (title, row_count) in parts.iter().filter(|(_, count)| *count > 0) {
        sections.push(RowSection::new(title, first_row, *row_count));
        first_row += row_count;
    }
    assert!(
        sections.len() <= parts.len(),
        "one section at most per part"
    );
    assert!(
        sections_are_contiguous(&sections, first_row),
        "the sections tile the rows"
    );
    sections
}

#[must_use]
pub fn sections_are_contiguous(sections: &[RowSection], row_count: usize) -> bool {
    let mut expected_first = 0;
    for section in sections {
        if section.first_row != expected_first || section.row_count == 0 {
            return false;
        }
        expected_first += section.row_count;
    }
    let contiguous = expected_first == row_count;
    assert!(
        !contiguous || sections.is_empty() || row_count > 0,
        "sections hold rows"
    );
    if contiguous {
        assert!(sections.len() <= row_count, "each section holds a row");
    }
    contiguous
}

#[must_use]
pub fn grid_lines(sections: &[RowSection], columns: usize) -> Vec<GridLine> {
    assert!(columns > 0, "a grid has columns");
    let mut lines: Vec<GridLine> = Vec::new();
    for (section_index, section) in sections.iter().enumerate() {
        let end = section.first_row + section.row_count;
        let mut first = section.first_row;
        while first < end {
            let count = columns.min(end - first);
            lines.push(GridLine {
                section: section_index,
                first,
                count,
            });
            first += count;
        }
    }
    assert!(
        lines
            .iter()
            .all(|line| line.count >= 1 && line.count <= columns),
        "a line holds one to the column count of cells"
    );
    assert!(
        lines.windows(2).all(|pair| pair[0].first < pair[1].first),
        "the lines are ordered"
    );
    lines
}

#[must_use]
pub fn moved_sectioned_grid_selection(
    current: Option<usize>,
    direction: GridDirection,
    columns: usize,
    sections: &[RowSection],
) -> Option<usize> {
    let lines = grid_lines(sections, columns);
    let last_line = lines.last()?;
    let count = last_line.first + last_line.count;
    let start = current.unwrap_or(0).min(count - 1);
    let line_index = grid_line_of_cell(&lines, start).expect("every cell is on a line");
    let column = start - lines[line_index].first;
    let at_line = |index: usize| {
        let line = lines[index];
        line.first + column.min(line.count - 1)
    };
    let next = match direction {
        GridDirection::Left => start.saturating_sub(1),
        GridDirection::Right => (start + 1).min(count - 1),
        GridDirection::Up => line_index.checked_sub(1).map_or(start, at_line),
        GridDirection::Down => {
            if line_index + 1 < lines.len() {
                at_line(line_index + 1)
            } else {
                start
            }
        }
    };
    assert!(next < count, "the selection stays in the grid");
    assert!(
        next.abs_diff(start) <= 2 * columns,
        "a move crosses one line at most"
    );
    Some(next)
}

#[must_use]
pub fn grid_line_of_cell(lines: &[GridLine], cell: usize) -> Option<usize> {
    let line = lines
        .iter()
        .position(|line| cell >= line.first && cell < line.first + line.count);
    assert!(
        line.is_none_or(|index| index < lines.len()),
        "the line exists"
    );
    assert!(
        line.is_none_or(|index| lines[index].first <= cell),
        "the line holds the cell"
    );
    line
}
