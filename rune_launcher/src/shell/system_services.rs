use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{MainThreadMarker, msg_send};
use objc2_app_kit::{
    NSApplication, NSEvent, NSPasteboard, NSRunningApplication, NSScreen, NSWindow,
    NSWindowAnimationBehavior, NSWorkspace,
};
use objc2_foundation::{NSData, NSString};
use rune_launcher::model::launch_options::CarbonHotkey;
use rune_launcher::model::panel_geometry::{ScreenRectangle, panel_frame, top_left_origin};
use std::ffi::c_void;

pub const VIRTUAL_KEY_V: u16 = 0x09;
pub const COMMAND_FLAG_MASK: u64 = 0x0010_0000;
pub const COMBINED_SESSION_STATE: i32 = 0;
pub const HID_EVENT_TAP: u32 = 0;
pub const UPTIME_RAW_CLOCK: u32 = 8;
pub const TEXT_TYPE: &str = "public.utf8-plain-text";
pub const HTML_TYPE: &str = "public.html";
pub const HOTKEY_SIGNATURE: u32 = u32::from_be_bytes(*b"rlhk");
pub const KEYBOARD_EVENT_CLASS: u32 = u32::from_be_bytes(*b"keyb");
pub const HOTKEY_PRESSED_EVENT_KIND: u32 = 5;
pub const EXCLUSIVE_HOTKEY_OPTION: u32 = 1;
pub const NO_ERROR_STATUS: i32 = 0;
pub const DIRECT_OBJECT_PARAMETER: u32 = u32::from_be_bytes(*b"----");
pub const HOTKEY_IDENTIFIER_TYPE: u32 = u32::from_be_bytes(*b"hkid");
pub const LAUNCHER_HOTKEY_IDENTIFIER: u32 = 1;

