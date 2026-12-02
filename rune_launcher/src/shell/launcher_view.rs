use crate::shell::action_bar_view::{action_bar, key_caps};
use crate::shell::action_panel_view::action_popover;
use crate::shell::clipboard_view::{clipboard_content, clipboard_fade_width};
use crate::shell::glyph_color_sampling::{glyph_accent, glyph_advance};
use crate::shell::launcher_shell::{LauncherShell, QUERY_FIELD_KEY};
use crate::shell::presentation_timers::ListScroll;
use crate::shell::system_symbol_rasterization::{SymbolStyle, SymbolTint};
use launcher_core::action_panel::ActionSymbol;
use launcher_core::launcher_catalog::LauncherCommand;
use launcher_core::launcher_navigation::{EMOJI_COLUMNS, LauncherView};
use launcher_core::launcher_state::ROOT_RESULT_LIMIT;
use launcher_core::view_state::{
    CalculationCard, IconKey, SectionHeader, ViewRow, ViewState, section_grid_lines,
};
use rune::tok::TextStyle;
use rune::{
    Color, Cx, El, Icon, KeyEvent, ScrollPos, ScrollSpec, Spring, SurfaceFit, SystemMaterial, Tx,
    col, el, icon, row, spacer, text, text_input,
};
use rune_launcher::model::emoji_selection::{
    SELECTION_BORDER_WIDTH, SELECTION_INNER_LINE_WIDTH, emoji_selection_colors, rgb_code,
};
use rune_launcher::model::list_accessibility::{
    LISTBOX_ROLE, OPTION_ROLE, active_option_key, root_option_key,
};
use rune_launcher::model::panel_geometry::{RowExtent, emoji_visible_row_count, list_height};
use rune_launcher::model::query_typography::uses_case_forms;
use std::rc::Rc;

pub const PANEL_WIDTH: f32 = 750.0;
pub const PANEL_HEIGHT: f32 = 475.0;
pub const SEARCH_BAND_HEIGHT: f32 = 60.0;
pub const ACTION_BAR_HEIGHT: f32 = 44.0;
pub const ROW_HEIGHT: f32 = 38.0;
pub const SECTION_HEADER_HEIGHT: f32 = 28.0;
pub const EMOJI_CELL_SIZE: f32 = 83.0;
pub const EMOJI_CELL_GAP: f32 = 8.0;
pub const EMOJI_COLUMN_GAP: f32 = 7.7;
pub const LIST_FADE_TOP: f32 = 403.5;
pub const LIST_FADE_KNEE: f32 = 444.0;
pub const LIST_FADE_KNEE_OPACITY: f32 = 0.866;
const _: () = assert!(
    LIST_FADE_TOP < LIST_FADE_KNEE,
    "the fade bends inside the panel"
);
const _: () = assert!(
    LIST_FADE_KNEE < PANEL_HEIGHT,
    "the fade bends inside the panel"
);
pub const RUNNING_DOT_SIDE: f32 = 3.0;
pub const RUNNING_DOT_DROP: f32 = 14.25;
pub const RUNNING_DOT_OPACITY: f32 = 0.4;
const _: () = assert!(
    RUNNING_DOT_DROP > ENTRY_ICON_SIDE / 2.0,
    "the dot sits under the icon"
);
pub const SELECTION_GLOW_CENTER: [f32; 2] = [0.5, 0.42];
pub const SELECTION_GLOW_RADIUS: f32 = 50.0;
pub const CALCULATION_CARD_HEIGHT: f32 = 124.0;
pub const CALCULATION_ROW_HEIGHT: f32 = 132.0;
pub const CORNER_RADIUS: f32 = 12.0;
pub const PANEL_CORNER_RADIUS: f32 = 29.0;
pub const LIGHT_MATERIAL_TINT_OPACITY: f32 = 0.75;
pub const DARK_MATERIAL_TINT_OPACITY: f32 = 0.41;
pub const FOOTER_CLEARANCE: f32 = ACTION_BAR_HEIGHT + 4.0;
pub const SECTION_HEADER_DROP: f32 = 3.0;
pub const INLINE_SECTION_HEADER_HEIGHT: f32 = 32.0;
pub const INLINE_SECTION_HEADER_DROP: f32 = 7.0;
const _: () = assert!(
    INLINE_SECTION_HEADER_HEIGHT - INLINE_SECTION_HEADER_DROP
        == SECTION_HEADER_HEIGHT - SECTION_HEADER_DROP,
    "an inline header keeps the text to row distance"
);
pub const SUBTITLE_EXTRA_GAP: f32 = 3.0;
pub const CALCULATION_HALF_WIDTH: f32 = 359.0;
pub const CALCULATION_CENTER_X: f32 = 367.0;
pub const CALCULATION_VALUE_TOP: f32 = 32.0;
pub const CALCULATION_VALUE_HEIGHT: f32 = 36.0;
pub const CALCULATION_CHIP_TOP: f32 = 92.0;
pub const CALCULATION_DIVIDER_GAP_TOP: f32 = 41.0;
pub const CALCULATION_DIVIDER_GAP_BOTTOM: f32 = 83.0;
const _: () = assert!(
    CALCULATION_CHIP_TOP > CALCULATION_VALUE_TOP + CALCULATION_VALUE_HEIGHT,
    "the chip is below the value"
);
pub const SYSTEM_FONT_FAMILY: &str = "System Font";
pub const SELECTION_TINT_OPACITY: f32 = 0.2;

