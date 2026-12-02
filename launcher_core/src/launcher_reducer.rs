use crate::action_panel::title_matches;
use crate::calculation_presentation::calculation_presentation;
use crate::calculator::calculate;
use crate::command_hold::{CommandHold, HeldModifiers, RowShortcutEvent, VisibleRowSpan};
use crate::default_launcher::{default_launcher_command_listed, is_default_launcher};
use crate::emoji::{EMOJI_USAGE_PREFIX, emoji_usage_identifier, glyph_categories, search};
use crate::launcher_catalog::{
    ApplicationRecord, CatalogItemKind, LauncherCommand, catalog_entries,
    catalog_items_with_commands, command_indices, favorite_indices, suggestion_indices,
};
use crate::launcher_navigation::{
    EMOJI_COLUMNS, EscapeOutcome, GridDirection, HotkeyOutcome, LauncherView, PanelStatus,
    catalog_is_stale, escape_outcome, hides_on_resign_key, hotkey_outcome, moved_grid_selection,
    moved_selection, resets_on_show,
};
use crate::launcher_state::{
    CLIPBOARD_RESULT_LIMIT, EMOJI_RESULT_LIMIT, Environment, HideReason, KeyInput, LauncherEffect,
    LauncherEvent, LauncherState, PasteboardContent, QUERY_LENGTH_MAX, ROOT_RESULT_LIMIT, RootRow,
};
use crate::list_sections::{
    COMMANDS_TITLE, EMOJI_SEARCH_RESULT_LIMIT, FREQUENT_EMOJI_COUNT_MAX, FREQUENTLY_USED_TITLE,
    RESULTS_TITLE, RowSection, SUGGESTION_ROW_COUNT, SUGGESTIONS_TITLE, consecutive_sections,
    moved_sectioned_grid_selection,
};
use crate::ranking::rank_with_prior;
use crate::setup_checklist::{SetupItem, SetupObservation, SetupRequirement, setup_items};
use crate::system_usage_prior::SystemUsagePrior;

#[must_use]
pub fn apply(
    state: LauncherState,
    event: LauncherEvent,
    environment: &Environment,
) -> (LauncherState, Vec<LauncherEffect>) {
    assert!(
        environment.is_valid(),
        "the shell passes a valid environment"
    );
    let mut state = state;
    let mut effects: Vec<LauncherEffect> = Vec::new();
    match event {
        LauncherEvent::Hotkey(panel) => state.receive_hotkey(panel, environment, &mut effects),
        LauncherEvent::Key(key) => state.receive_key(key, environment, &mut effects),
        LauncherEvent::ResignKey(panel) => {
            state.receive_resign_key(panel, environment, &mut effects);
        }
        LauncherEvent::ClockTick => state.receive_clock_tick(environment),
        LauncherEvent::CatalogUpdated(records) => state.receive_catalog(&records, environment),
        LauncherEvent::ClipboardHistoryUpdated(history) => {
            state.history = history;
            state.refresh_if_showing(LauncherView::ClipboardHistory, environment);
        }
        LauncherEvent::FrontmostApplicationChanged(name) => {
            state.frontmost_application = name.filter(|text| !text.trim().is_empty());
        }
        LauncherEvent::UsageUpdated(usage) => {
            state.usage = usage;
            state.refresh_if_showing(LauncherView::Root, environment);
        }
        LauncherEvent::SystemUsageUpdated(records) => {
            state.system_usage = SystemUsagePrior::from_records(records);
            state.refresh_if_showing(LauncherView::Root, environment);
        }
        LauncherEvent::FavoritesUpdated(titles) => state.receive_favorites(titles, environment),
        LauncherEvent::SelectRow(row) => state.select_row(row),
        LauncherEvent::ActivateRow(row) => state.activate_row(row, environment, &mut effects),
        LauncherEvent::ActivateAction(index) => {
            state.activate_action_item(index, environment, &mut effects);
        }
        LauncherEvent::RunningApplicationsUpdated(paths) => {
            state.receive_running_applications(paths);
        }
        LauncherEvent::RowShortcut(event) => state.receive_row_shortcut_event(event, environment),
        other => state.receive_configuration_event(other, environment, &mut effects),
    }
    if !state.panel_visible {
        state.install_pending_catalog(environment);
    }
    assert!(
        state.is_consistent(),
        "every transition keeps the state consistent"
    );
    if state.pending_catalog.is_some() {
        assert!(
            state.panel_visible,
            "a catalog waits only while the panel is visible"
        );
    }
    if effects.contains(&LauncherEffect::ShowPanel) {
        assert!(state.panel_visible, "a show leaves the panel visible");
    }
    (state, effects)
}

