use crate::clipboard::HistoryEntry;
use crate::clipboard_presentation::{content_kind_label, payload_extension};
use crate::launcher_state::{LauncherEffect, PasteboardContent};
use crate::setup_checklist::SetupAction;
use crate::view_state::{
    ActionBarState, ActionPanelView, ActionPill, CalculationCard, ClipboardDetail, CommandPill,
    DataSummary, SectionHeader, ViewRow, ViewSection, ViewState,
};

pub const ENCODING_VERSION: u32 = 1;

#[must_use]
pub fn hexadecimal_digit(value: u32) -> char {
    assert!(value < 16, "a digit is below sixteen");
    let digit = char::from_digit(value, 16).expect("a value below sixteen is a digit");
    assert!(digit.is_ascii_hexdigit(), "the digit is hexadecimal");
    digit
}

#[derive(Debug, Default)]
pub struct JsonWriter {
    text: String,
    needs_separator: bool,
}

impl JsonWriter {
    #[must_use]
    pub fn new() -> JsonWriter {
        let writer = JsonWriter {
            text: String::new(),
            needs_separator: false,
        };
        assert!(writer.text.is_empty(), "a new writer is empty");
        assert!(!writer.needs_separator, "a new writer needs no separator");
        writer
    }

    fn separate(&mut self) {
        if self.needs_separator {
            self.text.push(',');
        }
        self.needs_separator = true;
        assert!(self.needs_separator, "the next value needs a separator");
        assert!(!self.text.ends_with(",,"), "one separator at most");
    }

    pub fn open_object(&mut self) {
        self.separate();
        self.text.push('{');
        self.needs_separator = false;
        assert!(self.text.ends_with('{'), "the object is open");
        assert!(!self.needs_separator, "the first member needs no separator");
    }

    pub fn close_object(&mut self) {
        self.text.push('}');
        self.needs_separator = true;
        assert!(self.text.ends_with('}'), "the object is closed");
        assert!(self.needs_separator, "the next value needs a separator");
    }

    pub fn open_array(&mut self) {
        self.separate();
        self.text.push('[');
        self.needs_separator = false;
        assert!(self.text.ends_with('['), "the array is open");
        assert!(
            !self.needs_separator,
            "the first element needs no separator"
        );
    }

    pub fn close_array(&mut self) {
        self.text.push(']');
        self.needs_separator = true;
        assert!(self.text.ends_with(']'), "the array is closed");
        assert!(self.needs_separator, "the next value needs a separator");
    }

    pub fn key(&mut self, name: &str) {
        assert!(!name.is_empty(), "a member has a name");
        assert!(
            name.bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte == b'_'),
            "a member name is lowercase"
        );
        self.separate();
        self.text.push('"');
        self.text.push_str(name);
        self.text.push_str("\":");
        self.needs_separator = false;
    }

    pub fn string(&mut self, value: &str) {
        self.separate();
        let length_before = self.text.len();
        self.text.push('"');
        for character in value.chars() {
            match character {
                '"' => self.text.push_str("\\\""),
                '\\' => self.text.push_str("\\\\"),
                '\n' => self.text.push_str("\\n"),
                '\r' => self.text.push_str("\\r"),
                '\t' => self.text.push_str("\\t"),
                control if u32::from(control) < 0x20 => {
                    let code = u32::from(control);
                    self.text.push_str("\\u00");
                    self.text.push(hexadecimal_digit(code / 16));
                    self.text.push(hexadecimal_digit(code % 16));
                }
                other => self.text.push(other),
            }
        }
        self.text.push('"');
        assert!(
            self.text.len() >= length_before + value.len() + 2,
            "every character is written"
        );
        assert!(self.text.ends_with('"'), "the string is closed");
    }

    pub fn optional_string(&mut self, value: Option<&str>) {
        match value {
            Some(text) => self.string(text),
            None => self.null(),
        }
        assert!(!self.text.is_empty(), "a value is written");
        assert!(self.needs_separator, "the next value needs a separator");
    }

    pub fn null(&mut self) {
        self.separate();
        self.text.push_str("null");
        assert!(self.text.ends_with("null"), "the null is written");
        assert!(self.needs_separator, "the next value needs a separator");
    }

    pub fn boolean(&mut self, value: bool) {
        self.separate();
        self.text.push_str(if value { "true" } else { "false" });
        assert!(self.text.ends_with('e'), "the boolean is written");
        assert!(self.needs_separator, "the next value needs a separator");
    }

    pub fn integer(&mut self, value: i64) {
        self.separate();
        let digits = value.to_string();
        self.text.push_str(&digits);
        assert!(self.text.ends_with(&digits), "the integer is written");
        assert!(self.needs_separator, "the next value needs a separator");
    }

    pub fn count(&mut self, value: usize) {
        let value = i64::try_from(value).expect("a count fits 63 bits");
        self.integer(value);
        assert!(value >= 0, "a count is not negative");
        assert!(self.needs_separator, "the next value needs a separator");
    }

    pub fn optional_count(&mut self, value: Option<usize>) {
        match value {
            Some(count) => self.count(count),
            None => self.null(),
        }
        assert!(!self.text.is_empty(), "a value is written");
        assert!(self.needs_separator, "the next value needs a separator");
    }

    pub fn string_member(&mut self, name: &str, value: &str) {
        self.key(name);
        self.string(value);
        assert!(self.text.ends_with('"'), "the member is written");
        assert!(self.needs_separator, "the next member needs a separator");
    }

    #[must_use]
    pub fn finish(self) -> String {
        assert!(!self.text.is_empty(), "a document has a value");
        assert!(
            self.text.ends_with('}') || self.text.ends_with(']'),
            "a document closes its value"
        );
        self.text
    }
}

