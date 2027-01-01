//! Shard 17: `subbitmap` binary codec torture — Blu-ray PGS (`.sup`, RLE, PTS FPS),
//! DVD VobSub (`.idx`/`.sub`/SPU/`decode_vob_stream`), DVB Subtitles (ETS 300 743 2/4/8-bpp),
//! BDN PNG export, and YCbCr <-> RGBA conversion. Strictly guards against OOM/integer overflow!

use crate::prng::{Rng, format_reproducer_bytes, truncate_utf8};
use crate::report::{BugKind, SimContext};
use std::time::Instant;
use subbitmap::bdn::export_pgs_to_bdn;
use subbitmap::bitmap::{IndexedBitmap, RgbaColor, rgba_to_ycbcr_bt709, ycbcr_bt709_to_rgba};
use subbitmap::dvbsub::{decode_dvbsub_segments, parse_dvbsub_pes};
use subbitmap::pgs::{
    SupCue, decode_pgs_rle, detect_pgs_frame_rate, encode_pgs, encode_pgs_rle, parse_pgs,
    parse_pgs_with_info,
};
use subbitmap::vobsub::{
    VobSubIndex, decode_vob_stream, decode_vobsub_spu, encode_vobsub_spu, parse_idx_hex_color,
};
use subcore::{FrameRate, Timestamp};

