use crate::shell::data_directory::{value_or_report, write_standard_error};
use crate::shell::event_log::{EventLog, record_event};
use launcher_core::setup_checklist::LoginItemState;
use rune::login_item::{self as system_login_item, LoginItemError};
use rune_launcher::model::launcher_settings::{LauncherSettings, SettingsSource};
use rune_launcher::model::login_item_policy::{
    LoginItemAction, LoginItemStatus, application_bundle_path, login_item_action,
    manages_login_item,
};
use rune_launcher::model::setup_policy::login_item_state;

pub const APPROVAL_INSTRUCTION: &str =
    "start_at_login: approve the launcher in System Settings > General > Login Items";

fn observed_status() -> Option<LoginItemStatus> {
    let status = match system_login_item::status() {
        rune::LoginItemStatus::Enabled => Some(LoginItemStatus::Enabled),
        rune::LoginItemStatus::Disabled => Some(LoginItemStatus::NotRegistered),
        rune::LoginItemStatus::RequiresApproval => Some(LoginItemStatus::RequiresApproval),
        rune::LoginItemStatus::NotFound => Some(LoginItemStatus::NotFound),
        rune::LoginItemStatus::Unsupported => None,
    };
    assert!(
        status.is_none_or(|known| !known.name().is_empty()),
        "a status has a name"
    );
    assert!(
        status != Some(LoginItemStatus::Enabled) || system_login_item::status().is_enabled(),
        "an enabled status comes from the service"
    );
    status
}

fn error_description(error: &LoginItemError) -> String {
    let description = match error {
        LoginItemError::Invalid(why)
        | LoginItemError::Unsupported(why)
        | LoginItemError::Denied(why)
        | LoginItemError::Failed(why) => why.replace('\n', " "),
    };
    assert!(!description.contains('\n'), "a description is one line");
    assert!(
        description.len() < usize::MAX,
        "a description has a bounded length"
    );
    description
}

fn report(message: &str, event_log: &mut Option<EventLog>) {
    assert!(!message.is_empty(), "a report has a message");
    assert!(!message.contains('\n'), "a report is one line");
    write_standard_error(message);
    record_event(event_log, "login_item_error", message);
}

fn perform(action: LoginItemAction, event_log: &mut Option<EventLog>) {
    assert!(!action.name().is_empty(), "an action has a name");
    let result = match action {
        LoginItemAction::Nothing => return,
        LoginItemAction::AwaitApproval => {
            report(APPROVAL_INSTRUCTION, event_log);
            return;
        }
        LoginItemAction::Register => system_login_item::enable(),
        LoginItemAction::Unregister => system_login_item::disable(),
    };
    if let Err(error) = result {
        report(
            &format!(
                "start_at_login: cannot {} the login item: {}",
                action.name(),
                error_description(&error)
            ),
            event_log,
        );
        return;
    }
    let status = observed_status().unwrap_or(LoginItemStatus::NotFound);
    record_event(
        event_log,
        "login_item_changed",
        &format!("action={} status={}", action.name(), status.name()),
    );
    if status == LoginItemStatus::RequiresApproval {
        report(APPROVAL_INSTRUCTION, event_log);
    }
    assert!(
        matches!(
            action,
            LoginItemAction::Register | LoginItemAction::Unregister
        ),
        "only a change reaches the log"
    );
}

pub fn apply_login_item(settings: &LauncherSettings, event_log: &mut Option<EventLog>) {
    let executable = match std::env::current_exe() {
        Ok(path) => path.display().to_string(),
        Err(error) => {
            report(
                &format!("start_at_login: no executable path: {error}"),
                event_log,
            );
            return;
        }
    };
    let bundle_path = application_bundle_path(&executable);
    assert!(bundle_path.starts_with('/'), "the bundle path is absolute");
    if !manages_login_item(settings.source, &bundle_path) {
        return;
    }
    assert_eq!(
        settings.source,
        SettingsSource::File,
        "only a settings file manages the item"
    );
    let Some(status) = observed_status() else {
        report("start_at_login: SMAppService is not available", event_log);
        return;
    };
    let action = login_item_action(settings.starts_at_login, status);
    record_event(
        event_log,
        "login_item",
        &format!(
            "requested={} status={} action={} bundle={bundle_path}",
            settings.starts_at_login,
            status.name(),
            action.name()
        ),
    );
    perform(action, event_log);
}

pub fn observed_login_item() -> LoginItemState {
    let bundle_path = value_or_report(
        std::env::current_exe(),
        "locate the executable",
        std::path::Path::new("/"),
    )
    .and_then(|path| path.to_str().map(application_bundle_path));
    let bundle_managed = bundle_path
        .as_deref()
        .is_some_and(|path| manages_login_item(SettingsSource::File, path));
    let status = if bundle_managed {
        observed_status()
    } else {
        None
    };
    let state = login_item_state(bundle_managed, status);
    assert!(
        bundle_managed || state == LoginItemState::Unavailable,
        "only a bundle has a login item"
    );
    assert!(
        bundle_path
            .as_deref()
            .is_none_or(|path| path.starts_with('/')),
        "a bundle path is absolute"
    );
    state
}
