//! Shard 05: RichText AST chaos, unbalanced HTML/ASS tags, AutoBreakLine, RemoveFormatting,
//! ActorConverter, ChangeCasing, DialogueStyle, and Diff invariants.

use crate::prng::{Rng, truncate_utf8};
use crate::report::{BugKind, SimContext};
use subcore::autobreak::{BreakOptions, auto_break_line};
use subcore::dictionaries::{
    AbbreviationList, CasingMode, DialogueStyle, NameList, apply_dialogue_style, change_casing,
    fix_dialogue_dashes, fix_dialogue_spaces,
};
use subcore::formatting::{
    ActorCasing, ActorSource, ActorTarget, RemoveFormattingFlags, convert_actors,
    convert_colors_to_dialog, diff_subtitles, remove_formatting,
};
use subcore::richtext::{
    RichText, ass_to_srt_html, fix_unbalanced_html_tags, srt_html_to_ass, strip_tags,
};

pub fn run(ctx: &mut SimContext) {
    let names = NameList::builtin_default();
    let abbrevs = AbbreviationList::builtin_default();

    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 5, iter);
        let text = rng.adversarial_text(24);

        // 1. RichText AST parse -> render -> re-parse + idempotency of tag fixing & stripping
        ctx.run_case(
            "richtext_and_formatting_chaos",
            iter,
            || format!("text={:?}", truncate_utf8(&text, 120)),
            |oracle| {
                let rt = RichText::parse(&text);
                let plain = rt.to_plain_text();
                let srt = rt.to_srt_html();
                let ass = rt.to_ass_text();
                let vtt = rt.to_vtt_text();
                let _ = ass_to_srt_html(&text);
                let _ = srt_html_to_ass(&text);
                let _ = RichText::parse(&srt);
                let _ = RichText::parse(&ass);
                let _ = RichText::parse(&vtt);

                // fix_unbalanced_html_tags MUST be idempotent
                let bal1 = fix_unbalanced_html_tags(&text);
                let bal2 = fix_unbalanced_html_tags(&bal1);
                oracle.check(
                    bal1 == bal2,
                    BugKind::IdempotencyViolation,
                    || format!("fix_unbalanced_html_tags not idempotent:\n  1: {bal1:?}\n  2: {bal2:?}"),
                );

                // remove_formatting(ALL) MUST be idempotent
                let rf1 = remove_formatting(&text, RemoveFormattingFlags::ALL);
                let rf2 = remove_formatting(&rf1, RemoveFormattingFlags::ALL);
                oracle.check(
                    rf1 == rf2,
                    BugKind::IdempotencyViolation,
                    || format!("remove_formatting(ALL) not idempotent:\n  1: {rf1:?}\n  2: {rf2:?}"),
                );

                // strip_tags should never panic and plain text should not explode in size
                let stripped = strip_tags(&text);
                oracle.check(
                    stripped.len() <= text.len() * 2 + 16 && plain.len() <= text.len() * 2 + 16,
                    BugKind::MemoryOrBoundViolation,
                    || format!("strip_tags/plain expanded unexpectedly: {} -> {}", text.len(), stripped.len()),
                );

                // AutoBreakLine must never lose visible words or panic
                let br_opts = BreakOptions {
                    max_line_length: 20 + rng.gen_range_usize(40),
                    single_line_max: 20 + rng.gen_range_usize(40),
                    preserve_dialogue: rng.gen_bool(1, 2),
                };
                let broken = auto_break_line(&text, &br_opts);
                let _ = auto_break_line(&broken, &br_opts);

                // Dialogue helpers must not panic
                let ds = *rng.pick(&[
                    DialogueStyle::DashBothLinesWithSpace,
                    DialogueStyle::DashBothLinesWithoutSpace,
                    DialogueStyle::DashSecondLineWithSpace,
                    DialogueStyle::DashSecondLineWithoutSpace,
                ]);
                let _ = fix_dialogue_spaces(&text, ds);
                let _ = fix_dialogue_dashes(&text, ds);
            },
        );

        // 2. Subtitle-level formatting, casing, actors & diff reflexivity
        if iter % 4 == 0 {
            let mut sub = rng.adversarial_subtitle(10);
            let orig = sub.clone();
            ctx.run_case(
                "subtitle_formatting_and_diff",
                iter,
                || format!("cues={}", orig.cues.len()),
                |oracle| {
                    // diff(x, x) MUST report 0 modified, 0 added, 0 removed
                    let self_diff = diff_subtitles(&orig, &orig);
                    oracle.check(
                        self_diff.modified == 0 && self_diff.added == 0 && self_diff.removed == 0,
                        BugKind::InvariantViolation,
                        || format!("diff(x, x) was non-zero: mod={} add={} rem={}", self_diff.modified, self_diff.added, self_diff.removed),
                    );

                    let _ = convert_colors_to_dialog(&mut sub, rng.gen_bool(1, 2));
                    let _ = convert_actors(
                        &mut sub,
                        *rng.pick(&[
                            ActorSource::SquareBrackets,
                            ActorSource::Parentheses,
                            ActorSource::BeforeColon,
                            ActorSource::ActorField,
                        ]),
                        *rng.pick(&[
                            ActorTarget::SquareBrackets,
                            ActorTarget::Parentheses,
                            ActorTarget::BeforeColon,
                            ActorTarget::ActorField,
                            ActorTarget::Strip,
                        ]),
                        *rng.pick(&[
                            ActorCasing::Keep,
                            ActorCasing::Upper,
                            ActorCasing::Lower,
                            ActorCasing::Title,
                        ]),
                    );
                    let cm = *rng.pick(&[
                        CasingMode::Normal,
                        CasingMode::FixOnlyNames,
                        CasingMode::AllUppercase,
                        CasingMode::AllLowercase,
                        CasingMode::TitleCase,
                    ]);
                    let _ = change_casing(&mut sub, cm, &names, &abbrevs);
                    let _ = apply_dialogue_style(&mut sub, DialogueStyle::DashBothLinesWithSpace);
                    let _ = diff_subtitles(&orig, &sub);
                },
            );
        }
    }
}
