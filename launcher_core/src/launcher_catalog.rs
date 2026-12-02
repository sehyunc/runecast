use crate::launcher_navigation::LauncherView;
use crate::ranking::{CATALOG_ENTRY_COUNT_MAX, CatalogEntry, catalog_entry};
use crate::text_matching::searchable_name;

pub const FAVORITE_COUNT_MAX: usize = 6;
pub const APPLICATION_ACCESSORY: &str = "Application";
pub const COMMAND_ACCESSORY: &str = "Command";
pub const SETTINGS_PANE_ACCESSORY: &str = "System Setting";
pub const SETTINGS_PANE_GROUP_TITLE: &str = "System Settings";
pub const SETTINGS_PANE_SUFFIX: &str = ".appex";
pub const SETUP_PRODUCT_NAME: &str = "Runecast";

#[must_use]
pub fn is_settings_pane_path(path: &str) -> bool {
    let pane = path.starts_with('/')
        && std::path::Path::new(path)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("appex"));
    if pane {
        assert!(
            path.len() > SETTINGS_PANE_SUFFIX.len(),
            "a pane path names a bundle"
        );
        assert!(
            bundle_file_title(path).is_none(),
            "a pane is no application"
        );
    }
    pane
}
pub const STANDARD_APPLICATION_ROOTS: [&str; 2] = ["/Applications/", "/System/Applications/"];
pub const USER_DIRECTORY_PREFIX: &str = "/Users/";
pub const USER_APPLICATION_FOLDER: &str = "/Applications/";
pub const BUNDLE_FOLDER_MARKER: &str = ".app/";
pub const BUNDLE_SUFFIX: &str = ".app";

#[must_use]
pub fn bundle_file_title(path: &str) -> Option<&str> {
    let name = path.rsplit('/').next()?;
    let title = name
        .strip_suffix(BUNDLE_SUFFIX)
        .filter(|title| !title.is_empty());
    assert!(
        title.is_none_or(|title| !title.contains('/')),
        "a file title is one path component"
    );
    assert!(
        title.is_none_or(|title| path.ends_with(&format!("{title}{BUNDLE_SUFFIX}"))),
        "the file title ends the path"
    );
    title
}

#[must_use]
pub fn display_name_differs(title: &str, path: &str) -> bool {
    let differs =
        bundle_file_title(path).is_some_and(|file_title| !file_title.eq_ignore_ascii_case(title));
    assert!(
        !differs || !title.is_empty() || path.ends_with(BUNDLE_SUFFIX),
        "a bundle differs"
    );
    if differs {
        assert!(path.starts_with('/'), "only a path names a bundle");
    }
    differs
}

fn standard_application_remainder(path: &str) -> Option<&str> {
    let remainder = STANDARD_APPLICATION_ROOTS
        .iter()
        .find_map(|root| path.strip_prefix(root))
        .or_else(|| {
            let user_path = path.strip_prefix(USER_DIRECTORY_PREFIX)?;
            let (user_name, rest) = user_path.split_once('/')?;
            let remainder = format!("/{rest}");
            (!user_name.is_empty() && remainder.starts_with(USER_APPLICATION_FOLDER))
                .then(|| &rest[USER_APPLICATION_FOLDER.len() - 1..])
        });
    assert!(
        remainder.is_none_or(|rest| path.ends_with(rest)),
        "the remainder ends the path"
    );
    assert!(path.starts_with('/'), "an application path is absolute");
    remainder
}