impl LauncherState {
    fn receive_configuration_event(
        &mut self,
        event: LauncherEvent,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        match event {
            LauncherEvent::FavoritesEditableChanged(editable) => {
                self.favorites_editable = editable;
            }
            LauncherEvent::SetupObserved(observation) => {
                self.receive_setup_observation(observation, environment);
            }
            LauncherEvent::OpenCommand(command) => self.open_command(command, environment),
            LauncherEvent::CommandHotkeysUpdated {
                launcher_hotkey,
                assignments,
            } => self.receive_command_hotkeys(&launcher_hotkey, assignments),
            LauncherEvent::CommandHotkey { identifier, panel } => {
                self.receive_command_hotkey(&identifier, panel, environment, effects);
            }
            _ => unreachable!("the reducer routes every other event"),
        }
        assert!(
            self.is_consistent(),
            "a configuration keeps the state consistent"
        );
        assert!(effects.len() < 16, "a configuration has few effects");
    }
}

#[must_use]
pub fn handles_key(state: &LauncherState, key: &KeyInput) -> bool {
    let recording = state.hotkey_recorder().is_some();
    let handled = match key {
        _ if recording => true,
        KeyInput::RecordedChord(_) | KeyInput::Delete => false,
        KeyInput::Left | KeyInput::Right => {
            state.view == LauncherView::EmojiPicker && state.action_panel.is_none()
        }
        KeyInput::QueryText(_)
        | KeyInput::ActionQueryText(_)
        | KeyInput::Escape
        | KeyInput::Enter
        | KeyInput::Up
        | KeyInput::Down
        | KeyInput::ControlJ
        | KeyInput::ControlK
        | KeyInput::CommandK
        | KeyInput::CommandDigit(_)
        | KeyInput::Shortcut(_) => true,
    };
    assert!(
        handled
            || matches!(
                key,
                KeyInput::Left | KeyInput::Right | KeyInput::RecordedChord(_) | KeyInput::Delete
            ),
        "only horizontal and deletion keys pass to the text field"
    );
    assert!(state.is_consistent(), "the state is consistent");
    handled
}

#[must_use]
pub fn row_press_event(selection: Option<usize>, row: usize, click_count: u32) -> LauncherEvent {
    let activates = click_count >= 2 || selection == Some(row);
    let event = if activates {
        LauncherEvent::ActivateRow(row)
    } else {
        LauncherEvent::SelectRow(row)
    };
    assert!(
        activates || selection != Some(row),
        "a press on the selected row activates it"
    );
    let named = match event {
        LauncherEvent::ActivateRow(pressed) | LauncherEvent::SelectRow(pressed) => pressed,
        _ => usize::MAX,
    };
    assert_eq!(named, row, "the event names the pressed row");
    event
}

#[must_use]
pub fn bounded_query(text: &str) -> String {
    let mut query: String = text
        .chars()
        .map(|character| {
            if character == '\n' || character == '\r' {
                ' '
            } else {
                character
            }
        })
        .collect();
    if query.len() > QUERY_LENGTH_MAX {
        let mut end = QUERY_LENGTH_MAX;
        while end > 0 && !query.is_char_boundary(end) {
            end -= 1;
        }
        query.truncate(end);
    }
    assert!(query.len() <= QUERY_LENGTH_MAX, "the query stays bounded");
    assert!(!query.contains('\n'), "the query is one line");
    query
}

pub(crate) fn wall_seconds(environment: &Environment) -> i64 {
    assert!(environment.wall_seconds > 0, "the clock is after 1970");
    assert!(environment.is_valid(), "the environment is valid");
    environment.wall_seconds
}

impl LauncherState {
    fn receive_hotkey(
        &mut self,
        panel: PanelStatus,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        if self.hotkey_recorder().is_some() && panel.visible {
            return;
        }
        self.synchronize_visibility(panel, environment);
        let outcome = hotkey_outcome(
            panel,
            self.resign_hidden_at_uptime,
            environment.uptime_seconds,
        );
        self.resign_hidden_at_uptime = None;
        match outcome {
            HotkeyOutcome::HidePanel => self.hide(HideReason::Hotkey, environment, effects),
            HotkeyOutcome::ShowPanel => self.show(environment, effects),
            HotkeyOutcome::KeepHidden => {
                effects.push(LauncherEffect::HidePanel(HideReason::Hotkey));
            }
        }
        assert_eq!(
            self.panel_visible,
            outcome == HotkeyOutcome::ShowPanel,
            "only a show leaves the panel visible"
        );
        assert!(!effects.is_empty(), "the hotkey always acts");
    }

