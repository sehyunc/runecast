use crate::shell::launcher_shell::f32_of;
use rune_launcher::model::emoji_selection::{NEUTRAL_GLYPH_ACCENT, Rgb};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;

pub const SAMPLE_SIDE_PIXELS: usize = 64;
pub const SAMPLE_FONT_SIZE: f64 = 48.0;
pub const SAMPLE_ORIGIN_X: f64 = 4.0;
pub const SAMPLE_ORIGIN_Y: f64 = 10.0;
pub const BYTES_PER_PIXEL: usize = 4;
pub const UTF8_STRING_ENCODING: u32 = 0x0800_0100;
pub const PREMULTIPLIED_LAST_ALPHA: u32 = 1;
pub const COLOR_FONT_NAME: &str = "AppleColorEmoji";
pub const GLYPH_TEXT_BYTES_MAX: usize = 64;
pub const GLYPH_ADVANCE_CACHE_CAPACITY: usize = 4096;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
    fn CFStringCreateWithBytes(
        allocator: *const c_void,
        bytes: *const u8,
        length: isize,
        encoding: u32,
        external_representation: bool,
    ) -> *const c_void;
    fn CFDictionaryCreate(
        allocator: *const c_void,
        keys: *const *const c_void,
        values: *const *const c_void,
        count: isize,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> *const c_void;
    fn CFAttributedStringCreate(
        allocator: *const c_void,
        text: *const c_void,
        attributes: *const c_void,
    ) -> *const c_void;
    fn CFRelease(object: *const c_void);
}

#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    static kCTFontAttributeName: *const c_void;
    fn CTFontCreateWithName(name: *const c_void, size: f64, matrix: *const c_void)
    -> *const c_void;
    fn CTLineCreateWithAttributedString(text: *const c_void) -> *const c_void;
    fn CTLineDraw(line: *const c_void, context: *mut c_void);
    fn CTLineGetTypographicBounds(
        line: *const c_void,
        ascent: *mut f64,
        descent: *mut f64,
        leading: *mut f64,
    ) -> f64;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGColorSpaceSRGB: *const c_void;
    fn CGColorSpaceCreateWithName(name: *const c_void) -> *mut c_void;
    fn CGColorSpaceRelease(space: *mut c_void);
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        space: *mut c_void,
        bitmap_info: u32,
    ) -> *mut c_void;
    fn CGContextSetTextPosition(context: *mut c_void, x: f64, y: f64);
    fn CGContextRelease(context: *mut c_void);
}

thread_local! {
    static LAST_SAMPLE: RefCell<Option<(String, Rgb)>> = const { RefCell::new(None) };
    static GLYPH_ADVANCES: RefCell<HashMap<String, f32>> = RefCell::new(HashMap::new());
}

fn core_foundation_string(text: &str) -> *const c_void {
    assert!(
        text.len() <= GLYPH_TEXT_BYTES_MAX,
        "a sampled text is short"
    );
    let length = isize::try_from(text.len()).expect("a short text length fits");
    let string = unsafe {
        CFStringCreateWithBytes(
            std::ptr::null(),
            text.as_ptr(),
            length,
            UTF8_STRING_ENCODING,
            false,
        )
    };
    assert!(length >= 0, "a length is not negative");
    string
}

fn draw_glyph(glyph: &str, pixels: &mut [u8]) -> bool {
    assert_eq!(
        pixels.len(),
        SAMPLE_SIDE_PIXELS * SAMPLE_SIDE_PIXELS * BYTES_PER_PIXEL,
        "the buffer holds the sample"
    );
    let font_name = core_foundation_string(COLOR_FONT_NAME);
    let text = core_foundation_string(glyph);
    if font_name.is_null() || text.is_null() {
        for object in [font_name, text] {
            if !object.is_null() {
                unsafe { CFRelease(object) };
            }
        }
        return false;
    }
    let drawn = unsafe {
        let font = CTFontCreateWithName(font_name, SAMPLE_FONT_SIZE, std::ptr::null());
        let keys = [kCTFontAttributeName];
        let values = [font];
        let attributes = CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            1,
            &raw const kCFTypeDictionaryKeyCallBacks,
            &raw const kCFTypeDictionaryValueCallBacks,
        );
        let styled_text = CFAttributedStringCreate(std::ptr::null(), text, attributes);
        let line = CTLineCreateWithAttributedString(styled_text);
        let space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        let context = CGBitmapContextCreate(
            pixels.as_mut_ptr().cast::<c_void>(),
            SAMPLE_SIDE_PIXELS,
            SAMPLE_SIDE_PIXELS,
            8,
            SAMPLE_SIDE_PIXELS * BYTES_PER_PIXEL,
            space,
            PREMULTIPLIED_LAST_ALPHA,
        );
        let drawn = !context.is_null() && !line.is_null() && !space.is_null();
        if drawn {
            CGContextSetTextPosition(context, SAMPLE_ORIGIN_X, SAMPLE_ORIGIN_Y);
            CTLineDraw(line, context);
        }
        if !context.is_null() {
            CGContextRelease(context);
        }
        if !space.is_null() {
            CGColorSpaceRelease(space);
        }
        for object in [line, styled_text, attributes, font, text, font_name] {
            if !object.is_null() {
                CFRelease(object);
            }
        }
        drawn
    };
    assert!(!pixels.is_empty(), "the buffer stays allocated");
    drawn
}

