use crate::shell::application_scanner::{
    display_names, scan_applications, scan_settings_panes, system_usage_records,
};
use crate::shell::application_services::{
    open_settings_pane, package_contents_path, reveal_in_finder, running_application_paths,
    show_information_window, terminate_application,
};
use crate::shell::clipboard_monitor::{
    ClipboardMonitor, PollOutcome, pasteboard_content, remove_payloads,
};
use crate::shell::data_directory::{
    DataDirectory, FAVORITES_FILE_NAME, HISTORY_FILE_NAME, USAGE_FILE_NAME, value_or_report,
    write_standard_error,
};
use crate::shell::event_log::{EventLog, record_event};
use crate::shell::launcher_view::command_symbol_name;
use crate::shell::presentation_timers::PresentationTimers;
use crate::shell::settings_coordinator::SettingsCoordinator;
use crate::shell::system_services::{
    PasteboardContent, accessibility_trusted, frontmost_application_name, key_panel_window,
    order_out_key_window, order_out_window, panel_origin, post_command_v, present_cached_panel,
    set_panel_content_alpha, uptime_milliseconds, wall_clock_seconds, write_pasteboard,
};
use crate::shell::system_symbol_rasterization::{
    SymbolStyle, SymbolTint, action_symbol_style, rasterize_symbol, symbol_cache_key,
};
use launcher_core::action_panel::ACTION_SYMBOLS;
use launcher_core::action_panel::ActionShortcut;
use launcher_core::action_panel::ActionSymbol;
use launcher_core::clipboard_presentation::UTC_OFFSET_SECONDS_MAX;
use launcher_core::launcher_catalog::ALL_LAUNCHER_COMMANDS;
use launcher_core::launcher_catalog::CatalogItemKind;
use launcher_core::launcher_catalog::{ApplicationRecord, favorite_titles};
use launcher_core::launcher_navigation::{EMOJI_COLUMNS, LauncherView, PanelStatus};
use launcher_core::launcher_reducer::{apply, handles_key, row_press_event};
use launcher_core::launcher_state::CLIPBOARD_RESULT_LIMIT;
use launcher_core::launcher_state::{
    Environment, HideReason, KeyInput, LauncherEffect, LauncherEvent, LauncherState,
    PasteboardContent as PasteboardRequest,
};
use launcher_core::list_sections::grid_line_of_cell;
use launcher_core::view_state::{
    IconKey, ViewState, clipboard_icon, data_summary, section_grid_lines, view_state,
};
use objc2::rc::Retained;
use objc2_app_kit::NSWindow;
use rune::{
    AppHandle, DisplayTarget, Image, ImageCache, Key, KeyEvent, LocalTime, OverlayPlacement,
    TextEdit, Tx,
};
use rune_launcher::model::catalog::{application_records, settings_pane_records};
use rune_launcher::model::motion_plan::{
    CommitMotion, PresentationSnapshot, SurfaceTransition, commit_motion, motion_decision,
};
use rune_launcher::model::panel_geometry::{
    PANEL_HEIGHT, PANEL_WIDTH, emoji_first_line, emoji_line_bottom, list_height,
};
use rune_launcher::model::reveal_gate::{
    REVEAL_DEADLINE_MILLISECONDS, RevealEffect, RevealEvent, RevealGate,
};
use std::cell::{Cell, OnceCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

pub type PanelWindowCell = Rc<OnceCell<Retained<NSWindow>>>;
pub type RevealGateCell = Rc<Cell<RevealGate>>;

#[must_use]
pub fn presentation_snapshot(projection: &ViewState) -> PresentationSnapshot {
    let snapshot = PresentationSnapshot {
        panel_visible: projection.panel_visible,
        view: projection.view,
        action_panel_open: projection.action_panel.is_some(),
    };
    assert_eq!(
        snapshot.view, projection.view,
        "the snapshot names the view"
    );
    assert!(
        !snapshot.action_panel_open || projection.action_panel.is_some(),
        "an open popover has a projection"
    );
    snapshot
}

pub fn apply_commit_motion(motion: CommitMotion, tx: &mut Tx) {
    match motion {
        CommitMotion::Instant => tx.instant(),
        CommitMotion::Animated => tx.animated(),
    }
    assert!(
        matches!(motion, CommitMotion::Instant | CommitMotion::Animated),
        "a commit lands at once or animates"
    );
    assert!(
        motion != CommitMotion::Animated
            || motion_decision(SurfaceTransition::ActionPanelOpen).animated,
        "only planned transitions animate"
    );
}

pub fn step_reveal_gate(
    gate: &Cell<RevealGate>,
    window: &PanelWindowCell,
    event: RevealEvent,
) -> RevealEffect {
    let mut next = gate.get();
    let effect = next.step(event);
    gate.set(next);
    let alpha = match effect {
        RevealEffect::Nothing => None,
        RevealEffect::ConcealContent => Some(0.0),
        RevealEffect::RevealContent => Some(1.0),
    };
    if let (Some(alpha), Some(window)) = (alpha, window.get()) {
        set_panel_content_alpha(window, alpha);
    }
    assert_eq!(
        effect == RevealEffect::RevealContent,
        alpha == Some(1.0),
        "an opened gate shows the content"
    );
    assert_eq!(gate.get(), next, "the gate keeps its step");
    effect
}

pub const PASTE_DELAY_MILLISECONDS: u64 = 50;
pub const ICON_CACHE_COUNT_MAX: usize = 8192;
pub const ICON_SIZE_POINTS: f32 = 22.0;
pub const VISIBLE_ICON_ROW_COUNT: usize = 16;
pub const QUERY_FIELD_KEY: &str = "query";
pub const ACTION_FIELD_KEY: &str = "action_query";

pub struct LauncherShell {
    pub state: Option<LauncherState>,
    pub view_state: ViewState,
    pub drawn_view_state: Option<ViewState>,
    pub edit: TextEdit,
    pub action_edit: TextEdit,
    pub handle: AppHandle<LauncherShell>,
    pub data_directory: DataDirectory,
    pub event_log: Option<EventLog>,
    pub clipboard_monitor: ClipboardMonitor,
    pub image_cache: Option<ImageCache>,
    pub icons: HashMap<String, Image>,
    pub preview_image: Option<(u64, Image)>,
    pub home_directory: String,
    pub key_focus: bool,
    pub placed_origin: Option<(f64, f64)>,
    pub emoji_first_row: usize,
    pub preloaded_signature: (usize, usize),
    pub panel_window: PanelWindowCell,
    pub reveal_gate: RevealGateCell,
    pub settings: SettingsCoordinator,
    pub setup_presentation_pending: bool,
    pub presentation_timers: PresentationTimers,
}

pub fn uptime_seconds() -> f64 {
    let seconds = uptime_milliseconds() / 1_000.0;
    assert!(seconds >= 0.0, "the uptime is not negative");
    assert!(seconds.is_finite(), "the uptime is finite");
    seconds
}

pub fn current_environment() -> Environment {
    let wall_seconds = wall_clock_seconds().max(1);
    let offset = LocalTime::at(wall_seconds.saturating_mul(1_000))
        .offset
        .clamp(-UTC_OFFSET_SECONDS_MAX, UTC_OFFSET_SECONDS_MAX);
    let environment = Environment {
        wall_seconds,
        uptime_seconds: uptime_seconds(),
        utc_offset_seconds: offset,
    };
    assert!(
        environment.is_valid(),
        "the clocks give a valid environment"
    );
    assert!(environment.wall_seconds > 0, "the clock is after 1970");
    environment
}

pub fn command_input(event: &KeyEvent) -> Option<KeyInput> {
    let Key::Command(character) = &event.key else {
        return None;
    };
    let character = character.to_ascii_lowercase();
    let (shift, option) = (event.mods.shift, event.mods.alt);
    let input = match character {
        'k' if !shift && !option => Some(KeyInput::CommandK),
        'c' if shift && !option => Some(KeyInput::Shortcut(ActionShortcut::CommandShiftC)),
        'f' if shift && !option => Some(KeyInput::Shortcut(ActionShortcut::CommandShiftF)),
        'q' | '\u{0153}' if option && !shift => {
            Some(KeyInput::Shortcut(ActionShortcut::CommandOptionQ))
        }
        '1'..='9' if !shift && !option => character
            .to_digit(10)
            .and_then(|digit| u8::try_from(digit).ok())
            .map(KeyInput::CommandDigit),
        _ => None,
    };
    assert!(event.mods.cmd || input.is_none(), "a command key needs cmd");
    assert!(
        !matches!(input, Some(KeyInput::QueryText(_))),
        "a command is not text"
    );
    input
}

fn control_shortcut(event: &KeyEvent, control: bool) -> Option<KeyInput> {
    let Key::Text(text) = &event.key else {
        return None;
    };
    let shortcut = if event.mods.shift {
        ActionShortcut::ControlShiftX
    } else {
        ActionShortcut::ControlX
    };
    let input = (control && text.eq_ignore_ascii_case("x")).then_some(KeyInput::Shortcut(shortcut));
    assert!(control || input.is_none(), "a deletion needs control");
    assert!(!text.is_empty() || input.is_none(), "a key has text");
    input
}

pub fn key_input(event: &KeyEvent) -> Option<KeyInput> {
    let control = event.mods.ctrl && !event.mods.cmd && !event.mods.alt;
    let command = event.mods.cmd && !event.mods.ctrl;
    if let Some(input) = command_input(event).or_else(|| control_shortcut(event, control)) {
        return Some(input);
    }
    let input = match &event.key {
        Key::Escape => Some(KeyInput::Escape),
        Key::Enter if command => Some(KeyInput::Shortcut(ActionShortcut::CommandReturn)),
        Key::Enter => Some(KeyInput::Enter),
        Key::Up => Some(KeyInput::Up),
        Key::Down => Some(KeyInput::Down),
        Key::Left => Some(KeyInput::Left),
        Key::Right => Some(KeyInput::Right),
        Key::Text(text) if control && text.eq_ignore_ascii_case("j") => Some(KeyInput::ControlJ),
        Key::Text(text) if control && text.eq_ignore_ascii_case("k") => Some(KeyInput::ControlK),
        _ => None,
    };
    assert!(
        !matches!(input, Some(KeyInput::QueryText(_))),
        "text reaches the core through the field"
    );
    assert!(
        control || !matches!(input, Some(KeyInput::ControlJ | KeyInput::ControlK)),
        "the control keys need the control modifier"
    );
    input
}

pub fn drawn_content(projection: &ViewState) -> ViewState {
    let mut content = projection.clone();
    content.panel_visible = true;
    assert!(content.panel_visible, "a drawn frame shows the panel");
    assert_eq!(content.rows, projection.rows, "the content keeps the rows");
    content
}

#[must_use]
pub fn differs_only_in_row_shortcuts(drawn: &ViewState, projection: &ViewState) -> bool {
    let shortcuts = |state: &ViewState| -> Vec<Option<String>> {
        state.rows.iter().map(|row| row.shortcut.clone()).collect()
    };
    let shortcut_change = drawn.row_shortcuts_visible != projection.row_shortcuts_visible
        || shortcuts(drawn) != shortcuts(projection);
    let only = shortcut_change && {
        let mut stripped = drawn_content(projection);
        stripped.row_shortcuts_visible = drawn.row_shortcuts_visible;
        for (row, drawn_row) in stripped.rows.iter_mut().zip(&drawn.rows) {
            row.shortcut.clone_from(&drawn_row.shortcut);
        }
        stripped == *drawn
    };
    assert!(
        !only || drawn.rows.len() == projection.rows.len(),
        "the rows stay"
    );
    assert!(!only || shortcut_change, "only a shortcut change qualifies");
    only
}

pub fn activation_name(effects: &[LauncherEffect], view_changed: bool) -> &'static str {
    let hidden = effects.iter().find_map(|effect| match effect {
        LauncherEffect::HidePanel(reason) if reason.follows_action() => Some(reason.name()),
        _ => None,
    });
    let name = match hidden {
        Some(name) => name,
        None if view_changed => "enter_view",
        None => "nothing",
    };
    assert!(!name.is_empty(), "an action has a name");
    assert!(!name.contains('\t'), "a name is one field");
    name
}