    fn receive_resign_key(
        &mut self,
        panel: PanelStatus,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        self.synchronize_visibility(panel, environment);
        if hides_on_resign_key(panel) {
            self.hide(HideReason::ResignKey, environment, effects);
            self.resign_hidden_at_uptime = Some(environment.uptime_seconds);
        }
        if self.panel_visible {
            assert!(panel.key, "a visible panel that stays is key");
        }
        assert!(effects.len() <= 1, "a resign hides at most once");
    }

    pub(crate) fn synchronize_visibility(&mut self, panel: PanelStatus, environment: &Environment) {
        if self.panel_visible && !panel.visible {
            self.hidden_at_uptime = Some(environment.uptime_seconds);
        }
        self.panel_visible = panel.visible;
        if panel.visible {
            self.resign_hidden_at_uptime = None;
        } else {
            self.action_panel = None;
        }
        assert_eq!(
            self.panel_visible, panel.visible,
            "the record follows the panel"
        );
        assert!(
            self.hidden_at_uptime.is_none_or(f64::is_finite),
            "a hide time is finite"
        );
    }

    fn receive_row_shortcut_event(&mut self, event: RowShortcutEvent, environment: &Environment) {
        match event {
            RowShortcutEvent::ModifiersChanged(held) => self.receive_modifiers(held, environment),
            RowShortcutEvent::UnmappedKeyPressed => {
                self.command_hold = self.command_hold.after_key();
            }
            RowShortcutEvent::ListScrolled(span) => self.scroll_list(span),
        }
        assert!(
            self.is_consistent(),
            "a row shortcut event keeps the state consistent"
        );
        if self.row_shortcuts_visible() {
            assert!(self.panel_visible, "a hidden panel shows no row shortcuts");
        }
    }

    fn receive_modifiers(&mut self, held: HeldModifiers, environment: &Environment) {
        self.command_hold = if self.panel_visible {
            self.command_hold
                .after_modifiers(held, environment.uptime_seconds)
        } else {
            CommandHold::Released
        };
        assert!(
            self.panel_visible || self.command_hold == CommandHold::Released,
            "a hidden panel holds no command"
        );
        assert!(
            held.command() || self.command_hold == CommandHold::Released,
            "a released command ends the hold"
        );
    }

    fn scroll_list(&mut self, span: VisibleRowSpan) {
        let count = self.row_count();
        self.visible_rows = if span.first < count || span.first == 0 {
            span
        } else {
            VisibleRowSpan::UNMEASURED
        };
        assert!(
            self.visible_rows.first == 0 || self.visible_rows.first < count,
            "the first visible row is a row"
        );
        assert!(self.is_consistent(), "a scroll keeps the state consistent");
    }

    fn receive_clock_tick(&mut self, environment: &Environment) {
        self.command_hold = self.command_hold.after_clock(environment.uptime_seconds);
        if !self.panel_visible && resets_on_show(self.hidden_at_uptime, environment.uptime_seconds)
        {
            let retained = self.view != LauncherView::Root || !self.query.is_empty();
            if retained {
                self.reset_to_root(environment);
            }
        }
        assert!(
            self.panel_visible
                || !resets_on_show(self.hidden_at_uptime, environment.uptime_seconds)
                || (self.view == LauncherView::Root && self.query.is_empty()),
            "a long hidden panel is at the root"
        );
        assert!(self.is_consistent(), "the tick keeps the state consistent");
    }

    fn receive_catalog(&mut self, records: &[ApplicationRecord], environment: &Environment) {
        self.catalog_scanned_at_uptime = Some(environment.uptime_seconds);
        if self.panel_visible {
            self.pending_catalog = Some(records.to_vec());
        } else {
            self.pending_catalog = None;
            self.install_catalog(records);
            self.refresh_if_showing(LauncherView::Root, environment);
        }
        assert_eq!(
            self.pending_catalog.is_some(),
            self.panel_visible,
            "a visible panel holds the catalog until it hides"
        );
        assert!(
            self.is_consistent(),
            "the catalog keeps the state consistent"
        );
    }

    fn install_catalog(&mut self, records: &[ApplicationRecord]) {
        self.catalog_items = catalog_items_with_commands(records, &self.commands);
        self.catalog_entries = catalog_entries(&self.catalog_items);
        assert_eq!(
            self.catalog_items.len(),
            self.catalog_entries.len(),
            "the catalog is aligned"
        );
        assert!(
            !self.catalog_items.is_empty(),
            "the commands are always listed"
        );
    }

