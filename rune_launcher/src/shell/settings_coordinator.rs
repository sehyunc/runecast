use crate::shell::command_hotkey_registration::{
    COMMAND_HOTKEY_FIRST_IDENTIFIER, RegisteredCommandHotkey,
};
use crate::shell::data_directory::{
    DataDirectory, FAVORITES_FILE_NAME, value_or_report, write_standard_error,
};
use crate::shell::event_log::{EventLog, record_event};
use crate::shell::launcher_shell::LauncherShell;
use crate::shell::login_item_registration::apply_login_item;
use crate::shell::system_services::{
    AlertSeverity, CarbonHotkeyReference, LAUNCHER_HOTKEY_IDENTIFIER, present_alert,
    register_carbon_hotkey, unregister_carbon_hotkey,
};
use launcher_core::default_launcher::DefaultLauncherReport;
use launcher_core::launcher_state::LauncherEvent;
use rune::{AppHandle, Tx};
use rune_launcher::model::launch_options::{LaunchOptions, carbon_hotkey};
use rune_launcher::model::launcher_settings::{
    AppearancePreference, LauncherSettings, SETTINGS_FILE_NAME, SettingsReading, read_settings,
};
use rune_launcher::model::setup_policy::hotkey_holder;
use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, UNIX_EPOCH};

pub const SETTINGS_POLL_INTERVAL_MILLISECONDS: u64 = 1_000;
pub const SETTINGS_POLL_COUNT_MAX: usize = 1_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsFileSignature {
    pub modification_nanoseconds: Option<u128>,
    pub byte_count: u64,
}

pub struct RegisteredHotkey {
    pub chord: String,
    reference: CarbonHotkeyReference,
}

pub struct SettingsCoordinator {
    pub options: LaunchOptions,
    pub settings: LauncherSettings,
    pub signature: Option<SettingsFileSignature>,
    pub favorite_titles: Vec<String>,
    pub hotkey: Option<RegisteredHotkey>,
    pub command_hotkeys: Vec<RegisteredCommandHotkey>,
    pub next_command_hotkey_identifier: u32,
    pub hotkey_recording: Rc<Cell<bool>>,
    pub default_launcher_report: Option<DefaultLauncherReport>,
}

impl SettingsCoordinator {
    pub fn new(
        options: LaunchOptions,
        settings: LauncherSettings,
        signature: Option<SettingsFileSignature>,
        favorite_titles: Vec<String>,
    ) -> SettingsCoordinator {
        let coordinator = SettingsCoordinator {
            options,
            settings,
            signature,
            favorite_titles,
            hotkey: None,
            command_hotkeys: Vec::new(),
            next_command_hotkey_identifier: COMMAND_HOTKEY_FIRST_IDENTIFIER,
            hotkey_recording: Rc::new(Cell::new(false)),
            default_launcher_report: None,
        };
        assert!(
            coordinator.hotkey.is_none(),
            "the hotkey registers after the start"
        );
        assert!(
            coordinator
                .favorite_titles
                .iter()
                .all(|title| !title.is_empty()),
            "each favorite has a title"
        );
        coordinator
    }

    pub fn for_rendering() -> SettingsCoordinator {
        let options = LaunchOptions {
            hotkey: None,
            data_directory: None,
            event_log: None,
            toggle_at_launch_count: 0,
            shows_help: false,
        };
        let coordinator =
            SettingsCoordinator::new(options, LauncherSettings::absent(), None, Vec::new());
        assert_eq!(coordinator.appearance(), AppearancePreference::System);
        assert!(
            coordinator.signature.is_none(),
            "a render reads no settings file"
        );
        coordinator
    }

    pub fn appearance(&self) -> AppearancePreference {
        let appearance = self.settings.appearance;
        assert!(!appearance.name().is_empty(), "an appearance has a name");
        assert!(!self.settings.hotkey.is_empty(), "the settings are valid");
        appearance
    }
}

