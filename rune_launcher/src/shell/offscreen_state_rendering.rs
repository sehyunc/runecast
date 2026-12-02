use crate::shell::clipboard_monitor::ClipboardMonitor;
use crate::shell::data_directory::{DataDirectory, write_standard_error};
use crate::shell::launcher_shell::{LauncherShell, f32_of};
use crate::shell::launcher_shell::{apply_commit_motion, presentation_snapshot};
use crate::shell::launcher_view::{
    PANEL_HEIGHT, PANEL_WIDTH, SYSTEM_FONT_FAMILY, offscreen_launcher_view,
};
use crate::shell::settings_coordinator::SettingsCoordinator;
use launcher_core::launcher_state::{LauncherConfiguration, LauncherState};
use launcher_core::render_request::{
    MOTION_FRAMES_PER_SECOND, RENDER_PIXELS_PER_POINT, RenderRequest, parse_render_request,
};
use launcher_core::view_state::ViewState;
use launcher_core::view_state_decoding::parse_view_state_json;
use rune::{App, AppHandle, AppSpec, Cx, El, TextEdit, Tx, WindowOptions};
use rune_launcher::model::data_location::PRODUCT_NAME;
use rune_launcher::model::motion_plan::{CommitMotion, commit_motion};
use rune_launcher::model::panel_geometry::CORNER_RADIUS;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const SCRATCH_DIRECTORY_PREFIX: &str = "rune_launcher_render_states_";
pub const FRAME_DIRECTORY_NAME: &str = "frames";
pub const DATA_DIRECTORY_NAME: &str = "data";
pub const FRAMES_PER_SECOND: usize = 2;
pub const FRAMES_PER_STATE: usize = 2;
pub const NO_STATE_APPLIED: usize = usize::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderTiming {
    pub frames_per_second: usize,
    pub frames_per_state: usize,
    pub live_motion: bool,
    pub reduce_motion: bool,
}

impl RenderTiming {
    #[must_use]
    pub fn of_request(request: &RenderRequest) -> RenderTiming {
        let timing = match request.motion_frames {
            Some(count) => RenderTiming {
                frames_per_second: MOTION_FRAMES_PER_SECOND,
                frames_per_state: count,
                live_motion: true,
                reduce_motion: request.reduce_motion,
            },
            None => RenderTiming {
                frames_per_second: FRAMES_PER_SECOND,
                frames_per_state: FRAMES_PER_STATE,
                live_motion: false,
                reduce_motion: request.reduce_motion,
            },
        };
        assert!(timing.frames_per_state > 0, "a state holds a frame");
        assert!(timing.frames_per_second > 0, "a render has a frame rate");
        timing
    }
}

static RENDER_VIEW_STATES: OnceLock<Vec<ViewState>> = OnceLock::new();
static RENDER_TIMING: OnceLock<RenderTiming> = OnceLock::new();
static APPLIED_STATE_INDEX: AtomicUsize = AtomicUsize::new(NO_STATE_APPLIED);

fn read_view_states(request: &RenderRequest) -> Result<Vec<ViewState>, String> {
    let mut view_states = Vec::with_capacity(request.states.len());
    for state in &request.states {
        let path = &state.view_state_path;
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read {path}: {error}"))?;
        let view_state =
            parse_view_state_json(&text).map_err(|message| format!("{path}: {message}"))?;
        view_states.push(view_state);
    }
    assert_eq!(
        view_states.len(),
        request.states.len(),
        "one view state per state"
    );
    assert!(!view_states.is_empty(), "a request has a state");
    Ok(view_states)
}

fn wait_for_images(shell: &LauncherShell) {
    let preview = shell.preview_image.iter().map(|(_, image)| image);
    let mut failed_count = 0_usize;
    for image in shell.icons.values().chain(preview) {
        if image.wait().is_err() {
            failed_count += 1;
        }
    }
    let ready_count = shell
        .icons
        .values()
        .filter(|image| image.is_ready())
        .count();
    assert!(
        failed_count + ready_count >= shell.icons.len(),
        "each icon is decoded or failed"
    );
    assert!(
        ready_count <= shell.icons.len(),
        "the ready icons are cached icons"
    );
}

fn apply_view_state(shell: &mut LauncherShell, view_state: &ViewState, tx: &mut Tx) {
    shell.view_state = view_state.clone();
    shell.drawn_view_state = None;
    shell.preview_image = None;
    shell.emoji_first_row = 0;
    shell.after_transition(tx);
    shell.finish_callback();
    wait_for_images(shell);
    assert_eq!(
        shell.edit.text, view_state.query,
        "the field shows the query"
    );
    assert!(!shell.content_changed(), "the frame shows the view state");
}

