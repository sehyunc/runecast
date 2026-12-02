use crate::action_panel::{
    ActionPanel, ActionPanelItem, ActionShortcut, ActionSubject, LauncherAction,
    bounded_action_query, subject_actions,
};
use crate::calculation_presentation::calculation_presentation;
use crate::clipboard::History;
use crate::emoji::emoji_usage_identifier;
use crate::launcher_catalog::{
    CatalogItemKind, FAVORITE_COUNT_MAX, favorite_indices, favorites_file_text,
};
use crate::launcher_navigation::{LauncherView, moved_selection};
use crate::launcher_reducer::wall_seconds;
use crate::launcher_state::{
    Environment, HideReason, KeyInput, LauncherEffect, LauncherState, PasteboardContent, RootRow,
};
use crate::setup_checklist::SetupAction;
use crate::view_state::paste_title;

pub const RUNNING_APPLICATION_COUNT_MAX: usize = 4096;

impl LauncherState {
    fn selected_application_path(&self) -> Option<(usize, String)> {
        let row = self.selection?;
        if self.view != LauncherView::Root {
            return None;
        }
        let RootRow::Entry(index) = self.root_rows.get(row)? else {
            return None;
        };
        let CatalogItemKind::Application { path } = &self.catalog_items[*index].kind else {
            return None;
        };
        assert!(path.starts_with('/'), "an application has an absolute path");
        assert!(*index < self.catalog_items.len(), "the item exists");
        Some((*index, path.clone()))
    }

    fn is_favorite(&self, index: usize) -> bool {
        assert!(index < self.catalog_items.len(), "the item exists");
        let favorite =
            favorite_indices(&self.catalog_items, &self.favorite_titles).contains(&index);
        if favorite {
            assert!(!self.favorite_titles.is_empty(), "a favorite is listed");
        }
        favorite
    }

    #[must_use]
    pub fn action_subject(&self) -> Option<ActionSubject> {
        let row = self.selection.filter(|row| *row < self.row_count())?;
        let subject = match self.view {
            LauncherView::Root => match &self.root_rows[row] {
                RootRow::Calculation { .. } => ActionSubject::Calculation,
                RootRow::Entry(index) => match &self.catalog_items[*index].kind {
                    CatalogItemKind::Command(_) => ActionSubject::Command,
                    CatalogItemKind::SettingsPane { .. } => ActionSubject::SettingsPane,
                    CatalogItemKind::Application { path } => ActionSubject::Application {
                        favorite: self.is_favorite(*index),
                        favorites_editable: self.favorites_editable,
                        favorites_full: self.favorite_titles.len() >= FAVORITE_COUNT_MAX,
                        running: self.running_applications.contains(path),
                    },
                },
            },
            LauncherView::ClipboardHistory => ActionSubject::ClipboardEntry,
            LauncherView::EmojiPicker => ActionSubject::Emoji,
            LauncherView::Setup => ActionSubject::SetupRequirement,
        };
        assert!(row < self.row_count(), "the subject is a listed row");
        assert!(self.is_consistent(), "the state is consistent");
        Some(subject)
    }

    #[must_use]
    pub fn available_actions(&self) -> Vec<(LauncherAction, String)> {
        let Some(subject) = self.action_subject() else {
            return Vec::new();
        };
        let target = self.frontmost_application.as_deref();
        let emoji_title = paste_title(target);
        let actions: Vec<(LauncherAction, String)> = self
            .with_hotkey_actions(subject_actions(subject))
            .into_iter()
            .map(|action| (action, self.action_title(action, target, &emoji_title)))
            .collect();
        assert!(!actions.is_empty(), "a selected row has an action");
        assert!(
            actions.iter().all(|(_, title)| !title.is_empty()),
            "every action has a title"
        );
        actions
    }

    fn action_title(
        &self,
        action: LauncherAction,
        target: Option<&str>,
        emoji_title: &str,
    ) -> String {
        let setup_title = self
            .selection
            .filter(|_| action == LauncherAction::RunSetupAction)
            .and_then(|row| self.setup_items.get(row))
            .map(|item| item.action_title.clone());
        let title = setup_title.unwrap_or_else(|| action.title(target, emoji_title));
        assert!(!title.is_empty(), "an action has a title");
        assert!(!title.contains('\n'), "an action title is one line");
        title
    }

    #[must_use]
    pub fn action_panel_items(&self) -> Vec<ActionPanelItem> {
        let Some(panel) = &self.action_panel else {
            return Vec::new();
        };
        let items = panel.items(&self.available_actions());
        assert!(
            panel.selection.is_none_or(|index| index < items.len()),
            "the panel selection is an item"
        );
        assert!(
            panel.selection.is_some() || items.is_empty(),
            "a panel with items has a selection"
        );
        items
    }

