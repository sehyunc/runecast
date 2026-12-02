use crate::shell::action_bar_view::key_caps;
use crate::shell::launcher_shell::{ACTION_FIELD_KEY, LauncherShell};
use crate::shell::launcher_view::{
    PANEL_HEIGHT, PANEL_WIDTH, PanelPalette, SEARCH_BAND_HEIGHT, SELECTION_TINT_OPACITY,
};
use crate::shell::system_symbol_rasterization::{SymbolTint, action_symbol_style};
use launcher_core::action_panel::ACTION_COUNT_MAX;
use launcher_core::launcher_navigation::LauncherView;
use launcher_core::view_state::{ActionPanelRow, ActionPanelView, IconKey};
use rune::tok::TextStyle;
use rune::{Anim, Color, El, KeyEvent, Spring, SurfaceFit, Tx, col, el, row, text, text_input};
use rune_launcher::model::list_accessibility::{
    LISTBOX_ROLE, OPTION_ROLE, action_option_key, active_action_key,
};
use rune_launcher::model::motion_plan::{popover_curves, popover_transition};

pub const POPOVER_WIDTH: f32 = 350.0;
pub const POPOVER_CORNER_RADIUS: f32 = 16.0;
pub const POPOVER_EDGE_MARGIN: f32 = 8.0;
pub const POPOVER_LIST_TOP_PADDING: f32 = 6.0;
pub const POPOVER_LIST_BOTTOM_PADDING: f32 = 8.5;
pub const POPOVER_LIST_INSET: f32 = 8.0;
pub const ACTION_ROW_INSET: f32 = 7.0;
pub const ACTION_ICON_GAP: f32 = 7.0;
pub const POPOVER_TEXT_INSET: f32 = 16.0;
pub const ACTION_ROW_HEIGHT: f32 = 36.0;
pub const ACTION_TITLE_ROW_HEIGHT: f32 = 26.5;
pub const ACTION_TITLE_TOP_INSET: f32 = 12.5;
pub const ACTION_SEARCH_HEIGHT: f32 = 39.5;
pub const ACTION_SEPARATOR_HEIGHT: f32 = 17.0;
pub const HAIRLINE_WIDTH: f32 = 0.5;
pub const SEARCH_DIVIDER_GAP: f32 = 2.0;
pub const SEARCH_DIVIDER_HEIGHT: f32 = 2.0 * HAIRLINE_WIDTH + SEARCH_DIVIDER_GAP;
const _: () = assert!(
    SEARCH_DIVIDER_HEIGHT > 2.0 * HAIRLINE_WIDTH,
    "the divider lines have a gap"
);
pub const ACTION_ICON_SIDE: f32 = 18.0;
pub const ACTION_KEY_CAP_RADIUS: f32 = 6.0;
pub const POPOVER_SHADOW_OFFSET: f32 = 10.0;
pub const POPOVER_SHADOW_BLUR: f32 = 30.0;
pub const POPOVER_BACKDROP_BLUR: f32 = 20.0;
pub const ACTION_TITLE_FONT: TextStyle = TextStyle::new(13.5, 400.0);
pub const ACTION_HEADING_FONT: TextStyle = TextStyle::new(12.0, 400.0);
pub const ACTION_SEARCH_FONT: TextStyle = TextStyle::new(13.0, 400.0);
pub const NO_ACTIONS_TITLE: &str = "No matching actions";

#[must_use]
pub fn separator_count(panel: &ActionPanelView) -> usize {
    let count = panel
        .rows
        .windows(2)
        .filter(|pair| pair[0].group != pair[1].group)
        .count();
    assert!(
        count < panel.rows.len().max(1),
        "a separator sits between rows"
    );
    assert!(count <= ACTION_COUNT_MAX, "the separators are few");
    count
}

#[must_use]
pub fn popover_height(panel: &ActionPanelView, heading_shown: bool) -> f32 {
    let row_count = u16::try_from(panel.rows.len().max(1)).expect("the actions are few");
    let separators = u16::try_from(separator_count(panel)).expect("the separators are few");
    let heading = if heading_shown {
        ACTION_TITLE_ROW_HEIGHT
    } else {
        0.0
    };
    let height = heading
        + POPOVER_LIST_TOP_PADDING
        + POPOVER_LIST_BOTTOM_PADDING
        + f32::from(row_count) * ACTION_ROW_HEIGHT
        + f32::from(separators) * ACTION_SEPARATOR_HEIGHT
        + SEARCH_DIVIDER_HEIGHT
        + ACTION_SEARCH_HEIGHT;
    assert!(height > ACTION_SEARCH_HEIGHT, "the popover lists an action");
    assert!(
        height < PANEL_HEIGHT - SEARCH_BAND_HEIGHT - POPOVER_EDGE_MARGIN,
        "the popover fits below the search band"
    );
    height
}