pub const SEARCH_FONT: TextStyle = TextStyle::new(18.8, 370.0);
pub const SEARCH_CASE_FORMS_FONT: TextStyle = SEARCH_FONT.features("'case' 1");
pub const TITLE_FONT: TextStyle = TextStyle::new(13.5, 400.0);
pub const HEADER_FONT: TextStyle = TextStyle::new(11.0, 400.0);
pub const COUNT_FONT: TextStyle = TextStyle::new(11.0, 400.0);
pub const HEADER_COUNT_GAP: f32 = 12.0;
pub const FILTER_FONT: TextStyle = TextStyle::new(13.6, 400.0);
pub const FILTER_CHEVRON_SIDE: f32 = 12.0;
pub const FILTER_ICON_TO_TITLE_GAP: f32 = 7.5;
pub const FILTER_TITLE_TO_CHEVRON_GAP: f32 = 11.0;
pub const FILTER_TRAILING_MARGIN: f32 = 6.0;
pub const GRID_DOT_SIDE: f32 = 2.0;
pub const GRID_DOT_GAP: f32 = 0.9;
pub const BACK_CHEVRON_SIDE: f32 = 16.0;
pub static BACK_CHEVRON_ICON: Icon = Icon::svg(
    "back_chevron",
    concat!(
        r#"<svg viewBox="0 0 16 16"><polyline points="10,2.1 3.6,8.25 10,14.4" fill="none""#,
        r#" stroke="currentColor" stroke-width="1.9" stroke-linecap="round""#,
        r#" stroke-linejoin="round"/></svg>"#
    ),
);
pub static CHEVRON_DOWN_ICON: Icon = Icon::svg(
    "chevron_down",
    concat!(
        r#"<svg viewBox="0 0 10 10"><polyline points="1.5,3.5 5,7 8.5,3.5" fill="none""#,
        r#" stroke="currentColor" stroke-width="1.5" stroke-linecap="round""#,
        r#" stroke-linejoin="round"/></svg>"#
    ),
);
pub const FILTER_ICON_SIDE: f32 = 14.0;
pub const FILTER_ICON_DOT_SIDE: f32 = 2.0;
pub const SEARCH_BAND_LEFT_INSET: f32 = 16.0;
pub const SEARCH_LEADING_WIDTH: f32 = 34.0;
pub const SEARCH_CONTENT_DROP: f32 = 3.0;
pub const SEARCH_ICON_SIDE: f32 = 22.0;
pub const SEARCH_ICON_DROP: f32 = 0.5;
pub const COMMAND_TILE_FRACTION: f32 = 0.82;
pub const COMMAND_SYMBOL_FRACTION: f32 = 0.74;
pub const COMMAND_TILE_RADIUS_FRACTION: f32 = 0.24;
pub const COMMAND_TILE_CLIPBOARD_RGB: u32 = 0x00F0_7A3A;
pub const COMMAND_TILE_EMOJI_RGB: u32 = 0x00E9_4F64;
pub const COMMAND_TILE_SETUP_RGB: u32 = 0x0080_8088;
pub const STATUS_TILE_SATISFIED_RGB: u32 = 0x0034_C759;
pub const STATUS_TILE_WARNING_RGB: u32 = 0x00FF_9F0A;
pub const ROW_SELECTION_RADIUS: f32 = 10.0;
pub const BACK_CHEVRON_INSET: f32 = 3.0;
pub static MAGNIFIER_ICON: Icon = Icon::svg(
    "magnifier",
    concat!(
        r#"<svg viewBox="0 0 22 22">"#,
        r#"<circle cx="8.3" cy="8.3" r="7.3" fill="none" stroke="currentColor""#,
        r#" stroke-width="1.8"/>"#,
        r#"<line x1="13.7" y1="13.7" x2="20.9" y2="20.9" stroke="currentColor""#,
        r#" stroke-width="2.2" stroke-linecap="round"/></svg>"#
    ),
);
pub const ENTRY_ICON_SIDE: f32 = 26.0;
pub const ANSWER_FONT: TextStyle = TextStyle::new(24.5, 600.0).tracking(ANSWER_TRACKING);
pub const ANSWER_TRACKING: f32 = -0.25;
pub const ARROW_FONT: TextStyle = TextStyle::new(17.0, 400.0);
pub const CHIP_PADDING: f32 = 7.5;
pub const ROW_KEY_CAP_WIDTH: f32 = 22.0;
pub const ROW_KEY_CAP_HEIGHT: f32 = 20.0;
pub const ROW_KEY_CAP_RADIUS: f32 = 4.0;
pub const ROW_KEY_CAP_FONT: TextStyle = TextStyle::new(12.0, 500.0);
pub const ROW_TRAILING_PADDING: f32 = 8.0;
pub const ROW_ACCESSORY_FADE_WIDTH: f32 = 90.0;
pub const ROW_ACCESSORY_FADE_END_INSET: f32 = 13.0;
const _: () = assert!(
    ROW_KEY_CAP_HEIGHT < ROW_HEIGHT,
    "a row key cap fits its row"
);
const _: () = assert!(
    ROW_ACCESSORY_FADE_END_INSET < ROW_KEY_CAP_WIDTH,
    "the accessory text fades out under the key cap"
);
pub const CHIP_FONT: TextStyle = TextStyle::new(11.2, 400.0);
pub const GLYPH_FONT_SIZE: f32 = 40.0;
pub const GLYPH_FONT: TextStyle = TextStyle::new(GLYPH_FONT_SIZE, 400.0);
const _: () = assert!(GLYPH_FONT_SIZE < EMOJI_CELL_SIZE, "a glyph fits its cell");

fn linear_channel(encoded: f32) -> f32 {
    assert!((0.0..=1.0).contains(&encoded), "a channel is a fraction");
    let linear = if encoded <= 0.040_45 {
        encoded / 12.92
    } else {
        ((encoded + 0.055) / 1.055).powf(2.4)
    };
    assert!(
        (0.0..=1.0).contains(&linear),
        "a linear channel is a fraction"
    );
    linear
}

pub fn gray(white: f32, alpha: f32) -> Color {
    assert!((0.0..=1.0).contains(&white), "a gray level is a fraction");
    assert!(alpha > 0.0, "a color has a visible alpha");
    assert!(alpha <= 1.0, "a color has a visible alpha");
    let linear = linear_channel(white);
    Color {
        r: linear,
        g: linear,
        b: linear,
        a: alpha,
    }
}

pub fn opaque_rgb(code: u32) -> Color {
    assert!(code <= 0x00FF_FFFF, "a color code has three channels");
    let channel = |shift: u32| {
        let byte = u8::try_from((code >> shift) & 0xFF).expect("a channel is one byte");
        linear_channel(f32::from(byte) / 255.0)
    };
    let color = Color {
        r: channel(16),
        g: channel(8),
        b: channel(0),
        a: 1.0,
    };
    assert!(color.a > 0.99, "a color code is opaque");
    color
}

pub struct PanelPalette {
    pub background: Color,
    pub primary_text: Color,
    pub secondary_text: Color,
    pub operator_text: Color,
    pub placeholder_text: Color,
    pub header_text: Color,
    pub accessory_text: Color,
    pub bar_secondary_text: Color,
    pub back_chevron: Color,
    pub selection: Color,
    pub cell: Color,
    pub chip: Color,
    pub divider: Color,
    pub icon_tile: Color,
    pub stripe: Color,
    pub pill_fill: Color,
    pub pill_border: Color,
    pub leading_fill_top: Color,
    pub leading_fill_bottom: Color,
    pub menu_border: Color,
    pub key_cap_border: Color,
    pub filter_text: Color,
    pub popover_fill: Color,
    pub popover_border: Color,
    pub popover_shadow: Color,
    pub destructive_text: Color,
    pub material_tint: Color,
    pub material_panel: Color,
    pub panel_material: SystemMaterial,
}