    pub(crate) fn receive_running_applications(&mut self, paths: Vec<String>) {
        self.running_applications = paths
            .into_iter()
            .filter(|path| path.starts_with('/'))
            .take(RUNNING_APPLICATION_COUNT_MAX)
            .collect();
        assert!(
            self.running_applications.len() <= RUNNING_APPLICATION_COUNT_MAX,
            "the running list stays bounded"
        );
        assert!(
            self.running_applications
                .iter()
                .all(|path| path.starts_with('/')),
            "a running application has an absolute path"
        );
    }

    pub(crate) fn open_action_panel(&mut self, confirming: Option<LauncherAction>) {
        if self.selection.is_none() || !self.panel_visible {
            return;
        }
        let mut panel = ActionPanel::new(confirming);
        let count = panel.items(&self.available_actions()).len();
        panel.selection = (count > 0).then_some(0);
        self.action_panel = Some(panel);
        assert!(self.action_panel.is_some(), "the panel opens");
        assert!(self.is_consistent(), "an open panel keeps the state valid");
    }

    pub(crate) fn set_action_query(&mut self, text: &str) {
        let actions = self.available_actions();
        let Some(panel) = self.action_panel.as_mut() else {
            return;
        };
        panel.query = bounded_action_query(text);
        let count = panel.items(&actions).len();
        panel.selection = (count > 0).then_some(0);
        assert!(
            panel.selection.is_none_or(|index| index < count),
            "the panel selection is an item"
        );
        assert!(panel.query.len() <= text.len(), "the query is the text");
    }

    fn move_panel_selection(&mut self, offset: isize) {
        let count = self.action_panel_items().len();
        let Some(panel) = self.action_panel.as_mut() else {
            return;
        };
        panel.selection = moved_selection(panel.selection, offset, count);
        assert!(
            panel.selection.is_none_or(|index| index < count),
            "the panel selection is an item"
        );
        assert_eq!(
            panel.selection.is_none(),
            count == 0,
            "a panel with items has a selection"
        );
    }

    fn escape_action_panel(&mut self) {
        let confirming = self
            .action_panel
            .as_ref()
            .is_some_and(|panel| panel.confirming.is_some());
        let filtered = self
            .action_panel
            .as_ref()
            .is_some_and(|panel| !panel.query.is_empty());
        if confirming {
            self.action_panel = None;
            self.open_action_panel(None);
        } else if filtered {
            self.set_action_query("");
        } else {
            self.action_panel = None;
            self.query_selected = !self.query.is_empty();
        }
        assert!(
            self.action_panel
                .as_ref()
                .is_none_or(|panel| panel.confirming.is_none()),
            "an escape leaves the confirmation"
        );
        assert!(self.is_consistent(), "an escape keeps the state valid");
    }

    pub(crate) fn receive_panel_key(
        &mut self,
        key: &KeyInput,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        assert!(self.action_panel.is_some(), "the panel receives the key");
        match key {
            KeyInput::Escape => self.escape_action_panel(),
            KeyInput::CommandK => self.action_panel = None,
            KeyInput::Up | KeyInput::ControlK => self.move_panel_selection(-1),
            KeyInput::Down | KeyInput::ControlJ => self.move_panel_selection(1),
            KeyInput::Enter => {
                if let Some(index) = self.action_panel.as_ref().and_then(|panel| panel.selection) {
                    self.activate_panel_item(index, environment, effects);
                }
            }
            KeyInput::Shortcut(shortcut) => {
                self.action_panel = None;
                self.run_shortcut(*shortcut, environment, effects);
            }
            KeyInput::QueryText(_)
            | KeyInput::ActionQueryText(_)
            | KeyInput::Left
            | KeyInput::Right
            | KeyInput::CommandDigit(_)
            | KeyInput::RecordedChord(_)
            | KeyInput::Delete => {}
        }
        assert!(self.is_consistent(), "a panel key keeps the state valid");
    }

    pub(crate) fn activate_action_item(
        &mut self,
        index: usize,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        if !self.panel_visible || index >= self.action_panel_items().len() {
            return;
        }
        if let Some(panel) = self.action_panel.as_mut() {
            panel.selection = Some(index);
        }
        self.activate_panel_item(index, environment, effects);
        assert!(
            self.is_consistent(),
            "a pressed action keeps the state valid"
        );
    }

    fn activate_panel_item(
        &mut self,
        index: usize,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        let items = self.action_panel_items();
        assert!(index < items.len(), "the item exists");
        match items[index] {
            ActionPanelItem::Run(action) if action.needs_confirmation() => {
                self.open_action_panel(Some(action));
            }
            ActionPanelItem::Run(action) | ActionPanelItem::Confirm(action) => {
                self.action_panel = None;
                self.run_action(action, environment, effects);
            }
            ActionPanelItem::Cancel => self.escape_action_panel(),
        }
        assert!(self.is_consistent(), "an action keeps the state valid");
    }