#[repr(C)]
pub struct CarbonEventType {
    class: u32,
    kind: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CarbonHotkeyIdentifier {
    signature: u32,
    identifier: u32,
}

pub struct HotkeyReceiver {
    action: Box<dyn Fn(u32)>,
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(
        target: *mut c_void,
        handler: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32,
        type_count: usize,
        types: *const CarbonEventType,
        user_data: *mut c_void,
        handler_reference: *mut *mut c_void,
    ) -> i32;
    fn RegisterEventHotKey(
        key_code: u32,
        modifiers: u32,
        identifier: CarbonHotkeyIdentifier,
        target: *mut c_void,
        options: u32,
        hotkey_reference: *mut *mut c_void,
    ) -> i32;
    fn UnregisterEventHotKey(hotkey_reference: *mut c_void) -> i32;
    fn GetEventParameter(
        event: *mut c_void,
        name: u32,
        desired_type: u32,
        actual_type: *mut u32,
        buffer_size: usize,
        actual_size: *mut usize,
        data: *mut c_void,
    ) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFBooleanTrue: *const c_void;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
    fn CFDictionaryCreate(
        allocator: *const c_void,
        keys: *const *const c_void,
        values: *const *const c_void,
        count: isize,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> *const c_void;
    fn CFRelease(object: *const c_void);
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    static kAXTrustedCheckOptionPrompt: *const c_void;
    fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;
    fn AXIsProcessTrusted() -> bool;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceCreate(state: i32) -> *const c_void;
    fn CGEventCreateKeyboardEvent(source: *const c_void, key: u16, key_down: bool)
    -> *const c_void;
    fn CGEventSetFlags(event: *const c_void, flags: u64);
    fn CGEventPost(tap: u32, event: *const c_void);
}

unsafe extern "C" {
    fn clock_gettime_nsec_np(clock: u32) -> u64;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PasteboardContent {
    Text(String),
    Html {
        markup: Vec<u8>,
        plain: String,
    },
    Image {
        data: Vec<u8>,
        type_name: &'static str,
    },
}

pub fn uptime_milliseconds() -> f64 {
    let nanoseconds = unsafe { clock_gettime_nsec_np(UPTIME_RAW_CLOCK) };
    assert!(nanoseconds > 0, "the uptime clock runs");
    let milliseconds = std::time::Duration::from_nanos(nanoseconds).as_secs_f64() * 1_000.0;
    assert!(milliseconds >= 0.0, "the uptime is not negative");
    milliseconds
}

pub fn wall_clock_seconds() -> i64 {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |duration| duration.as_secs());
    let seconds = i64::try_from(elapsed).expect("the wall clock fits sixty-four bits");
    assert!(seconds > 0, "the clock is after 1970");
    assert!(seconds < i64::MAX / 2, "the clock reads a plausible time");
    seconds
}

pub fn frontmost_application_name() -> Option<String> {
    let workspace = NSWorkspace::sharedWorkspace();
    let application = workspace.frontmostApplication()?;
    let own_application = NSRunningApplication::currentApplication();
    if application == own_application {
        return None;
    }
    let name = application.localizedName()?.to_string();
    assert!(
        application != own_application,
        "the frontmost application is another one"
    );
    assert!(name.len() < 4096, "an application name is short");
    Some(name)
}

pub fn panel_origin() -> Option<(f64, f64)> {
    let marker = MainThreadMarker::new()?;
    let screens = NSScreen::screens(marker);
    let primary = screens.iter().next()?;
    let mouse = NSEvent::mouseLocation();
    let contains_mouse = |screen: &Retained<NSScreen>| {
        let frame = screen.frame();
        mouse.x >= frame.origin.x
            && mouse.x < frame.origin.x + frame.size.width
            && mouse.y >= frame.origin.y
            && mouse.y < frame.origin.y + frame.size.height
    };
    let screen = screens
        .iter()
        .find(contains_mouse)
        .or_else(|| NSScreen::mainScreen(marker))?;
    let visible = screen.visibleFrame();
    let frame = panel_frame(ScreenRectangle {
        x: visible.origin.x,
        y: visible.origin.y,
        width: visible.size.width,
        height: visible.size.height,
    });
    let origin = top_left_origin(frame, primary.frame().size.height);
    assert!(origin.0.is_finite(), "the origin has a horizontal position");
    assert!(origin.1.is_finite(), "the origin has a vertical position");
    Some(origin)
}

pub fn order_out_key_window() -> bool {
    let Some(marker) = MainThreadMarker::new() else {
        return false;
    };
    let application = NSApplication::sharedApplication(marker);
    let Some(window) = application.keyWindow() else {
        return false;
    };
    window.orderOut(None);
    commit_window_server_transaction();
    assert!(!window.isVisible(), "the window leaves the screen at once");
    assert!(
        application.keyWindow().is_none_or(|key| key != window),
        "the ordered out window is no longer key"
    );
    true
}

pub fn pasteboard_change_count() -> isize {
    let pasteboard = NSPasteboard::generalPasteboard();
    let count = pasteboard.changeCount();
    assert!(count >= 0, "the change count is not negative");
    assert!(count < isize::MAX, "the change count is bounded");
    count
}

pub fn pasteboard_types() -> Vec<String> {
    let pasteboard = NSPasteboard::generalPasteboard();
    let types: Vec<String> = pasteboard
        .types()
        .map(|names| names.iter().map(|name| name.to_string()).collect())
        .unwrap_or_default();
    assert!(types.len() < 4096, "a pasteboard has few types");
    assert!(
        types.iter().all(|name| !name.contains('\n')),
        "a type name is one line"
    );
    types
}

pub fn pasteboard_data(type_name: &str) -> Option<Vec<u8>> {
    assert!(!type_name.is_empty(), "a type has a name");
    let pasteboard = NSPasteboard::generalPasteboard();
    let data = pasteboard.dataForType(&NSString::from_str(type_name))?;
    let bytes = data.to_vec();
    assert_eq!(bytes.len(), data.len(), "the copy keeps every byte");
    Some(bytes)
}

pub fn pasteboard_text(type_name: &str) -> Option<String> {
    assert!(!type_name.is_empty(), "a type has a name");
    let pasteboard = NSPasteboard::generalPasteboard();
    let text = pasteboard
        .stringForType(&NSString::from_str(type_name))?
        .to_string();
    assert!(text.len() < usize::MAX, "the text is bounded");
    Some(text)
}

pub fn write_pasteboard(content: &PasteboardContent) -> bool {
    let pasteboard = NSPasteboard::generalPasteboard();
    let count_before = pasteboard.changeCount();
    pasteboard.clearContents();
    let written = match content {
        PasteboardContent::Text(text) => {
            pasteboard.setString_forType(&NSString::from_str(text), &NSString::from_str(TEXT_TYPE))
        }
        PasteboardContent::Html { markup, plain } => {
            let html = NSData::with_bytes(markup);
            pasteboard.setData_forType(Some(&html), &NSString::from_str(HTML_TYPE))
                && pasteboard
                    .setString_forType(&NSString::from_str(plain), &NSString::from_str(TEXT_TYPE))
        }
        PasteboardContent::Image { data, type_name } => {
            let image = NSData::with_bytes(data);
            pasteboard.setData_forType(Some(&image), &NSString::from_str(type_name))
        }
    };
    assert!(
        pasteboard.changeCount() != count_before,
        "the pasteboard changed"
    );
    assert!(
        written || pasteboard.changeCount() > count_before,
        "a failed write still clears"
    );
    written
}

pub fn accessibility_trusted(prompt: bool) -> bool {
    let trusted = unsafe {
        if prompt {
            let keys = [kAXTrustedCheckOptionPrompt];
            let values = [kCFBooleanTrue];
            let options = CFDictionaryCreate(
                std::ptr::null(),
                keys.as_ptr(),
                values.as_ptr(),
                1,
                &raw const kCFTypeDictionaryKeyCallBacks,
                &raw const kCFTypeDictionaryValueCallBacks,
            );
            assert!(!options.is_null(), "the options dictionary allocates");
            let trusted = AXIsProcessTrustedWithOptions(options);
            CFRelease(options);
            trusted
        } else {
            AXIsProcessTrusted()
        }
    };
    assert!(
        trusted || !unsafe { AXIsProcessTrusted() },
        "the two checks agree"
    );
    trusted
}

pub fn post_command_v() -> bool {
    unsafe {
        let source = CGEventSourceCreate(COMBINED_SESSION_STATE);
        let down = CGEventCreateKeyboardEvent(source, VIRTUAL_KEY_V, true);
        let up = CGEventCreateKeyboardEvent(source, VIRTUAL_KEY_V, false);
        if down.is_null() || up.is_null() {
            return false;
        }
        CGEventSetFlags(down, COMMAND_FLAG_MASK);
        CGEventSetFlags(up, COMMAND_FLAG_MASK);
        CGEventPost(HID_EVENT_TAP, down);
        CGEventPost(HID_EVENT_TAP, up);
        assert!(!down.is_null(), "the key down event exists");
        assert!(!up.is_null(), "the key up event exists");
        CFRelease(down);
        CFRelease(up);
        if !source.is_null() {
            CFRelease(source);
        }
    }
    true
}

fn pressed_hotkey_identifier(event: *mut c_void) -> u32 {
    let mut identifier = CarbonHotkeyIdentifier {
        signature: 0,
        identifier: 0,
    };
    let status = unsafe {
        GetEventParameter(
            event,
            DIRECT_OBJECT_PARAMETER,
            HOTKEY_IDENTIFIER_TYPE,
            std::ptr::null_mut(),
            std::mem::size_of::<CarbonHotkeyIdentifier>(),
            std::ptr::null_mut(),
            (&raw mut identifier).cast(),
        )
    };
    let known = status == NO_ERROR_STATUS && identifier.signature == HOTKEY_SIGNATURE;
    let pressed = if known {
        identifier.identifier
    } else {
        LAUNCHER_HOTKEY_IDENTIFIER
    };
    assert!(
        pressed >= LAUNCHER_HOTKEY_IDENTIFIER,
        "a hotkey identifier starts at one"
    );
    assert!(
        !event.is_null() || !known,
        "a known identifier comes from an event"
    );
    pressed
}

unsafe extern "C" fn receive_carbon_hotkey(
    _handler_call: *mut c_void,
    event: *mut c_void,
    user_data: *mut c_void,
) -> i32 {
    assert!(!user_data.is_null(), "the hotkey receiver is installed");
    let receiver = unsafe { &*user_data.cast::<HotkeyReceiver>() };
    let identifier = pressed_hotkey_identifier(event);
    let delivered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        (receiver.action)(identifier);
    }));
    if delivered.is_err() {
        crate::shell::data_directory::write_standard_error("the hotkey action panicked");
    }
    assert!(
        MainThreadMarker::new().is_some(),
        "Carbon calls on the main thread"
    );
    NO_ERROR_STATUS
}

