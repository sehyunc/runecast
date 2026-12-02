use crate::shell::launcher_shell::LauncherShell;
use crate::shell::launcher_view::{
    ACTION_BAR_HEIGHT, FOOTER_CLEARANCE, PANEL_HEIGHT, PANEL_WIDTH, PanelPalette, ROW_HEIGHT,
    SEARCH_BAND_HEIGHT, SECTION_HEADER_HEIGHT, header_text, opaque_rgb, record_list_scroll,
    reveal_frame, row_key_cap,
};
use launcher_core::clipboard_presentation::{InformationRow, SOURCE_LABEL};
use launcher_core::launcher_navigation::LauncherView;
use launcher_core::launcher_state::CLIPBOARD_RESULT_LIMIT;
use launcher_core::view_state::{ClipboardDetail, IconKey, ViewRow};
use rune::tok::{Family, TextStyle};
use rune::{
    Color, El, Icon, Image, ScrollSpec, Spring, SurfaceFit, Tx, col, el, row, spacer, text,
};
use rune_launcher::model::list_accessibility::{LISTBOX_ROLE, OPTION_ROLE, clipboard_option_key};
use rune_launcher::model::panel_geometry::centered_image_frame;

pub const CLIPBOARD_SPLIT_X: f32 = 284.0;
pub const DIVIDER_FADE_TOP: f32 = 5.0;
pub const DIVIDER_FADE_BOTTOM: f32 = 36.0;
pub const CLIPBOARD_TITLE_FONT: TextStyle = TextStyle::new(13.5, 400.0);
pub const INFORMATION_FONT: TextStyle = TextStyle::new(11.5, 400.0);
pub const PREVIEW_FONT: TextStyle = TextStyle::new(11.0, 400.0).family(Family::SystemMono);
pub const PREVIEW_CHARACTER_COUNT_MAX: usize = 1200;
pub const PREVIEW_CONTENT_INSET: f32 = 24.0;
pub const PREVIEW_CONTENT_TOP: f32 = 20.5;
pub const INFORMATION_TOP: f32 = 235.0;
pub const INFORMATION_ROW_HEIGHT: f32 = 28.0;
pub const INFORMATION_TITLE_HEIGHT: f32 = 21.0;
pub const INFORMATION_INSET: f32 = 16.0;
pub const INFORMATION_LEADING_PADDING: f32 = 8.0;
pub const INFORMATION_TRAILING_PADDING: f32 = 8.5;
pub const DOCUMENT_ICON_SIDE: f32 = 14.0;
pub const ENTRY_TILE_SIDE: f32 = 22.0;
pub const SOURCE_ICON_SIDE: f32 = 14.0;
pub const SOURCE_ICON_GAP: f32 = -6.0;
pub static WINDOW_ICON: Icon = Icon::svg(
    "window",
    concat!(
        r#"<svg viewBox="0 0 14 14"><rect x="1.25" y="1.75" width="11.5" height="10.5" rx="2.25""#,
        r#" fill="none" stroke="currentColor" stroke-width="1.2"/><line x1="1.5" y1="4.6""#,
        r#" x2="12.5" y2="4.6" stroke="currentColor" stroke-width="1.2"/></svg>"#
    ),
);
pub const THUMBNAIL_RADIUS: f32 = 5.0;
pub const PREVIEW_IMAGE_RADIUS: f32 = 10.0;
pub const PREVIEW_IMAGE_TOP: f32 = 12.0;
pub const PREVIEW_IMAGE_HEIGHT: f32 = 200.0;
pub const MARKUP_PLACEHOLDER_ORIGIN: [f32; 2] = [182.5, 48.5];
pub const MARKUP_PLACEHOLDER_SIDE: f32 = 90.0;
pub static MARKUP_WINDOW_LAYER: Icon = Icon::svg(
    "markup_window",
    concat!(
        r#"<svg viewBox="0 0 90 90"><rect x="10" y="25.3" width="80" height="52" rx="5" fil"#,
        r#"l="currentColor"/></svg>"#,
    ),
);
pub static MARKUP_SEPARATOR_LAYER: Icon = Icon::svg(
    "markup_separator",
    concat!(
        r#"<svg viewBox="0 0 90 90"><line x1="10" y1="35.6" x2="90" y2="35.6" stroke="curre"#,
        r#"ntColor" stroke-width="1"/></svg>"#,
    ),
);
pub static MARKUP_DOTS_LAYER: Icon = Icon::svg(
    "markup_dots",
    concat!(
        r#"<svg viewBox="0 0 90 90"><circle cx="15" cy="30.3" r="2" fill="currentColor"/><c"#,
        r#"ircle cx="20.8" cy="30.3" r="2" fill="currentColor"/><circle cx="27" cy="30.3" r"#,
        r#"="2" fill="currentColor"/></svg>"#,
    ),
);
pub static MARKUP_LENS_LAYER: Icon = Icon::svg(
    "markup_lens",
    concat!(
        r#"<svg viewBox="0 0 90 90"><circle cx="20" cy="32.8" r="16.4" fill="currentColor"/"#,
        r#"></svg>"#,
    ),
);
pub static MARKUP_RING_LAYER: Icon = Icon::svg(
    "markup_ring",
    concat!(
        r#"<svg viewBox="0 0 90 90"><circle cx="20" cy="32.8" r="18.2" fill="none" stroke=""#,
        r#"currentColor" stroke-width="3.7"/></svg>"#,
    ),
);
pub static MARKUP_HANDLE_LAYER: Icon = Icon::svg(
    "markup_handle",
    concat!(
        r#"<svg viewBox="0 0 90 90"><line x1="33.7" y1="47.7" x2="44.3" y2="57.8" stroke="c"#,
        r#"urrentColor" stroke-width="3.5" stroke-linecap="round"/></svg>"#,
    ),
);
pub static MARKUP_LAYERS: [&Icon; 6] = [
    &MARKUP_WINDOW_LAYER,
    &MARKUP_SEPARATOR_LAYER,
    &MARKUP_DOTS_LAYER,
    &MARKUP_LENS_LAYER,
    &MARKUP_RING_LAYER,
    &MARKUP_HANDLE_LAYER,
];
pub const MARKUP_LAYER_COLORS_DARK: [u32; 6] = [
    0x002D_2D2C,
    0x001B_1B1B,
    0x0017_1716,
    0x00FF_FFFF,
    0x00A2_A2A2,
    0x00AB_ABAA,
];
pub const MARKUP_LAYER_COLORS_LIGHT: [u32; 6] = [
    0x00CE_CECD,
    0x00E2_E2E1,
    0x00EC_ECEB,
    0x00FF_FFFF,
    0x0091_9191,
    0x007B_7B7B,
];
pub const MARKUP_LENS_OPACITY: f32 = 0.2;
pub const MARKUP_LENS_LAYER_INDEX: usize = 3;
pub static DOCUMENT_ICON: Icon = Icon::svg(
    "document",
    concat!(
        r#"<svg viewBox="0 0 14 14"><path d="M3.5 1.25h4.6l3.15 3.15v7.1a1.25 1.25 0 0 1-1.25"#,
        r#" 1.25h-6.5a1.25 1.25 0 0 1-1.25-1.25v-9a1.25 1.25 0 0 1 1.25-1.25z" fill="none""#,
        r#" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/><path"#,
        r#" d="M7.9 1.4v3.2h3.2" fill="none" stroke="currentColor" stroke-width="1.3""#,
        r#" stroke-linejoin="round"/></svg>"#
    ),
);

