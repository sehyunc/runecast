use crate::action_panel::{ACTION_SHORTCUTS, ActionShortcut};
use crate::clipboard::{HISTORY_CAPACITY_MAX, History};
use crate::frecency::UsageTable;
use crate::launcher_catalog::ApplicationRecord;
use crate::launcher_navigation::PanelStatus;
use crate::launcher_state::{EMOJI_RESULT_LIMIT, KeyInput, LauncherEvent};
use crate::ranking::CATALOG_ENTRY_COUNT_MAX;

pub const EVENT_HOTKEY: u8 = 1;
pub const EVENT_KEY: u8 = 2;
pub const EVENT_RESIGN_KEY: u8 = 3;
pub const EVENT_CLOCK_TICK: u8 = 4;
pub const EVENT_CATALOG_UPDATED: u8 = 5;
pub const EVENT_CLIPBOARD_HISTORY_UPDATED: u8 = 6;
pub const EVENT_FRONTMOST_APPLICATION_CHANGED: u8 = 7;
pub const EVENT_USAGE_UPDATED: u8 = 9;
pub const EVENT_FAVORITES_UPDATED: u8 = 10;
pub const EVENT_SELECT_ROW: u8 = 11;
pub const EVENT_ACTIVATE_ROW: u8 = 12;
pub const EVENT_ACTIVATE_ACTION: u8 = 13;
pub const EVENT_RUNNING_APPLICATIONS_UPDATED: u8 = 14;
pub const EVENT_FAVORITES_EDITABLE_CHANGED: u8 = 15;

pub const KEY_QUERY_TEXT: u8 = 1;
pub const KEY_ESCAPE: u8 = 2;
pub const KEY_ENTER: u8 = 3;
pub const KEY_UP: u8 = 4;
pub const KEY_DOWN: u8 = 5;
pub const KEY_LEFT: u8 = 6;
pub const KEY_RIGHT: u8 = 7;
pub const KEY_CONTROL_J: u8 = 8;
pub const KEY_CONTROL_K: u8 = 9;
pub const KEY_COMMAND_K: u8 = 10;
pub const KEY_COMMAND_DIGIT: u8 = 11;
pub const KEY_SHORTCUT: u8 = 12;
pub const KEY_ACTION_QUERY_TEXT: u8 = 13;
pub const KEY_RECORDED_CHORD: u8 = 14;
pub const KEY_DELETE: u8 = 15;

pub const TEXT_LENGTH_MAX: usize = 16 * 1024 * 1024;
pub const LIST_COUNT_MAX: usize = CATALOG_ENTRY_COUNT_MAX;
pub const ROW_INDEX_MAX: usize = EMOJI_RESULT_LIMIT;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EventWriter {
    bytes: Vec<u8>,
}

impl EventWriter {
    #[must_use]
    pub fn new(tag: u8) -> EventWriter {
        assert!(tag >= EVENT_HOTKEY, "a tag names an event");
        assert!(
            tag <= EVENT_FAVORITES_EDITABLE_CHANGED,
            "a tag names a known event"
        );
        EventWriter { bytes: vec![tag] }
    }

    #[must_use]
    pub fn byte(mut self, value: u8) -> EventWriter {
        let length_before = self.bytes.len();
        self.bytes.push(value);
        assert_eq!(self.bytes.len(), length_before + 1, "one byte is written");
        assert_eq!(self.bytes.last(), Some(&value), "the byte is last");
        self
    }

    #[must_use]
    pub fn flag(self, value: bool) -> EventWriter {
        let written = self.byte(u8::from(value));
        assert!(written.bytes.len() >= 2, "a flag follows the tag");
        assert!(
            written.bytes.last().is_some_and(|byte| *byte <= 1),
            "a flag is zero or one"
        );
        written
    }

    #[must_use]
    pub fn count(mut self, value: usize) -> EventWriter {
        let value = u32::try_from(value).expect("a count fits 32 bits");
        let length_before = self.bytes.len();
        self.bytes.extend_from_slice(&value.to_le_bytes());
        assert_eq!(
            self.bytes.len(),
            length_before + 4,
            "a count has four bytes"
        );
        assert!(self.bytes.len() > 4, "a count follows the tag");
        self
    }

