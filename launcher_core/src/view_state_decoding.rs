use crate::action_panel::ActionSymbol;
use crate::calculation_presentation::CalculationSegment;
use crate::clipboard_presentation::InformationRow;
use crate::json_document::{JsonValue, parse_document};
use crate::launcher_catalog::{ALL_LAUNCHER_COMMANDS, LauncherCommand};
use crate::launcher_navigation::LauncherView;
use crate::launcher_state::EMOJI_RESULT_LIMIT;
use crate::view_state::{
    ActionBarState, ActionPanelRow, ActionPanelView, ActionPill, CalculationCard, ClipboardDetail,
    CommandPill, IconKey, RowKind, SectionHeader, ViewRow, ViewSection, ViewState,
};

pub const PAYLOAD_EXTENSIONS: [&str; 4] = ["txt", "html", "png", "jpg"];
pub const ROW_COUNT_MAX: usize = 100_000;
const _: () = assert!(
    EMOJI_RESULT_LIMIT <= ROW_COUNT_MAX,
    "every list of the core decodes"
);

fn member<'value>(value: &'value JsonValue, name: &str) -> Result<&'value JsonValue, String> {
    let found = value
        .member(name)
        .ok_or_else(|| format!("the member '{name}' is missing"))?;
    assert!(!name.is_empty(), "a member has a name");
    assert!(value.as_object().is_some(), "only an object has members");
    Ok(found)
}

fn text(value: &JsonValue, name: &str) -> Result<String, String> {
    assert!(!name.contains('"'), "a member name is plain");
    let found = member(value, name)?
        .as_text()
        .ok_or_else(|| format!("the member '{name}' is not text"))?
        .to_owned();
    assert!(found.len() < usize::MAX, "a text is bounded");
    assert!(!name.is_empty(), "a member has a name");
    Ok(found)
}

fn optional_text(value: &JsonValue, name: &str) -> Result<Option<String>, String> {
    let found = match member(value, name)? {
        JsonValue::Null => None,
        JsonValue::Text(found) => Some(found.clone()),
        _ => return Err(format!("the member '{name}' is not text or null")),
    };
    assert!(found.as_ref().is_none_or(|found| found.len() < usize::MAX));
    assert!(!name.is_empty(), "a member has a name");
    Ok(found)
}

fn boolean(value: &JsonValue, name: &str) -> Result<bool, String> {
    let found = match member(value, name)? {
        JsonValue::Boolean(found) => *found,
        _ => return Err(format!("the member '{name}' is not a boolean")),
    };
    assert!(!name.is_empty(), "a member has a name");
    assert!(usize::from(found) <= 1, "a boolean is a bit");
    Ok(found)
}

fn optional_boolean(value: &JsonValue, name: &str) -> Result<bool, String> {
    let found = match value.member(name) {
        None | Some(JsonValue::Null) => false,
        Some(JsonValue::Boolean(found)) => *found,
        Some(_) => return Err(format!("the member '{name}' is not a boolean or null")),
    };
    assert!(!name.is_empty(), "a member has a name");
    assert!(value.as_object().is_some(), "only an object has members");
    Ok(found)
}

fn count_of(value: &JsonValue, name: &str) -> Result<usize, String> {
    let number = value
        .as_number()
        .ok_or_else(|| format!("the member '{name}' is not a number"))?;
    if number < 0.0 || number.fract() != 0.0 || number > 1.0e9 {
        return Err(format!("the member '{name}' is not a count"));
    }
    let count = format!("{number:.0}")
        .parse::<usize>()
        .map_err(|error| format!("the member '{name}' is not a count: {error}"))?;
    assert!(count <= 1_000_000_000, "a count is bounded");
    assert!(number >= 0.0, "a count is not negative");
    Ok(count)
}

fn optional_count(value: &JsonValue, name: &str) -> Result<Option<usize>, String> {
    let found = match member(value, name)? {
        JsonValue::Null => None,
        number => Some(count_of(number, name)?),
    };
    assert!(found.is_none_or(|count| count <= 1_000_000_000));
    assert!(!name.is_empty(), "a member has a name");
    Ok(found)
}

fn array<'value>(value: &'value JsonValue, name: &str) -> Result<&'value [JsonValue], String> {
    let items = member(value, name)?
        .as_array()
        .ok_or_else(|| format!("the member '{name}' is not an array"))?;
    if items.len() > ROW_COUNT_MAX {
        return Err(format!("the member '{name}' has too many items"));
    }
    assert!(items.len() <= ROW_COUNT_MAX, "a list is bounded");
    Ok(items)
}