fn image_thumbnail(shell: &LauncherShell, icon: &IconKey) -> Option<El> {
    let IconKey::ClipboardImage { digest, extension } = icon else {
        return None;
    };
    let image = shell.icons.get(&shell.thumbnail_key(*digest, extension))?;
    image.size()?;
    let element = el()
        .size(ENTRY_TILE_SIDE, ENTRY_TILE_SIDE)
        .radius(THUMBNAIL_RADIUS)
        .clip_rounded(THUMBNAIL_RADIUS)
        .pixels_fit(image.pixels(), SurfaceFit::Fill);
    assert!(image.size().is_some(), "a drawn thumbnail is decoded");
    assert!(!extension.is_empty(), "a payload has an extension");
    Some(element)
}

fn entry_tile(shell: &LauncherShell, icon: &IconKey, palette: &PanelPalette) -> El {
    let tile = image_thumbnail(shell, icon).unwrap_or_else(|| document_tile(icon, palette));
    assert!(*icon != IconKey::None, "every entry has an icon");
    assert!(shell.icons.len() < usize::MAX, "the icon cache is bounded");
    tile
}

fn document_tile(icon: &IconKey, palette: &PanelPalette) -> El {
    let symbol = if matches!(icon, IconKey::ClipboardImage { .. }) {
        el().size(14.0, 10.0)
            .radius(2.0)
            .fill(palette.secondary_text)
    } else {
        rune::icon(&DOCUMENT_ICON, DOCUMENT_ICON_SIDE).color(palette.primary_text)
    };
    let tile = el()
        .size(ENTRY_TILE_SIDE, ENTRY_TILE_SIDE)
        .radius(5.0)
        .fill(palette.icon_tile)
        .center()
        .child(symbol);
    assert!(palette.icon_tile.a > 0.0, "the tile is visible");
    assert!(*icon != IconKey::None, "every entry has an icon");
    tile
}

