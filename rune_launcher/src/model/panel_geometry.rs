use launcher_core::command_hold::VisibleRowSpan;
use launcher_core::launcher_navigation::EMOJI_COLUMNS;

pub const PANEL_WIDTH: f64 = 750.0;
pub const PANEL_HEIGHT: f64 = 475.0;
pub const SEARCH_BAND_HEIGHT: f64 = 60.0;
pub const ACTION_BAR_HEIGHT: f64 = 44.0;
pub const ROW_HEIGHT: f64 = 38.0;
pub const SECTION_HEADER_HEIGHT: f64 = 28.0;
pub const EMOJI_CELL_SIZE: f64 = 83.0;
pub const EMOJI_CELL_GAP: f64 = 8.0;
pub const CALCULATION_CARD_HEIGHT: f64 = 124.0;
pub const CALCULATION_ROW_HEIGHT: f64 = 132.0;
pub const CONTENT_INSET: f64 = 16.0;
pub const SEARCH_TEXT_X: f64 = 48.0;
pub const CLIPBOARD_LIST_WIDTH_FRACTION: f64 = 0.42;
pub const CORNER_RADIUS: f64 = 29.0;
pub const EMOJI_VISIBLE_ROW_COUNT_MAX: u32 = 64;
pub const LIST_BOTTOM_GAP: f64 = 4.0;
pub const LIST_TOP_GAP_WITHOUT_HEADER: f64 = 8.0;

#[must_use]
pub fn list_top(shows_header: bool) -> f64 {
    let top = SEARCH_BAND_HEIGHT
        + if shows_header {
            SECTION_HEADER_HEIGHT
        } else {
            LIST_TOP_GAP_WITHOUT_HEADER
        };
    assert!(
        top >= SEARCH_BAND_HEIGHT,
        "the list starts below the search band"
    );
    assert!(top < PANEL_HEIGHT, "the list starts inside the panel");
    top
}