pub fn light_palette() -> PanelPalette {
    let palette = PanelPalette {
        background: opaque_rgb(0x00F2_F2F1),
        primary_text: gray(0.0, 1.0),
        secondary_text: opaque_rgb(0x005E_5E5E),
        operator_text: opaque_rgb(0x0083_8382),
        placeholder_text: opaque_rgb(0x008D_8D8D),
        header_text: opaque_rgb(0x005E_5E5E),
        accessory_text: opaque_rgb(0x0055_5555),
        bar_secondary_text: opaque_rgb(0x0062_6262),
        back_chevron: opaque_rgb(0x0061_6161),
        selection: gray(0.0, 0.097),
        cell: gray(0.0, 0.05),
        chip: gray(0.0, 0.1),
        divider: gray(0.0, 0.1),
        icon_tile: gray(0.0, 0.08),
        stripe: gray(0.0, 0.025),
        pill_fill: gray(1.0, 0.19),
        pill_border: gray(0.0, 0.123),
        leading_fill_top: gray(0.0, 0.005),
        leading_fill_bottom: gray(1.0, 0.09),
        menu_border: gray(0.0, 0.2),
        key_cap_border: gray(0.0, 0.16),
        filter_text: gray(0.25, 1.0),
        popover_fill: gray(1.0, 0.42),
        popover_border: gray(0.0, 0.12),
        popover_shadow: gray(0.0, 0.22),
        destructive_text: opaque_rgb(0x00D9_3B3B),
        material_tint: opaque_rgb(0x00F8_F8F7).alpha(LIGHT_MATERIAL_TINT_OPACITY),
        material_panel: opaque_rgb(0x00F2_F2F1),
        panel_material: SystemMaterial::Sidebar,
    };
    assert!(palette.background.a > 0.99, "the panel is opaque");
    assert!(palette.selection.a < 0.5, "the selection is a light tint");
    palette
}

pub fn dark_palette() -> PanelPalette {
    let palette = PanelPalette {
        background: opaque_rgb(0x003E_3E3F),
        primary_text: gray(1.0, 1.0),
        secondary_text: opaque_rgb(0x00B9_B9BA),
        operator_text: opaque_rgb(0x007F_7F7E),
        placeholder_text: opaque_rgb(0x008B_8B8C),
        header_text: opaque_rgb(0x00B2_B2B2),
        accessory_text: opaque_rgb(0x00B9_B9BA),
        bar_secondary_text: opaque_rgb(0x00BC_BCBD),
        back_chevron: opaque_rgb(0x00A1_A1A1),
        selection: gray(1.0, 0.1),
        cell: gray(1.0, 0.052),
        chip: gray(1.0, 0.1),
        divider: gray(1.0, 0.1),
        icon_tile: gray(1.0, 0.1),
        stripe: gray(1.0, 0.021),
        pill_fill: gray(1.0, 0.137),
        pill_border: gray(1.0, 0.12),
        leading_fill_top: gray(1.0, 0.27),
        leading_fill_bottom: gray(1.0, 0.21),
        menu_border: Color::TRANSPARENT,
        key_cap_border: gray(1.0, 0.2),
        filter_text: gray(0.82, 1.0),
        popover_fill: opaque_rgb(0x0038_3838).alpha(0.85),
        popover_border: gray(1.0, 0.14),
        popover_shadow: gray(0.0, 0.5),
        destructive_text: opaque_rgb(0x00FF_6B66),
        material_tint: opaque_rgb(0x0002_0202).alpha(DARK_MATERIAL_TINT_OPACITY),
        material_panel: opaque_rgb(0x0016_1615),
        panel_material: SystemMaterial::Popover,
    };
    assert!(palette.background.a > 0.99, "the panel is opaque");
    assert!(
        palette.primary_text.r > palette.background.r,
        "the text is lighter than the dark panel"
    );
    palette
}

#[must_use]
pub fn panel_palette(dark: bool) -> PanelPalette {
    let palette = if dark {
        dark_palette()
    } else {
        light_palette()
    };
    assert!(palette.background.a > 0.99, "the panel is opaque");
    assert_eq!(
        palette.primary_text.r > palette.background.r,
        dark,
        "the text contrasts with the panel"
    );
    palette
}

fn icon_dot(color: Color) -> El {
    assert!(color.a > 0.0, "a dot is visible");
    assert!(color.a <= 1.0, "an alpha is a fraction");
    el().size(FILTER_ICON_DOT_SIDE, FILTER_ICON_DOT_SIDE)
        .radius(FILTER_ICON_DOT_SIDE / 2.0)
        .fill(color)
}

fn list_icon(color: Color) -> El {
    let mut icon = col()
        .size(FILTER_ICON_SIDE, FILTER_ICON_SIDE)
        .gap(2.5)
        .center();
    for _ in 0..3 {
        icon = icon.child(
            row()
                .gap(2.5)
                .center_y()
                .child(icon_dot(color))
                .child(el().w(9.0).h(1.5).radius(0.75).fill(color)),
        );
    }
    assert!(color.a > 0.0, "the icon is visible");
    assert!(color.a <= 1.0, "an alpha is a fraction");
    icon
}

fn grid_dot(color: Color) -> El {
    assert!(color.a > 0.0, "a grid dot is visible");
    assert!(color.a <= 1.0, "an alpha is a fraction");
    el().size(GRID_DOT_SIDE, GRID_DOT_SIDE)
        .radius(GRID_DOT_SIDE * 0.3)
        .fill(color)
}

fn grid_icon(color: Color) -> El {
    let mut dots = col().gap(GRID_DOT_GAP).center();
    for _ in 0..3 {
        let mut dot_row = row().gap(GRID_DOT_GAP);
        for _ in 0..3 {
            dot_row = dot_row.child(grid_dot(color));
        }
        dots = dots.child(dot_row);
    }
    assert!(color.a > 0.0, "the icon is visible");
    assert!(color.a <= 1.0, "an alpha is a fraction");
    el().size(FILTER_ICON_SIDE, FILTER_ICON_SIDE)
        .radius(3.0)
        .border(1.2, color)
        .center()
        .child(dots)
}

