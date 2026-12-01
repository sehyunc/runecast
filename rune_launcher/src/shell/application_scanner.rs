use launcher_core::launcher_catalog::SETTINGS_PANE_SUFFIX;
use launcher_core::system_usage_prior::SystemUsageRecord;
use objc2::AnyThread;
use objc2_foundation::{
    NSBundle, NSDate, NSFileManager, NSMetadataItem, NSNumber, NSString, NSURL,
};
use rune_launcher::model::catalog::{
    APPLICATION_SUFFIX, SETTINGS_PANE_DIRECTORY, declares_settings_extension,
};
use std::fs;
use std::path::Path;

pub const DIRECTORY_VISIT_COUNT_MAX: usize = 4096;
pub const LAST_USED_DATE_ATTRIBUTE: &str = "kMDItemLastUsedDate";
pub const USE_COUNT_ATTRIBUTE: &str = "kMDItemUseCount";
pub const FIXED_APPLICATION_PATHS: [&str; 1] = ["/System/Library/CoreServices/Finder.app"];
pub const FLAT_APPLICATION_DIRECTORIES: [&str; 1] =
    ["/System/Library/CoreServices/Finder.app/Contents/Applications"];

pub fn search_directories(home_directory: &str) -> Vec<String> {
    assert!(
        home_directory.starts_with('/'),
        "the home directory is absolute"
    );
    let directories = vec![
        "/Applications".to_owned(),
        "/System/Applications".to_owned(),
        format!("{home_directory}/Applications"),
        "/System/Library/CoreServices/Applications".to_owned(),
    ];
    assert!(
        directories.iter().all(|path| path.starts_with('/')),
        "directories are absolute"
    );
    assert_eq!(directories.len(), 4, "four directories are searched");
    directories
}

fn directory_names(directory: &str) -> Vec<String> {
    assert!(
        directory.starts_with('/'),
        "a scanned directory is absolute"
    );
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    assert!(
        names.iter().all(|name| !name.contains('/')),
        "a name is one component"
    );
    names
}

pub fn application_paths(root: &str, depth: usize) -> Vec<String> {
    assert!(depth <= 2, "the scan depth is small");
    let mut pending: Vec<(String, usize)> = vec![(root.to_owned(), depth)];
    let mut paths: Vec<String> = Vec::new();
    let mut visits = 0;
    while visits < DIRECTORY_VISIT_COUNT_MAX {
        let Some((directory, remaining_depth)) = pending.pop() else {
            break;
        };
        visits += 1;
        for name in directory_names(&directory) {
            let path = format!("{directory}/{name}");
            if name.ends_with(APPLICATION_SUFFIX) {
                paths.push(path);
            } else if remaining_depth > 0 && Path::new(&path).is_dir() {
                pending.push((path, remaining_depth - 1));
            }
        }
    }
    assert!(visits <= DIRECTORY_VISIT_COUNT_MAX, "the scan is bounded");
    assert!(
        paths.iter().all(|path| path.starts_with(root)),
        "paths stay in the directory"
    );
    paths
}

pub fn scan_applications(home_directory: &str) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    for directory in search_directories(home_directory) {
        paths.extend(application_paths(&directory, 1));
    }
    for directory in FLAT_APPLICATION_DIRECTORIES {
        paths.extend(application_paths(directory, 0));
    }
    paths.extend(
        FIXED_APPLICATION_PATHS
            .iter()
            .filter(|path| Path::new(path).exists())
            .map(|path| (*path).to_owned()),
    );
    assert!(
        paths.iter().all(|path| path.starts_with('/')),
        "paths are absolute"
    );
    assert!(
        paths.iter().all(|path| path.ends_with(APPLICATION_SUFFIX)),
        "paths are bundles"
    );
    paths
}