#[must_use]
pub fn list_height(shows_header: bool) -> f64 {
    let height = PANEL_HEIGHT - ACTION_BAR_HEIGHT - LIST_BOTTOM_GAP - list_top(shows_header);
    assert!(height > 0.0, "the list has room");
    assert!(height < PANEL_HEIGHT, "the list fits in the panel");
    height
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenRectangle {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[must_use]
pub fn panel_frame(visible_frame: ScreenRectangle) -> ScreenRectangle {
    assert!(visible_frame.width > 0.0, "a screen has a width");
    assert!(visible_frame.height > 0.0, "a screen has a height");
    let top_y =
        visible_frame.y + visible_frame.height - visible_frame.height / 3.0 + PANEL_HEIGHT / 2.0;
    let frame = ScreenRectangle {
        x: (visible_frame.x + (visible_frame.width - PANEL_WIDTH) / 2.0).round(),
        y: (top_y - PANEL_HEIGHT).round(),
        width: PANEL_WIDTH,
        height: PANEL_HEIGHT,
    };
    assert!(
        (frame.y + frame.height - top_y.round()).abs() <= 1.0,
        "the top edge is fixed"
    );
    assert!(
        (frame.width - PANEL_WIDTH).abs() < f64::EPSILON,
        "the panel has a fixed width"
    );
    frame
}

#[must_use]
pub fn top_left_origin(frame: ScreenRectangle, primary_screen_height: f64) -> (f64, f64) {
    assert!(
        primary_screen_height > 0.0,
        "the primary screen has a height"
    );
    assert!(frame.height >= 0.0, "a frame has no negative height");
    let origin = (frame.x, primary_screen_height - frame.y - frame.height);
    assert!(origin.0.is_finite(), "the origin is finite");
    assert!(origin.1.is_finite(), "the origin is finite");
    origin
}

#[must_use]
pub fn emoji_row_count(glyph_count: usize) -> usize {
    let rows = glyph_count.div_ceil(EMOJI_COLUMNS);
    assert!(rows * EMOJI_COLUMNS >= glyph_count, "every glyph has a row");
    assert!(rows <= glyph_count, "a row holds one glyph at least");
    rows
}

#[must_use]
pub fn emoji_visible_row_count(list_height: f64) -> usize {
    assert!(list_height >= 0.0, "a list has no negative height");
    let pitch = EMOJI_CELL_SIZE + EMOJI_CELL_GAP;
    let mut rows: u32 = 0;
    while rows < EMOJI_VISIBLE_ROW_COUNT_MAX
        && f64::from(rows + 1) * pitch - EMOJI_CELL_GAP <= list_height
    {
        rows += 1;
    }
    assert!(
        rows <= EMOJI_VISIBLE_ROW_COUNT_MAX,
        "a panel shows few emoji rows"
    );
    usize::try_from(rows.max(1)).expect("a small row count fits a usize")
}

#[must_use]
pub fn first_visible_row(
    current_first: usize,
    selected_row: usize,
    visible_rows: usize,
    row_count: usize,
) -> usize {
    assert!(visible_rows > 0, "the grid shows a row");
    assert!(
        selected_row < row_count.max(1),
        "the selection is in the grid"
    );
    let first = if selected_row < current_first {
        selected_row
    } else if selected_row >= current_first + visible_rows {
        selected_row + 1 - visible_rows
    } else {
        current_first
    };
    let bounded = first.min(row_count.saturating_sub(visible_rows));
    assert!(
        bounded <= selected_row,
        "the selected row is below the first row"
    );
    assert!(
        selected_row < bounded + visible_rows,
        "the selected row is visible"
    );
    bounded
}

#[must_use]
pub fn emoji_line_bottom(first_line: usize, line: usize, section_starts: &[bool]) -> f64 {
    assert!(first_line <= line, "the line is at or below the first line");
    assert!(line < section_starts.len(), "the line is in the grid");
    let inline_headers = section_starts[first_line + 1..=line]
        .iter()
        .filter(|starts| **starts)
        .count();
    let line_count = u32::try_from(line - first_line + 1).unwrap_or(u32::MAX);
    let header_count = u32::try_from(inline_headers).unwrap_or(u32::MAX);
    let bottom = f64::from(line_count) * (EMOJI_CELL_SIZE + EMOJI_CELL_GAP) - EMOJI_CELL_GAP
        + f64::from(header_count) * (SECTION_HEADER_HEIGHT + EMOJI_CELL_GAP);
    assert!(bottom >= EMOJI_CELL_SIZE, "a line has the height of a cell");
    bottom
}

#[must_use]
pub fn emoji_first_line(
    current_first: usize,
    selected_line: usize,
    section_starts: &[bool],
    list_height: f64,
) -> usize {
    assert!(
        selected_line < section_starts.len(),
        "the selection is in the grid"
    );
    assert!(list_height > 0.0, "the list has room");
    let mut first = current_first.min(selected_line);
    while first < selected_line
        && emoji_line_bottom(first, selected_line, section_starts) > list_height
    {
        first += 1;
    }
    assert!(first <= selected_line, "the selected line is visible");
    first
}

#[must_use]
pub fn centered_image_frame(natural_size: [f32; 2], bounds: [f32; 4]) -> [f32; 4] {
    let [natural_width, natural_height] = natural_size;
    let [left, top, width, height] = bounds;
    assert!(natural_width > 0.0, "an image has a size");
    assert!(natural_height > 0.0, "an image has a size");
    assert!(width > 0.0, "the bounds have room");
    assert!(height > 0.0, "the bounds have room");
    let scale = (width / natural_width)
        .min(height / natural_height)
        .min(1.0);
    let frame_width = natural_width * scale;
    let frame_height = natural_height * scale;
    let frame = [
        left + (width - frame_width) / 2.0,
        top + (height - frame_height) / 2.0,
        frame_width,
        frame_height,
    ];
    assert!(frame_width <= width * 1.0001, "the image fits the width");
    assert!(frame_height <= height * 1.0001, "the image fits the height");
    frame
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowExtent {
    pub top: f32,
    pub height: f32,
}

pub const ROW_VISIBILITY_TOLERANCE: f32 = 0.5;

#[must_use]
pub fn visible_row_span(
    extents: &[RowExtent],
    scroll_offset: f32,
    visible_height: f32,
) -> VisibleRowSpan {
    assert!(scroll_offset.is_finite(), "a scroll offset is finite");
    assert!(visible_height.is_finite(), "a visible height is finite");
    let top = scroll_offset - ROW_VISIBILITY_TOLERANCE;
    let bottom = scroll_offset + visible_height + ROW_VISIBILITY_TOLERANCE;
    let first = extents.iter().position(|extent| extent.top >= top);
    let span = match first {
        Some(first) => VisibleRowSpan {
            first,
            count: extents[first..]
                .iter()
                .take_while(|extent| extent.top + extent.height <= bottom)
                .count(),
        },
        None => VisibleRowSpan { first: 0, count: 0 },
    };
    assert!(
        span.first == 0 || span.first < extents.len(),
        "the first visible row is a row"
    );
    assert!(
        span.first + span.count <= extents.len(),
        "the visible rows are rows"
    );
    span
}
