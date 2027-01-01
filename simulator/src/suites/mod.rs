//! Registry of all **20 independent adversarial simulation shards** (1 per GitHub Actions worker).

use crate::report::SimContext;

mod s01_time_fps;
mod s02_encodings;
mod s03_formats_text;
mod s04_formats_broadcast;
mod s05_richtext_autobreak;
mod s06_fix_idempotency;
mod s07_regex_redos;
mod s08_multiple_replace;
mod s09_selection_history;
mod s10_sync_autosync;
mod s11_assa_engine;
mod s12_persian_rtl;
mod s13_ocr_dictionary;
mod s14_containers_mkv_mp4;
mod s15_containers_ts_vob;
mod s16_teletext;
mod s17_bitmap_codecs;
mod s18_media_merge_trans;
mod s19_bridge_ffi_chaos;
mod s20_scale_batch_perf;

pub struct SuiteSpec {
    pub index: u64,
    pub id: &'static str,
    pub description: &'static str,
    pub run: fn(&mut SimContext),
}

pub fn all_suites() -> &'static [SuiteSpec] {
    &[
        SuiteSpec {
            index: 1,
            id: "s01_time_fps",
            description: "Timestamp & FrameRate extreme arithmetic, SMPTE DF/NDF, parse_any fuzz",
            run: s01_time_fps::run,
        },
        SuiteSpec {
            index: 2,
            id: "s02_encodings",
            description: "All 21 encodings, 5 CJK tables, Win-1256, BOM-less UTF-16/32 fuzz & round-trip",
            run: s02_encodings::run,
        },
        SuiteSpec {
            index: 3,
            id: "s03_formats_text",
            description: "Fuzz & cross-format round-trip matrix across modern text codecs (SRT/VTT/ASS/TTML/iTT/JSON)",
            run: s03_formats_text::run,
        },
        SuiteSpec {
            index: 4,
            id: "s04_formats_broadcast",
            description: "Fuzz & binary mutation across EBU STL, PAC, Cavena 890, SCC CEA-608, EDL, BDN, legacy codecs",
            run: s04_formats_broadcast::run,
        },
        SuiteSpec {
            index: 5,
            id: "s05_richtext_autobreak",
            description: "RichText AST malformed tag chaos, AutoBreakLine, formatting & actor converter invariants",
            run: s05_richtext_autobreak::run,
        },
        SuiteSpec {
            index: 6,
            id: "s06_fix_idempotency",
            description: "All 42 FixCommonErrors rules: dry-run differential, strict idempotency & chaos subsets",
            run: s06_fix_idempotency::run,
        },
        SuiteSpec {
            index: 7,
            id: "s07_regex_redos",
            description: "PikeVM Regex ReDoS bomb gauntlet, lookbehind/lookahead, Unicode properties & pattern fuzz",
            run: s07_regex_redos::run,
        },
        SuiteSpec {
            index: 8,
            id: "s08_multiple_replace",
            description: "MultipleReplaceSet SE XML fuzz, Perl case escapes + ASS guard, dry-run == apply",
            run: s08_multiple_replace::run,
        },
        SuiteSpec {
            index: 9,
            id: "s09_selection_history",
            description: "Stateful Chaos Monkey: CueSelection bulk ops + exact HistoryStack Undo/Redo model check",
            run: s09_selection_history::run,
        },
        SuiteSpec {
            index: 10,
            id: "s10_sync_autosync",
            description: "PiecewiseSync & 3-stage sync_via_other_subtitle Monte Carlo (FPS drift + mid-movie cuts)",
            run: s10_sync_autosync::run,
        },
        SuiteSpec {
            index: 11,
            id: "s11_assa_engine",
            description: "ASS override AST chaos, Resampler, LayoutResX/Y, FontScaleRuns, Karaoke & Style Manager",
            run: s11_assa_engine::run,
        },
        SuiteSpec {
            index: 12,
            id: "s12_persian_rtl",
            description: "Persian ZWNJ/orthography & RTL BiDi torture: strict idempotency & false-positive invariants",
            run: s12_persian_rtl::run,
        },
        SuiteSpec {
            index: 13,
            id: "s13_ocr_dictionary",
            description: "OcrFixEngine 7-section XML fuzz, dictionary-guided PartialWords, I/l/1/0 & Damerau suggestions",
            run: s13_ocr_dictionary::run,
        },
        SuiteSpec {
            index: 14,
            id: "s14_containers_mkv_mp4",
            description: "Binary mutation & structure-aware fuzzing of MKV/EBML, MP4/elst/DASH & Chapters",
            run: s14_containers_mkv_mp4::run,
        },
        SuiteSpec {
            index: 15,
            id: "s15_containers_ts_vob",
            description: "Binary mutation fuzzing of MPEG-TS/M2TS, MPEG-PS/DVD VOB & CEA-708 DTVCC",
            run: s15_containers_ts_vob::run,
        },
        SuiteSpec {
            index: 16,
            id: "s16_teletext",
            description: "ETS 300 706 Teletext: Hamming error injection, Level 2.5 CLUT/G2/diacritics & PES fuzz",
            run: s16_teletext::run,
        },
        SuiteSpec {
            index: 17,
            id: "s17_bitmap_codecs",
            description: "subbitmap binary torture: PGS SUP/RLE/FPS, VobSub SPU/VOB, DVBSub 2/4/8-bpp & BDN PNG",
            run: s17_bitmap_codecs::run,
        },
        SuiteSpec {
            index: 18,
            id: "s18_media_merge_trans",
            description: "WAV/VAD/shot-changes fuzz, roll-up/short-line merge, tag-protected translation, QC & MovieHasher",
            run: s18_media_merge_trans::run,
        },
        SuiteSpec {
            index: 19,
            id: "s19_bridge_ffi_chaos",
            description: "JSON-RPC 2.0 SessionHost & subffi C ABI chaos across malformed UTF-8/JSON & 70+ stateful RPCs",
            run: s19_bridge_ffi_chaos::run,
        },
        SuiteSpec {
            index: 20,
            id: "s20_scale_batch_perf",
            description: "50,000-cue movie endurance, recursive 60-file Batch Convert w/ corruption & latency budgets",
            run: s20_scale_batch_perf::run,
        },
    ]
}
