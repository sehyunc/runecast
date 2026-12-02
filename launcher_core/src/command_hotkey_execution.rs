use crate::action_panel::{ActionPanel, LauncherAction};
use crate::command_hotkeys::{
    COMMAND_HOTKEY_COUNT_MAX, CommandHotkey, HotkeyRecorder, RecorderMessage, assigned_chord,
    assignments_with, canonical_chord, recording_outcome,
};
use crate::launcher_catalog::{CatalogItemKind, LauncherCommand, is_settings_pane_path};
use crate::launcher_navigation::{HotkeyOutcome, LauncherView, PanelStatus, hotkey_outcome};
use crate::launcher_state::{
    Environment, HideReason, KeyInput, LauncherEffect, LauncherState, RootRow,
};

impl LauncherState {
    #[must_use]
    pub fn launcher_hotkey(&self) -> &str {
        assert!(
            self.launcher_hotkey.is_empty() || canonical_chord(&self.launcher_hotkey).is_some(),
            "the launcher hotkey is a chord"
        );
        assert!(self.launcher_hotkey.len() < 256, "a chord is short");
        &self.launcher_hotkey
    }

    #[must_use]
    pub fn hotkey_subject(&self) -> Option<(String, String)> {
        let row = self.selection?;
        if self.view != LauncherView::Root {
            return None;
        }
        let RootRow::Entry(index) = self.root_rows.get(row)? else {
            return None;
        };
        let item = &self.catalog_items[*index];
        let subject = (item.identifier().to_owned(), item.title.clone());
        assert!(!subject.0.is_empty(), "a subject has an identifier");
        assert!(!subject.1.is_empty(), "a subject has a title");
        Some(subject)
    }

    #[must_use]
    pub fn subject_hotkey(&self) -> Option<String> {
        let (identifier, _) = self.hotkey_subject()?;
        let chord = assigned_chord(&self.command_hotkeys, &identifier).map(str::to_owned);
        assert!(
            chord.as_ref().is_none_or(|text| !text.is_empty()),
            "a chord has text"
        );
        assert!(!identifier.is_empty(), "a subject has an identifier");
        chord
    }

    #[must_use]
    pub fn hotkey_title(&self, identifier: &str) -> String {
        let title = self
            .catalog_items
            .iter()
            .find(|item| item.identifier() == identifier)
            .map_or_else(|| identifier.to_owned(), |item| item.title.clone());
        assert!(!title.is_empty(), "a hotkey subject has a title");
        assert!(!title.contains('\n'), "a title is one line");
        title
    }

    pub(crate) fn with_hotkey_actions(&self, actions: Vec<LauncherAction>) -> Vec<LauncherAction> {
        if self.hotkey_subject().is_none() {
            return actions;
        }
        let assigned = self.subject_hotkey().is_some();
        let position = actions
            .iter()
            .position(|action| *action == LauncherAction::QuitApplication)
            .unwrap_or(actions.len());
        let mut extended = actions;
        let mut added = vec![LauncherAction::SetHotkey];
        if assigned {
            added.push(LauncherAction::RemoveHotkey);
        }
        let added_count = added.len();
        extended.splice(position..position, added);
        assert!(
            extended.contains(&LauncherAction::SetHotkey),
            "a subject offers a hotkey"
        );
        assert!(added_count <= 2, "two hotkey actions at most");
        extended
    }

    pub(crate) fn receive_command_hotkeys(
        &mut self,
        launcher_hotkey: &str,
        assignments: Vec<CommandHotkey>,
    ) {
        self.launcher_hotkey = canonical_chord(launcher_hotkey).unwrap_or_default();
        self.command_hotkeys = assignments
            .into_iter()
            .filter_map(|assignment| {
                let chord = canonical_chord(&assignment.chord)?;
                (!assignment.identifier.is_empty()).then_some(CommandHotkey {
                    identifier: assignment.identifier,
                    chord,
                })
            })
            .take(COMMAND_HOTKEY_COUNT_MAX)
            .collect();
        assert!(
            self.command_hotkeys.len() <= COMMAND_HOTKEY_COUNT_MAX,
            "the hotkeys stay few"
        );
        assert!(
            self.is_consistent(),
            "the hotkeys keep the state consistent"
        );
    }