    pub(crate) fn run_shortcut(
        &mut self,
        shortcut: ActionShortcut,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        let action = self
            .available_actions()
            .into_iter()
            .map(|(action, _)| action)
            .find(|action| action.shortcut() == Some(shortcut));
        match action {
            Some(action) if action.needs_confirmation() => self.open_action_panel(Some(action)),
            Some(action) => self.run_action(action, environment, effects),
            None => {}
        }
        assert!(
            action.is_none_or(|found| found.shortcut() == Some(shortcut)),
            "the shortcut names the action"
        );
        assert!(self.is_consistent(), "a shortcut keeps the state valid");
    }

    pub(crate) fn activate_digit(
        &mut self,
        digit: u8,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        let visible_rows = self.visible_rows;
        let row = visible_rows
            .row_of_digit(digit)
            .filter(|row| *row < self.row_count());
        if let Some(row) = row {
            self.selection = Some(row);
            self.activate(environment, effects);
        }
        assert!(
            row.is_none_or(|row| row < visible_rows.first + visible_rows.shortcut_count()),
            "the digits name the visible rows"
        );
        assert!(self.is_consistent(), "a digit keeps the state valid");
    }

    fn run_action(
        &mut self,
        action: LauncherAction,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        assert!(self.selection.is_some(), "an action needs a selected row");
        self.action_panel = None;
        match action {
            LauncherAction::OpenApplication
            | LauncherAction::OpenSettingsPane
            | LauncherAction::OpenCommand
            | LauncherAction::CopyClipboardEntry
            | LauncherAction::PasteEmoji
            | LauncherAction::CopyAnswer
            | LauncherAction::RunSetupAction => self.activate(environment, effects),
            LauncherAction::ShowDataDirectory => effects.push(LauncherEffect::PerformSetupAction(
                SetupAction::RevealDataDirectory,
            )),
            LauncherAction::CopyDiagnostics => effects.push(LauncherEffect::PerformSetupAction(
                SetupAction::CopyDiagnostics,
            )),
            LauncherAction::ShowInFinder
            | LauncherAction::ShowInfoInFinder
            | LauncherAction::ShowPackageContents
            | LauncherAction::CopyPath
            | LauncherAction::QuitApplication => {
                self.run_application_action(action, environment, effects);
            }
            LauncherAction::AddToFavorites | LauncherAction::RemoveFromFavorites => {
                self.toggle_favorite(action, environment, effects);
            }
            LauncherAction::PasteClipboardEntry
            | LauncherAction::DeleteClipboardEntry
            | LauncherAction::DeleteAllClipboardEntries => {
                self.run_clipboard_action(action, environment, effects);
            }
            LauncherAction::CopyEmoji => self.copy_emoji(environment, effects),
            LauncherAction::SetHotkey => self.open_hotkey_recorder(),
            LauncherAction::RemoveHotkey => self.remove_selected_hotkey(effects),
            LauncherAction::PasteAnswer | LauncherAction::CopyExpression => {
                self.run_calculation_action(action, environment, effects);
            }
        }
        if self.action_panel.is_some() {
            assert!(
                action == LauncherAction::SetHotkey,
                "an action closes the panel"
            );
        }
        assert!(self.is_consistent(), "an action keeps the state valid");
    }

    fn run_application_action(
        &mut self,
        action: LauncherAction,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        let Some((_, path)) = self.selected_application_path() else {
            return;
        };
        match action {
            LauncherAction::ShowInFinder => {
                effects.push(LauncherEffect::RevealInFinder { path });
                self.hide(HideReason::ShowInFinder, environment, effects);
                self.reset_to_root(environment);
            }
            LauncherAction::ShowInfoInFinder => {
                effects.push(LauncherEffect::ShowInformationWindow { path });
                self.hide(HideReason::ShowInfoInFinder, environment, effects);
                self.reset_to_root(environment);
            }
            LauncherAction::ShowPackageContents => {
                effects.push(LauncherEffect::OpenPackageContents { path });
                self.hide(HideReason::ShowPackageContents, environment, effects);
                self.reset_to_root(environment);
            }
            LauncherAction::CopyPath => {
                effects.push(LauncherEffect::WritePasteboard(PasteboardContent::Text(
                    path,
                )));
                self.hide(HideReason::CopyPath, environment, effects);
                self.reset_to_root(environment);
            }
            _ => {
                self.running_applications.retain(|running| *running != path);
                effects.push(LauncherEffect::QuitApplication { path });
            }
        }
        assert!(!effects.is_empty(), "an application action has an effect");
        assert!(self.is_consistent(), "the action keeps the state valid");
    }