    fn install_pending_catalog(&mut self, environment: &Environment) {
        let Some(records) = self.pending_catalog.take() else {
            return;
        };
        self.install_catalog(&records);
        self.refresh_if_showing(LauncherView::Root, environment);
        assert!(self.pending_catalog.is_none(), "the catalog is installed");
        assert!(
            self.is_consistent(),
            "the installed catalog keeps the state consistent"
        );
    }

    fn receive_favorites(&mut self, titles: Vec<String>, environment: &Environment) {
        self.favorite_titles = titles
            .into_iter()
            .map(|title| title.trim().to_owned())
            .filter(|title| !title.is_empty())
            .take(crate::launcher_catalog::FAVORITE_COUNT_MAX)
            .collect();
        self.refresh_if_showing(LauncherView::Root, environment);
        assert!(
            self.favorite_titles.len() <= crate::launcher_catalog::FAVORITE_COUNT_MAX,
            "favorites stay few"
        );
        assert!(self.is_consistent(), "favorites keep the state consistent");
    }

    pub(crate) fn refresh_if_showing(&mut self, view: LauncherView, environment: &Environment) {
        if self.view == view {
            self.refresh_rows(wall_seconds(environment));
        }
        assert!(
            self.view != view || self.selection.is_none_or(|row| row == 0),
            "a refresh selects the first row"
        );
        assert!(
            self.is_consistent(),
            "the refresh keeps the state consistent"
        );
    }

    fn suggested_root_rows(&self) -> (Vec<RootRow>, Vec<RowSection>) {
        let favorites = favorite_indices(&self.catalog_items, &self.favorite_titles);
        let recent: Vec<String> = self
            .usage
            .recent_identifiers()
            .into_iter()
            .filter(|identifier| !identifier.starts_with(EMOJI_USAGE_PREFIX))
            .chain(self.system_usage.recent_identifiers())
            .collect();
        let suggestions: Vec<usize> = suggestion_indices(
            &self.catalog_items,
            &favorites,
            &recent,
            SUGGESTION_ROW_COUNT,
        )
        .into_iter()
        .filter(|index| self.root_lists_item(*index))
        .collect();
        let commands = command_indices(&self.catalog_items, &suggestions);
        let sections = consecutive_sections(&[
            (SUGGESTIONS_TITLE, suggestions.len()),
            (COMMANDS_TITLE, commands.len()),
        ]);
        let rows: Vec<RootRow> = suggestions
            .into_iter()
            .chain(commands)
            .map(RootRow::Entry)
            .collect();
        assert!(
            rows.len() <= ROOT_RESULT_LIMIT,
            "the suggestions stay bounded"
        );
        assert!(!sections.is_empty(), "the commands are always listed");
        (rows, sections)
    }

    fn setup_items_for_query(&self) -> Vec<SetupItem> {
        let Some(observation) = &self.setup_observation else {
            return Vec::new();
        };
        let mut items: Vec<SetupItem> = setup_items(observation)
            .into_iter()
            .filter(|item| title_matches(&item.title, &self.query))
            .collect();
        if let Some(position) = self
            .setup_focus
            .and_then(|focus| items.iter().position(|item| item.requirement == focus))
        {
            let focused = items.remove(position);
            items.insert(0, focused);
        }
        assert!(
            items.len() <= crate::setup_checklist::SETUP_REQUIREMENT_COUNT,
            "one item at most for each requirement"
        );
        if self.query.trim().is_empty() {
            assert!(
                !items.is_empty(),
                "an unfiltered checklist lists every requirement"
            );
        }
        items
    }

    fn root_lists_item(&self, index: usize) -> bool {
        assert!(index < self.catalog_items.len(), "the item exists");
        let listed = self.catalog_items[index].kind
            != CatalogItemKind::Command(LauncherCommand::DefaultLauncher)
            || default_launcher_command_listed(self.setup_observation.as_ref());
        assert!(
            listed || self.setup_observation.is_some(),
            "only a known default launcher hides the command"
        );
        listed
    }

