//! Shard 15: Pure-Rust broadcast container fuzzing — **MPEG-TS (188) / M2TS (192)**,
//! **MPEG-PS / DVD VOB (`0xBA`/`0xBD`)**, and **CEA-708 DTVCC** service-block decoder!

use crate::prng::{Rng, format_reproducer_bytes};
use crate::report::{BugKind, SimContext};
use std::time::Instant;
use subcore::cea708::{Cea708Packet, decode_cea708, decode_cea708_dtvcc, extract_service_blocks};
use subcore::containers::{detect_container, list_subtitle_tracks, mpeg_ps, ts};
use subcore::Timestamp;

fn minimal_ts_seed() -> Vec<u8> {
    let mut b = vec![0xFFu8; 188 * 5];
    for k in 0..5 {
        b[k * 188] = 0x47;
    }
    // PAT on PID 0
    b[1] = 0x40;
    b[2] = 0x00;
    b[3] = 0x10;
    b[4] = 0x00;
    b[5..21].copy_from_slice(&[
        0x00, 0xB0, 0x0D, 0x00, 0x01, 0xC1, 0x00, 0x00, 0x00, 0x01, 0xE1, 0x00, 0, 0, 0, 0,
    ]);
    // PMT on PID 0x0100 with DVB Teletext 0x56 on PID 0x0200
    let p2 = 188;
    b[p2 + 1] = 0x41;
    b[p2 + 2] = 0x00;
    b[p2 + 3] = 0x10;
    b[p2 + 4] = 0x00;
    let pmt = [
        0x02, 0xB0, 0x19, 0x00, 0x01, 0xC1, 0x00, 0x00, 0xE1, 0xFF, 0xF0, 0x00, 0x06, 0xE2, 0x00,
        0xF0, 0x07, 0x56, 0x05, b'e', b'n', b'g', 0x10, 0x88, 0, 0, 0, 0,
    ];
    b[p2 + 5..p2 + 5 + pmt.len()].copy_from_slice(&pmt);
    // PES on PID 0x0200
    let p3 = 188 * 2;
    b[p3 + 1] = 0x42;
    b[p3 + 2] = 0x00;
    b[p3 + 3] = 0x10;
    b[p3 + 4..p3 + 19].copy_from_slice(&[
        0x00, 0x00, 0x01, 0xBD, 0x00, 0x20, 0x80, 0x80, 0x05, 0x21, 0x00, 0x01, 0x00, 0x01, 0x10,
    ]);
    b
}

fn minimal_vob_seed() -> Vec<u8> {
    let mut pack = vec![0xFFu8; 256];
    pack[0..14].copy_from_slice(&[
        0x00, 0x00, 0x01, 0xBA, 0x44, 0x00, 0x04, 0x00, 0x04, 0x01, 0x01, 0x89, 0xC3, 0xF8,
    ]);
    pack[14..38].copy_from_slice(&[
        0x00, 0x00, 0x01, 0xBD, 0x00, 0x12, 0x81, 0x80, 0x05, 0x21, 0x00, 0x01, 0x00, 0x01, 0x20,
        0x00, 0x09, 0x00, 0x04, 0x00, 0x00, 0x00, 0x04, 0xFF,
    ]);
    pack
}

pub fn run(ctx: &mut SimContext) {
    let ts_seed = minimal_ts_seed();
    let vob_seed = minimal_vob_seed();

    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 15, iter);

        // 1. MPEG-TS / M2TS binary mutation torture
        let ts_buf = if rng.gen_bool(4, 5) {
            rng.mutate_bytes(&ts_seed, 8192)
        } else {
            rng.random_bytes(2048)
        };
        ctx.run_case(
            "mpeg_ts_m2ts_fuzz",
            iter,
            || format_reproducer_bytes(&ts_buf),
            |oracle| {
                let t0 = Instant::now();
                let _ = ts::detect_ts_stride(&ts_buf);
                let _ = detect_container(&ts_buf);
                let _ = list_subtitle_tracks(&ts_buf);
                let _ = ts::extract_pes_packets(&ts_buf, 0x0200);
                let _ = ts::extract_teletext_pages(&ts_buf, Some(0x0200));
                let ms = t0.elapsed().as_millis();
                oracle.check(
                    ms < 150,
                    BugKind::PerformanceBudgetExceeded,
                    || format!("TS demux slow/hung: {ms}ms"),
                );
            },
        );

        // 2. MPEG-PS / DVD VOB binary mutation torture
        let vob_buf = if rng.gen_bool(4, 5) {
            rng.mutate_bytes(&vob_seed, 8192)
        } else {
            rng.random_bytes(2048)
        };
        ctx.run_case(
            "mpeg_ps_vob_fuzz",
            iter,
            || format_reproducer_bytes(&vob_buf),
            |oracle| {
                let t0 = Instant::now();
                let _ = mpeg_ps::is_mpeg_ps(&vob_buf);
                let _ = mpeg_ps::list_tracks(&vob_buf);
                let _ = mpeg_ps::extract_raw_packs(&vob_buf);
                let mut merged = mpeg_ps::extract_merged_packs(&vob_buf);
                for packs in merged.values_mut() {
                    mpeg_ps::fix_pack_times(packs, true);
                    for p in packs.iter() {
                        oracle.check(
                            p.end >= p.start,
                            BugKind::InvariantViolation,
                            || format!("VobMergedPack inverted after fix_pack_times: {:?}..{:?}", p.start, p.end),
                        );
                    }
                }
                let ms = t0.elapsed().as_millis();
                oracle.check(
                    ms < 150,
                    BugKind::PerformanceBudgetExceeded,
                    || format!("MPEG-PS demux slow/hung: {ms}ms"),
                );
            },
        );

        // 3. CEA-708 DTVCC binary packet torture
        let n_pkts = 1 + rng.gen_range_usize(6);
        let pkts: Vec<Cea708Packet> = (0..n_pkts)
            .map(|k| Cea708Packet {
                pts: Timestamp::from_millis((k as i64) * 1_000),
                data: rng.random_bytes(96),
            })
            .collect();
        ctx.run_case(
            "cea708_dtvcc_fuzz",
            iter,
            || format!("pkts={n_pkts} first={}", format_reproducer_bytes(&pkts[0].data)),
            |_oracle| {
                for p in &pkts {
                    let _ = extract_service_blocks(&p.data, 1);
                }
                let _ = decode_cea708(&pkts);
                let _ = decode_cea708_dtvcc(&pkts, 2);
            },
        );
    }
}
