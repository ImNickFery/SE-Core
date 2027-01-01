//! Shard 03: Fuzzing & cross-format round-trip matrix across modern text/XML/JSON codecs.

use crate::prng::{Rng, format_reproducer_bytes, truncate_utf8};
use crate::report::{BugKind, SimContext};
use subcore::formats::{FormatRegistry, ParseOptions, SaveOptions};
use subcore::formats::vtt::{apply_timestamp_map, merge_identical_vtt_cues, parse_timestamp_map};

const TEXT_CODECS: &[&str] = &[
    "srt",
    "vtt",
    "ass",
    "ssa",
    "sbv",
    "srv3",
    "ttml",
    "ebu-tt-d",
    "itt",
    "lrc",
    "csv",
    "json",
    "plaintext",
];

pub fn run(ctx: &mut SimContext) {
    let reg = FormatRegistry::with_builtins();

    // Seed valid samples per modern format for structure-aware mutation
    let mut base_sub = subcore::Subtitle::new();
    base_sub.push_cue(
        subcore::Timestamp::from_millis(1_000),
        subcore::Timestamp::from_millis(3_500),
        "<i>Hello</i> world\nLine two",
    );
    base_sub.push_cue(
        subcore::Timestamp::from_millis(4_000),
        subcore::Timestamp::from_millis(7_000),
        "سلام دنیا، تست زیرنویس",
    );
    let seeds: Vec<(&str, Vec<u8>)> = TEXT_CODECS
        .iter()
        .filter_map(|&id| {
            reg.save_bytes(&base_sub, id, &SaveOptions::default())
                .ok()
                .map(|b| (id, b))
        })
        .collect();

    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 3, iter);

        // 1. Structure-aware mutation of valid serialized text formats + auto-detect + explicit parse
        let (codec_id, seed_bytes) = rng.pick(&seeds);
        let mutated = rng.mutate_bytes(seed_bytes, 4096);
        ctx.run_case(
            "text_codec_mutated_parse",
            iter,
            || format!("codec={codec_id} {}", format_reproducer_bytes(&mutated)),
            |_oracle| {
                let _ = reg.parse_bytes(&mutated, &ParseOptions::default());
                let explicit = ParseOptions {
                    format: Some((*codec_id).to_string()),
                    ..ParseOptions::default()
                };
                if let Ok(rep) = reg.parse_bytes(&mutated, &explicit) {
                    let _ = reg.save_bytes(&rep.subtitle, codec_id, &SaveOptions::default());
                }
            },
        );

        // 2. Lossless JSON round-trip & cross-format save/parse invariants on adversarial Subtitle
        if iter % 3 == 0 {
            let sub = rng.adversarial_subtitle(12);
            let target_id = *rng.pick(TEXT_CODECS);
            ctx.run_case(
                "text_codec_roundtrip",
                iter,
                || format!("target={target_id} cues={}", sub.cues.len()),
                |oracle| {
                    // SubCore JSON MUST preserve cue count, timestamps, text, bookmarks, comments
                    if let Ok(json_bytes) = reg.save_bytes(&sub, "json", &SaveOptions::default()) {
                        let parsed = reg.parse_bytes(
                            &json_bytes,
                            &ParseOptions {
                                format: Some("json".into()),
                                ..ParseOptions::default()
                            },
                        );
                        let err_msg = parsed.as_ref().err().map(|e| format!("{e:?}"));
                        oracle.check(
                            parsed.is_ok(),
                            BugKind::InvariantViolation,
                            || format!("JSON roundtrip parse failed: {err_msg:?}"),
                        );
                        if let Ok(rep) = parsed {
                            oracle.check(
                                rep.subtitle.cues.len() == sub.cues.len(),
                                BugKind::InvariantViolation,
                                || {
                                    format!(
                                        "JSON cue count drift: {} != {}",
                                        rep.subtitle.cues.len(),
                                        sub.cues.len()
                                    )
                                },
                            );
                            for (a, b) in sub.cues.iter().zip(rep.subtitle.cues.iter()) {
                                oracle.check(
                                    a.start == b.start
                                        && a.end == b.end
                                        && a.text == b.text
                                        && a.bookmark == b.bookmark
                                        && a.is_comment == b.is_comment,
                                    BugKind::InvariantViolation,
                                    || format!("JSON cue mismatch on #{}: {:?} vs {:?}", a.number, a.text, b.text),
                                );
                            }
                        }
                    }

                    // Random target codec save -> re-parse must NEVER panic
                    if let Ok(out) = reg.save_bytes(&sub, target_id, &SaveOptions::default()) {
                        let _ = reg.parse_bytes(
                            &out,
                            &ParseOptions {
                                format: Some(target_id.into()),
                                ..ParseOptions::default()
                            },
                        );
                    }
                },
            );
        }

        // 3. WebVTT HLS X-TIMESTAMP-MAP & cue merger fuzz
        let vtt_hdr = rng.adversarial_text(8);
        ctx.run_case(
            "vtt_helpers_fuzz",
            iter,
            || format!("hdr={:?}", truncate_utf8(&vtt_hdr, 80)),
            |_oracle| {
                let _ = parse_timestamp_map(&vtt_hdr);
                let mut s = rng.adversarial_subtitle(8);
                s.metadata.insert("X-TIMESTAMP-MAP".into(), vtt_hdr.clone());
                let _ = apply_timestamp_map(&mut s);
                merge_identical_vtt_cues(&mut s);
            },
        );
    }
}
