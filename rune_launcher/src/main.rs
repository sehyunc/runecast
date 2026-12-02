mod shell;

use launcher_core::clipboard::{HISTORY_CAPACITY_DEFAULT, History};
use launcher_core::frecency::UsageTable;
use launcher_core::launcher_catalog::{ALL_LAUNCHER_COMMANDS, FAVORITE_COUNT_MAX};
use launcher_core::launcher_state::{LauncherConfiguration, LauncherState};
use launcher_core::view_state::view_state;
use rune::{App, AppHandle, AppSpec, TextEdit, Tx, WindowOptions};
use rune_launcher::model::data_location::PRODUCT_NAME;
use rune_launcher::model::diagnostics_report::EVENT_LOG_FILE_NAME;
use rune_launcher::model::launch_options::{
    LAUNCH_TOGGLE_COUNT_MAX, LaunchOptions, LaunchRequest, help_text, parse_launch_options,
};
use rune_launcher::model::panel_geometry::CORNER_RADIUS;
use rune_launcher::model::reveal_gate::RevealEvent;
use rune_launcher::model::setup_policy::hotkey_holder;
use shell::clipboard_monitor::{ClipboardMonitor, watch_pasteboard};
use shell::data_directory::{
    DataDirectory, FAVORITES_FILE_NAME, HISTORY_FILE_NAME, InstanceLock, USAGE_FILE_NAME,
    lock_instance, write_standard_error,
};
use shell::event_log::{EventLog, record_event};
use shell::launcher_shell::{
    LauncherShell, PanelWindowCell, RevealGateCell, current_environment, f32_of, step_reveal_gate,
};
use shell::launcher_view::{PANEL_HEIGHT, PANEL_WIDTH, SYSTEM_FONT_FAMILY, launcher_view};
use shell::offscreen_state_rendering::run_render_request;
use shell::presentation_timers::PresentationTimers;
use shell::settings_coordinator::{SettingsCoordinator, read_settings_file, watch_settings_file};
use shell::setup_services::setup_presentation_pending;
use shell::system_services::{
    AlertSeverity, LAUNCHER_HOTKEY_IDENTIFIER, install_hotkey_handler, order_out_window,
    present_alert,
};
use std::collections::HashMap;
use std::io::Write;
use std::time::Duration;

pub const LAUNCH_TOGGLE_INTERVAL_MILLISECONDS: u64 = 700;
pub const INSTANCE_CONFLICT_EXIT_STATUS: i32 = 3;
pub const HOTKEY_UNAVAILABLE_EXIT_STATUS: i32 = 4;

fn load_state(
    options: &LaunchOptions,
    data_directory: &DataDirectory,
    event_log: &mut Option<EventLog>,
    favorite_titles: &[String],
    favorites_editable: bool,
) -> LauncherState {
    let read = |name: &str| DataDirectory::read_text(&data_directory.file(name));
    record_event(
        event_log,
        "favorites_loaded",
        &format!(
            "count={} editable={favorites_editable}",
            favorite_titles.len()
        ),
    );
    assert!(
        options
            .data_directory
            .as_ref()
            .is_none_or(|path| path.starts_with('/')),
        "a data directory is absolute"
    );
    let configuration = LauncherConfiguration {
        favorite_titles: favorite_titles
            .iter()
            .take(FAVORITE_COUNT_MAX)
            .cloned()
            .collect(),
        usage: UsageTable::parse(&read(USAGE_FILE_NAME).unwrap_or_default()),
        history: History::parse(
            &read(HISTORY_FILE_NAME).unwrap_or_default(),
            HISTORY_CAPACITY_DEFAULT,
        ),
        favorites_editable,
        commands: ALL_LAUNCHER_COMMANDS.to_vec(),
        ..LauncherConfiguration::standard()
    };
    let state = LauncherState::new(configuration);
    assert!(!state.panel_visible(), "the launcher starts hidden");
    assert!(
        state.catalog_items().len() >= ALL_LAUNCHER_COMMANDS.len(),
        "the commands are in the catalog"
    );
    state
}