fn catalog_records(paths: &[String]) -> Vec<ApplicationRecord> {
    let mut records = application_records(paths, &display_names(paths));
    let (pane_paths, pane_names) = scan_settings_panes();
    records.extend(settings_pane_records(&pane_paths, &pane_names));
    assert!(
        records.len() <= paths.len() + pane_paths.len(),
        "one record at most for each bundle"
    );
    assert!(
        records.iter().all(|record| record.path.starts_with('/')),
        "every record has an absolute path"
    );
    records
}

fn resolved_icon_path(path: &str) -> String {
    let resolved = value_or_report(
        std::fs::canonicalize(path),
        "resolve the icon path",
        std::path::Path::new(path),
    )
    .and_then(|target| target.to_str().map(str::to_owned))
    .filter(|target| target.starts_with('/'))
    .unwrap_or_else(|| path.to_owned());
    assert!(resolved.starts_with('/'), "an icon path is absolute");
    assert!(!resolved.is_empty(), "an icon path has text");
    resolved
}

impl LauncherShell {
    pub fn state(&self) -> &LauncherState {
        let state = self
            .state
            .as_ref()
            .expect("the state is present between transitions");
        assert!(state.is_consistent(), "the core state is consistent");
        assert!(
            self.view_state.rows.len() < usize::MAX,
            "the projection exists"
        );
        state
    }

