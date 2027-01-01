//! Shard 08: MultipleReplaceSet — Subtitle Edit XML fuzzing, dry-run == apply differential,
//! Perl case conversion + ASS `{\u1}` tag protection, and random rule groups.

use crate::prng::{Rng, truncate_utf8};
use crate::report::{BugKind, SimContext};
use subcore::multiple_replace::{MultipleReplaceSet, ReplaceGroup, ReplaceRule, ReplaceRuleKind};

pub fn run(ctx: &mut SimContext) {
    let presets = [
        MultipleReplaceSet::preset_common_cleanup(),
        MultipleReplaceSet::preset_persian_cleanup(),
    ];

    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 8, iter);

        // 1. Random MultipleReplaceSet: XML round-trip + dry-run == apply differential
        let mut set = if rng.gen_bool(1, 3) {
            rng.pick(&presets).clone()
        } else {
            let mut s = MultipleReplaceSet::new();
            let g_cnt = 1 + rng.gen_range_usize(3);
            for g in 0..g_cnt {
                let mut rules = Vec::new();
                for _ in 0..(1 + rng.gen_range_usize(4)) {
                    let kind = *rng.pick(&[
                        ReplaceRuleKind::Normal,
                        ReplaceRuleKind::CaseSensitive,
                        ReplaceRuleKind::WholeWord,
                        ReplaceRuleKind::RegularExpression,
                    ]);
                    let find = match kind {
                        ReplaceRuleKind::RegularExpression => {
                            (*rng.pick(&["\\b(hello)\\b", "(\\d+)", "\\s{2,}", "(\\p{Arabic}+)", "\\.+"]))
                                .to_string()
                        }
                        _ => (*rng.pick(&["Hello", "teh", "سلام", "..", "  ", "world"])).to_string(),
                    };
                    let repl = (*rng.pick(&["\\u$1", "\\U$1\\E", "{\\u1}$1{\\u0}", "World", " ", ""])).to_string();
                    rules.push(ReplaceRule {
                        enabled: rng.gen_bool(4, 5),
                        find,
                        replace_with: repl,
                        kind,
                        description: format!("rule-{g}"),
                        ignore_tags: rng.gen_bool(1, 2),
                    });
                }
                s.groups.push(ReplaceGroup {
                    name: format!("Group{g}"),
                    enabled: rng.gen_bool(4, 5),
                    rules,
                });
            }
            s
        };

        let sub = rng.adversarial_subtitle(10);
        ctx.run_case(
            "multiple_replace_differential_and_xml",
            iter,
            || format!("groups={} cues={}", set.groups.len(), sub.cues.len()),
            |oracle| {
                // XML round-trip must preserve group count & parse cleanly
                let xml = set.to_subtitle_edit_xml();
                let reparsed = MultipleReplaceSet::from_subtitle_edit_xml(&xml);
                oracle.check(
                    reparsed.groups.len() == set.groups.len(),
                    BugKind::InvariantViolation,
                    || format!("XML roundtrip group count mismatch: {} != {}", reparsed.groups.len(), set.groups.len()),
                );

                // Dry-run MUST NOT mutate input and MUST match live report
                let mut dry_sub = sub.clone();
                let dry_res = set.apply(&mut dry_sub, true);
                oracle.check(
                    dry_sub == sub,
                    BugKind::DifferentialMismatch,
                    || "MultipleReplaceSet::apply(dry_run=true) mutated input!".into(),
                );
                let mut live_sub = sub.clone();
                let live_res = set.apply(&mut live_sub, false);
                if let (Ok(dr), Ok(lr)) = (dry_res, live_res) {
                    oracle.check(
                        dr.total_replacements == lr.total_replacements
                            && dr.cues_changed == lr.cues_changed,
                        BugKind::DifferentialMismatch,
                        || {
                            format!(
                                "dry vs live mismatch: dry=({}, {}) live=({}, {})",
                                dr.total_replacements, dr.cues_changed, lr.total_replacements, lr.cues_changed
                            )
                        },
                    );
                }

                // ASS `{\u1}` / `{\u0}` protection invariant under Perl case escapes
                let ass_rule = MultipleReplaceSet::from_rules(
                    "ass_guard",
                    vec![ReplaceRule::regex("(\\w+)", "{\\u1}\\u$1{\\u0}", "ass-u1")],
                );
                let mut ass_sub = subcore::Subtitle::new();
                ass_sub.push_cue(
                    subcore::Timestamp::ZERO,
                    subcore::Timestamp::from_millis(2000),
                    "hello",
                );
                if ass_rule.apply(&mut ass_sub, false).is_ok() {
                    oracle.check(
                        ass_sub.cues[0].text == "{\\u1}Hello{\\u0}",
                        BugKind::InvariantViolation,
                        || format!("ASS {{\\u1}} corrupted: {:?}", ass_sub.cues[0].text),
                    );
                }
            },
        );

        // 2. Arbitrary malformed XML fuzz into from_subtitle_edit_xml
        let junk_xml = rng.adversarial_text(14);
        ctx.run_case(
            "multiple_replace_xml_fuzz",
            iter,
            || format!("xml={:?}", truncate_utf8(&junk_xml, 80)),
            |_oracle| {
                let parsed = MultipleReplaceSet::from_subtitle_edit_xml(&junk_xml);
                set.groups.extend(parsed.groups);
            },
        );
    }
}