#[must_use]
pub fn application_subtitle(title: &str, path: &str) -> String {
    let standard = standard_application_remainder(path)
        .is_some_and(|rest| !rest.contains(BUNDLE_FOLDER_MARKER))
        && !display_name_differs(title, path);
    let subtitle = if standard {
        String::new()
    } else {
        path.to_owned()
    };
    assert!(
        subtitle.is_empty() || subtitle == path,
        "the subtitle is the whole path or nothing"
    );
    assert!(!subtitle.contains('\n'), "a subtitle is one line");
    subtitle
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LauncherCommand {
    ClipboardHistory,
    EmojiPicker,
    SetUp,
    DefaultLauncher,
}

pub const LAUNCHER_COMMANDS: [LauncherCommand; 2] = [
    LauncherCommand::ClipboardHistory,
    LauncherCommand::EmojiPicker,
];

pub const ALL_LAUNCHER_COMMANDS: [LauncherCommand; 4] = [
    LauncherCommand::ClipboardHistory,
    LauncherCommand::EmojiPicker,
    LauncherCommand::SetUp,
    LauncherCommand::DefaultLauncher,
];

pub const DEFAULT_FAVORITE_COMMANDS: [LauncherCommand; 0] = [];

impl LauncherCommand {
    #[must_use]
    pub fn title(self) -> &'static str {
        let title = match self {
            LauncherCommand::ClipboardHistory => "Clipboard History",
            LauncherCommand::EmojiPicker => "Search Emoji & Symbols",
            LauncherCommand::SetUp => "Set Up Runecast",
            LauncherCommand::DefaultLauncher => crate::default_launcher::DEFAULT_LAUNCHER_TITLE,
        };
        assert!(!title.is_empty(), "a command has a title");
        assert!(!title.contains('\t'), "a title is one field");
        title
    }

    #[must_use]
    pub fn group_title(self) -> &'static str {
        let title = match self {
            LauncherCommand::ClipboardHistory => "Clipboard",
            LauncherCommand::EmojiPicker => "Emoji",
            LauncherCommand::SetUp | LauncherCommand::DefaultLauncher => SETUP_PRODUCT_NAME,
        };
        assert!(!title.is_empty(), "a command group has a title");
        assert!(
            title != self.title(),
            "the group title differs from the title"
        );
        title
    }

    #[must_use]
    pub fn identifier(self) -> &'static str {
        let identifier = match self {
            LauncherCommand::ClipboardHistory => "command:clipboard_history",
            LauncherCommand::EmojiPicker => "command:emoji_picker",
            LauncherCommand::SetUp => "command:set_up",
            LauncherCommand::DefaultLauncher => "command:default_launcher",
        };
        assert!(
            identifier.starts_with("command:"),
            "a command identifier has a prefix"
        );
        assert!(!identifier.starts_with('/'), "a command is not a path");
        identifier
    }

    #[must_use]
    pub fn from_identifier(identifier: &str) -> Option<LauncherCommand> {
        let command = ALL_LAUNCHER_COMMANDS
            .iter()
            .copied()
            .find(|command| command.identifier() == identifier);
        if command.is_some() {
            assert!(
                identifier.starts_with("command:"),
                "only command identifiers name commands"
            );
        }
        assert!(
            command.is_none_or(|found| found.identifier() == identifier),
            "the identifier round trips"
        );
        command
    }

    #[must_use]
    pub fn view(self) -> LauncherView {
        let view = match self {
            LauncherCommand::ClipboardHistory => LauncherView::ClipboardHistory,
            LauncherCommand::EmojiPicker => LauncherView::EmojiPicker,
            LauncherCommand::SetUp | LauncherCommand::DefaultLauncher => LauncherView::Setup,
        };
        assert!(view != LauncherView::Root, "a command opens a sub view");
        assert!(
            (view == LauncherView::EmojiPicker) == (self == LauncherCommand::EmojiPicker),
            "each command has its own view"
        );
        view
    }

    #[must_use]
    pub fn of_view(view: LauncherView) -> Option<LauncherCommand> {
        let command = match view {
            LauncherView::Root => None,
            LauncherView::ClipboardHistory => Some(LauncherCommand::ClipboardHistory),
            LauncherView::EmojiPicker => Some(LauncherCommand::EmojiPicker),
            LauncherView::Setup => Some(LauncherCommand::SetUp),
        };
        assert_eq!(
            command.is_none(),
            view == LauncherView::Root,
            "every sub view belongs to a command"
        );
        assert!(
            command.is_none_or(|found| found.view() == view),
            "the command opens the view"
        );
        command
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplicationRecord {
    pub title: String,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogItemKind {
    Application { path: String },
    SettingsPane { path: String },
    Command(LauncherCommand),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogItem {
    pub title: String,
    pub kind: CatalogItemKind,
}

impl CatalogItem {
    #[must_use]
    pub fn identifier(&self) -> &str {
        let identifier = match &self.kind {
            CatalogItemKind::Application { path } | CatalogItemKind::SettingsPane { path } => {
                path.as_str()
            }
            CatalogItemKind::Command(command) => command.identifier(),
        };
        assert!(!identifier.is_empty(), "an item has an identifier");
        assert!(!identifier.contains('\t'), "an identifier is one field");
        identifier
    }

    #[must_use]
    pub fn subtitle(&self) -> String {
        let subtitle = match &self.kind {
            CatalogItemKind::Application { path } => application_subtitle(&self.title, path),
            CatalogItemKind::SettingsPane { .. } => SETTINGS_PANE_GROUP_TITLE.to_owned(),
            CatalogItemKind::Command(command) => command.group_title().to_owned(),
        };
        assert!(
            !matches!(self.kind, CatalogItemKind::Application { .. })
                || subtitle.is_empty()
                || subtitle.starts_with('/'),
            "an application subtitle is a path"
        );
        assert!(!subtitle.contains('\n'), "a subtitle is one line");
        subtitle
    }

    #[must_use]
    pub fn accessory(&self) -> &'static str {
        let accessory = match self.kind {
            CatalogItemKind::Application { .. } => APPLICATION_ACCESSORY,
            CatalogItemKind::SettingsPane { .. } => SETTINGS_PANE_ACCESSORY,
            CatalogItemKind::Command(_) => COMMAND_ACCESSORY,
        };
        assert!(!accessory.is_empty(), "an accessory has text");
        assert!(accessory.is_ascii(), "an accessory is ASCII");
        accessory
    }
}

#[must_use]
pub fn record_is_valid(record: &ApplicationRecord) -> bool {
    let valid = !record.title.trim().is_empty()
        && !record.title.contains('\t')
        && !record.title.contains('\n')
        && record.path.starts_with('/')
        && !record.path.contains('\t')
        && !record.path.contains('\n');
    if valid {
        assert!(!record.title.is_empty(), "a valid record has a title");
        assert!(record.path.starts_with('/'), "a valid path is absolute");
    }
    valid
}

fn application_item(record: &ApplicationRecord) -> CatalogItem {
    assert!(
        record_is_valid(record),
        "only a valid record becomes an item"
    );
    let path = record.path.clone();
    let kind = if is_settings_pane_path(&path) {
        CatalogItemKind::SettingsPane { path }
    } else {
        CatalogItemKind::Application { path }
    };
    let item = CatalogItem {
        title: record.title.clone(),
        kind,
    };
    assert_eq!(
        item.identifier(),
        record.path,
        "an application is named by its path"
    );
    item
}

#[must_use]
pub fn catalog_items(applications: &[ApplicationRecord]) -> Vec<CatalogItem> {
    let items = catalog_items_with_commands(applications, &LAUNCHER_COMMANDS);
    assert!(
        items.len() >= LAUNCHER_COMMANDS.len(),
        "the standard commands are listed"
    );
    assert!(
        items
            .iter()
            .all(|item| item.kind != CatalogItemKind::Command(LauncherCommand::SetUp)),
        "the standard catalog has no setup command"
    );
    items
}

fn application_titles(records: &[ApplicationRecord]) -> Vec<String> {
    let titles: Vec<String> = records
        .iter()
        .filter(|record| record_is_valid(record) && !is_settings_pane_path(&record.path))
        .map(|record| record.title.to_lowercase())
        .collect();
    assert!(titles.len() <= records.len(), "one title for each record");
    assert!(
        titles.iter().all(|title| !title.trim().is_empty()),
        "an application title has text"
    );
    titles
}

#[must_use]
pub fn catalog_items_with_commands(
    applications: &[ApplicationRecord],
    commands: &[LauncherCommand],
) -> Vec<CatalogItem> {
    assert!(!commands.is_empty(), "a catalog lists a command");
    assert!(
        commands.len() <= ALL_LAUNCHER_COMMANDS.len(),
        "each command once"
    );
    let mut seen_titles: Vec<String> = Vec::new();
    let mut items: Vec<CatalogItem> = Vec::new();
    let application_count_max = CATALOG_ENTRY_COUNT_MAX - commands.len();
    let application_titles = application_titles(applications);
    for record in applications.iter().take(application_count_max) {
        let pane = is_settings_pane_path(&record.path);
        let pane_marker = if pane { "pane:" } else { "" };
        let title = record.title.to_lowercase();
        let shadowed_pane = pane && application_titles.contains(&title);
        let folded = format!("{pane_marker}{title}");
        if shadowed_pane
            || !record_is_valid(record)
            || items.iter().any(|item| item.identifier() == record.path)
        {
            continue;
        }
        match seen_titles.iter().position(|title| *title == folded) {
            None => {
                seen_titles.push(folded);
                items.push(application_item(record));
            }
            Some(index) => {
                let renamed = display_name_differs(&record.title, &record.path);
                if renamed && !display_name_differs(&items[index].title, items[index].identifier())
                {
                    items[index] = application_item(record);
                }
            }
        }
    }
    items.extend(commands.iter().map(|command| CatalogItem {
        title: command.title().to_owned(),
        kind: CatalogItemKind::Command(*command),
    }));
    assert!(
        items.len() <= CATALOG_ENTRY_COUNT_MAX,
        "the catalog stays bounded"
    );
    assert_eq!(
        items.len(),
        seen_titles.len() + commands.len(),
        "unique applications and every command"
    );
    items
}

#[must_use]
pub fn catalog_entries(items: &[CatalogItem]) -> Vec<CatalogEntry> {
    let entries: Vec<CatalogEntry> = items
        .iter()
        .map(|item| {
            let mut entry = catalog_entry(&item.title, item.identifier());
            if item.kind == CatalogItemKind::Command(LauncherCommand::DefaultLauncher) {
                entry.file_name = Some(searchable_name(
                    crate::default_launcher::DEFAULT_LAUNCHER_KEYWORDS,
                ));
            }
            entry
        })
        .collect();
    assert_eq!(entries.len(), items.len(), "one entry for each item");
    assert!(
        entries
            .iter()
            .zip(items)
            .all(|(entry, item)| entry.title == item.title),
        "entries keep the item order"
    );
    entries
}

#[must_use]
pub fn default_favorite_titles() -> Vec<String> {
    let titles: Vec<String> = DEFAULT_FAVORITE_COMMANDS
        .iter()
        .map(|command| command.title().to_owned())
        .collect();
    assert!(
        titles.len() < LAUNCHER_COMMANDS.len(),
        "a command stays in the Commands section"
    );
    assert!(titles.len() <= FAVORITE_COUNT_MAX, "favorites stay few");
    titles
}

#[must_use]
pub fn favorite_titles(file_text: Option<&str>) -> Vec<String> {
    let Some(file_text) = file_text else {
        return default_favorite_titles();
    };
    let titles: Vec<String> = file_text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(FAVORITE_COUNT_MAX)
        .map(str::to_owned)
        .collect();
    assert!(titles.len() <= FAVORITE_COUNT_MAX, "favorites stay few");
    assert!(
        titles.iter().all(|title| !title.is_empty()),
        "each favorite has a title"
    );
    titles
}

#[must_use]
pub fn favorite_indices(items: &[CatalogItem], titles: &[String]) -> Vec<usize> {
    let mut indices: Vec<usize> = Vec::new();
    for title in titles.iter().take(FAVORITE_COUNT_MAX) {
        let wanted = title.to_lowercase();
        if let Some(index) = items
            .iter()
            .position(|item| item.title.to_lowercase() == wanted)
        {
            indices.push(index);
        }
    }
    assert!(
        indices.len() <= titles.len(),
        "one row at most for each favorite"
    );
    assert!(
        indices.iter().all(|index| *index < items.len()),
        "each favorite names an item"
    );
    indices
}

#[must_use]
pub fn favorites_file_text(titles: &[String]) -> String {
    let mut text = String::new();
    for title in titles.iter().map(|title| title.trim()) {
        if !title.is_empty() {
            text.push_str(title);
            text.push('\n');
        }
    }
    assert!(
        text.is_empty() || text.ends_with('\n'),
        "the file ends with a line break"
    );
    assert!(
        text.lines().count() <= titles.len(),
        "one line at most for each title"
    );
    text
}

#[must_use]
pub fn suggestion_indices(
    items: &[CatalogItem],
    favorites: &[usize],
    recent_identifiers: &[String],
    row_count: usize,
) -> Vec<usize> {
    let mut indices: Vec<usize> = favorites.to_vec();
    let limit = row_count.max(favorites.len());
    for identifier in recent_identifiers {
        if indices.len() >= limit {
            break;
        }
        let found = items
            .iter()
            .position(|item| item.identifier() == identifier);
        if let Some(index) = found.filter(|index| !indices.contains(index)) {
            indices.push(index);
        }
    }
    assert!(indices.len() <= limit, "the suggestions stay few");
    assert!(
        indices.iter().all(|index| *index < items.len()),
        "each suggestion names an item"
    );
    indices
}

#[must_use]
pub fn command_indices(items: &[CatalogItem], excluded: &[usize]) -> Vec<usize> {
    let indices: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(index, item)| {
            matches!(item.kind, CatalogItemKind::Command(command)
                if command != LauncherCommand::DefaultLauncher)
                && !excluded.contains(index)
        })
        .map(|(index, _)| index)
        .collect();
    assert!(
        indices.len() <= ALL_LAUNCHER_COMMANDS.len(),
        "each command once"
    );
    assert!(
        indices.iter().all(|index| !excluded.contains(index)),
        "a suggestion is not repeated"
    );
    indices
}