fn write_header_object(writer: &mut JsonWriter, header: &SectionHeader) {
    writer.open_object();
    writer.string_member("title", &header.title);
    writer.key("count");
    writer.optional_count(header.count);
    writer.key("count_is_lower_bound");
    writer.boolean(header.count_is_lower_bound);
    writer.string_member("text", &header.text());
    writer.close_object();
    assert!(!header.title.is_empty(), "a header has a title");
    assert!(writer.needs_separator, "the header is complete");
}

fn write_section_header(writer: &mut JsonWriter, header: Option<&SectionHeader>) {
    writer.key("section_header");
    let Some(header) = header else {
        writer.null();
        return;
    };
    write_header_object(writer, header);
    assert!(!header.title.is_empty(), "a header has a title");
    assert!(writer.needs_separator, "the header is complete");
}

fn write_sections(writer: &mut JsonWriter, sections: &[ViewSection]) {
    writer.key("sections");
    writer.open_array();
    for section in sections {
        writer.open_object();
        writer.key("header");
        write_header_object(writer, &section.header);
        writer.key("first_row");
        writer.count(section.first_row);
        writer.key("row_count");
        writer.count(section.row_count);
        writer.close_object();
    }
    writer.close_array();
    assert!(
        sections.iter().all(|section| section.row_count >= 1),
        "a section holds a row"
    );
    assert!(writer.needs_separator, "the sections are complete");
}

fn write_calculation(writer: &mut JsonWriter, card: Option<&CalculationCard>) {
    writer.key("calculation");
    let Some(card) = card else {
        writer.null();
        return;
    };
    writer.open_object();
    writer.key("expression_segments");
    writer.open_array();
    for segment in &card.expression_segments {
        writer.open_object();
        writer.string_member("text", &segment.text);
        writer.key("is_operator");
        writer.boolean(segment.is_operator);
        writer.close_object();
    }
    writer.close_array();
    writer.string_member("answer_text", &card.answer_text);
    writer.string_member("operation_label", &card.operation_label);
    writer.string_member("answer_label", &card.answer_label);
    writer.close_object();
    assert!(!card.answer_text.is_empty(), "a card shows an answer");
    assert!(writer.needs_separator, "the card is complete");
}