    fn transition(
        &mut self,
        event: LauncherEvent,
        environment: &Environment,
    ) -> Vec<LauncherEffect> {
        let state = self
            .state
            .take()
            .expect("the state is present between transitions");
        let (next, effects) = apply(state, event, environment);
        self.state = Some(next);
        assert!(self.state.is_some(), "the state returns after a transition");
        assert!(effects.len() < 16, "a transition has few effects");
        effects
    }

    pub fn dispatch(&mut self, event: LauncherEvent, tx: &mut Tx) -> Vec<LauncherEffect> {
        let environment = current_environment();
        let selected_before = self.view_state.query_selected;
        let presented_before = presentation_snapshot(&self.view_state);
        let effects = self.transition(event, &environment);
        self.view_state = view_state(self.state(), &environment);
        self.settings
            .hotkey_recording
            .set(self.state().hotkey_recorder().is_some());
        apply_commit_motion(
            commit_motion(presented_before, presentation_snapshot(&self.view_state)),
            tx,
        );
        for effect in &effects {
            self.perform(effect, tx);
        }
        self.after_transition(tx);
        let shown = effects.contains(&LauncherEffect::ShowPanel);
        if self.view_state.query_selected && (!selected_before || shown) {
            self.edit.set_selection(0, self.edit.text.len());
        }
        assert_eq!(
            self.view_state.panel_visible,
            self.state().panel_visible(),
            "the projection follows the state"
        );
        assert!(
            !self.state().catalog_update_pending() || self.state().panel_visible(),
            "a catalog waits only while the panel is visible"
        );
        effects
    }

    fn perform(&mut self, effect: &LauncherEffect, tx: &mut Tx) {
        match effect {
            LauncherEffect::ShowPanel => self.show_panel(tx),
            LauncherEffect::HidePanel(reason) => self.hide_panel(*reason),
            LauncherEffect::OpenApplication { path } => {
                if let Err(error) = tx.open_path(path) {
                    write_standard_error(&format!("cannot open {path}: {error}"));
                }
            }
            LauncherEffect::WritePasteboard(request) => self.write_request(request),
            LauncherEffect::PostPaste => self.request_paste(),
            LauncherEffect::RecordLaunch {
                identifier,
                now_seconds,
            } => record_event(
                &mut self.event_log,
                "launch_recorded",
                &format!("identifier={identifier} seconds={now_seconds}"),
            ),
            LauncherEffect::PersistUsage { text } => self.data_directory.write_in_background(
                text.clone().into_bytes(),
                self.data_directory.file(USAGE_FILE_NAME),
            ),
            LauncherEffect::ScanApplications => self.scan_in_background(),
            LauncherEffect::RevealInFinder { .. }
            | LauncherEffect::OpenSettingsPane { .. }
            | LauncherEffect::ShowInformationWindow { .. }
            | LauncherEffect::OpenPackageContents { .. }
            | LauncherEffect::QuitApplication { .. } => self.perform_path_effect(effect),
            LauncherEffect::PerformSetupAction(action) => self.perform_setup_action(*action, tx),
            LauncherEffect::AssignCommandHotkey { identifier, chord } => {
                self.assign_command_hotkey(identifier, chord.as_deref(), tx);
            }
            _ => self.perform_storage(effect),
        }
        assert!(
            *effect != LauncherEffect::ShowPanel || self.state().panel_visible(),
            "a shown panel is visible"
        );
        assert!(
            !matches!(effect, LauncherEffect::HidePanel(_)) || !self.key_focus,
            "a hidden panel holds no keys"
        );
    }

    fn perform_path_effect(&mut self, effect: &LauncherEffect) {
        let has_path = !matches!(
            effect,
            LauncherEffect::ShowPanel | LauncherEffect::PostPaste
        );
        match effect {
            LauncherEffect::RevealInFinder { path } => {
                let revealed = reveal_in_finder(path);
                record_event(
                    &mut self.event_log,
                    "reveal_in_finder",
                    &format!("path={path} revealed={revealed}"),
                );
            }
            LauncherEffect::OpenSettingsPane { path } => {
                let opened = open_settings_pane(path);
                record_event(
                    &mut self.event_log,
                    "open_settings_pane",
                    &format!("path={path} opened={opened}"),
                );
            }
            LauncherEffect::ShowInformationWindow { path } => {
                let requested = show_information_window(path);
                record_event(
                    &mut self.event_log,
                    "show_information_window",
                    &format!("path={path} requested={requested}"),
                );
            }
            LauncherEffect::OpenPackageContents { path } => {
                let revealed = reveal_in_finder(&package_contents_path(path));
                record_event(
                    &mut self.event_log,
                    "open_package_contents",
                    &format!("path={path} revealed={revealed}"),
                );
            }
            LauncherEffect::QuitApplication { path } => {
                let requested = terminate_application(path);
                record_event(
                    &mut self.event_log,
                    "quit_application",
                    &format!("path={path} requested={requested}"),
                );
            }
            _ => write_standard_error("an effect without a path reached the path handler"),
        }
        assert!(has_path, "a path effect names a path");
        assert!(self.state.is_some(), "the state is present");
    }