pub fn settings_signature(path: &Path) -> Option<SettingsFileSignature> {
    assert!(path.is_absolute(), "the settings path is absolute");
    let metadata = value_or_report(std::fs::metadata(path), "read the metadata of", path)?;
    let modification_nanoseconds =
        value_or_report(metadata.modified(), "read the modification time of", path)
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|elapsed| elapsed.as_nanos());
    let signature = SettingsFileSignature {
        modification_nanoseconds,
        byte_count: metadata.len(),
    };
    assert_eq!(
        signature.byte_count,
        metadata.len(),
        "the signature keeps the size"
    );
    assert!(signature.byte_count < u64::MAX, "a size is bounded");
    Some(signature)
}

pub fn read_settings_file(
    data_directory: &DataDirectory,
    event_log: &mut Option<EventLog>,
) -> (SettingsReading, Option<SettingsFileSignature>) {
    let path = data_directory.file(SETTINGS_FILE_NAME);
    let signature = settings_signature(&path);
    let bytes = signature.and_then(|_| DataDirectory::read_bytes(&path));
    let reading = read_settings(bytes.as_deref());
    for line in &reading.diagnostics {
        write_standard_error(line);
        record_event(event_log, "settings_error", line);
    }
    record_event(
        event_log,
        "settings_loaded",
        &format!(
            "source={:?} errors={}",
            reading.settings.source,
            reading.diagnostics.len()
        )
        .to_ascii_lowercase(),
    );
    assert!(path.ends_with(SETTINGS_FILE_NAME), "the settings file name");
    assert!(
        bytes.is_some() || reading.diagnostics.is_empty() || signature.is_some(),
        "a missing file has no diagnostic"
    );
    (reading, signature)
}

pub fn watch_settings_file(handle: AppHandle<LauncherShell>) -> bool {
    let interval = Duration::from_millis(SETTINGS_POLL_INTERVAL_MILLISECONDS);
    let spawned = std::thread::Builder::new()
        .name("rune_launcher.settings_watcher".to_owned())
        .spawn(move || {
            for _ in 0..SETTINGS_POLL_COUNT_MAX {
                std::thread::sleep(interval);
                handle.update_if(|shell: &mut LauncherShell, tx: &mut Tx| {
                    let reloaded = shell.reload_settings_if_changed(tx);
                    let refreshed = shell.refresh_setup_if_showing(tx);
                    reloaded || refreshed
                });
            }
        });
    assert!(!interval.is_zero(), "the watcher sleeps between reads");
    assert!(interval.as_secs() < 10, "a change applies within seconds");
    spawned.is_ok()
}

impl LauncherShell {
    pub fn reload_settings_if_changed(&mut self, tx: &mut Tx) -> bool {
        let path = self.data_directory.file(SETTINGS_FILE_NAME);
        if settings_signature(&path) == self.settings.signature {
            return false;
        }
        let (reading, signature) = read_settings_file(&self.data_directory, &mut self.event_log);
        self.settings.signature = signature;
        let previous = std::mem::replace(&mut self.settings.settings, reading.settings);
        self.apply_settings(Some(&previous), tx);
        assert!(path.is_absolute(), "the settings path is absolute");
        assert_eq!(self.settings.signature, signature, "the signature is kept");
        self.finish_update()
    }

    pub fn apply_settings(&mut self, previous: Option<&LauncherSettings>, tx: &mut Tx) {
        let settings = self.settings.settings.clone();
        self.apply_hotkey(&self.settings.options.effective_hotkey(&settings));
        self.apply_command_hotkeys(tx);
        self.apply_favorites(&settings, tx);
        if previous.is_some_and(|previous| previous.appearance != settings.appearance) {
            self.drawn_view_state = None;
        }
        let login_changed = previous.is_none_or(|previous| {
            previous.starts_at_login != settings.starts_at_login
                || previous.source != settings.source
        });
        if login_changed && self.data_directory.custom_location {
            record_event(
                &mut self.event_log,
                "login_item",
                "skipped=custom_data_directory",
            );
        } else if login_changed {
            apply_login_item(&settings, &mut self.event_log);
        }
        assert!(self.state.is_some(), "the state is present");
        assert!(
            self.settings
                .favorite_titles
                .iter()
                .all(|title| !title.is_empty()),
            "each favorite has a title"
        );
    }