fn write_row(writer: &mut JsonWriter, row: &ViewRow) {
    writer.open_object();
    writer.string_member("kind", row.kind.name());
    writer.string_member("title", &row.title);
    writer.string_member("subtitle", &row.subtitle);
    writer.string_member("accessory", &row.accessory);
    writer.string_member("icon", &row.icon.key());
    write_calculation(writer, row.calculation.as_ref());
    writer.key("shortcut");
    writer.optional_string(row.shortcut.as_deref());
    writer.key("running");
    writer.boolean(row.running);
    writer.key("hotkey");
    writer.open_array();
    for cap in &row.hotkey {
        writer.string(cap);
    }
    writer.close_array();
    writer.close_object();
    assert!(!row.kind.name().is_empty(), "a row has a kind");
    assert!(writer.needs_separator, "the row is complete");
}

fn write_clipboard_detail(writer: &mut JsonWriter, detail: Option<&ClipboardDetail>) {
    writer.key("clipboard_detail");
    let Some(detail) = detail else {
        writer.null();
        return;
    };
    writer.open_object();
    writer.string_member("preview_text", &detail.preview_text);
    writer.string_member("image", &detail.image.key());
    writer.string_member("information_title", &detail.information_title);
    writer.key("information");
    writer.open_array();
    for row in &detail.information {
        writer.open_object();
        writer.string_member("label", &row.label);
        writer.string_member("value", &row.value);
        writer.close_object();
    }
    writer.close_array();
    writer.string_member("source_icon", &detail.source_icon.key());
    writer.close_object();
    assert!(!detail.information.is_empty(), "a detail has information");
    assert!(writer.needs_separator, "the detail is complete");
}

fn write_action_pill(writer: &mut JsonWriter, name: &str, pill: Option<&ActionPill>) {
    writer.key(name);
    let Some(pill) = pill else {
        writer.null();
        return;
    };
    writer.open_object();
    writer.string_member("title", &pill.title);
    writer.key("key_caps");
    writer.open_array();
    for cap in &pill.key_caps {
        writer.string(cap);
    }
    writer.close_array();
    writer.close_object();
    assert!(!pill.title.is_empty(), "a pill has a title");
    assert!(writer.needs_separator, "the pill is complete");
}

fn write_command_pill(writer: &mut JsonWriter, pill: Option<&CommandPill>) {
    writer.key("command");
    let Some(pill) = pill else {
        writer.null();
        return;
    };
    writer.open_object();
    writer.string_member("title", &pill.title);
    writer.string_member("icon", &pill.icon.key());
    writer.close_object();
    assert!(!pill.title.is_empty(), "a command pill has a title");
    assert!(writer.needs_separator, "the pill is complete");
}

fn write_action_bar(writer: &mut JsonWriter, bar: &ActionBarState) {
    writer.key("action_bar");
    writer.open_object();
    write_command_pill(writer, bar.command.as_ref());
    write_action_pill(writer, "primary", bar.primary.as_ref());
    write_action_pill(writer, "actions", bar.actions.as_ref());
    writer.close_object();
    assert_eq!(
        bar.primary.is_some(),
        bar.actions.is_some(),
        "the actions follow"
    );
    assert!(writer.needs_separator, "the bar is complete");
}

fn write_action_panel(writer: &mut JsonWriter, panel: Option<&ActionPanelView>) {
    writer.key("action_panel");
    let Some(panel) = panel else {
        writer.null();
        return;
    };
    writer.open_object();
    writer.key("title");
    writer.optional_string(panel.title.as_deref());
    writer.string_member("query", &panel.query);
    writer.string_member("placeholder", &panel.placeholder);
    writer.key("rows");
    writer.open_array();
    for row in &panel.rows {
        writer.open_object();
        writer.string_member("title", &row.title);
        writer.key("key_caps");
        writer.open_array();
        for cap in &row.key_caps {
            writer.string(cap);
        }
        writer.close_array();
        writer.key("destructive");
        writer.boolean(row.destructive);
        writer.string_member("icon", &row.icon.key());
        writer.key("group");
        writer.count(row.group);
        writer.close_object();
    }
    writer.close_array();
    writer.key("selection");
    writer.optional_count(panel.selection);
    writer.close_object();
    assert!(
        !panel.placeholder.is_empty(),
        "a panel field has a placeholder"
    );
    assert!(writer.needs_separator, "the panel is complete");
}