fn nullable<'value>(
    value: &'value JsonValue,
    name: &str,
) -> Result<Option<&'value JsonValue>, String> {
    let found = member(value, name)?;
    let present = (*found != JsonValue::Null).then_some(found);
    assert!(present.is_none_or(|found| *found != JsonValue::Null));
    assert!(!name.is_empty(), "a member has a name");
    Ok(present)
}

#[must_use]
pub fn launcher_view_named(name: &str) -> Option<LauncherView> {
    let view = [
        LauncherView::Root,
        LauncherView::ClipboardHistory,
        LauncherView::EmojiPicker,
        LauncherView::Setup,
    ]
    .into_iter()
    .find(|view| view.name() == name);
    assert!(
        view.is_none_or(|view| view.name() == name),
        "a view keeps its name"
    );
    assert!(name.len() < usize::MAX, "a name is bounded");
    view
}

#[must_use]
pub fn row_kind_named(name: &str) -> Option<RowKind> {
    let kind = [
        RowKind::Application,
        RowKind::SettingsPane,
        RowKind::Command,
        RowKind::Calculation,
        RowKind::ClipboardEntry,
        RowKind::Emoji,
        RowKind::SetupRequirement,
    ]
    .into_iter()
    .find(|kind| kind.name() == name);
    assert!(
        kind.is_none_or(|kind| kind.name() == name),
        "a kind keeps its name"
    );
    assert!(name.len() < usize::MAX, "a name is bounded");
    kind
}

fn clipboard_image_key(rest: &str) -> Option<IconKey> {
    let (digest_text, extension_text) = rest.split_once('.')?;
    if digest_text.len() != 16 {
        return None;
    }
    let digest = u64::from_str_radix(digest_text, 16).ok()?;
    let extension = PAYLOAD_EXTENSIONS
        .into_iter()
        .find(|extension| *extension == extension_text)?;
    assert!(!extension.is_empty(), "an extension has text");
    assert_eq!(digest_text.len(), 16, "a digest has sixteen digits");
    Some(IconKey::ClipboardImage { digest, extension })
}

#[must_use]
pub fn icon_key_named(key: &str) -> Option<IconKey> {
    let command = ALL_LAUNCHER_COMMANDS
        .into_iter()
        .find(|command: &LauncherCommand| command.identifier() == key);
    let icon = match key {
        "" => Some(IconKey::None),
        "clipboard_text" => Some(IconKey::ClipboardText),
        "clipboard_markup" => Some(IconKey::ClipboardMarkup),
        _ if command.is_some() => command.map(IconKey::Command),
        _ => {
            if let Some(name) = key.strip_prefix("symbol:") {
                ActionSymbol::from_system_name(name).map(IconKey::Symbol)
            } else if let Some(path) = key.strip_prefix("application:") {
                Some(IconKey::Application {
                    path: path.to_owned(),
                })
            } else {
                key.strip_prefix("clipboard_image:")
                    .and_then(clipboard_image_key)
            }
        }
    };
    assert!(
        icon.as_ref().is_none_or(|icon| icon.key() == key),
        "the key round-trips"
    );
    assert!(key.len() < usize::MAX, "a key is bounded");
    icon
}

fn icon(value: &JsonValue, name: &str) -> Result<IconKey, String> {
    let key = text(value, name)?;
    let icon = icon_key_named(&key).ok_or_else(|| format!("unknown icon key '{key}'"))?;
    assert_eq!(icon.key(), key, "the key round-trips");
    assert!(!name.is_empty(), "a member has a name");
    Ok(icon)
}

fn section_header(value: &JsonValue) -> Result<SectionHeader, String> {
    let header = SectionHeader {
        title: text(value, "title")?,
        count: optional_count(value, "count")?,
        count_is_lower_bound: boolean(value, "count_is_lower_bound")?,
    };
    if header.title.is_empty() {
        return Err("a section header has no title".to_owned());
    }
    assert!(!header.title.is_empty(), "a header has a title");
    assert!(header.text().starts_with(&header.title), "the title leads");
    Ok(header)
}

fn calculation(value: &JsonValue) -> Result<CalculationCard, String> {
    let mut expression_segments = Vec::new();
    for segment in array(value, "expression_segments")? {
        expression_segments.push(CalculationSegment {
            text: text(segment, "text")?,
            is_operator: boolean(segment, "is_operator")?,
        });
    }
    let card = CalculationCard {
        expression_segments,
        answer_text: text(value, "answer_text")?,
        operation_label: text(value, "operation_label")?,
        answer_label: text(value, "answer_label")?,
    };
    if card.answer_text.is_empty() {
        return Err("a calculation has no answer".to_owned());
    }
    assert!(!card.answer_text.is_empty(), "a card shows an answer");
    assert!(card.expression_segments.len() <= ROW_COUNT_MAX, "bounded");
    Ok(card)
}