    fn toggle_favorite(
        &mut self,
        action: LauncherAction,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        let Some((index, _)) = self.selected_application_path() else {
            return;
        };
        let title = self.catalog_items[index].title.clone();
        let folded = title.to_lowercase();
        if action == LauncherAction::RemoveFromFavorites {
            self.favorite_titles
                .retain(|favorite| favorite.to_lowercase() != folded);
        } else if self.favorite_titles.len() < FAVORITE_COUNT_MAX {
            self.favorite_titles.push(title);
        }
        effects.push(LauncherEffect::PersistFavorites {
            text: favorites_file_text(&self.favorite_titles),
        });
        let selected_before = self.selection;
        self.refresh_rows(wall_seconds(environment));
        self.selection = self
            .root_rows
            .iter()
            .position(|row| *row == RootRow::Entry(index))
            .or(selected_before.filter(|row| *row < self.row_count()))
            .or(self.selection);
        assert!(
            self.favorite_titles.len() <= FAVORITE_COUNT_MAX,
            "favorites stay few"
        );
        assert!(self.is_consistent(), "a favorite keeps the state valid");
    }

    fn run_clipboard_action(
        &mut self,
        action: LauncherAction,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        let row = self.selection.expect("an action needs a selected row");
        let entry = self.history.entries()[self.clipboard_rows[row]].clone();
        match action {
            LauncherAction::PasteClipboardEntry => {
                effects.push(LauncherEffect::WritePasteboard(
                    PasteboardContent::ClipboardEntry(entry),
                ));
                self.hide(HideReason::PasteClipboard, environment, effects);
                effects.push(LauncherEffect::PostPaste);
            }
            LauncherAction::DeleteClipboardEntry => {
                self.history.remove(entry.digest);
                self.finish_clipboard_deletion(vec![entry.digest], row, environment, effects);
            }
            _ => {
                let digests: Vec<u64> = self.history.entries().iter().map(|e| e.digest).collect();
                self.history = History::new(self.history.capacity());
                self.finish_clipboard_deletion(digests, 0, environment, effects);
            }
        }
        assert!(!effects.is_empty(), "a clipboard action has an effect");
        assert!(self.is_consistent(), "the action keeps the state valid");
    }

    fn finish_clipboard_deletion(
        &mut self,
        digests: Vec<u64>,
        row: usize,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        effects.push(LauncherEffect::DeleteClipboardPayloads(digests));
        effects.push(LauncherEffect::PersistClipboardHistory {
            text: self.history.serialize(),
        });
        self.refresh_rows(wall_seconds(environment));
        let count = self.row_count();
        self.selection = (count > 0).then(|| row.min(count - 1));
        assert!(
            self.selection.is_none_or(|selected| selected < count),
            "the selection stays in the list"
        );
        assert!(self.is_consistent(), "a deletion keeps the state valid");
    }

    fn copy_emoji(&mut self, environment: &Environment, effects: &mut Vec<LauncherEffect>) {
        let row = self.selection.expect("an action needs a selected row");
        assert_eq!(
            self.view,
            LauncherView::EmojiPicker,
            "the grid shows glyphs"
        );
        let glyph = self.glyphs[self.emoji_rows[row]].text.clone();
        self.record_usage(&emoji_usage_identifier(&glyph), environment, effects);
        effects.push(LauncherEffect::WritePasteboard(PasteboardContent::Text(
            glyph,
        )));
        self.hide(HideReason::CopyEmoji, environment, effects);
        assert!(!self.panel_visible, "a copied glyph hides the panel");
    }

    fn run_calculation_action(
        &mut self,
        action: LauncherAction,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        let row = self.selection.expect("an action needs a selected row");
        let RootRow::Calculation { expression, answer } = self.root_rows[row].clone() else {
            return;
        };
        if action == LauncherAction::PasteAnswer {
            let shown = calculation_presentation(&expression, &answer).answer_text;
            effects.push(LauncherEffect::WritePasteboard(PasteboardContent::Text(
                shown,
            )));
            self.hide(HideReason::PasteAnswer, environment, effects);
            self.reset_to_root(environment);
            effects.push(LauncherEffect::PostPaste);
        } else {
            effects.push(LauncherEffect::WritePasteboard(PasteboardContent::Text(
                expression.trim().to_owned(),
            )));
            self.hide(HideReason::CopyExpression, environment, effects);
            self.reset_to_root(environment);
        }
        assert!(!self.panel_visible, "a calculation action hides the panel");
        assert!(self.query.is_empty(), "the action returns to the root");
    }
}
