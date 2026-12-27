//! Stable **C ABI** (`cdylib` + `staticlib`) exposing `subcore` to any native or scripting UI:
//! **C/C++/Qt, C# (WPF/Avalonia/WinUI), Swift, Go, Dart/Flutter, Python (`ctypes`/`cffi`), Node/Bun FFI**.
//!
//! All returned heap-allocated strings **must** be released with [`subcore_string_free`].
//! All sessions created by [`subcore_session_new`] **must** be released with [`subcore_session_free`].
//!
//! See `include/subcore.h` for the matching C header.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use subcore::bridge::{ENGINE_VERSION, SessionHost, handle_stateless_json};
use subcore::formats::{FormatRegistry, ParseOptions, SaveOptions};
use subcore::time::FrameRate;

/// Opaque handle wrapping a stateful multi-document [`SessionHost`].
pub struct SubcoreSession {
    host: SessionHost,
}

thread_local! {
    static LAST_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn set_last_error(msg: impl Into<String>) {
    LAST_ERROR.with(|slot| {
        *slot.borrow_mut() = Some(msg.into());
    });
}

fn clear_last_error() {
    LAST_ERROR.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

fn to_owned_cstr(s: &str) -> *mut c_char {
    match CString::new(s) {
        Ok(c) => c.into_raw(),
        Err(_) => CString::new(s.replace('\0', "")).map_or(ptr::null_mut(), CString::into_raw),
    }
}

/// # Safety
/// Caller must ensure `ptr` is either null or points to a valid NUL-terminated UTF-8 C string.
unsafe fn read_cstr<'a>(ptr: *const c_char) -> Result<&'a str, &'static str> {
    if ptr.is_null() {
        return Err("null string pointer");
    }
    // SAFETY: Caller guarantees `ptr` is a valid NUL-terminated C string.
    let cstr = unsafe { CStr::from_ptr(ptr) };
    cstr.to_str().map_err(|_| "invalid UTF-8 string")
}

/// Returns the static NUL-terminated engine version string (do **not** free this pointer).
#[unsafe(no_mangle)]
pub extern "C" fn subcore_version() -> *const c_char {
    static VERSION_BYTES: &[u8] = concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes();
    VERSION_BYTES.as_ptr().cast::<c_char>()
}

/// Frees a string previously returned by any `subcore_*` function (null-safe).
///
/// # Safety
/// `ptr` must be null or a pointer returned by a `subcore_*` function that has not been freed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subcore_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        // SAFETY: `ptr` originated from `CString::into_raw` inside this crate.
        unsafe {
            drop(CString::from_raw(ptr));
        }
    }
}

/// Returns and clears the last thread-local error message, or `NULL` if no error occurred.
/// Caller must free the returned string with [`subcore_string_free`].
#[unsafe(no_mangle)]
pub extern "C" fn subcore_last_error() -> *mut c_char {
    LAST_ERROR.with(|slot| match slot.borrow_mut().take() {
        Some(msg) => to_owned_cstr(&msg),
        None => ptr::null_mut(),
    })
}

/// Allocates a new stateful multi-document session (release with [`subcore_session_free`]).
#[unsafe(no_mangle)]
pub extern "C" fn subcore_session_new() -> *mut SubcoreSession {
    Box::into_raw(Box::new(SubcoreSession {
        host: SessionHost::new(),
    }))
}

/// Destroys a session created by [`subcore_session_new`] (null-safe).
///
/// # Safety
/// `session` must be null or a live pointer returned by [`subcore_session_new`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subcore_session_free(session: *mut SubcoreSession) {
    if !session.is_null() {
        // SAFETY: `session` originated from `Box::into_raw` in `subcore_session_new`.
        unsafe {
            drop(Box::from_raw(session));
        }
    }
}

