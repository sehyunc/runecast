pub const RENDER_STATES_OPTION: &str = "--render-states";
pub const RENDER_STATE_COUNT_MAX: usize = 256;
pub const RENDER_PIXELS_PER_POINT: u32 = 2;
pub const MOTION_FRAMES_PER_SECOND: usize = 60;
pub const MOTION_FRAME_COUNT_MAX: usize = 60;
pub const RENDER_REQUEST_HELP: &str = "\
  --render-states FILE   render panel states offscreen into PNG files and exit, with no
                         window on a display, no input events, no hotkey and no data
                         directory; FILE has one tab-separated record per line:
                         output_directory PATH (absolute; it exists),
                         appearance light|dark,
                         state NAME PATH (PATH: a ViewState JSON document of launcher_core),
                         and optionally motion_frames COUNT (1 to 60) and reduce_motion on|off.
                         It writes PATH/NAME.png per state: the panel at 2 pixels per
                         point (1500 x 950), with transparent pixels outside the corners.
                         With motion_frames, it renders at 60 frames per second, applies
                         each state with the motion of a live change from the state before,
                         and also writes COUNT frames per state as PATH/NAME_frame_NN.png;
                         reduce_motion on renders as under the Reduce Motion setting";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderAppearance {
    Light,
    Dark,
}

