use crate::shell::clipboard_monitor::ClipboardMonitor;
use crate::shell::data_directory::DataDirectory;
use crate::shell::launcher_shell::LauncherShell;
use crate::shell::launcher_view::{PANEL_HEIGHT, PANEL_WIDTH, launcher_view};
use crate::shell::presentation_timers::PresentationTimers;
use crate::shell::settings_coordinator::SettingsCoordinator;
use launcher_core::launcher_catalog::ALL_LAUNCHER_COMMANDS;
use launcher_core::launcher_state::{LauncherConfiguration, LauncherState};
use launcher_core::view_state::view_state;
use rune::accesskit::{Node, NodeId, Role};
use rune::{App, AppSpec, Env, Key, KeyEvent, Mods, Runtime, TextEdit};
use std::collections::HashMap;

const FRAME_SECONDS: f64 = 1.0 / 60.0;

fn test_shell(name: &str) -> LauncherShell {
    let spec = AppSpec::<LauncherShell>::new(
        "Runecast",
        (PANEL_WIDTH, PANEL_HEIGHT),
        || unreachable!("the test builds the shell"),
        launcher_view,
    );
    let handle = App::new(spec).handle();
    let directory = std::env::temp_dir().join(format!("runecast_headless_{name}"));
    let data_directory = DataDirectory::open(Some(&directory.display().to_string()))
        .expect("the test data directory opens");
    let configuration = LauncherConfiguration {
        commands: ALL_LAUNCHER_COMMANDS.to_vec(),
        ..LauncherConfiguration::standard()
    };
    let state = LauncherState::new(configuration);
    let projection = view_state(&state, &crate::shell::launcher_shell::current_environment());
    let mut edit = TextEdit::new("");
    edit.focused = true;
    assert!(!state.panel_visible(), "the panel starts hidden");
    assert!(
        data_directory.root.is_absolute(),
        "the data directory is absolute"
    );
    LauncherShell {
        state: Some(state),
        view_state: projection,
        drawn_view_state: None,
        edit,
        action_edit: TextEdit::new(""),
        handle,
        data_directory,
        event_log: None,
        clipboard_monitor: ClipboardMonitor::new(),
        image_cache: None,
        icons: HashMap::new(),
        preview_image: None,
        home_directory: "/".to_owned(),
        key_focus: false,
        placed_origin: None,
        emoji_first_row: 0,
        preloaded_signature: (0, 0),
        panel_window: std::rc::Rc::default(),
        reveal_gate: std::rc::Rc::default(),
        settings: SettingsCoordinator::for_rendering(),
        setup_presentation_pending: false,
        presentation_timers: PresentationTimers::default(),
    }
}

fn shown_runtime(name: &str) -> Runtime<LauncherShell> {
    let shell = test_shell(name);
    let mut runtime = Runtime::new(
        shell,
        launcher_view,
        (PANEL_WIDTH, PANEL_HEIGHT),
        Env::new(true, 2.0),
    );
    runtime.frame(0.0);
    runtime.update(|shell, tx| {
        shell.receive_hotkey(tx);
    });
    runtime.settle_all();
    runtime.frame(FRAME_SECONDS);
    assert!(
        runtime.state.state().panel_visible(),
        "the hotkey shows the panel"
    );
    assert!(
        runtime.state.edit.focused,
        "the search field takes the keys"
    );
    runtime
}

fn press(runtime: &mut Runtime<LauncherShell>, key: Key, mods: Mods) {
    let visible_before = runtime.state.state().panel_visible();
    runtime.key(KeyEvent { key, mods });
    runtime.frame(FRAME_SECONDS);
    assert!(visible_before, "keys reach a shown panel");
    assert!(runtime.state.state.is_some(), "the state stays present");
}

fn accessible_nodes(runtime: &Runtime<LauncherShell>) -> Vec<(NodeId, Node)> {
    let nodes = runtime.accessibility_tree().nodes;
    assert!(!nodes.is_empty(), "the window has an accessibility tree");
    assert!(
        nodes.iter().any(|(_, node)| node.role() == Role::Window),
        "the tree has a window"
    );
    nodes
}

fn list_options(runtime: &Runtime<LauncherShell>, list_label: &str) -> Vec<(NodeId, Node)> {
    let nodes = accessible_nodes(runtime);
    let list_position = nodes
        .iter()
        .position(|(_, node)| node.role() == Role::ListBox && node.label() == Some(list_label))
        .unwrap_or_else(|| panic!("no list box named {list_label}"));
    let options: Vec<(NodeId, Node)> = nodes
        .into_iter()
        .skip(list_position + 1)
        .filter(|(_, node)| node.role() == Role::ListBoxOption)
        .collect();
    assert!(
        options.iter().all(|(_, node)| node.label().is_some()),
        "every option has a name"
    );
    assert!(list_position > 0, "a list sits inside the window");
    options
}

