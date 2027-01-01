//! Shard 16: ETS 300 706 / EN 300 472 DVB Teletext torture — random Hamming 24/18 error
//! injection, Level 1 & Level 2.5 round-trips, G2/diacritics, and corrupted PES fuzzing!

use crate::prng::{Rng, format_reproducer_bytes};
use crate::report::{BugKind, SimContext};
use subcore::teletext::*;
use subcore::{Subtitle, Timestamp};

pub fn run(ctx: &mut SimContext) {
    // 1. Random Hamming 24/18 + single-bit error correction + double-bit rejection
    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 16, iter);

        let val18 = rng.next_u32() & 0x3_FFFF;
        let bit1 = rng.gen_range_usize(24);
        let mut bit2 = rng.gen_range_usize(24);
        if bit2 == bit1 {
            bit2 = (bit1 + 1) % 24;
        }
        ctx.run_case(
            "hamming_24_18_error_injection",
            iter,
            || format!("val=0x{val18:05x} bit1={bit1} bit2={bit2}"),
            |oracle| {
                let enc = hamming_24_18_encode(val18);
                oracle.check(
                    hamming_24_18_decode(enc) == Some(val18),
                    BugKind::InvariantViolation,
                    || format!("clean decode failed for 0x{val18:05x}"),
                );
                oracle.check(
                    hamming_24_18_decode(enc ^ (1u32 << bit1)) == Some(val18),
                    BugKind::InvariantViolation,
                    || format!("1-bit correction failed on bit {bit1} for 0x{val18:05x}"),
                );
                // Any 2-bit error MUST be detected (overall parity remains odd while syndrome != 0)
                let dbl = enc ^ (1u32 << bit1) ^ (1u32 << bit2);
                oracle.check(
                    hamming_24_18_decode(dbl).is_none(),
                    BugKind::InvariantViolation,
                    || format!("2-bit error NOT rejected (bits {bit1},{bit2}) for 0x{val18:05x}"),
                );
            },
        );

        // 2. Random Teletext Level 1 + 2.5 + G2 + diacritics encode -> decode round-trip
        if iter % 4 == 0 {
            let page = rng.gen_range_i64(100, 899) as u16;
            let mut sub = Subtitle::new();
            let colors = ["#00ff00", "#ffff00", "#00ffff", "#ff8822", "#8833ee", "#770000"];
            let phrases = ["Hello world!", "♪ Music note", "Café naïve äöü", "Line one\nLine two"];
            let n = 1 + rng.gen_range_usize(5);
            for k in 0..n {
                let start = Timestamp::from_millis((k as i64) * 4_000 + 1_000);
                let end = Timestamp::from_millis((k as i64) * 4_000 + 3_000);
                let phrase = *rng.pick(&phrases);
                let text = if rng.gen_bool(1, 2) && !phrase.contains('\n') {
                    format!("<font color=\"{}\">{phrase}</font>", rng.pick(&colors))
                } else {
                    phrase.to_string()
                };
                sub.push_cue(start, end, text);
            }

            ctx.run_case(
                "teletext_encode_decode_roundtrip",
                iter,
                || format!("page={page} cues={}", sub.cues.len()),
                |oracle| {
                    let pes = encode_teletext_pes_stream(&sub, page);
                    let decoded = decode_teletext_pes_stream(&pes);
                    let got = decoded.get(&page);
                    oracle.check(
                        got.is_some_and(|s| s.cues.len() == sub.cues.len()),
                        BugKind::InvariantViolation,
                        || {
                            format!(
                                "Teletext cue count mismatch on page {page}: got {:?} expected {}",
                                got.map(|s| s.cues.len()),
                                sub.cues.len()
                            )
                        },
                    );
                    if let Some(ds) = got {
                        for (a, b) in sub.cues.iter().zip(ds.cues.iter()) {
                            oracle.check(
                                a.text == b.text && a.start == b.start && a.end == b.end,
                                BugKind::InvariantViolation,
                                || format!("Teletext mismatch: expected {:?} got {:?}", a.text, b.text),
                            );
                        }
                    }

                    // Also mutate the encoded PES payloads and verify decoder never panics!
                    let mut dec = TeletextDecoder::new();
                    for pkt in &pes {
                        let mut_pay = rng.mutate_bytes(&pkt.payload, 1024);
                        dec.feed_pes(pkt.pts, &mut_pay);
                    }
                    let _ = dec.finish();
                },
            );
        }

        // 3. Raw arbitrary garbage into TeletextDecoder::feed_pes & feed_packet
        let junk = rng.random_bytes(320);
        ctx.run_case(
            "teletext_pes_garbage_fuzz",
            iter,
            || format_reproducer_bytes(&junk),
            |_oracle| {
                let mut dec = TeletextDecoder::new();
                dec.feed_pes(Timestamp::from_millis(1_000), &junk);
                if junk.len() >= 42 {
                    let mut p42 = [0u8; 42];
                    p42.copy_from_slice(&junk[..42]);
                    dec.feed_packet(Timestamp::from_millis(2_000), &p42);
                }
                let _ = dec.finish();
            },
        );
    }
}