fn action_symbol(shell: &LauncherShell, item: &ActionPanelRow, palette: &PanelPalette) -> El {
    let tint = if palette.primary_text.r > 0.5 {
        SymbolTint::White
    } else {
        SymbolTint::Black
    };
    let image = match item.icon {
        IconKey::Symbol(symbol) => {
            shell.symbol_image(symbol.system_name(), tint, action_symbol_style(symbol))
        }
        _ => None,
    };
    let element = match image {
        Some(image) => el()
            .size(ACTION_ICON_SIDE, ACTION_ICON_SIDE)
            .pixels_fit(image.pixels(), SurfaceFit::Fit),
        None => el().size(ACTION_ICON_SIDE, ACTION_ICON_SIDE),
    };
    assert!(
        matches!(item.icon, IconKey::Symbol(_) | IconKey::None),
        "an action shows a system symbol"
    );
    assert!(palette.primary_text.a > 0.99, "the symbol tint is opaque");
    element
}

fn action_separator(palette: &PanelPalette) -> El {
    let gap = (ACTION_SEPARATOR_HEIGHT - HAIRLINE_WIDTH) / 2.0;
    assert!(gap > 0.0, "a separator has room around its line");
    assert!(palette.divider.a > 0.0, "a separator is visible");
    el().w_full()
        .h(ACTION_SEPARATOR_HEIGHT)
        .py(gap)
        .child(el().w_full().h(HAIRLINE_WIDTH).fill(palette.divider))
}

fn search_divider(palette: &PanelPalette) -> El {
    assert!(palette.divider.a > 0.0, "a divider is visible");
    assert!(palette.divider.a < 1.0, "a divider is a faint line");
    col()
        .w_full()
        .h(SEARCH_DIVIDER_HEIGHT)
        .gap(SEARCH_DIVIDER_GAP)
        .child(
            row()
                .w_full()
                .px(POPOVER_LIST_INSET)
                .child(el().w_full().h(HAIRLINE_WIDTH).fill(palette.divider)),
        )
        .child(el().w_full().h(HAIRLINE_WIDTH).fill(palette.divider))
}

fn action_row(
    shell: &LauncherShell,
    item: &ActionPanelRow,
    index: usize,
    palette: &PanelPalette,
) -> El {
    let selected = shell
        .view_state
        .action_panel
        .as_ref()
        .is_some_and(|panel| panel.selection == Some(index));
    let title_color = if item.destructive {
        palette.destructive_text
    } else {
        palette.primary_text
    };
    let element = row()
        .key(action_option_key(index))
        .role(OPTION_ROLE)
        .focus_selected(selected)
        .label(item.title.clone())
        .w_full()
        .h(ACTION_ROW_HEIGHT)
        .px(ACTION_ROW_INSET)
        .gap(ACTION_ICON_GAP)
        .radius(6.0)
        .continuous_corners()
        .center_y()
        .motion(Spring::NONE)
        .fill(if selected {
            palette.selection
        } else {
            Color::TRANSPARENT
        })
        .child(action_symbol(shell, item, palette))
        .child(
            text(item.title.clone())
                .font(ACTION_TITLE_FONT)
                .color(title_color)
                .truncate()
                .grow(1.0),
        )
        .children(
            (!item.key_caps.is_empty())
                .then(|| key_caps(&item.key_caps, palette, ACTION_KEY_CAP_RADIUS)),
        )
        .on_press_tx(move |shell: &mut LauncherShell, tx: &mut Tx| {
            shell.press_action(index, tx);
        });
    assert!(!item.title.is_empty(), "an action shows a title");
    assert!(
        item.key_caps.len() <= ACTION_COUNT_MAX,
        "an action shows few keys"
    );
    element
}

fn action_list(shell: &LauncherShell, panel: &ActionPanelView, palette: &PanelPalette) -> El {
    let mut list = col()
        .key("action_list")
        .role(LISTBOX_ROLE)
        .label("Actions")
        .w_full()
        .px(POPOVER_LIST_INSET)
        .pt(POPOVER_LIST_TOP_PADDING)
        .pb(POPOVER_LIST_BOTTOM_PADDING);
    for (index, item) in panel.rows.iter().enumerate() {
        if index > 0 && panel.rows[index - 1].group != item.group {
            list = list.child(action_separator(palette));
        }
        list = list.child(action_row(shell, item, index, palette));
    }
    if panel.rows.is_empty() {
        list = list.child(
            row()
                .w_full()
                .h(ACTION_ROW_HEIGHT)
                .px(8.0)
                .center_y()
                .child(
                    text(NO_ACTIONS_TITLE)
                        .font(ACTION_TITLE_FONT)
                        .color(palette.secondary_text),
                ),
        );
    }
    assert!(
        panel.selection.is_none_or(|index| index < panel.rows.len()),
        "the selection is a row"
    );
    assert!(palette.selection.a > 0.0, "a selection is visible");
    list
}

