//! Shard 13: `OcrFixEngine`, 7-section Subtitle Edit XML fuzzing, dictionary-guided PartialWords
//! safety (never corrupting valid words!), contextual `I`/`l`/`1`/`0` chaos, and Damerau suggestions.

use crate::prng::{Rng, truncate_utf8};
use crate::report::{BugKind, SimContext};
use subcore::ocr_fix::{OcrFixEngine, OcrFixReplaceList, WordDictionary};
use subcore::CueSelection;

pub fn run(ctx: &mut SimContext) {
    let en = OcrFixEngine::english();
    let fa = OcrFixEngine::persian();
    let dict = WordDictionary::builtin_english();

    // Known valid words containing `rn`, `vv`, `cl`, `li`, `ii`, `0`, `1` or Roman/codes that MUST stay intact
    const MUST_NOT_CORRUPT: &[&str] = &[
        "morning", "burn", "turn", "learn", "return", "corner", "warn", "born", "corn",
        "clear", "clean", "class", "close", "clock", "cloud", "claim", "climb",
        "light", "like", "line", "list", "little", "live", "believe", "police", "family",
        "Chapter", "III", "IV", "VIII", "XII", "iPhone", "iPad", "NASA", "FBI", "H264", "CO2", "1080p", "MP4",
    ];

    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 13, iter);
        let text = rng.adversarial_text(20);

        // 1. Tag-safe fuzzing & no-corruption oracle on OcrFixEngine (EN + FA)
        ctx.run_case(
            "ocr_fix_chaos_and_word_protection",
            iter,
            || format!("text={:?}", truncate_utf8(&text, 100)),
            |oracle| {
                let _ = en.fix_text(&text);
                let _ = fa.fix_text(&text);

                // Valid words inside HTML/ASS tags must NEVER be corrupted by PartialWords or I/l rules
                let w1 = *rng.pick(MUST_NOT_CORRUPT);
                let w2 = *rng.pick(MUST_NOT_CORRUPT);
                let clean = format!("{{\\an8}}<i>{w1}</i> and <font color=\"#00FF00\">{w2}</font>");
                let fixed = en.fix_text(&clean);
                oracle.check(
                    fixed == clean,
                    BugKind::InvariantViolation,
                    || format!("OcrFixEngine corrupted valid text:\n  in:  {clean:?}\n  out: {fixed:?}"),
                );
            },
        );

        // 2. Subtitle Edit 7-section XML fuzz & round-trip
        let xml_fuzz = rng.adversarial_text(12);
        ctx.run_case(
            "ocr_xml_fuzz",
            iter,
            || format!("xml={:?}", truncate_utf8(&xml_fuzz, 80)),
            |oracle| {
                let parsed = OcrFixReplaceList::from_subtitle_edit_xml(&xml_fuzz);
                let ser = parsed.to_subtitle_edit_xml();
                let reparsed = OcrFixReplaceList::from_subtitle_edit_xml(&ser);
                oracle.check(
                    reparsed == parsed,
                    BugKind::InvariantViolation,
                    || "OcrFixReplaceList XML roundtrip mismatch".into(),
                );
            },
        );

        // 3. Dry-run differential + unknown words + Damerau suggestions
        if iter % 5 == 0 {
            let sub = rng.adversarial_subtitle(8);
            ctx.run_case(
                "ocr_subtitle_differential_and_suggest",
                iter,
                || format!("cues={}", sub.cues.len()),
                |oracle| {
                    let mut d = sub.clone();
                    let dr = en.fix_subtitle(&mut d, &CueSelection::All, true);
                    oracle.check(d == sub, BugKind::DifferentialMismatch, || "ocr dry_run mutated sub".into());
                    let mut l = sub.clone();
                    let lr = en.fix_subtitle(&mut l, &CueSelection::All, false);
                    oracle.check(
                        dr.changes.len() == lr.changes.len(),
                        BugKind::DifferentialMismatch,
                        || format!("ocr dry={} != live={}", dr.changes.len(), lr.changes.len()),
                    );
                    let hits = en.find_unknown_words(&sub, &CueSelection::All, 3);
                    for h in hits.iter().take(5) {
                        oracle.check(
                            h.suggestions.len() <= 3,
                            BugKind::InvariantViolation,
                            || format!("suggestions exceeded max=3: {}", h.suggestions.len()),
                        );
                    }
                    let probe = truncate_utf8(&text, 16);
                    let _ = dict.suggest(&probe, 5);
                },
            );
        }
    }
}
