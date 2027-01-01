# `se-sim` — SE-Core 20-Shard Adversarial Stress & Bug-Hunt Simulator

Zero-dependency, deterministic adversarial simulation suite designed to saturate all **20 concurrent GitHub Actions workers** (`max-parallel: 20`) and torture-test every subsystem of `subcore`, `subbitmap`, and `subffi`.

## Capabilities
- **Deterministic PRNG (`Xoshiro256**` + `SplitMix64`)** — Every single extracted bug carries an exact `(suite, seed, iteration)` reproducer CLI command.
- **Panic Hook + `catch_unwind` Isolation** — Captures exact `file:line:col` + panic message and continues hunting for additional bugs in the same shard.
- **Oracles Beyond Crash-Fuzzing:**
  - **Strict Idempotency Oracles** (`FixCommonErrors` 42 rules, Persian ZWNJ/orthography, RTL BiDi, HTML balancing, ASS comment/karaoke stripping).
  - **Dry-Run vs Live Differential Oracles** (`FixCommonErrors`, `MultipleReplaceSet`, `PersianOrthography`, `OcrFixEngine`, `sync_via_other_subtitle`).
  - **Stateful Model Checking** (40-step randomized `CueSelection` + `HistoryStack` Undo/Redo exact snapshot equality + 40-step JSON-RPC 2.0 multi-document chaos).
  - **ReDoS & Performance Budgets** (10 classic catastrophic-backtracking bombs `< 150ms`, 50,000-cue mega movie pipeline `< 30s`, MP4/MKV loop/OOM guards).
  - **Structure-Aware Binary Mutation** (bit-flips, u16/u32 length-field corruption, truncation, splice, chunk duplication, zero-fills across MKV, MP4, MPEG-TS, MPEG-PS/VOB, Teletext, PGS, VobSub, DVBSub, EBU STL, PAC, Cavena 890, SCC, CEA-708).

## 20 Parallel Shards
| Shard | Target Subsystems |
| :--- | :--- |
| `s01_time_fps` | `Timestamp`, `FrameRate` (`i64::MIN/MAX`), SMPTE DF/NDF, `parse_any` fuzz |
| `s02_encodings` | All 21 encodings, 5 CJK tables, Win-1256, BOM-less UTF-16/32 fuzz & round-trip |
| `s03_formats_text` | SRT, WebVTT, ASS/SSA, TTML, EBU-TT-D, Apple iTT, SBV, SRV3, JSON, CSV, LRC |
| `s04_formats_broadcast` | EBU STL, PAC, Cavena 890, SCC CEA-608, DCinema, BDN, EDL, SAMI, MicroDVD, MPL2, F4 |
| `s05_richtext_autobreak` | RichText AST chaos, `fix_unbalanced_html_tags`, `auto_break_line`, Diff, Actors, Casing |
| `s06_fix_idempotency` | All 42 `FixCommonErrors` rules: dry-run differential + 2-pass idempotency |
| `s07_regex_redos` | Linear-time PikeVM ReDoS gauntlet, lookahead/lookbehind, Unicode props, pattern fuzz |
| `s08_multiple_replace` | `MultipleReplaceSet` SE XML fuzz, Perl case escapes + ASS `{\u1}` guard, differential |
| `s09_selection_history` | Stateful Chaos Monkey: `CueSelection` + exact `HistoryStack` Undo/Redo model check |
| `s10_sync_autosync` | `PiecewiseSync` + Monte Carlo 3-stage `sync_via_other_subtitle` (FPS drift + cuts) |
| `s11_assa_engine` | ASS tag AST, Resampler, `LayoutResX/Y`, `font_scale_runs`, Karaoke, Style Manager |
| `s12_persian_rtl` | Persian ZWNJ/orthography & 4 BiDi modes: strict idempotency + false-positive oracle |
| `s13_ocr_dictionary` | 7-section `OcrFixEngine` XML fuzz, `MUST_NOT_CORRUPT` guard, Damerau suggestions |
| `s14_containers_mkv_mp4` | Structure-aware binary mutation fuzz of MKV/EBML, MP4/MOV/elst/DASH & Chapters |
| `s15_containers_ts_vob` | Binary mutation fuzz of MPEG-TS/M2TS, MPEG-PS/DVD VOB & CEA-708 DTVCC |
| `s16_teletext` | ETS 300 706 Teletext: Hamming 24/18 1/2-bit errors, Level 2.5 CLUT/G2/diacritics, PES fuzz |
| `s17_bitmap_codecs` | `subbitmap`: PGS `.sup`/RLE/FPS, VobSub SPU/VOB/idx, DVBSub 2/4/8-bpp, BDN PNG |
| `s18_media_merge_trans` | WAV/VAD/shot-changes fuzz, roll-up/short-line merge, tag protection, QC, MovieHasher |
| `s19_bridge_ffi_chaos` | JSON-RPC 2.0 `SessionHost` + `subffi` C ABI poison payloads & stateful RPC chaos |
| `s20_scale_batch_perf` | 50,000-cue movie endurance + 60-file recursive Batch Convert w/ corruption & overwrite guard |

## Usage
```bash
# List all 20 shards
cargo run --release -p se-sim -- list

# Run a single shard locally with a deterministic seed
cargo run --release -p se-sim -- --suite s12_persian_rtl --seed 0x5EC0DE20270101 --iterations 8000 --report-json report.json

# Run all 20 shards sequentially
cargo run --release -p se-sim -- --suite all --seed 0x5EC0DE20270101 --iterations 2000

# Trigger all 20 workers in parallel on GitHub Actions
gh workflow run simulator.yml -f intensity=heavy -f seed=0x5EC0DE20270101
```
