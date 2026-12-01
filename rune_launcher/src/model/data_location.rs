use std::path::{Path, PathBuf};

pub const PRODUCT_NAME: &str = "Runecast";
pub const EXECUTABLE_NAME: &str = "runecast";
pub const BUNDLE_IDENTIFIER: &str = "dev.runecast.app";
pub const APPLICATION_SUPPORT_DIRECTORY: &str = "Library/Application Support";

#[must_use]
pub fn default_data_directory(home: &Path) -> PathBuf {
    assert!(home.is_absolute(), "the home directory is absolute");
    let directory = home
        .join(APPLICATION_SUPPORT_DIRECTORY)
        .join(BUNDLE_IDENTIFIER);
    assert!(
        directory.starts_with(home),
        "the data directory is in the home"
    );
    directory
}
