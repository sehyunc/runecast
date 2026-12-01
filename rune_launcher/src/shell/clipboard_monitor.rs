use crate::shell::data_directory::{DataDirectory, HISTORY_FILE_NAME};
use crate::shell::system_services::{
    HTML_TYPE, PasteboardContent, TEXT_TYPE, frontmost_application_name, pasteboard_change_count,
    pasteboard_data, pasteboard_text, pasteboard_types, wall_clock_seconds,
};
use launcher_core::clipboard::{
    CaptureDecision, ContentKind, History, HistoryEntry, JPEG_TYPE, PNG_TYPE, RecordOutcome,
    capture_decision, private_pasteboard_type,
};
use launcher_core::clipboard_presentation::image_preview_title;
use launcher_core::clipboard_presentation::{is_image, payload_extension};
use launcher_core::content_digest::fnv1a_digest;
use launcher_core::markup_text::markup_text;
use rune_launcher::model::image_dimensions::{jpeg_dimensions, png_dimensions};

pub const POLL_INTERVAL_MILLISECONDS: u64 = 500;
pub const UNKNOWN_SOURCE: &str = "Unknown";
pub const WATCH_ITERATION_COUNT_MAX: u64 = u64::MAX;

pub fn watch_pasteboard(on_change: impl Fn() + Send + 'static) -> bool {
    let interval = std::time::Duration::from_millis(POLL_INTERVAL_MILLISECONDS);
    let spawned = std::thread::Builder::new()
        .name("rune_launcher.pasteboard_watcher".to_owned())
        .spawn(move || {
            let mut last_change_count = objc2::rc::autoreleasepool(|_| pasteboard_change_count());
            for _ in 0..WATCH_ITERATION_COUNT_MAX {
                std::thread::sleep(interval);
                let change_count = objc2::rc::autoreleasepool(|_| pasteboard_change_count());
                if change_count != last_change_count {
                    last_change_count = change_count;
                    on_change();
                }
            }
        });
    let started = spawned.is_ok();
    assert!(!interval.is_zero(), "the watcher sleeps between reads");
    assert!(
        interval.as_millis() < 10_000,
        "the watcher notices a copy within seconds"
    );
    started
}

pub struct CapturedItem {
    pub kind: ContentKind,
    pub payload: Vec<u8>,
    pub plain_text: Option<String>,
    pub preview: String,
}

fn read_item(kind: ContentKind) -> Option<CapturedItem> {
    let item = match kind {
        ContentKind::Text => pasteboard_text(TEXT_TYPE).map(|text| CapturedItem {
            kind,
            payload: text.clone().into_bytes(),
            plain_text: Some(text.clone()),
            preview: text,
        }),
        ContentKind::Html => pasteboard_data(HTML_TYPE).map(|markup| {
            let plain = pasteboard_text(TEXT_TYPE)
                .unwrap_or_else(|| markup_text(&String::from_utf8_lossy(&markup)));
            CapturedItem {
                kind,
                payload: markup,
                plain_text: Some(plain.clone()),
                preview: plain,
            }
        }),
        ContentKind::Png | ContentKind::Jpeg => {
            let type_name = if kind == ContentKind::Png {
                PNG_TYPE
            } else {
                JPEG_TYPE
            };
            pasteboard_data(type_name).map(|data| {
                let size = if kind == ContentKind::Png {
                    png_dimensions(&data)
                } else {
                    jpeg_dimensions(&data)
                };
                let (width, height) = size.unwrap_or((0, 0));
                CapturedItem {
                    kind,
                    payload: data,
                    plain_text: None,
                    preview: image_preview_title(width, height),
                }
            })
        }
    };
    assert!(
        item.as_ref().is_none_or(|item| item.kind == kind),
        "the item has the kind"
    );
    assert!(
        item.as_ref()
            .is_none_or(|item| item.preview.len() < usize::MAX),
        "bounded"
    );
    item
}

pub struct ClipboardMonitor {
    last_change_count: isize,
}

impl ClipboardMonitor {
    pub fn new() -> ClipboardMonitor {
        let monitor = ClipboardMonitor {
            last_change_count: pasteboard_change_count(),
        };
        assert!(
            monitor.last_change_count >= 0,
            "the change count is not negative"
        );
        assert!(
            monitor.last_change_count < isize::MAX,
            "the change count is bounded"
        );
        monitor
    }

