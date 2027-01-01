//! Shard 01: Timestamp & FrameRate arithmetic extremes, SMPTE Drop-Frame & parser fuzzing.

use crate::prng::{Rng, truncate_utf8};
use crate::report::{BugKind, SimContext};
use subcore::{FrameRate, Timestamp};

pub fn run(ctx: &mut SimContext) {
    let fps_list = [
        FrameRate::FPS_23_976,
        FrameRate::FPS_24,
        FrameRate::FPS_25,
        FrameRate::FPS_29_97_NDF,
        FrameRate::FPS_29_97_DF,
        FrameRate::FPS_30,
        FrameRate::FPS_50,
        FrameRate::FPS_59_94_DF,
        FrameRate::FPS_60,
    ];

    // 1. Extreme boundary values (i64::MIN, i64::MAX, negative, zero, huge hours)
    let extremes = [
        i64::MIN,
        i64::MIN + 1,
        -1_000_000_000_000,
        -1,
        0,
        1,
        999_999,
        86_400_000_000,
        360_000_000_000_000,
        i64::MAX - 1,
        i64::MAX,
    ];
    for (idx, &us) in extremes.iter().enumerate() {
        ctx.run_case(
            "timestamp_extremes",
            idx as u64,
            || format!("us={us}"),
            |oracle| {
                let t = Timestamp::from_micros(us);
                let _ = t.to_hms_ms();
                let _ = t.format_srt();
                let _ = t.format_vtt();
                let _ = t.format_ass();
                let _ = t.format_subviewer();
                let _ = t.format_lrc();
                let _ = t.format_tmplayer();
                let _ = t.saturating_add(Timestamp::from_millis(1000));
                let _ = t.saturating_sub(Timestamp::from_millis(1000));
                let _ = t.clamp_non_negative();
                for &fps in &fps_list {
                    let _ = t.to_frame(fps);
                    let _ = t.format_smpte(fps);
                }
                let _ = t.scale_ratio(24000, 1001);
                let _ = t.scale_ratio(1, 0); // must return Err, never panic
                oracle.check(
                    t.clamp_non_negative().as_micros() >= 0,
                    BugKind::InvariantViolation,
                    || format!("clamp_non_negative returned negative for us={us}"),
                );
            },
        );
    }

    // 2. Randomized round-trip & parser fuzzing
    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 1, iter);

        // 2a. Random timestamp formatting + parsing round-trip (non-negative within 99h)
        let ms = rng.gen_range_i64(0, 99 * 3_600_000);
        let t = Timestamp::from_millis(ms);
        let fps = *rng.pick(&fps_list);
        ctx.run_case(
            "timestamp_format_roundtrip",
            iter,
            || format!("ms={ms} fps={}", fps.as_f64()),
            |oracle| {
                let srt = t.format_srt();
                let p_srt = Timestamp::parse_any(&srt);
                oracle.check(
                    p_srt.as_ref().ok() == Some(&t),
                    BugKind::InvariantViolation,
                    || format!("SRT roundtrip mismatch: {srt} -> {p_srt:?} != {t:?}"),
                );

                let vtt = t.format_vtt();
                let p_vtt = Timestamp::parse_any(&vtt);
                oracle.check(
                    p_vtt.as_ref().ok() == Some(&t),
                    BugKind::InvariantViolation,
                    || format!("VTT roundtrip mismatch: {vtt} -> {p_vtt:?} != {t:?}"),
                );

                let smpte = t.format_smpte(fps);
                let p_smpte = Timestamp::parse_smpte(&smpte, fps);
                oracle.check(
                    p_smpte.is_ok(),
                    BugKind::InvariantViolation,
                    || format!("SMPTE parse failed for formatted '{smpte}' @ {}", fps.as_f64()),
                );
                if let Ok(rt) = p_smpte {
                    let frame_us = (1_000_000.0_f64 / fps.as_f64()).ceil() as i64 + 2_000;
                    let diff = (rt.as_micros() - t.as_micros()).abs();
                    oracle.check(
                        diff <= frame_us,
                        BugKind::InvariantViolation,
                        || format!("SMPTE drift {diff}us > {frame_us}us for '{smpte}'"),
                    );
                }

                // Frame -> Timestamp -> Frame exact round-trip for reasonable frame numbers
                let frame = rng.gen_range_i64(0, 500_000);
                let tf = Timestamp::from_frame(frame, fps);
                let back = tf.to_frame(fps);
                oracle.check(
                    back == frame,
                    BugKind::InvariantViolation,
                    || format!("from_frame/to_frame drift: {frame} -> {tf:?} -> {back} @ {}", fps.as_f64()),
                );
            },
        );

        // 2b. Adversarial garbage into parse_any, parse_permissive_srt, parse_smpte, FrameRate::parse
        let trash = if rng.gen_bool(1, 2) {
            rng.adversarial_text(6)
        } else {
            let b = rng.random_bytes(48);
            String::from_utf8_lossy(&b).into_owned()
        };
        ctx.run_case(
            "time_parse_fuzz",
            iter,
            || format!("input={:?}", truncate_utf8(&trash, 80)),
            |_oracle| {
                let _ = Timestamp::parse_any(&trash);
                let _ = Timestamp::parse_permissive_srt(&trash);
                let _ = Timestamp::parse_smpte(&trash, fps);
                let _ = FrameRate::parse(&trash);
                let _ = FrameRate::from_f64(f64::NAN);
                let _ = FrameRate::from_f64(f64::INFINITY);
                let _ = FrameRate::from_f64(-24.0);
                let _ = FrameRate::new(0, 0, false);
            },
        );
    }
}