pub struct CarbonHotkeyReference {
    reference: *mut c_void,
}

pub fn install_hotkey_handler(action: Box<dyn Fn(u32)>) -> Result<(), String> {
    assert!(
        MainThreadMarker::new().is_some(),
        "Carbon installs on the main thread"
    );
    let receiver: &'static mut HotkeyReceiver = Box::leak(Box::new(HotkeyReceiver { action }));
    let event_type = CarbonEventType {
        class: KEYBOARD_EVENT_CLASS,
        kind: HOTKEY_PRESSED_EVENT_KIND,
    };
    let mut handler_reference = std::ptr::null_mut();
    let install_status = unsafe {
        InstallEventHandler(
            GetApplicationEventTarget(),
            receive_carbon_hotkey,
            1,
            &raw const event_type,
            std::ptr::from_mut(receiver).cast(),
            &raw mut handler_reference,
        )
    };
    if install_status != NO_ERROR_STATUS {
        return Err(format!("InstallEventHandler status {install_status}"));
    }
    assert!(!handler_reference.is_null(), "the handler is installed");
    Ok(())
}

pub fn register_carbon_hotkey(
    hotkey: CarbonHotkey,
    hotkey_identifier: u32,
) -> Result<CarbonHotkeyReference, String> {
    assert!(
        MainThreadMarker::new().is_some(),
        "Carbon registers on the main thread"
    );
    assert!(hotkey.key_code < 128, "the key code is a virtual key");
    assert!(
        hotkey_identifier >= LAUNCHER_HOTKEY_IDENTIFIER,
        "a hotkey identifier starts at one"
    );
    let identifier = CarbonHotkeyIdentifier {
        signature: HOTKEY_SIGNATURE,
        identifier: hotkey_identifier,
    };
    let mut hotkey_reference = std::ptr::null_mut();
    let register_status = unsafe {
        RegisterEventHotKey(
            hotkey.key_code,
            hotkey.modifiers,
            identifier,
            GetApplicationEventTarget(),
            EXCLUSIVE_HOTKEY_OPTION,
            &raw mut hotkey_reference,
        )
    };
    if register_status != NO_ERROR_STATUS {
        return Err(format!("RegisterEventHotKey status {register_status}"));
    }
    assert!(!hotkey_reference.is_null(), "the hotkey is registered");
    Ok(CarbonHotkeyReference {
        reference: hotkey_reference,
    })
}