fn average_color(pixels: &[u8]) -> Option<Rgb> {
    assert_eq!(pixels.len() % BYTES_PER_PIXEL, 0, "pixels have four bytes");
    let mut sums = [0_u64; 4];
    let (whole_pixels, partial) = pixels.as_chunks::<BYTES_PER_PIXEL>();
    assert!(partial.is_empty(), "no partial pixel remains");
    for pixel in whole_pixels {
        for (sum, value) in sums.iter_mut().zip(pixel) {
            *sum += u64::from(*value);
        }
    }
    if sums[3] == 0 {
        return None;
    }
    let channel = |sum: u64| {
        let value = (sum * 255 + sums[3] / 2) / sums[3];
        u8::try_from(value.min(255)).expect("a clamped channel is a byte")
    };
    let color = [channel(sums[0]), channel(sums[1]), channel(sums[2])];
    assert!(sums[3] > 0, "a sampled glyph has ink");
    Some(color)
}

fn sampled_accent(glyph: &str) -> Rgb {
    if glyph.is_empty() || glyph.len() > GLYPH_TEXT_BYTES_MAX {
        return NEUTRAL_GLYPH_ACCENT;
    }
    let mut pixels = vec![0_u8; SAMPLE_SIDE_PIXELS * SAMPLE_SIDE_PIXELS * BYTES_PER_PIXEL];
    let accent = if draw_glyph(glyph, &mut pixels) {
        average_color(&pixels).unwrap_or(NEUTRAL_GLYPH_ACCENT)
    } else {
        NEUTRAL_GLYPH_ACCENT
    };
    assert_eq!(
        pixels.len() % BYTES_PER_PIXEL,
        0,
        "the sample is whole pixels"
    );
    accent
}

#[must_use]
pub fn glyph_accent(glyph: &str) -> Rgb {
    let cached = LAST_SAMPLE.with(|sample| {
        sample
            .borrow()
            .as_ref()
            .filter(|(text, _)| text == glyph)
            .map(|(_, accent)| *accent)
    });
    let accent = cached.unwrap_or_else(|| {
        let accent = sampled_accent(glyph);
        LAST_SAMPLE.with(|sample| *sample.borrow_mut() = Some((glyph.to_owned(), accent)));
        accent
    });
    assert!(
        LAST_SAMPLE.with(|sample| sample.borrow().is_some()),
        "the last sample is kept"
    );
    assert!(accent.len() == 3, "an accent has three channels");
    accent
}

fn measured_advance(glyph: &str, font_size: f64) -> Option<f64> {
    assert!(!glyph.is_empty(), "a measured glyph has text");
    assert!(font_size > 0.0, "a font has a size");
    let font_name = core_foundation_string(COLOR_FONT_NAME);
    let text = core_foundation_string(glyph);
    if font_name.is_null() || text.is_null() {
        for object in [font_name, text] {
            if !object.is_null() {
                unsafe { CFRelease(object) };
            }
        }
        return None;
    }
    let advance = unsafe {
        let font = CTFontCreateWithName(font_name, font_size, std::ptr::null());
        let keys = [kCTFontAttributeName];
        let values = [font];
        let attributes = CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            1,
            &raw const kCFTypeDictionaryKeyCallBacks,
            &raw const kCFTypeDictionaryValueCallBacks,
        );
        let styled_text = CFAttributedStringCreate(std::ptr::null(), text, attributes);
        let line = CTLineCreateWithAttributedString(styled_text);
        let advance = (!line.is_null()).then(|| {
            CTLineGetTypographicBounds(
                line,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        });
        for object in [line, styled_text, attributes, font, text, font_name] {
            if !object.is_null() {
                CFRelease(object);
            }
        }
        advance
    };
    advance.filter(|width| width.is_finite() && *width > 0.0)
}

#[must_use]
pub fn glyph_advance(glyph: &str, font_size: f32) -> Option<f32> {
    assert!(font_size > 0.0, "a font has a size");
    if glyph.is_empty() || glyph.len() > GLYPH_TEXT_BYTES_MAX {
        return None;
    }
    let cached = GLYPH_ADVANCES.with(|advances| advances.borrow().get(glyph).copied());
    let advance = cached.or_else(|| {
        let measured = measured_advance(glyph, f64::from(font_size)).map(f32_of)?;
        GLYPH_ADVANCES.with(|advances| {
            let mut advances = advances.borrow_mut();
            if advances.len() >= GLYPH_ADVANCE_CACHE_CAPACITY {
                advances.clear();
            }
            advances.insert(glyph.to_owned(), measured);
        });
        Some(measured)
    });
    assert!(
        GLYPH_ADVANCES.with(|advances| advances.borrow().len() <= GLYPH_ADVANCE_CACHE_CAPACITY),
        "the advance cache stays bounded"
    );
    advance
}