    fn receive_setup_observation(
        &mut self,
        observation: SetupObservation,
        environment: &Environment,
    ) {
        if self.setup_observation.as_ref() == Some(&observation) {
            return;
        }
        let was_default = self
            .setup_observation
            .as_ref()
            .is_some_and(is_default_launcher);
        let is_default = is_default_launcher(&observation);
        self.setup_observation = Some(observation);
        if self.view == LauncherView::Root && was_default != is_default {
            self.refresh_rows(wall_seconds(environment));
        }
        if self.view != LauncherView::Setup {
            return;
        }
        let selected = self
            .selection
            .and_then(|row| self.setup_items.get(row))
            .map(|item| item.requirement);
        let panel = self.action_panel.take();
        self.refresh_rows(wall_seconds(environment));
        let position = self
            .setup_items
            .iter()
            .position(|item| Some(item.requirement) == selected);
        if let Some(position) = position {
            self.selection = Some(position);
            self.action_panel = panel.filter(|_| self.panel_visible);
        }
        assert!(self.setup_observation.is_some(), "the observation is kept");
        assert!(
            self.is_consistent(),
            "an observation keeps the state consistent"
        );
    }

    fn open_command(&mut self, command: LauncherCommand, environment: &Environment) {
        if !self.panel_visible || !self.commands.contains(&command) {
            return;
        }
        if self.view != LauncherView::Root {
            self.reset_to_root(environment);
        }
        self.enter_command(command, environment);
        assert_eq!(self.view, command.view(), "the command view shows");
        assert!(
            self.action_panel.is_none(),
            "a new view has no action panel"
        );
    }

    fn emoji_rows_for_query(&self, now_seconds: i64) -> (Vec<usize>, Vec<RowSection>) {
        if self.query.trim().is_empty() {
            return self.browsing_emoji_rows(now_seconds);
        }
        let matches = search(&self.glyphs, &self.query, EMOJI_RESULT_LIMIT);
        let match_count = matches.len();
        let rows: Vec<usize> = matches
            .into_iter()
            .take(EMOJI_SEARCH_RESULT_LIMIT)
            .collect();
        let sections: Vec<RowSection> = consecutive_sections(&[(RESULTS_TITLE, rows.len())])
            .into_iter()
            .map(|section| section.counted(rows.len(), match_count > rows.len()))
            .collect();
        assert!(
            rows.len() <= EMOJI_SEARCH_RESULT_LIMIT,
            "the results stay few"
        );
        assert!(sections.len() <= 1, "a search has one section");
        (rows, sections)
    }

    fn browsing_emoji_rows(&self, now_seconds: i64) -> (Vec<usize>, Vec<RowSection>) {
        let frequent: Vec<usize> = self
            .usage
            .frequent_identifiers(EMOJI_USAGE_PREFIX, now_seconds)
            .iter()
            .filter_map(|identifier| {
                self.glyphs
                    .iter()
                    .position(|glyph| emoji_usage_identifier(&glyph.text) == *identifier)
            })
            .take(FREQUENT_EMOJI_COUNT_MAX)
            .collect();
        let categories = glyph_categories(&self.glyphs);
        let mut parts: Vec<(&str, usize)> = vec![(FREQUENTLY_USED_TITLE, frequent.len())];
        parts.extend(
            categories
                .iter()
                .map(|category| (category.title.as_str(), category.count)),
        );
        let sections: Vec<RowSection> = consecutive_sections(&parts)
            .into_iter()
            .map(|section| {
                let count = section.row_count;
                section.counted(count, false)
            })
            .collect();
        let rows: Vec<usize> = frequent.into_iter().chain(0..self.glyphs.len()).collect();
        assert!(rows.len() <= EMOJI_RESULT_LIMIT, "the grid stays bounded");
        assert!(
            sections.len() <= categories.len() + 1,
            "one section for each category and the frequent glyphs"
        );
        (rows, sections)
    }

    fn root_rows_for_query(&self, now_seconds: i64) -> Vec<RootRow> {
        assert!(now_seconds > 0, "the clock is after 1970");
        let mut rows: Vec<RootRow> = Vec::new();
        if let Some(answer) = calculate(&self.query) {
            rows.push(RootRow::Calculation {
                expression: self.query.clone(),
                answer: answer.text,
            });
        }
        let ranked = rank_with_prior(
            &self.catalog_entries,
            &self.query,
            (&self.usage, &self.system_usage),
            now_seconds,
            ROOT_RESULT_LIMIT,
        );
        rows.extend(
            ranked
                .iter()
                .filter(|entry| self.root_lists_item(entry.index))
                .map(|entry| RootRow::Entry(entry.index)),
        );
        assert!(
            rows.len() <= ROOT_RESULT_LIMIT + 1,
            "the root list stays bounded"
        );
        assert!(
            rows.iter()
                .skip(1)
                .all(|row| matches!(row, RootRow::Entry(_))),
            "only the first row is a calculation"
        );
        rows
    }

