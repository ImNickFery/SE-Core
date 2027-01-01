//! Shard 10: Monte Carlo Synchronization — `PiecewiseSync` (with jump-slope duration guard),
//! `LinearSync`, `change_frame_rate`, `snap_to_shot_changes`, `bridge_short_gaps`, and
//! 3-stage language-agnostic `sync_via_other_subtitle` under FPS drift + commercial breaks + noise!

use crate::prng::Rng;
use crate::report::{BugKind, SimContext};
use subcore::sync::{
    ExtrapolationMode, LinearSync, PiecewiseSync, ReferenceSyncOptions, bridge_short_gaps,
    change_frame_rate, interval_overlap_f1, snap_to_shot_changes, sync_via_other_subtitle,
};
use subcore::{FrameRate, Subtitle, Timestamp};

pub fn run(ctx: &mut SimContext) {
    // 1. PiecewiseSync & LinearSync property fuzzing
    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 10, iter);
        let mut sub = rng.adversarial_subtitle(18);
        // Normalize valid non-inverted cues for sync invariant checks
        for c in &mut sub.cues {
            if c.end < c.start {
                c.end = c.start + Timestamp::from_millis(1_000);
            }
        }

        let n_anchors = 1 + rng.gen_range_usize(6);
        let mut anchors = Vec::with_capacity(n_anchors);
        let mut old_t = rng.gen_range_i64(0, 5_000);
        let mut new_t = rng.gen_range_i64(0, 10_000);
        for _ in 0..n_anchors {
            anchors.push((Timestamp::from_millis(old_t), Timestamp::from_millis(new_t)));
            old_t += rng.gen_range_i64(1_000, 120_000);
            new_t += rng.gen_range_i64(500, 180_000);
        }
        let extrap = *rng.pick(&[
            ExtrapolationMode::ConstantOffset,
            ExtrapolationMode::EdgeSlope,
            ExtrapolationMode::GlobalTrend,
        ]);

        ctx.run_case(
            "piecewise_and_linear_sync_invariants",
            iter,
            || format!("cues={} anchors={} extrap={extrap:?}", sub.cues.len(), anchors.len()),
            |oracle| {
                if let Ok(pw) = PiecewiseSync::from_anchors(&anchors, extrap) {
                    let mut copy = sub.clone();
                    pw.apply(&mut copy);
                    for c in &copy.cues {
                        oracle.check(
                            c.start.as_micros() >= 0 && c.end >= c.start,
                            BugKind::InvariantViolation,
                            || format!("PiecewiseSync produced invalid cue: {:?}..{:?}", c.start, c.end),
                        );
                    }
                    // Anchors themselves must map to exact target timestamps!
                    for &(oa, na) in pw.anchors() {
                        let mapped = pw.map(oa);
                        let err = (mapped.as_micros() - na.as_micros()).abs();
                        oracle.check(
                            err <= 10,
                            BugKind::InvariantViolation,
                            || format!("Anchor map drift: {oa:?} -> {mapped:?} (expected {na:?})"),
                        );
                    }
                }

                if anchors.len() >= 2
                    && let Ok(lin) = LinearSync::fit_points(&anchors)
                {
                    let mut copy = sub.clone();
                    lin.apply(&mut copy);
                }

                let mut fps_sub = sub.clone();
                let _ = change_frame_rate(&mut fps_sub, FrameRate::FPS_23_976, FrameRate::FPS_25);
                let shots: Vec<Timestamp> = (0..10)
                    .map(|k| Timestamp::from_millis(k * 4_000))
                    .collect();
                let _ = snap_to_shot_changes(
                    &mut fps_sub,
                    &shots,
                    Timestamp::from_millis(250),
                    Timestamp::from_millis(200),
                );
                let _ = bridge_short_gaps(
                    &mut fps_sub,
                    Timestamp::from_millis(300),
                    Timestamp::from_millis(40),
                );
            },
        );
    }

    // 2. Monte Carlo 3-stage `sync_via_other_subtitle` stress (FPS drift + commercial cuts + noise)
    let mc_trials = (ctx.iterations / 15).max(30);
    for trial in 0..mc_trials {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed ^ 0xA070_51BC, 10, trial);

        // Build realistic 60-cue reference movie timeline (irregular rhythm so overlap peak is unique!)
        let mut reference = Subtitle::new();
        let mut t = 3_000i64;
        for i in 0..60 {
            let dur = rng.gen_range_i64(1_200, 3_600);
            reference.push_cue(
                Timestamp::from_millis(t),
                Timestamp::from_millis(t + dur),
                format!("Ref line {i}"),
            );
            t += dur + rng.gen_range_i64(1_500, 8_500);
        }

        // Synthesize distorted target (in a DIFFERENT language!) with random offset, FPS ratio,
        // commercial-break cut jump, jitter, and dropped cues!
        let offset_ms = rng.gen_range_i64(-15_000, 25_000);
        let scale = *rng.pick(&[1.0f64, 25.0 / 23.976, 23.976 / 25.0, 24.0 / 25.0]);
        let has_cut = rng.gen_bool(1, 2);
        let cut_idx = 20 + rng.gen_range_usize(20);
        let cut_jump_ms = if has_cut {
            rng.gen_range_i64(2_500, 18_000)
        } else {
            0
        };

        let mut target = Subtitle::new();
        for (i, rc) in reference.cues.iter().enumerate() {
            // Randomly drop 8% of cues to simulate real translation differences
            if rng.gen_bool(2, 25) {
                continue;
            }
            let jitter = rng.gen_range_i64(-90, 90);
            let extra_jump = if i >= cut_idx { cut_jump_ms } else { 0 };
            let raw_s = (rc.start.as_millis_rounded() as f64 / scale).round() as i64 - offset_ms - extra_jump + jitter;
            let raw_e = (rc.end.as_millis_rounded() as f64 / scale).round() as i64 - offset_ms - extra_jump + jitter;
            if raw_s >= 0 && raw_e > raw_s + 200 {
                target.push_cue(
                    Timestamp::from_millis(raw_s),
                    Timestamp::from_millis(raw_e),
                    format!("ترجمه خط {i}"),
                );
            }
        }

        ctx.run_case(
            "reference_autosync_monte_carlo",
            trial,
            || {
                format!(
                    "offset={offset_ms}ms scale={scale:.5} cut={has_cut}({cut_jump_ms}ms) cues={}",
                    target.cues.len()
                )
            },
            |oracle| {
                let before_f1 = interval_overlap_f1(&target, &reference);
                let dry_opts = ReferenceSyncOptions {
                    dry_run: true,
                    ..ReferenceSyncOptions::default()
                };
                let mut dry_t = target.clone();
                let dry_res = sync_via_other_subtitle(&mut dry_t, &reference, &dry_opts);
                oracle.check(
                    dry_t == target,
                    BugKind::DifferentialMismatch,
                    || "sync_via_other_subtitle dry_run mutated target!".into(),
                );

                let live_opts = ReferenceSyncOptions {
                    dry_run: false,
                    ..ReferenceSyncOptions::default()
                };
                let mut live_t = target.clone();
                let live_res = sync_via_other_subtitle(&mut live_t, &reference, &live_opts);

                oracle.check(
                    dry_res.is_ok() == live_res.is_ok(),
                    BugKind::DifferentialMismatch,
                    || format!("dry vs live Ok mismatch: {:?} vs {:?}", dry_res.is_ok(), live_res.is_ok()),
                );

                if let Ok(rep) = live_res {
                    let after_f1 = interval_overlap_f1(&live_t, &reference);
                    oracle.check(
                        after_f1 >= before_f1 - 0.02 && after_f1 >= 0.70,
                        BugKind::InvariantViolation,
                        || {
                            format!(
                                "autosync poor alignment: before={before_f1:.3} after={after_f1:.3} conf={:.3} mode={:?}",
                                rep.confidence, rep.mode
                            )
                        },
                    );
                    for c in &live_t.cues {
                        oracle.check(
                            c.start.as_micros() >= 0 && c.end >= c.start,
                            BugKind::InvariantViolation,
                            || format!("autosync produced invalid cue {:?}..{:?}", c.start, c.end),
                        );
                    }
                }
            },
        );
    }
}