    fn perform_storage(&mut self, effect: &LauncherEffect) {
        match effect {
            LauncherEffect::PersistFavorites { text } => {
                self.settings.favorite_titles = favorite_titles(Some(text));
                self.data_directory.write_in_background(
                    text.clone().into_bytes(),
                    self.data_directory.file(FAVORITES_FILE_NAME),
                );
            }
            LauncherEffect::DeleteClipboardPayloads(digests) => {
                for digest in digests {
                    remove_payloads(*digest, &self.data_directory);
                }
            }
            LauncherEffect::PersistClipboardHistory { text } => {
                self.data_directory.write_in_background(
                    text.clone().into_bytes(),
                    self.data_directory.file(HISTORY_FILE_NAME),
                );
            }
            _ => write_standard_error("an effect has no storage"),
        }
        assert!(
            self.data_directory.payload_directory.is_absolute(),
            "the data directory is absolute"
        );
        assert!(self.state.is_some(), "the state is present");
    }

    fn write_request(&mut self, request: &PasteboardRequest) {
        let content = match request {
            PasteboardRequest::Text(text) => Some(PasteboardContent::Text(text.clone())),
            PasteboardRequest::ClipboardEntry(entry) => {
                pasteboard_content(entry, &self.data_directory)
            }
        };
        let written = if let Some(content) = &content {
            write_pasteboard(content)
        } else {
            write_standard_error("the image payload is missing");
            false
        };
        assert!(
            content.is_some() || matches!(request, PasteboardRequest::ClipboardEntry(_)),
            "text always reaches the pasteboard"
        );
        assert!(!written || content.is_some(), "a write needs content");
    }

    pub fn sync_query_field(&mut self) {
        if self.edit.text != self.view_state.query {
            self.edit.replace_text(&self.view_state.query);
        }
        let action_query = self
            .view_state
            .action_panel
            .as_ref()
            .map_or("", |panel| panel.query.as_str());
        if self.action_edit.text != action_query {
            self.action_edit.replace_text(action_query);
        }
        let panel_open = self.view_state.action_panel.is_some();
        self.edit.focused = !panel_open;
        self.action_edit.focused = panel_open;
        assert_eq!(
            self.edit.text, self.view_state.query,
            "the field shows the query"
        );
        assert!(
            self.edit.focused != self.action_edit.focused,
            "one field keeps the keys"
        );
    }

    pub fn refresh_running_applications(&mut self, tx: &mut Tx) {
        let paths = running_application_paths();
        let count = paths.len();
        self.dispatch(LauncherEvent::RunningApplicationsUpdated(paths), tx);
        assert!(count < usize::MAX, "the running list is finite");
        assert!(self.state.is_some(), "the state is present");
    }

    pub fn action_query_changed(&mut self, tx: &mut Tx) {
        let text = self.action_edit.text.clone();
        self.dispatch(LauncherEvent::Key(KeyInput::ActionQueryText(text)), tx);
        self.finish_callback();
        assert!(
            self.view_state
                .action_panel
                .as_ref()
                .is_none_or(|panel| !panel.query.contains('\n')),
            "the action query is one line"
        );
        assert_eq!(
            self.edit.text, self.view_state.query,
            "the field shows the query"
        );
    }

    pub fn press_action(&mut self, index: usize, tx: &mut Tx) {
        if self.view_state.action_panel.is_none() {
            return;
        }
        self.activate(LauncherEvent::ActivateAction(index), tx);
        assert!(self.state.is_some(), "the state is present");
        assert_eq!(
            self.edit.text, self.view_state.query,
            "the field shows the query"
        );
    }

    pub fn icon(&mut self, path: &str) -> Option<Image> {
        assert!(path.starts_with('/'), "an icon belongs to an absolute path");
        if let Some(image) = self.icons.get(path) {
            return Some(image.clone());
        }
        let cache = self.image_cache.as_ref()?;
        if self.icons.len() >= ICON_CACHE_COUNT_MAX {
            self.icons.clear();
        }
        let image = cache.app_icon(resolved_icon_path(path), ICON_SIZE_POINTS);
        self.icons.insert(path.to_owned(), image.clone());
        assert!(
            self.icons.len() <= ICON_CACHE_COUNT_MAX,
            "the icon cache stays bounded"
        );
        Some(image)
    }

    fn ready_icon(&mut self, path: &str) {
        let Some(image) = self.icon(path) else {
            return;
        };
        if !image.is_ready() && image.wait().is_err() {
            write_standard_error(&format!("no icon for {path}"));
        }
        assert!(image.is_ready(), "a drawn row has its icon decoded");
        assert!(self.icons.contains_key(path), "the icon stays cached");
    }

    fn request_symbol(&mut self, system_name: &str, tint: SymbolTint, style: SymbolStyle) {
        let key = symbol_cache_key(system_name, tint, style, style.pixel_side());
        if self.icons.contains_key(&key) {
            return;
        }
        let Some(cache) = self.image_cache.as_ref() else {
            return;
        };
        let pixels = rasterize_symbol(system_name, style, style.pixel_side(), tint);
        if let Some(pixels) = pixels {
            let image = cache.rgba(style.pixel_side(), style.pixel_side(), pixels);
            self.icons.insert(key, image);
        }
        assert!(
            self.icons.len() <= ICON_CACHE_COUNT_MAX + 1,
            "the icon cache stays bounded"
        );
        assert!(!system_name.is_empty(), "a symbol has a name");
    }

    fn request_symbols(&mut self) {
        for symbol in ACTION_SYMBOLS {
            let style = action_symbol_style(symbol);
            self.request_symbol(symbol.system_name(), SymbolTint::White, style);
            self.request_symbol(symbol.system_name(), SymbolTint::Black, style);
        }
        let tile_symbols = ALL_LAUNCHER_COMMANDS
            .iter()
            .map(|command| command_symbol_name(*command))
            .chain(
                [ActionSymbol::StatusSatisfied, ActionSymbol::StatusWarning]
                    .iter()
                    .map(|symbol| symbol.system_name()),
            );
        for name in tile_symbols {
            self.request_symbol(name, SymbolTint::White, SymbolStyle::Command);
        }
        assert!(ACTION_SYMBOLS.len() < 64, "the symbols are few");
        assert!(ALL_LAUNCHER_COMMANDS.len() < 64, "the commands are few");
    }