    pub(crate) fn refresh_rows(&mut self, now_seconds: i64) {
        assert!(now_seconds > 0, "the clock is after 1970");
        if let Some(records) = self.pending_catalog.take() {
            self.install_catalog(&records);
        }
        self.action_panel = None;
        self.root_rows.clear();
        self.clipboard_rows.clear();
        self.emoji_rows.clear();
        self.setup_items.clear();
        self.row_sections.clear();
        match self.view {
            LauncherView::Root if self.query.trim().is_empty() => {
                (self.root_rows, self.row_sections) = self.suggested_root_rows();
            }
            LauncherView::Root => self.root_rows = self.root_rows_for_query(now_seconds),
            LauncherView::ClipboardHistory => {
                let mut rows = self.history.filter(&self.query);
                rows.truncate(CLIPBOARD_RESULT_LIMIT);
                self.clipboard_rows = rows;
            }
            LauncherView::EmojiPicker => {
                (self.emoji_rows, self.row_sections) = self.emoji_rows_for_query(now_seconds);
            }
            LauncherView::Setup => self.setup_items = self.setup_items_for_query(),
        }
        self.selection = if self.row_count() == 0 { None } else { Some(0) };
        self.visible_rows = VisibleRowSpan::UNMEASURED;
        assert!(
            self.selection.is_none_or(|row| row == 0),
            "a refresh selects the first row"
        );
        assert!(
            self.is_consistent(),
            "the refresh keeps the state consistent"
        );
    }

    pub(crate) fn enter_command(&mut self, command: LauncherCommand, environment: &Environment) {
        self.setup_focus = (command == LauncherCommand::DefaultLauncher)
            .then_some(SetupRequirement::DefaultLauncher);
        self.enter(command.view(), environment);
        assert_eq!(self.view, command.view(), "the command view shows");
        if self.setup_focus.is_some() {
            assert!(
                self.view == LauncherView::Setup,
                "only the checklist has a focus"
            );
        }
    }

    pub(crate) fn reset_to_root(&mut self, environment: &Environment) {
        self.setup_focus = None;
        self.view = LauncherView::Root;
        self.query.clear();
        self.root_query.clear();
        self.query_selected = false;
        self.refresh_rows(wall_seconds(environment));
        assert!(
            self.view == LauncherView::Root,
            "the reset shows the root view"
        );
        assert!(self.query.is_empty(), "the reset clears the query");
    }

    pub(crate) fn enter(&mut self, destination: LauncherView, environment: &Environment) {
        assert!(
            destination != LauncherView::Root,
            "a command opens a sub view"
        );
        self.root_query = std::mem::take(&mut self.query);
        self.query_selected = false;
        self.view = destination;
        self.refresh_rows(wall_seconds(environment));
        assert!(self.view == destination, "the sub view shows");
        assert!(
            self.query.is_empty(),
            "a sub view starts with an empty query"
        );
    }

    pub(crate) fn show(&mut self, environment: &Environment, effects: &mut Vec<LauncherEffect>) {
        if resets_on_show(self.hidden_at_uptime, environment.uptime_seconds) {
            self.reset_to_root(environment);
        }
        self.query_selected = !self.query.is_empty();
        self.panel_visible = true;
        self.resign_hidden_at_uptime = None;
        effects.push(LauncherEffect::ShowPanel);
        if catalog_is_stale(self.catalog_scanned_at_uptime, environment.uptime_seconds) {
            self.catalog_scanned_at_uptime = Some(environment.uptime_seconds);
            effects.push(LauncherEffect::ScanApplications);
        }
        assert!(self.panel_visible, "the panel is visible after show");
        assert!(
            self.query_selected || self.query.is_empty(),
            "a shown panel selects the retained query"
        );
        assert!(
            effects.contains(&LauncherEffect::ShowPanel),
            "the shell shows the panel"
        );
    }

    pub(crate) fn hide(
        &mut self,
        reason: HideReason,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        if !self.panel_visible {
            return;
        }
        self.panel_visible = false;
        self.action_panel = None;
        self.command_hold = CommandHold::Released;
        self.hidden_at_uptime = Some(environment.uptime_seconds);
        effects.push(LauncherEffect::HidePanel(reason));
        assert!(!self.panel_visible, "the panel is hidden after hide");
        assert!(self.hidden_at_uptime.is_some(), "the hide time is recorded");
    }

