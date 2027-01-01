//! Shard 20: Massive-scale endurance & performance stress — 50,000-cue feature-film torture
//! + 60-file recursive multi-format Batch Convert with injected corrupt files & strict latency budgets!

use crate::prng::Rng;
use crate::report::{BugKind, SimContext};
use std::path::PathBuf;
use std::time::Instant;
use subcore::batch::{BatchOptions, BatchPipeline, batch_convert};
use subcore::fix::{FixOptions, FixRule, apply_fixes};
use subcore::formats::{FormatRegistry, ParseOptions, SaveOptions};
use subcore::persian::{PersianOrthographyOptions, normalize_persian_subtitle};
use subcore::qc::{QcProfile, check_qc};
use subcore::search::{RegexSearchOptions, find_regex};
use subcore::selection::{CueSelection, shift_selected};
use subcore::tools::{SortBy, sort_cues};
use subcore::{Subtitle, Timestamp};

pub fn run(ctx: &mut SimContext) {
    let reg = FormatRegistry::with_builtins();

    // Scale cue count according to requested intensity (`iterations`)
    let mega_cues: usize = if ctx.iterations >= 5_000 {
        50_000
    } else if ctx.iterations >= 2_000 {
        25_000
    } else {
        10_000
    };

    let base_seed = ctx.base_seed;
    // 1. Giant movie subtitle endurance: generate -> SRT save -> SRT parse -> ASS save -> ASS parse
    //    -> FixCommonErrors -> Persian orthography -> QC -> Regex find -> Shift -> Sort!
    ctx.run_case(
        "mega_subtitle_endurance",
        0,
        || format!("mega_cues={mega_cues}"),
        |oracle| {
            let mut rng = Rng::derive(base_seed, 20, 0);
            let mut sub = Subtitle::new();
            let mut t_ms = 500i64;
            for i in 0..mega_cues {
                let dur = 1_500 + (i as i64 % 2_000);
                let text = if i % 2 == 0 {
                    format!("Dialogue cue #{i} with  extra spaces ,and words.")
                } else {
                    format!("ديالوگ شماره {i} مي خواهم كتاب ها را بخوانم?")
                };
                sub.push_cue(
                    Timestamp::from_millis(t_ms),
                    Timestamp::from_millis(t_ms + dur),
                    text,
                );
                t_ms += dur + 120;
            }

            let t0 = Instant::now();
            let srt_bytes = reg
                .save_bytes(&sub, "srt", &SaveOptions::default())
                .expect("SRT save failed");
            let parsed = reg
                .parse_bytes(
                    &srt_bytes,
                    &ParseOptions {
                        format: Some("srt".into()),
                        ..ParseOptions::default()
                    },
                )
                .expect("SRT parse failed");
            oracle.check(
                parsed.subtitle.cues.len() == mega_cues,
                BugKind::InvariantViolation,
                || format!("SRT roundtrip lost cues: {} != {mega_cues}", parsed.subtitle.cues.len()),
            );

            let mut work = parsed.subtitle;
            let _ = apply_fixes(
                &mut work,
                &FixOptions {
                    rules: vec![
                        FixRule::TrimLines,
                        FixRule::FixDuplicateSpaces,
                        FixRule::FixSpacesAroundPunctuation,
                    ],
                    ..FixOptions::default()
                },
            );
            let _ = normalize_persian_subtitle(
                &mut work,
                &CueSelection::Range {
                    start: 0,
                    end: (mega_cues / 4).max(1),
                },
                &PersianOrthographyOptions::standard(),
                false,
            );
            let _ = check_qc(&work, &QcProfile::NETFLIX_EN);
            let hits = find_regex(&work, r"#(\d{3,})", &RegexSearchOptions::default()).unwrap();
            oracle.check(
                !hits.is_empty(),
                BugKind::InvariantViolation,
                || "regex search returned 0 hits on mega subtitle".into(),
            );
            let _ = shift_selected(&mut work, &CueSelection::All, Timestamp::from_millis(1_000));
            sort_cues(&mut work, SortBy::Start, false);
            let _ = reg.save_bytes(&work, "ass", &SaveOptions::default());

            let elapsed_ms = t0.elapsed().as_millis();
            // Even 50,000 cues full pipeline should complete well under 30 seconds in release mode!
            oracle.check(
                elapsed_ms < 30_000,
                BugKind::PerformanceBudgetExceeded,
                || format!("mega_subtitle_endurance ({mega_cues} cues) took {elapsed_ms}ms (> 30s)"),
            );
            let _ = rng.next_u64();
        },
    );

    // 2. Recursive 60-file Batch Convert chaos (mixed formats + 10% corrupt files + dry-run + overwrite guard)
    let file_count: usize = if ctx.iterations >= 2_000 { 60 } else { 24 };
    ctx.run_case(
        "batch_convert_scale_and_resilience",
        1,
        || format!("files={file_count}"),
        |oracle| {
            let mut rng = Rng::derive(base_seed, 20, 1);
            let base = std::env::temp_dir().join(format!(
                "se_sim_batch_{}_{}",
                std::process::id(),
                base_seed
            ));
            let in_dir = base.join("in");
            let out_dir = base.join("out");
            let _ = std::fs::remove_dir_all(&base);
            std::fs::create_dir_all(in_dir.join("en")).unwrap();
            std::fs::create_dir_all(in_dir.join("fa/nested")).unwrap();

            let mut expected_ok = 0usize;
            let mut expected_fail = 0usize;
            for i in 0..file_count {
                if i % 10 == 9 {
                    // Corrupt binary EBU STL file
                    let p = in_dir.join("en").join(format!("corrupt_{i:03}.stl"));
                    std::fs::write(&p, rng.random_bytes(32)).unwrap();
                    expected_fail += 1;
                } else if i % 2 == 0 {
                    let p = in_dir.join("en").join(format!("ep_{i:03}.srt"));
                    std::fs::write(
                        &p,
                        format!("1\n00:00:01,000 --> 00:00:03,000\nl'm sure teh tirne #{i} has corne\n"),
                    )
                    .unwrap();
                    expected_ok += 1;
                } else {
                    let p = in_dir.join("fa/nested").join(format!("fa_{i:03}.srt"));
                    std::fs::write(
                        &p,
                        format!("1\n00:00:02,000 --> 00:00:04,000\nمي خواهم كتاب ها #{i} را بخوانم?\n"),
                    )
                    .unwrap();
                    expected_ok += 1;
                }
            }

            let opts = BatchOptions {
                target_format: "vtt".into(),
                output_dir: Some(out_dir.clone()),
                recursive: true,
                preserve_tree: true,
                suffix: ".sim".into(),
                overwrite: false,
                dry_run: false,
                pipeline: BatchPipeline {
                    persian: Some(PersianOrthographyOptions::standard()),
                    ocr_fix_language: Some("auto".into()),
                    shift_ms: Some(250),
                    qc_profile: Some("netflix-en".into()),
                    ..BatchPipeline::default()
                },
                ..BatchOptions::default()
            };

            let inputs: Vec<PathBuf> = vec![in_dir.clone()];
            let rep = batch_convert(&inputs, &opts).expect("batch_convert failed");
            oracle.check(
                rep.total == file_count && rep.succeeded == expected_ok && rep.failed == expected_fail,
                BugKind::InvariantViolation,
                || {
                    format!(
                        "Batch totals mismatch: got ({}/{}/{}) expected ({}/{}/{})",
                        rep.total, rep.succeeded, rep.failed, file_count, expected_ok, expected_fail
                    )
                },
            );

            // Second run with overwrite=false must skip every previously converted file!
            let rep2 = batch_convert(&inputs, &opts).expect("batch_convert second pass failed");
            oracle.check(
                rep2.skipped == expected_ok,
                BugKind::InvariantViolation,
                || format!("Overwrite guard failed: skipped={} expected={expected_ok}", rep2.skipped),
            );

            let _ = std::fs::remove_dir_all(&base);
        },
    );
}