    pub(crate) fn receive_command_hotkey(
        &mut self,
        identifier: &str,
        panel: PanelStatus,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        if self.hotkey_recorder().is_some() && panel.visible {
            return;
        }
        let kind = self
            .catalog_items
            .iter()
            .find(|item| item.identifier() == identifier)
            .map(|item| item.kind.clone())
            .or_else(|| {
                let path = identifier.to_owned();
                match path {
                    _ if !identifier.starts_with('/') => None,
                    _ if is_settings_pane_path(identifier) => {
                        Some(CatalogItemKind::SettingsPane { path })
                    }
                    _ => Some(CatalogItemKind::Application { path }),
                }
            });
        match kind {
            Some(CatalogItemKind::Command(command)) => {
                self.toggle_command_view(command, panel, environment, effects);
            }
            Some(CatalogItemKind::Application { path }) => {
                self.open_path_from_hotkey(path, false, panel, environment, effects);
            }
            Some(CatalogItemKind::SettingsPane { path }) => {
                self.open_path_from_hotkey(path, true, panel, environment, effects);
            }
            None => {}
        }
        assert!(self.is_consistent(), "a hotkey keeps the state consistent");
        assert!(effects.len() < 16, "a hotkey has few effects");
    }

    fn toggle_command_view(
        &mut self,
        command: LauncherCommand,
        panel: PanelStatus,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        self.synchronize_visibility(panel, environment);
        let outcome = hotkey_outcome(
            panel,
            self.resign_hidden_at_uptime,
            environment.uptime_seconds,
        );
        let showing = self.view == command.view();
        self.resign_hidden_at_uptime = None;
        match outcome {
            HotkeyOutcome::HidePanel if showing => {
                self.hide(HideReason::Hotkey, environment, effects);
            }
            HotkeyOutcome::KeepHidden if showing => {
                effects.push(LauncherEffect::HidePanel(HideReason::Hotkey));
            }
            HotkeyOutcome::HidePanel => {
                self.action_panel = None;
                self.reset_to_root(environment);
                self.enter_command(command, environment);
            }
            HotkeyOutcome::ShowPanel | HotkeyOutcome::KeepHidden => {
                self.show(environment, effects);
                self.reset_to_root(environment);
                self.enter_command(command, environment);
            }
        }
        if self.panel_visible {
            assert!(
                self.view == command.view(),
                "a visible panel shows the command"
            );
            assert!(
                self.query.is_empty(),
                "the command opens with an empty query"
            );
        }
    }

    fn open_path_from_hotkey(
        &mut self,
        path: String,
        pane: bool,
        panel: PanelStatus,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        assert!(path.starts_with('/'), "a hotkey opens an absolute path");
        self.synchronize_visibility(panel, environment);
        let visible_before = self.panel_visible;
        let first_effect = effects.len();
        self.resign_hidden_at_uptime = None;
        self.record_usage(&path, environment, effects);
        effects.push(if pane {
            LauncherEffect::OpenSettingsPane { path }
        } else {
            LauncherEffect::OpenApplication { path }
        });
        assert_eq!(
            self.panel_visible, visible_before,
            "a hotkey that opens a path leaves the panel as it is"
        );
        assert!(
            !effects[first_effect..]
                .iter()
                .any(|effect| matches!(effect, LauncherEffect::HidePanel(_))),
            "the resign of key focus alone hides the panel"
        );
    }