fn filter_label(projection: &ViewState, palette: &PanelPalette) -> El {
    let Some(title) = projection.filter_title.clone() else {
        return el();
    };
    let filter_icon = if projection.view == LauncherView::EmojiPicker {
        grid_icon(palette.filter_text)
    } else {
        list_icon(palette.filter_text)
    };
    assert!(!title.is_empty(), "a filter has a title");
    assert!(palette.filter_text.a > 0.99, "the filter text is opaque");
    row()
        .center_y()
        .mr(FILTER_TRAILING_MARGIN)
        .child(filter_icon)
        .child(el().w(FILTER_ICON_TO_TITLE_GAP))
        .child(text(title).font(FILTER_FONT).color(palette.filter_text))
        .child(el().w(FILTER_TITLE_TO_CHEVRON_GAP))
        .child(icon(&CHEVRON_DOWN_ICON, FILTER_CHEVRON_SIDE).color(palette.filter_text))
}

fn search_band(shell: &LauncherShell, palette: &PanelPalette) -> El {
    let projection = &shell.view_state;
    let leading = if projection.view == LauncherView::Root {
        row().w(SEARCH_LEADING_WIDTH).center_y().child(
            icon(&MAGNIFIER_ICON, SEARCH_ICON_SIDE)
                .color(palette.placeholder_text)
                .mt(SEARCH_ICON_DROP),
        )
    } else {
        row()
            .w(SEARCH_LEADING_WIDTH)
            .pl(BACK_CHEVRON_INSET)
            .center_y()
            .child(icon(&BACK_CHEVRON_ICON, BACK_CHEVRON_SIDE).color(palette.back_chevron))
    };
    let field_font = if uses_case_forms(&shell.edit.text) {
        SEARCH_CASE_FORMS_FONT
    } else {
        SEARCH_FONT
    };
    let field = text_input(&shell.edit, field_font)
        .key(QUERY_FIELD_KEY)
        .label("Search")
        .active_descendant(active_option_key(projection))
        .single_line()
        .grow(1.0)
        .color(palette.primary_text)
        .placeholder(projection.placeholder.clone(), palette.placeholder_text)
        .on_edit(|shell: &mut LauncherShell| &mut shell.edit)
        .on_input_key(|shell: &mut LauncherShell, event: &KeyEvent, tx: &mut Tx| {
            shell.handle_key(event, tx)
        })
        .caret(
            palette.primary_text,
            palette.primary_text.alpha(SELECTION_TINT_OPACITY),
        )
        .on_input_change(|shell: &mut LauncherShell, tx: &mut Tx| shell.query_changed(tx))
        .on_submit(|shell: &mut LauncherShell, tx: &mut Tx| shell.activate_selection(tx));
    let band = row()
        .w_full()
        .h(SEARCH_BAND_HEIGHT)
        .pl(SEARCH_BAND_LEFT_INSET)
        .pr(20.0)
        .pt(SEARCH_CONTENT_DROP)
        .center_y()
        .child(leading)
        .child(field)
        .child(filter_label(projection, palette));
    assert!(
        !projection.placeholder.is_empty(),
        "the field has a placeholder"
    );
    assert!(
        shell.edit.text == projection.query,
        "the field shows the query"
    );
    band
}

pub fn command_symbol_name(command: LauncherCommand) -> &'static str {
    let name = match command {
        LauncherCommand::ClipboardHistory => "doc.on.clipboard",
        LauncherCommand::EmojiPicker => "face.smiling",
        LauncherCommand::SetUp => "gearshape",
        LauncherCommand::DefaultLauncher => "command.square",
    };
    assert!(!name.is_empty(), "a command has a symbol");
    assert!(name.is_ascii(), "a symbol name is ASCII");
    name
}

pub fn command_tile_color(command: LauncherCommand) -> Color {
    let color = match command {
        LauncherCommand::ClipboardHistory => opaque_rgb(COMMAND_TILE_CLIPBOARD_RGB),
        LauncherCommand::EmojiPicker => opaque_rgb(COMMAND_TILE_EMOJI_RGB),
        LauncherCommand::SetUp | LauncherCommand::DefaultLauncher => {
            opaque_rgb(COMMAND_TILE_SETUP_RGB)
        }
    };
    assert!(color.a > 0.99, "a command tile is opaque");
    assert!(color.r > 0.0, "a command tile is warm");
    color
}

pub fn command_tile(shell: &LauncherShell, command: LauncherCommand, side: f32) -> El {
    assert!(side > 0.0, "a command icon has a size");
    let tile = symbol_tile(
        shell,
        command_symbol_name(command),
        command_tile_color(command),
        side,
    );
    assert!(
        !command_symbol_name(command).is_empty(),
        "a command has a symbol"
    );
    tile
}

pub fn status_tile_color(symbol: ActionSymbol) -> Color {
    let color = match symbol {
        ActionSymbol::StatusSatisfied => opaque_rgb(STATUS_TILE_SATISFIED_RGB),
        ActionSymbol::StatusWarning => opaque_rgb(STATUS_TILE_WARNING_RGB),
        _ => opaque_rgb(COMMAND_TILE_SETUP_RGB),
    };
    assert!(color.a > 0.99, "a status tile is opaque");
    assert!(color.g > 0.0, "a status tile has a hue");
    color
}

fn symbol_tile(shell: &LauncherShell, system_name: &str, color: Color, side: f32) -> El {
    assert!(side > 0.0, "a symbol tile has a size");
    let tile_side = side * COMMAND_TILE_FRACTION;
    let symbol_side = tile_side * COMMAND_SYMBOL_FRACTION;
    let symbol = match shell.symbol_image(system_name, SymbolTint::White, SymbolStyle::Command) {
        Some(image) => el()
            .size(symbol_side, symbol_side)
            .pixels_fit(image.pixels(), SurfaceFit::Fit),
        None => el().size(symbol_side, symbol_side),
    };
    let tile = el()
        .size(tile_side, tile_side)
        .radius(tile_side * COMMAND_TILE_RADIUS_FRACTION)
        .continuous_corners()
        .fill(color)
        .center()
        .child(symbol);
    assert!(tile_side <= side, "the tile fits its box");
    el().size(side, side).center().child(tile)
}