impl RenderAppearance {
    #[must_use]
    pub fn name(self) -> &'static str {
        let name = match self {
            RenderAppearance::Light => "light",
            RenderAppearance::Dark => "dark",
        };
        assert!(!name.is_empty(), "an appearance has a name");
        assert!(name.is_ascii(), "an appearance name is ASCII");
        name
    }

    #[must_use]
    pub fn is_dark(self) -> bool {
        let dark = self == RenderAppearance::Dark;
        assert!(
            dark || self == RenderAppearance::Light,
            "two appearances exist"
        );
        assert_eq!(dark, self.name() == "dark", "the name follows the value");
        dark
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderState {
    pub name: String,
    pub view_state_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderRequest {
    pub output_directory: String,
    pub appearance: RenderAppearance,
    pub states: Vec<RenderState>,
    pub motion_frames: Option<usize>,
    pub reduce_motion: bool,
}

impl RenderRequest {
    #[must_use]
    pub fn motion_frame_path(&self, state: &RenderState, frame: usize) -> String {
        assert!(
            self.motion_frames.is_some(),
            "a motion request names frames"
        );
        let path = format!(
            "{}/{}_frame_{frame:02}.png",
            self.output_directory.trim_end_matches('/'),
            state.name
        );
        assert!(path.starts_with('/'), "a frame path is absolute");
        path
    }

    #[must_use]
    pub fn image_path(&self, state: &RenderState) -> String {
        let path = format!(
            "{}/{}.png",
            self.output_directory.trim_end_matches('/'),
            state.name
        );
        assert!(path.starts_with('/'), "an image path is absolute");
        assert!(path.len() > state.name.len(), "the path holds the name");
        path
    }
}

fn valid_state_name(name: &str) -> bool {
    let valid = !name.is_empty()
        && name.len() <= 128
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_');
    if valid {
        assert!(!name.contains('/'), "a name is no path");
    }
    assert!(name.len() < usize::MAX, "a name is bounded");
    valid
}

fn appearance_named(name: &str) -> Option<RenderAppearance> {
    let appearance = [RenderAppearance::Light, RenderAppearance::Dark]
        .into_iter()
        .find(|appearance| appearance.name() == name);
    assert!(appearance.is_none_or(|appearance| appearance.name() == name));
    assert!(name.len() < usize::MAX, "a name is bounded");
    appearance
}

#[derive(Default)]
struct RequestFields {
    output_directory: Option<String>,
    appearance: Option<RenderAppearance>,
    states: Vec<RenderState>,
    motion_frames: Option<usize>,
    reduce_motion: bool,
}

fn apply_record(fields: &mut RequestFields, record: &[&str], line: usize) -> Result<(), String> {
    assert!(!record.is_empty(), "a record has a kind");
    match record {
        ["output_directory", path] if path.starts_with('/') => {
            fields.output_directory = Some((*path).to_owned());
        }
        ["appearance", name] => {
            let appearance = appearance_named(name)
                .ok_or_else(|| format!("line {line}: the appearance is light or dark"))?;
            fields.appearance = Some(appearance);
        }
        ["state", name, path] if valid_state_name(name) && path.starts_with('/') => {
            if fields.states.iter().any(|state| state.name == *name) {
                return Err(format!("line {line}: the state name {name} repeats"));
            }
            fields.states.push(RenderState {
                name: (*name).to_owned(),
                view_state_path: (*path).to_owned(),
            });
        }
        ["motion_frames", count] => {
            let count = count
                .parse::<usize>()
                .ok()
                .filter(|count| (1..=MOTION_FRAME_COUNT_MAX).contains(count))
                .ok_or_else(|| format!("line {line}: motion_frames is 1 to 60"))?;
            fields.motion_frames = Some(count);
        }
        ["reduce_motion", setting @ ("on" | "off")] => fields.reduce_motion = *setting == "on",
        _ => return Err(format!("line {line}: unknown or invalid record {record:?}")),
    }
    assert!(fields.states.len() <= RENDER_STATE_COUNT_MAX + 1, "bounded");
    Ok(())
}

pub fn parse_render_request(text: &str) -> Result<RenderRequest, String> {
    let mut fields = RequestFields::default();
    for (index, line) in text.lines().enumerate() {
        if line.is_empty() {
            continue;
        }
        let record: Vec<&str> = line.split('\t').collect();
        apply_record(&mut fields, &record, index + 1)?;
        if fields.states.len() > RENDER_STATE_COUNT_MAX {
            return Err(format!(
                "a request has {RENDER_STATE_COUNT_MAX} states at most"
            ));
        }
    }
    let request = RenderRequest {
        output_directory: fields
            .output_directory
            .ok_or("the request has no output_directory record")?,
        appearance: fields
            .appearance
            .ok_or("the request has no appearance record")?,
        states: fields.states,
        motion_frames: fields.motion_frames,
        reduce_motion: fields.reduce_motion,
    };
    if request.states.is_empty() {
        return Err("the request has no state record".to_owned());
    }
    assert!(
        request.output_directory.starts_with('/'),
        "the output is absolute"
    );
    assert!(
        request.states.len() <= RENDER_STATE_COUNT_MAX,
        "the states are bounded"
    );
    Ok(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_request_parses() {
        let text = "output_directory\t/tmp/out\nappearance\tdark\n\
                    state\twindow_root_state__3\t/tmp/states/root.json\n";
        let request = parse_render_request(text).expect("the request parses");
        assert_eq!(request.appearance, RenderAppearance::Dark);
        assert_eq!(request.states.len(), 1);
        assert_eq!(
            request.image_path(&request.states[0]),
            "/tmp/out/window_root_state__3.png"
        );
    }

    #[test]
    fn invalid_requests_are_rejected() {
        let missing_appearance = "output_directory\t/tmp/out\nstate\ta\t/tmp/a.json\n";
        assert!(parse_render_request(missing_appearance).is_err());
        let relative = "output_directory\tout\nappearance\tlight\nstate\ta\t/tmp/a.json\n";
        assert!(parse_render_request(relative).is_err());
        let repeated = "output_directory\t/o\nappearance\tlight\nstate\ta\t/a\nstate\ta\t/b\n";
        assert!(parse_render_request(repeated).is_err());
        let path_name = "output_directory\t/o\nappearance\tlight\nstate\t../a\t/a\n";
        assert!(parse_render_request(path_name).is_err());
        assert!(parse_render_request("output_directory\t/o\nappearance\tlight\n").is_err());
        let zero_frames =
            "output_directory\t/o\nappearance\tlight\nstate\ta\t/a\nmotion_frames\t0\n";
        assert!(parse_render_request(zero_frames).is_err());
    }

    #[test]
    fn motion_request_names_each_frame() {
        let text = "output_directory\t/tmp/out\nappearance\tlight\nmotion_frames\t12\n\
                    state\topen\t/tmp/states/open.json\n";
        let request = parse_render_request(text).expect("the request parses");
        assert_eq!(request.motion_frames, Some(12));
        assert_eq!(
            request.motion_frame_path(&request.states[0], 3),
            "/tmp/out/open_frame_03.png"
        );
        let still = parse_render_request("output_directory\t/o\nappearance\tdark\nstate\ta\t/a\n")
            .expect("a still request parses");
        assert_eq!(still.motion_frames, None);
        assert!(!still.reduce_motion);
        let reduced = parse_render_request(
            "output_directory\t/o\nappearance\tdark\nreduce_motion\ton\nstate\ta\t/a\n",
        )
        .expect("a reduced request parses");
        assert!(reduced.reduce_motion);
        assert!(
            parse_render_request(
                "output_directory\t/o\nappearance\tdark\nreduce_motion\tyes\nstate\ta\t/a\n"
            )
            .is_err()
        );
    }
}