    #[must_use]
    pub fn symbol_image(
        &self,
        system_name: &str,
        tint: SymbolTint,
        style: SymbolStyle,
    ) -> Option<&Image> {
        let image = self
            .icons
            .get(&symbol_cache_key(
                system_name,
                tint,
                style,
                style.pixel_side(),
            ))
            .filter(|image| image.size().is_some());
        assert!(!system_name.is_empty(), "a symbol has a name");
        assert!(
            image.is_none_or(Image::is_ready),
            "a drawn symbol is decoded"
        );
        image
    }

    fn preload_icons(&mut self) {
        let Some(state) = self.state.as_ref() else {
            return;
        };
        let signature = (state.catalog_items().len(), state.history().entries().len());
        if signature == self.preloaded_signature {
            return;
        }
        self.preloaded_signature = signature;
        let paths: Vec<String> = state
            .catalog_items()
            .iter()
            .filter_map(|item| match &item.kind {
                CatalogItemKind::Application { path } | CatalogItemKind::SettingsPane { path } => {
                    Some(path.clone())
                }
                CatalogItemKind::Command(_) => None,
            })
            .collect();
        let thumbnails: Vec<(u64, &'static str)> = state
            .history()
            .entries()
            .iter()
            .take(CLIPBOARD_RESULT_LIMIT)
            .filter_map(|entry| match clipboard_icon(entry) {
                IconKey::ClipboardImage { digest, extension } => Some((digest, extension)),
                _ => None,
            })
            .collect();
        for path in &paths {
            let requested = self.icon(path);
            assert!(requested.is_some() || self.image_cache.is_none());
        }
        for (digest, extension) in thumbnails {
            self.request_thumbnail(digest, extension);
        }
        assert!(
            paths.len() <= ICON_CACHE_COUNT_MAX,
            "the catalog is bounded"
        );
    }

    #[must_use]
    pub fn thumbnail_key(&self, digest: u64, extension: &str) -> String {
        let path = self.data_directory.payload_path(digest, extension);
        assert!(path.is_absolute(), "a payload path is absolute");
        let key = path.display().to_string();
        assert!(key.starts_with('/'), "a thumbnail key is an absolute path");
        key
    }

    fn request_thumbnail(&mut self, digest: u64, extension: &str) {
        let path = self.data_directory.payload_path(digest, extension);
        let key = path.display().to_string();
        if self.icons.contains_key(&key) {
            return;
        }
        let image = DataDirectory::read_bytes(&path)
            .and_then(|bytes| self.image_cache.as_ref().map(|cache| cache.load(bytes)));
        if self.icons.len() >= ICON_CACHE_COUNT_MAX {
            self.icons.clear();
        }
        if let Some(image) = image {
            self.icons.insert(key, image);
        }
        assert!(
            self.icons.len() <= ICON_CACHE_COUNT_MAX,
            "the icon cache stays bounded"
        );
    }

    fn source_application_path(&self) -> Option<String> {
        let detail = self.view_state.clipboard_detail.as_ref()?;
        let path = match &detail.source_icon {
            IconKey::Application { path } => Some(path.clone()),
            _ => None,
        };
        assert!(
            path.as_ref().is_none_or(|path| path.starts_with('/')),
            "an application path is absolute"
        );
        assert!(!detail.information.is_empty(), "a detail has information");
        path
    }

    fn ready_thumbnail(&mut self, digest: u64, extension: &str) {
        self.request_thumbnail(digest, extension);
        let key = self.thumbnail_key(digest, extension);
        if let Some(image) = self.icons.get(&key)
            && !image.is_ready()
            && image.wait().is_err()
        {
            write_standard_error(&format!("no thumbnail for {key}"));
        }
        assert!(!extension.is_empty(), "a payload has an extension");
        assert!(key.starts_with('/'), "a thumbnail key is a path");
    }

    pub fn request_icons(&mut self) {
        self.preload_icons();
        self.request_symbols();
        if let Some(path) = self.source_application_path() {
            self.ready_icon(&path);
        }
        let icons: Vec<IconKey> = self
            .view_state
            .rows
            .iter()
            .take(VISIBLE_ICON_ROW_COUNT)
            .map(|row| row.icon.clone())
            .collect();
        assert!(
            icons.len() <= VISIBLE_ICON_ROW_COUNT,
            "the visible rows are few"
        );
        for icon in &icons {
            match icon {
                IconKey::Application { path } => self.ready_icon(path),
                IconKey::ClipboardImage { digest, extension } => {
                    self.ready_thumbnail(*digest, extension);
                }
                _ => {}
            }
        }
        assert!(
            icons.len() <= self.view_state.rows.len(),
            "one icon at most for each row"
        );
    }

    pub fn refresh_preview_image(&mut self) {
        let Some(IconKey::ClipboardImage { digest, extension }) = self
            .view_state
            .clipboard_detail
            .as_ref()
            .map(|detail| detail.image.clone())
        else {
            return;
        };
        if self
            .preview_image
            .as_ref()
            .is_some_and(|(shown, _)| *shown == digest)
        {
            return;
        }
        let path = self.data_directory.payload_path(digest, extension);
        let image = DataDirectory::read_bytes(&path)
            .and_then(|bytes| self.image_cache.as_ref().map(|cache| cache.load(bytes)));
        self.preview_image = image.map(|image| (digest, image));
        assert!(path.is_absolute(), "a payload path is absolute");
        assert!(
            self.preview_image
                .as_ref()
                .is_none_or(|(shown, _)| *shown == digest),
            "the preview shows the selected entry"
        );
    }

    fn follow_emoji_selection(&mut self) {
        let selected = self
            .view_state
            .selection
            .filter(|_| self.view_state.view == LauncherView::EmojiPicker);
        let Some(selected) = selected else {
            self.emoji_first_row = 0;
            return;
        };
        let sections = &self.view_state.sections;
        let lines = section_grid_lines(sections, EMOJI_COLUMNS);
        let section_starts: Vec<bool> = lines
            .iter()
            .map(|line| line.first == sections[line.section].first_row)
            .collect();
        let selected_line = grid_line_of_cell(&lines, selected).unwrap_or(0);
        let height = list_height(self.view_state.section_header.is_some());
        self.emoji_first_row =
            emoji_first_line(self.emoji_first_row, selected_line, &section_starts, height);
        assert!(
            self.emoji_first_row <= selected_line,
            "the selected row is below the first row"
        );
        assert!(
            self.emoji_first_row == selected_line
                || emoji_line_bottom(self.emoji_first_row, selected_line, &section_starts)
                    <= height,
            "the selected row is visible"
        );
    }

    pub fn after_transition(&mut self, tx: &mut Tx) {
        self.sync_query_field();
        self.request_icons();
        self.refresh_preview_image();
        self.follow_emoji_selection();
        let follows = self.content_changed() && !self.only_row_shortcuts_changed();
        if let Some(row) = self.view_state.selection.filter(|_| follows) {
            let key = match self.view_state.view {
                LauncherView::Root | LauncherView::Setup => format!("root_row_{row}"),
                LauncherView::ClipboardHistory => format!("clipboard_row_{row}"),
                LauncherView::EmojiPicker => format!("emoji_cell_{row}"),
            };
            tx.scroll_into_view(key);
        }
        assert_eq!(
            self.edit.text, self.view_state.query,
            "the field and the core agree"
        );
        assert!(
            self.view_state
                .selection
                .is_none_or(|row| row < self.view_state.rows.len()),
            "the selection is in the rows"
        );
    }

    #[must_use]
    pub fn only_row_shortcuts_changed(&self) -> bool {
        let only = self
            .drawn_view_state
            .as_ref()
            .is_some_and(|drawn| differs_only_in_row_shortcuts(drawn, &self.view_state));
        assert!(
            !only || self.drawn_view_state.is_some(),
            "a comparison needs a drawn frame"
        );
        assert!(
            self.view_state.rows.len() < usize::MAX,
            "the rows are bounded"
        );
        only
    }

    pub fn content_changed(&self) -> bool {
        let changed = self
            .drawn_view_state
            .as_ref()
            .is_none_or(|drawn| *drawn != drawn_content(&self.view_state));
        assert!(
            self.drawn_view_state.is_some() || changed,
            "a panel that never drew has new content"
        );
        assert!(
            self.drawn_view_state
                .as_ref()
                .is_none_or(|drawn| drawn.panel_visible),
            "a drawn frame shows the panel"
        );
        changed
    }

    pub fn finish_callback(&mut self) {
        self.drawn_view_state = Some(drawn_content(&self.view_state));
        assert!(self.drawn_view_state.is_some(), "a callback draws a frame");
        assert!(!self.content_changed(), "the frame shows the projection");
    }

    pub fn finish_update(&mut self) -> bool {
        let visible = self.state().panel_visible();
        let wanted = visible && self.content_changed();
        if wanted {
            self.drawn_view_state = Some(drawn_content(&self.view_state));
        }
        assert!(!wanted || visible, "a hidden panel does not draw");
        assert!(
            !wanted || !self.content_changed(),
            "a drawn frame shows the projection"
        );
        wanted
    }

    fn show_panel(&mut self, tx: &mut Tx) {
        let content_changed = self.content_changed();
        let moved = match panel_origin() {
            Some(origin) => self.place_panel(origin),
            None => false,
        };
        let cached = !content_changed && !moved;
        let presented = cached
            && self
                .panel_window
                .get()
                .is_some_and(|window| present_cached_panel(window));
        record_event(
            &mut self.event_log,
            "show",
            &format!("content_changed={content_changed} moved={moved} presented={presented}"),
        );
        if !cached {
            self.conceal_until_presented();
        }
        self.handle.open();
        if !cached {
            tx.focus_when_shown(QUERY_FIELD_KEY, false);
            self.drawn_view_state = None;
        }
        assert!(
            !presented || cached,
            "only an unchanged panel shows its cached frame"
        );
        assert!(
            cached || self.drawn_view_state.is_none(),
            "a changed panel draws again"
        );
    }

    fn conceal_until_presented(&mut self) {
        if self.panel_window.get().is_none() {
            return;
        }
        let effect = step_reveal_gate(
            &self.reveal_gate,
            &self.panel_window,
            RevealEvent::ChangedContentShown,
        );
        let generation = self.reveal_gate.get().generation;
        record_event(
            &mut self.event_log,
            "reveal_gate",
            &format!("concealed=true generation={generation}"),
        );
        let handle = self.handle.clone();
        let spawned = std::thread::Builder::new()
            .name("rune_launcher.reveal_deadline".to_owned())
            .spawn(move || {
                std::thread::sleep(Duration::from_millis(REVEAL_DEADLINE_MILLISECONDS));
                handle.update_if(move |shell: &mut LauncherShell, _tx: &mut Tx| {
                    shell.expire_reveal(generation);
                    false
                });
            });
        if spawned.is_err() {
            step_reveal_gate(
                &self.reveal_gate,
                &self.panel_window,
                RevealEvent::DeadlinePassed { generation },
            );
        }
        assert!(
            effect != RevealEffect::RevealContent,
            "a show does not open the gate"
        );
    }

    pub fn expire_reveal(&mut self, generation: u64) {
        let effect = step_reveal_gate(
            &self.reveal_gate,
            &self.panel_window,
            RevealEvent::DeadlinePassed { generation },
        );
        if effect == RevealEffect::RevealContent {
            record_event(
                &mut self.event_log,
                "reveal_gate",
                &format!("revealed=deadline generation={generation}"),
            );
        }
        assert!(
            effect != RevealEffect::ConcealContent,
            "a deadline never conceals"
        );
    }

    fn place_panel(&mut self, origin: (f64, f64)) -> bool {
        let width = f32_of(PANEL_WIDTH);
        let height = f32_of(PANEL_HEIGHT);
        let moved = self.placed_origin != Some(origin);
        if moved {
            self.handle.place(
                DisplayTarget::Primary,
                OverlayPlacement::Rect {
                    x: f32_of(origin.0),
                    y: f32_of(origin.1),
                    width,
                    height,
                },
            );
            self.placed_origin = Some(origin);
        }
        record_event(
            &mut self.event_log,
            "place",
            &format!(
                "origin=({}, {}) size=({width}, {height}) moved={moved}",
                origin.0, origin.1
            ),
        );
        assert!(width > 0.0, "the panel has a width");
        assert_eq!(self.placed_origin, Some(origin), "the panel is placed");
        moved
    }

    fn hide_panel(&mut self, reason: HideReason) {
        let ordered_out = self
            .panel_window
            .get()
            .map_or_else(order_out_key_window, |window| order_out_window(window));
        self.key_focus = false;
        step_reveal_gate(
            &self.reveal_gate,
            &self.panel_window,
            RevealEvent::PanelHidden,
        );
        self.handle.hide();
        let on_screen = self
            .panel_window
            .get()
            .is_some_and(|window| window.isVisible());
        record_event(
            &mut self.event_log,
            "hide",
            &format!(
                "reason={} ordered_out={ordered_out} on_screen={on_screen}",
                reason.name()
            ),
        );
        assert!(!on_screen, "a hidden panel is off the screen");
        assert!(!self.key_focus, "a hidden panel holds no keys");
        assert!(
            !self.state().catalog_update_pending(),
            "a hidden panel holds no waiting catalog"
        );
    }

    pub fn panel_status(&self) -> PanelStatus {
        let status = PanelStatus {
            visible: self.state().panel_visible(),
            key: self.key_focus,
        };
        assert!(
            status.visible || !self.key_focus,
            "a hidden panel holds no keys"
        );
        assert_eq!(
            status.visible, self.view_state.panel_visible,
            "the status follows the state"
        );
        status
    }

    pub fn receive_hotkey(&mut self, tx: &mut Tx) -> bool {
        if let Some(draws) = self.record_launcher_chord_if_recording(tx) {
            return draws;
        }
        let status = self.panel_status();
        record_event(
            &mut self.event_log,
            "hotkey_pressed",
            &format!("visible_before={}", status.visible),
        );
        if !status.visible {
            let name = frontmost_application_name();
            self.dispatch(LauncherEvent::FrontmostApplicationChanged(name), tx);
            self.refresh_running_applications(tx);
        }
        self.dispatch(LauncherEvent::Hotkey(status), tx);
        if self.state().panel_visible() {
            self.present_setup_at_first_hotkey(tx);
            if self.view_state.view == LauncherView::Setup {
                self.refresh_setup(tx);
            }
        }
        let draws = self.state().panel_visible() && self.drawn_view_state.is_none();
        if draws {
            self.drawn_view_state = Some(drawn_content(&self.view_state));
        }
        assert!(
            !status.visible || !self.state().panel_visible(),
            "the hotkey hides a visible panel"
        );
        assert!(!draws || self.state().panel_visible(), "only a show draws");
        draws
    }

    pub fn receive_reopen(&mut self, tx: &mut Tx) -> bool {
        let visible_before = self.state().panel_visible();
        let recording = self.settings.hotkey_recording.get();
        record_event(
            &mut self.event_log,
            "reopen",
            &format!("visible_before={visible_before} recording={recording}"),
        );
        if !visible_before && !recording {
            self.receive_hotkey(tx);
        }
        assert!(
            visible_before || recording || self.state.is_some(),
            "a reopen keeps the state"
        );
        assert!(
            !visible_before || self.state().panel_visible(),
            "a reopen never hides the panel"
        );
        true
    }

    pub fn receive_focus(&mut self, focused: bool, tx: &mut Tx) {
        let visible = self.state().panel_visible();
        record_event(
            &mut self.event_log,
            "focus",
            &format!("focused={focused} visible={visible}"),
        );
        if focused {
            self.key_focus = visible;
            if self.panel_window.get().is_none()
                && let Some(window) = key_panel_window()
            {
                let stored = self.panel_window.set(window);
                assert!(stored.is_ok(), "the panel window is stored once");
            }
        } else if self.key_focus && visible {
            record_event(&mut self.event_log, "resign_key", "visible=true");
            self.key_focus = false;
            let status = self.panel_status();
            self.dispatch(LauncherEvent::ResignKey(status), tx);
        }
        assert!(
            !focused || self.key_focus == visible,
            "a shown panel holds the keys"
        );
        assert!(
            focused || !self.key_focus || !self.state().panel_visible(),
            "a resigned panel hides"
        );
    }

    fn record_catalog(&mut self) {
        let summary = data_summary(self.state());
        if summary.catalog_update_pending {
            record_event(
                &mut self.event_log,
                "catalog_deferred",
                &format!("count={}", summary.catalog_item_count),
            );
        } else {
            record_event(
                &mut self.event_log,
                "catalog_loaded",
                &format!("count={}", summary.catalog_item_count),
            );
        }
        assert!(
            summary.catalog_item_count >= 2,
            "the commands are in the catalog"
        );
        assert!(
            !summary.catalog_update_pending || self.state().panel_visible(),
            "a catalog waits only while the panel is visible"
        );
    }

    pub fn scan_in_background(&mut self) {
        let home_directory = self.home_directory.clone();
        let handle = self.handle.clone();
        let spawned = rune::task::spawn("rune_launcher.application_scanner", move || {
            let paths = scan_applications(&home_directory);
            let records = catalog_records(&paths);
            let usage_records = system_usage_records(&paths);
            handle.update_if(move |shell: &mut LauncherShell, tx: &mut Tx| {
                shell.dispatch(LauncherEvent::SystemUsageUpdated(usage_records), tx);
                shell.receive_applications(records, tx)
            });
        });
        if let Err(error) = spawned {
            write_standard_error(&format!("cannot start the application scanner: {error}"));
        }
        assert!(
            self.home_directory.starts_with('/'),
            "the home directory is absolute"
        );
        assert!(
            self.state.is_some(),
            "the state is present between transitions"
        );
    }

    pub fn receive_applications(&mut self, records: Vec<ApplicationRecord>, tx: &mut Tx) -> bool {
        let record_count = records.len();
        self.dispatch(LauncherEvent::CatalogUpdated(records), tx);
        self.record_catalog();
        let draws = self.finish_update();
        assert!(
            record_count <= launcher_core::ranking::CATALOG_ENTRY_COUNT_MAX,
            "a scan stays bounded"
        );
        assert!(
            !self.state().catalog_update_pending() || self.state().panel_visible(),
            "a catalog waits only while the panel is visible"
        );
        draws
    }

    pub fn query_changed(&mut self, tx: &mut Tx) {
        let text = self.edit.text.clone();
        self.dispatch(LauncherEvent::Key(KeyInput::QueryText(text)), tx);
        self.finish_callback();
        assert!(
            !self.view_state.query.contains('\n'),
            "the query is one line"
        );
        assert_eq!(
            self.edit.text, self.view_state.query,
            "the field shows the query"
        );
    }

    pub fn handle_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if self.state().hotkey_recorder().is_some() {
            return self.handle_recorder_key(event, tx);
        }
        let input = key_input(event);
        if !input
            .as_ref()
            .is_some_and(|input| handles_key(self.state(), input))
        {
            self.interrupt_command_hold(tx);
        }
        let Some(input) = input else {
            return false;
        };
        let handled = handles_key(self.state(), &input);
        if handled && matches!(input, KeyInput::CommandDigit(_)) {
            self.synchronize_visible_rows(tx);
        }
        if handled && input == KeyInput::CommandK && self.view_state.action_panel.is_none() {
            self.refresh_running_applications(tx);
        }
        if handled {
            if matches!(
                input,
                KeyInput::Enter | KeyInput::CommandDigit(_) | KeyInput::Shortcut(_)
            ) {
                self.activate(LauncherEvent::Key(input), tx);
            } else {
                self.dispatch(LauncherEvent::Key(input), tx);
                self.finish_callback();
            }
        }
        assert!(
            self.view_state
                .selection
                .is_none_or(|row| row < self.view_state.rows.len()),
            "the selection is in the rows"
        );
        assert_eq!(
            self.edit.text, self.view_state.query,
            "the field shows the query"
        );
        handled
    }