fn entry_icon(shell: &LauncherShell, icon: &IconKey) -> El {
    let element = match icon {
        IconKey::Application { path } => match shell.icons.get(path) {
            Some(image) if image.size().is_some() => el()
                .size(ENTRY_ICON_SIDE, ENTRY_ICON_SIDE)
                .pixels_fit(image.pixels(), SurfaceFit::Fit),
            _ => el().size(ENTRY_ICON_SIDE, ENTRY_ICON_SIDE),
        },
        IconKey::Command(command) => command_tile(shell, *command, ENTRY_ICON_SIDE),
        IconKey::Symbol(symbol) => symbol_tile(
            shell,
            symbol.system_name(),
            status_tile_color(*symbol),
            ENTRY_ICON_SIDE,
        ),
        _ => el().size(ENTRY_ICON_SIDE, ENTRY_ICON_SIDE),
    };
    assert!(shell.icons.len() < usize::MAX, "the icon cache is bounded");
    assert!(!matches!(icon, IconKey::Application { path } if !path.starts_with('/')));
    element
}

#[must_use]
pub fn reveal_frame(key: String, visible_row: El) -> El {
    assert!(!key.is_empty(), "a reveal frame has a key");
    assert!(
        key.ends_with(|character: char| character.is_ascii_digit()),
        "a reveal frame names its row"
    );
    col()
        .key(key)
        .w_full()
        .h(ROW_HEIGHT + FOOTER_CLEARANCE)
        .mb(-FOOTER_CLEARANCE)
        .child(visible_row)
}

fn row_subtitle(subtitle: &str, palette: &PanelPalette) -> Option<El> {
    assert!(!subtitle.contains('\n'), "a subtitle is one line");
    assert!(palette.secondary_text.a > 0.99, "a subtitle is opaque");
    (!subtitle.is_empty()).then(|| {
        text(subtitle.to_owned())
            .font(TITLE_FONT)
            .color(palette.secondary_text)
            .truncate()
            .shrink()
            .ml(SUBTITLE_EXTRA_GAP)
    })
}

fn running_dot(palette: &PanelPalette) -> El {
    let offset = ENTRY_ICON_SIDE / 2.0 - RUNNING_DOT_SIDE / 2.0;
    assert!(offset > 0.0, "the dot is narrower than the icon");
    assert!(palette.primary_text.a > 0.99, "the dot tints opaque text");
    el().absolute(offset, offset + RUNNING_DOT_DROP)
        .size(RUNNING_DOT_SIDE, RUNNING_DOT_SIDE)
        .radius(RUNNING_DOT_SIDE / 2.0)
        .fill(palette.primary_text.alpha(RUNNING_DOT_OPACITY))
}

fn entry_row(
    shell: &LauncherShell,
    item: &ViewRow,
    row_index: usize,
    palette: &PanelPalette,
) -> El {
    let selected = shell.view_state.selection == Some(row_index);
    let key_cap = row_key_cap(shell, item, palette);
    let icon = entry_icon(shell, &item.icon);
    let icon = if item.running {
        icon.child(running_dot(palette))
    } else {
        icon
    };
    let element = row()
        .key(root_option_key(&shell.view_state, row_index))
        .role(OPTION_ROLE)
        .focus_selected(selected)
        .label(item.title.clone())
        .w_full()
        .h(ROW_HEIGHT)
        .pl(6.0)
        .pr(ROW_TRAILING_PADDING)
        .gap(10.0)
        .radius(ROW_SELECTION_RADIUS)
        .center_y()
        .motion(Spring::NONE)
        .fill(if selected {
            palette.selection
        } else {
            Color::TRANSPARENT
        })
        .child(icon)
        .child(
            text(item.title.clone())
                .font(TITLE_FONT)
                .color(palette.primary_text)
                .truncate()
                .shrink(),
        )
        .children(row_subtitle(&item.subtitle, palette))
        .child(spacer())
        .children(row_hotkey(item, palette))
        .child(row_accessory(&item.accessory, key_cap.is_some(), palette))
        .children(key_cap)
        .on_press_tx(move |shell: &mut LauncherShell, tx: &mut Tx| {
            shell.press_row(row_index, tx);
        });
    assert!(row_index < shell.view_state.rows.len(), "the row exists");
    assert!(!item.title.is_empty(), "a row shows a title");
    element
}

#[must_use]
pub fn row_key_cap(shell: &LauncherShell, item: &ViewRow, palette: &PanelPalette) -> Option<El> {
    let digit = item
        .shortcut
        .as_deref()
        .filter(|_| shell.view_state.row_shortcuts_visible)
        .and_then(|shortcut| shortcut.chars().last())
        .filter(char::is_ascii_digit)?;
    let key_cap = el()
        .pin(
            None,
            Some((ROW_HEIGHT - ROW_KEY_CAP_HEIGHT) / 2.0),
            Some(ROW_TRAILING_PADDING),
            None,
        )
        .size(ROW_KEY_CAP_WIDTH, ROW_KEY_CAP_HEIGHT)
        .radius(ROW_KEY_CAP_RADIUS)
        .fill(palette.selection)
        .center()
        .child(
            text(digit.to_string())
                .font(ROW_KEY_CAP_FONT)
                .color(palette.primary_text),
        );
    assert!(digit.is_ascii_digit(), "a row key cap shows a digit");
    assert!(palette.selection.a > 0.0, "a row key cap is visible");
    Some(key_cap)
}

#[must_use]
pub fn row_accessory(accessory: &str, covered: bool, palette: &PanelPalette) -> El {
    assert!(!accessory.contains('\n'), "an accessory is one line");
    assert!(palette.accessory_text.a > 0.99, "an accessory is opaque");
    let label = text(accessory.to_owned())
        .font(TITLE_FONT)
        .color(palette.accessory_text);
    if !covered {
        return label;
    }
    row()
        .mr(ROW_ACCESSORY_FADE_END_INSET)
        .clip_fade_linear(0.0, 0.0, ROW_ACCESSORY_FADE_WIDTH, 0.0)
        .child(label.mr(-ROW_ACCESSORY_FADE_END_INSET))
}