fn clipboard_row(
    shell: &LauncherShell,
    item: &ViewRow,
    row_index: usize,
    palette: &PanelPalette,
) -> El {
    let selected = shell.view_state.selection == Some(row_index);
    let element = row()
        .key(clipboard_option_key(row_index))
        .role(OPTION_ROLE)
        .focus_selected(selected)
        .label(item.title.clone())
        .w_full()
        .h(ROW_HEIGHT)
        .pl(8.0)
        .pr(8.0)
        .gap(12.0)
        .radius(8.0)
        .center_y()
        .motion(Spring::NONE)
        .fill(if selected {
            palette.selection
        } else {
            Color::TRANSPARENT
        })
        .child(entry_tile(shell, &item.icon, palette))
        .child(
            text(item.title.clone())
                .font(CLIPBOARD_TITLE_FONT)
                .color(palette.primary_text)
                .truncate()
                .grow(1.0),
        )
        .children(row_key_cap(shell, item, palette))
        .on_press_tx(move |shell: &mut LauncherShell, tx: &mut Tx| {
            shell.press_row(row_index, tx);
        });
    assert!(row_index < shell.view_state.rows.len(), "the row exists");
    assert!(
        !selected || shell.view_state.selection.is_some(),
        "selected"
    );
    element
}

fn clipboard_list(shell: &LauncherShell, palette: &PanelPalette) -> El {
    let projection = &shell.view_state;
    let mut list = col()
        .key("clipboard_list")
        .role(LISTBOX_ROLE)
        .label("Clipboard history")
        .w_full()
        .px(8.0)
        .pb(FOOTER_CLEARANCE);
    for (row_index, item) in projection.rows.iter().enumerate() {
        list = list.child(reveal_frame(
            format!("clipboard_row_{row_index}"),
            clipboard_row(shell, item, row_index, palette),
        ));
    }
    let header = match &projection.section_header {
        Some(header) => header_text(header, palette),
        None => el().w_full().h(SECTION_HEADER_HEIGHT - 20.0),
    };
    let element = col()
        .w(CLIPBOARD_SPLIT_X)
        .h_full()
        .min_h(0.0)
        .child(header)
        .child(record_list_scroll(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list),
            shell,
        ));
    assert!(
        projection.view == LauncherView::ClipboardHistory,
        "the list belongs to the history"
    );
    assert!(
        projection.rows.len() <= CLIPBOARD_RESULT_LIMIT,
        "the history list stays bounded"
    );
    element
}

fn source_icon(shell: &LauncherShell, information: &InformationRow, palette: &PanelPalette) -> El {
    let source_path = shell
        .view_state
        .clipboard_detail
        .as_ref()
        .and_then(|detail| match &detail.source_icon {
            IconKey::Application { path } => Some(path.clone()),
            _ => None,
        });
    let image = source_path
        .and_then(|path| shell.icons.get(&path).cloned())
        .filter(|image| image.size().is_some());
    let element = match image {
        Some(image) => el()
            .size(SOURCE_ICON_SIDE, SOURCE_ICON_SIDE)
            .pixels_fit(image.pixels(), SurfaceFit::Fit),
        None => rune::icon(&WINDOW_ICON, SOURCE_ICON_SIDE).color(palette.primary_text),
    };
    assert!(
        information.label == SOURCE_LABEL,
        "the icon belongs to the source"
    );
    assert!(palette.primary_text.a > 0.99, "the symbol is opaque");
    element
}

