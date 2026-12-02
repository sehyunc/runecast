use crate::model::launcher_settings::SettingsSource;

pub const APPLICATION_BUNDLE_SUFFIX: &str = ".app";
pub const BUNDLE_EXECUTABLE_DIRECTORY: &str = "Contents/MacOS";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginItemStatus {
    NotRegistered,
    Enabled,
    RequiresApproval,
    NotFound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginItemAction {
    Nothing,
    Register,
    Unregister,
    AwaitApproval,
}

impl LoginItemStatus {
    #[must_use]
    pub fn from_service_code(code: isize) -> LoginItemStatus {
        let status = match code {
            0 => LoginItemStatus::NotRegistered,
            1 => LoginItemStatus::Enabled,
            2 => LoginItemStatus::RequiresApproval,
            _ => LoginItemStatus::NotFound,
        };
        assert!(
            status != LoginItemStatus::Enabled || code == 1,
            "only 1 is enabled"
        );
        assert!(
            status != LoginItemStatus::RequiresApproval || code == 2,
            "only 2 requires approval"
        );
        status
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        let name = match self {
            LoginItemStatus::NotRegistered => "not_registered",
            LoginItemStatus::Enabled => "enabled",
            LoginItemStatus::RequiresApproval => "requires_approval",
            LoginItemStatus::NotFound => "not_found",
        };
        assert!(!name.is_empty(), "a status has a name");
        assert!(!name.contains(' '), "a status name is one word");
        name
    }
}

impl LoginItemAction {
    #[must_use]
    pub fn name(self) -> &'static str {
        let name = match self {
            LoginItemAction::Nothing => "none",
            LoginItemAction::Register => "register",
            LoginItemAction::Unregister => "unregister",
            LoginItemAction::AwaitApproval => "await_approval",
        };
        assert!(!name.is_empty(), "an action has a name");
        assert!(!name.contains(' '), "an action name is one word");
        name
    }
}

#[must_use]
pub fn application_bundle_path(executable_path: &str) -> String {
    assert!(
        executable_path.starts_with('/'),
        "the executable path is absolute"
    );
    let directory = executable_path
        .rsplit_once('/')
        .map_or(
            "/",
            |(directory, _)| if directory.is_empty() { "/" } else { directory },
        );
    let bundle = directory
        .strip_suffix(BUNDLE_EXECUTABLE_DIRECTORY)
        .and_then(|prefix| prefix.strip_suffix('/'))
        .filter(|prefix| prefix.ends_with(APPLICATION_BUNDLE_SUFFIX))
        .unwrap_or(directory);
    assert!(bundle.starts_with('/'), "a bundle path is absolute");
    assert!(
        executable_path.starts_with(bundle),
        "the bundle holds the executable"
    );
    bundle.to_owned()
}

#[must_use]
pub fn manages_login_item(settings_source: SettingsSource, bundle_path: &str) -> bool {
    assert!(!bundle_path.is_empty(), "the process has a bundle path");
    let manages =
        settings_source == SettingsSource::File && bundle_path.ends_with(APPLICATION_BUNDLE_SUFFIX);
    if manages {
        assert!(
            settings_source == SettingsSource::File,
            "only a settings file manages"
        );
        assert!(
            !bundle_path.is_empty(),
            "only an application bundle registers"
        );
    }
    manages
}

#[must_use]
pub fn login_item_action(requested: bool, status: LoginItemStatus) -> LoginItemAction {
    let action = match (requested, status) {
        (true, LoginItemStatus::NotRegistered | LoginItemStatus::NotFound) => {
            LoginItemAction::Register
        }
        (true, LoginItemStatus::RequiresApproval) => LoginItemAction::AwaitApproval,
        (false, LoginItemStatus::Enabled | LoginItemStatus::RequiresApproval) => {
            LoginItemAction::Unregister
        }
        (true, LoginItemStatus::Enabled)
        | (false, LoginItemStatus::NotRegistered | LoginItemStatus::NotFound) => {
            LoginItemAction::Nothing
        }
    };
    assert!(
        requested || action != LoginItemAction::Register,
        "a disabled setting never registers"
    );
    if requested {
        assert!(
            action != LoginItemAction::Unregister,
            "an enabled setting never unregisters"
        );
    }
    action
}
