//! Shard 11: Advanced ASS / SSA Engine torture — override tag AST, comment blocks,
//! FontScaleRuns, full resolution resampler (incl. vector drawings & LayoutResX/Y),
//! karaoke centisecond conservation, Style Manager, and ASS -> SRT/HTML.

use crate::prng::{Rng, truncate_utf8};
use crate::report::{BugKind, SimContext};
use subcore::assa::*;
use subcore::{Color, Cue, CueSelection, StyleDef, Timestamp};

pub fn run(ctx: &mut SimContext) {
    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 11, iter);
        let text = rng.adversarial_text(22);

        // 1. Tag AST, comment blocks, FontScaleRuns, Resampler, Karaoke & ASS->SRT invariants
        ctx.run_case(
            "assa_tags_resampler_and_karaoke",
            iter,
            || format!("text={:?}", truncate_utf8(&text, 100)),
            |oracle| {
                // Parse -> format -> re-parse AST stability
                let segs1 = parse_ass_segments(&text);
                let fmt1 = format_ass_segments(&segs1);
                let segs2 = parse_ass_segments(&fmt1);
                oracle.check(
                    segs1 == segs2,
                    BugKind::IdempotencyViolation,
                    || format!("parse_ass_segments not stable across format roundtrip:\n  in: {text:?}\n  f1: {fmt1:?}"),
                );

                // remove_comment_blocks MUST be idempotent
                let rc1 = remove_comment_blocks(&text);
                let rc2 = remove_comment_blocks(&rc1);
                oracle.check(
                    rc1 == rc2,
                    BugKind::IdempotencyViolation,
                    || format!("remove_comment_blocks not idempotent: {rc1:?} vs {rc2:?}"),
                );
                let _ = is_comment_only(&text);
                let _ = remove_ssa_tags(&text, true);
                let _ = remove_ssa_tags(&text, false);

                // FontScaleRuns invariants: all scales finite & strictly positive
                let _ = has_size_tags(&text);
                let runs = font_scale_runs(&text, 60.0, 100.0);
                for line in &runs {
                    for r in line {
                        oracle.check(
                            r.scale.is_finite() && r.scale > 0.0,
                            BugKind::InvariantViolation,
                            || format!("invalid font scale {} on run {:?}", r.scale, r.text),
                        );
                    }
                }

                // Resampler on arbitrary resolutions (including zero guard & odd ratios)
                let sw = *rng.pick(&[0u32, 100, 384, 720, 1280, 1440, 1920]);
                let sh = *rng.pick(&[0u32, 100, 288, 480, 576, 720, 1080]);
                let dw = *rng.pick(&[0u32, 200, 720, 1280, 1920, 3840]);
                let dh = *rng.pick(&[0u32, 200, 576, 720, 1080, 2160]);
                let _ = resample_override_tags_font(sw, dw, sh, dh, &text);
                let _ = resample_override_tags_position(sw, dw, sh, dh, &text);
                let _ = resample_override_tags_drawing(sw, dw, sh, dh, &text);
                let _ = layout_resolution_after_resample(1920, 1080, sw, sh, dw, dh);
                let _ = display_resolution(sw, sh, rng.gen_f64() * 3.0);

                // ASS -> SRT/HTML must never panic
                let _ = ass_to_srt_text(&text, false);
                let _ = ass_to_srt_text(&text, true);

                // Strip karaoke MUST be idempotent
                let sk1 = strip_karaoke(&text);
                let sk2 = strip_karaoke(&sk1);
                oracle.check(
                    sk1 == sk2,
                    BugKind::IdempotencyViolation,
                    || format!("strip_karaoke not idempotent: {sk1:?} vs {sk2:?}"),
                );

                // Word karaoke centisecond conservation on clean multi-word cue
                let dur_ms = rng.gen_range_i64(500, 8_000);
                let kcue = Cue::new(
                    1,
                    Timestamp::from_millis(1_000),
                    Timestamp::from_millis(1_000 + dur_ms),
                    "Hello world sing along now",
                );
                let kind = *rng.pick(&[
                    KaraokeKind::K,
                    KaraokeKind::Kf,
                    KaraokeKind::Ko,
                    KaraokeKind::CapK,
                ]);
                let ktxt = generate_word_karaoke(&kcue, kind);
                let mut parsed_cue = kcue.clone();
                parsed_cue.text = ktxt.clone();
                let syls = parse_karaoke(&parsed_cue);
                let sum_cs: u32 = syls.iter().map(|s| s.duration_cs).sum();
                let expected_cs = (dur_ms / 10) as u32;
                oracle.check(
                    sum_cs == expected_cs,
                    BugKind::InvariantViolation,
                    || format!("karaoke cs drift: sum={sum_cs} != expected={expected_cs} ({ktxt:?})"),
                );
                oracle.check(
                    strip_karaoke(&ktxt) == kcue.text,
                    BugKind::InvariantViolation,
                    || format!("strip_karaoke(generate_word_karaoke) lost text: {:?}", strip_karaoke(&ktxt)),
                );
            },
        );

        // 2. Full document resampler + Style Manager chaos
        if iter % 5 == 0 {
            let mut sub = rng.adversarial_subtitle(10);
            let cue_count = sub.cues.len();
            ctx.run_case(
                "assa_full_resample_and_styles",
                iter,
                || format!("cues={cue_count}"),
                |oracle| {
                    set_play_res(&mut sub, 1280, 720);
                    set_layout_resolution(&mut sub, 1280, 720);
                    let _ = upsert_style(
                        &mut sub,
                        StyleDef {
                            name: "Custom".into(),
                            font_size: 44,
                            ..StyleDef::default()
                        },
                    );
                    let _ = duplicate_style(&mut sub, "Custom", "CustomCopy");
                    let _ = rename_style(&mut sub, "CustomCopy", "CustomRenamed");
                    let _ = apply_background_box(&mut sub, &CueSelection::All, "Boxed", Color::BLACK, 4.0);
                    let _ = apply_fade(&mut sub, &CueSelection::All, 150, 200);
                    let _ = apply_alignment(&mut sub, &CueSelection::All, 8);
                    let _ = apply_color(&mut sub, &CueSelection::All, 1, Color::YELLOW);
                    let res = resample_ass_full(&mut sub, 1920, 1080);
                    oracle.check(res.is_ok(), BugKind::InvariantViolation, || format!("resample failed: {res:?}"));
                    oracle.check(
                        get_play_res(&sub) == Some((1920, 1080)),
                        BugKind::InvariantViolation,
                        || format!("PlayRes mismatch after resample: {:?}", get_play_res(&sub)),
                    );
                    let _ = delete_style(&mut sub, "CustomRenamed", Some("Default"));
                    let _ = remove_comment_blocks_subtitle(&sub);
                },
            );
        }
    }
}
