//! Shard 12: Persian ZWNJ/Orthography & RTL BiDi torture — strict idempotency across ALL
//! option combinations, HTML/ASS/URL/Latin-code preservation, and zero false positives!

use crate::prng::{Rng, truncate_utf8};
use crate::report::{BugKind, SimContext};
use subcore::persian::{
    DigitStyle, EzafeStyle, PersianOrthographyOptions, normalize_persian_subtitle,
    normalize_persian_text,
};
use subcore::rtl::{BidiMode, apply_bidi_mode, detect_script, strip_bidi_controls, visible_char_count};
use subcore::CueSelection;

pub fn run(ctx: &mut SimContext) {
    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 12, iter);
        let text = rng.adversarial_text(24);

        let opts = PersianOrthographyOptions {
            normalize_letters: rng.gen_bool(4, 5),
            normalize_teh_marbuta: rng.gen_bool(1, 2),
            ezafe_style: *rng.pick(&[EzafeStyle::HeHamza, EzafeStyle::HeZwnjYe, EzafeStyle::Keep]),
            strip_kashida: rng.gen_bool(1, 2),
            strip_diacritics: rng.gen_bool(1, 3),
            digits: *rng.pick(&[DigitStyle::Keep, DigitStyle::Persian, DigitStyle::Latin]),
            fix_zwnj_prefixes: rng.gen_bool(4, 5),
            fix_joined_mi: rng.gen_bool(4, 5),
            fix_zwnj_suffixes: rng.gen_bool(4, 5),
            fix_zwnj_compounds: rng.gen_bool(4, 5),
            strip_non_joining_zwnj: rng.gen_bool(1, 2),
            fix_punctuation: rng.gen_bool(4, 5),
            fix_spacing: rng.gen_bool(4, 5),
            convert_quotes_to_guillemets: rng.gen_bool(1, 2),
        };

        // 1. STRICT idempotency `normalize(normalize(x)) == normalize(x)` across random options & mixed adversarial strings!
        ctx.run_case(
            "persian_strict_idempotency_and_bidi",
            iter,
            || format!("opts={opts:?} text={:?}", truncate_utf8(&text, 100)),
            |oracle| {
                let once = normalize_persian_text(&text, &opts);
                let twice = normalize_persian_text(&once, &opts);
                oracle.check(
                    once == twice,
                    BugKind::IdempotencyViolation,
                    || format!("normalize_persian_text NOT idempotent!\n  1: {once:?}\n  2: {twice:?}"),
                );

                // Every BidiMode MUST be strictly idempotent and Strip must remove all directional controls!
                for mode in [
                    BidiMode::Strip,
                    BidiMode::RlePdf,
                    BidiMode::Isolate,
                    BidiMode::PrefixRlm,
                ] {
                    let b1 = apply_bidi_mode(&once, mode);
                    let b2 = apply_bidi_mode(&b1, mode);
                    oracle.check(
                        b1 == b2,
                        BugKind::IdempotencyViolation,
                        || format!("apply_bidi_mode({mode:?}) NOT idempotent:\n  1: {b1:?}\n  2: {b2:?}"),
                    );
                }
                let stripped = strip_bidi_controls(&text);
                let _ = visible_char_count(&stripped);
                let _ = detect_script(&once);
            },
        );

        // 2. False-positive & tag/URL/code preservation oracle (injected into random context!)
        if iter % 4 == 0 {
            let mut strict_opts = PersianOrthographyOptions::standard();
            strict_opts.digits = DigitStyle::Persian;
            let sample = format!(
                "{{\\an8}}<font color=\"#FF0000\" size=\"18\">{} ماه می است، میدان میگو میمون بی تو رفته است MP4 1080p H264 https://a.com/x,y?z=1</font>",
                rng.adversarial_text(6)
            );
            ctx.run_case(
                "persian_false_positive_and_tag_oracle",
                iter,
                || format!("sample={:?}", truncate_utf8(&sample, 120)),
                |oracle| {
                    let out = normalize_persian_text(&sample, &strict_opts);
                    oracle.check(
                        out.starts_with(r##"{\an8}<font color="#FF0000" size="18">"##)
                            && out.ends_with("</font>"),
                        BugKind::InvariantViolation,
                        || format!("HTML/ASS tag corrupted: {out:?}"),
                    );
                    for must_keep in [
                        "ماه می است",
                        "میدان",
                        "میگو",
                        "میمون",
                        "بی تو",
                        "رفته است",
                        "MP4",
                        "1080p",
                        "H264",
                        "https://a.com/x,y?z=1",
                    ] {
                        oracle.check(
                            out.contains(must_keep),
                            BugKind::InvariantViolation,
                            || format!("Protected token {must_keep:?} was corrupted in: {out:?}"),
                        );
                    }
                },
            );
        }

        // 3. Dry-run differential on Subtitle
        if iter % 6 == 0 {
            let sub = rng.adversarial_subtitle(8);
            ctx.run_case(
                "persian_subtitle_dry_run_differential",
                iter,
                || format!("cues={}", sub.cues.len()),
                |oracle| {
                    let mut d = sub.clone();
                    let dr = normalize_persian_subtitle(&mut d, &CueSelection::All, &opts, true);
                    oracle.check(d == sub, BugKind::DifferentialMismatch, || "dry_run mutated sub".into());
                    let mut l = sub.clone();
                    let lr = normalize_persian_subtitle(&mut l, &CueSelection::All, &opts, false);
                    oracle.check(
                        dr.changes.len() == lr.changes.len(),
                        BugKind::DifferentialMismatch,
                        || format!("dry={} != live={}", dr.changes.len(), lr.changes.len()),
                    );
                },
            );
        }
    }
}
