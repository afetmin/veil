//! C-ABI bindings exported for the native macOS Swift/AppKit frontend.

use crate::state::VeilEngine;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::slice;

pub struct VeilHandle {
    engine: VeilEngine,
}

#[no_mangle]
pub extern "C" fn veil_create() -> *mut VeilHandle {
    Box::into_raw(Box::new(VeilHandle {
        engine: VeilEngine::new(),
    }))
}

/// Destroys a handle previously returned by [`veil_create`].
///
/// # Safety
/// `handle` must be null or a valid pointer created by [`veil_create`] that has not already been destroyed.
#[no_mangle]
pub unsafe extern "C" fn veil_destroy(handle: *mut VeilHandle) {
    if !handle.is_null() {
        drop(Box::from_raw(handle));
    }
}

/// Returns the current config serialized as pretty JSON. Caller must free with [`veil_string_free`].
///
/// # Safety
/// `handle` must be null or a valid pointer returned by [`veil_create`].
#[no_mangle]
pub unsafe extern "C" fn veil_get_config_json(handle: *mut VeilHandle) -> *mut c_char {
    let Some(h) = handle.as_ref() else {
        return std::ptr::null_mut();
    };
    to_c_string(&h.engine.config().to_json_pretty())
}

/// Parses and persists a JSON config string.
///
/// # Safety
/// `handle` must be null or a valid pointer returned by [`veil_create`], and `json` must be null or a valid NUL-terminated UTF-8 C string.
#[no_mangle]
pub unsafe extern "C" fn veil_set_config_json(
    handle: *mut VeilHandle,
    json: *const c_char,
) -> bool {
    let Some(h) = handle.as_mut() else {
        return false;
    };
    if json.is_null() {
        return false;
    }
    let Ok(raw) = CStr::from_ptr(json).to_str() else {
        return false;
    };
    h.engine.set_config_json(raw).is_ok()
}

/// Returns the path to `runtime.json`. Caller must free with [`veil_string_free`].
///
/// # Safety
/// `handle` must be null or a valid pointer returned by [`veil_create`].
#[no_mangle]
pub unsafe extern "C" fn veil_get_runtime_path(handle: *mut VeilHandle) -> *mut c_char {
    let Some(h) = handle.as_ref() else {
        return std::ptr::null_mut();
    };
    to_c_string(&h.engine.runtime_path().to_string_lossy())
}

/// Returns the path to `config.json`. Caller must free with [`veil_string_free`].
///
/// # Safety
/// `handle` must be null or a valid pointer returned by [`veil_create`].
#[no_mangle]
pub unsafe extern "C" fn veil_get_config_path(handle: *mut VeilHandle) -> *mut c_char {
    let Some(h) = handle.as_ref() else {
        return std::ptr::null_mut();
    };
    to_c_string(&h.engine.config_path().to_string_lossy())
}

/// Returns whether Veil is currently active.
///
/// # Safety
/// `handle` must be null or a valid pointer returned by [`veil_create`].
#[no_mangle]
pub unsafe extern "C" fn veil_is_active(handle: *mut VeilHandle) -> bool {
    handle.as_ref().map(|h| h.engine.is_active()).unwrap_or(false)
}

/// Updates the active flag on the engine.
///
/// # Safety
/// `handle` must be null or a valid pointer returned by [`veil_create`].
#[no_mangle]
pub unsafe extern "C" fn veil_set_active(handle: *mut VeilHandle, active: bool) {
    if let Some(h) = handle.as_mut() {
        h.engine.set_active(active);
    }
}

/// Writes live runtime metadata to `runtime.json`.
///
/// # Safety
/// `handle` must be null or valid; `mode_name` must be null or a valid NUL-terminated C string;
/// `display_ids` and `overlay_window_ids` must be valid for `display_count` and `window_count` elements when non-null.
#[no_mangle]
pub unsafe extern "C" fn veil_write_runtime_state(
    handle: *mut VeilHandle,
    active: bool,
    mode_name: *const c_char,
    display_ids: *const u32,
    display_count: usize,
    overlay_window_ids: *const u32,
    window_count: usize,
) -> bool {
    let Some(h) = handle.as_ref() else {
        return false;
    };
    let mode = if mode_name.is_null() {
        "pure_black"
    } else {
        CStr::from_ptr(mode_name).to_str().unwrap_or("pure_black")
    };
    let displays = if display_ids.is_null() || display_count == 0 {
        &[]
    } else {
        slice::from_raw_parts(display_ids, display_count)
    };
    let windows = if overlay_window_ids.is_null() || window_count == 0 {
        &[]
    } else {
        slice::from_raw_parts(overlay_window_ids, window_count)
    };
    h.engine
        .write_runtime_state(active, mode, displays, windows)
        .is_ok()
}

/// Returns whether a previous session left an unrecovered hardware blackout marker.
///
/// # Safety
/// `handle` must be null or a valid pointer returned by [`veil_create`].
#[no_mangle]
pub unsafe extern "C" fn veil_has_pending_recovery(handle: *mut VeilHandle) -> bool {
    handle
        .as_ref()
        .map(|h| h.engine.has_pending_recovery())
        .unwrap_or(false)
}

/// Marks hardware display blackout as active on disk for crash recovery.
///
/// # Safety
/// `handle` must be null or valid; `display_ids` must be valid for `display_count` elements when non-null.
#[no_mangle]
pub unsafe extern "C" fn veil_mark_recovery_active(
    handle: *mut VeilHandle,
    display_ids: *const u32,
    display_count: usize,
) -> bool {
    let Some(h) = handle.as_ref() else {
        return false;
    };
    let displays = if display_ids.is_null() || display_count == 0 {
        &[]
    } else {
        slice::from_raw_parts(display_ids, display_count)
    };
    h.engine.mark_recovery_active(displays).is_ok()
}

/// Clears the crash-recovery marker file.
///
/// # Safety
/// `handle` must be null or a valid pointer returned by [`veil_create`].
#[no_mangle]
pub unsafe extern "C" fn veil_clear_recovery(handle: *mut VeilHandle) -> bool {
    handle
        .as_ref()
        .map(|h| h.engine.clear_recovery().is_ok())
        .unwrap_or(false)
}

/// Registers a physical Escape press timestamp and returns `true` on triple-Esc within 1.2s.
///
/// # Safety
/// `handle` must be null or a valid pointer returned by [`veil_create`].
#[no_mangle]
pub unsafe extern "C" fn veil_register_escape_press(
    handle: *mut VeilHandle,
    timestamp_ms: u64,
) -> bool {
    handle
        .as_mut()
        .map(|h| h.engine.register_escape_press(timestamp_ms))
        .unwrap_or(false)
}

/// Resets the triple-Esc press history.
///
/// # Safety
/// `handle` must be null or a valid pointer returned by [`veil_create`].
#[no_mangle]
pub unsafe extern "C" fn veil_reset_escape_counter(handle: *mut VeilHandle) {
    if let Some(h) = handle.as_mut() {
        h.engine.reset_escape_counter();
    }
}

/// Frees a C string previously returned by `veil-core` FFI functions.
///
/// # Safety
/// `ptr` must be null or a pointer returned by a `veil_*` string-returning function and not freed more than once.
#[no_mangle]
pub unsafe extern "C" fn veil_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(CString::from_raw(ptr));
    }
}

fn to_c_string(s: &str) -> *mut c_char {
    CString::new(s)
        .map(CString::into_raw)
        .unwrap_or(std::ptr::null_mut())
}