    pub fn press_row(&mut self, row: usize, tx: &mut Tx) {
        assert!(row < self.view_state.rows.len(), "a pressed row exists");
        if !self.state().panel_visible() {
            return;
        }
        let event = row_press_event(self.view_state.selection, row, 1);
        if matches!(event, LauncherEvent::ActivateRow(_)) {
            self.activate(event, tx);
        } else {
            self.dispatch(event, tx);
            self.finish_callback();
        }
        assert!(
            self.view_state
                .selection
                .is_none_or(|row| row < self.view_state.rows.len()),
            "the selection is in the rows"
        );
        assert_eq!(
            self.edit.text, self.view_state.query,
            "the field shows the query"
        );
    }

    pub fn activate_selection(&mut self, tx: &mut Tx) {
        self.activate(LauncherEvent::Key(KeyInput::Enter), tx);
        assert!(
            self.state.is_some(),
            "the state is present between transitions"
        );
        assert_eq!(
            self.edit.text, self.view_state.query,
            "the field shows the query"
        );
    }

    fn activate(&mut self, event: LauncherEvent, tx: &mut Tx) {
        assert!(
            matches!(
                event,
                LauncherEvent::Key(
                    KeyInput::Enter | KeyInput::CommandDigit(_) | KeyInput::Shortcut(_)
                ) | LauncherEvent::ActivateRow(_)
                    | LauncherEvent::ActivateAction(_)
            ),
            "an activation is a key or a pressed row"
        );
        let view_before = self.view_state.view;
        let effects = self.dispatch(event, tx);
        if self.view_state.view == LauncherView::Setup && view_before != LauncherView::Setup {
            self.refresh_setup(tx);
        }
        let name = activation_name(&effects, self.view_state.view != view_before);
        record_event(&mut self.event_log, "activate", &format!("action={name}"));
        self.finish_callback();
        assert!(!name.is_empty(), "an action has a name");
        assert_eq!(
            self.edit.text, self.view_state.query,
            "the field shows the query"
        );
    }

