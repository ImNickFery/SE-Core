//! Shard 14: Pure-Rust container binary fuzzing for **MKV/WebM (EBML)**, **MP4/MOV (`tx3g`/
//! `wvtt`/`elst`/fragmented DASH `moof`/`trun`)**, and **Chapters** (OGM/Matroska XML/YouTube).
//! Hunts truncated VINTs, zero-size box infinite loops, u32/u64 overflows, and OOM traps!

use crate::prng::{Rng, format_reproducer_bytes, truncate_utf8};
use crate::report::{BugKind, SimContext};
use std::time::Instant;
use subcore::containers::chapters::{
    chapters_to_subtitle, format_ogm_chapters, format_youtube_chapters, parse_chapters,
};
use subcore::containers::{detect_container, extract_subtitle_track, list_subtitle_tracks, mkv, mp4};

fn minimal_mkv_seed() -> Vec<u8> {
    // Minimal EBML header + Segment + Tracks + Cluster seed for deep mutation
    vec![
        0x1A, 0x45, 0xDF, 0xA3, 0x84, 0x42, 0x86, 0x81, 0x01, // EBML header
        0x18, 0x53, 0x80, 0x67, 0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, // Segment (unknown size)
        0x16, 0x54, 0xAE, 0x6B, 0x90, // Tracks
        0xAE, 0x8E, // TrackEntry
        0xD7, 0x81, 0x01, // TrackNumber = 1
        0x83, 0x81, 0x11, // TrackType = subtitle (0x11)
        0x86, 0x8B, b'S', b'_', b'T', b'E', b'X', b'T', b'/', b'U', b'T', b'F', b'8',
        0x1F, 0x43, 0xB6, 0x75, 0x90, // Cluster
        0xE7, 0x82, 0x03, 0xE8, // Timecode = 1000
        0xA3, 0x8A, 0x81, 0x00, 0x00, 0x00, b'H', b'e', b'l', b'l', b'o', b'!',
    ]
}

fn minimal_mp4_seed() -> Vec<u8> {
    // Minimal ISO BMFF ftyp + moov/trak/mdia/minf/stbl + mdat + moof seed for deep mutation
    let mut b = Vec::new();
    // ftyp box (20 bytes)
    b.extend_from_slice(&20u32.to_be_bytes());
    b.extend_from_slice(b"ftypisom\x00\x00\x02\x00isom");
    // moov box
    let mut moov = Vec::new();
    // mvhd (32 bytes)
    moov.extend_from_slice(&32u32.to_be_bytes());
    moov.extend_from_slice(b"mvhd\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x03\xE8\x00\x00\x27\x10");
    // trak -> tkhd + mdia (minimal)
    let mut trak = Vec::new();
    trak.extend_from_slice(&24u32.to_be_bytes());
    trak.extend_from_slice(b"tkhd\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01");
    let mut stsd = Vec::new();
    stsd.extend_from_slice(&24u32.to_be_bytes());
    stsd.extend_from_slice(b"stsd\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x08tx3g");
    trak.extend_from_slice(&(8 + stsd.len() as u32).to_be_bytes());
    trak.extend_from_slice(b"stbl");
    trak.extend_from_slice(&stsd);
    moov.extend_from_slice(&(8 + trak.len() as u32).to_be_bytes());
    moov.extend_from_slice(b"trak");
    moov.extend_from_slice(&trak);
    b.extend_from_slice(&(8 + moov.len() as u32).to_be_bytes());
    b.extend_from_slice(b"moov");
    b.extend_from_slice(&moov);
    // mdat
    b.extend_from_slice(&16u32.to_be_bytes());
    b.extend_from_slice(b"mdat\x00\x05Hello\x00");
    b
}

pub fn run(ctx: &mut SimContext) {
    let mkv_seed = minimal_mkv_seed();
    let mp4_seed = minimal_mp4_seed();

    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 14, iter);

        // 1. Mutated MKV/EBML torture (must terminate fast with no panic/infinite loop/OOM)
        let mkv_buf = if rng.gen_bool(4, 5) {
            rng.mutate_bytes(&mkv_seed, 4096)
        } else {
            rng.random_bytes(1024)
        };
        ctx.run_case(
            "mkv_ebml_fuzz",
            iter,
            || format_reproducer_bytes(&mkv_buf),
            |oracle| {
                let t0 = Instant::now();
                let _ = mkv::is_mkv(&mkv_buf);
                let _ = detect_container(&mkv_buf);
                if let Ok(tracks) = mkv::list_tracks(&mkv_buf) {
                    for t in tracks.iter().take(4) {
                        let _ = mkv::extract_track(&mkv_buf, t.track_number);
                    }
                }
                let _ = mkv::extract_track(&mkv_buf, 1);
                let _ = list_subtitle_tracks(&mkv_buf);
                let _ = extract_subtitle_track(&mkv_buf, 1);
                let ms = t0.elapsed().as_millis();
                oracle.check(
                    ms < 150,
                    BugKind::PerformanceBudgetExceeded,
                    || format!("MKV parser slow/hung: {ms}ms on len={}", mkv_buf.len()),
                );
            },
        );

        // 2. Mutated MP4/MOV/DASH torture (including 0-size boxes, size=1 64-bit extended boxes, giant counts)
        let mp4_buf = if rng.gen_bool(4, 5) {
            rng.mutate_bytes(&mp4_seed, 4096)
        } else {
            rng.random_bytes(1024)
        };
        ctx.run_case(
            "mp4_bmff_dash_fuzz",
            iter,
            || format_reproducer_bytes(&mp4_buf),
            |oracle| {
                let t0 = Instant::now();
                let _ = mp4::is_mp4(&mp4_buf);
                if let Ok(tracks) = mp4::list_tracks(&mp4_buf) {
                    for t in tracks.iter().take(4) {
                        let _ = mp4::extract_track(&mp4_buf, t.track_number);
                    }
                }
                let _ = mp4::extract_track(&mp4_buf, 1);
                let ms = t0.elapsed().as_millis();
                oracle.check(
                    ms < 150,
                    BugKind::PerformanceBudgetExceeded,
                    || format!("MP4 parser slow/hung: {ms}ms on len={}", mp4_buf.len()),
                );
            },
        );

        // 3. Chapters parser fuzz
        if iter % 4 == 0 {
            let txt = rng.adversarial_text(18);
            ctx.run_case(
                "chapters_fuzz",
                iter,
                || format!("txt={:?}", truncate_utf8(&txt, 80)),
                |_oracle| {
                    let ch = parse_chapters(&txt);
                    let _ = format_ogm_chapters(&ch);
                    let _ = format_youtube_chapters(&ch);
                    let _ = chapters_to_subtitle(&ch);
                },
            );
        }
    }
}
