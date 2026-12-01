use crate::shell::application_services::{application_is_running, open_url, reveal_in_finder};
use crate::shell::data_directory::{DataDirectory, write_standard_error};
use crate::shell::diagnostics_collection::application_version_text;
use crate::shell::event_log::record_event;
use crate::shell::launcher_shell::LauncherShell;
use crate::shell::login_item_registration::observed_login_item;
use crate::shell::system_services::{AlertSeverity, accessibility_trusted, present_alert};
use launcher_core::launcher_catalog::LauncherCommand;
use launcher_core::launcher_navigation::LauncherView;
use launcher_core::launcher_state::LauncherEvent;
use launcher_core::setup_checklist::{
    DataDirectoryLocation, HotkeyObservation, SPOTLIGHT_CHORD, SetupAction, SetupObservation,
    presents_setup_at_first_hotkey, spotlight_holds_chord,
};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, NSObject};
use objc2_foundation::NSString;
use rune::Tx;
use rune_launcher::model::launcher_settings::{
    LauncherSettings, SETTINGS_FILE_NAME, settings_file_text,
};
use rune_launcher::model::setup_policy::{
    ACCESSIBILITY_SETTINGS_URL, KEYBOARD_SHORTCUTS_SETTINGS_URL, LOGIN_ITEMS_SETTINGS_URL,
    RAYCAST_BUNDLE_IDENTIFIER, SETUP_PRESENTATION_FILE_NAME, SPOTLIGHT_SYMBOLIC_HOTKEY_IDENTIFIER,
    SYMBOLIC_HOTKEY_DOMAIN, SYMBOLIC_HOTKEY_ENABLED_KEY, SYMBOLIC_HOTKEYS_KEY,
    hotkey_conflict_message, persisted_settings,
};

fn member_object(dictionary: &NSObject, key: &str) -> Option<Retained<NSObject>> {
    assert!(!key.is_empty(), "a key has text");
    let name = NSString::from_str(key);
    let value: Option<Retained<NSObject>> = unsafe { msg_send![dictionary, objectForKey: &*name] };
    assert!(name.length() > 0, "the key is a string");
    value
}

pub fn spotlight_shortcut_enabled() -> Option<bool> {
    let defaults_class = AnyClass::get(c"NSUserDefaults")?;
    let defaults: Option<Retained<NSObject>> =
        unsafe { msg_send![defaults_class, standardUserDefaults] };
    let domain_name = NSString::from_str(SYMBOLIC_HOTKEY_DOMAIN);
    let domain: Option<Retained<NSObject>> =
        unsafe { msg_send![&*defaults?, persistentDomainForName: &*domain_name] };
    let domain = domain?;
    let hotkeys = member_object(&domain, SYMBOLIC_HOTKEYS_KEY)?;
    let entry = member_object(&hotkeys, SPOTLIGHT_SYMBOLIC_HOTKEY_IDENTIFIER)?;
    let enabled = member_object(&entry, SYMBOLIC_HOTKEY_ENABLED_KEY)?;
    let value: bool = unsafe { msg_send![&*enabled, boolValue] };
    assert!(domain_name.length() > 0, "the domain has a name");
    assert!(
        defaults_class.name() == c"NSUserDefaults",
        "the class reads defaults"
    );
    Some(value)
}

pub fn setup_presentation_recorded(data_directory: &DataDirectory) -> bool {
    let path = data_directory.file(SETUP_PRESENTATION_FILE_NAME);
    let recorded = path.exists();
    assert!(path.is_absolute(), "the record path is absolute");
    assert!(
        path.starts_with(&data_directory.root),
        "the record is in the data directory"
    );
    recorded
}

pub fn setup_presentation_pending(data_directory: &DataDirectory) -> bool {
    let pending = presents_setup_at_first_hotkey(
        accessibility_trusted(false),
        setup_presentation_recorded(data_directory),
        !data_directory.custom_location,
    );
    assert!(
        !pending || !data_directory.custom_location,
        "a custom data directory shows no setup at launch"
    );
    assert!(
        data_directory.root.is_absolute(),
        "the data directory is absolute"
    );
    pending
}

impl LauncherShell {
    pub fn observe_setup(&self) -> SetupObservation {
        let settings = &self.settings.settings;
        let chord = self.settings.hotkey.as_ref().map_or_else(
            || self.settings.options.effective_hotkey(settings),
            |hotkey| hotkey.chord.clone(),
        );
        let spotlight_entry = if chord == SPOTLIGHT_CHORD {
            spotlight_shortcut_enabled()
        } else {
            Some(false)
        };
        let settings_path = self.data_directory.file(SETTINGS_FILE_NAME);
        let observation = SetupObservation {
            accessibility_trusted: accessibility_trusted(false),
            start_at_login_requested: settings.starts_at_login,
            login_item: observed_login_item(),
            hotkey: HotkeyObservation {
                registered: self.settings.hotkey.is_some(),
                spotlight_holds_chord: spotlight_holds_chord(&chord, spotlight_entry),
                raycast_running: application_is_running(RAYCAST_BUNDLE_IDENTIFIER),
                chord,
            },
            settings_path: settings_path.display().to_string(),
            settings_file_present: settings_path.is_file(),
            data_directory: self.data_directory.root.display().to_string(),
            data_directory_location: if self.data_directory.custom_location {
                DataDirectoryLocation::Custom
            } else {
                DataDirectoryLocation::Default
            },
            application_version: application_version_text(),
            default_launcher: self.observe_default_launcher(),
        };
        assert!(!observation.hotkey.chord.is_empty(), "a hotkey has a chord");
        assert!(
            observation.settings_path.starts_with('/'),
            "the settings path is absolute"
        );
        observation
    }