fn optional_texts(value: &JsonValue, name: &str) -> Result<Vec<String>, String> {
    let Some(items) = value.as_object().and_then(|members| {
        members
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, item)| item)
    }) else {
        return Ok(Vec::new());
    };
    let items = items
        .as_array()
        .ok_or_else(|| format!("'{name}' is not a list"))?;
    let mut texts = Vec::new();
    for item in items {
        let text = item
            .as_text()
            .ok_or_else(|| format!("an item of '{name}' is not text"))?;
        texts.push(text.to_owned());
    }
    assert_eq!(texts.len(), items.len(), "every item is read");
    assert!(!name.is_empty(), "a member has a name");
    Ok(texts)
}

fn row(value: &JsonValue) -> Result<ViewRow, String> {
    let kind_name = text(value, "kind")?;
    let kind =
        row_kind_named(&kind_name).ok_or_else(|| format!("unknown row kind '{kind_name}'"))?;
    let decoded = ViewRow {
        kind,
        title: text(value, "title")?,
        subtitle: text(value, "subtitle")?,
        accessory: text(value, "accessory")?,
        icon: icon(value, "icon")?,
        calculation: nullable(value, "calculation")?
            .map(calculation)
            .transpose()?,
        shortcut: optional_text(value, "shortcut")?,
        running: optional_boolean(value, "running")?,
        hotkey: optional_texts(value, "hotkey")?,
    };
    assert_eq!(decoded.kind.name(), kind_name, "the kind round-trips");
    if decoded.calculation.is_some() {
        assert!(
            decoded.kind == RowKind::Calculation,
            "only a calculation row has a card"
        );
    }
    Ok(decoded)
}

fn clipboard_detail(value: &JsonValue) -> Result<ClipboardDetail, String> {
    let mut information = Vec::new();
    for entry in array(value, "information")? {
        information.push(InformationRow {
            label: text(entry, "label")?,
            value: text(entry, "value")?,
        });
    }
    let detail = ClipboardDetail {
        preview_text: text(value, "preview_text")?,
        image: icon(value, "image")?,
        information_title: text(value, "information_title")?,
        information,
        source_icon: icon(value, "source_icon")?,
    };
    if detail.information.is_empty() {
        return Err("a clipboard detail has no information".to_owned());
    }
    assert!(!detail.information.is_empty(), "a detail has information");
    assert!(detail.information.len() <= ROW_COUNT_MAX, "bounded");
    Ok(detail)
}

fn action_pill(value: &JsonValue) -> Result<ActionPill, String> {
    let mut key_caps = Vec::new();
    for cap in array(value, "key_caps")? {
        let cap = cap.as_text().ok_or("a key cap is not text")?;
        key_caps.push(cap.to_owned());
    }
    let pill = ActionPill {
        title: text(value, "title")?,
        key_caps,
    };
    if pill.title.is_empty() {
        return Err("an action pill has no title".to_owned());
    }
    assert!(!pill.title.is_empty(), "a pill has a title");
    assert!(pill.key_caps.len() <= ROW_COUNT_MAX, "bounded");
    Ok(pill)
}

fn command_pill(value: &JsonValue) -> Result<CommandPill, String> {
    let pill = CommandPill {
        title: text(value, "title")?,
        icon: icon(value, "icon")?,
    };
    if pill.title.is_empty() {
        return Err("a command pill has no title".to_owned());
    }
    assert!(!pill.title.is_empty(), "a pill has a title");
    assert!(pill.icon.key().len() < usize::MAX, "bounded");
    Ok(pill)
}

fn action_bar(value: &JsonValue) -> Result<ActionBarState, String> {
    let bar = ActionBarState {
        command: nullable(value, "command")?.map(command_pill).transpose()?,
        primary: nullable(value, "primary")?.map(action_pill).transpose()?,
        actions: nullable(value, "actions")?.map(action_pill).transpose()?,
    };
    if bar.primary.is_some() != bar.actions.is_some() {
        return Err("the action bar has a primary pill without actions".to_owned());
    }
    assert_eq!(
        bar.primary.is_some(),
        bar.actions.is_some(),
        "the actions follow"
    );
    assert!(
        bar.command
            .as_ref()
            .is_none_or(|pill| !pill.title.is_empty())
    );
    Ok(bar)
}