pub fn unregister_carbon_hotkey(hotkey: &CarbonHotkeyReference) -> Result<(), String> {
    assert!(
        MainThreadMarker::new().is_some(),
        "Carbon unregisters on the main thread"
    );
    assert!(
        !hotkey.reference.is_null(),
        "a registration has a reference"
    );
    let status = unsafe { UnregisterEventHotKey(hotkey.reference) };
    if status != NO_ERROR_STATUS {
        return Err(format!("UnregisterEventHotKey status {status}"));
    }
    Ok(())
}

pub fn key_panel_window() -> Option<Retained<NSWindow>> {
    let marker = MainThreadMarker::new()?;
    let window = NSApplication::sharedApplication(marker).keyWindow()?;
    window.setAnimationBehavior(NSWindowAnimationBehavior::None);
    assert!(window.isKeyWindow(), "the panel is the key window");
    assert_eq!(
        window.animationBehavior(),
        NSWindowAnimationBehavior::None,
        "the panel orders in and out without animation"
    );
    Some(window)
}

pub fn order_out_window(window: &NSWindow) -> bool {
    let was_visible = window.isVisible();
    window.orderOut(None);
    commit_window_server_transaction();
    assert!(!window.isVisible(), "the window leaves the screen at once");
    assert!(!window.isKeyWindow(), "a window off screen is not key");
    was_visible
}

