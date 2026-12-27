//! Tests for the C ABI surface exposed by `subffi`.

use std::ffi::{CStr, CString};
use subffi::{
    subcore_convert_text, subcore_last_error, subcore_rpc_stateless, subcore_session_free,
    subcore_session_new, subcore_session_rpc, subcore_string_free, subcore_version,
};

#[test]
fn ffi_version_stateless_session_and_convert_roundtrip() {
    // Static version string
    let ver_ptr = subcore_version();
    assert!(!ver_ptr.is_null());
    // SAFETY: `subcore_version` returns a static NUL-terminated UTF-8 string.
    let ver = unsafe { CStr::from_ptr(ver_ptr) }.to_str().unwrap();
    assert_eq!(ver, env!("CARGO_PKG_VERSION"));

    // Stateless RPC
    let req = CString::new(r#"{"jsonrpc":"2.0","id":1,"method":"engine.info"}"#).unwrap();
    // SAFETY: `req` is a valid C string; output is freed with `subcore_string_free`.
    let resp_ptr = unsafe { subcore_rpc_stateless(req.as_ptr()) };
    assert!(!resp_ptr.is_null());
    let resp = unsafe { CStr::from_ptr(resp_ptr) }.to_str().unwrap().to_string();
    unsafe { subcore_string_free(resp_ptr) };
    assert!(resp.contains("\"format_count\":28"));

    // Stateful session RPC
    let sess = subcore_session_new();
    assert!(!sess.is_null());
    let open = CString::new(
        r#"{"jsonrpc":"2.0","id":2,"method":"doc.open_text","params":{"text":"1\n00:00:01,000 --> 00:00:03,000\nHello FFI\n"}}"#,
    )
    .unwrap();
    let r1 = unsafe { subcore_session_rpc(sess, open.as_ptr()) };
    let r1_s = unsafe { CStr::from_ptr(r1) }.to_str().unwrap().to_string();
    unsafe { subcore_string_free(r1) };
    assert!(r1_s.contains("\"doc_id\":1"));

    let save = CString::new(
        r#"{"jsonrpc":"2.0","id":3,"method":"doc.save_text","params":{"doc_id":1,"format":"vtt"}}"#,
    )
    .unwrap();
    let r2 = unsafe { subcore_session_rpc(sess, save.as_ptr()) };
    let r2_s = unsafe { CStr::from_ptr(r2) }.to_str().unwrap().to_string();
    unsafe { subcore_string_free(r2) };
    assert!(r2_s.contains("WEBVTT"));
    assert!(r2_s.contains("Hello FFI"));

    // Null session error check
    let bad = unsafe { subcore_session_rpc(std::ptr::null_mut(), open.as_ptr()) };
    assert!(bad.is_null());
    let err_ptr = subcore_last_error();
    assert!(!err_ptr.is_null());
    let err = unsafe { CStr::from_ptr(err_ptr) }.to_str().unwrap().to_string();
    unsafe { subcore_string_free(err_ptr) };
    assert!(err.contains("null session"));

    unsafe { subcore_session_free(sess) };

    // Convenience converter
    let srt = CString::new("1\n00:00:01,000 --> 00:00:02,000\nHi!\n").unwrap();
    let fmt = CString::new("vtt").unwrap();
    let out_ptr = unsafe { subcore_convert_text(srt.as_ptr(), fmt.as_ptr(), 0, 0) };
    assert!(!out_ptr.is_null());
    let out = unsafe { CStr::from_ptr(out_ptr) }.to_str().unwrap().to_string();
    unsafe { subcore_string_free(out_ptr) };
    assert!(out.starts_with("WEBVTT"));
    assert!(out.contains("Hi!"));
}