    fn apply_favorites(&mut self, settings: &LauncherSettings, tx: &mut Tx) {
        let file_text = DataDirectory::read_text(&self.data_directory.file(FAVORITES_FILE_NAME));
        let titles = settings.favorite_titles(file_text.as_deref());
        let editable = settings.favorites.is_none();
        self.dispatch(LauncherEvent::FavoritesEditableChanged(editable), tx);
        if titles == self.settings.favorite_titles {
            return;
        }
        self.settings.favorite_titles.clone_from(&titles);
        self.dispatch(LauncherEvent::FavoritesUpdated(titles), tx);
        assert!(
            self.settings
                .favorite_titles
                .iter()
                .all(|title| !title.is_empty()),
            "each favorite has a title"
        );
        assert!(self.state.is_some(), "the state is present");
    }

    fn apply_hotkey(&mut self, chord: &str) {
        assert!(!chord.is_empty(), "a hotkey has a chord");
        if self
            .settings
            .hotkey
            .as_ref()
            .is_some_and(|current| current.chord == chord)
        {
            return;
        }
        let previous = self.settings.hotkey.take();
        if let Some(previous) = &previous {
            self.release_hotkey_chord(&previous.chord);
        }
        let previous_chord = previous.map(|previous| {
            if let Err(message) = unregister_carbon_hotkey(&previous.reference) {
                write_standard_error(&format!("cannot release the hotkey: {message}"));
            }
            previous.chord
        });
        self.settings.hotkey = self.register_hotkey_chord(chord);
        if self.settings.hotkey.is_none()
            && let Some(previous_chord) = previous_chord
        {
            let line = format!("hotkey {chord} is not available; keeping {previous_chord}");
            write_standard_error(&line);
            record_event(&mut self.event_log, "settings_error", &line);
            self.settings.hotkey = self.register_hotkey_chord(&previous_chord);
            let holder = hotkey_holder(self.hotkey_owner(chord).as_deref());
            present_alert(
                &format!("The hotkey {chord} is not available"),
                &format!("The launcher keeps the hotkey {previous_chord}. {holder} holds {chord}."),
                AlertSeverity::Warning,
            );
        }
        assert!(
            self.settings
                .hotkey
                .as_ref()
                .is_none_or(|hotkey| !hotkey.chord.is_empty()),
            "a registered hotkey has a chord"
        );
    }

    #[must_use]
    pub fn hotkey_owner(&self, chord: &str) -> Option<String> {
        assert!(!chord.is_empty(), "a hotkey has a chord");
        let shortcut = chord.parse::<rune::Shortcut>().ok()?;
        let owner = self.handle.shortcut_owner(&shortcut);
        assert!(
            owner.as_ref().is_none_or(|name| !name.contains('\n')),
            "an owner name is one line"
        );
        owner
    }

    fn release_hotkey_chord(&mut self, chord: &str) {
        assert!(!chord.is_empty(), "a released hotkey has a chord");
        assert!(self.settings.hotkey.is_none(), "the registration is taken");
        record_event(
            &mut self.event_log,
            "hotkey_released",
            &format!("chord={chord}"),
        );
    }

    fn register_hotkey_chord(&mut self, chord: &str) -> Option<RegisteredHotkey> {
        let carbon_chord =
            carbon_hotkey(chord).expect("a normalized hotkey maps to a Carbon chord");
        let registered = register_carbon_hotkey(carbon_chord, LAUNCHER_HOTKEY_IDENTIFIER);
        let detail = match &registered {
            Ok(_) => format!("chord={chord} status=registered"),
            Err(message) => format!(
                "chord={chord} status={message} owner={}",
                self.hotkey_owner(chord)
                    .unwrap_or_else(|| "unknown".to_owned())
            ),
        };
        record_event(&mut self.event_log, "hotkey_registration", &detail);
        assert!(carbon_chord.key_code < 128, "the key code is a virtual key");
        match registered {
            Ok(reference) => Some(RegisteredHotkey {
                chord: chord.to_owned(),
                reference,
            }),
            Err(message) => {
                write_standard_error(&format!("cannot register the hotkey {chord}: {message}"));
                None
            }
        }
    }
}