fn open_data_directory(options: &LaunchOptions) -> DataDirectory {
    let data_directory = match DataDirectory::open(options.data_directory.as_deref()) {
        Ok(directory) => directory,
        Err(message) => {
            write_standard_error(&format!("cannot create the data directory: {message}"));
            std::process::exit(1);
        }
    };
    assert!(
        data_directory.root.is_absolute(),
        "the data directory is absolute"
    );
    if options.data_directory.is_some() {
        assert!(
            data_directory.root.exists(),
            "a named data directory exists"
        );
    }
    data_directory
}

fn create_shell(
    options: &LaunchOptions,
    handle: AppHandle<LauncherShell>,
    presentation: PanelPresentation,
) -> LauncherShell {
    let data_directory = open_data_directory(options);
    let mut event_log = EventLog::create(
        options.event_log.as_deref(),
        data_directory.file(EVENT_LOG_FILE_NAME),
    );
    let (reading, signature) = read_settings_file(&data_directory, &mut event_log);
    record_event(
        &mut event_log,
        "launched",
        &format!(
            "pid={} hotkey={}",
            std::process::id(),
            options.effective_hotkey(&reading.settings)
        ),
    );
    let favorites_text = DataDirectory::read_text(&data_directory.file(FAVORITES_FILE_NAME));
    let favorites = reading.settings.favorite_titles(favorites_text.as_deref());
    let favorites_editable = reading.settings.favorites.is_none();
    let state = load_state(
        options,
        &data_directory,
        &mut event_log,
        &favorites,
        favorites_editable,
    );
    let projection = view_state(&state, &current_environment());
    let mut edit = TextEdit::new("");
    edit.focused = true;
    let setup_presentation_pending = setup_presentation_pending(&data_directory);
    record_event(
        &mut event_log,
        "setup_presentation",
        &format!("pending={setup_presentation_pending}"),
    );
    let shell = LauncherShell {
        state: Some(state),
        view_state: projection,
        drawn_view_state: None,
        edit,
        action_edit: TextEdit::new(""),
        handle,
        data_directory,
        event_log,
        clipboard_monitor: ClipboardMonitor::new(),
        image_cache: None,
        icons: HashMap::new(),
        preview_image: None,
        home_directory: std::env::var("HOME").unwrap_or_else(|_| "/".to_owned()),
        key_focus: false,
        placed_origin: None,
        emoji_first_row: 0,
        preloaded_signature: (0, 0),
        panel_window: presentation.window,
        reveal_gate: presentation.gate,
        settings: SettingsCoordinator::new(options.clone(), reading.settings, signature, favorites),
        setup_presentation_pending,
        presentation_timers: PresentationTimers::default(),
    };
    assert!(!shell.state().panel_visible(), "the panel starts hidden");
    assert!(shell.edit.focused, "the field takes the keys when shown");
    shell
}

#[derive(Clone, Default)]
struct PanelPresentation {
    window: PanelWindowCell,
    gate: RevealGateCell,
}

fn observe_reveal_frames(
    app: App<LauncherShell>,
    presentation: &PanelPresentation,
) -> App<LauncherShell> {
    assert!(
        presentation.gate.get().is_open(),
        "the panel starts with its content shown"
    );
    assert!(
        presentation.window.get().is_none(),
        "the panel window is found at the first focus"
    );
    let encoded = presentation.clone();
    let presented = presentation.clone();
    app.on_frame_encoded(move |frame: &rune::FrameEncoded| {
        if !encoded.gate.get().is_open() {
            step_reveal_gate(
                &encoded.gate,
                &encoded.window,
                RevealEvent::FrameEncoded {
                    sequence: frame.seq(),
                },
            );
        }
    })
    .on_frame_presented(move |frame: &rune::FramePresented| {
        if !presented.gate.get().is_open() {
            step_reveal_gate(
                &presented.gate,
                &presented.window,
                RevealEvent::FramePresented {
                    sequence: frame.seq(),
                    reached_screen: frame.presented_at().is_some(),
                },
            );
        }
    })
}