fn state_index_at(seconds: f64, state_count: usize, timing: RenderTiming) -> usize {
    assert!(seconds >= 0.0, "the virtual clock is valid");
    assert!(seconds.is_finite(), "the virtual clock is valid");
    assert!(state_count > 0, "a request has a state");
    let started = (0..state_count)
        .filter(|index| {
            let frame =
                u32::try_from(index * timing.frames_per_state).expect("the frames are bounded");
            let rate = u32::try_from(timing.frames_per_second).expect("the rate is small");
            f64::from(frame) / f64::from(rate) <= seconds + 1.0e-6
        })
        .count();
    started.saturating_sub(1)
}

fn apply_scheduled_state(shell: &mut LauncherShell, seconds: f64, tx: &mut Tx) -> bool {
    let view_states = RENDER_VIEW_STATES
        .get()
        .expect("the view states are stored before the run");
    let timing = *RENDER_TIMING
        .get()
        .expect("the timing is stored before the run");
    let index = state_index_at(seconds, view_states.len(), timing);
    let applied = APPLIED_STATE_INDEX.load(Ordering::Relaxed);
    if applied == index {
        return false;
    }
    let before = presentation_snapshot(&shell.view_state);
    apply_view_state(shell, &view_states[index], tx);
    let motion = if timing.live_motion && applied != NO_STATE_APPLIED {
        commit_motion(before, presentation_snapshot(&shell.view_state))
    } else {
        CommitMotion::Instant
    };
    apply_commit_motion(motion, tx);
    APPLIED_STATE_INDEX.store(index, Ordering::Relaxed);
    assert!(index < view_states.len(), "the state exists");
    assert_eq!(
        shell.view_state, view_states[index],
        "the shell draws the state"
    );
    true
}

fn offscreen_render_view(shell: &LauncherShell, view_context: &mut Cx<LauncherShell>) -> El {
    let reduce_motion = RENDER_TIMING
        .get()
        .is_some_and(|timing| timing.reduce_motion);
    if reduce_motion {
        view_context.reduced_motion(true);
    }
    assert!(
        !reduce_motion || view_context.is_reduced_motion(),
        "the render follows the requested setting"
    );
    assert!(RENDER_VIEW_STATES.get().is_some(), "a render has states");
    offscreen_launcher_view(shell, view_context)
}

fn render_shell(
    handle: AppHandle<LauncherShell>,
    data_directory: DataDirectory,
    first: &ViewState,
) -> LauncherShell {
    let mut edit = TextEdit::new(&first.query);
    edit.focused = true;
    let shell = LauncherShell {
        state: Some(LauncherState::new(LauncherConfiguration::standard())),
        view_state: first.clone(),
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
        home_directory: std::env::var("HOME").unwrap_or_else(|_| "/".to_owned()),
        key_focus: false,
        placed_origin: None,
        emoji_first_row: 0,
        preloaded_signature: (0, 0),
        panel_window: std::rc::Rc::default(),
        reveal_gate: std::rc::Rc::default(),
        settings: SettingsCoordinator::for_rendering(),
        setup_presentation_pending: false,
        presentation_timers: crate::shell::presentation_timers::PresentationTimers::default(),
    };
    assert!(shell.event_log.is_none(), "a render writes no event log");
    assert!(
        shell.edit.focused,
        "the field draws as the live focused field"
    );
    shell
}

fn rune_arguments(request: &RenderRequest, frame_directory: &Path) -> Vec<String> {
    let timing = RenderTiming::of_request(request);
    let arguments = vec![
        "--out".to_owned(),
        frame_directory.display().to_string(),
        "--frames".to_owned(),
        (request.states.len() * timing.frames_per_state).to_string(),
        "--fps".to_owned(),
        timing.frames_per_second.to_string(),
        "--scale".to_owned(),
        RENDER_PIXELS_PER_POINT.to_string(),
        "--theme".to_owned(),
        request.appearance.name().to_owned(),
    ];
    assert!(!request.states.is_empty(), "a run renders a state");
    assert!(arguments.len() % 2 == 0, "each flag has a value");
    arguments
}

