<div align="center">

# `SE-Core`

**A high-precision, zero-dependency subtitle processing engine written in pure Rust (Edition 2024).**

Inspired by years of battle-tested lessons from [Subtitle Edit (`libse`)](https://github.com/SubtitleEdit/subtitleedit) — redesigned from the ground up for exact integer timing, memory safety, native Persian/RTL & CJK support, multi-UI integration, and zero external dependencies.

[English](README.md) · [فارسی](README.fa.md) · [Bugfix & Security Log](docs/BUGFIXES.md) · [20-Shard Simulator](simulator/README.md) · [UI Integration Guide](docs/UI_INTEGRATION.md) · [Releases (16 Targets)](https://github.com/ImNickFery/SE-Core/releases)

[![CI](https://github.com/ImNickFery/SE-Core/actions/workflows/ci.yml/badge.svg)](https://github.com/ImNickFery/SE-Core/actions/workflows/ci.yml)
[![Simulator](https://github.com/ImNickFery/SE-Core/actions/workflows/simulator.yml/badge.svg)](https://github.com/ImNickFery/SE-Core/actions/workflows/simulator.yml)
[![Release](https://img.shields.io/github/v/release/ImNickFery/SE-Core?label=Release)](https://github.com/ImNickFery/SE-Core/releases)
![Rust](https://img.shields.io/badge/Rust-1.101.0-orange?logo=rust)
![Edition](https://img.shields.io/badge/Edition-2024-blue)
![Dependencies](https://img.shields.io/badge/Dependencies-0-brightgreen)
![Core Unsafe](https://img.shields.io/badge/core%20unsafe-forbidden-success)
![Tests](https://img.shields.io/badge/Tests-156%20passing-brightgreen)
![Sim Cases](https://img.shields.io/badge/Adversarial%20Sim-848k%2B%20cases%20(20%2F20%20pass)-brightgreen)
![License](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-lightgrey)

</div>

---

## Why `SE-Core`?

| Capability | Subtitle Edit (`libse`) | `SE-Core` |
|---|---|---|
| **Timing precision** | `double` milliseconds (floating-point drift on repeated FPS conversions) | Exact signed `i64` **microseconds** (1,000× finer, **zero drift**) |
| **Frame rates** | Floating-point / nominal | Exact rational `num / den` + **SMPTE Drop-Frame** (`29.97 DF`, `59.94 DF`) |
| **Rich text & tags** | Regex transforms over raw HTML/ASS strings | Structured **`RichText` / `Span` / `TextStyle` AST** with strict tag validation |
| **RTL / Persian / BiDi** | Retrofitted string helpers | Native **Windows-1256**, `ي/ك → ی/ک`, ZWNJ, Persian punctuation & digits, `Strip` / `RLE-PDF` / `Isolate` / `RLM` |
| **East Asian (CJK)** | External codepage / OS runtime | **5 built-in bi-directional CJK tables** (`Shift_JIS`, `EUC-JP`, `GBK`, `Big5`, `EUC-KR`), `O(log N)` |
| **Format detection** | Sequential conditional checks | **Confidence-scored registry (0–100)** + structured `ParseWarning` diagnostics |
| **Container demuxing** | MKV / MP4 / TS (.NET libraries) | **Pure-Rust, zero-FFmpeg** demuxers for **MKV/WebM (EBML)**, **MP4/MOV (`tx3g`, `elst`, DASH)**, **MPEG-TS (188) / M2TS (192)** + **DVB Teletext (ETS 300 706)** + **MPEG-PS / DVD VOB** + **Chapters** |
| **Closed Captions** | CEA-608 / CEA-708 | **CEA-608 SCC** (Pop-On, Roll-Up, Paint-On) + **CEA-708 DTVCC** decoder |
| **Bitmap Subtitles** | PGS / VobSub / DVBSub | Dedicated `subbitmap` crate: **PGS `.sup`** (load+save), **VobSub `.idx`/`.sub`** (load+save), **DVBSub ETS 300 743** (2/4/8-bpp), **BDN XML + PNG export** |
| **Fix Common Errors** | 42 fixer classes | **42 canonical-priority, idempotent rules** with **dry-run diff preview** & `FixChange` audit log |
| **Sync & Drift** | Shift & 2-point adjust | Shift, rational FPS conversion, **multi-point least-squares**, **`PiecewiseSync`** (w/ commercial-break duration guard), **language-agnostic `sync_via_other_subtitle`** (FPS drift + mid-movie cut detection), shot-change snapping & gap bridging |
| **UI Integration** | .NET / WinForms / Avalonia | Built-in **JSON-RPC 2.0 `SessionHost`** (`subtool serve`), **C ABI `subffi`** (`subcore.h`), and **TypeScript client** — ready for Flutter, Tauri, Solid/React, Qt, C#, Python, and WASM |
| **Undo / Redo** | UI-coupled | Built-in core **`HistoryStack`** |
| **Runtime & Safety** | .NET Runtime + many packages | **`#![forbid(unsafe_code)]`** in core/bitmap/CLI and **0 external crates** |

---

## Workspace Architecture

```mermaid
flowchart LR
    CLI["crates/subtool<br/>(CLI & JSON-RPC 2.0 server)"] --> Core["crates/subcore<br/>(text, broadcast, containers, QC, sync, fix, bridge)"]
    FFI["crates/subffi<br/>(C ABI cdylib/staticlib + subcore.h)"] --> Core
    BMP["crates/subbitmap<br/>(PGS, VobSub, DVBSub, BDN PNG)"] --> Core
    SIM["simulator<br/>(se-sim: 20-shard adversarial bug hunter)"] --> Core
    SIM --> BMP
    SIM --> FFI
    TS["bindings/typescript<br/>(typed JSON-RPC client)"] -.-> CLI
    TS -.-> FFI
```

| Component | Purpose |
|---|---|
| [`crates/subcore`](crates/subcore) | Core engine (`#![forbid(unsafe_code)]`): exact timing, AST, 21 encodings (incl. 5 CJK), 30 subtitle codecs, CEA-708, MKV/MP4(elst+DASH)/TS/MPEG-PS(VOB)/Teletext demuxers, Chapters, 42 `FixCommonErrors` rules, QC profiles, ASSA engine, Persian ZWNJ/orthography, `OcrFixEngine`, linear-time PikeVM regex & `MultipleReplace`, `CueSelection`, `Batch Convert`, sync, undo/redo, and JSON-RPC 2.0 `SessionHost`. |
| [`crates/subbitmap`](crates/subbitmap) | Binary bitmap subtitle codecs (`#![forbid(unsafe_code)]`, 8K UHD DoS-hardened): Blu-ray PGS (`.sup` + PTS grid frame-rate detector), DVD VobSub (`.idx`/`.sub`/`decode_vob_stream`), DVB Subtitles (ETS 300 743), BDN XML + zero-dependency PNG exporter, BT.709 YCbCr ↔ RGBA, trimming, and OCR binarization. |
| [`crates/subffi`](crates/subffi) | Stable **C ABI** (`cdylib` + `staticlib`) with [`include/subcore.h`](crates/subffi/include/subcore.h) for C/C++/Qt, C#, Swift, Go, Dart/Flutter, and Python (`ctypes`/`cffi`). |
| [`crates/subtool`](crates/subtool) | Headless CLI (`#![forbid(unsafe_code)]`) inspired by `seconv`, plus `subtool serve` (newline-delimited JSON-RPC 2.0 over `stdin`/`stdout`). |
| [`simulator`](simulator) | Zero-dependency **20-shard adversarial stress & bug-hunt simulator (`se-sim`)** saturating 20 concurrent GitHub Actions workers (`848,953` EXTREME cases, `0` bugs). See [`simulator/README.md`](simulator/README.md). |
| [`bindings/typescript`](bindings/typescript/subcore-client.ts) | Zero-dependency typed TypeScript client (`SubcoreClient`) for Tauri, Electron, SolidJS/React, and WASM. |

---

## Prebuilt Releases (16 Targets)

Download ready-to-use binaries (`subtool`, `libsubffi` shared/static, `subcore.h`, TypeScript client, and `SHA256SUMS.txt`) from [**GitHub Releases**](https://github.com/ImNickFery/SE-Core/releases). Archives follow the standard naming convention `se-core-<tag>-<target-triple>.tar.gz` (or `.zip` on Windows):

- **Linux (5):** `x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl` (static), `aarch64-unknown-linux-gnu`, `armv7-unknown-linux-gnueabihf`, `riscv64gc-unknown-linux-gnu`
- **Windows (3):** `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`, `i686-pc-windows-msvc`
- **macOS (2):** `aarch64-apple-darwin` (Apple Silicon), `x86_64-apple-darwin` (Intel)
- **Android NDK API 21 (4):** `aarch64-linux-android` (`arm64-v8a`), `armv7-linux-androideabi` (`armeabi-v7a`), `x86_64-linux-android`, `i686-linux-android`
- **WebAssembly (2):** `wasm32-wasip1` (`subtool.wasm`), `wasm32-unknown-unknown` (`subffi.wasm`)

---

## Supported Subtitle Formats (30 Codecs)

All codecs implement `SubtitleFormat` in `subcore::formats` with load, save, and confidence-based auto-detection.

| Category | Format | ID | Extensions | Mode |
|---|---|---|---|---|
| **Modern & Web** | SubRip | `srt` | `.srt` | time-based |
| | WebVTT (`NOTE`, `STYLE`, `REGION`, `<v>`, HLS `X-TIMESTAMP-MAP`, opt-in cue merging) | `vtt` | `.vtt`, `.webvtt` | time-based |
| | Advanced SubStation Alpha | `ass` | `.ass` | time-based |
| | SubStation Alpha | `ssa` | `.ssa` | time-based |
| | YouTube SBV | `sbv` | `.sbv` | time-based |
| | YouTube SRV3 / YTT | `srv3` | `.srv3`, `.ytt` | time-based |
| | YouTube Transcript Markdown | `youtube-markdown` | `.md` | time-based |
| | Wistia JSON | `wistia-json` | `.wistia.json` | time-based |
| | Whisper / AWS Transcribe JSON | `whisper` | `.whisper` | time-based |
| | TTML / DFXP | `ttml` | `.ttml`, `.dfxp`, `.xml` | time-based |
| | EBU-TT-D / IMSC 1.1 (auto RTL) | `ebu-tt-d` | `.ebuttd` | time-based |
| | Apple iTunes Timed Text (SMPTE + top/bottom regions) | `itt` | `.itt` | frame-based |
| **Broadcast & Cinema** | EBU STL (Tech 3264, `GSI` + `TTI` + extension chaining) | `ebu-stl` | `.stl` | binary |
| | DaVinci Resolve Marker EDL | `davinci-edl` | `.edl` | frame-based |
| | Scenarist Closed Caption (CEA-608: Pop-On, Roll-Up, Paint-On) | `scc` | `.scc` | time-based |
| | Screen Electronics PAC | `pac` | `.pac` | binary |
| | Cavena 890 (128-byte header + records) | `cavena890` | `.890` | binary |
| | D-Cinema SMPTE / Interop XML | `dcinema` | `.dcxml` | time-based |
| | Blu-ray BDN XML | `bdn-xml` | `.bdn` | frame-based |
| | Apple DVD Studio Pro (text `.stl`, no collision with EBU STL) | `dvd-studio-pro` | `.dsp.stl` | frame-based |
| **Legacy & Utility** | SAMI | `sami` | `.smi`, `.sami` | time-based |
| | MicroDVD | `microdvd` | `.sub` | frame-based |
| | SubViewer 2.0 | `subviewer` | `.sub` | time-based |
| | MPL2 | `mpl2` | `.txt` | time-based |
| | TMPlayer | `tmplayer` | `.txt` | time-based |
| | LRC Lyrics (with `[offset:]`) | `lrc` | `.lrc` | time-based |
| | F4 / f4transkript (`#HH:MM:SS-d#`) | `f4` | `.f4` | time-based |
| | CSV Subtitle Table (RFC 4180) | `csv` | `.csv` | time-based |
| | SubCore JSON (lossless µs + metadata) | `json` | `.subjson`, `.json` | time-based |
| | Plain Text | `plaintext` | `.txt` | time-based |

**Additional decoders & demuxers**
- **CEA-708 DTVCC** (`subcore::cea708`): service-block extraction, windows (`DF0..7`, `CW`, `DSW`, `HDW`, `TGW`, `DLW`, `CLW`, `RST`), `SPA` italic/underline, `CR`, `G0`/`G1` (`0x7F` → `♪`).
- **Containers (zero FFmpeg)** (`subcore::containers`): Matroska/WebM (`S_TEXT/UTF8`, `S_TEXT/ASS/SSA` + `CodecPrivate`, `S_TEXT/WEBVTT`), MP4/MOV (`tx3g`/`wvtt`/`stpp`, `elst` edit lists, QuickTime language guard, track names & **fragmented DASH `moof`/`trun`**), MPEG-2 TS (188) & BDAV M2TS (192) (`PAT → PMT`, PES reassembly, 33-bit 90 kHz PTS wrap unfolding & **DVB Teletext ETS 300 706 / EN 300 472** Level 1 & 2.5 decoding), **MPEG-PS / DVD VOB** (`0xBD` Private Stream 1 subpicture `0x20..=0x3F` resyncing, multi-pack SPU reassembly & `subbitmap::vobsub::decode_vob_stream`), and Chapters (`OGM`, `Matroska XML`, `YouTube`).
- **Bitmap codecs** (`subbitmap`): Blu-ray PGS (`.sup`) load/save + **90 kHz PTS grid frame-rate detector**, DVD VobSub (`.idx`/`.sub`) load/save, DVB Subtitles (ETS 300 743, 2/4/8-bpp RLE + safe PES clamping), and BDN XML + zero-dependency PNG export.

---

## Character Encodings (21 Encodings, Zero Dependencies)

- **Unicode:** UTF-8, UTF-8 BOM, UTF-16 LE / BE (with **and without** BOM detection), UTF-32 LE / BE
- **Single-byte Legacy:** Windows-1256 (Persian / Arabic, `ی → 0xED` compatible), Windows-1252, Windows-1250, Windows-1251, Windows-1253, Windows-1254, Windows-1255 (Hebrew), KOI8-R, ISO-8859-2, ISO-8859-1
- **East Asian CJK (official bi-directional sorted tables, `O(log N)`):** `Shift_JIS` / CP932, `EUC-JP`, `GBK` / CP936 (GB2312 superset), `Big5` / CP950, `EUC-KR` / CP949

---

## `FixCommonErrors` (42 Rules) & Broadcast QC

Every rule in `subcore::fix::FixRule` has a canonical execution priority (single-pass idempotent) and supports `dry_run: true` returning a structured `Vec<FixChange>` audit log:
- **Quotes & Punctuation:** `FixMisreadQuotes`, `AddMissingQuotes`, `FixDoubleApostrophes`, `FixEllipses`, `FixUnneededPeriods`, `FixMissingPeriodsAtEndOfLine`, `FixSpacesAroundPunctuation`, `FixUnneededSpaces`, `FixMissingOpenBracket`, `FixUnnecessaryLeadingDots`, `FixSpanishInvertedMarks`, `FixContinuationStyle`
- **Dialogue & Lines:** `FixDialogsOnOneLine`, `FixDialogueHyphens`, `FixHyphensAddDash`, `FixHyphensRemoveDashSingleLine`, `FixDoubleDash`, `FixDoubleGreaterThan`, `Fix3PlusLines`, `FixLongLines` (tag-safe English/Persian `AutoBreakLine`), `FixShortLines`, `RemoveEmptyLinesAndCues`
- **Casing & OCR:** `FixOcrCommonErrors`, `FixCasing`, `FixAloneLowercaseI`, `FixUppercaseIInsideWords`, `FixStartWithUppercaseLetterAfterParagraph`, `FixStartWithUppercaseLetterAfterPeriodInsideParagraph`, `FixStartWithUppercaseLetterAfterColon`, `RemoveSpaceBetweenNumbers`
- **Tags, SDH, RTL & Timing:** `FixUnbalancedTags`, `RemoveHearingImpaired`, `FixMusicNotation`, `FixPersianText`, `FixRtlBiDi`, `FixShortDisplayTimes`, `FixLongDisplayTimes`, `FixOverlappingTimecodes`, `FixShortGaps`, `MergeSameTimeCodes`, `TrimLines`, `FixDuplicateSpaces`

**Built-in QC profiles (`subcore::qc`):** `netflix-en`, `netflix-fa` (ignores Arabic/Persian diacritics), `netflix-cjk` (double-width CJK), `bbc`, `ebu`.

**Additional Core Modules (`libse`-inspired):**
- **Multi-strategy Text Length (`subcore::text_length`):** `All`, `NoSpace`, `NoSpaceOrPunctuation`, `Cjk` (double-width matching `CalcCjkTest`), `CjkNoSpace`, `IgnoreArabicDiacritics`, `IncludeCompositionCharacters`
- **Language Auto-Detection (`subcore::language`):** 22-language statistical/script detector, filename language extraction (`Movie.fa.forced.srt`), and ISO-639-1 ↔ ISO-639-2 lookup
- **Formatting, Actors & Diff (`subcore::formatting`):** granular `RemoveFormattingFlags` (preserves `{\pos}` unless `All`), `convert_colors_to_dialog`, `convert_actors` (`[Joe]` / `(Joe)` / `JOHN:` / `cue.actor`), and `diff_subtitles`
- **Rich Converters (`subcore::converter`):** `webvtt_to_assa` (`STYLE ::cue(...)` CSS rules + `<c.class>` + positioning → ASS)
- **Advanced ASS / SSA Engine (`subcore::assa`):** paren-aware override tag AST (`\t(...)` / `\clip(...)`), inline `{comment}` stripping & length counting, per-run `font_scale_runs` width analyzer, full resolution resampler (scaling `\fs`, `\blur`, `\pos`, `\move`, `\org`, `\clip`/`\iclip`, `\p1..` vector drawings, styles, margins & libass 0.17+ `LayoutResX`/`LayoutResY`), karaoke engine (`\k`, `\kf`, `\ko`, `\K`), Style Manager (`upsert`/`duplicate`/`rename`/`delete`/`apply_background_box`), selection-scoped `\fad`/`\an`/`\c`, and clean `ASS → SRT/HTML` conversion
- **Persian ZWNJ & Orthography Engine (`subcore::persian`):** tag/URL/Latin-identifier-safe (`MP4`/`1080p`/`H264`) normalizer covering Presentation Forms A/B (`U+FB50..=U+FEFF`), `ي/ى/ك/ھ/ە/ة/ۀ`, configurable Ezafe (`خانهٔ`/`خانه‌ی`) & digit modes, context-guarded ZWNJ prefixes (`می `/`نمی ` preserving `ماه می است` & `جام می`), allowlisted joined-verb splitting (`میخواهم`/`میشه` while protecting `میدان`/`میگو`/`میمون`), suffixes (`ها`/`تر`/`ترین`/`رفته‌ام` while preserving `رفته است`), curated compounds (`بی‌شک` vs `بی تو`), punctuation spacing, optional guillemets `«...»`, and strict idempotency
- **OCR Fix Engine & Spell Dictionary (`subcore::ocr_fix`):** full 7-section Subtitle Edit `<OCRFixReplaceList>` XML loader/serializer, tag-safe replacement, dictionary-validated `PartialWords` (`corne`→`come`/`tirne`→`time` while protecting `morning`/`burn`/`turn`), contextual `I`/`l`/`1`/`0` disambiguation (`TlME`→`TIME` vs `WElCOME`→`WELCOME`, `heIIo`→`hello`, protecting Roman numerals & codes), built-in English/Persian core lexicons, unknown-word scanner, and OCR-weighted Damerau-Levenshtein spelling suggestions
- **DVB Teletext (`subcore::teletext`) & Batch Convert (`subcore::batch`):** full ETS 300 706 / EN 300 472 Teletext decoder & encoder (Hamming 8/4 & 24/18 w/ single-bit error correction, independent Latin G0 national subsets, G2 symbols `♪`, X/26 diacritics, X/28/0 32-entry Level 2.5 12-bit RGB color maps, top alignment `{\an8}` & `.dvbttx` headers), plus recursive multi-stage **Batch Convert** pipeline with tree mirroring, QC auditing, overwrite guard, dry-run, and per-file error resilience
- **Selection Scope, Bookmarks & Comments (`subcore::selection`):** composable `CueSelection` (indices, range, time window, bookmarked, comments, style, actor, invert, union/intersection) with atomic scoped bulk delete/duplicate/merge/shift/duration-adjust/fix/casing/multiple-replace/extract and `F2`/`Shift+F2` bookmark navigation
- **Linear-Time Regex & Multiple Replace (`subcore::regex`, `subcore::multiple_replace`):** zero-dependency, ReDoS-proof `O(N · M)` PikeVM NFA supporting Unicode properties (`\p{Arabic}`, `\p{L}`), named groups, variable-length lookahead/lookbehind (`(?=...)`/`(?<=...)`), Perl case-conversion escapes (`\u \l \U \L \E`) with ASS `{\u1}` protection, Subtitle Edit XML rule import/export, dry-run diffs, and built-in Persian/Common presets
- **Media Hashing & Audio/Scene Analysis (`subcore::hash`, `subcore::media`):** streaming OpenSubtitles 64-bit `MovieHasher`, `MurmurHash3`, pure-Rust WAV (`8/16/24/32-bit` PCM & float) waveform peak generator, adaptive energy **VAD speech region detection** & cue-to-speech snapping, and `.shotchanges` / FFmpeg `showinfo`/`scdet` parser
- **Dictionaries, Casing & Dialogue (`subcore::dictionaries`):** `NameList` (Subtitle Edit XML import/export + multi-word matching), `AbbreviationList`, `NoBreakAfterList`, tag-safe `change_casing` (5 modes), and 4 `DialogueStyle` dash/space normalizers
- **Roll-Up, Short-Line Merge & Plain-Text Import (`subcore::merge`):** live roll-up caption re-chunker (`merge_roll_up_captions`), duplicate/incremental merger, Unicode-aware `merge_short_lines`, and CPS-timed `import_plain_text`
- **Translation & Dual-Subtitle Pipeline (`subcore::translate`):** tag-safe `protect_tags`/`restore_tags` placeholders & API batching, `merge_dual_subtitles` (Top+Bottom / Stacked / Interleaved), side-by-side `pair_subtitles`, `split_subtitle`, and `append_subtitles`
- **Editing Tools (`subcore::tools`):** `sort_cues` (9 sort keys), `fix_duration_limits`, `unbreak_lines`, granular `remove_text_for_hi`, `split_long_lines`, `move_word_up`/`down`, `resample_ass_resolution`, `beautify_timecodes`

---

## Quick Start (`subtool` CLI & UI Server)

```sh
# List all 30 codecs
subtool formats

# Inspect detected format, confidence, encoding, script, and cue stats
subtool info movie.srt

# Convert between text, XML, JSON, and binary broadcast formats
subtool convert movie.sub movie.srt --fps 23.976
subtool convert en.srt out.stl --fps 25

# Clean common errors (dry-run preview or apply)
subtool fix raw.srt clean.srt --dry-run
subtool fix raw.fa.srt clean.fa.srt --rules persian,rtl-bidi --bidi rle --persian-digits

# Broadcast QC
subtool qc clean.fa.srt --profile netflix-fa

# Sync: shift, rational FPS conversion, multi-point / piecewise, or reference auto-sync
subtool sync movie.srt synced.srt \
  --point 00:01:00,000=00:01:02,500 \
  --point 01:00:00,000=01:00:05,200
subtool sync-ref drifted.srt reference.srt aligned.srt

# Smart Persian ZWNJ/orthography, OCR fix & ASSA tools
subtool persian-fix raw.fa.srt clean.fa.srt --preset standard --digits persian
subtool ocr-fix ocr.srt clean.srt --lang en
subtool assa-resample sub.ass sub.1080p.ass --width 1920 --height 1080 --layout-width 1920 --layout-height 1080
subtool assa-karaoke sub.1080p.ass sub.kar.ass --kind kf

# Recursive multi-stage Batch Convert
subtool batch-convert ./subs_in --to vtt --out-dir ./subs_out --persian standard --ocr auto --qc netflix-fa

# Merge bilingual subtitles & tag-safe search/replace / multiple-replace
subtool merge-bilingual en.srt fa.srt dual.srt --color "#FFFF00"
subtool replace movie.srt out.srt "old" "new" --whole-word
subtool multi-replace raw.fa.srt clean.fa.srt --preset persian

# Native container subtitle listing & extraction (no FFmpeg)
subtool tracks movie.mkv
subtool extract movie.mkv out.srt --track 2

# Start persistent JSON-RPC 2.0 server over stdin/stdout (for any UI)
subtool serve
```

See [`docs/UI_INTEGRATION.md`](docs/UI_INTEGRATION.md) for complete Tauri, Electron, Python (`ctypes`), and C/C++ integration examples.

---

## Adversarial Verification & Bugfix Hardening

`SE-Core` ships with a dedicated zero-dependency 20-shard adversarial simulator ([`simulator/`](simulator/README.md)) that runs in parallel across **20 concurrent GitHub Actions workers** ([`.github/workflows/simulator.yml`](.github/workflows/simulator.yml)) — testing structure-aware binary fuzzing, ReDoS latency budgets, strict single-/multi-pass idempotency, dry-run differential equality, stateful `HistoryStack` Undo/Redo model checking, C ABI chaos, and 50,000-cue movie endurance.

```sh
# List all 20 adversarial shards
cargo run --release -p se-sim -- list

# Run a shard locally with a deterministic seed
cargo run --release -p se-sim -- --suite s17_bitmap_codecs --seed 0x5EC0DE20270101 --iterations 8000

# Trigger all 20 concurrent workers in GitHub Actions (standard / heavy / extreme)
gh workflow run simulator.yml -f intensity=extreme -f seed=0x5EC0DE20270101
```

In **`v0.1.3`**, this 20-worker bug hunt executed **848,953 adversarial cases**, uncovered and fixed **13 genuine bugs** (including a 212-byte **4.29 GB PGS/DVB bitmap DoS bomb**, `apply_fixes_selected` cue numbering corruption, ASS `\p1` vector drawing corruption in OCR fix, Persian URL-after-digits corruption, and multi-pass `FixCommonErrors` oscillations), and verified **20/20 shards green with 0 bugs**.

Read the complete root-cause breakdown of every fixed bug across `v0.1.1`–`v0.1.3` in [**`docs/BUGFIXES.md`**](docs/BUGFIXES.md) ([نسخه فارسی](docs/BUGFIXES.fa.md)).

---

## Build, Lint & Test

```sh
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo test --workspace --doc
cargo build --release --workspace
```

**Verified CI & Simulator (Ubuntu 26.04 + Rust 1.101.0):**
- Strict Clippy (`-D warnings`): **0 errors, 0 warnings** across all 5 workspace crates
- Automated Tests: **156 passing** (`140` in `subcore` + `15` in `subbitmap` + `1` in `subffi`) + doc tests
- 20-Worker `EXTREME` Simulator: **848,953 cases**, **20/20 PASS**, **0 bugs**, **0 panics** (`1m52s` wall-clock)
- End-to-end `subtool` release CLI & `subtool serve` smoke tests

> **Windows note:** Running `cargo test` or linking native `.exe`/`.dll` binaries for `x86_64-pc-windows-msvc` requires the **Desktop development with C++** workload (for `link.exe`). `cargo clippy` and `cargo check` work without a linker.

---

## License

Dual-licensed under either **MIT** or **Apache-2.0**, at your option (see `Cargo.toml`).