fn install_hotkey_action(shell: &LauncherShell, handle: AppHandle<LauncherShell>) {
    let panel_window = shell.panel_window.clone();
    let recording = shell.settings.hotkey_recording.clone();
    let action = Box::new(move |identifier: u32| {
        if identifier != LAUNCHER_HOTKEY_IDENTIFIER {
            handle.update_if(move |shell: &mut LauncherShell, tx: &mut Tx| {
                shell.receive_command_hotkey(identifier, tx)
            });
            return;
        }
        if let Some(window) = panel_window.get()
            && window.isVisible()
            && !recording.get()
        {
            order_out_window(window);
        }
        handle.update_if(|shell: &mut LauncherShell, tx: &mut Tx| shell.receive_hotkey(tx));
    });
    if let Err(message) = install_hotkey_handler(action) {
        write_standard_error(&format!("cannot install the hotkey handler: {message}"));
    }
    assert!(
        shell.settings.hotkey.is_none(),
        "the chord registers after the handler"
    );
    assert!(shell.state.is_some(), "the state is present");
}

fn schedule_launch_toggles(handle: AppHandle<LauncherShell>, count: usize) {
    assert!(count > 0, "a schedule has a toggle");
    assert!(count <= LAUNCH_TOGGLE_COUNT_MAX, "the toggles are bounded");
    let spawned = std::thread::Builder::new()
        .name("rune_launcher.launch_toggles".to_owned())
        .spawn(move || {
            for _ in 0..count {
                std::thread::sleep(Duration::from_millis(LAUNCH_TOGGLE_INTERVAL_MILLISECONDS));
                handle.update_if(|shell: &mut LauncherShell, tx: &mut Tx| shell.receive_hotkey(tx));
            }
        });
    if spawned.is_err() {
        write_standard_error("cannot start the launch toggles");
    }
}

fn acquire_instance_lock(options: &LaunchOptions) -> InstanceLock {
    let data_directory = open_data_directory(options);
    assert!(
        data_directory.root.is_absolute(),
        "the data directory is absolute"
    );
    match lock_instance(&data_directory.root) {
        Ok(lock) => {
            assert!(lock.path.is_absolute(), "the lock path is absolute");
            assert!(
                lock.path.starts_with(&data_directory.root),
                "the lock lives in the data directory"
            );
            lock
        }
        Err(message) => {
            write_standard_error(&format!("{PRODUCT_NAME} does not start: {message}"));
            let mut event_log = EventLog::append(
                options.event_log.as_deref(),
                data_directory.file(EVENT_LOG_FILE_NAME),
            );
            record_event(
                &mut event_log,
                "instance_rejected",
                &format!("pid={} {message}", std::process::id()),
            );
            std::process::exit(INSTANCE_CONFLICT_EXIT_STATUS);
        }
    }
}

fn require_launch_hotkey(shell: &mut LauncherShell) {
    if shell.settings.hotkey.is_some() {
        return;
    }
    let chord = shell
        .settings
        .options
        .effective_hotkey(&shell.settings.settings);
    let message = format!("{PRODUCT_NAME} does not start: the hotkey {chord} cannot be registered");
    write_standard_error(&message);
    record_event(&mut shell.event_log, "hotkey_unavailable", &message);
    let holder = hotkey_holder(shell.hotkey_owner(&chord).as_deref());
    present_alert(
        &format!("The hotkey {chord} is not available"),
        &format!(
            "The launcher quits because no hotkey can open it. {holder} holds this hotkey. \
             Choose another hotkey in the settings file."
        ),
        AlertSeverity::Critical,
    );
    assert!(!chord.is_empty(), "a hotkey has a chord");
    std::process::exit(HOTKEY_UNAVAILABLE_EXIT_STATUS);
}