fn action_panel_row(value: &JsonValue) -> Result<ActionPanelRow, String> {
    let mut key_caps = Vec::new();
    for cap in array(value, "key_caps")? {
        let cap = cap.as_text().ok_or("a key cap is not text")?;
        key_caps.push(cap.to_owned());
    }
    let row = ActionPanelRow {
        title: text(value, "title")?,
        key_caps,
        destructive: boolean(value, "destructive")?,
        icon: icon(value, "icon")?,
        group: count_of(member(value, "group")?, "group")?,
    };
    if row.title.is_empty() {
        return Err("an action row has no title".to_owned());
    }
    assert!(!row.title.is_empty(), "an action row has a title");
    assert!(row.key_caps.len() <= ROW_COUNT_MAX, "bounded");
    Ok(row)
}

fn action_panel(value: &JsonValue) -> Result<ActionPanelView, String> {
    let mut rows = Vec::new();
    for entry in array(value, "rows")? {
        rows.push(action_panel_row(entry)?);
    }
    let panel = ActionPanelView {
        title: optional_text(value, "title")?,
        query: text(value, "query")?,
        placeholder: text(value, "placeholder")?,
        rows,
        selection: optional_count(value, "selection")?,
    };
    if panel
        .selection
        .is_some_and(|index| index >= panel.rows.len())
    {
        return Err("the action selection is outside the rows".to_owned());
    }
    assert!(
        panel.selection.is_none_or(|index| index < panel.rows.len()),
        "valid selection"
    );
    assert!(panel.rows.len() <= ROW_COUNT_MAX, "bounded");
    Ok(panel)
}

fn view_section(value: &JsonValue) -> Result<ViewSection, String> {
    let section = ViewSection {
        header: section_header(member(value, "header")?)?,
        first_row: count_of(member(value, "first_row")?, "first_row")?,
        row_count: count_of(member(value, "row_count")?, "row_count")?,
    };
    if section.row_count == 0 {
        return Err("a section holds no row".to_owned());
    }
    assert!(section.row_count >= 1, "a section holds a row");
    assert!(!section.header.title.is_empty(), "a section has a title");
    Ok(section)
}

pub fn decode_view_state(value: &JsonValue) -> Result<ViewState, String> {
    let view_name = text(value, "view")?;
    let view =
        launcher_view_named(&view_name).ok_or_else(|| format!("unknown view '{view_name}'"))?;
    let mut rows = Vec::new();
    for entry in array(value, "rows")? {
        rows.push(row(entry)?);
    }
    let mut sections = Vec::new();
    for entry in array(value, "sections")? {
        sections.push(view_section(entry)?);
    }
    let state = ViewState {
        panel_visible: boolean(value, "panel_visible")?,
        view,
        query: text(value, "query")?,
        placeholder: text(value, "placeholder")?,
        filter_title: optional_text(value, "filter_title")?,
        section_header: nullable(value, "section_header")?
            .map(section_header)
            .transpose()?,
        sections,
        query_selected: boolean(value, "query_selected")?,
        rows,
        selection: optional_count(value, "selection")?,
        grid_columns: count_of(member(value, "grid_columns")?, "grid_columns")?,
        clipboard_detail: nullable(value, "clipboard_detail")?
            .map(clipboard_detail)
            .transpose()?,
        primary_action_title: optional_text(value, "primary_action_title")?,
        action_bar: action_bar(member(value, "action_bar")?)?,
        action_panel: nullable(value, "action_panel")?
            .map(action_panel)
            .transpose()?,
        row_shortcuts_visible: optional_boolean(value, "row_shortcuts_visible")?,
    };
    if state.selection.is_some_and(|row| row >= state.rows.len()) {
        return Err("the selection is outside the rows".to_owned());
    }
    assert!(
        state.selection.is_none_or(|row| row < state.rows.len()),
        "valid selection"
    );
    assert_eq!(state.view.name(), view_name, "the view round-trips");
    Ok(state)
}