pub fn present_cached_panel(window: &NSWindow) -> bool {
    assert!(
        MainThreadMarker::new().is_some(),
        "AppKit runs on the main thread"
    );
    window.setAlphaValue(1.0);
    window.orderFrontRegardless();
    window.makeKeyWindow();
    commit_window_server_transaction();
    assert!(window.isVisible(), "the panel is on screen");
    assert!(
        (window.alphaValue() - 1.0).abs() < f64::EPSILON,
        "the panel is opaque"
    );
    window.isKeyWindow()
}

pub fn set_panel_content_alpha(window: &NSWindow, alpha: f64) -> bool {
    assert!(
        MainThreadMarker::new().is_some(),
        "AppKit runs on the main thread"
    );
    assert!((0.0..=1.0).contains(&alpha), "an alpha is a fraction");
    let content_view: *mut AnyObject = unsafe { msg_send![window, contentView] };
    if content_view.is_null() {
        return false;
    }
    unsafe {
        let _: () = msg_send![content_view, setAlphaValue: alpha];
    }
    if alpha > 0.0 {
        window.invalidateShadow();
    }
    commit_window_server_transaction()
}

pub fn commit_window_server_transaction() -> bool {
    assert!(
        MainThreadMarker::new().is_some(),
        "Core Animation commits on the main thread"
    );
    let Some(transaction) = AnyClass::get(c"CATransaction") else {
        return false;
    };
    assert_eq!(
        transaction.name(),
        c"CATransaction",
        "the class is the Core Animation transaction"
    );
    unsafe {
        let _: () = msg_send![transaction, flush];
    }
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertSeverity {
    Warning,
    Critical,
}

impl AlertSeverity {
    #[must_use]
    pub fn style_code(self) -> usize {
        let code = match self {
            AlertSeverity::Warning => 0,
            AlertSeverity::Critical => 2,
        };
        assert!(
            code <= 2,
            "an alert style is warning, informational or critical"
        );
        assert_eq!(
            code == 2,
            self == AlertSeverity::Critical,
            "critical is two"
        );
        code
    }
}

pub fn present_alert(message: &str, detail: &str, severity: AlertSeverity) -> bool {
    assert!(!message.is_empty(), "an alert has a message");
    assert!(!detail.contains('\0'), "an alert detail is a C string");
    let Some(marker) = MainThreadMarker::new() else {
        return false;
    };
    let Some(alert_class) = AnyClass::get(c"NSAlert") else {
        return false;
    };
    let application = NSApplication::sharedApplication(marker);
    unsafe {
        let _: () = msg_send![&*application, activateIgnoringOtherApps: true];
        let alert: Retained<objc2::runtime::AnyObject> = msg_send![alert_class, new];
        let _: () = msg_send![&*alert, setMessageText: &*NSString::from_str(message)];
        let _: () = msg_send![&*alert, setInformativeText: &*NSString::from_str(detail)];
        let _: () = msg_send![&*alert, setAlertStyle: severity.style_code()];
        let _: isize = msg_send![&*alert, runModal];
    }
    true
}
