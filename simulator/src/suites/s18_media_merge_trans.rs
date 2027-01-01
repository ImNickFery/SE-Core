//! Shard 18: WAV waveform/VAD/shot-changes fuzzing, roll-up/short-line merge, plain-text import,
//! tag-protected translation batches (`protect_tags`/`restore_tags`), dual-subtitle merge,
//! split/append, QC profiles, text-length strategies, language detection & MovieHasher!

use crate::prng::{Rng, format_reproducer_bytes, truncate_utf8};
use crate::report::{BugKind, SimContext};
use subcore::converter::{apply_position_to_assa, webvtt_to_assa};
use subcore::hash::{movie_hash_bytes, murmurhash3_32};
use subcore::language::{detect_language, detect_language_from_filename, detect_language_from_subtitle};
use subcore::media::{
    VadOptions, detect_speech_regions, encode_wav_pcm16, extract_wav_peaks, parse_shot_changes,
    snap_cues_to_speech,
};
use subcore::merge::{
    PlainTextImportOptions, import_plain_text, merge_lines_same_text, merge_roll_up_captions,
    merge_short_lines,
};
use subcore::qc::{QcProfile, check_qc};
use subcore::text_length::{TextLengthStrategy, calculate_length};
use subcore::tools::{
    RemoveHiOptions, SortBy, beautify_timecodes, fix_duration_limits, move_word_down, move_word_up,
    remove_text_for_hi, sort_cues, split_long_lines, unbreak_lines,
};
use subcore::translate::{
    DualMergeMode, DualMergeOptions, SplitMode, append_subtitles, build_translation_batches,
    merge_dual_subtitles, pair_subtitles, protect_tags, restore_tags, split_subtitle,
};
use subcore::FrameRate;

pub fn run(ctx: &mut SimContext) {
    let wav_seed = encode_wav_pcm16(8_000, 1, &[0, 1000, -1000, 20000, -20000, 500, 0, 0].repeat(40));

    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 18, iter);

        // 1. WAV header mutation & VAD fuzzing (must reject bad fmt/data sizes cleanly without OOM/div-by-zero!)
        let wav_buf = if rng.gen_bool(3, 4) {
            rng.mutate_bytes(&wav_seed, 4096)
        } else {
            rng.random_bytes(512)
        };
        let pps = *rng.pick(&[0u32, 1, 10, 50, 200, 1000]);
        ctx.run_case(
            "wav_waveform_vad_fuzz",
            iter,
            || format!("pps={pps} {}", format_reproducer_bytes(&wav_buf)),
            |_oracle| {
                if let Ok(wf) = extract_wav_peaks(&wav_buf, pps) {
                    let speech = detect_speech_regions(&wf, &VadOptions::default());
                    let mut sub = rng.adversarial_subtitle(6);
                    let _ = snap_cues_to_speech(&mut sub, &speech, 250, 40);
                }
                let _ = movie_hash_bytes(&wav_buf);
                let _ = murmurhash3_32(&wav_buf, rng.next_u32());
            },
        );

        // 2. Tag-protection round-trip oracle (`restore_tags(protect_tags(x)) == x`) + text-length + tools
        let text = rng.adversarial_text(18);
        ctx.run_case(
            "translate_protect_tags_and_text_metrics",
            iter,
            || format!("text={:?}", truncate_utf8(&text, 100)),
            |oracle| {
                let prot = protect_tags(&text);
                let (restored, missing) = restore_tags(&prot.clean_text, &prot.tokens);
                oracle.check(
                    missing.is_empty() && restored == text,
                    BugKind::InvariantViolation,
                    || format!("protect/restore_tags loss!\n  in:  {text:?}\n  out: {restored:?}\n  missing={missing:?}"),
                );

                // All 8 TextLengthStrategy variants must return finite >= 0.0
                for strat in [
                    TextLengthStrategy::All,
                    TextLengthStrategy::NoSpace,
                    TextLengthStrategy::NoSpaceOrPunctuation,
                    TextLengthStrategy::Cjk,
                    TextLengthStrategy::CjkNoSpace,
                    TextLengthStrategy::IgnoreArabicDiacritics,
                    TextLengthStrategy::IgnoreArabicDiacriticsNoSpace,
                    TextLengthStrategy::IncludeCompositionCharacters,
                ] {
                    let len = calculate_length(&text, strat);
                    oracle.check(
                        len.is_finite() && len >= 0.0,
                        BugKind::InvariantViolation,
                        || format!("invalid text length {len} for {strat:?}"),
                    );
                }

                let _ = detect_language(&text);
                let _ = detect_language_from_filename(&text);
                let _ = parse_shot_changes(&text, FrameRate::FPS_23_976);
                let _ = move_word_down(&text);
                let _ = move_word_up(&text);
                let _ = import_plain_text(&text, &PlainTextImportOptions::default());
            },
        );

        // 3. Merge, Dual-Sub, Split/Append, QC, Converters & Tools chaos
        if iter % 5 == 0 {
            let mut sub_a = rng.adversarial_subtitle(12);
            let sub_b = rng.adversarial_subtitle(12);
            let a_len = sub_a.cues.len();
            let b_len = sub_b.cues.len();
            ctx.run_case(
                "merge_translate_qc_and_tools",
                iter,
                || format!("a={a_len} b={b_len}"),
                |oracle| {
                    let _ = merge_roll_up_captions(&sub_a, 250);
                    let _ = merge_lines_same_text(&sub_a, 250, true);
                    let _ = merge_short_lines(&sub_a, 500, 42, true);
                    let _ = build_translation_batches(&sub_a, 500, 10);
                    let _ = pair_subtitles(&sub_a, &sub_b, 0.15);
                    for mode in [
                        DualMergeMode::BottomAndTop,
                        DualMergeMode::StackedAligned,
                        DualMergeMode::InterleavedSorted,
                    ] {
                        let _ = merge_dual_subtitles(
                            &sub_a,
                            &sub_b,
                            &DualMergeOptions {
                                mode,
                                ..DualMergeOptions::default()
                            },
                        );
                    }
                    let parts = split_subtitle(
                        &sub_a,
                        &SplitMode::ByPartCount {
                            parts: 3,
                            rebase_to_zero: false,
                        },
                    );
                    let part_refs: Vec<&subcore::Subtitle> = parts.iter().collect();
                    let recombined =
                        append_subtitles(&part_refs, subcore::Timestamp::ZERO, false);
                    oracle.check(
                        recombined.cues.len() == sub_a.cues.len(),
                        BugKind::InvariantViolation,
                        || format!("split+append cue count drift: {} != {}", recombined.cues.len(), sub_a.cues.len()),
                    );

                    let _ = detect_language_from_subtitle(&sub_a);
                    for pname in ["netflix-en", "netflix-fa", "netflix-cjk", "bbc", "ebu"] {
                        if let Some(prof) = QcProfile::by_name(pname) {
                            let _ = check_qc(&sub_a, &prof);
                        }
                    }

                    let mut ass = webvtt_to_assa(&sub_a, 1920, 1080);
                    let _ = apply_position_to_assa(&mut ass);

                    let _ = split_long_lines(&mut sub_a, 42, 1000, 40);
                    let _ = unbreak_lines(&mut sub_a, 42);
                    let _ = fix_duration_limits(&mut sub_a, 1000, 7000, 40);
                    let _ = remove_text_for_hi(&mut sub_a, &RemoveHiOptions::default());
                    let _ = beautify_timecodes(&mut sub_a, FrameRate::FPS_25, &[], 120, 40);
                    sort_cues(&mut sub_a, SortBy::Start, false);
                },
            );
        }
    }
}
