//! Regression tests locking in genuine bugs discovered by the 20-shard adversarial simulator (`se-sim`).

use subcore::fix::{FixOptions, FixRule, apply_fixes};
use subcore::persian::{PersianOrthographyOptions, normalize_persian_text};
use subcore::{Subtitle, Timestamp};

#[test]
fn regression_fix_short_duration_and_overlap_reach_fixed_point() {
    // Discovered by shard s06_fix_idempotency: when two cues start simultaneously or
    // within `min_gap_ms`, FixShortDisplayTimes used to ignore `cap` whenever `cap <= start`,
    // extending cue[0] into cue[1] only for FixOverlappingTimecodes to chop it back to 1ms
    // on every single pass (infinite ping-pong oscillation).
    let mut sub = Subtitle::new();
    sub.push_cue(
        Timestamp::from_millis(29_237),
        Timestamp::from_millis(29_400),
        "First overlapping cue",
    );
    sub.push_cue(
        Timestamp::from_millis(29_237),
        Timestamp::from_millis(31_000),
        "Simultaneous second cue",
    );
    sub.push_cue(
        Timestamp::from_millis(31_020),
        Timestamp::from_millis(38_500),
        "Long cue with tiny gap to next",
    );
    sub.push_cue(
        Timestamp::from_millis(38_100),
        Timestamp::from_millis(40_000),
        "Fourth cue",
    );

    let opts = FixOptions {
        rules: FixRule::all_rules(),
        ..FixOptions::default()
    };

    let _r1 = apply_fixes(&mut sub, &opts);
    let after_pass1 = sub.clone();
    let r2 = apply_fixes(&mut sub, &opts);
    let after_pass2 = sub.clone();
    let r3 = apply_fixes(&mut sub, &opts);

    assert_eq!(after_pass2, sub, "FixCommonErrors failed to converge");
    assert_eq!(
        r3.total_changes(),
        0,
        "Pass 3 must make 0 changes (pass2={}, pass3={:?})",
        r2.total_changes(),
        r3.changes
    );
    // Ensure cue 0 didn't bounce back into cue 1
    assert!(after_pass1.cues[0].end <= Timestamp::from_millis(29_238));
}

#[test]
fn regression_fix_short_gaps_respects_max_duration_no_oscillation() {
    // Cue 0 exceeds max_duration (7000ms) -> trimmed to 8000ms, leaving 80ms gap (< 100ms) to cue 1.
    // FixShortGaps must NOT stretch cue 0 back to 8040ms (7040ms > max_duration).
    let mut sub = Subtitle::new();
    sub.push_cue(
        Timestamp::from_millis(1_000),
        Timestamp::from_millis(8_060),
        "Long cue near max duration.",
    );
    sub.push_cue(
        Timestamp::from_millis(8_080),
        Timestamp::from_millis(10_000),
        "Following cue.",
    );

    let opts = FixOptions {
        rules: vec![FixRule::FixLongDisplayTimes, FixRule::FixShortGaps],
        min_duration_ms: 1_000,
        max_duration_ms: 7_000,
        min_gap_ms: 40,
        ..FixOptions::default()
    };

    let _ = apply_fixes(&mut sub, &opts);
    let snap = sub.clone();
    let r2 = apply_fixes(&mut sub, &opts);
    assert_eq!(sub, snap);
    assert_eq!(r2.total_changes(), 0);
}

#[test]
fn regression_persian_multi_space_before_punctuation_and_zwnj_is_single_pass_idempotent() {
    // Discovered by shard s12_persian_rtl (70 cases): multiple ASCII spaces before Persian
    // punctuation (e.g. "   ؟", "   ؛", "   ،") left one residual space after Pass 1 that was
    // only removed on Pass 2; similarly "می   خواهم" needed multi-space collapse before ZWNJ rules.
    let opts = PersianOrthographyOptions::standard();
    let samples = [
        "ماه می است   ؟<u>\u{200c}\u{200c} دنیا    III III",
        "</i>   ;رفته است",
        "Dr. .    ,بی تو",
        "می   خواهم کتاب   ها را بخوانم   !",
        "سلام (   دنیا   )   ،   خوبی   ؟",
    ];

    for sample in samples {
        let p1 = normalize_persian_text(sample, &opts);
        let p2 = normalize_persian_text(&p1, &opts);
        assert_eq!(
            p1, p2,
            "normalize_persian_text not idempotent in 1 pass for {sample:?}:\n  p1={p1:?}\n  p2={p2:?}"
        );
    }

    assert_eq!(
        normalize_persian_text("می   خواهم کتاب   ها را بخوانم   !", &opts),
        "می\u{200c}خواهم کتاب\u{200c}ها را بخوانم!"
    );
}