    pub(crate) fn open_hotkey_recorder(&mut self) {
        let Some((identifier, title)) = self.hotkey_subject() else {
            return;
        };
        if !self.panel_visible {
            return;
        }
        let mut panel = ActionPanel::new(None);
        panel.recorder = Some(HotkeyRecorder {
            identifier,
            title,
            message: RecorderMessage::Prompt,
        });
        let count = panel.items(&self.available_actions()).len();
        panel.selection = (count > 0).then_some(0);
        self.action_panel = Some(panel);
        assert!(self.hotkey_recorder().is_some(), "the recorder opens");
        assert!(self.is_consistent(), "the recorder keeps the state valid");
    }

    fn close_hotkey_recorder(&mut self) {
        self.action_panel = None;
        self.query_selected = !self.query.is_empty();
        assert!(self.hotkey_recorder().is_none(), "the recorder closes");
        assert!(self.action_panel.is_none(), "the panel closes");
    }

    fn assign_hotkey(
        &mut self,
        identifier: &str,
        chord: Option<String>,
        effects: &mut Vec<LauncherEffect>,
    ) {
        assert!(!identifier.is_empty(), "an assignment names its subject");
        let unchanged = assigned_chord(&self.command_hotkeys, identifier) == chord.as_deref();
        if unchanged {
            return;
        }
        self.command_hotkeys =
            assignments_with(&self.command_hotkeys, identifier, chord.as_deref());
        effects.push(LauncherEffect::AssignCommandHotkey {
            identifier: identifier.to_owned(),
            chord,
        });
        assert!(
            self.command_hotkeys.len() <= COMMAND_HOTKEY_COUNT_MAX,
            "the hotkeys stay few"
        );
    }

    pub(crate) fn remove_selected_hotkey(&mut self, effects: &mut Vec<LauncherEffect>) {
        let identifier = self
            .hotkey_recorder()
            .map(|recorder| recorder.identifier.clone())
            .or_else(|| self.hotkey_subject().map(|(identifier, _)| identifier));
        if let Some(identifier) = identifier {
            self.assign_hotkey(&identifier, None, effects);
            assert!(
                assigned_chord(&self.command_hotkeys, &identifier).is_none(),
                "the hotkey is removed"
            );
        }
        self.close_hotkey_recorder();
        assert!(effects.len() <= 1, "a removal has one effect at most");
    }

    pub(crate) fn receive_recorder_key(
        &mut self,
        key: KeyInput,
        effects: &mut Vec<LauncherEffect>,
    ) {
        let recorder = self
            .hotkey_recorder()
            .cloned()
            .expect("the recorder receives the key");
        let chord_text = match key {
            KeyInput::Escape => return self.close_hotkey_recorder(),
            KeyInput::Delete => return self.remove_selected_hotkey(effects),
            KeyInput::RecordedChord(text) => text,
            _ => String::new(),
        };
        let outcome = recording_outcome(
            &chord_text,
            &recorder.identifier,
            &self.launcher_hotkey,
            &self.command_hotkeys,
        );
        match outcome {
            Ok(chord) => {
                self.assign_hotkey(&recorder.identifier, Some(chord), effects);
                self.close_hotkey_recorder();
            }
            Err(message) => self.reject_recorded_chord(message),
        }
        assert!(
            effects.len() <= 1,
            "a recorded chord has one effect at most"
        );
        assert!(self.is_consistent(), "the recorder keeps the state valid");
    }

    fn reject_recorded_chord(&mut self, message: RecorderMessage) {
        let message = match message {
            RecorderMessage::AssignedElsewhere { chord, title } => {
                RecorderMessage::AssignedElsewhere {
                    chord,
                    title: self.hotkey_title(&title),
                }
            }
            other => other,
        };
        let recorder = self
            .action_panel
            .as_mut()
            .and_then(|panel| panel.recorder.as_mut())
            .expect("the recorder is open");
        recorder.message = message;
        assert!(
            recorder.message != RecorderMessage::Prompt,
            "a rejection explains itself"
        );
        assert!(self.hotkey_recorder().is_some(), "the recorder stays open");
    }
}