    pub fn refresh_setup(&mut self, tx: &mut Tx) {
        let observation = self.observe_setup();
        self.dispatch(LauncherEvent::SetupObserved(observation), tx);
        assert!(
            self.state().setup_observation().is_some(),
            "the core holds the observation"
        );
        assert!(self.state.is_some(), "the state is present");
    }

    pub fn refresh_setup_if_showing(&mut self, tx: &mut Tx) -> bool {
        if !self.state().panel_visible() || self.view_state.view != LauncherView::Setup {
            return false;
        }
        self.refresh_setup(tx);
        let draws = self.finish_update();
        assert!(
            self.view_state.view == LauncherView::Setup,
            "the checklist stays open"
        );
        assert!(
            !draws || self.state().panel_visible(),
            "only a visible panel draws"
        );
        draws
    }

    pub fn present_setup_at_first_hotkey(&mut self, tx: &mut Tx) {
        if !self.setup_presentation_pending || !self.state().panel_visible() {
            return;
        }
        self.setup_presentation_pending = false;
        let record = self.data_directory.file(SETUP_PRESENTATION_FILE_NAME);
        if let Err(error) = std::fs::write(&record, "presented\n") {
            write_standard_error(&format!("cannot write {}: {error}", record.display()));
        }
        record_event(
            &mut self.event_log,
            "setup_presented",
            "reason=accessibility_missing",
        );
        self.refresh_setup(tx);
        self.dispatch(LauncherEvent::OpenCommand(LauncherCommand::SetUp), tx);
        assert!(
            !self.setup_presentation_pending,
            "the setup view shows once"
        );
        assert!(record.is_absolute(), "the record path is absolute");
    }

    pub fn write_settings_file(&mut self, settings: &LauncherSettings) -> bool {
        let path = self.data_directory.file(SETTINGS_FILE_NAME);
        let written = match std::fs::write(&path, settings_file_text(settings)) {
            Ok(()) => true,
            Err(error) => {
                write_standard_error(&format!("cannot write {}: {error}", path.display()));
                false
            }
        };
        record_event(
            &mut self.event_log,
            "settings_written",
            &format!("path={} written={written}", path.display()),
        );
        assert!(path.is_absolute(), "the settings path is absolute");
        assert!(!written || path.is_file(), "a written file exists");
        written
    }

    pub fn current_persisted_settings(&self) -> LauncherSettings {
        let settings = &self.settings.settings;
        let effective = self.settings.options.effective_hotkey(settings);
        let persisted = persisted_settings(settings, &effective);
        assert!(!persisted.hotkey.is_empty(), "a hotkey has a chord");
        assert_eq!(
            persisted.appearance, settings.appearance,
            "the appearance is kept"
        );
        persisted
    }

    fn change_start_at_login(&mut self, enabled: bool, tx: &mut Tx) {
        let settings = LauncherSettings {
            starts_at_login: enabled,
            ..self.current_persisted_settings()
        };
        if self.write_settings_file(&settings) {
            self.reload_settings_if_changed(tx);
        }
        assert_eq!(settings.starts_at_login, enabled, "the request is written");
        assert!(self.state.is_some(), "the state is present");
    }

    fn reveal_settings_file(&mut self, tx: &mut Tx) -> bool {
        let path = self.data_directory.file(SETTINGS_FILE_NAME);
        if !path.is_file() {
            let settings = self.current_persisted_settings();
            if self.write_settings_file(&settings) {
                self.reload_settings_if_changed(tx);
            }
        }
        let revealed = path.is_file() && reveal_in_finder(&path.display().to_string());
        assert!(path.is_absolute(), "the settings path is absolute");
        assert!(!revealed || path.is_file(), "only a file is revealed");
        revealed
    }

    fn explain_hotkey_conflict(&mut self) -> bool {
        let chord = self.observe_setup().hotkey.chord;
        let (message, detail) = hotkey_conflict_message(&chord);
        let presented = present_alert(&message, &detail, AlertSeverity::Warning);
        assert!(!chord.is_empty(), "a hotkey has a chord");
        assert!(!message.is_empty(), "an alert has a message");
        presented
    }

    pub fn perform_setup_action(&mut self, action: SetupAction, tx: &mut Tx) {
        let completed = match action {
            SetupAction::RequestAccessibility => {
                let trusted = accessibility_trusted(true);
                trusted | open_url(ACCESSIBILITY_SETTINGS_URL)
            }
            SetupAction::EnableStartAtLogin => {
                self.change_start_at_login(true, tx);
                true
            }
            SetupAction::DisableStartAtLogin => {
                self.change_start_at_login(false, tx);
                true
            }
            SetupAction::OpenLoginItemsSettings => open_url(LOGIN_ITEMS_SETTINGS_URL),
            SetupAction::OpenKeyboardShortcutsSettings => open_url(KEYBOARD_SHORTCUTS_SETTINGS_URL),
            SetupAction::ExplainHotkeyConflict => self.explain_hotkey_conflict(),
            SetupAction::RevealSettingsFile => self.reveal_settings_file(tx),
            SetupAction::RevealDataDirectory => {
                reveal_in_finder(&self.data_directory.root.display().to_string())
            }
            SetupAction::CopyDiagnostics => self.copy_diagnostics(),
            SetupAction::MakeDefaultLauncher => self.make_default_launcher(tx),
            SetupAction::RestoreRaycast => self.restore_previous_launcher(tx),
        };
        record_event(
            &mut self.event_log,
            "setup_action",
            &format!("action={} completed={completed}", action.name()),
        );
        self.refresh_setup(tx);
        assert!(self.state.is_some(), "the state is present");
        assert!(!action.name().is_empty(), "an action has a name");
    }
}