fn action_heading(title: &str, palette: &PanelPalette) -> El {
    assert!(!title.is_empty(), "a heading has text");
    assert!(palette.secondary_text.a > 0.99, "the heading is opaque");
    row()
        .w_full()
        .h(ACTION_TITLE_ROW_HEIGHT)
        .px(POPOVER_TEXT_INSET)
        .pt(ACTION_TITLE_TOP_INSET)
        .center_y()
        .child(
            text(title.to_owned())
                .font(ACTION_HEADING_FONT)
                .color(palette.secondary_text)
                .truncate(),
        )
}

fn action_search(shell: &LauncherShell, panel: &ActionPanelView, palette: &PanelPalette) -> El {
    let field = text_input(&shell.action_edit, ACTION_SEARCH_FONT)
        .key(ACTION_FIELD_KEY)
        .label("Search for actions")
        .active_descendant(active_action_key(panel))
        .single_line()
        .grow(1.0)
        .color(palette.primary_text)
        .placeholder(panel.placeholder.clone(), palette.placeholder_text)
        .on_edit(|shell: &mut LauncherShell| &mut shell.action_edit)
        .on_input_key(|shell: &mut LauncherShell, event: &KeyEvent, tx: &mut Tx| {
            shell.handle_key(event, tx)
        })
        .caret(
            palette.primary_text,
            palette.primary_text.alpha(SELECTION_TINT_OPACITY),
        )
        .on_input_change(|shell: &mut LauncherShell, tx: &mut Tx| shell.action_query_changed(tx))
        .on_submit(|shell: &mut LauncherShell, tx: &mut Tx| shell.activate_selection(tx));
    assert!(!panel.placeholder.is_empty(), "the field has a placeholder");
    assert!(
        shell.action_edit.text == panel.query,
        "the field shows the action query"
    );
    row()
        .w_full()
        .h(ACTION_SEARCH_HEIGHT)
        .px(POPOVER_TEXT_INSET)
        .center_y()
        .child(field)
}

fn popover_heading(shell: &LauncherShell, panel: &ActionPanelView) -> Option<String> {
    let projection = &shell.view_state;
    let selected_title = projection
        .selection
        .filter(|_| projection.view != LauncherView::EmojiPicker)
        .and_then(|row| projection.rows.get(row))
        .filter(|item| item.calculation.is_none())
        .map(|item| item.title.clone());
    let heading = panel.title.clone().or(selected_title);
    assert!(
        heading.as_ref().is_none_or(|title| !title.is_empty()),
        "a heading has text"
    );
    assert!(
        panel.title.is_none() || heading == panel.title,
        "the core title leads"
    );
    heading
}

#[must_use]
pub fn action_popover(shell: &LauncherShell, palette: &PanelPalette) -> Option<El> {
    let panel = shell.view_state.action_panel.as_ref()?;
    let heading = popover_heading(shell, panel);
    let height = popover_height(panel, heading.is_some());
    let left = PANEL_WIDTH - POPOVER_EDGE_MARGIN - POPOVER_WIDTH;
    let top = PANEL_HEIGHT - POPOVER_EDGE_MARGIN - height;
    let mut content = col()
        .w_full()
        .h_full()
        .instant_changes()
        .radius(POPOVER_CORNER_RADIUS)
        .continuous_corners()
        .clip_rounded(POPOVER_CORNER_RADIUS);
    if let Some(title) = &heading {
        content = content.child(action_heading(title, palette));
    }
    content = content
        .child(action_list(shell, panel, palette))
        .child(search_divider(palette))
        .child(action_search(shell, panel, palette));
    let (enter, exit) = popover_curves();
    let popover = el()
        .key("action_panel")
        .animated_changes()
        .transition(popover_transition())
        .transition_motion(enter, exit)
        .frame_motion(Anim::INSTANT)
        .absolute(left, top)
        .w(POPOVER_WIDTH)
        .h(height)
        .radius(POPOVER_CORNER_RADIUS)
        .continuous_corners()
        .backdrop_blur(POPOVER_BACKDROP_BLUR)
        .fill(palette.popover_fill)
        .border(1.0, palette.popover_border)
        .shadow(
            POPOVER_SHADOW_OFFSET,
            POPOVER_SHADOW_BLUR,
            palette.popover_shadow,
        )
        .child(content);
    assert!(left > 0.0, "the popover starts inside the panel");
    assert!(top > 0.0, "the popover stays below the search band");
    assert!(
        palette.popover_fill.a < 1.0,
        "the blurred rows show through the popover"
    );
    assert!(
        palette.popover_fill.a > 0.3,
        "the popover fill veils the blurred rows"
    );
    Some(popover)
}