    #[must_use]
    pub fn seconds(mut self, value: i64) -> EventWriter {
        let length_before = self.bytes.len();
        self.bytes.extend_from_slice(&value.to_le_bytes());
        assert_eq!(
            self.bytes.len(),
            length_before + 8,
            "seconds have eight bytes"
        );
        assert!(self.bytes.len() > 8, "seconds follow the tag");
        self
    }

    #[must_use]
    pub fn text(self, value: &str) -> EventWriter {
        assert!(value.len() <= TEXT_LENGTH_MAX, "a text stays bounded");
        let mut written = self.count(value.len());
        let length_before = written.bytes.len();
        written.bytes.extend_from_slice(value.as_bytes());
        assert_eq!(
            written.bytes.len(),
            length_before + value.len(),
            "the text is written"
        );
        written
    }

    #[must_use]
    pub fn finish(self) -> Vec<u8> {
        assert!(!self.bytes.is_empty(), "an event has a tag");
        assert!(
            self.bytes[0] >= EVENT_HOTKEY,
            "an event starts with its tag"
        );
        self.bytes
    }
}

#[must_use]
pub fn key_code(key: &KeyInput) -> u8 {
    let code = match key {
        KeyInput::QueryText(_) => KEY_QUERY_TEXT,
        KeyInput::Escape => KEY_ESCAPE,
        KeyInput::Enter => KEY_ENTER,
        KeyInput::Up => KEY_UP,
        KeyInput::Down => KEY_DOWN,
        KeyInput::Left => KEY_LEFT,
        KeyInput::Right => KEY_RIGHT,
        KeyInput::ControlJ => KEY_CONTROL_J,
        KeyInput::ControlK => KEY_CONTROL_K,
        KeyInput::CommandK => KEY_COMMAND_K,
        KeyInput::CommandDigit(_) => KEY_COMMAND_DIGIT,
        KeyInput::Shortcut(_) => KEY_SHORTCUT,
        KeyInput::ActionQueryText(_) => KEY_ACTION_QUERY_TEXT,
        KeyInput::RecordedChord(_) => KEY_RECORDED_CHORD,
        KeyInput::Delete => KEY_DELETE,
    };
    assert!(code >= KEY_QUERY_TEXT, "a key has a code");
    assert!(code <= KEY_ACTION_QUERY_TEXT, "a key has a known code");
    code
}

#[must_use]
pub fn shortcut_code(shortcut: ActionShortcut) -> u8 {
    let position = ACTION_SHORTCUTS
        .iter()
        .position(|listed| *listed == shortcut)
        .expect("every shortcut is listed");
    let code = u8::try_from(position).expect("the shortcuts are few");
    assert!(
        usize::from(code) < ACTION_SHORTCUTS.len(),
        "a code names a shortcut"
    );
    assert_eq!(
        ACTION_SHORTCUTS[usize::from(code)],
        shortcut,
        "the code round trips"
    );
    code
}

#[must_use]
pub fn encode_activate_action(index: usize) -> Vec<u8> {
    assert!(index <= ROW_INDEX_MAX, "an action index stays bounded");
    let bytes = EventWriter::new(EVENT_ACTIVATE_ACTION)
        .count(index)
        .finish();
    assert_eq!(bytes.len(), 5, "an activation has a tag and an index");
    assert_eq!(bytes[0], EVENT_ACTIVATE_ACTION, "the tag leads");
    bytes
}

#[must_use]
pub fn encode_running_applications(paths: &[String]) -> Vec<u8> {
    assert!(
        paths.len() <= LIST_COUNT_MAX,
        "the running list stays bounded"
    );
    let mut writer = EventWriter::new(EVENT_RUNNING_APPLICATIONS_UPDATED).count(paths.len());
    for path in paths {
        writer = writer.text(path);
    }
    let bytes = writer.finish();
    assert!(bytes.len() >= 5 + 4 * paths.len(), "each path has a length");
    assert_eq!(
        bytes[0], EVENT_RUNNING_APPLICATIONS_UPDATED,
        "the tag leads"
    );
    bytes
}

#[must_use]
pub fn encode_favorites_editable(editable: bool) -> Vec<u8> {
    let bytes = EventWriter::new(EVENT_FAVORITES_EDITABLE_CHANGED)
        .flag(editable)
        .finish();
    assert_eq!(bytes.len(), 2, "a tag and a flag");
    assert_eq!(bytes[0], EVENT_FAVORITES_EDITABLE_CHANGED, "the tag leads");
    bytes
}