fn information_row(
    shell: &LauncherShell,
    index: usize,
    information: &InformationRow,
    palette: &PanelPalette,
) -> El {
    let width = 750.0 - CLIPBOARD_SPLIT_X - 1.0 - 2.0 * INFORMATION_INSET;
    let element = row()
        .ml(INFORMATION_INSET)
        .w(width)
        .h(INFORMATION_ROW_HEIGHT)
        .pl(INFORMATION_LEADING_PADDING)
        .pr(INFORMATION_TRAILING_PADDING)
        .gap(12.0)
        .radius(6.0)
        .center_y()
        .fill(if index.is_multiple_of(2) {
            palette.stripe
        } else {
            Color::TRANSPARENT
        })
        .child(
            text(information.label.clone())
                .font(INFORMATION_FONT)
                .color(palette.secondary_text),
        )
        .child(spacer())
        .children(
            (information.label == SOURCE_LABEL)
                .then(|| source_icon(shell, information, palette).mr(SOURCE_ICON_GAP)),
        )
        .child(
            text(information.value.clone())
                .font(INFORMATION_FONT)
                .color(palette.primary_text)
                .truncate()
                .shrink(),
        );
    assert!(width > 0.0, "an information row has room");
    assert!(index < 8, "the information rows are few");
    assert!(!information.label.is_empty(), "a row has a label");
    element
}

fn preview_image(image: &Image, width: f32) -> El {
    let natural_size = image
        .size()
        .unwrap_or([1, 1])
        .map(|side| f32::from(u16::try_from(side.max(1)).unwrap_or(u16::MAX)));
    let bounds = [
        PREVIEW_CONTENT_INSET,
        PREVIEW_IMAGE_TOP,
        width,
        PREVIEW_IMAGE_HEIGHT,
    ];
    let [x, y, frame_width, frame_height] = centered_image_frame(natural_size, bounds);
    assert!(frame_width <= width + 0.5, "the image fits the preview");
    assert!(
        frame_height <= PREVIEW_IMAGE_HEIGHT + 0.5,
        "the image fits above the information"
    );
    el().absolute(x, y)
        .size(frame_width, frame_height)
        .radius(PREVIEW_IMAGE_RADIUS)
        .clip_rounded(PREVIEW_IMAGE_RADIUS)
        .pixels_fit(image.pixels(), SurfaceFit::Fill)
}

fn markup_placeholder(palette: &PanelPalette) -> El {
    let dark = palette.primary_text.r > palette.background.r;
    let colors = if dark {
        MARKUP_LAYER_COLORS_DARK
    } else {
        MARKUP_LAYER_COLORS_LIGHT
    };
    let mut placeholder = el()
        .absolute(MARKUP_PLACEHOLDER_ORIGIN[0], MARKUP_PLACEHOLDER_ORIGIN[1])
        .size(MARKUP_PLACEHOLDER_SIDE, MARKUP_PLACEHOLDER_SIDE);
    for (index, (layer, code)) in MARKUP_LAYERS.iter().zip(colors).enumerate() {
        let color = opaque_rgb(code);
        let color = if index == MARKUP_LENS_LAYER_INDEX {
            color.alpha(MARKUP_LENS_OPACITY)
        } else {
            color
        };
        placeholder = placeholder.child(
            rune::icon(layer, MARKUP_PLACEHOLDER_SIDE)
                .color(color)
                .absolute(0.0, 0.0),
        );
    }
    assert!(
        palette.background.a > 0.99,
        "the placeholder sits on an opaque panel"
    );
    assert_eq!(
        MARKUP_LAYERS.len(),
        colors.len(),
        "one color for each layer"
    );
    placeholder
}