    fn receive_key(
        &mut self,
        key: KeyInput,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        let effect_count_before = effects.len();
        self.command_hold = self.command_hold.after_key();
        match key {
            _ if self.hotkey_recorder().is_some() => self.receive_recorder_key(key, effects),
            KeyInput::RecordedChord(_) | KeyInput::Delete => {}
            KeyInput::QueryText(text) => {
                self.query = bounded_query(&text);
                self.query_selected = false;
                self.refresh_rows(wall_seconds(environment));
            }
            KeyInput::ActionQueryText(text) => self.set_action_query(&text),
            _ if !self.panel_visible => {}
            _ if self.action_panel.is_some() => self.receive_panel_key(&key, environment, effects),
            KeyInput::CommandK => self.open_action_panel(None),
            KeyInput::CommandDigit(digit) => self.activate_digit(digit, environment, effects),
            KeyInput::Shortcut(shortcut) => self.run_shortcut(shortcut, environment, effects),
            KeyInput::Escape => self.escape(environment, effects),
            KeyInput::Enter => self.activate(environment, effects),
            KeyInput::Up | KeyInput::ControlK => self.move_selection(-1),
            KeyInput::Down | KeyInput::ControlJ => self.move_selection(1),
            KeyInput::Left => self.move_grid_in_picker(GridDirection::Left),
            KeyInput::Right => self.move_grid_in_picker(GridDirection::Right),
        }
        assert!(
            effects.len() == effect_count_before
                || self.hidden_at_uptime.is_some()
                || self.panel_visible,
            "a key hides only through a recorded hide"
        );
        assert!(self.is_consistent(), "a key keeps the state consistent");
    }

    pub(crate) fn move_selection(&mut self, offset: isize) {
        assert!(offset == 1 || offset == -1, "a key moves one row");
        if self.view == LauncherView::EmojiPicker {
            let direction = if offset > 0 {
                GridDirection::Down
            } else {
                GridDirection::Up
            };
            self.move_grid_in_picker(direction);
            return;
        }
        let count = self.row_count();
        self.selection = moved_selection(self.selection, offset, count);
        assert!(
            self.selection.is_none_or(|row| row < count),
            "the selection is valid"
        );
        assert_eq!(
            self.selection.is_none(),
            count == 0,
            "a list with rows has a selection"
        );
    }

    pub(crate) fn select_row(&mut self, row: usize) {
        let count = self.row_count();
        if self.panel_visible && row < count {
            self.action_panel = None;
            self.selection = Some(row);
        }
        assert!(
            self.selection.is_none_or(|selected| selected < count),
            "the selection is valid"
        );
        assert_eq!(
            self.selection.is_none(),
            count == 0,
            "a list with rows has a selection"
        );
    }

    pub(crate) fn activate_row(
        &mut self,
        row: usize,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        if !self.panel_visible || row >= self.row_count() {
            return;
        }
        self.action_panel = None;
        self.selection = Some(row);
        self.activate(environment, effects);
        assert!(
            self.is_consistent(),
            "a pressed row keeps the state consistent"
        );
        assert!(
            effects.len() <= 8,
            "a pressed row has the effects of one action"
        );
    }

    fn move_grid_in_picker(&mut self, direction: GridDirection) {
        if self.view != LauncherView::EmojiPicker {
            return;
        }
        let count = self.emoji_rows.len();
        self.selection = if self.row_sections.is_empty() {
            moved_grid_selection(self.selection, direction, EMOJI_COLUMNS, count)
        } else {
            moved_sectioned_grid_selection(
                self.selection,
                direction,
                EMOJI_COLUMNS,
                &self.row_sections,
            )
        };
        assert!(
            self.selection.is_none_or(|row| row < count),
            "the selection is in the grid"
        );
        assert_eq!(
            self.selection.is_none(),
            count == 0,
            "a grid with cells has a selection"
        );
    }

    fn escape(&mut self, environment: &Environment, effects: &mut Vec<LauncherEffect>) {
        let view_before = self.view;
        let outcome = escape_outcome(self.view, self.query.is_empty());
        match outcome {
            EscapeOutcome::HidePanel => self.hide(HideReason::Escape, environment, effects),
            EscapeOutcome::ClearQuery => {
                self.query.clear();
                self.query_selected = false;
                self.refresh_rows(wall_seconds(environment));
            }
            EscapeOutcome::ReturnToRoot => self.return_to_root(environment),
        }
        assert!(
            self.view == view_before || outcome == EscapeOutcome::ReturnToRoot,
            "only an escape with an empty query leaves a sub view"
        );
        assert!(
            self.query.is_empty() || outcome == EscapeOutcome::ReturnToRoot,
            "escape clears the query or restores the root query"
        );
    }

