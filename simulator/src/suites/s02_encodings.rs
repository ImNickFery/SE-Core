//! Shard 02: All 21 encodings, 5 CJK tables, Windows-1256, BOM & BOM-less UTF-16/32 fuzzing.

use crate::prng::{Rng, format_reproducer_bytes, truncate_utf8};
use crate::report::{BugKind, SimContext};
use subcore::encoding::{Encoding, decode_auto, decode_with, encode_with, normalize_eol};
use subcore::encoding_cjk::{decode_cjk, detect_cjk, encode_cjk};

const ALL_ENCODINGS: &[Encoding] = &[
    Encoding::Utf8,
    Encoding::Utf8Bom,
    Encoding::Utf16Le,
    Encoding::Utf16Be,
    Encoding::Utf32Le,
    Encoding::Utf32Be,
    Encoding::Windows1256,
    Encoding::Windows1252,
    Encoding::Windows1250,
    Encoding::Windows1251,
    Encoding::Windows1253,
    Encoding::Windows1254,
    Encoding::Windows1255,
    Encoding::Koi8R,
    Encoding::Iso8859_2,
    Encoding::Iso8859_1,
    Encoding::ShiftJis,
    Encoding::EucJp,
    Encoding::Gbk,
    Encoding::Big5,
    Encoding::EucKr,
];

const CJK_ENCODINGS: &[Encoding] = &[
    Encoding::ShiftJis,
    Encoding::EucJp,
    Encoding::Gbk,
    Encoding::Big5,
    Encoding::EucKr,
];

pub fn run(ctx: &mut SimContext) {
    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 2, iter);

        // 1. Raw arbitrary byte fuzzing across decode_auto, decode_with (all 21), and detect_cjk
        let raw = rng.random_bytes(512);
        let enc = *rng.pick(ALL_ENCODINGS);
        ctx.run_case(
            "decode_random_bytes",
            iter,
            || format!("enc={} {}", enc.name(), format_reproducer_bytes(&raw)),
            |_oracle| {
                let _ = decode_auto(&raw);
                let _ = decode_with(&raw, enc);
                let _ = detect_cjk(&raw);
                for &cjk in CJK_ENCODINGS {
                    let _ = decode_cjk(&raw, cjk);
                }
            },
        );

        // 2. Unicode round-trip invariants (UTF-8, UTF-8 BOM, UTF-16 LE/BE, UTF-32 LE/BE)
        let text = rng.adversarial_text(20);
        ctx.run_case(
            "unicode_lossless_roundtrip",
            iter,
            || format!("text={:?}", truncate_utf8(&text, 96)),
            |oracle| {
                let norm = normalize_eol(&text);
                for &uenc in &[
                    Encoding::Utf8,
                    Encoding::Utf8Bom,
                    Encoding::Utf16Le,
                    Encoding::Utf16Be,
                    Encoding::Utf32Le,
                    Encoding::Utf32Be,
                ] {
                    if let Ok(bytes) = encode_with(&norm, uenc) {
                        let dec = decode_with(&bytes, uenc);
                        oracle.check(
                            dec.as_ref().map(|d| d.text.as_str()).ok() == Some(norm.as_str()),
                            BugKind::InvariantViolation,
                            || format!("Unicode roundtrip failed for {}", uenc.name()),
                        );
                    }
                }
                // All 21 encodings must never panic on encode -> decode
                let bytes = encode_with(&text, enc);
                if let Ok(b) = bytes {
                    let _ = decode_with(&b, enc);
                    let _ = decode_auto(&b);
                }
                for &cjk in CJK_ENCODINGS {
                    let b = encode_cjk(&text, cjk);
                    let back = decode_cjk(&b, cjk);
                    // Re-encoding decoded CJK text must be idempotent!
                    let b2 = encode_cjk(&back, cjk);
                    let back2 = decode_cjk(&b2, cjk);
                    oracle.check(
                        back == back2,
                        BugKind::IdempotencyViolation,
                        || format!("CJK encode/decode not idempotent for {}", cjk.name()),
                    );
                }
            },
        );

        // 3. Encoding::parse fuzz
        let name_fuzz = rng.adversarial_text(3);
        ctx.run_case(
            "encoding_parse_fuzz",
            iter,
            || format!("name={:?}", truncate_utf8(&name_fuzz, 64)),
            |_oracle| {
                let _ = Encoding::parse(&name_fuzz);
            },
        );
    }
}