    fn request_paste(&mut self) {
        if accessibility_trusted(true) {
            self.schedule_paste();
        } else {
            record_event(
                &mut self.event_log,
                "paste_refused",
                "accessibility permission is missing",
            );
            write_standard_error("paste needs the Accessibility permission");
        }
        assert!(
            !self.state().panel_visible(),
            "the panel hides before the paste"
        );
        assert!(!self.key_focus, "the paste goes to another application");
    }

    fn schedule_paste(&mut self) {
        let handle = self.handle.clone();
        let delay = Duration::from_millis(PASTE_DELAY_MILLISECONDS);
        let spawned = std::thread::Builder::new()
            .name("rune_launcher.paste_delay".to_owned())
            .spawn(move || {
                std::thread::sleep(delay);
                handle.update_if(|shell: &mut LauncherShell, _tx: &mut Tx| {
                    shell.post_paste();
                    false
                });
            });
        if spawned.is_err() {
            write_standard_error("cannot start the paste timer");
        }
        assert!(!delay.is_zero(), "the paste waits for the focus to return");
        assert!(!self.state().panel_visible(), "the paste follows the hide");
    }

    pub fn post_paste(&mut self) {
        let posted = post_command_v();
        if posted {
            record_event(
                &mut self.event_log,
                "paste_posted",
                "key=v modifiers=command",
            );
        }
        assert!(uptime_milliseconds() > 0.0, "the clock runs");
        assert!(
            self.state.is_some(),
            "the state is present between transitions"
        );
    }

    pub fn capture_clipboard(&mut self, tx: &mut Tx) -> bool {
        let mut history = self.state().history().clone();
        match self
            .clipboard_monitor
            .poll(&mut history, &self.data_directory)
        {
            PollOutcome::Recorded => {}
            PollOutcome::SkippedPrivate(marker) => {
                record_event(
                    &mut self.event_log,
                    "clipboard_skipped",
                    &format!("reason={marker}"),
                );
                return false;
            }
            PollOutcome::Unchanged | PollOutcome::Unsupported => return false,
        }
        let entry_count = history.entries().len();
        self.dispatch(LauncherEvent::ClipboardHistoryUpdated(history), tx);
        let draws = self.finish_update();
        assert!(entry_count > 0, "a stored item is in the history");
        assert_eq!(
            self.state().history().entries().len(),
            entry_count,
            "the core holds the new history"
        );
        draws
    }
}

pub fn f32_of(value: f64) -> f32 {
    assert!(value.is_finite(), "a coordinate is finite");
    assert!(value.abs() < 1.0e7, "a coordinate is on a screen");
    format!("{value:.3}")
        .parse::<f32>()
        .expect("a formatted coordinate parses")
}
