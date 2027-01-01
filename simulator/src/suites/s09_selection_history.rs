//! Shard 09: Stateful Chaos Monkey — composable `CueSelection` bulk operations, bookmarks,
//! comments, and exact `HistoryStack` Undo/Redo state-machine model checking!

use crate::prng::{Rng, truncate_utf8};
use crate::report::{BugKind, SimContext};
use subcore::fix::{FixOptions, FixRule};
use subcore::formatting::RemoveFormattingFlags;
use subcore::history::HistoryStack;
use subcore::ops::{merge_cues, split_cue};
use subcore::selection::{
    CueSelection, DurationAdjustMode, MergeSelectionMode, adjust_duration_selected,
    apply_fixes_selected, auto_break_selected, delete_selected, duplicate_selected,
    export_bookmarks_text, extract_selected, list_bookmarks, merge_selected, next_bookmark,
    prev_bookmark, remove_formatting_selected, set_actor_selected, set_bookmark_selected,
    set_comment_selected, set_style_selected, shift_selected, strip_comments,
    toggle_bookmark_selected, toggle_comment_selected, unbreak_selected,
};
use subcore::Timestamp;

fn gen_selection(rng: &mut Rng, len: usize) -> CueSelection {
    match rng.gen_range_usize(10) {
        0 => CueSelection::All,
        1 => {
            let k = rng.gen_range_usize((len + 3).min(8));
            let idxs: Vec<usize> = (0..k).map(|_| rng.gen_range_usize(len + 2)).collect();
            CueSelection::Indices(idxs)
        }
        2 => {
            let a = rng.gen_range_usize(len + 2);
            let b = rng.gen_range_usize(len + 2);
            CueSelection::Range { start: a, end: b }
        }
        3 => CueSelection::TimeRange {
            start: Timestamp::from_millis(rng.gen_range_i64(0, 10_000)),
            end: Timestamp::from_millis(rng.gen_range_i64(0, 20_000)),
        },
        4 => CueSelection::Bookmarked,
        5 => CueSelection::Comments,
        6 => CueSelection::NonComments,
        7 => CueSelection::Style((*rng.pick(&["Default", "Sign", "Missing"])).into()),
        8 => CueSelection::Actor((*rng.pick(&["Alice", "Bob", "علی"])).into()),
        _ => {
            let a = gen_selection(rng, len);
            if rng.gen_bool(1, 2) {
                CueSelection::Inverted(Box::new(a))
            } else {
                let b = gen_selection(rng, len);
                if rng.gen_bool(1, 2) {
                    CueSelection::Union(vec![a, b])
                } else {
                    CueSelection::Intersection(vec![a, b])
                }
            }
        }
    }
}

