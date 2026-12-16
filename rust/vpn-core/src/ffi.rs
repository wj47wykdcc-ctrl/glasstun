//! Everything Swift touches. Kept deliberately tiny and C-ABI-flat:
//! strings in/out as `char*` (UTF-8, NUL-terminated), ints for status.
//! Generate the header for this with `cbindgen` (see rust/cbindgen.toml).

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};

pub type LogFn = extern "C" fn(level: c_int, msg: *const c_char);

static LOGGER: parking_lot::Mutex<Option<LogFn>> = parking_lot::Mutex::new(None);

struct FfiLogger;
impl log::Log for FfiLogger {
    fn enabled(&self, _metadata: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        if let Some(cb) = *LOGGER.lock() {
            if let Ok(msg) = CString::new(format!("[{}] {}", record.target(), record.args())) {
                cb(record.level() as c_int, msg.as_ptr());
            }
        }
    }
    fn flush(&self) {}
}

/// Call once at app/extension startup, before `vpn_core_start`. `callback`
/// must stay valid for the lifetime of the process.
static FFI_LOGGER: FfiLogger = FfiLogger;

#[no_mangle]
pub extern "C" fn vpn_core_set_logger(callback: LogFn) {
    *LOGGER.lock() = Some(callback);
    let _ = log::set_logger(&FFI_LOGGER);
    log::set_max_level(log::LevelFilter::Info);
}

/// Returns the bound local SOCKS5 port (>0) on success, or a negative
/// error code: -1 already running, -2 bad JSON / config, -3 other I/O.
#[no_mangle]
pub extern "C" fn vpn_core_start(config_json: *const c_char) -> c_int {
    if config_json.is_null() {
        return -2;
    }
    let json = match unsafe { CStr::from_ptr(config_json) }.to_str() {
        Ok(s) => s,
        Err(_) => return -2,
    };
    match crate::start(json) {
        Ok(port) => port as c_int,
        Err(crate::CoreError::AlreadyRunning) => -1,
        Err(crate::CoreError::BadConfig(_)) | Err(crate::CoreError::Outbound(_)) => -2,
        Err(crate::CoreError::Io(_)) | Err(crate::CoreError::NotRunning) => -3,
    }
}

/// 0 on success, -3 if nothing was running.
#[no_mangle]
pub extern "C" fn vpn_core_stop() -> c_int {
    match crate::stop() {
        Ok(()) => 0,
        Err(_) => -3,
    }
}

/// Caller owns the returned pointer and must free it with
/// `vpn_core_free_string`.
#[no_mangle]
pub extern "C" fn vpn_core_stats_json() -> *mut c_char {
    CString::new(crate::stats_json())
        .unwrap_or_default()
        .into_raw()
}

#[no_mangle]
pub extern "C" fn vpn_core_free_string(ptr: *mut c_char) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        drop(CString::from_raw(ptr));
    }
}