#[must_use]
pub fn encode_hotkey(panel: PanelStatus) -> Vec<u8> {
    let bytes = EventWriter::new(EVENT_HOTKEY)
        .flag(panel.visible)
        .flag(panel.key)
        .finish();
    assert_eq!(bytes.len(), 3, "a hotkey has a tag and two flags");
    assert_eq!(bytes[0], EVENT_HOTKEY, "the tag leads");
    bytes
}

#[must_use]
pub fn encode_resign_key(panel: PanelStatus) -> Vec<u8> {
    let bytes = EventWriter::new(EVENT_RESIGN_KEY)
        .flag(panel.visible)
        .flag(panel.key)
        .finish();
    assert_eq!(bytes.len(), 3, "a resign has a tag and two flags");
    assert_eq!(bytes[0], EVENT_RESIGN_KEY, "the tag leads");
    bytes
}

#[must_use]
pub fn encode_key(key: &KeyInput) -> Vec<u8> {
    let writer = EventWriter::new(EVENT_KEY).byte(key_code(key));
    let bytes = match key {
        KeyInput::QueryText(text)
        | KeyInput::ActionQueryText(text)
        | KeyInput::RecordedChord(text) => writer.text(text).finish(),
        KeyInput::CommandDigit(digit) => writer.byte(*digit).finish(),
        KeyInput::Shortcut(shortcut) => writer.byte(shortcut_code(*shortcut)).finish(),
        _ => writer.finish(),
    };
    assert_eq!(bytes[0], EVENT_KEY, "the tag leads");
    assert_eq!(bytes[1], key_code(key), "the key code follows");
    bytes
}

#[must_use]
pub fn encode_clock_tick() -> Vec<u8> {
    let bytes = EventWriter::new(EVENT_CLOCK_TICK).finish();
    assert_eq!(bytes.len(), 1, "a tick is only a tag");
    assert_eq!(bytes[0], EVENT_CLOCK_TICK, "the tag leads");
    bytes
}

#[must_use]
pub fn encode_catalog(records: &[ApplicationRecord]) -> Vec<u8> {
    assert!(records.len() <= LIST_COUNT_MAX, "a catalog stays bounded");
    let mut writer = EventWriter::new(EVENT_CATALOG_UPDATED).count(records.len());
    for record in records {
        writer = writer.text(&record.title).text(&record.path);
    }
    let bytes = writer.finish();
    assert!(
        bytes.len() >= 5 + 8 * records.len(),
        "each record has two texts"
    );
    bytes
}

#[must_use]
pub fn encode_clipboard_history(history_text: &str, capacity: usize) -> Vec<u8> {
    assert!(capacity >= 1, "a history holds one entry");
    assert!(capacity <= HISTORY_CAPACITY_MAX, "a history stays bounded");
    let bytes = EventWriter::new(EVENT_CLIPBOARD_HISTORY_UPDATED)
        .count(capacity)
        .text(history_text)
        .finish();
    assert_eq!(bytes.len(), 9 + history_text.len(), "a capacity and a text");
    bytes
}

#[must_use]
pub fn encode_frontmost_application(name: Option<&str>) -> Vec<u8> {
    let writer = EventWriter::new(EVENT_FRONTMOST_APPLICATION_CHANGED).flag(name.is_some());
    let bytes = match name {
        Some(name) => writer.text(name).finish(),
        None => writer.finish(),
    };
    assert_eq!(
        bytes[0], EVENT_FRONTMOST_APPLICATION_CHANGED,
        "the tag leads"
    );
    assert_eq!(
        bytes[1],
        u8::from(name.is_some()),
        "the presence flag follows"
    );
    bytes
}

#[must_use]
pub fn encode_usage(usage_text: &str) -> Vec<u8> {
    let bytes = EventWriter::new(EVENT_USAGE_UPDATED)
        .text(usage_text)
        .finish();
    assert_eq!(bytes.len(), 5 + usage_text.len(), "a tag and a text");
    assert_eq!(bytes[0], EVENT_USAGE_UPDATED, "the tag leads");
    bytes
}

#[must_use]
pub fn encode_favorites(titles: &[String]) -> Vec<u8> {
    assert!(titles.len() <= LIST_COUNT_MAX, "favorites stay bounded");
    let mut writer = EventWriter::new(EVENT_FAVORITES_UPDATED).count(titles.len());
    for title in titles {
        writer = writer.text(title);
    }
    let bytes = writer.finish();
    assert!(
        bytes.len() >= 5 + 4 * titles.len(),
        "each title has a length"
    );
    bytes
}