pub fn run(ctx: &mut SimContext) {
    let sessions = (ctx.iterations / 10).max(20);
    for sess in 0..sessions {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 9, sess);
        let initial = rng.adversarial_subtitle(16);

        ctx.run_case(
            "stateful_selection_and_history_model_check",
            sess,
            || format!("session={sess} initial_cues={}", initial.cues.len()),
            |oracle| {
                let mut doc = initial.clone();
                let mut history = HistoryStack::new(64);
                let mut snapshots = vec![doc.clone()];

                let steps = 25usize;
                for step in 0..steps {
                    let sel = gen_selection(&mut rng, doc.cues.len());
                    // Selection invariants: sorted, deduplicated, strictly in-bounds
                    let resolved = sel.resolve(&doc);
                    for w in resolved.windows(2) {
                        oracle.check(
                            w[0] < w[1],
                            BugKind::InvariantViolation,
                            || format!("CueSelection::resolve not strictly sorted/deduped: {resolved:?}"),
                        );
                    }
                    for &idx in &resolved {
                        oracle.check(
                            idx < doc.cues.len(),
                            BugKind::InvariantViolation,
                            || format!("CueSelection::resolve OOB index {idx} >= {}", doc.cues.len()),
                        );
                    }

                    // Execute a random mutating operation inside HistoryStack
                    let op = rng.gen_range_usize(16);
                    history.execute(format!("op-{step}-{op}"), &mut doc, |s| match op {
                        0 => {
                            let _ = delete_selected(s, &sel);
                        }
                        1 => {
                            if s.cues.len() < 80 {
                                let _ = duplicate_selected(s, &sel);
                            }
                        }
                        2 => {
                            let mode = if rng.gen_bool(1, 2) {
                                MergeSelectionMode::AllIntoOne
                            } else {
                                MergeSelectionMode::ContiguousRuns
                            };
                            let _ = merge_selected(s, &sel, mode, rng.gen_bool(1, 2));
                        }
                        3 => {
                            let delta = Timestamp::from_millis(rng.gen_range_i64(-3_000, 3_000));
                            let _ = shift_selected(s, &sel, delta);
                        }
                        4 => {
                            let mode = match rng.gen_range_usize(4) {
                                0 => DurationAdjustMode::AddMs(rng.gen_range_i64(-500, 1_500)),
                                1 => DurationAdjustMode::ScalePercent(rng.gen_range_i64(50, 200) as f64),
                                2 => DurationAdjustMode::FixedMs(rng.gen_range_i64(500, 4_000)),
                                _ => DurationAdjustMode::RecalculateByCps {
                                    cps: 17.0,
                                    min_ms: 800,
                                    max_ms: 6_000,
                                },
                            };
                            let _ = adjust_duration_selected(s, &sel, mode, true, 40);
                        }
                        5 => {
                            let _ = set_style_selected(s, &sel, Some("Sign"));
                        }
                        6 => {
                            let _ = set_actor_selected(s, &sel, Some("Bob"));
                        }
                        7 => {
                            let _ = set_comment_selected(s, &sel, rng.gen_bool(1, 2));
                        }
                        8 => {
                            let _ = toggle_comment_selected(s, &sel);
                        }
                        9 => {
                            let _ = set_bookmark_selected(s, &sel, Some("check"));
                        }
                        10 => {
                            let _ = toggle_bookmark_selected(s, &sel, "bm");
                        }
                        11 => {
                            let _ = strip_comments(s);
                        }
                        12 => {
                            let opts = FixOptions {
                                rules: vec![FixRule::TrimLines, FixRule::FixDuplicateSpaces],
                                ..FixOptions::default()
                            };
                            let _ = apply_fixes_selected(s, &sel, &opts);
                        }
                        13 => {
                            let _ = remove_formatting_selected(s, &sel, RemoveFormattingFlags::ALL);
                        }
                        14 => {
                            let _ = auto_break_selected(s, &sel, &Default::default());
                            let _ = unbreak_selected(s, &sel, 42);
                        }
                        _ => {
                            if !s.cues.is_empty() && s.cues.len() < 80 {
                                let idx = rng.gen_range_usize(s.cues.len());
                                if rng.gen_bool(1, 2) {
                                    let _ = split_cue(s, idx);
                                } else {
                                    let _ = merge_cues(s, idx, false);
                                }
                            }
                        }
                    });

                    // Verify numbering invariant & bookmark navigation consistency
                    for (i, c) in doc.cues.iter().enumerate() {
                        oracle.check(
                            c.number == i + 1,
                            BugKind::InvariantViolation,
                            || format!("cue numbering broken after op {op}: idx={i} has number={}", c.number),
                        );
                    }
                    let bms = list_bookmarks(&doc);
                    let _ = export_bookmarks_text(&doc);
                    let _ = extract_selected(&doc, &sel);
                    if !bms.is_empty() && !doc.cues.is_empty() {
                        let start = rng.gen_range_usize(doc.cues.len());
                        let nxt = next_bookmark(&doc, start, true);
                        let prv = prev_bookmark(&doc, start, true);
                        oracle.check(
                            nxt.is_some() && prv.is_some(),
                            BugKind::InvariantViolation,
                            || format!("wrap-around bookmark nav returned None when {} bookmarks exist", bms.len()),
                        );
                    }

                    // Only record a snapshot when the op actually mutated `doc`
                    // (matching `HistoryStack::execute`'s documented no-op suppression).
                    if &doc != snapshots.last().unwrap() {
                        snapshots.push(doc.clone());
                    }
                    oracle.check(
                        history.undo_len() == snapshots.len() - 1,
                        BugKind::InvariantViolation,
                        || {
                            format!(
                                "HistoryStack undo_len drift at step {step}: history={} expected={}",
                                history.undo_len(),
                                snapshots.len() - 1
                            )
                        },
                    );
                }

                let mut_count = snapshots.len() - 1;

                // Exact Undo model check all the way back to step 0!
                for step in (0..mut_count).rev() {
                    let undone = history.undo(&mut doc);
                    oracle.check(
                        undone.is_some(),
                        BugKind::InvariantViolation,
                        || format!("undo returned None at step {step}"),
                    );
                    oracle.check(
                        doc == snapshots[step],
                        BugKind::InvariantViolation,
                        || format!("undo state mismatch at step {step}"),
                    );
                }
                oracle.check(
                    history.undo(&mut doc).is_none(),
                    BugKind::InvariantViolation,
                    || "extra undo past initial state returned Some".into(),
                );

                // Exact Redo model check all the way forward to final state!
                for (step, expected) in snapshots.iter().enumerate().take(mut_count + 1).skip(1) {
                    let redone = history.redo(&mut doc);
                    oracle.check(
                        redone.is_some(),
                        BugKind::InvariantViolation,
                        || format!("redo returned None at step {step}"),
                    );
                    oracle.check(
                        &doc == expected,
                        BugKind::InvariantViolation,
                        || format!("redo state mismatch at step {step}"),
                    );
                }
                oracle.check(
                    history.redo(&mut doc).is_none(),
                    BugKind::InvariantViolation,
                    || "extra redo past head returned Some".into(),
                );
            },
        );

        // Spec parser fuzz
        let spec = rng.adversarial_text(6);
        ctx.run_case(
            "selection_spec_parse_fuzz",
            sess,
            || format!("spec={:?}", truncate_utf8(&spec, 64)),
            |_oracle| {
                let _ = CueSelection::parse_one_based_spec(&spec);
            },
        );
    }
}