pub fn write_view_state(writer: &mut JsonWriter, state: &ViewState) {
    writer.open_object();
    writer.key("panel_visible");
    writer.boolean(state.panel_visible);
    writer.string_member("view", state.view.name());
    writer.string_member("query", &state.query);
    writer.string_member("placeholder", &state.placeholder);
    writer.key("filter_title");
    writer.optional_string(state.filter_title.as_deref());
    write_section_header(writer, state.section_header.as_ref());
    write_sections(writer, &state.sections);
    writer.key("query_selected");
    writer.boolean(state.query_selected);
    writer.key("rows");
    writer.open_array();
    for row in &state.rows {
        write_row(writer, row);
    }
    writer.close_array();
    writer.key("selection");
    writer.optional_count(state.selection);
    writer.key("grid_columns");
    writer.count(state.grid_columns);
    write_clipboard_detail(writer, state.clipboard_detail.as_ref());
    writer.key("primary_action_title");
    writer.optional_string(state.primary_action_title.as_deref());
    write_action_bar(writer, &state.action_bar);
    write_action_panel(writer, state.action_panel.as_ref());
    writer.key("row_shortcuts_visible");
    writer.boolean(state.row_shortcuts_visible);
    writer.close_object();
    assert!(
        state.selection.is_none_or(|row| row < state.rows.len()),
        "the selection is valid"
    );
    assert!(writer.needs_separator, "the view state is complete");
}

fn write_clipboard_entry(writer: &mut JsonWriter, entry: &HistoryEntry) {
    writer.string_member("kind", "clipboard_entry");
    writer.string_member("digest", &format!("{:016x}", entry.digest));
    writer.key("content_code");
    writer.integer(i64::from(entry.kind.code()));
    writer.string_member("content_kind", content_kind_label(entry.kind));
    writer.string_member("payload_extension", payload_extension(entry.kind));
    writer.string_member("preview", &entry.preview);
    assert!(entry.kind.code() >= 1, "a kind has a code");
    assert!(writer.needs_separator, "the entry is complete");
}

fn path_effect_type(effect: &LauncherEffect) -> &'static str {
    let effect_type = match effect {
        LauncherEffect::RevealInFinder { .. } => "reveal_in_finder",
        LauncherEffect::ShowInformationWindow { .. } => "show_information_window",
        LauncherEffect::OpenSettingsPane { .. } => "open_settings_pane",
        LauncherEffect::OpenPackageContents { .. } => "open_package_contents",
        _ => "quit_application",
    };
    assert!(!effect_type.is_empty(), "an effect has a type");
    assert!(effect_type.is_ascii(), "an effect type is ASCII");
    effect_type
}

fn write_path_effect(writer: &mut JsonWriter, effect_type: &str, path: &str) {
    assert!(!effect_type.is_empty(), "an effect has a type");
    writer.string_member("type", effect_type);
    writer.string_member("path", path);
    assert!(writer.needs_separator, "the members are written");
}

fn write_setup_effect(writer: &mut JsonWriter, action: SetupAction) {
    writer.string_member("type", "perform_setup_action");
    writer.string_member("action", action.name());
    assert!(writer.needs_separator, "the members are written");
    assert!(!action.name().is_empty(), "an action has a name");
}

fn write_deletion_effect(writer: &mut JsonWriter, digests: &[u64]) {
    writer.string_member("type", "delete_clipboard_payloads");
    writer.key("digests");
    writer.open_array();
    for digest in digests {
        writer.string(&format!("{digest:016x}"));
    }
    writer.close_array();
    assert!(writer.needs_separator, "the members are written");
    assert!(digests.len() < usize::MAX, "the digests are bounded");
}

fn write_hotkey_effect(writer: &mut JsonWriter, identifier: &str, chord: Option<&str>) {
    writer.string_member("type", "assign_command_hotkey");
    writer.string_member("identifier", identifier);
    writer.key("chord");
    writer.optional_string(chord);
    assert!(writer.needs_separator, "the members are written");
    assert!(!identifier.is_empty(), "an assignment names its subject");
}

