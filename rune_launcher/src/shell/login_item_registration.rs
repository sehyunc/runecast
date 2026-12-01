use crate::shell::data_directory::write_standard_error;
use crate::shell::event_log::{EventLog, record_event};
use launcher_core::setup_checklist::LoginItemState;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, NSObject};
use objc2::{MainThreadMarker, msg_send};
use objc2_foundation::NSError;
use rune_launcher::model::launcher_settings::{LauncherSettings, SettingsSource};
use rune_launcher::model::login_item_policy::{
    LoginItemAction, LoginItemStatus, application_bundle_path, login_item_action,
    manages_login_item,
};
use rune_launcher::model::setup_policy::login_item_state;

pub const APPROVAL_INSTRUCTION: &str =
    "start_at_login: approve the launcher in System Settings > General > Login Items";

#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}

fn main_application_service() -> Option<Retained<NSObject>> {
    assert!(
        MainThreadMarker::new().is_some(),
        "ServiceManagement runs on the main thread"
    );
    let class = AnyClass::get(c"SMAppService")?;
    assert_eq!(class.name(), c"SMAppService", "the class is the service");
    let service: Option<Retained<NSObject>> = unsafe { msg_send![class, mainAppService] };
    assert!(service.is_some() || class.name() == c"SMAppService");
    service
}

fn service_status(service: &NSObject) -> LoginItemStatus {
    let code: isize = unsafe { msg_send![service, status] };
    let status = LoginItemStatus::from_service_code(code);
    assert!(
        code >= 0 || status == LoginItemStatus::NotFound,
        "an unknown code is not found"
    );
    assert!(!status.name().is_empty(), "a status has a name");
    status
}

fn report(message: &str, event_log: &mut Option<EventLog>) {
    assert!(!message.is_empty(), "a report has a message");
    assert!(!message.contains('\n'), "a report is one line");
    write_standard_error(message);
    record_event(event_log, "login_item_error", message);
}

fn perform(action: LoginItemAction, service: &NSObject, event_log: &mut Option<EventLog>) {
    assert!(
        MainThreadMarker::new().is_some(),
        "ServiceManagement changes on the main thread"
    );
    let result: Result<(), Retained<NSError>> = match action {
        LoginItemAction::Nothing => return,
        LoginItemAction::AwaitApproval => {
            report(APPROVAL_INSTRUCTION, event_log);
            return;
        }
        LoginItemAction::Register => unsafe { msg_send![service, registerAndReturnError: _] },
        LoginItemAction::Unregister => unsafe { msg_send![service, unregisterAndReturnError: _] },
    };
    if let Err(error) = result {
        let description = error.localizedDescription().to_string().replace('\n', " ");
        report(
            &format!(
                "start_at_login: cannot {} the login item: {description}",
                action.name()
            ),
            event_log,
        );
        return;
    }
    let status = service_status(service);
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
    let Some(service) = main_application_service() else {
        report("start_at_login: SMAppService is not available", event_log);
        return;
    };
    let status = service_status(&service);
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
    perform(action, &service, event_log);
}

pub fn observed_login_item() -> LoginItemState {
    let bundle_path = std::env::current_exe()
        .ok()
        .and_then(|path| path.to_str().map(application_bundle_path));
    let bundle_managed = bundle_path
        .as_deref()
        .is_some_and(|path| manages_login_item(SettingsSource::File, path));
    let status = if bundle_managed {
        main_application_service().map(|service| service_status(&service))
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
