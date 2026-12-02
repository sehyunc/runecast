use crate::clipboard::{ContentKind, HistoryEntry, entry_title};

pub const INFORMATION_TITLE: &str = "Information";
pub const SOURCE_LABEL: &str = "Source";
pub const TYPE_LABEL: &str = "Type";
pub const CHARACTER_COUNT_LABEL: &str = "Characters";
pub const WORD_COUNT_LABEL: &str = "Words";
pub const COPIED_LABEL: &str = "Last copied";
pub const FIRST_COPIED_LABEL: &str = "First copied";
pub const COPY_COUNT_LABEL: &str = "Times copied";
pub const DIMENSIONS_LABEL: &str = "Dimensions";
pub const SIZE_LABEL: &str = "Size";
pub const IMAGE_TYPE_TITLE: &str = "Image";
pub const DIMENSION_DISPLAY_SEPARATOR: char = '\u{00D7}';
pub const BYTES_PER_KILOBYTE: u64 = 1000;
pub const BYTES_PER_MEGABYTE: u64 = 1_000_000;
const _: () = assert!(
    BYTES_PER_MEGABYTE == BYTES_PER_KILOBYTE * BYTES_PER_KILOBYTE,
    "a megabyte is a thousand kilobytes"
);
pub const SHORT_MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
pub const UNKNOWN_SOURCE: &str = "Unknown";
pub const UNTITLED_MARKUP_TITLE: &str = "Untitled";
pub const IMAGE_DIMENSION_SEPARATOR: char = 'x';
pub const LEGACY_IMAGE_DIMENSION_SEPARATOR: char = '\u{00D7}';
pub const TODAY_TITLE: &str = "Today";
pub const YESTERDAY_TITLE: &str = "Yesterday";
pub const SECONDS_PER_DAY: i64 = 86_400;
pub const UTC_OFFSET_SECONDS_MAX: i32 = 18 * 3600;
pub const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarDate {
    pub year: i64,
    pub month: u32,
    pub day: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockTime {
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InformationRow {
    pub label: String,
    pub value: String,
}

fn small_number(value: i64) -> u32 {
    assert!(value >= 0, "a calendar field is not negative");
    assert!(value < 100_000, "a calendar field is small");
    u32::try_from(value).expect("a small calendar field fits 32 bits")
}

#[must_use]
pub fn local_day_number(seconds: i64, utc_offset_seconds: i32) -> i64 {
    assert!(
        utc_offset_seconds.unsigned_abs() <= UTC_OFFSET_SECONDS_MAX.unsigned_abs(),
        "an offset is within eighteen hours"
    );
    let local = seconds.saturating_add(i64::from(utc_offset_seconds));
    let day = local.div_euclid(SECONDS_PER_DAY);
    assert!(
        local - day * SECONDS_PER_DAY < SECONDS_PER_DAY,
        "the day holds the instant"
    );
    day
}

#[must_use]
pub fn calendar_date(day_number: i64) -> CalendarDate {
    assert!(
        day_number.unsigned_abs() < 1_000_000_000,
        "a day number stays in the calendar range"
    );
    let shifted = day_number + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let date = CalendarDate {
        year,
        month: small_number(month),
        day: small_number(day),
    };
    assert!((1..=12).contains(&date.month), "a month is one to twelve");
    assert!((1..=31).contains(&date.day), "a day is one to thirty-one");
    date
}

#[must_use]
pub fn clock_time(seconds: i64, utc_offset_seconds: i32) -> ClockTime {
    let day = local_day_number(seconds, utc_offset_seconds);
    let local = seconds.saturating_add(i64::from(utc_offset_seconds));
    let of_day = local - day * SECONDS_PER_DAY;
    let time = ClockTime {
        hour: small_number(of_day / 3600),
        minute: small_number(of_day % 3600 / 60),
        second: small_number(of_day % 60),
    };
    assert!(time.hour < 24, "an hour is below twenty-four");
    assert!(time.minute < 60, "minutes and seconds are below sixty");
    assert!(time.second < 60, "minutes and seconds are below sixty");
    time
}

#[must_use]
pub fn long_date_text(date: CalendarDate) -> String {
    assert!((1..=12).contains(&date.month), "a month is one to twelve");
    let month_index = usize::try_from(date.month - 1).expect("a month index is small");
    let text = format!("{} {}, {}", MONTH_NAMES[month_index], date.day, date.year);
    assert!(
        text.starts_with(MONTH_NAMES[month_index]),
        "the month leads"
    );
    text
}

#[must_use]
pub fn day_title(captured_seconds: i64, now_seconds: i64, utc_offset_seconds: i32) -> String {
    assert!(captured_seconds >= 0, "a capture time is not negative");
    let now_seconds = now_seconds.max(captured_seconds);
    let captured_day = local_day_number(captured_seconds, utc_offset_seconds);
    let today = local_day_number(now_seconds, utc_offset_seconds);
    let title = if captured_day == today {
        TODAY_TITLE.to_owned()
    } else if captured_day == today - 1 {
        YESTERDAY_TITLE.to_owned()
    } else {
        long_date_text(calendar_date(captured_day))
    };
    assert!(!title.is_empty(), "a day has a title");
    assert!(captured_day <= today, "a capture is not in the future");
    title
}

#[must_use]
pub fn clock_text(time: ClockTime) -> String {
    assert!(time.hour < 24, "an hour is below twenty-four");
    assert!(time.minute < 60, "a minute is below sixty");
    let meridiem = if time.hour < 12 { "AM" } else { "PM" };
    let hour = match time.hour % 12 {
        0 => 12,
        other => other,
    };
    let text = format!("{hour}:{:02}:{:02} {meridiem}", time.minute, time.second);
    assert!(text.ends_with('M'), "the time names its half of the day");
    text
}

#[must_use]
pub fn copied_text(captured_seconds: i64, now_seconds: i64, utc_offset_seconds: i32) -> String {
    let day = day_title(captured_seconds, now_seconds, utc_offset_seconds);
    let time = clock_text(clock_time(captured_seconds, utc_offset_seconds));
    let text = format!("{day} at {time}");
    assert!(text.starts_with(&day), "the day leads the text");
    assert!(text.ends_with(&time), "the time ends the text");
    text
}

#[must_use]
pub fn word_count(text: &str) -> usize {
    let count = text.split_whitespace().count();
    assert!(count <= text.len(), "each word has a character");
    assert!(count == 0 || !text.trim().is_empty(), "a word has text");
    count
}

#[must_use]
pub fn content_kind_label(kind: ContentKind) -> &'static str {
    let label = match kind {
        ContentKind::Text => "Text",
        ContentKind::Html => "HTML",
        ContentKind::Png => "PNG Image",
        ContentKind::Jpeg => "JPEG Image",
    };
    assert!(!label.is_empty(), "a kind has a label");
    assert!(label.is_ascii(), "a label is ASCII");
    label
}

#[must_use]
pub fn payload_extension(kind: ContentKind) -> &'static str {
    let extension = match kind {
        ContentKind::Text => "txt",
        ContentKind::Html => "html",
        ContentKind::Png => "png",
        ContentKind::Jpeg => "jpg",
    };
    assert!(!extension.is_empty(), "a payload has an extension");
    assert!(!extension.contains('.'), "an extension has no dot");
    extension
}