fn preview_content(shell: &LauncherShell, detail: &ClipboardDetail, palette: &PanelPalette) -> El {
    let width = 750.0 - CLIPBOARD_SPLIT_X - 1.0 - 2.0 * PREVIEW_CONTENT_INSET;
    let height = INFORMATION_TOP - PREVIEW_CONTENT_TOP - 12.0;
    let content = if let IconKey::ClipboardImage { digest, .. } = &detail.image {
        match &shell.preview_image {
            Some((shown, image)) if shown == digest && image.size().is_some() => {
                preview_image(image, width)
            }
            _ => el()
                .absolute(PREVIEW_CONTENT_INSET, PREVIEW_IMAGE_TOP)
                .size(width, PREVIEW_IMAGE_HEIGHT),
        }
    } else if detail.image == IconKey::ClipboardMarkup {
        markup_placeholder(palette)
    } else {
        let preview: String = detail
            .preview_text
            .chars()
            .take(PREVIEW_CHARACTER_COUNT_MAX)
            .collect();
        col()
            .absolute(PREVIEW_CONTENT_INSET, PREVIEW_CONTENT_TOP)
            .size(width, height)
            .clip_rounded(0.0)
            .child(
                text(preview)
                    .font(PREVIEW_FONT)
                    .color(palette.primary_text)
                    .wrap(),
            )
    };
    assert!(width > 0.0, "the preview has a width");
    assert!(height > 0.0, "the preview has a height");
    content
}

fn clipboard_preview(shell: &LauncherShell, palette: &PanelPalette) -> El {
    let Some(detail) = &shell.view_state.clipboard_detail else {
        return col().grow(1.0).h_full();
    };
    let mut sections = col()
        .w_full()
        .pb(FOOTER_CLEARANCE)
        .child(
            el().w_full()
                .h(INFORMATION_TOP)
                .child(preview_content(shell, detail, palette)),
        )
        .child(
            el().w_full().h(INFORMATION_TITLE_HEIGHT).child(
                text(detail.information_title.clone())
                    .font(INFORMATION_FONT)
                    .color(palette.secondary_text)
                    .absolute(PREVIEW_CONTENT_INSET, 1.0),
            ),
        );
    for (index, information) in detail.information.iter().enumerate() {
        sections = sections.child(information_row(shell, index, information, palette));
    }
    let preview = col()
        .grow(1.0)
        .h_full()
        .min_h(0.0)
        .instant_changes()
        .scroll(ScrollSpec::default())
        .child(sections);
    assert!(
        shell.view_state.selection.is_some(),
        "the preview shows a selected entry"
    );
    assert!(detail.information.len() <= 8, "the information fits");
    preview
}

#[must_use]
pub fn clipboard_fade_width(shell: &LauncherShell) -> f32 {
    let information_count = shell
        .view_state
        .clipboard_detail
        .as_ref()
        .map_or(0, |detail| detail.information.len());
    let row_count = u16::try_from(information_count).expect("the information rows are few");
    let detail_bottom = SEARCH_BAND_HEIGHT
        + INFORMATION_TOP
        + INFORMATION_TITLE_HEIGHT
        + f32::from(row_count) * INFORMATION_ROW_HEIGHT;
    let width = if detail_bottom > PANEL_HEIGHT - ACTION_BAR_HEIGHT {
        PANEL_WIDTH
    } else {
        CLIPBOARD_SPLIT_X
    };
    assert!(
        detail_bottom > SEARCH_BAND_HEIGHT,
        "the detail is below the band"
    );
    assert!(width <= PANEL_WIDTH, "the fade fits the panel");
    width
}

fn clipboard_divider(palette: &PanelPalette) -> El {
    let fade_stop = DIVIDER_FADE_TOP / DIVIDER_FADE_BOTTOM;
    assert!(fade_stop > 0.0, "the fade starts below the band");
    assert!(fade_stop < 1.0, "the fade starts below the band");
    assert!(palette.divider.a > 0.0, "the divider is visible");
    col()
        .w(1.0)
        .h_full()
        .child(el().w_full().h(DIVIDER_FADE_BOTTOM).linear_gradient(
            std::f32::consts::PI,
            [
                (0.0, palette.divider.alpha(0.0)),
                (fade_stop, palette.divider.alpha(0.0)),
                (1.0, palette.divider),
            ],
        ))
        .child(el().w_full().grow(1.0).fill(palette.divider))
}

pub fn clipboard_content(shell: &LauncherShell, palette: &PanelPalette) -> El {
    let content = row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(clipboard_list(shell, palette))
        .child(clipboard_divider(palette))
        .child(clipboard_preview(shell, palette));
    assert!(
        shell.view_state.view == LauncherView::ClipboardHistory,
        "the content belongs to the history"
    );
    assert!(palette.divider.a > 0.0, "the divider is visible");
    content
}
