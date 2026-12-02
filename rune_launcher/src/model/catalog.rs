use launcher_core::launcher_catalog::{ApplicationRecord, LAUNCHER_COMMANDS};
use launcher_core::ranking::CATALOG_ENTRY_COUNT_MAX;

pub const APPLICATION_SUFFIX: &str = ".app";
pub const SETTINGS_EXTENSION_POINT_ENTRY: &str = "<string>com.apple.Settings.extension.ui</string>";
pub const SETTINGS_PANE_DIRECTORY: &str = "/System/Library/ExtensionKit/Extensions";
pub const SETTINGS_URL_PREFIX: &str = "x-apple.systempreferences:";
pub const INTERNAL_NAME_SUFFIXES: [&str; 4] = ["Extension", "Preferences", "Settings", "Ext"];

#[must_use]
pub fn declares_settings_extension(information_text: &str) -> bool {
    let declared = information_text.contains(SETTINGS_EXTENSION_POINT_ENTRY);
    if declared {
        assert!(!information_text.is_empty(), "a declaration has text");
    }
    assert!(
        SETTINGS_EXTENSION_POINT_ENTRY.starts_with("<string>"),
        "the entry is a value"
    );
    declared
}

#[must_use]
pub fn settings_pane_title(display_name: &str) -> Option<String> {
    let name = display_name.trim().replace('\u{a0}', " ");
    let internal = !name.contains(' ')
        && INTERNAL_NAME_SUFFIXES
            .iter()
            .any(|suffix| name.len() > suffix.len() && name.ends_with(suffix));
    let title = (usable_title(&name) && !internal).then_some(name);
    assert!(
        title.as_ref().is_none_or(|text| !text.is_empty()),
        "a title has text"
    );
    assert!(
        title.as_ref().is_none_or(|text| !text.contains('/')),
        "a title is one path component"
    );
    title
}

#[must_use]
pub fn settings_pane_url(bundle_identifier: &str) -> Option<String> {
    let usable = !bundle_identifier.is_empty()
        && bundle_identifier
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || ".-_".contains(character));
    let url = usable.then(|| format!("{SETTINGS_URL_PREFIX}{bundle_identifier}"));
    assert!(
        url.as_ref()
            .is_none_or(|text| text.starts_with(SETTINGS_URL_PREFIX)),
        "a scheme"
    );
    if url.is_some() {
        assert!(usable, "only a plain identifier forms a URL");
    }
    url
}

#[must_use]
pub fn settings_pane_records(paths: &[String], display_names: &[String]) -> Vec<ApplicationRecord> {
    assert_eq!(paths.len(), display_names.len(), "one name for each pane");
    let mut records: Vec<ApplicationRecord> = Vec::new();
    for (path, display_name) in paths.iter().zip(display_names) {
        let Some(title) = settings_pane_title(display_name) else {
            continue;
        };
        if path.starts_with('/') && records.iter().all(|record| record.title != title) {
            records.push(ApplicationRecord {
                title,
                path: path.clone(),
            });
        }
    }
    assert!(
        records.len() <= paths.len(),
        "one record at most for each pane"
    );
    assert!(
        records.iter().all(|record| record.path.starts_with('/')),
        "every pane has an absolute path"
    );
    records
}

#[must_use]
pub fn applescript_string(text: &str) -> String {
    let escaped = text.replace('\\', "\\\\").replace('"', "\\\"");
    let literal = format!("\"{escaped}\"");
    assert!(literal.starts_with('"'), "a literal opens with a quote");
    assert!(
        literal.len() >= text.len() + 2,
        "escaping only adds characters"
    );
    literal
}

#[must_use]
pub fn information_window_script(path: &str) -> String {
    assert!(path.starts_with('/'), "an inspected path is absolute");
    let script = format!(
        "tell application \"Finder\"\nactivate\nopen information window of \
         (POSIX file {} as alias)\nend tell\n",
        applescript_string(path)
    );
    assert!(
        script.ends_with("end tell\n"),
        "the script closes its block"
    );
    script
}

fn usable_title(title: &str) -> bool {
    let usable = !title.trim().is_empty() && !title.contains(['\t', '\n', '/']);
    if usable {
        assert!(!title.is_empty(), "a usable title has text");
    }
    usable
}

#[must_use]
pub fn application_title(path: &str, display_name: &str) -> Option<String> {
    let name = path.rsplit('/').next()?;
    let file_title = name.strip_suffix(APPLICATION_SUFFIX)?;
    if !usable_title(file_title) || path.contains('\n') {
        return None;
    }
    let shown = display_name
        .strip_suffix(APPLICATION_SUFFIX)
        .unwrap_or(display_name);
    let title = if usable_title(shown) {
        shown
    } else {
        file_title
    };
    assert!(
        path.ends_with(APPLICATION_SUFFIX),
        "an application path ends with .app"
    );
    assert!(!title.contains('/'), "a title is one path component");
    Some(title.to_owned())
}

#[must_use]
pub fn application_records(paths: &[String], display_names: &[String]) -> Vec<ApplicationRecord> {
    assert!(
        display_names.is_empty() || display_names.len() == paths.len(),
        "one display name for each path, or none"
    );
    let records: Vec<ApplicationRecord> = paths
        .iter()
        .enumerate()
        .take(CATALOG_ENTRY_COUNT_MAX - LAUNCHER_COMMANDS.len())
        .filter(|(_, path)| path.starts_with('/'))
        .filter_map(|(index, path)| {
            let display_name = display_names.get(index).map_or("", String::as_str);
            application_title(path, display_name).map(|title| ApplicationRecord {
                title,
                path: path.clone(),
            })
        })
        .collect();
    assert!(
        records.len() <= paths.len(),
        "one record at most for each path"
    );
    assert!(
        records.iter().all(|record| record.path.starts_with('/')),
        "every record has an absolute path"
    );
    records
}