#[must_use]
pub fn is_image(kind: ContentKind) -> bool {
    let image = matches!(kind, ContentKind::Png | ContentKind::Jpeg);
    if image {
        assert!(kind != ContentKind::Text, "text is not an image");
        assert!(kind != ContentKind::Html, "markup is not an image");
    }
    image
}

#[must_use]
pub fn image_preview_title(width_pixels: u32, height_pixels: u32) -> String {
    let title = format!("Image ({width_pixels}{IMAGE_DIMENSION_SEPARATOR}{height_pixels})");
    assert!(title.starts_with("Image ("), "the title names the kind");
    assert!(title.ends_with(')'), "the size is in parentheses");
    title
}

#[must_use]
pub fn list_title(entry: &HistoryEntry) -> String {
    let title = if entry.kind == ContentKind::Html {
        UNTITLED_MARKUP_TITLE.to_owned()
    } else if is_image(entry.kind) {
        entry_title(entry).replace(LEGACY_IMAGE_DIMENSION_SEPARATOR, "x")
    } else {
        entry_title(entry)
    };
    if is_image(entry.kind) {
        assert!(
            !title.contains(LEGACY_IMAGE_DIMENSION_SEPARATOR),
            "an image title uses a lowercase x"
        );
    }
    assert!(
        entry.kind != ContentKind::Html || title == UNTITLED_MARKUP_TITLE,
        "markup has a document title"
    );
    assert!(!title.contains('\n'), "a title is one line");
    title
}

#[must_use]
pub fn image_dimensions(preview: &str) -> Option<(u32, u32)> {
    let inner = preview
        .trim()
        .strip_prefix("Image (")?
        .strip_suffix(')')?
        .replace(LEGACY_IMAGE_DIMENSION_SEPARATOR, "x");
    let (width, height) = inner.split_once(IMAGE_DIMENSION_SEPARATOR)?;
    let dimensions = (
        width.trim().parse::<u32>().ok()?,
        height.trim().parse::<u32>().ok()?,
    );
    assert!(!inner.is_empty(), "a size has digits");
    assert!(
        inner.contains(IMAGE_DIMENSION_SEPARATOR),
        "a size has a separator"
    );
    Some(dimensions)
}