#[must_use]
pub fn encode_select_row(row: usize) -> Vec<u8> {
    assert!(row <= ROW_INDEX_MAX, "a row index stays bounded");
    let bytes = EventWriter::new(EVENT_SELECT_ROW).count(row).finish();
    assert_eq!(bytes.len(), 5, "a selection has a tag and an index");
    assert_eq!(bytes[0], EVENT_SELECT_ROW, "the tag leads");
    bytes
}

#[must_use]
pub fn encode_activate_row(row: usize) -> Vec<u8> {
    assert!(row <= ROW_INDEX_MAX, "a row index stays bounded");
    let bytes = EventWriter::new(EVENT_ACTIVATE_ROW).count(row).finish();
    assert_eq!(bytes.len(), 5, "an activation has a tag and an index");
    assert_eq!(bytes[0], EVENT_ACTIVATE_ROW, "the tag leads");
    bytes
}

struct EventReader<'bytes> {
    bytes: &'bytes [u8],
    position: usize,
}

impl<'bytes> EventReader<'bytes> {
    fn take(&mut self, count: usize) -> Option<&'bytes [u8]> {
        assert!(
            self.position <= self.bytes.len(),
            "the reader stays in the input"
        );
        let end = self.position.checked_add(count)?;
        let slice = self.bytes.get(self.position..end)?;
        self.position = end;
        assert!(
            self.position <= self.bytes.len(),
            "the reader stays in the input"
        );
        Some(slice)
    }

    fn byte(&mut self) -> Option<u8> {
        let value = self.take(1)?[0];
        assert!(self.position >= 1, "a byte was read");
        assert!(
            self.position <= self.bytes.len(),
            "the reader stays in the input"
        );
        Some(value)
    }

    fn flag(&mut self) -> Option<bool> {
        let value = self.byte()?;
        assert!(self.position >= 1, "a flag was read");
        assert!(
            self.position <= self.bytes.len(),
            "the reader stays in the input"
        );
        match value {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    fn count(&mut self, count_max: usize) -> Option<usize> {
        let field: [u8; 4] = self.take(4)?.try_into().ok()?;
        let value = usize::try_from(u32::from_le_bytes(field)).ok()?;
        assert!(self.position >= 4, "a count was read");
        assert!(count_max > 0, "a count has a limit");
        (value <= count_max).then_some(value)
    }

    fn text(&mut self) -> Option<String> {
        let length = self.count(TEXT_LENGTH_MAX)?;
        let text = std::str::from_utf8(self.take(length)?).ok()?.to_owned();
        assert_eq!(text.len(), length, "the text covers its length");
        assert!(
            self.position <= self.bytes.len(),
            "the reader stays in the input"
        );
        Some(text)
    }

    fn panel_status(&mut self) -> Option<PanelStatus> {
        let visible = self.flag()?;
        let key = self.flag()?;
        assert!(self.position >= 3, "a status follows the tag");
        assert!(
            self.position <= self.bytes.len(),
            "the reader stays in the input"
        );
        Some(PanelStatus { visible, key })
    }

    fn key(&mut self) -> Option<KeyInput> {
        let code = self.byte()?;
        let key = match code {
            KEY_QUERY_TEXT => KeyInput::QueryText(self.text()?),
            KEY_ESCAPE => KeyInput::Escape,
            KEY_ENTER => KeyInput::Enter,
            KEY_UP => KeyInput::Up,
            KEY_DOWN => KeyInput::Down,
            KEY_LEFT => KeyInput::Left,
            KEY_RIGHT => KeyInput::Right,
            KEY_CONTROL_J => KeyInput::ControlJ,
            KEY_CONTROL_K => KeyInput::ControlK,
            KEY_COMMAND_K => KeyInput::CommandK,
            KEY_COMMAND_DIGIT => {
                KeyInput::CommandDigit(self.byte().filter(|digit| (1..=9).contains(digit))?)
            }
            KEY_SHORTCUT => KeyInput::Shortcut(*ACTION_SHORTCUTS.get(usize::from(self.byte()?))?),
            KEY_ACTION_QUERY_TEXT => KeyInput::ActionQueryText(self.text()?),
            KEY_RECORDED_CHORD => KeyInput::RecordedChord(self.text()?),
            KEY_DELETE => KeyInput::Delete,
            _ => return None,
        };
        assert_eq!(key_code(&key), code, "the key code round trips");
        assert!(self.position >= 2, "a key follows the tag");
        Some(key)
    }

    fn records(&mut self) -> Option<Vec<ApplicationRecord>> {
        let count = self.count(LIST_COUNT_MAX)?;
        let mut records = Vec::with_capacity(count.min(1024));
        for _ in 0..count {
            let title = self.text()?;
            let path = self.text()?;
            records.push(ApplicationRecord { title, path });
        }
        assert_eq!(records.len(), count, "every record is read");
        assert!(count <= LIST_COUNT_MAX, "a catalog stays bounded");
        Some(records)
    }

    fn texts(&mut self) -> Option<Vec<String>> {
        let count = self.count(LIST_COUNT_MAX)?;
        let mut texts = Vec::with_capacity(count.min(1024));
        for _ in 0..count {
            texts.push(self.text()?);
        }
        assert_eq!(texts.len(), count, "every text is read");
        assert!(count <= LIST_COUNT_MAX, "a list stays bounded");
        Some(texts)
    }

    fn history(&mut self) -> Option<History> {
        let capacity = self.count(HISTORY_CAPACITY_MAX)?;
        if capacity == 0 {
            return None;
        }
        let history = History::parse(&self.text()?, capacity);
        assert_eq!(history.capacity(), capacity, "the capacity is kept");
        assert!(
            history.entries().len() <= capacity,
            "the history respects its capacity"
        );
        Some(history)
    }

    fn frontmost(&mut self) -> Option<LauncherEvent> {
        let present = self.flag()?;
        let name = if present { Some(self.text()?) } else { None };
        assert_eq!(name.is_some(), present, "the flag announces the name");
        assert!(self.position >= 2, "the name follows the tag");
        Some(LauncherEvent::FrontmostApplicationChanged(name))
    }

    fn event(&mut self) -> Option<LauncherEvent> {
        let tag = self.byte()?;
        let event = match tag {
            EVENT_HOTKEY => LauncherEvent::Hotkey(self.panel_status()?),
            EVENT_KEY => LauncherEvent::Key(self.key()?),
            EVENT_RESIGN_KEY => LauncherEvent::ResignKey(self.panel_status()?),
            EVENT_CLOCK_TICK => LauncherEvent::ClockTick,
            EVENT_CATALOG_UPDATED => LauncherEvent::CatalogUpdated(self.records()?),
            EVENT_CLIPBOARD_HISTORY_UPDATED => {
                LauncherEvent::ClipboardHistoryUpdated(self.history()?)
            }
            EVENT_FRONTMOST_APPLICATION_CHANGED => self.frontmost()?,
            EVENT_USAGE_UPDATED => LauncherEvent::UsageUpdated(UsageTable::parse(&self.text()?)),
            EVENT_FAVORITES_UPDATED => LauncherEvent::FavoritesUpdated(self.texts()?),
            EVENT_SELECT_ROW => LauncherEvent::SelectRow(self.count(ROW_INDEX_MAX)?),
            EVENT_ACTIVATE_ROW => LauncherEvent::ActivateRow(self.count(ROW_INDEX_MAX)?),
            EVENT_ACTIVATE_ACTION => LauncherEvent::ActivateAction(self.count(ROW_INDEX_MAX)?),
            EVENT_RUNNING_APPLICATIONS_UPDATED => {
                LauncherEvent::RunningApplicationsUpdated(self.texts()?)
            }
            EVENT_FAVORITES_EDITABLE_CHANGED => {
                LauncherEvent::FavoritesEditableChanged(self.flag()?)
            }
            _ => return None,
        };
        assert!(self.position >= 1, "the tag was read");
        assert!(
            self.position <= self.bytes.len(),
            "the reader stays in the input"
        );
        Some(event)
    }
}

#[must_use]
pub fn decode_event(bytes: &[u8]) -> Option<LauncherEvent> {
    let mut reader = EventReader { bytes, position: 0 };
    let event = reader.event()?;
    if reader.position != bytes.len() {
        return None;
    }
    assert_eq!(reader.position, bytes.len(), "the event covers the input");
    assert!(!bytes.is_empty(), "an event has a tag");
    Some(event)
}