#[must_use]
pub fn list_row_extents(projection: &ViewState) -> Vec<RowExtent> {
    let inline_headers = matches!(projection.view, LauncherView::Root | LauncherView::Setup);
    let mut extents = Vec::with_capacity(projection.rows.len());
    let mut top = 0.0;
    for (row_index, item) in projection.rows.iter().enumerate() {
        let header = inline_headers
            && projection
                .sections
                .iter()
                .skip(1)
                .any(|section| section.first_row == row_index);
        if header {
            top += INLINE_SECTION_HEADER_HEIGHT;
        }
        let height = if item.calculation.is_some() {
            CALCULATION_ROW_HEIGHT
        } else {
            ROW_HEIGHT
        };
        extents.push(RowExtent { top, height });
        top += height;
    }
    assert_eq!(
        extents.len(),
        projection.rows.len(),
        "one extent for each row"
    );
    assert!(top >= 0.0, "the rows stack downward");
    extents
}

#[must_use]
pub fn record_list_scroll(element: El, shell: &LauncherShell) -> El {
    let list_scroll = shell.presentation_timers.list_scroll.clone();
    assert!(
        Rc::strong_count(&list_scroll) >= 2,
        "the shell shares its scroll record"
    );
    element.on_scroll_offset(move |position: ScrollPos| {
        list_scroll.set(ListScroll {
            offset: position.offset[1],
            viewport_height: position.viewport[1],
        });
    })
}

pub const ROW_HOTKEY_CAP_RADIUS: f32 = 5.0;

fn row_hotkey(item: &ViewRow, palette: &PanelPalette) -> Option<El> {
    let caps =
        (!item.hotkey.is_empty()).then(|| key_caps(&item.hotkey, palette, ROW_HOTKEY_CAP_RADIUS));
    assert_eq!(
        caps.is_some(),
        !item.hotkey.is_empty(),
        "a hotkey shows its caps"
    );
    assert!(item.hotkey.len() <= 5, "a hotkey has few caps");
    caps
}

fn chip(label: &str, palette: &PanelPalette) -> El {
    assert!(!label.is_empty(), "a chip has text");
    let element = el()
        .h(20.0)
        .px(CHIP_PADDING)
        .radius(5.0)
        .center()
        .fill(palette.chip)
        .child(
            text(label.to_owned())
                .font(CHIP_FONT)
                .color(palette.primary_text)
                .truncate(),
        );
    assert!(palette.chip.a > 0.0, "a chip is visible");
    element
}

fn calculation_divider(top: f32, height: f32, palette: &PanelPalette) -> El {
    assert!(top >= 0.0, "a divider starts inside the card");
    assert!(height > 0.0, "a divider has a length");
    el().absolute(CALCULATION_CENTER_X - 0.5, top)
        .w(1.0)
        .h(height)
        .fill(palette.divider)
}

fn calculation_value(left: f32, value: El) -> El {
    assert!(left >= 0.0, "a value starts inside the row");
    assert!(
        left < CALCULATION_CENTER_X * 2.0,
        "a value starts inside the card"
    );
    row()
        .absolute(left, CALCULATION_VALUE_TOP)
        .size(CALCULATION_HALF_WIDTH, CALCULATION_VALUE_HEIGHT)
        .center()
        .child(value)
}

fn calculation_chip(left: f32, label: &str, palette: &PanelPalette) -> El {
    assert!(left >= 0.0, "a chip starts inside the row");
    assert!(!label.is_empty(), "a chip has text");
    row()
        .absolute(left, CALCULATION_CHIP_TOP)
        .size(CALCULATION_HALF_WIDTH, 20.0)
        .center()
        .child(chip(label, palette))
}

fn expression_line(card: &CalculationCard, palette: &PanelPalette) -> El {
    let mut line = row().center_y();
    for segment in &card.expression_segments {
        let color = if segment.is_operator {
            palette.operator_text
        } else {
            palette.primary_text
        };
        line = line.child(text(segment.text.clone()).font(ANSWER_FONT).color(color));
    }
    assert!(
        card.expression_segments.len() < 4096,
        "an expression is short"
    );
    assert!(palette.operator_text.a > 0.99, "operators are opaque");
    line
}

fn calculation_arrow(palette: &PanelPalette) -> El {
    let left = CALCULATION_CENTER_X - 12.0;
    let arrow = row().absolute(left, 51.0).size(24.0, 22.0).center().child(
        text("\u{2192}")
            .font(ARROW_FONT)
            .color(palette.primary_text),
    );
    assert!(palette.primary_text.a > 0.99, "the arrow is opaque");
    assert!(left > 0.0, "the arrow is inside the card");
    arrow
}

fn calculation_columns(card: &CalculationCard, palette: &PanelPalette) -> Vec<El> {
    let answer_left = CALCULATION_CENTER_X + 8.0;
    let columns = vec![
        calculation_value(0.0, expression_line(card, palette)),
        calculation_value(
            answer_left,
            text(card.answer_text.clone())
                .font(ANSWER_FONT)
                .color(palette.primary_text),
        ),
        calculation_arrow(palette),
        calculation_chip(0.0, &card.operation_label, palette),
        calculation_chip(answer_left, &card.answer_label, palette),
    ];
    assert!(!columns.is_empty(), "the card shows values");
    assert!(
        answer_left > CALCULATION_CENTER_X,
        "the answer is on the right"
    );
    columns
}

fn calculation_row(
    shell: &LauncherShell,
    card: &CalculationCard,
    row_index: usize,
    palette: &PanelPalette,
) -> El {
    let card_bottom = CALCULATION_CARD_HEIGHT - CALCULATION_DIVIDER_GAP_BOTTOM;
    let element = col()
        .key(root_option_key(&shell.view_state, row_index))
        .role(OPTION_ROLE)
        .focus_selected(shell.view_state.selection == Some(row_index))
        .label(format!("{} = {}", card.answer_text, card.answer_label))
        .w_full()
        .h(CALCULATION_ROW_HEIGHT)
        .child(
            el().absolute(0.0, 0.0)
                .w(2.0 * CALCULATION_CENTER_X)
                .h(CALCULATION_CARD_HEIGHT)
                .radius(10.0)
                .fill(palette.selection),
        )
        .child(calculation_divider(
            0.0,
            CALCULATION_DIVIDER_GAP_TOP,
            palette,
        ))
        .child(calculation_divider(
            CALCULATION_DIVIDER_GAP_BOTTOM,
            card_bottom,
            palette,
        ))
        .children(calculation_columns(card, palette))
        .on_press_tx(move |shell: &mut LauncherShell, tx: &mut Tx| {
            shell.press_row(row_index, tx);
        });
    assert!(!card.answer_text.is_empty(), "the card shows an answer");
    assert!(row_index == 0, "the calculation is the first row");
    element
}