#[must_use]
pub fn byte_count_text(byte_count: u64) -> String {
    let text = if byte_count < BYTES_PER_KILOBYTE {
        format!("{byte_count} bytes")
    } else if byte_count < BYTES_PER_MEGABYTE {
        let kilobytes = (byte_count + BYTES_PER_KILOBYTE / 2) / BYTES_PER_KILOBYTE;
        format!("{kilobytes} kB")
    } else {
        let tenths = (byte_count + BYTES_PER_MEGABYTE / 20) / (BYTES_PER_MEGABYTE / 10);
        format!("{}.{} MB", tenths / 10, tenths % 10)
    };
    assert!(
        text.starts_with(|character: char| character.is_ascii_digit()),
        "a size has digits"
    );
    assert!(
        text.ends_with('B') || text.ends_with("bytes"),
        "a size names its unit"
    );
    text
}

#[must_use]
pub fn first_copied_text(
    captured_seconds: i64,
    now_seconds: i64,
    utc_offset_seconds: i32,
) -> String {
    let captured_day = local_day_number(captured_seconds, utc_offset_seconds);
    let today = local_day_number(now_seconds.max(captured_seconds), utc_offset_seconds);
    let day = if captured_day >= today - 1 {
        day_title(captured_seconds, now_seconds, utc_offset_seconds)
    } else {
        let date = calendar_date(captured_day);
        let month_index = usize::try_from(date.month - 1).expect("a month index is small");
        format!(
            "{} {}, {}",
            SHORT_MONTH_NAMES[month_index], date.day, date.year
        )
    };
    let time = clock_text(clock_time(captured_seconds, utc_offset_seconds));
    let text = format!("{day} at {time}");
    assert!(text.ends_with(&time), "the time ends the text");
    assert!(captured_day <= today, "a capture is not in the future");
    text
}

#[must_use]
pub fn information_type_title(kind: ContentKind) -> Option<&'static str> {
    let title = match kind {
        ContentKind::Text => Some("Text"),
        ContentKind::Html => None,
        ContentKind::Png | ContentKind::Jpeg => Some(IMAGE_TYPE_TITLE),
    };
    assert!(
        title.is_some() || kind == ContentKind::Html,
        "only markup has no type row"
    );
    assert!(
        title.is_none_or(|text| !text.is_empty()),
        "a type has a title"
    );
    title
}

fn image_rows(entry: &HistoryEntry) -> Vec<InformationRow> {
    let mut rows = Vec::new();
    if let Some((width, height)) = image_dimensions(&entry.preview) {
        rows.push(information_row(
            DIMENSIONS_LABEL,
            format!("{width}{DIMENSION_DISPLAY_SEPARATOR}{height}"),
        ));
    }
    if entry.byte_count > 0 {
        rows.push(information_row(
            SIZE_LABEL,
            byte_count_text(entry.byte_count),
        ));
    }
    assert!(is_image(entry.kind), "only an image has image rows");
    assert!(rows.len() <= 2, "an image adds two rows at most");
    rows
}

fn information_row(label: &str, value: String) -> InformationRow {
    assert!(!label.is_empty(), "an information row has a label");
    assert!(!label.contains('\n'), "a label is one line");
    InformationRow {
        label: label.to_owned(),
        value,
    }
}

#[must_use]
pub fn information_rows(
    entry: &HistoryEntry,
    now_seconds: i64,
    utc_offset_seconds: i32,
) -> Vec<InformationRow> {
    let source = if entry.source.is_empty() {
        UNKNOWN_SOURCE
    } else {
        entry.source.as_str()
    };
    let mut rows = vec![information_row(SOURCE_LABEL, source.to_owned())];
    if let Some(title) = information_type_title(entry.kind) {
        rows.push(information_row(TYPE_LABEL, title.to_owned()));
    }
    if is_image(entry.kind) {
        rows.extend(image_rows(entry));
    }
    if entry.kind == ContentKind::Text {
        rows.push(information_row(
            CHARACTER_COUNT_LABEL,
            entry.preview.chars().count().to_string(),
        ));
        rows.push(information_row(
            WORD_COUNT_LABEL,
            word_count(&entry.preview).to_string(),
        ));
    }
    rows.push(information_row(
        COPY_COUNT_LABEL,
        entry.copy_count.max(1).to_string(),
    ));
    let captured = entry.captured_seconds.max(0);
    rows.push(information_row(
        COPIED_LABEL,
        copied_text(captured, now_seconds, utc_offset_seconds),
    ));
    if entry.copy_count > 1 {
        let first = entry.first_captured_seconds.clamp(0, captured);
        rows.push(information_row(
            FIRST_COPIED_LABEL,
            first_copied_text(first, now_seconds, utc_offset_seconds),
        ));
    }
    assert_eq!(rows[0].label, SOURCE_LABEL, "the source leads");
    assert!(
        rows.len() >= 3,
        "every item has a source, a count and a time"
    );
    rows
}
