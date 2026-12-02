use rune_launcher::model::emoji_selection::{
    NEUTRAL_GLYPH_ACCENT, Rgb, blended, emoji_selection_colors, rgb_code,
};

const GRINNING_FACE_ACCENT: Rgb = [228, 181, 65];
const RED_HEART_ACCENT: Rgb = [239, 67, 56];
const EXPECTED_LIGHT_GRINNING_BORDER: Rgb = [118, 95, 31];
const EXPECTED_LIGHT_GRINNING_MIDDLE: Rgb = [247, 231, 188];
const EXPECTED_DARK_GRINNING_BORDER: Rgb = [241, 217, 159];
const EXPECTED_DARK_GRINNING_MIDDLE: Rgb = [85, 71, 26];
const EXPECTED_LIGHT_HEART_MIDDLE: Rgb = [244, 199, 194];
const CHANNEL_TOLERANCE: u8 = 12;

fn near(measured: Rgb, reference: Rgb) -> bool {
    measured
        .iter()
        .zip(reference)
        .all(|(value, expected)| value.abs_diff(expected) <= CHANNEL_TOLERANCE)
}

#[test]
fn the_grinning_face_selection_has_the_expected_colors_in_both_appearances() {
    let light = emoji_selection_colors(GRINNING_FACE_ACCENT, false);
    assert!(
        near(light.border, EXPECTED_LIGHT_GRINNING_BORDER),
        "{light:?}"
    );
    assert!(
        near(light.fill_middle, EXPECTED_LIGHT_GRINNING_MIDDLE),
        "{light:?}"
    );
    let dark = emoji_selection_colors(GRINNING_FACE_ACCENT, true);
    assert!(near(dark.border, EXPECTED_DARK_GRINNING_BORDER), "{dark:?}");
    assert!(
        near(dark.fill_middle, EXPECTED_DARK_GRINNING_MIDDLE),
        "{dark:?}"
    );
}

#[test]
fn the_tint_follows_the_glyph_color() {
    let heart = emoji_selection_colors(RED_HEART_ACCENT, false);
    assert!(
        near(heart.fill_middle, EXPECTED_LIGHT_HEART_MIDDLE),
        "{heart:?}"
    );
    let neutral = emoji_selection_colors(NEUTRAL_GLYPH_ACCENT, false);
    for color in [neutral.border, neutral.fill_top, neutral.fill_middle] {
        assert!(color[0] == color[1], "{neutral:?}");
        assert!(color[1] == color[2], "{neutral:?}");
    }
}

#[test]
fn a_blend_weights_the_accent_by_percent() {
    let half = rune_launcher::model::emoji_selection::AccentBlend {
        base: 0,
        accent_percent: 50,
    };
    assert_eq!(blended(half, [200, 100, 0]), [100, 50, 0]);
    assert_eq!(rgb_code([0x12, 0x34, 0x56]), 0x0012_3456);
}
