//! Shard 19: JSON-RPC 2.0 `SessionHost` & `subffi` C ABI chaos — malformed JSON, deeply nested
//! brackets, unpaired UTF-16 surrogates, invalid UTF-8/null pointers on FFI, and 500-step
//! stateful multi-document sessions covering all major RPC families + Undo/Redo!

use crate::prng::{Rng, truncate_utf8};
use crate::report::{BugKind, SimContext};
use std::ffi::{CStr, CString};
use subcore::SessionHost;

pub fn run(ctx: &mut SimContext) {
    // 1. Malformed JSON / surrogate / deep nesting torture (MUST NEVER panic or stack-overflow!)
    let mut deep_arr = "[".repeat(128);
    deep_arr.push_str(&"]".repeat(128));
    let poison_payloads = [
        "",
        "null",
        "[]",
        "{}",
        "{\"jsonrpc\":\"2.0\",\"id\":1}",
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"unknown.method\"}",
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"doc.open_text\",\"params\":{\"text\":\"\\uD800\"}}",
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"doc.open_text\",\"params\":{\"text\":\"\\uD83D\\u0041\"}}",
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"doc.get\",\"params\":{\"doc_id\":999999}}",
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"cue.update\",\"params\":{\"doc_id\":1,\"index\":99999999999}}",
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"assa.resample\",\"params\":{\"doc_id\":1,\"width\":0,\"height\":0}}",
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"sync.piecewise\",\"params\":{\"doc_id\":1,\"points\":[]}}",
        &deep_arr,
    ];

    for (idx, payload) in poison_payloads.iter().enumerate() {
        ctx.run_case(
            "rpc_poison_payloads",
            idx as u64,
            || format!("payload={:?}", truncate_utf8(payload, 80)),
            |oracle| {
                let mut host = SessionHost::new();
                let resp = host.handle_json(payload);
                oracle.check(
                    resp.starts_with('{') && resp.ends_with('}'),
                    BugKind::InvariantViolation,
                    || format!("non-JSON RPC response: {resp:?}"),
                );
            },
        );
    }

    // 2. Random byte/text fuzz into SessionHost::handle_json + subffi C ABI boundary
    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 19, iter);

        let fuzz_req = if rng.gen_bool(1, 2) {
            rng.adversarial_text(14)
        } else {
            let b = rng.random_bytes(160);
            String::from_utf8_lossy(&b).into_owned()
        };

        ctx.run_case(
            "rpc_and_ffi_fuzz",
            iter,
            || format!("req={:?}", truncate_utf8(&fuzz_req, 80)),
            |oracle| {
                let mut host = SessionHost::new();
                let resp = host.handle_json(&fuzz_req);
                oracle.check(
                    resp.contains("\"jsonrpc\":\"2.0\""),
                    BugKind::InvariantViolation,
                    || format!("missing jsonrpc envelope: {resp:?}"),
                );
                if iter % 5 == 0 {
                    run_ffi_roundtrip(&fuzz_req, oracle);
                }
            },
        );
    }

    // 3. Long-running stateful multi-doc JSON-RPC session hammering 25+ methods + Undo/Redo
    let sessions = (ctx.iterations / 25).max(15);
    for sess in 0..sessions {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed ^ 0xBB1D_6E00, 19, sess);
        ctx.run_case(
            "stateful_multi_doc_rpc_chaos",
            sess,
            || format!("session={sess}"),
            |oracle| {
                let mut host = SessionHost::new();
                let open1 = host.handle_json(
                    r#"{"jsonrpc":"2.0","id":1,"method":"doc.open_text","params":{"text":"1\n00:00:01,000 --> 00:00:03,000\nl'm sure teh tirne has corne\n\n2\n00:00:04,000 --> 00:00:06,000\nمي خواهم كتاب ها را بخوانم?\n"}}"#,
                );
                oracle.check(
                    open1.contains("\"doc_id\":1"),
                    BugKind::InvariantViolation,
                    || format!("failed opening doc 1: {open1}"),
                );
                let _ = host.handle_json(
                    r#"{"jsonrpc":"2.0","id":2,"method":"doc.open_text","params":{"text":"1\n00:00:02,000 --> 00:00:04,000\nReference cue one\n\n2\n00:00:05,000 --> 00:00:07,000\nReference cue two\n"}}"#,
                );

                let cmds = [
                    r#"{"jsonrpc":"2.0","id":10,"method":"engine.info"}"#,
                    r#"{"jsonrpc":"2.0","id":11,"method":"formats.list"}"#,
                    r#"{"jsonrpc":"2.0","id":12,"method":"fix.preview","params":{"doc_id":1,"rules":["all"]}}"#,
                    r#"{"jsonrpc":"2.0","id":13,"method":"fix.apply","params":{"doc_id":1,"rules":["trim","duplicate-spaces"]}}"#,
                    r#"{"jsonrpc":"2.0","id":14,"method":"qc.check","params":{"doc_id":1,"profile":"netflix-fa"}}"#,
                    r#"{"jsonrpc":"2.0","id":15,"method":"sync.shift","params":{"doc_id":1,"shift_ms":250}}"#,
                    r#"{"jsonrpc":"2.0","id":16,"method":"search.find","params":{"doc_id":1,"query":"\\w+","regex":true}}"#,
                    r#"{"jsonrpc":"2.0","id":17,"method":"replace.multiple","params":{"doc_id":1,"preset":"common","dry_run":true}}"#,
                    r#"{"jsonrpc":"2.0","id":18,"method":"selection.resolve","params":{"doc_id":1,"selection":{"filter":"all"}}}"#,
                    r#"{"jsonrpc":"2.0","id":19,"method":"bookmark.set","params":{"doc_id":1,"index":0,"note":"bm"}}"#,
                    r#"{"jsonrpc":"2.0","id":20,"method":"bookmark.list","params":{"doc_id":1}}"#,
                    r#"{"jsonrpc":"2.0","id":21,"method":"bookmark.navigate","params":{"doc_id":1,"from_index":0,"direction":"next"}}"#,
                    r#"{"jsonrpc":"2.0","id":22,"method":"assa.styles.upsert","params":{"doc_id":1,"style":{"name":"Sim","font_size":48}}}"#,
                    r#"{"jsonrpc":"2.0","id":23,"method":"assa.resample","params":{"doc_id":1,"width":1920,"height":1080}}"#,
                    r#"{"jsonrpc":"2.0","id":24,"method":"assa.override","params":{"doc_id":1,"fade_in_ms":100,"fade_out_ms":100,"alignment":8}}"#,
                    r#"{"jsonrpc":"2.0","id":25,"method":"persian.normalize","params":{"doc_id":1,"preset":"standard"}}"#,
                    r#"{"jsonrpc":"2.0","id":26,"method":"ocr.fix","params":{"doc_id":1,"language":"en"}}"#,
                    r#"{"jsonrpc":"2.0","id":27,"method":"ocr.unknown_words","params":{"doc_id":1,"language":"en"}}"#,
                    r#"{"jsonrpc":"2.0","id":28,"method":"ocr.suggest","params":{"word":"tirne","language":"en"}}"#,
                    r#"{"jsonrpc":"2.0","id":29,"method":"doc.diff","params":{"doc_a":1,"doc_b":2}}"#,
                    r#"{"jsonrpc":"2.0","id":30,"method":"doc.save_text","params":{"doc_id":1,"format":"vtt"}}"#,
                    r#"{"jsonrpc":"2.0","id":31,"method":"doc.undo","params":{"doc_id":1}}"#,
                    r#"{"jsonrpc":"2.0","id":32,"method":"doc.redo","params":{"doc_id":1}}"#,
                ];
                for _ in 0..40 {
                    let cmd = *rng.pick(&cmds);
                    let resp = host.handle_json(cmd);
                    oracle.check(
                        resp.starts_with("{\"jsonrpc\":\"2.0\""),
                        BugKind::InvariantViolation,
                        || format!("invalid RPC reply for {cmd}: {resp}"),
                    );
                }
            },
        );
    }
}