/// Dispatches a JSON-RPC 2.0 request against `session` and returns a freshly allocated JSON string.
/// Caller must free the returned string with [`subcore_string_free`].
///
/// # Safety
/// `session` must be a valid pointer from [`subcore_session_new`], and `req_json` must be a valid
/// NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subcore_session_rpc(
    session: *mut SubcoreSession,
    req_json: *const c_char,
) -> *mut c_char {
    clear_last_error();
    if session.is_null() {
        set_last_error("null session pointer");
        return ptr::null_mut();
    }
    // SAFETY: Caller guarantees `req_json` is a valid C string.
    let req = match unsafe { read_cstr(req_json) } {
        Ok(s) => s,
        Err(msg) => {
            set_last_error(msg);
            return ptr::null_mut();
        }
    };
    // SAFETY: Caller guarantees `session` is live and exclusively accessed.
    let sess = unsafe { &mut *session };
    match catch_unwind(AssertUnwindSafe(|| sess.host.handle_json(req))) {
        Ok(resp) => to_owned_cstr(&resp),
        Err(_) => {
            set_last_error("internal panic in subcore_session_rpc");
            ptr::null_mut()
        }
    }
}

/// Executes a stateless one-shot JSON-RPC 2.0 request (no session required).
/// Caller must free the returned string with [`subcore_string_free`].
///
/// # Safety
/// `req_json` must be a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subcore_rpc_stateless(req_json: *const c_char) -> *mut c_char {
    clear_last_error();
    // SAFETY: Caller guarantees `req_json` is a valid C string.
    let req = match unsafe { read_cstr(req_json) } {
        Ok(s) => s,
        Err(msg) => {
            set_last_error(msg);
            return ptr::null_mut();
        }
    };
    match catch_unwind(AssertUnwindSafe(|| handle_stateless_json(req))) {
        Ok(resp) => to_owned_cstr(&resp),
        Err(_) => {
            set_last_error("internal panic in subcore_rpc_stateless");
            ptr::null_mut()
        }
    }
}

/// Convenience helper: auto-detects `input` text and converts it to `target_format` (e.g. `"vtt"`, `"ass"`).
/// Pass `fps_num = 0` or `fps_den = 0` to use default frame rate.
/// Returns `NULL` on error (check [`subcore_last_error`]).
///
/// # Safety
/// `input` and `target_format` must be valid NUL-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn subcore_convert_text(
    input: *const c_char,
    target_format: *const c_char,
    fps_num: u64,
    fps_den: u64,
) -> *mut c_char {
    clear_last_error();
    // SAFETY: Caller guarantees both pointers are valid C strings.
    let (src, fmt_id) = match (unsafe { read_cstr(input) }, unsafe { read_cstr(target_format) }) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => {
            set_last_error(e);
            return ptr::null_mut();
        }
    };

    let result = catch_unwind(AssertUnwindSafe(|| -> Result<String, String> {
        let fps = if fps_num > 0 && fps_den > 0 {
            Some(FrameRate::new(fps_num, fps_den, false).map_err(|e| e.to_string())?)
        } else {
            None
        };

        let reg = FormatRegistry::with_builtins();
        let rep = reg
            .parse_bytes(
                src.as_bytes(),
                &ParseOptions {
                    frame_rate: fps,
                    ..Default::default()
                },
            )
            .map_err(|e| e.to_string())?;

        let bytes = reg
            .save_bytes(
                &rep.subtitle,
                fmt_id,
                &SaveOptions {
                    frame_rate: fps,
                    ..Default::default()
                },
            )
            .map_err(|e| e.to_string())?;

        String::from_utf8(bytes).map_err(|_| {
            format!("subcore {ENGINE_VERSION}: binary output cannot be returned as UTF-8 C string")
        })
    }));

    match result {
        Ok(Ok(text)) => to_owned_cstr(&text),
        Ok(Err(msg)) => {
            set_last_error(msg);
            ptr::null_mut()
        }
        Err(_) => {
            set_last_error("internal panic in subcore_convert_text");
            ptr::null_mut()
        }
    }
}
