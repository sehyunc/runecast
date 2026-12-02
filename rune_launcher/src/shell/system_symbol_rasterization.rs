use launcher_core::action_panel::ActionSymbol;
use objc2::rc::{Allocated, Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{MainThreadMarker, msg_send};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

pub const SYMBOL_PIXEL_SIDE_MAX: u32 = 64;
pub const SYMBOL_POINT_SIZE: f64 = 13.0;
pub const EMPHASIZED_SYMBOL_POINT_SIZE: f64 = 15.0;
pub const COMPOSITE_SOURCE_OVER: usize = 2;
pub const DEVICE_RGB_COLOR_SPACE: &str = "NSDeviceRGBColorSpace";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SymbolTint {
    White,
    Black,
}

impl SymbolTint {
    #[must_use]
    pub fn name(self) -> &'static str {
        let name = match self {
            SymbolTint::White => "white",
            SymbolTint::Black => "black",
        };
        assert!(!name.is_empty(), "a tint has a name");
        assert!(name.is_ascii(), "a tint name is ASCII");
        name
    }

    #[must_use]
    pub fn channel(self) -> u8 {
        let channel = match self {
            SymbolTint::White => u8::MAX,
            SymbolTint::Black => 0,
        };
        assert!(
            channel == 0 || channel == u8::MAX,
            "a tint is black or white"
        );
        assert_eq!(channel == 0, self == SymbolTint::Black, "black is zero");
        channel
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SymbolStyle {
    Command,
    Action,
    EmphasizedAction,
}

impl SymbolStyle {
    #[must_use]
    pub fn name(self) -> &'static str {
        let name = match self {
            SymbolStyle::Command => "command",
            SymbolStyle::Action => "action",
            SymbolStyle::EmphasizedAction => "emphasized_action",
        };
        assert!(!name.is_empty(), "a style has a name");
        assert!(name.is_ascii(), "a style name is ASCII");
        name
    }

    #[must_use]
    pub fn pixel_side(self) -> u32 {
        let side = match self {
            SymbolStyle::Command => 32,
            SymbolStyle::Action | SymbolStyle::EmphasizedAction => 36,
        };
        assert!(side <= SYMBOL_PIXEL_SIDE_MAX, "a symbol bitmap is small");
        assert!(
            side.is_multiple_of(2),
            "a symbol bitmap has whole points at 2x"
        );
        side
    }

    #[must_use]
    pub fn point_size(self) -> f64 {
        let size = match self {
            SymbolStyle::Command | SymbolStyle::Action => SYMBOL_POINT_SIZE,
            SymbolStyle::EmphasizedAction => EMPHASIZED_SYMBOL_POINT_SIZE,
        };
        assert!(size > 0.0, "a symbol has a size");
        assert!(
            size * 2.0 <= f64::from(self.pixel_side()),
            "the symbol fits its bitmap at 2x"
        );
        size
    }

    #[must_use]
    pub fn font_weight(self) -> f64 {
        let weight = match self {
            SymbolStyle::Command => 0.0,
            SymbolStyle::Action => 0.4,
            SymbolStyle::EmphasizedAction => 0.56,
        };
        assert!((0.0..=1.0).contains(&weight), "a weight is a font weight");
        assert!(weight >= 0.0, "a symbol is regular or heavier");
        weight
    }
}

#[must_use]
pub fn action_symbol_style(symbol: ActionSymbol) -> SymbolStyle {
    let style = if symbol == ActionSymbol::Finder {
        SymbolStyle::EmphasizedAction
    } else {
        SymbolStyle::Action
    };
    assert!(
        style != SymbolStyle::Command,
        "an action symbol has an action style"
    );
    assert!(
        style == SymbolStyle::Action || symbol == ActionSymbol::Finder,
        "only the Finder face is emphasized"
    );
    style
}

#[must_use]
pub fn symbol_cache_key(
    system_name: &str,
    tint: SymbolTint,
    style: SymbolStyle,
    pixel_side: u32,
) -> String {
    let key = format!(
        "symbol:{system_name}:{}:{}:{pixel_side}",
        tint.name(),
        style.name()
    );
    assert!(!system_name.is_empty(), "a symbol has a name");
    assert!(!key.starts_with('/'), "a symbol key is not a path");
    key
}

fn class_named(name: &std::ffi::CStr) -> Option<&'static AnyClass> {
    let class = AnyClass::get(name);
    assert!(
        class.is_none_or(|found| found.name() == name),
        "the class has the asked name"
    );
    assert!(!name.is_empty(), "a class has a name");
    class
}

unsafe fn bitmap_context(side: u32) -> Option<(Retained<AnyObject>, *mut AnyObject)> {
    let bitmap = class_named(c"NSBitmapImageRep")?;
    let context = class_named(c"NSGraphicsContext")?;
    let pixels = isize::try_from(side).expect("a symbol bitmap is small");
    let representation = unsafe {
        let allocated: Allocated<AnyObject> = msg_send![bitmap, alloc];
        let planes: *mut *mut u8 = std::ptr::null_mut();
        let created: Option<Retained<AnyObject>> = msg_send![allocated,
            initWithBitmapDataPlanes: planes, pixelsWide: pixels, pixelsHigh: pixels,
            bitsPerSample: 8isize, samplesPerPixel: 4isize, hasAlpha: Bool::YES,
            isPlanar: Bool::NO, colorSpaceName: &*NSString::from_str(DEVICE_RGB_COLOR_SPACE),
            bitmapFormat: 0usize, bytesPerRow: pixels * 4, bitsPerPixel: 32isize];
        created?
    };
    let graphics: *mut AnyObject =
        unsafe { msg_send![context, graphicsContextWithBitmapImageRep: &*representation] };
    assert!(side <= SYMBOL_PIXEL_SIDE_MAX, "a symbol bitmap is small");
    assert!(pixels > 0, "a bitmap has pixels");
    (!graphics.is_null()).then_some((representation, graphics))
}