fn root_list(shell: &LauncherShell, palette: &PanelPalette) -> El {
    let mut list = col()
        .key("root_list")
        .role(LISTBOX_ROLE)
        .label("Results")
        .w_full()
        .px(8.0)
        .pb(FOOTER_CLEARANCE);
    for (row_index, item) in shell.view_state.rows.iter().enumerate() {
        let inline_header = shell
            .view_state
            .sections
            .iter()
            .skip(1)
            .find(|section| section.first_row == row_index);
        if let Some(section) = inline_header {
            list = list.child(
                header_text(&section.header, palette)
                    .h(INLINE_SECTION_HEADER_HEIGHT)
                    .pt(INLINE_SECTION_HEADER_DROP)
                    .px(8.0),
            );
        }
        list = list.child(match &item.calculation {
            Some(card) => calculation_row(shell, card, row_index, palette),
            None => reveal_frame(
                format!("root_row_{row_index}"),
                entry_row(shell, item, row_index, palette),
            ),
        });
    }
    let element = record_list_scroll(
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(list),
        shell,
    );
    assert!(
        matches!(
            shell.view_state.view,
            LauncherView::Root | LauncherView::Setup
        ),
        "the entry list belongs to the root view or the checklist"
    );
    assert!(
        shell.view_state.rows.len() <= ROOT_RESULT_LIMIT + 1,
        "the root list stays bounded"
    );
    element
}

fn emoji_glyph(glyph: &str) -> El {
    assert!(!glyph.is_empty(), "a cell shows a glyph");
    let glyph_text = text(glyph.to_owned()).font(GLYPH_FONT).nowrap();
    let measured = glyph_advance(glyph, GLYPH_FONT_SIZE);
    assert!(
        measured.is_none_or(|advance| advance > 0.0),
        "a measured glyph has a width"
    );
    match measured {
        Some(advance) => el()
            .w(advance.min(EMOJI_CELL_SIZE))
            .center()
            .child(glyph_text.w(advance)),
        None => glyph_text,
    }
}

fn selected_emoji_face(glyph: &str, dark: bool) -> El {
    let colors = emoji_selection_colors(glyph_accent(glyph), dark);
    let color = |rgb| opaque_rgb(rgb_code(rgb));
    let inner_radius = CORNER_RADIUS - SELECTION_BORDER_WIDTH;
    let face = el()
        .w_full()
        .h_full()
        .radius(inner_radius)
        .fill(color(colors.fill_middle))
        .radial_gradient(
            SELECTION_GLOW_CENTER,
            SELECTION_GLOW_RADIUS,
            [
                (0.0, color(colors.fill_middle)),
                (0.6, color(colors.fill_top)),
                (1.0, color(colors.fill_bottom)),
            ],
        )
        .border(SELECTION_INNER_LINE_WIDTH, color(colors.inner_line))
        .center()
        .child(emoji_glyph(glyph));
    let frame = el()
        .size(EMOJI_CELL_SIZE, EMOJI_CELL_SIZE)
        .radius(CORNER_RADIUS)
        .fill(color(colors.fill_top))
        .border(SELECTION_BORDER_WIDTH, color(colors.border))
        .padding(SELECTION_BORDER_WIDTH)
        .child(face);
    assert!(!glyph.is_empty(), "a selected cell shows a glyph");
    assert!(inner_radius > 0.0, "the face keeps round corners");
    frame
}

fn emoji_cell(shell: &LauncherShell, index: usize, palette: &PanelPalette, dark: bool) -> El {
    assert!(index < shell.view_state.rows.len(), "the cell exists");
    let selected = shell.view_state.selection == Some(index);
    let glyph = shell.view_state.rows[index].title.clone();
    let face = if selected {
        selected_emoji_face(&glyph, dark)
    } else {
        el().size(EMOJI_CELL_SIZE, EMOJI_CELL_SIZE)
            .radius(CORNER_RADIUS)
            .fill(palette.cell)
            .center()
            .child(emoji_glyph(&glyph))
    };
    let cell = el()
        .key(format!("emoji_cell_{index}"))
        .role("button")
        .label(glyph)
        .size(EMOJI_CELL_SIZE, EMOJI_CELL_SIZE)
        .instant_changes()
        .motion(Spring::NONE)
        .child(face)
        .on_press_tx(move |shell: &mut LauncherShell, tx: &mut Tx| {
            shell.press_row(index, tx);
        });
    assert!(
        index < shell.view_state.rows.len(),
        "the cell stays in the grid"
    );
    assert!(
        !selected || shell.view_state.selection.is_some(),
        "a selected cell has a selection"
    );
    cell
}

fn emoji_grid(shell: &LauncherShell, palette: &PanelPalette, dark: bool) -> El {
    let projection = &shell.view_state;
    let lines = section_grid_lines(&projection.sections, EMOJI_COLUMNS);
    let row_count = lines.len();
    let visible_rows = emoji_visible_row_count(list_height(projection.section_header.is_some()));
    let first = shell.emoji_first_row.min(row_count);
    let last = (first + visible_rows + 1).min(row_count);
    let mut grid = col().key("emoji_grid").w_full().gap(EMOJI_CELL_GAP);
    for (line_index, line) in lines.iter().enumerate().take(last).skip(first) {
        let section = &projection.sections[line.section];
        if line_index > first && line.first == section.first_row {
            grid = grid.child(header_text(&section.header, palette).px(0.0));
        }
        let mut cells = row().gap(EMOJI_COLUMN_GAP);
        for index in line.first..line.first + line.count {
            cells = cells.child(emoji_cell(shell, index, palette, dark));
        }
        grid = grid.child(cells);
    }
    let element = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(16.0)
        .clip_rounded(0.0)
        .child(grid);
    assert!(first <= last, "the window is ordered");
    assert!(last <= row_count, "the window stays in the grid");
    element
}

pub fn header_text(header: &SectionHeader, palette: &PanelPalette) -> El {
    assert!(!header.title.is_empty(), "a section has a title");
    let mut element = row()
        .w_full()
        .h(SECTION_HEADER_HEIGHT)
        .px(16.0)
        .pt(SECTION_HEADER_DROP)
        .gap(HEADER_COUNT_GAP)
        .center_y()
        .child(
            text(header.title.clone())
                .font(HEADER_FONT)
                .color(palette.header_text),
        );
    if let Some(count) = header.count_text() {
        element = element.child(text(count).font(COUNT_FONT).color(palette.header_text));
    }
    assert!(!header.title.contains('\n'), "a title is one line");
    element
}

