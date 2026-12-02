use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::NSString;
use rune_launcher::model::diagnostics_report::{
    SecureInputHolder, SecureInputObservation, application_name_of_executable,
};
use std::ffi::c_void;

pub const CONSOLE_USERS_KEY: &str = "IOConsoleUsers";
pub const SECURE_INPUT_PROCESS_KEY: &str = "kCGSSessionSecureInputPID";
pub const SESSION_USER_KEY: &str = "kCGSSessionUserIDKey";
pub const EXECUTABLE_PATH_BYTE_COUNT_MAX: usize = 4 * 1024;
pub const CONSOLE_USER_COUNT_MAX: usize = 64;
const DEFAULT_MAIN_PORT: u32 = 0;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> u8;
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IORegistryGetRootEntry(main_port: u32) -> u32;
    fn IORegistryEntryCreateCFProperty(
        entry: u32,
        key: *const c_void,
        allocator: *const c_void,
        options: u32,
    ) -> *mut c_void;
    fn IOObjectRelease(object: u32) -> i32;
}

unsafe extern "C" {
    fn proc_pidpath(process_identifier: i32, buffer: *mut c_void, size: u32) -> i32;
    fn getuid() -> u32;
}

fn console_users() -> Option<Retained<AnyObject>> {
    let root = unsafe { IORegistryGetRootEntry(DEFAULT_MAIN_PORT) };
    if root == 0 {
        return None;
    }
    let key = NSString::from_str(CONSOLE_USERS_KEY);
    let raw = unsafe {
        IORegistryEntryCreateCFProperty(
            root,
            std::ptr::from_ref::<NSString>(&key).cast(),
            std::ptr::null(),
            0,
        )
    };
    let released = unsafe { IOObjectRelease(root) };
    if released != 0 {
        crate::shell::data_directory::write_standard_error(&format!(
            "IOObjectRelease status {released}"
        ));
    }
    let users = unsafe { Retained::from_raw(raw.cast::<AnyObject>()) };
    assert!(key.length() > 0, "the property has a name");
    assert!(root != 0, "the registry root was found");
    users
}

fn integer_value(dictionary: &AnyObject, key: &str) -> Option<i64> {
    assert!(!key.is_empty(), "a dictionary key has text");
    let name = NSString::from_str(key);
    let value: Option<Retained<AnyObject>> = unsafe { msg_send![dictionary, objectForKey: &*name] };
    let value = value?;
    let number: i64 = unsafe { msg_send![&*value, longLongValue] };
    assert!(name.length() == key.len(), "the key is ASCII");
    Some(number)
}

fn holder_process_identifier() -> Option<i32> {
    let users = console_users()?;
    let count: usize = unsafe { msg_send![&*users, count] };
    let user_identifier = i64::from(unsafe { getuid() });
    let found = (0..count.min(CONSOLE_USER_COUNT_MAX)).find_map(|index| {
        let user: Retained<AnyObject> = unsafe { msg_send![&*users, objectAtIndex: index] };
        let process = integer_value(&user, SECURE_INPUT_PROCESS_KEY)?;
        integer_value(&user, SESSION_USER_KEY)
            .is_none_or(|owner| owner == user_identifier)
            .then_some(process)
    })?;
    let process_identifier = i32::try_from(found).ok().filter(|value| *value > 0);
    assert!(count < usize::MAX, "the console users are counted");
    assert!(
        process_identifier.is_none_or(|value| value > 0),
        "a holder is a process"
    );
    process_identifier
}

fn executable_path(process_identifier: i32) -> Option<String> {
    assert!(process_identifier > 0, "a process has an identifier");
    let mut buffer = vec![0_u8; EXECUTABLE_PATH_BYTE_COUNT_MAX];
    let size = u32::try_from(buffer.len()).expect("the buffer size fits thirty-two bits");
    let length = unsafe { proc_pidpath(process_identifier, buffer.as_mut_ptr().cast(), size) };
    let length = usize::try_from(length).ok().filter(|length| *length > 0)?;
    buffer.truncate(length);
    let path = String::from_utf8(buffer).ok();
    assert!(
        length <= EXECUTABLE_PATH_BYTE_COUNT_MAX,
        "the path is bounded"
    );
    path
}

#[must_use]
pub fn observe_secure_input() -> SecureInputObservation {
    let enabled = unsafe { IsSecureEventInputEnabled() } != 0;
    let holder = holder_process_identifier().map(|process_identifier| SecureInputHolder {
        process_identifier,
        name: executable_path(process_identifier)
            .as_deref()
            .and_then(application_name_of_executable),
    });
    let observation = SecureInputObservation { enabled, holder };
    assert!(
        observation
            .holder
            .as_ref()
            .is_none_or(|holder| holder.process_identifier > 0),
        "a holder is a process"
    );
    assert!(
        observation
            .holder
            .as_ref()
            .and_then(|holder| holder.name.as_ref())
            .is_none_or(|name| !name.is_empty()),
        "a holder name has text"
    );
    observation
}