pub fn run(ctx: &mut SimContext) {
    // Build valid seed payloads for deep mutation
    let seed_bmp = IndexedBitmap {
        width: 8,
        height: 4,
        palette: vec![RgbaColor::TRANSPARENT, RgbaColor::WHITE, RgbaColor::BLACK, RgbaColor::new(255, 255, 0, 255)],
        pixels: [0, 1, 1, 2, 2, 3, 1, 0].repeat(4),
    };
    let seed_cue = SupCue {
        start: Timestamp::from_millis(1_000),
        end: Timestamp::from_millis(3_000),
        x: 100,
        y: 800,
        video_width: 1920,
        video_height: 1080,
        is_forced: false,
        bitmap: seed_bmp.clone(),
    };
    let pgs_seed = encode_pgs(&[seed_cue], 1920, 1080);
    let spu_seed = encode_vobsub_spu(&seed_bmp);
    let pal16 = vec![RgbaColor::WHITE; 16];

    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 17, iter);

        // 1. PGS `.sup` binary mutation & RLE fuzzing (watch out for huge width*height OOM!)
        let pgs_buf = if rng.gen_bool(4, 5) {
            rng.mutate_bytes(&pgs_seed, 4096)
        } else {
            rng.random_bytes(512)
        };
        ctx.run_case(
            "pgs_sup_and_rle_fuzz",
            iter,
            || format_reproducer_bytes(&pgs_buf),
            |oracle| {
                let t0 = Instant::now();
                let _ = parse_pgs(&pgs_buf);
                let _ = parse_pgs_with_info(&pgs_buf);
                let w = rng.gen_range_usize(32) as u16;
                let h = rng.gen_range_usize(32) as u16;
                let _ = decode_pgs_rle(&pgs_buf, w, h);
                // Realistic non-whole-second 24.000 fps cue spacing (~1.958s apart over >20s
                // so 24.0 vs 23.976 diverge by >1800 ticks and 24.0 is unambiguous).
                let ticks_24: Vec<i64> = (0..12)
                    .map(|k| k * 3750 * 47 + rng.gen_range_i64(-10, 10))
                    .collect();
                let fps = detect_pgs_frame_rate(&ticks_24, 0x20);
                oracle.check(
                    (fps - 24.0).abs() < 0.01,
                    BugKind::InvariantViolation,
                    || format!("detect_pgs_frame_rate failed on clean 24fps stream: got {fps}"),
                );
                // Arbitrary random PTS timestamps must never panic or return NaN/negative
                let rand_ticks: Vec<i64> = (0..10)
                    .map(|_| rng.gen_range_i64(0, 90_000 * 3600))
                    .collect();
                let rand_fps = detect_pgs_frame_rate(&rand_ticks, rng.next_u8());
                oracle.check(
                    rand_fps.is_finite() && (0.0..=120.0).contains(&rand_fps),
                    BugKind::InvariantViolation,
                    || format!("detect_pgs_frame_rate returned invalid random fps={rand_fps}"),
                );
                let ms = t0.elapsed().as_millis();
                oracle.check(
                    ms < 150,
                    BugKind::PerformanceBudgetExceeded,
                    || format!("PGS fuzz took {ms}ms"),
                );
            },
        );

        // 2. VobSub SPU & raw VOB & `.idx` fuzzing
        let spu_buf = if rng.gen_bool(4, 5) {
            rng.mutate_bytes(&spu_seed, 4096)
        } else {
            rng.random_bytes(512)
        };
        let idx_fuzz = rng.adversarial_text(10);
        ctx.run_case(
            "vobsub_spu_and_idx_fuzz",
            iter,
            || format!("{} idx={:?}", format_reproducer_bytes(&spu_buf), truncate_utf8(&idx_fuzz, 40)),
            |_oracle| {
                let _ = decode_vobsub_spu(&spu_buf, &pal16, Timestamp::ZERO);
                let _ = decode_vob_stream(&spu_buf, None, &pal16);
                let _ = VobSubIndex::parse(&idx_fuzz);
                let _ = parse_idx_hex_color(&idx_fuzz);
            },
        );

        // 3. DVBSub ETS 300 743 PES & segments fuzzing
        let dvb_buf = rng.random_bytes(512);
        ctx.run_case(
            "dvbsub_ets300743_fuzz",
            iter,
            || format_reproducer_bytes(&dvb_buf),
            |oracle| {
                let t0 = Instant::now();
                let _ = parse_dvbsub_pes(&dvb_buf, 0, dvb_buf.len());
                let _ = decode_dvbsub_segments(&dvb_buf);
                let ms = t0.elapsed().as_millis();
                oracle.check(
                    ms < 150,
                    BugKind::PerformanceBudgetExceeded,
                    || format!("DVBSub fuzz took {ms}ms"),
                );
            },
        );

        // 4. Clean RLE + PGS + BDN PNG + YCbCr round-trip property checks
        if iter % 10 == 0 {
            let w = 2 + rng.gen_range_usize(16) as u16;
            let h = 2 + rng.gen_range_usize(12) as u16;
            let pixels: Vec<u8> = (0..(w as usize * h as usize))
                .map(|_| rng.gen_range_usize(4) as u8)
                .collect();
            ctx.run_case(
                "bitmap_rle_pgs_bdn_roundtrip",
                iter,
                || format!("w={w} h={h}"),
                |oracle| {
                    let rle = encode_pgs_rle(&pixels, w, h);
                    let dec = decode_pgs_rle(&rle, w, h);
                    oracle.check(
                        dec == pixels,
                        BugKind::InvariantViolation,
                        || format!("PGS RLE roundtrip mismatch on {w}x{h}"),
                    );
                    let bmp = IndexedBitmap {
                        width: w,
                        height: h,
                        palette: seed_bmp.palette.clone(),
                        pixels: pixels.clone(),
                    };
                    let rgba = bmp.to_rgba();
                    let png = rgba.to_png_bytes();
                    oracle.check(
                        png.starts_with(b"\x89PNG\r\n\x1a\n"),
                        BugKind::InvariantViolation,
                        || "invalid PNG magic header".into(),
                    );
                    let _ = rgba.binarize_for_ocr(128);
                    let _ = rgba.trim_transparent_bounds(1);
                    let cue = SupCue {
                        start: Timestamp::from_millis(500),
                        end: Timestamp::from_millis(2500),
                        x: 10,
                        y: 20,
                        video_width: 1920,
                        video_height: 1080,
                        is_forced: false,
                        bitmap: bmp,
                    };
                    let _ = export_pgs_to_bdn(&[cue], FrameRate::FPS_25, "eng");
                    let c = RgbaColor::new(rng.next_u8(), rng.next_u8(), rng.next_u8(), rng.next_u8());
                    let (y, cb, cr, a) = rgba_to_ycbcr_bt709(c);
                    let _ = ycbcr_bt709_to_rgba(y, cb, cr, a);
                },
            );
        }
    }
}
