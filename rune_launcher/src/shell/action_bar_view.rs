use crate::shell::launcher_shell::LauncherShell;
use crate::shell::launcher_view::{ACTION_BAR_HEIGHT, PanelPalette, command_tile};
use launcher_core::launcher_navigation::LauncherView;
use launcher_core::view_state::{ActionPill, CommandPill, IconKey, PRIMARY_KEY_CAPS, ViewState};
use rune::tok::TextStyle;
use rune::{Color, El, Icon, Transition, col, el, icon, row, spacer, text};
use rune_launcher::model::motion_plan::footer_pill_curves;

pub const PILL_HEIGHT: f32 = 36.0;
pub const PILL_EDGE_MARGIN: f32 = 8.0;
pub const PILL_PADDING: f32 = 14.25;
pub const COMMAND_ICON_TO_TITLE_GAP: f32 = 8.5;
pub const ACTION_PILL_LEADING_PADDING: f32 = 15.0;
pub const KEY_CAP_SIDE: f32 = 18.0;
pub const KEY_CAP_GAP: f32 = 2.0;
pub const FOOTER_KEY_CAP_RADIUS: f32 = 5.5;
pub const ACTION_PILL_TRAILING_PADDING: f32 = 10.0;
pub const TITLE_TO_KEY_CAP_GAP: f32 = 4.5;
pub const ACTION_GAP: f32 = 16.0;
pub const PILL_SEPARATION_MIN: f32 = 8.0;
pub const COMMAND_ICON_SIDE: f32 = 18.0;
pub const BAR_TITLE_FONT: TextStyle = TextStyle::new(12.3, 400.0);
pub const PRIMARY_TITLE_FONT: TextStyle = TextStyle::new(12.4, 400.0);
pub const RETURN_KEY_ICON_SIDE: f32 = 10.0;
pub static RETURN_KEY_ICON: Icon = Icon::svg(
    "return_key",
    concat!(
        r#"<svg viewBox="0 0 10 10"><polyline points="8.5,1.5 8.5,6 1.5,6" fill="none""#,
        r#" stroke="currentColor" stroke-width="1.2" stroke-linecap="round""#,
        r#" stroke-linejoin="round"/><polyline points="3.8,3.7 1.5,6 3.8,8.3" fill="none""#,
        r#" stroke="currentColor" stroke-width="1.2" stroke-linecap="round""#,
        r#" stroke-linejoin="round"/></svg>"#
    ),
);
pub const MENU_LINE_LONG: f32 = 14.0;
pub const MENU_LINE_SHORT: f32 = 9.0;
pub const MENU_LINE_THICKNESS: f32 = 1.6;
pub const MENU_LINE_GAP: f32 = 4.0;
const _: () = assert!(
    MENU_LINE_SHORT < MENU_LINE_LONG,
    "the lines differ in length"
);
pub const KEY_CAP_FONT: TextStyle = TextStyle::new(11.0, 500.0);
pub const KEY_CAP_WORD_PADDING: f32 = 5.0;
pub const KEY_CAP_GLYPH_COUNT_MAX: usize = 5;
pub const KEY_CAP_COUNT_MAX: usize = 5;

fn pill(palette: &PanelPalette) -> El {
    let element = row()
        .h(PILL_HEIGHT)
        .radius(PILL_HEIGHT / 2.0)
        .fill(palette.pill_fill)
        .border(1.0, palette.pill_border)
        .center_y();
    assert!(palette.pill_fill.a > 0.0, "a pill is visible");
    assert!(palette.pill_border.a > 0.0, "a pill has an edge");
    element
}

fn key_cap(glyph: &str, palette: &PanelPalette, radius: f32) -> El {
    assert!(!glyph.is_empty(), "a key cap has a glyph");
    assert!(radius > 0.0, "a key cap has round corners");
    assert!(radius < KEY_CAP_SIDE / 2.0, "a key cap has round corners");
    let symbol = if PRIMARY_KEY_CAPS.contains(&glyph) {
        icon(&RETURN_KEY_ICON, RETURN_KEY_ICON_SIDE).color(palette.bar_secondary_text)
    } else {
        text(glyph.to_owned())
            .font(KEY_CAP_FONT)
            .color(palette.bar_secondary_text)
    };
    let wide = glyph.chars().count() > 2;
    let frame = if wide {
        el().h(KEY_CAP_SIDE).px(KEY_CAP_WORD_PADDING)
    } else {
        el().size(KEY_CAP_SIDE, KEY_CAP_SIDE)
    };
    let element = frame
        .radius(radius)
        .border(1.0, palette.key_cap_border)
        .center()
        .child(symbol);
    assert!(
        glyph.chars().count() <= KEY_CAP_GLYPH_COUNT_MAX,
        "a key cap shows one key"
    );
    element
}

pub fn key_caps(glyphs: &[String], palette: &PanelPalette, radius: f32) -> El {
    assert!(!glyphs.is_empty(), "a shortcut has a key");
    let mut caps = row().gap(KEY_CAP_GAP).center_y();
    for glyph in glyphs {
        caps = caps.child(key_cap(glyph, palette, radius));
    }
    assert!(glyphs.len() <= KEY_CAP_COUNT_MAX, "a shortcut has few keys");
    caps
}

fn leading_title(projection: &ViewState, command: &CommandPill) -> String {
    let glyph_title = projection
        .selection
        .filter(|_| projection.view == LauncherView::EmojiPicker)
        .map(|row| projection.rows[row].subtitle.clone())
        .filter(|subtitle| !subtitle.is_empty());
    let title = match glyph_title {
        Some(glyph_title) => format!("{} \u{2013} {glyph_title}", command.title),
        None => command.title.clone(),
    };
    assert!(!command.title.is_empty(), "a sub view has a command title");
    assert!(
        title.starts_with(&command.title),
        "the command leads the title"
    );
    title
}