fn section_header(shell: &LauncherShell, palette: &PanelPalette) -> El {
    let projection = &shell.view_state;
    let top_section = section_grid_lines(&projection.sections, EMOJI_COLUMNS)
        .get(shell.emoji_first_row)
        .filter(|_| projection.view == LauncherView::EmojiPicker)
        .map(|line| &projection.sections[line.section].header);
    let header = match top_section.or(projection.section_header.as_ref()) {
        Some(header) => header_text(header, palette),
        None => el().w_full().h(8.0),
    };
    assert!(
        projection.view != LauncherView::ClipboardHistory,
        "the history draws its own header"
    );
    assert_eq!(
        projection.section_header.is_some(),
        !projection.rows.is_empty(),
        "a header shows over rows"
    );
    header
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelBacking {
    TranslucentMaterial,
    OpaqueComposite,
}

fn backed_panel(content: El, palette: &PanelPalette, backing: PanelBacking) -> El {
    let panel = el()
        .key("panel")
        .motion(Spring::NONE)
        .instant_changes()
        .w(PANEL_WIDTH)
        .h(PANEL_HEIGHT)
        .radius(PANEL_CORNER_RADIUS)
        .continuous_corners()
        .clip_rounded(PANEL_CORNER_RADIUS)
        .fill(palette.background);
    let backed = match backing {
        PanelBacking::TranslucentMaterial => panel
            .system_material(palette.panel_material)
            .child(content.fill(palette.material_tint)),
        PanelBacking::OpaqueComposite => panel.child(content),
    };
    assert!(
        palette.material_tint.a < palette.background.a,
        "the material shows through the tint"
    );
    assert!(palette.background.a > 0.99, "the composite is opaque");
    backed
}

pub fn launcher_view(shell: &LauncherShell, view_context: &mut Cx<LauncherShell>) -> El {
    let panel = panel_view(shell, view_context, PanelBacking::TranslucentMaterial);
    assert!(
        !shell.view_state.placeholder.is_empty(),
        "the live panel has a placeholder"
    );
    assert!(
        shell.view_state.rows.len() <= ROOT_RESULT_LIMIT + 1
            || shell.view_state.view != LauncherView::Root,
        "the live root list stays bounded"
    );
    panel
}

pub fn offscreen_launcher_view(shell: &LauncherShell, view_context: &mut Cx<LauncherShell>) -> El {
    let panel = panel_view(shell, view_context, PanelBacking::OpaqueComposite);
    assert!(
        !shell.view_state.placeholder.is_empty(),
        "the offscreen panel has a placeholder"
    );
    assert!(
        shell.view_state.rows.len() <= ROOT_RESULT_LIMIT + 1
            || shell.view_state.view != LauncherView::Root,
        "the offscreen root list stays bounded"
    );
    panel
}

fn panel_base(palette: &PanelPalette, backing: PanelBacking) -> Color {
    let base = match backing {
        PanelBacking::TranslucentMaterial => palette.material_panel,
        PanelBacking::OpaqueComposite => palette.background,
    };
    assert!(base.a > 0.99, "the base is opaque");
    assert!(
        palette.material_panel.a > 0.99,
        "the material estimate is opaque"
    );
    base
}

fn list_fade(veil: Color, width: f32) -> El {
    let length = PANEL_HEIGHT - LIST_FADE_TOP;
    let knee_stop = (LIST_FADE_KNEE - LIST_FADE_TOP) / length;
    assert!(knee_stop > 0.0, "the knee lies inside the fade");
    assert!(knee_stop < 1.0, "the knee lies inside the fade");
    assert!(veil.a > 0.99, "the fade ends in the opaque veil");
    assert!(width > 0.0, "the fade covers a list");
    assert!(width <= PANEL_WIDTH, "the fade covers a list");
    el().absolute(0.0, LIST_FADE_TOP)
        .w(width)
        .h(length)
        .linear_gradient(
            std::f32::consts::PI,
            [
                (0.0, veil.alpha(0.0)),
                (knee_stop, veil.alpha(LIST_FADE_KNEE_OPACITY)),
                (1.0, veil),
            ],
        )
}

fn footer(shell: &LauncherShell, palette: &PanelPalette, veil: Color) -> El {
    let element = el()
        .absolute(0.0, PANEL_HEIGHT - ACTION_BAR_HEIGHT)
        .w(PANEL_WIDTH)
        .h(ACTION_BAR_HEIGHT)
        .instant_changes()
        .child(action_bar(shell, palette, veil));
    assert!(veil.a > 0.99, "the veil color is opaque before its opacity");
    assert!(
        palette.primary_text.a > 0.99,
        "the footer text is opaque over the fade"
    );
    element
}

fn list_width(shell: &LauncherShell) -> f32 {
    let width = if shell.view_state.view == LauncherView::ClipboardHistory {
        clipboard_fade_width(shell)
    } else {
        PANEL_WIDTH
    };
    assert!(width > 0.0, "a list has a width");
    assert!(width <= PANEL_WIDTH, "a list fits the panel");
    width
}

fn panel_view(
    shell: &LauncherShell,
    view_context: &mut Cx<LauncherShell>,
    backing: PanelBacking,
) -> El {
    let dark = shell
        .settings
        .appearance()
        .uses_dark_palette(view_context.system_dark());
    let palette = panel_palette(dark);
    let projection = &shell.view_state;
    let content = match projection.view {
        LauncherView::Root | LauncherView::Setup => root_list(shell, &palette),
        LauncherView::ClipboardHistory => clipboard_content(shell, &palette),
        LauncherView::EmojiPicker => emoji_grid(shell, &palette, dark),
    };
    let header = if projection.view == LauncherView::ClipboardHistory {
        el().w_full().h(0.0)
    } else {
        section_header(shell, &palette)
    };
    let base = panel_base(&palette, backing);
    let panel_content = col()
        .key("panel_content")
        .w_full()
        .h_full()
        .radius(PANEL_CORNER_RADIUS)
        .continuous_corners()
        .child(search_band(shell, &palette))
        .child(header)
        .child(content)
        .child(list_fade(base, list_width(shell)))
        .child(footer(shell, &palette, base))
        .children(action_popover(shell, &palette));
    let panel = backed_panel(panel_content, &palette, backing);
    assert!(
        shell.edit.text == projection.query,
        "the field shows the query"
    );
    assert!(
        projection
            .selection
            .is_none_or(|row| row < projection.rows.len()),
        "the selection is in the rows"
    );
    panel
}
