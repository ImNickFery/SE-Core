//! Shard 04: Binary & broadcast/legacy codec fuzzing (EBU STL, PAC, Cavena 890, SCC CEA-608,
//! D-Cinema, BDN XML, DVD Studio Pro, DaVinci EDL, SAMI, MicroDVD, SubViewer, MPL2, TMPlayer,
//! F4, Wistia JSON, Whisper JSON, YouTube Markdown).

use crate::prng::{Rng, format_reproducer_bytes};
use crate::report::SimContext;
use subcore::formats::{FormatRegistry, ParseOptions, SaveOptions};
use subcore::FrameRate;

const BROADCAST_AND_LEGACY: &[&str] = &[
    "ebu-stl",
    "pac",
    "cavena890",
    "scc",
    "dcinema",
    "bdn-xml",
    "dvd-studio-pro",
    "davinci-edl",
    "sami",
    "microdvd",
    "subviewer",
    "mpl2",
    "tmplayer",
    "f4",
    "wistia-json",
    "whisper",
    "youtube-markdown",
];

pub fn run(ctx: &mut SimContext) {
    let reg = FormatRegistry::with_builtins();

    let mut base_sub = subcore::Subtitle::new();
    base_sub.push_cue(
        subcore::Timestamp::from_millis(1_000),
        subcore::Timestamp::from_millis(3_500),
        "Broadcast cue one",
    );
    base_sub.push_cue(
        subcore::Timestamp::from_millis(4_500),
        subcore::Timestamp::from_millis(7_500),
        "Second line\nWith break",
    );
    let save_25 = SaveOptions {
        frame_rate: Some(FrameRate::FPS_25),
        ..SaveOptions::default()
    };
    let seeds: Vec<(&str, Vec<u8>)> = BROADCAST_AND_LEGACY
        .iter()
        .filter_map(|&id| reg.save_bytes(&base_sub, id, &save_25).ok().map(|b| (id, b)))
        .collect();

    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 4, iter);

        // 1. Structure-aware mutation of binary/broadcast formats (catches OOB, bad GSI/TTI, PAC/890/SCC overflows)
        let (codec_id, seed_bytes) = rng.pick(&seeds);
        let mutated = if rng.gen_bool(4, 5) {
            rng.mutate_bytes(seed_bytes, 8192)
        } else {
            rng.random_bytes(2048)
        };
        ctx.run_case(
            "broadcast_codec_mutated_parse",
            iter,
            || format!("codec={codec_id} {}", format_reproducer_bytes(&mutated)),
            |_oracle| {
                let _ = reg.parse_bytes(&mutated, &ParseOptions::default());
                let explicit = ParseOptions {
                    format: Some((*codec_id).to_string()),
                    frame_rate: Some(FrameRate::FPS_25),
                    ..ParseOptions::default()
                };
                if let Ok(rep) = reg.parse_bytes(&mutated, &explicit) {
                    let _ = reg.save_bytes(&rep.subtitle, codec_id, &save_25);
                }
            },
        );

        // 2. Adversarial Subtitle -> Save -> Parse across all broadcast & legacy formats
        if iter % 4 == 0 {
            let sub = rng.adversarial_subtitle(8);
            let target = *rng.pick(BROADCAST_AND_LEGACY);
            ctx.run_case(
                "broadcast_codec_save_and_reparse",
                iter,
                || format!("target={target} cues={}", sub.cues.len()),
                |_oracle| {
                    if let Ok(bytes) = reg.save_bytes(&sub, target, &save_25) {
                        let _ = reg.parse_bytes(
                            &bytes,
                            &ParseOptions {
                                format: Some(target.into()),
                                frame_rate: Some(FrameRate::FPS_25),
                                ..ParseOptions::default()
                            },
                        );
                    }
                },
            );
        }
    }
}
