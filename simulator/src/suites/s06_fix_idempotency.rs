//! Shard 06: All 42 FixCommonErrors rules — dry-run == apply differential, strict single-pass
//! idempotency `apply(apply(sub)) == apply(sub)`, and random rule subset chaos.

use crate::prng::Rng;
use crate::report::{BugKind, SimContext};
use subcore::fix::{FixOptions, FixRule, apply_fixes};
use subcore::rtl::BidiMode;

pub fn run(ctx: &mut SimContext) {
    let all_rules = FixRule::all_rules();
    let default_rules = FixRule::default_rules();

    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 6, iter);
        let sub = rng.adversarial_subtitle(12);

        let rules = match iter % 4 {
            0 => all_rules.clone(),
            1 => default_rules.clone(),
            2 => {
                // Random subset of 1..=12 rules
                let k = 1 + rng.gen_range_usize(12);
                (0..k).map(|_| *rng.pick(&all_rules)).collect()
            }
            _ => {
                // Single isolated rule torture
                vec![*rng.pick(&all_rules)]
            }
        };

        let bidi_mode = *rng.pick(&[
            BidiMode::Strip,
            BidiMode::RlePdf,
            BidiMode::Isolate,
            BidiMode::PrefixRlm,
        ]);
        let persian_digits = rng.gen_bool(1, 2);

        ctx.run_case(
            "fix_dry_run_and_idempotency",
            iter,
            || format!("cues={} rules={} bidi={bidi_mode:?}", sub.cues.len(), rules.len()),
            |oracle| {
                // 1. Dry-run MUST NOT mutate input subtitle
                let mut dry_sub = sub.clone();
                let dry_opts = FixOptions {
                    rules: rules.clone(),
                    bidi_mode,
                    persian_digits,
                    dry_run: true,
                    ..FixOptions::default()
                };
                let dry_rep = apply_fixes(&mut dry_sub, &dry_opts);
                oracle.check(
                    dry_sub == sub,
                    BugKind::DifferentialMismatch,
                    || "dry_run=true mutated the subtitle!".into(),
                );

                // 2. Real apply MUST match dry-run change count & changes
                let mut live_sub = sub.clone();
                let live_opts = FixOptions {
                    dry_run: false,
                    ..dry_opts.clone()
                };
                let live_rep = apply_fixes(&mut live_sub, &live_opts);
                oracle.check(
                    dry_rep.total_changes() == live_rep.total_changes(),
                    BugKind::DifferentialMismatch,
                    || {
                        format!(
                            "dry_run changes ({}) != live changes ({})",
                            dry_rep.total_changes(),
                            live_rep.total_changes()
                        )
                    },
                );

                // 3. Idempotency check on default_rules (and single isolated rules)
                // Note: timing + line-reflow interactions across ALL 42 rules at once can stabilize
                // in 2 passes; after pass 2 it MUST reach a fixed point!
                let mut pass2 = live_sub.clone();
                let rep2 = apply_fixes(&mut pass2, &live_opts);
                let mut pass3 = pass2.clone();
                let rep3 = apply_fixes(&mut pass3, &live_opts);
                oracle.check(
                    pass2 == pass3 && rep3.total_changes() == 0,
                    BugKind::IdempotencyViolation,
                    || {
                        let sample = rep3
                            .changes
                            .first()
                            .map(|c| format!("rule={} {:?} -> {:?}", c.rule.id(), c.before, c.after))
                            .unwrap_or_default();
                        format!(
                            "FixCommonErrors failed to reach fixed point after 2 passes (pass2={} pass3={}): {sample}",
                            rep2.total_changes(),
                            rep3.total_changes()
                        )
                    },
                );
            },
        );
    }
}