    pub fn poll(&mut self, history: &mut History, data_directory: &DataDirectory) -> PollOutcome {
        let change_count = pasteboard_change_count();
        if change_count == self.last_change_count {
            return PollOutcome::Unchanged;
        }
        self.last_change_count = change_count;
        let types = pasteboard_types();
        let names: Vec<&str> = types.iter().map(String::as_str).collect();
        if let Some(marker) = private_pasteboard_type(&names) {
            return PollOutcome::SkippedPrivate(marker);
        }
        let CaptureDecision::Capture(kind) = capture_decision(&names) else {
            return PollOutcome::Unsupported;
        };
        let Some(item) = read_item(kind) else {
            return PollOutcome::Unsupported;
        };
        store_item(&item, history, data_directory);
        assert!(
            self.last_change_count == change_count,
            "each change is read once"
        );
        assert!(
            !history.entries().is_empty(),
            "a stored item is in the history"
        );
        PollOutcome::Recorded
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PollOutcome {
    Unchanged,
    Unsupported,
    SkippedPrivate(&'static str),
    Recorded,
}

fn store_item(item: &CapturedItem, history: &mut History, data_directory: &DataDirectory) {
    assert!(
        !item.payload.is_empty() || item.kind == ContentKind::Text,
        "an item has a payload"
    );
    let digest = fnv1a_digest(item.kind.code(), &item.payload);
    let source = frontmost_application_name().unwrap_or_else(|| UNKNOWN_SOURCE.to_owned());
    let outcome = history.record(HistoryEntry {
        digest,
        kind: item.kind,
        captured_seconds: wall_clock_seconds(),
        source,
        preview: item.preview.clone(),
        byte_count: u64::try_from(item.payload.len()).unwrap_or(u64::MAX),
        copy_count: 1,
        first_captured_seconds: 0,
    });
    match outcome {
        RecordOutcome::Inserted => write_payload(item, digest, data_directory),
        RecordOutcome::InsertedWithEviction(evicted) => {
            write_payload(item, digest, data_directory);
            remove_payloads(evicted, data_directory);
        }
        RecordOutcome::Promoted => {}
    }
    persist_history(history, data_directory);
    assert_eq!(
        history.entries()[0].digest,
        digest,
        "the newest item is first"
    );
}

fn write_payload(item: &CapturedItem, digest: u64, data_directory: &DataDirectory) {
    let path = data_directory.payload_path(digest, payload_extension(item.kind));
    assert!(path.extension().is_some(), "the payload keeps its kind");
    data_directory.write_in_background(item.payload.clone(), path);
    if item.kind == ContentKind::Html
        && let Some(plain) = &item.plain_text
    {
        let plain_path = data_directory.payload_path(digest, "txt");
        data_directory.write_in_background(plain.clone().into_bytes(), plain_path);
    }
    assert!(
        digest == fnv1a_digest(item.kind.code(), &item.payload),
        "the digest matches"
    );
}

pub fn remove_payloads(digest: u64, data_directory: &DataDirectory) {
    let kinds = [
        ContentKind::Text,
        ContentKind::Html,
        ContentKind::Png,
        ContentKind::Jpeg,
    ];
    assert_eq!(kinds.len(), 4, "every payload kind is listed");
    for kind in kinds {
        data_directory
            .remove_in_background(data_directory.payload_path(digest, payload_extension(kind)));
    }
    assert!(
        data_directory.payload_directory.is_absolute(),
        "payloads are files"
    );
}

pub fn persist_history(history: &History, data_directory: &DataDirectory) {
    let text = history.serialize();
    assert!(
        text.is_empty() || text.ends_with('\n'),
        "the history ends with a line break"
    );
    assert!(
        history.entries().len() <= history.capacity(),
        "the history is bounded"
    );
    data_directory.write_in_background(text.into_bytes(), data_directory.file(HISTORY_FILE_NAME));
}

pub fn pasteboard_content(
    entry: &HistoryEntry,
    data_directory: &DataDirectory,
) -> Option<PasteboardContent> {
    let path = data_directory.payload_path(entry.digest, payload_extension(entry.kind));
    let payload = DataDirectory::read_bytes(&path);
    let content = match entry.kind {
        ContentKind::Text => Some(PasteboardContent::Text(payload.map_or_else(
            || entry.preview.clone(),
            |bytes| String::from_utf8_lossy(&bytes).into_owned(),
        ))),
        ContentKind::Html => Some(payload.map_or_else(
            || PasteboardContent::Text(entry.preview.clone()),
            |markup| PasteboardContent::Html {
                markup,
                plain: entry.preview.clone(),
            },
        )),
        ContentKind::Png | ContentKind::Jpeg => payload.map(|data| PasteboardContent::Image {
            data,
            type_name: if entry.kind == ContentKind::Png {
                PNG_TYPE
            } else {
                JPEG_TYPE
            },
        }),
    };
    assert!(
        content.is_some() || is_image(entry.kind),
        "only an image can be missing"
    );
    assert!(
        path.starts_with(&data_directory.payload_directory),
        "the payload is in its directory"
    );
    content
}