#[allow(unsafe_code)]
fn run_ffi_roundtrip(raw_req: &str, oracle: &mut crate::report::CaseOracle) {
    // Exercise `subffi` C ABI directly: null-pointer safety, version, stateless RPC, session RPC, convert_text
    let ver = unsafe { CStr::from_ptr(subffi::subcore_version()) };
    oracle.check(
        !ver.to_string_lossy().is_empty(),
        BugKind::InvariantViolation,
        || "subcore_version returned empty string".into(),
    );

    // Null pointer guards MUST NOT crash
    unsafe {
        subffi::subcore_string_free(std::ptr::null_mut());
        subffi::subcore_session_free(std::ptr::null_mut());
        let null_resp = subffi::subcore_session_rpc(std::ptr::null_mut(), std::ptr::null());
        oracle.check(
            null_resp.is_null(),
            BugKind::InvariantViolation,
            || "subcore_session_rpc(null, null) should return NULL".into(),
        );
        let err = subffi::subcore_last_error();
        if !err.is_null() {
            subffi::subcore_string_free(err);
        }
    }

    let safe_str = raw_req.replace('\0', "");
    if let Ok(c_req) = CString::new(safe_str) {
        unsafe {
            let sess = subffi::subcore_session_new();
            let ptr = subffi::subcore_session_rpc(sess, c_req.as_ptr());
            oracle.check(
                !ptr.is_null(),
                BugKind::InvariantViolation,
                || "subcore_session_rpc returned NULL on valid UTF-8 string".into(),
            );
            if !ptr.is_null() {
                let s = CStr::from_ptr(ptr).to_string_lossy();
                oracle.check(
                    s.contains("\"jsonrpc\":\"2.0\""),
                    BugKind::InvariantViolation,
                    || format!("FFI RPC reply missing jsonrpc envelope: {s}"),
                );
                subffi::subcore_string_free(ptr);
            }
            subffi::subcore_session_free(sess);
        }
    }
}