fn register_hotkeys_when_ready(
    app: App<LauncherShell>,
    handle: AppHandle<LauncherShell>,
) -> App<LauncherShell> {
    let mut requested = false;
    app.on_ready(move |_window: &rune::WindowHandle| {
        if requested {
            return;
        }
        requested = true;
        let hotkey_handle = handle.clone();
        handle.update(move |shell: &mut LauncherShell, tx: &mut Tx| {
            install_hotkey_action(shell, hotkey_handle);
            shell.apply_settings(None, tx);
            require_launch_hotkey(shell);
            assert!(
                shell.settings.hotkey.is_some(),
                "the launch hotkey is registered"
            );
        });
        assert!(requested, "the hotkeys register once");
    })
}

fn run_launcher(options: LaunchOptions) {
    rune::prewarm_gpu();
    let instance_lock = acquire_instance_lock(&options);
    let spec = AppSpec::<LauncherShell> {
        setup: Some(|shell, waker| shell.image_cache = Some(rune::ImageCache::new(waker))),
        min_size: Some((f32_of(PANEL_WIDTH.into()), f32_of(PANEL_HEIGHT.into()))),
        families: (SYSTEM_FONT_FAMILY, "ui-monospace"),
        poll: Some(|shell: &mut LauncherShell, _clock: f64, tx: &mut Tx| {
            shell.poll_presentation_timers(tx)
        }),
        ..AppSpec::new(
            PRODUCT_NAME,
            (PANEL_WIDTH, PANEL_HEIGHT),
            || unreachable!("the launcher state comes from App::init"),
            launcher_view,
        )
    };
    let panel_options =
        WindowOptions::launcher_panel().macos(|native| native.corner_radius(f32_of(CORNER_RADIUS)));
    let app = App::new(spec)
        .accessory()
        .keep_running()
        .configured_options(panel_options);
    let handle = app.handle();
    let toggle_count = options.toggle_at_launch_count;
    let startup_handle = handle.clone();
    let presentation = PanelPresentation::default();
    let app = observe_reveal_frames(app, &presentation);
    let app = app
        .init(move || create_shell(&options, handle, presentation))
        .on_focus(|shell: &mut LauncherShell, focused, tx: &mut Tx| {
            shell.receive_focus(focused, tx);
        })
        .on_modifiers(|shell: &mut LauncherShell, mods, tx: &mut Tx| {
            shell.receive_modifiers(mods, tx);
        })
        .on_reopen(
            |shell: &mut LauncherShell, _has_visible_windows, tx: &mut Tx| shell.receive_reopen(tx),
        );
    let app = register_hotkeys_when_ready(app, startup_handle.clone());
    startup_handle.update(|shell: &mut LauncherShell, _tx: &mut Tx| shell.scan_in_background());
    if !watch_settings_file(startup_handle.clone()) {
        write_standard_error("cannot start the settings watcher");
    }
    if toggle_count > 0 {
        schedule_launch_toggles(startup_handle.clone(), toggle_count);
    }
    let watcher_handle = startup_handle.clone();
    let watching = watch_pasteboard(move || {
        watcher_handle
            .update_if(|shell: &mut LauncherShell, tx: &mut Tx| shell.capture_clipboard(tx));
    });
    if !watching {
        write_standard_error("cannot start the pasteboard watcher");
    }
    assert!(
        toggle_count <= LAUNCH_TOGGLE_COUNT_MAX,
        "the launch toggles are bounded"
    );
    assert!(
        startup_handle.window_error().is_none(),
        "the window has no error before the run"
    );
    app.run();
    instance_lock.release();
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    assert!(
        arguments.iter().all(|argument| !argument.contains('\0')),
        "arguments are C strings"
    );
    assert!(
        std::env::args().count() > arguments.len(),
        "the program name comes first"
    );
    match parse_launch_options(&arguments) {
        LaunchRequest::ShowHelp => {
            let mut standard_output = std::io::stdout();
            if writeln!(standard_output, "{}", help_text()).is_err() {
                std::process::exit(1);
            }
        }
        LaunchRequest::Reject(message) => {
            write_standard_error(&message);
            std::process::exit(2);
        }
        LaunchRequest::RenderStates(path) => std::process::exit(run_render_request(&path)),
        LaunchRequest::Run(options) => run_launcher(options),
    }
}