pub fn display_names(paths: &[String]) -> Vec<String> {
    let manager = NSFileManager::defaultManager();
    let names: Vec<String> = paths
        .iter()
        .map(|path| {
            manager
                .displayNameAtPath(&NSString::from_str(path))
                .to_string()
        })
        .collect();
    assert_eq!(names.len(), paths.len(), "one display name for each path");
    assert!(
        names.iter().all(|name| !name.contains('\0')),
        "a display name is a C string"
    );
    names
}

fn bundle_display_name(bundle: &NSBundle) -> String {
    let mut name = String::new();
    for key in ["CFBundleDisplayName", "CFBundleName"] {
        if !name.is_empty() {
            break;
        }
        let value = bundle
            .objectForInfoDictionaryKey(&NSString::from_str(key))
            .and_then(|value| value.downcast::<NSString>().ok());
        if let Some(value) = value {
            name = value.to_string();
        }
    }
    assert!(!name.contains('\0'), "a display name is a C string");
    assert!(name.len() < 4096, "a display name is short");
    name
}

pub fn scan_settings_panes() -> (Vec<String>, Vec<String>) {
    let mut paths: Vec<String> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for name in directory_names(SETTINGS_PANE_DIRECTORY) {
        let path = format!("{SETTINGS_PANE_DIRECTORY}/{name}");
        let information = fs::read_to_string(format!("{path}/Contents/Info.plist"));
        if !name.ends_with(SETTINGS_PANE_SUFFIX)
            || !information.is_ok_and(|text| declares_settings_extension(&text))
        {
            continue;
        }
        let Some(bundle) = NSBundle::bundleWithPath(&NSString::from_str(&path)) else {
            continue;
        };
        names.push(bundle_display_name(&bundle));
        paths.push(path);
    }
    assert_eq!(paths.len(), names.len(), "one name for each pane");
    assert!(
        paths
            .iter()
            .all(|path| path.ends_with(SETTINGS_PANE_SUFFIX)),
        "a pane is an extension bundle"
    );
    (paths, names)
}

pub fn bundle_identifier(path: &str) -> Option<String> {
    assert!(path.starts_with('/'), "a bundle path is absolute");
    let identifier = NSBundle::bundleWithPath(&NSString::from_str(path))?
        .bundleIdentifier()?
        .to_string();
    assert!(!identifier.contains('\0'), "an identifier is a C string");
    Some(identifier)
}

fn system_usage_record(path: &str) -> Option<SystemUsageRecord> {
    assert!(path.starts_with('/'), "a bundle path is absolute");
    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    let item = NSMetadataItem::initWithURL(NSMetadataItem::alloc(), &url)?;
    let date = item
        .valueForAttribute(&NSString::from_str(LAST_USED_DATE_ATTRIBUTE))?
        .downcast::<NSDate>()
        .ok()?;
    let use_count = item
        .valueForAttribute(&NSString::from_str(USE_COUNT_ATTRIBUTE))
        .and_then(|value| value.downcast::<NSNumber>().ok())
        .map(|number| number.unsignedIntValue());
    let seconds = date.timeIntervalSince1970();
    if !seconds.is_finite() || seconds < 1.0 || seconds > f64::from(u32::MAX) {
        return None;
    }
    let record = SystemUsageRecord {
        identifier: path.to_owned(),
        last_used_seconds: format!("{:.0}", seconds.trunc()).parse::<i64>().ok()?,
        use_count,
    };
    assert!(record.last_used_seconds > 0, "a date is after 1970");
    assert_eq!(record.identifier, path, "the record names the bundle");
    Some(record)
}

pub fn system_usage_records(paths: &[String]) -> Vec<SystemUsageRecord> {
    let records: Vec<SystemUsageRecord> = paths
        .iter()
        .filter_map(|path| system_usage_record(path))
        .collect();
    assert!(
        records.len() <= paths.len(),
        "one record at most for each path"
    );
    assert!(
        records.iter().all(|record| record.last_used_seconds > 0),
        "every date is after 1970"
    );
    records
}