pub fn parse_view_state_json(text: &str) -> Result<ViewState, String> {
    let document = parse_document(text)?;
    assert!(document.as_object().is_some() || document != JsonValue::Null);
    let state = decode_view_state(&document)?;
    assert!(!text.is_empty(), "a document has text");
    assert!(state.rows.len() <= ROW_COUNT_MAX, "the rows are bounded");
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view_state_encoding::view_state_json;

    fn sample_rows() -> Vec<ViewRow> {
        let card = CalculationCard {
            expression_segments: vec![CalculationSegment {
                text: "\u{d7}".to_owned(),
                is_operator: true,
            }],
            answer_text: "87".to_owned(),
            operation_label: "Twelve".to_owned(),
            answer_label: "Eighty-Seven".to_owned(),
        };
        let row = |kind, title: &str, icon, calculation| ViewRow {
            kind,
            title: title.to_owned(),
            subtitle: String::new(),
            accessory: "Application".to_owned(),
            icon,
            calculation,
            shortcut: Some("\u{2318}1".to_owned()),
            running: kind == RowKind::Application,
            hotkey: if kind == RowKind::Application {
                vec![
                    "\u{2303}".to_owned(),
                    "\u{2318}".to_owned(),
                    "Space".to_owned(),
                ]
            } else {
                Vec::new()
            },
        };
        vec![
            row(
                RowKind::ClipboardEntry,
                "Image (240x160)",
                IconKey::ClipboardImage {
                    digest: 0x0123_4567_89ab_cdef,
                    extension: "png",
                },
                None,
            ),
            row(RowKind::Calculation, "87", IconKey::None, Some(card)),
            row(
                RowKind::Application,
                "Safari",
                IconKey::Application {
                    path: "/Applications/Safari.app".to_owned(),
                },
                None,
            ),
        ]
    }

    fn sample_action_bar() -> ActionBarState {
        ActionBarState {
            command: Some(CommandPill {
                title: "Clipboard History".to_owned(),
                icon: IconKey::Command(LauncherCommand::ClipboardHistory),
            }),
            primary: Some(ActionPill {
                title: "Copy to Clipboard".to_owned(),
                key_caps: vec!["\u{21B5}".to_owned()],
            }),
            actions: Some(ActionPill {
                title: "Actions".to_owned(),
                key_caps: vec!["\u{2318}".to_owned(), "K".to_owned()],
            }),
        }
    }

    fn sample_state() -> ViewState {
        ViewState {
            panel_visible: true,
            view: LauncherView::ClipboardHistory,
            query: "a\"b\\c\u{e9}".to_owned(),
            placeholder: "Type to filter entries...".to_owned(),
            filter_title: Some("All Types".to_owned()),
            section_header: Some(SectionHeader {
                title: "Today".to_owned(),
                count: Some(3),
                count_is_lower_bound: false,
            }),
            sections: vec![ViewSection {
                header: SectionHeader {
                    title: "Today".to_owned(),
                    count: Some(3),
                    count_is_lower_bound: false,
                },
                first_row: 0,
                row_count: 3,
            }],
            query_selected: true,
            rows: sample_rows(),
            selection: Some(2),
            grid_columns: 0,
            clipboard_detail: Some(ClipboardDetail {
                preview_text: "line one\nline two".to_owned(),
                image: IconKey::None,
                information_title: "Information".to_owned(),
                information: vec![InformationRow {
                    label: "Type".to_owned(),
                    value: "Text".to_owned(),
                }],
                source_icon: IconKey::Application {
                    path: "/Applications/Safari.app".to_owned(),
                },
            }),
            primary_action_title: Some("Copy to Clipboard".to_owned()),
            action_bar: sample_action_bar(),
            action_panel: Some(ActionPanelView {
                title: None,
                query: "co".to_owned(),
                placeholder: "Search for actions...".to_owned(),
                rows: vec![ActionPanelRow {
                    title: "Copy Path".to_owned(),
                    key_caps: vec!["\u{21E7}".to_owned(), "\u{2318}".to_owned(), "C".to_owned()],
                    destructive: false,
                    icon: IconKey::Symbol(ActionSymbol::CopyDocument),
                    group: 1,
                }],
                selection: Some(0),
            }),
            row_shortcuts_visible: true,
        }
    }

    #[test]
    fn encoded_view_state_decodes_to_the_same_value() {
        let state = sample_state();
        let decoded = parse_view_state_json(&view_state_json(&state));
        assert_eq!(decoded, Ok(state));
    }

    #[test]
    fn unknown_icon_key_is_rejected() {
        let text = view_state_json(&sample_state()).replace("clipboard_text", "unknown");
        let replaced = text.replace("\"icon\":\"\"", "\"icon\":\"unknown_icon\"");
        assert!(parse_view_state_json(&replaced).is_err());
        assert_eq!(icon_key_named("clipboard_image:12.png"), None);
    }

    #[test]
    fn selection_outside_the_rows_is_rejected() {
        let text = view_state_json(&sample_state()).replace("\"selection\":2", "\"selection\":9");
        assert!(parse_view_state_json(&text).is_err());
    }
}