fn has_list(runtime: &Runtime<LauncherShell>, list_label: &str) -> bool {
    assert!(!list_label.is_empty(), "a list has a name");
    let present = accessible_nodes(runtime)
        .iter()
        .any(|(_, node)| node.role() == Role::ListBox && node.label() == Some(list_label));
    assert!(
        !present || runtime.state.state().panel_visible(),
        "only a shown panel has lists"
    );
    present
}

fn selected_option(options: &[(NodeId, Node)]) -> (NodeId, String) {
    let selected: Vec<&(NodeId, Node)> = options
        .iter()
        .filter(|(_, node)| node.is_selected() == Some(true))
        .collect();
    assert_eq!(selected.len(), 1, "one option is selected");
    let (id, node) = selected[0];
    let label = node.label().unwrap_or_default().to_owned();
    assert!(!label.is_empty(), "the selected option has a name");
    (*id, label)
}

fn field(runtime: &Runtime<LauncherShell>, label: &str) -> Node {
    assert!(!label.is_empty(), "a field has a name");
    let found = accessible_nodes(runtime)
        .into_iter()
        .find(|(_, node)| node.role() == Role::TextInput && node.label() == Some(label));
    let Some((_, node)) = found else {
        panic!("no text field named {label}");
    };
    assert_eq!(node.label(), Some(label), "the field has its name");
    node
}

#[test]
fn a_typed_query_selects_a_matching_option_and_names_it_on_the_field() {
    let mut runtime = shown_runtime("typed_query");
    press(&mut runtime, Key::Text("clip".to_owned()), Mods::default());
    let search = field(&runtime, "Search");
    assert_eq!(search.value(), Some("clip"));
    let options = list_options(&runtime, "Results");
    assert!(!options.is_empty(), "the query matches an option");
    let (selected_id, selected_label) = selected_option(&options);
    assert_eq!(selected_label, "Clipboard History");
    assert_eq!(search.active_descendant(), Some(selected_id));
}

#[test]
fn a_down_arrow_moves_the_selected_option_and_the_active_descendant() {
    let mut runtime = shown_runtime("down_arrow");
    let before = list_options(&runtime, "Results");
    assert!(before.len() >= 2, "the root list has two options");
    assert_eq!(selected_option(&before).0, before[0].0);
    press(&mut runtime, Key::Down, Mods::default());
    let after = list_options(&runtime, "Results");
    let (selected_id, _) = selected_option(&after);
    assert_eq!(selected_id, after[1].0, "the second option is selected");
    assert_eq!(
        field(&runtime, "Search").active_descendant(),
        Some(selected_id)
    );
}

#[test]
fn command_k_opens_the_action_list_with_a_selected_action() {
    let mut runtime = shown_runtime("command_k");
    assert!(!has_list(&runtime, "Actions"), "the actions start closed");
    let command = Mods {
        cmd: true,
        ..Mods::default()
    };
    press(&mut runtime, Key::Command('k'), command);
    let actions = list_options(&runtime, "Actions");
    assert!(!actions.is_empty(), "the panel lists actions");
    let (selected_id, selected_label) = selected_option(&actions);
    assert!(!selected_label.is_empty(), "the selected action has a name");
    assert_eq!(
        field(&runtime, "Search for actions").active_descendant(),
        Some(selected_id)
    );
}

#[test]
fn escape_closes_the_actions_then_clears_the_query_then_hides_the_panel() {
    let mut runtime = shown_runtime("escape");
    press(&mut runtime, Key::Text("clip".to_owned()), Mods::default());
    let command = Mods {
        cmd: true,
        ..Mods::default()
    };
    press(&mut runtime, Key::Command('k'), command);
    assert!(has_list(&runtime, "Actions"), "the actions are open");
    press(&mut runtime, Key::Escape, Mods::default());
    assert!(!has_list(&runtime, "Actions"), "escape closes the actions");
    assert_eq!(field(&runtime, "Search").value(), Some("clip"));
    press(&mut runtime, Key::Escape, Mods::default());
    assert_eq!(field(&runtime, "Search").value().unwrap_or_default(), "");
    assert!(runtime.state.state().panel_visible(), "the panel stays");
    press(&mut runtime, Key::Escape, Mods::default());
    assert!(
        !runtime.state.state().panel_visible(),
        "escape hides the panel"
    );
}