fn menu_line(length: f32, palette: &PanelPalette) -> El {
    assert!(length > 0.0, "a menu line fits the button");
    assert!(length <= MENU_LINE_LONG, "a menu line fits the button");
    assert!(palette.bar_secondary_text.a > 0.99, "a menu line is opaque");
    el().w(length)
        .h(MENU_LINE_THICKNESS)
        .radius(MENU_LINE_THICKNESS / 2.0)
        .fill(palette.bar_secondary_text)
}

fn leading_fill(control: El, palette: &PanelPalette) -> El {
    assert!(
        palette.leading_fill_top.a < 0.5,
        "the leading control is translucent"
    );
    assert!(
        palette.leading_fill_bottom.a < 0.5,
        "the leading control is translucent"
    );
    control.linear_gradient(
        std::f32::consts::PI,
        [
            (0.0, palette.leading_fill_top),
            (1.0, palette.leading_fill_bottom),
        ],
    )
}

fn menu_button(palette: &PanelPalette) -> El {
    let lines = col()
        .w(MENU_LINE_LONG)
        .gap(MENU_LINE_GAP)
        .items_start()
        .child(menu_line(MENU_LINE_LONG, palette))
        .child(menu_line(MENU_LINE_SHORT, palette));
    let button = leading_fill(
        el().size(PILL_HEIGHT, PILL_HEIGHT)
            .radius(PILL_HEIGHT / 2.0),
        palette,
    )
    .border(1.0, palette.menu_border)
    .center()
    .child(lines);
    assert!(palette.leading_fill_bottom.a > 0.0, "the button is visible");
    assert!(palette.menu_border.a < 0.5, "the ring is faint");
    button
}

fn leading_control(shell: &LauncherShell, palette: &PanelPalette) -> El {
    let projection = &shell.view_state;
    let control = match &projection.action_bar.command {
        Some(command) => {
            let icon = match command.icon {
                IconKey::Command(kind) => command_tile(shell, kind, COMMAND_ICON_SIDE),
                _ => el().size(COMMAND_ICON_SIDE, COMMAND_ICON_SIDE),
            };
            leading_fill(
                row()
                    .h(PILL_HEIGHT)
                    .radius(PILL_HEIGHT / 2.0)
                    .border(1.0, palette.pill_border)
                    .center_y(),
                palette,
            )
            .pl(10.0)
            .pr(PILL_PADDING)
            .gap(COMMAND_ICON_TO_TITLE_GAP)
            .shrink()
            .child(icon)
            .child(
                text(leading_title(projection, command))
                    .font(BAR_TITLE_FONT)
                    .color(palette.bar_secondary_text)
                    .nowrap()
                    .truncate()
                    .shrink(),
            )
        }
        None => menu_button(palette),
    };
    assert!(
        projection.action_bar.command.is_some() == (projection.view != LauncherView::Root),
        "a sub view shows its command"
    );
    assert!(
        projection
            .action_bar
            .command
            .as_ref()
            .is_none_or(|command| matches!(command.icon, IconKey::Command(_))),
        "a command pill shows the command icon"
    );
    control
}

fn action_pill(primary: &ActionPill, actions: &ActionPill, palette: &PanelPalette) -> El {
    assert!(!primary.title.is_empty(), "an action has a title");
    let element = pill(palette)
        .pl(ACTION_PILL_LEADING_PADDING)
        .pr(ACTION_PILL_TRAILING_PADDING)
        .child(
            text(primary.title.clone())
                .font(PRIMARY_TITLE_FONT)
                .color(palette.primary_text),
        )
        .child(el().w(TITLE_TO_KEY_CAP_GAP + 4.0))
        .child(key_caps(&primary.key_caps, palette, FOOTER_KEY_CAP_RADIUS))
        .child(el().w(ACTION_GAP))
        .child(
            text(actions.title.clone())
                .font(BAR_TITLE_FONT)
                .color(palette.bar_secondary_text),
        )
        .child(el().w(TITLE_TO_KEY_CAP_GAP + 4.0))
        .child(key_caps(&actions.key_caps, palette, FOOTER_KEY_CAP_RADIUS));
    assert!(palette.primary_text.a > 0.99, "the action title is opaque");
    assert!(!actions.key_caps.is_empty(), "the actions have a shortcut");
    element
}

fn opaque_base(control: El, base: Color) -> El {
    assert!(base.a > 0.99, "the base hides the rows under the footer");
    let element = el().radius(PILL_HEIGHT / 2.0).fill(base).child(control);
    assert!(base.a <= 1.0, "an alpha is a fraction");
    element
}

pub fn action_bar(shell: &LauncherShell, palette: &PanelPalette, base: Color) -> El {
    let projection = &shell.view_state;
    let mut bar = row()
        .w_full()
        .h(ACTION_BAR_HEIGHT)
        .px(PILL_EDGE_MARGIN)
        .items_start()
        .child(opaque_base(leading_control(shell, palette), base).shrink())
        .child(spacer().min_w(PILL_SEPARATION_MIN));
    if let (Some(primary), Some(actions), None) = (
        &projection.action_bar.primary,
        &projection.action_bar.actions,
        &projection.action_panel,
    ) {
        let (enter, exit) = footer_pill_curves();
        bar = bar.child(
            opaque_base(action_pill(primary, actions, palette), base)
                .key("action_pill")
                .animated_changes()
                .transition(Transition::opacity())
                .transition_motion(enter, exit),
        );
    }
    assert!(
        projection.action_bar.primary.is_some() || projection.selection.is_none(),
        "a selection has an action"
    );
    assert!(palette.pill_fill.a > 0.0, "the pills are visible");
    bar
}
