use rune_launcher::model::launch_options::{
    CARBON_CONTROL_MODIFIER, CARBON_OPTION_MODIFIER, CARBON_SHIFT_MODIFIER, CarbonHotkey,
    LaunchRequest, carbon_hotkey, help_text, normalized_hotkey, parse_launch_options,
};
use rune_launcher::model::panel_geometry::{
    RowExtent, ScreenRectangle, centered_image_frame, emoji_first_line, emoji_line_bottom,
    emoji_visible_row_count, first_visible_row, list_height, panel_frame, top_left_origin,
    visible_row_span,
};

fn arguments(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[test]
fn the_panel_sits_one_third_from_the_top() {
    let visible = ScreenRectangle {
        x: 0.0,
        y: 0.0,
        width: 1512.0,
        height: 900.0,
    };
    let frame = panel_frame(visible);
    assert!((frame.x - 381.0).abs() < 1.0);
    assert!((frame.y + frame.height - (900.0 - 300.0 + 237.5)).abs() <= 1.0);
    let origin = top_left_origin(frame, 900.0);
    assert!((origin.1 - (300.0 - 237.5)).abs() <= 1.0);
}

#[test]
fn the_emoji_window_follows_the_selection() {
    let rows = emoji_visible_row_count(list_height(true));
    assert_eq!(rows, 3);
    assert_eq!(first_visible_row(0, 2, rows, 10), 0);
    assert_eq!(first_visible_row(0, 3, rows, 10), 1);
    assert_eq!(first_visible_row(5, 2, rows, 10), 2);
}

#[test]
fn only_fully_visible_rows_take_a_digit() {
    let mut extents: Vec<RowExtent> = Vec::new();
    let mut top = 0.0;
    for index in 0..12 {
        if index == 5 {
            top += 32.0;
        }
        extents.push(RowExtent { top, height: 38.0 });
        top += 38.0;
    }
    let visible_height = 387.0 - 48.0;
    let span = visible_row_span(&extents, 0.0, visible_height);
    assert_eq!((span.first, span.count), (0, 8));
    let scrolled = visible_row_span(&extents, 20.0, visible_height);
    assert_eq!(scrolled.first, 1);
    assert_eq!(visible_row_span(&[], 0.0, visible_height).count, 0);
}

#[test]
fn the_emoji_window_allows_for_inline_section_headers() {
    let panel_height = list_height(true);
    let all_starts = [true, true, true, true];
    assert!(emoji_line_bottom(0, 2, &all_starts) <= panel_height);
    assert_eq!(emoji_first_line(0, 2, &all_starts, panel_height), 0);
    assert_eq!(emoji_first_line(0, 3, &all_starts, panel_height), 1);
    let height = emoji_line_bottom(0, 2, &[false, false, false]);
    let starts = [true, false, true, false, false, true, false];
    assert!(emoji_line_bottom(0, 2, &starts) > height);
    assert_eq!(emoji_first_line(0, 1, &starts, height), 0);
    let first = emoji_first_line(0, 2, &starts, height);
    assert_eq!(first, 1);
    assert!(emoji_line_bottom(first, 2, &starts) <= height);
    let later = emoji_first_line(first, 5, &starts, height);
    assert!(emoji_line_bottom(later, 5, &starts) <= height);
    assert_eq!(emoji_first_line(later, 0, &starts, height), 0);
}

#[test]
fn hotkeys_normalize_modifier_names() {
    assert_eq!(normalized_hotkey("F16").as_deref(), Some("f16"));
    assert_eq!(
        normalized_hotkey("option+Space").as_deref(),
        Some("alt+space")
    );
    assert_eq!(normalized_hotkey("k"), None);
    assert_eq!(normalized_hotkey("hyper+k"), None);
}

#[test]
fn hotkeys_map_to_carbon_chords() {
    assert_eq!(
        carbon_hotkey("f16"),
        Some(CarbonHotkey {
            key_code: 106,
            modifiers: 0
        })
    );
    assert_eq!(
        carbon_hotkey("alt+space"),
        Some(CarbonHotkey {
            key_code: 49,
            modifiers: CARBON_OPTION_MODIFIER
        })
    );
    assert_eq!(
        carbon_hotkey("ctrl+shift+k"),
        Some(CarbonHotkey {
            key_code: 40,
            modifiers: CARBON_CONTROL_MODIFIER | CARBON_SHIFT_MODIFIER
        })
    );
    assert_eq!(carbon_hotkey("cmd+1").map(|chord| chord.key_code), Some(18));
    assert_eq!(carbon_hotkey("f21"), None);
    assert_eq!(carbon_hotkey("hyper+k"), None);
    for name in ["f1", "f20", "a", "z", "0", "9"] {
        let chord = normalized_hotkey(&format!("cmd+{name}")).expect("the chord parses");
        assert!(carbon_hotkey(&chord).is_some(), "{chord} maps");
    }
}

#[test]
fn launch_toggles_are_bounded() {
    let LaunchRequest::Run(options) =
        parse_launch_options(&arguments(&["--toggle-at-launch", "3"]))
    else {
        panic!("the options parse");
    };
    assert_eq!(options.toggle_at_launch_count, 3);
    assert!(matches!(
        parse_launch_options(&arguments(&["--toggle-at-launch", "17"])),
        LaunchRequest::Reject(_)
    ));
    assert!(matches!(
        parse_launch_options(&arguments(&["--toggle-at-launch", "many"])),
        LaunchRequest::Reject(_)
    ));
}

#[test]
fn launch_options_parse_and_reject() {
    let LaunchRequest::Run(options) = parse_launch_options(&arguments(&["--event-log", "/tmp/a"]))
    else {
        panic!("the options parse");
    };
    assert_eq!(options.hotkey, None);
    assert_eq!(options.event_log.as_deref(), Some("/tmp/a"));
    assert_eq!(
        parse_launch_options(&arguments(&["--help"])),
        LaunchRequest::ShowHelp
    );
    assert!(matches!(
        parse_launch_options(&arguments(&["--event-log", "relative"])),
        LaunchRequest::Reject(_)
    ));
    assert!(matches!(
        parse_launch_options(&arguments(&["--bogus", "1"])),
        LaunchRequest::Reject(_)
    ));
}

#[test]
fn render_states_take_one_file_and_no_other_option() {
    assert_eq!(
        parse_launch_options(&arguments(&["--render-states", "/tmp/request.tsv"])),
        LaunchRequest::RenderStates("/tmp/request.tsv".to_owned())
    );
    assert!(matches!(
        parse_launch_options(&arguments(&["--render-states"])),
        LaunchRequest::Reject(_)
    ));
    assert!(matches!(
        parse_launch_options(&arguments(&[
            "--hotkey",
            "f15",
            "--render-states",
            "/tmp/a"
        ])),
        LaunchRequest::Reject(_)
    ));
    assert!(help_text().contains("--render-states FILE"));
}

#[test]
fn a_preview_image_keeps_its_point_size_and_shrinks_only_to_fit() {
    let bounds = [22.0, 12.0, 420.0, 200.0];
    let natural = centered_image_frame([240.0, 160.0], bounds);
    let expected = [112.0, 32.0, 240.0, 160.0];
    assert!(
        natural
            .iter()
            .zip(expected)
            .all(|(value, wanted)| (value - wanted).abs() < 1e-3)
    );
    let [x, y, width, height] = centered_image_frame([3248.0, 2122.0], bounds);
    assert!((height - 200.0).abs() < 1e-3);
    assert!((width - 3248.0 * 200.0 / 2122.0).abs() < 1e-3);
    assert!((x + width / 2.0 - 232.0).abs() < 1e-3);
    assert!((y - 12.0).abs() < 1e-3);
    let [_, wide_y, wide_width, _] = centered_image_frame([1000.0, 100.0], bounds);
    assert!((wide_width - 420.0).abs() < 1e-3);
    assert!((wide_y - 91.0).abs() < 1e-3);
}