pub fn write_effect(writer: &mut JsonWriter, effect: &LauncherEffect) {
    writer.open_object();
    match effect {
        LauncherEffect::ShowPanel => writer.string_member("type", "show_panel"),
        LauncherEffect::HidePanel(reason) => {
            writer.string_member("type", "hide_panel");
            writer.string_member("reason", reason.name());
        }
        LauncherEffect::OpenApplication { path } => {
            writer.string_member("type", "open_application");
            writer.string_member("path", path);
        }
        LauncherEffect::WritePasteboard(content) => {
            writer.string_member("type", "write_pasteboard");
            writer.key("content");
            writer.open_object();
            match content {
                PasteboardContent::Text(text) => {
                    writer.string_member("kind", "text");
                    writer.string_member("text", text);
                }
                PasteboardContent::ClipboardEntry(entry) => write_clipboard_entry(writer, entry),
            }
            writer.close_object();
        }
        LauncherEffect::PostPaste => writer.string_member("type", "post_paste"),
        LauncherEffect::RecordLaunch {
            identifier,
            now_seconds,
        } => {
            writer.string_member("type", "record_launch");
            writer.string_member("identifier", identifier);
            writer.key("now_seconds");
            writer.integer(*now_seconds);
        }
        LauncherEffect::PersistUsage { text } => {
            writer.string_member("type", "persist_usage");
            writer.string_member("text", text);
        }
        LauncherEffect::ScanApplications => writer.string_member("type", "scan_applications"),
        LauncherEffect::RevealInFinder { path }
        | LauncherEffect::ShowInformationWindow { path }
        | LauncherEffect::OpenSettingsPane { path }
        | LauncherEffect::OpenPackageContents { path }
        | LauncherEffect::QuitApplication { path } => {
            write_path_effect(writer, path_effect_type(effect), path);
        }
        LauncherEffect::PersistFavorites { text } => {
            writer.string_member("type", "persist_favorites");
            writer.string_member("text", text);
        }
        LauncherEffect::DeleteClipboardPayloads(digests) => {
            write_deletion_effect(writer, digests);
        }
        LauncherEffect::PersistClipboardHistory { text } => {
            writer.string_member("type", "persist_clipboard_history");
            writer.string_member("text", text);
        }
        LauncherEffect::PerformSetupAction(action) => write_setup_effect(writer, *action),
        LauncherEffect::AssignCommandHotkey { identifier, chord } => {
            write_hotkey_effect(writer, identifier, chord.as_deref());
        }
    }
    writer.close_object();
    assert!(writer.needs_separator, "the effect is complete");
    assert!(writer.text.ends_with('}'), "the effect is an object");
}

pub fn write_data_summary(writer: &mut JsonWriter, summary: &DataSummary) {
    writer.key("data_summary");
    writer.open_object();
    writer.key("application_count");
    writer.count(summary.application_count);
    writer.key("catalog_item_count");
    writer.count(summary.catalog_item_count);
    writer.key("clipboard_entry_count");
    writer.count(summary.clipboard_entry_count);
    writer.key("usage_record_count");
    writer.count(summary.usage_record_count);
    writer.key("favorite_count");
    writer.count(summary.favorite_count);
    writer.key("catalog_update_pending");
    writer.boolean(summary.catalog_update_pending);
    writer.close_object();
    assert!(
        summary.application_count < summary.catalog_item_count,
        "the commands follow the applications"
    );
    assert!(writer.needs_separator, "the summary is complete");
}

#[must_use]
pub fn view_state_json(state: &ViewState) -> String {
    let mut writer = JsonWriter::new();
    write_view_state(&mut writer, state);
    let text = writer.finish();
    assert!(text.starts_with('{'), "the document is an object");
    assert!(text.ends_with('}'), "the document is closed");
    text
}

#[must_use]
pub fn transition_json(
    effects: &[LauncherEffect],
    summary: &DataSummary,
    state: &ViewState,
) -> String {
    let mut writer = JsonWriter::new();
    writer.open_object();
    writer.key("version");
    writer.integer(i64::from(ENCODING_VERSION));
    writer.key("effects");
    writer.open_array();
    for effect in effects {
        write_effect(&mut writer, effect);
    }
    writer.close_array();
    write_data_summary(&mut writer, summary);
    writer.key("view_state");
    write_view_state(&mut writer, state);
    writer.close_object();
    let text = writer.finish();
    assert!(text.starts_with("{\"version\":"), "the version leads");
    assert!(text.ends_with("}}"), "the view state closes the document");
    text
}