unsafe fn configured_symbol(system_name: &str, style: SymbolStyle) -> Option<*mut AnyObject> {
    let point_size = style.point_size();
    let weight = style.font_weight();
    let image_class = class_named(c"NSImage")?;
    let configuration_class = class_named(c"NSImageSymbolConfiguration")?;
    let description: *mut AnyObject = std::ptr::null_mut();
    let symbol: *mut AnyObject = unsafe {
        msg_send![image_class, imageWithSystemSymbolName: &*NSString::from_str(system_name),
            accessibilityDescription: description]
    };
    if symbol.is_null() {
        return None;
    }
    let configuration: *mut AnyObject = unsafe {
        msg_send![configuration_class, configurationWithPointSize: point_size, weight: weight]
    };
    let configured: *mut AnyObject =
        unsafe { msg_send![symbol, imageWithSymbolConfiguration: configuration] };
    assert!(point_size > 0.0, "a symbol has a size");
    assert!(!system_name.is_empty(), "a symbol has a name");
    Some(if configured.is_null() {
        symbol
    } else {
        configured
    })
}

fn drawn_rect(symbol_size: NSSize, side: u32) -> NSRect {
    let side_points = f64::from(side);
    let scale = (side_points / symbol_size.width.max(1.0))
        .min(side_points / symbol_size.height.max(1.0))
        .min(2.0);
    let width = symbol_size.width * scale;
    let height = symbol_size.height * scale;
    let rect = NSRect::new(
        NSPoint::new((side_points - width) / 2.0, (side_points - height) / 2.0),
        NSSize::new(width, height),
    );
    assert!(width <= side_points + 0.001, "the symbol fits the bitmap");
    assert!(height <= side_points + 0.001, "the symbol fits the bitmap");
    rect
}

fn tinted_pixels(premultiplied: &[u8], tint: SymbolTint) -> Vec<u8> {
    assert!(
        premultiplied.len().is_multiple_of(4),
        "a pixel has four channels"
    );
    let channel = tint.channel();
    let mut straight = Vec::with_capacity(premultiplied.len());
    let (pixels, remainder) = premultiplied.as_chunks::<4>();
    assert!(remainder.is_empty(), "every byte belongs to a pixel");
    for pixel in pixels {
        straight.extend_from_slice(&[channel, channel, channel, pixel[3]]);
    }
    assert_eq!(
        straight.len(),
        premultiplied.len(),
        "one pixel for each pixel"
    );
    straight
}

unsafe fn bitmap_pixels(representation: &AnyObject, side: u32) -> Option<Vec<u8>> {
    let pixels = isize::try_from(side).expect("a symbol bitmap is small");
    let data: *const u8 = unsafe { msg_send![representation, bitmapData] };
    let stride: isize = unsafe { msg_send![representation, bytesPerRow] };
    if data.is_null() || stride < pixels * 4 {
        return None;
    }
    let row_length = usize::try_from(pixels * 4).expect("a row is small");
    let mut copied = Vec::with_capacity(row_length * usize::try_from(side).expect("small"));
    for row in 0..pixels {
        let start = unsafe { data.offset(row * stride) };
        copied.extend_from_slice(unsafe { std::slice::from_raw_parts(start, row_length) });
    }
    assert_eq!(
        copied.len(),
        row_length * usize::try_from(side).expect("small")
    );
    assert!(stride >= pixels * 4, "a row holds its pixels");
    Some(copied)
}

#[must_use]
pub fn rasterize_symbol(
    system_name: &str,
    style: SymbolStyle,
    pixel_side: u32,
    tint: SymbolTint,
) -> Option<Vec<u8>> {
    MainThreadMarker::new()?;
    assert!(pixel_side > 0, "a symbol bitmap is small");
    assert!(
        pixel_side <= SYMBOL_PIXEL_SIDE_MAX,
        "a symbol bitmap is small"
    );
    assert!(
        style.pixel_side() <= SYMBOL_PIXEL_SIDE_MAX,
        "a symbol bitmap is small"
    );
    autoreleasepool(|_| unsafe {
        let symbol = configured_symbol(system_name, style)?;
        let (representation, graphics) = bitmap_context(pixel_side)?;
        let context = class_named(c"NSGraphicsContext")?;
        let symbol_size: NSSize = msg_send![symbol, size];
        let zero = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
        let _: () = msg_send![context, saveGraphicsState];
        let _: () = msg_send![context, setCurrentContext: graphics];
        let _: () = msg_send![symbol, drawInRect: drawn_rect(symbol_size, pixel_side),
            fromRect: zero, operation: COMPOSITE_SOURCE_OVER, fraction: 1.0f64];
        let _: () = msg_send![graphics, flushGraphics];
        let _: () = msg_send![context, restoreGraphicsState];
        bitmap_pixels(&representation, pixel_side).map(|pixels| tinted_pixels(&pixels, tint))
    })
}