fn render_frames(
    request: &RenderRequest,
    view_states: Vec<ViewState>,
    scratch_directory: &Path,
) -> Result<PathBuf, String> {
    let frame_directory = scratch_directory.join(FRAME_DIRECTORY_NAME);
    std::fs::create_dir_all(&frame_directory)
        .map_err(|error| format!("cannot create {}: {error}", frame_directory.display()))?;
    let data_path = scratch_directory.join(DATA_DIRECTORY_NAME);
    let data_directory = DataDirectory::open(Some(&data_path.display().to_string()))?;
    let first = view_states[0].clone();
    if RENDER_VIEW_STATES.set(view_states).is_err()
        || RENDER_TIMING
            .set(RenderTiming::of_request(request))
            .is_err()
    {
        return Err("one request renders in a process".to_owned());
    }
    let spec = AppSpec::<LauncherShell> {
        setup: Some(|shell, waker| shell.image_cache = Some(rune::ImageCache::new(waker))),
        poll: Some(apply_scheduled_state),
        min_size: Some((f32_of(PANEL_WIDTH.into()), f32_of(PANEL_HEIGHT.into()))),
        families: (SYSTEM_FONT_FAMILY, "ui-monospace"),
        ..AppSpec::new(
            PRODUCT_NAME,
            (PANEL_WIDTH, PANEL_HEIGHT),
            || unreachable!("the launcher state comes from App::init"),
            offscreen_render_view,
        )
    };
    let panel_options =
        WindowOptions::launcher_panel().macos(|native| native.corner_radius(f32_of(CORNER_RADIUS)));
    let app = App::new(spec).configured_options(panel_options);
    let handle = app.handle();
    let app = app.init(move || render_shell(handle, data_directory, &first));
    let arguments = rune::tooling::Args::parse_from(rune_arguments(request, &frame_directory));
    assert!(arguments.headless(), "the arguments ask for a headless run");
    rune::tooling::headless(app, arguments);
    assert!(frame_directory.is_absolute(), "the frames have a directory");
    Ok(frame_directory)
}

fn copy_frame(frame_directory: &Path, frame: usize, target: &str) -> Result<(), String> {
    let source = frame_directory.join(format!("frame_{frame:04}.png"));
    std::fs::copy(&source, target)
        .map_err(|error| format!("cannot copy {} to {target}: {error}", source.display()))?;
    assert!(target.starts_with('/'), "a target is absolute");
    assert!(Path::new(target).is_file(), "the frame is copied");
    Ok(())
}

fn collect_state_images(request: &RenderRequest, frame_directory: &Path) -> Result<(), String> {
    let timing = RenderTiming::of_request(request);
    for (index, state) in request.states.iter().enumerate() {
        let first = index * timing.frames_per_state;
        copy_frame(
            frame_directory,
            first + timing.frames_per_state - 1,
            &request.image_path(state),
        )?;
        for frame in (0..timing.frames_per_state).filter(|_| timing.live_motion) {
            copy_frame(
                frame_directory,
                first + frame,
                &request.motion_frame_path(state, frame),
            )?;
        }
    }
    assert!(
        frame_directory.is_dir(),
        "the frames stay until the cleanup"
    );
    assert!(
        Path::new(&request.output_directory).is_dir(),
        "the output directory stays"
    );
    Ok(())
}

fn render_request_file(request_path: &str) -> Result<usize, String> {
    let text = std::fs::read_to_string(request_path)
        .map_err(|error| format!("cannot read {request_path}: {error}"))?;
    let request =
        parse_render_request(&text).map_err(|message| format!("{request_path}: {message}"))?;
    if !Path::new(&request.output_directory).is_dir() {
        return Err(format!("{} is not a directory", request.output_directory));
    }
    let view_states = read_view_states(&request)?;
    let scratch_directory =
        std::env::temp_dir().join(format!("{SCRATCH_DIRECTORY_PREFIX}{}", std::process::id()));
    let rendered = render_frames(&request, view_states, &scratch_directory)
        .and_then(|frame_directory| collect_state_images(&request, &frame_directory));
    let removed = std::fs::remove_dir_all(&scratch_directory)
        .map_err(|error| format!("cannot remove {}: {error}", scratch_directory.display()));
    rendered.and(removed)?;
    assert!(
        !scratch_directory.exists(),
        "the scratch directory is removed"
    );
    assert!(!request.states.is_empty(), "a request renders a state");
    Ok(request.states.len())
}

#[must_use]
pub fn run_render_request(request_path: &str) -> i32 {
    let code = match render_request_file(request_path) {
        Ok(_) => 0,
        Err(message) => {
            write_standard_error(&format!("render-states: {message}"));
            1
        }
    };
    assert!(code == 0 || code == 1, "the exit code is a status");
    assert!(!request_path.is_empty(), "a request has a path");
    code
}