    fn return_to_root(&mut self, environment: &Environment) {
        self.setup_focus = None;
        self.view = LauncherView::Root;
        self.query = std::mem::take(&mut self.root_query);
        self.query_selected = !self.query.is_empty();
        self.refresh_rows(wall_seconds(environment));
        assert!(self.view == LauncherView::Root, "the root view shows");
        assert!(self.root_query.is_empty(), "the saved query is restored");
    }

    pub(crate) fn activate(
        &mut self,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        let Some(row) = self.selection.filter(|row| *row < self.row_count()) else {
            return;
        };
        let view_before = self.view;
        match self.view {
            LauncherView::Root => self.activate_root(row, environment, effects),
            LauncherView::ClipboardHistory => {
                let index = self.clipboard_rows[row];
                let entry = self.history.entries()[index].clone();
                effects.push(LauncherEffect::WritePasteboard(
                    PasteboardContent::ClipboardEntry(entry),
                ));
                self.hide(HideReason::CopyClipboard, environment, effects);
            }
            LauncherView::EmojiPicker => {
                let glyph = self.glyphs[self.emoji_rows[row]].text.clone();
                self.record_usage(&emoji_usage_identifier(&glyph), environment, effects);
                effects.push(LauncherEffect::WritePasteboard(PasteboardContent::Text(
                    glyph,
                )));
                self.hide(HideReason::PasteEmoji, environment, effects);
                effects.push(LauncherEffect::PostPaste);
            }
            LauncherView::Setup => {
                effects.push(LauncherEffect::PerformSetupAction(
                    self.setup_items[row].action,
                ));
            }
        }
        if effects.is_empty() {
            assert!(
                view_before == LauncherView::Root,
                "a sub view action always has an effect"
            );
        }
        assert!(self.is_consistent(), "an action keeps the state consistent");
    }

    fn activate_root(
        &mut self,
        row: usize,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        assert!(row < self.root_rows.len(), "the root row exists");
        match self.root_rows[row].clone() {
            RootRow::Calculation { expression, answer } => {
                let shown = calculation_presentation(&expression, &answer).answer_text;
                assert!(!shown.is_empty(), "the card shows an answer");
                effects.push(LauncherEffect::WritePasteboard(PasteboardContent::Text(
                    shown,
                )));
                self.hide(HideReason::CopyAnswer, environment, effects);
                self.reset_to_root(environment);
            }
            RootRow::Entry(index) => match self.catalog_items[index].kind.clone() {
                CatalogItemKind::Command(command) => {
                    self.record_usage(command.identifier(), environment, effects);
                    self.enter_command(command, environment);
                }
                CatalogItemKind::Application { path } => {
                    self.open_application(path, environment, effects);
                }
                CatalogItemKind::SettingsPane { path } => {
                    self.open_settings_pane(path, environment, effects);
                }
            },
        }
        assert!(
            self.is_consistent(),
            "a root action keeps the state consistent"
        );
        assert!(
            self.panel_visible || self.view == LauncherView::Root,
            "a hiding root action returns to the root"
        );
    }

    pub(crate) fn record_usage(
        &mut self,
        identifier: &str,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        let now_seconds = wall_seconds(environment);
        if !self.usage.record_launch(identifier, now_seconds) {
            return;
        }
        effects.push(LauncherEffect::RecordLaunch {
            identifier: identifier.to_owned(),
            now_seconds,
        });
        effects.push(LauncherEffect::PersistUsage {
            text: self.usage.serialize(),
        });
        assert!(
            self.usage.record(identifier).is_some(),
            "the usage holds the record"
        );
        assert!(effects.len() >= 2, "the shell records and persists");
    }

    pub(crate) fn open_settings_pane(
        &mut self,
        path: String,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        assert!(
            path.starts_with('/'),
            "a settings pane has an absolute path"
        );
        self.record_usage(&path, environment, effects);
        self.hide(HideReason::OpenSettingsPane, environment, effects);
        self.reset_to_root(environment);
        effects.push(LauncherEffect::OpenSettingsPane { path });
        assert!(
            self.view == LauncherView::Root,
            "an action returns to the root view"
        );
    }

    pub(crate) fn open_application(
        &mut self,
        path: String,
        environment: &Environment,
        effects: &mut Vec<LauncherEffect>,
    ) {
        assert!(path.starts_with('/'), "an application has an absolute path");
        self.record_usage(&path, environment, effects);
        self.hide(HideReason::OpenApplication, environment, effects);
        self.reset_to_root(environment);
        effects.push(LauncherEffect::OpenApplication { path });
        assert!(
            self.view == LauncherView::Root,
            "an action returns to the root view"
        );
        assert!(
            self.query.is_empty(),
            "an opened application clears the query"
        );
    }
}
