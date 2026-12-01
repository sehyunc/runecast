use crate::shell::application_scanner::bundle_identifier;
use crate::shell::data_directory::write_standard_error;
use crate::shell::event_log::record_event;
use crate::shell::launcher_shell::{LauncherShell, drawn_content};
use crate::shell::system_services::{
    AlertSeverity, CarbonHotkeyReference, LAUNCHER_HOTKEY_IDENTIFIER, frontmost_application_name,
    present_alert, register_carbon_hotkey, unregister_carbon_hotkey,
};
use launcher_core::command_hotkeys::{COMMAND_HOTKEY_COUNT_MAX, CommandHotkey, canonical_chord};
use launcher_core::launcher_navigation::LauncherView;
use launcher_core::launcher_state::{KeyInput, LauncherEvent};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::NSString;
use rune::{Key, KeyEvent, Tx};
use rune_launcher::model::launch_options::carbon_hotkey;
use rune_launcher::model::launcher_settings::{
    COMMAND_IDENTIFIER_PREFIX, CommandHotkeySetting, settings_with_command_hotkey,
};

pub const COMMAND_HOTKEY_FIRST_IDENTIFIER: u32 = LAUNCHER_HOTKEY_IDENTIFIER + 1;
pub const COMMAND_HOTKEY_IDENTIFIER_MAX: u32 = 1_000_000;
pub const APPLICATION_BUNDLE_SUFFIX: &str = ".app";

pub struct RegisteredCommandHotkey {
    pub identifier: String,
    pub chord: String,
    pub carbon_identifier: u32,
    reference: CarbonHotkeyReference,
}

pub fn application_path_for_bundle_identifier(bundle: &str) -> Option<String> {
    assert!(!bundle.is_empty(), "a bundle identifier has text");
    let url = NSWorkspace::sharedWorkspace()
        .URLForApplicationWithBundleIdentifier(&NSString::from_str(bundle))?;
    let path = url.path()?.to_string();
    assert!(!path.contains('\0'), "a path is a C string");
    path.starts_with('/').then_some(path)
}

pub fn catalog_identifier_of_target(target: &str) -> Option<String> {
    assert!(!target.is_empty(), "a target has text");
    let identifier = if target.starts_with(COMMAND_IDENTIFIER_PREFIX) || target.starts_with('/') {
        Some(target.to_owned())
    } else {
        application_path_for_bundle_identifier(target)
    };
    assert!(
        identifier.as_ref().is_none_or(
            |found| found.starts_with('/') || found.starts_with(COMMAND_IDENTIFIER_PREFIX)
        ),
        "an identifier is a command or a path"
    );
    identifier
}

pub fn target_of_catalog_identifier(identifier: &str) -> String {
    assert!(!identifier.is_empty(), "an identifier has text");
    let bundle = identifier
        .strip_suffix('/')
        .unwrap_or(identifier)
        .ends_with(APPLICATION_BUNDLE_SUFFIX)
        .then(|| bundle_identifier(identifier))
        .flatten()
        .filter(|bundle| bundle.contains('.') && !bundle.contains(' '));
    let target = bundle.unwrap_or_else(|| identifier.to_owned());
    assert!(!target.is_empty(), "a target has text");
    target
}

pub const UNSUPPORTED_KEY_NAME: &str = "unsupported";

fn recorded_key_name(event: &KeyEvent, key_base: Option<char>) -> String {
    let character = |typed: Option<char>| {
        key_base
            .or(typed)
            .map(|found| found.to_ascii_lowercase())
            .filter(char::is_ascii_alphanumeric)
            .map_or_else(|| UNSUPPORTED_KEY_NAME.to_owned(), String::from)
    };
    let name = match &event.key {
        Key::Function(number) => format!("f{number}"),
        Key::Text(text) if text == " " => "space".to_owned(),
        Key::Command(' ') => "space".to_owned(),
        Key::Text(text) => character(text.chars().next()),
        Key::Command(typed) => character(Some(*typed)),
        _ => UNSUPPORTED_KEY_NAME.to_owned(),
    };
    assert!(!name.is_empty(), "a key has a name");
    assert!(name.is_ascii(), "a key name is ASCII");
    name
}

pub fn recorder_input(event: &KeyEvent, key_base: Option<char>) -> Option<KeyInput> {
    let plain = !event.mods.cmd && !event.mods.ctrl && !event.mods.alt && !event.mods.shift;
    let input = match &event.key {
        Key::Modifier { .. } => None,
        Key::Escape => Some(KeyInput::Escape),
        Key::Backspace | Key::Delete if plain => Some(KeyInput::Delete),
        _ => {
            let modifiers = [
                (event.mods.ctrl, "ctrl"),
                (event.mods.alt, "alt"),
                (event.mods.shift, "shift"),
                (event.mods.cmd, "cmd"),
            ];
            let mut parts: Vec<String> = modifiers
                .iter()
                .filter(|(held, _)| *held)
                .map(|(_, name)| (*name).to_owned())
                .collect();
            parts.push(recorded_key_name(event, key_base));
            Some(KeyInput::RecordedChord(parts.join("+")))
        }
    };
    assert!(
        !matches!(input, Some(KeyInput::QueryText(_))),
        "a recorded key is not text"
    );
    assert!(
        !matches!(&input, Some(KeyInput::RecordedChord(chord)) if chord.is_empty()),
        "a recorded chord has text"
    );
    input
}

