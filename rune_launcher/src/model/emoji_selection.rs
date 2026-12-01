pub type Rgb = [u8; 3];

pub const NEUTRAL_GLYPH_ACCENT: Rgb = [72, 72, 72];
pub const SELECTION_BORDER_WIDTH: f32 = 2.0;
pub const SELECTION_INNER_LINE_WIDTH: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccentBlend {
    pub base: u8,
    pub accent_percent: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmojiSelectionColors {
    pub border: Rgb,
    pub inner_line: Rgb,
    pub fill_top: Rgb,
    pub fill_middle: Rgb,
    pub fill_bottom: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmojiSelectionBlends {
    pub border: AccentBlend,
    pub inner_line: AccentBlend,
    pub fill_top: AccentBlend,
    pub fill_middle: AccentBlend,
    pub fill_bottom: AccentBlend,
}

pub const LIGHT_SELECTION_BLENDS: EmojiSelectionBlends = EmojiSelectionBlends {
    border: AccentBlend {
        base: 0,
        accent_percent: 52,
    },
    inner_line: AccentBlend {
        base: 255,
        accent_percent: 4,
    },
    fill_top: AccentBlend {
        base: 254,
        accent_percent: 32,
    },
    fill_middle: AccentBlend {
        base: 252,
        accent_percent: 35,
    },
    fill_bottom: AccentBlend {
        base: 244,
        accent_percent: 29,
    },
};

pub const DARK_SELECTION_BLENDS: EmojiSelectionBlends = EmojiSelectionBlends {
    border: AccentBlend {
        base: 245,
        accent_percent: 47,
    },
    inner_line: AccentBlend {
        base: 16,
        accent_percent: 4,
    },
    fill_top: AccentBlend {
        base: 21,
        accent_percent: 29,
    },
    fill_middle: AccentBlend {
        base: 5,
        accent_percent: 36,
    },
    fill_bottom: AccentBlend {
        base: 11,
        accent_percent: 28,
    },
};

#[must_use]
pub fn blended(blend: AccentBlend, accent: Rgb) -> Rgb {
    assert!(blend.accent_percent <= 100, "a blend weight is a percent");
    let weight = u32::from(blend.accent_percent);
    let channel = |value: u8| {
        let mixed = (u32::from(blend.base) * (100 - weight) + u32::from(value) * weight + 50) / 100;
        u8::try_from(mixed).expect("a blend of bytes is a byte")
    };
    let color = [channel(accent[0]), channel(accent[1]), channel(accent[2])];
    assert!(
        blend.accent_percent > 0 || color == [blend.base; 3],
        "a zero weight keeps the base"
    );
    color
}

#[must_use]
pub fn emoji_selection_colors(accent: Rgb, dark: bool) -> EmojiSelectionColors {
    let blends = if dark {
        DARK_SELECTION_BLENDS
    } else {
        LIGHT_SELECTION_BLENDS
    };
    let colors = EmojiSelectionColors {
        border: blended(blends.border, accent),
        inner_line: blended(blends.inner_line, accent),
        fill_top: blended(blends.fill_top, accent),
        fill_middle: blended(blends.fill_middle, accent),
        fill_bottom: blended(blends.fill_bottom, accent),
    };
    assert_eq!(
        colors
            .border
            .iter()
            .map(|value| u32::from(*value))
            .sum::<u32>()
            > colors
                .fill_middle
                .iter()
                .map(|value| u32::from(*value))
                .sum::<u32>(),
        dark,
        "the border contrasts with the fill"
    );
    assert!(
        blends.fill_middle.accent_percent >= blends.fill_top.accent_percent,
        "the tint is strongest in the middle"
    );
    colors
}

#[must_use]
pub fn rgb_code(color: Rgb) -> u32 {
    let code = (u32::from(color[0]) << 16) | (u32::from(color[1]) << 8) | u32::from(color[2]);
    assert!(code <= 0x00FF_FFFF, "a color code has three channels");
    assert_eq!(code & 0xFF, u32::from(color[2]), "blue is the low byte");
    code
}