impl LauncherShell {
    pub fn handle_recorder_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        assert!(
            self.state().hotkey_recorder().is_some(),
            "the recorder receives the key"
        );
        if let Some(input) = recorder_input(event, tx.key_base()) {
            self.dispatch(LauncherEvent::Key(input), tx);
            self.finish_callback();
        }
        assert!(self.state.is_some(), "the state is present");
        assert!(!self.content_changed(), "the frame shows the projection");
        true
    }

    fn launcher_chord(&self) -> String {
        let chord = self
            .settings
            .options
            .effective_hotkey(&self.settings.settings);
        let canonical = canonical_chord(&chord).unwrap_or(chord);
        assert!(!canonical.is_empty(), "the launcher has a chord");
        assert!(canonical.len() < 256, "a chord is short");
        canonical
    }

    fn resolved_command_hotkeys(&mut self) -> Vec<CommandHotkey> {
        let launcher_chord = self.launcher_chord();
        let mut resolved: Vec<CommandHotkey> = Vec::new();
        for setting in self.settings.settings.command_hotkeys.clone() {
            let problem = match catalog_identifier_of_target(&setting.target) {
                None => Some(format!(
                    "command_hotkeys: no application has the bundle identifier \"{}\"",
                    setting.target
                )),
                Some(_) if setting.chord == launcher_chord => Some(format!(
                    "command_hotkeys: \"{}\" uses {}, the launcher hotkey; it is ignored",
                    setting.target, setting.chord
                )),
                Some(identifier) => {
                    resolved.retain(|entry| entry.identifier != identifier);
                    resolved.push(CommandHotkey {
                        identifier,
                        chord: setting.chord,
                    });
                    None
                }
            };
            if let Some(problem) = problem {
                let line = format!("settings.json: {problem}");
                write_standard_error(&line);
                record_event(&mut self.event_log, "settings_error", &line);
            }
        }
        resolved.truncate(COMMAND_HOTKEY_COUNT_MAX);
        assert!(
            resolved.len() <= COMMAND_HOTKEY_COUNT_MAX,
            "the hotkeys stay few"
        );
        assert!(
            resolved.iter().all(|entry| entry.chord != launcher_chord),
            "no command takes the launcher chord"
        );
        resolved
    }

    pub fn apply_command_hotkeys(&mut self, tx: &mut Tx) {
        let wanted = self.resolved_command_hotkeys();
        let registered = std::mem::take(&mut self.settings.command_hotkeys);
        for hotkey in registered {
            let kept = wanted
                .iter()
                .any(|entry| entry.identifier == hotkey.identifier && entry.chord == hotkey.chord);
            if kept {
                self.settings.command_hotkeys.push(hotkey);
                continue;
            }
            if let Err(message) = unregister_carbon_hotkey(&hotkey.reference) {
                write_standard_error(&format!("cannot release the hotkey: {message}"));
            }
            record_event(
                &mut self.event_log,
                "hotkey_released",
                &format!("chord={} target={}", hotkey.chord, hotkey.identifier),
            );
        }
        for entry in &wanted {
            let present =
                self.settings.command_hotkeys.iter().any(|hotkey| {
                    hotkey.identifier == entry.identifier && hotkey.chord == entry.chord
                });
            if !present && let Some(hotkey) = self.register_command_hotkey(entry) {
                self.settings.command_hotkeys.push(hotkey);
            }
        }
        let launcher_hotkey = self.launcher_chord();
        self.dispatch(
            LauncherEvent::CommandHotkeysUpdated {
                launcher_hotkey,
                assignments: wanted,
            },
            tx,
        );
        assert!(
            self.settings.command_hotkeys.len() <= COMMAND_HOTKEY_COUNT_MAX,
            "the registrations stay few"
        );
        assert!(self.state.is_some(), "the state is present");
    }

    fn register_command_hotkey(
        &mut self,
        entry: &CommandHotkey,
    ) -> Option<RegisteredCommandHotkey> {
        let carbon_chord = carbon_hotkey(&entry.chord)?;
        let carbon_identifier = self.settings.next_command_hotkey_identifier;
        assert!(
            carbon_identifier < COMMAND_HOTKEY_IDENTIFIER_MAX,
            "the registrations are bounded"
        );
        self.settings.next_command_hotkey_identifier += 1;
        let registered = register_carbon_hotkey(carbon_chord, carbon_identifier);
        let detail = match &registered {
            Ok(_) => format!(
                "chord={} status=registered target={}",
                entry.chord, entry.identifier
            ),
            Err(message) => format!(
                "chord={} status={message} target={}",
                entry.chord, entry.identifier
            ),
        };
        record_event(&mut self.event_log, "hotkey_registration", &detail);
        assert!(
            carbon_identifier >= COMMAND_HOTKEY_FIRST_IDENTIFIER,
            "a command id follows the launcher id"
        );
        match registered {
            Ok(reference) => Some(RegisteredCommandHotkey {
                identifier: entry.identifier.clone(),
                chord: entry.chord.clone(),
                carbon_identifier,
                reference,
            }),
            Err(message) => {
                let line = format!("cannot register the hotkey {}: {message}", entry.chord);
                write_standard_error(&line);
                record_event(&mut self.event_log, "settings_error", &line);
                None
            }
        }
    }

    fn record_pressed_chord(&mut self, chord: String, tx: &mut Tx) -> bool {
        assert!(!chord.is_empty(), "a pressed chord has text");
        assert!(
            self.state().hotkey_recorder().is_some(),
            "a chord is recorded only while recording"
        );
        self.dispatch(LauncherEvent::Key(KeyInput::RecordedChord(chord)), tx);
        self.finish_update()
    }

    pub fn record_launcher_chord_if_recording(&mut self, tx: &mut Tx) -> Option<bool> {
        if self.state().hotkey_recorder().is_none() || !self.state().panel_visible() {
            return None;
        }
        let chord = self.launcher_chord();
        assert!(!chord.is_empty(), "the launcher has a chord");
        Some(self.record_pressed_chord(chord, tx))
    }

    pub fn receive_command_hotkey(&mut self, carbon_identifier: u32, tx: &mut Tx) -> bool {
        let Some((identifier, chord)) = self
            .settings
            .command_hotkeys
            .iter()
            .find(|hotkey| hotkey.carbon_identifier == carbon_identifier)
            .map(|hotkey| (hotkey.identifier.clone(), hotkey.chord.clone()))
        else {
            return false;
        };
        let status = self.panel_status();
        record_event(
            &mut self.event_log,
            "command_hotkey_pressed",
            &format!("target={identifier} visible_before={}", status.visible),
        );
        if self.state().hotkey_recorder().is_some() && status.visible {
            return self.record_pressed_chord(chord, tx);
        }
        if !status.visible {
            let name = frontmost_application_name();
            self.dispatch(LauncherEvent::FrontmostApplicationChanged(name), tx);
            self.refresh_running_applications(tx);
        }
        let view_before = self.view_state.view;
        self.dispatch(
            LauncherEvent::CommandHotkey {
                identifier,
                panel: status,
            },
            tx,
        );
        if self.view_state.view == LauncherView::Setup && view_before != LauncherView::Setup {
            self.refresh_setup(tx);
        }
        let draws = self.state().panel_visible()
            && (self.drawn_view_state.is_none() || self.content_changed());
        if draws {
            self.drawn_view_state = Some(drawn_content(&self.view_state));
        }
        assert!(
            !draws || self.state().panel_visible(),
            "only a visible panel draws"
        );
        assert!(
            carbon_identifier >= COMMAND_HOTKEY_FIRST_IDENTIFIER,
            "a command id follows the launcher id"
        );
        draws
    }

    pub fn assign_command_hotkey(&mut self, identifier: &str, chord: Option<&str>, tx: &mut Tx) {
        assert!(!identifier.is_empty(), "an assignment names its subject");
        let current = self.current_persisted_settings();
        let mut targets: Vec<String> = current
            .command_hotkeys
            .iter()
            .filter(|entry| {
                catalog_identifier_of_target(&entry.target).as_deref() == Some(identifier)
            })
            .map(|entry| entry.target.clone())
            .collect();
        let target = target_of_catalog_identifier(identifier);
        targets.push(target.clone());
        let assignment = chord.map(|chord| CommandHotkeySetting {
            target,
            chord: chord.to_owned(),
        });
        let updated = settings_with_command_hotkey(&current, &targets, assignment);
        record_event(
            &mut self.event_log,
            "command_hotkey_assigned",
            &format!("target={identifier} chord={}", chord.unwrap_or("none")),
        );
        if self.write_settings_file(&updated) {
            self.reload_settings_if_changed(tx);
        }
        let missing = chord.is_some_and(|chord| {
            !self
                .settings
                .command_hotkeys
                .iter()
                .any(|hotkey| hotkey.identifier == identifier && hotkey.chord == chord)
        });
        if missing && let Some(chord) = chord {
            present_alert(
                &format!("The hotkey {chord} is not available"),
                "Another application holds this shortcut. Choose another one with Set Hotkey.",
                AlertSeverity::Warning,
            );
        }
        assert!(self.state.is_some(), "the state is present");
        assert!(!targets.is_empty(), "the assignment names a target");
    }
}
