<div align="center">

# `subs-editor-core`

**A high-precision, zero-dependency subtitle processing engine written in pure Rust (Edition 2024).**

Inspired by years of battle-tested lessons from [Subtitle Edit (`libse`)](https://github.com/SubtitleEdit/subtitleedit) — redesigned from the ground up for exact integer timing, memory safety, native RTL/Persian & CJK support, and zero external dependencies.

[English](README.md) · [فارسی](README.fa.md)

![Rust](https://img.shields.io/badge/Rust-1.101.0-orange?logo=rust)
![Edition](https://img.shields.io/badge/Edition-2024-blue)
![Dependencies](https://img.shields.io/badge/Dependencies-0-brightgreen)
![Unsafe](https://img.shields.io/badge/unsafe-forbidden-success)
![Tests](https://img.shields.io/badge/Tests-65%20passing-brightgreen)
![License](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-lightgrey)

</div>

---

## Why `subs-editor-core`?

| Capability | Subtitle Edit (`libse`) | `subs-editor-core` |
|---|---|---|
| **Timing precision** | `double` milliseconds (floating-point drift on repeated FPS conversions) | Exact signed `i64` **microseconds** (1,000× finer, **zero drift**) |
| **Frame rates** | Floating-point / nominal | Exact rational `num / den` + **SMPTE Drop-Frame** (`29.97 DF`, `59.94 DF`) |
| **Rich text & tags** | Regex transforms over raw HTML/ASS strings | Structured **`RichText` / `Span` / `TextStyle` AST** with strict tag validation |
| **RTL / Persian / BiDi** | Retrofitted string helpers | Native **Windows-1256**, `ي/ك → ی/ک`, ZWNJ, Persian punctuation & digits, `Strip` / `RLE-PDF` / `Isolate` / `RLM` |
| **East Asian (CJK)** | External codepage / OS runtime | **5 built-in bi-directional CJK tables** (`Shift_JIS`, `EUC-JP`, `GBK`, `Big5`, `EUC-KR`), `O(log N)` |
| **Format detection** | Sequential conditional checks | **Confidence-scored registry (0–100)** + structured `ParseWarning` diagnostics |
| **Container demuxing** | MKV / MP4 / TS (.NET libraries) | **Pure-Rust, zero-FFmpeg** demuxers for **MKV/WebM (EBML)**, **MP4/MOV (`tx3g`)**, **MPEG-TS (188) / M2TS (192)** + **Chapters** |
| **Closed Captions** | CEA-608 / CEA-708 | **CEA-608 SCC** (Pop-On, Roll-Up, Paint-On) + **CEA-708 DTVCC** decoder |
| **Bitmap Subtitles** | PGS / VobSub / DVBSub | Separate `subbitmap` crate: **PGS `.sup`** (load+save), **VobSub `.idx`/`.sub`** (load+save), **DVBSub ETS 300 743** (2/4/8-bpp), **BDN XML + PNG export** |
| **Fix Common Errors** | 42 fixer classes | **42 canonical-priority, idempotent rules** with **dry-run diff preview** & `FixChange` audit log |
| **Sync & Drift** | Shift & 2-point adjust | Shift, rational FPS conversion, **multi-point least-squares drift regression**, shot-change snapping & gap bridging |
| **Undo / Redo** | UI-coupled | Built-in core **`HistoryStack`** |
| **Runtime & Safety** | .NET Runtime + many packages | **`#![forbid(unsafe_code)]`**, **0 external crates** — ready for CLI, GUI, WASM, or C/Python FFI |

---

## Workspace Architecture

```mermaid
flowchart LR
    CLI["crates/subtool<br/>(CLI binary)"] --> Core["crates/subcore<br/>(text, broadcast, containers, QC, sync, fix)"]
    BMP["crates/subbitmap<br/>(PGS, VobSub, DVBSub, BDN PNG)"] --> Core
```

| Crate | Purpose |
|---|---|
| [`crates/subcore`](crates/subcore) | Core engine: timing, AST, 21 encodings (incl. 5 CJK), 28 subtitle codecs, CEA-708, MKV/MP4/TS demuxers, Chapters, 42 `FixCommonErrors` rules, QC profiles, sync, search, ops, undo/redo. |
| [`crates/subbitmap`](crates/subbitmap) | Binary bitmap subtitle codecs: Blu-ray PGS (`.sup`), DVD VobSub (`.idx`/`.sub`), DVB Subtitles (ETS 300 743), BDN XML + zero-dependency PNG exporter, BT.709 YCbCr ↔ RGBA, trimming, and OCR binarization. |
| [`crates/subtool`](crates/subtool) | Headless command-line tool inspired by `seconv`. |

---

## Supported Subtitle Formats (28 Codecs)

All codecs implement the unified `SubtitleFormat` trait in `subcore::formats` with load, save, and confidence-based auto-detection.

| Category | Format | ID | Extensions | Mode |
|---|---|---|---|---|
| **Modern & Web** | SubRip | `srt` | `.srt` | time-based |
| | WebVTT (incl. `NOTE`, `STYLE`, `REGION`, `<v>`, HLS `X-TIMESTAMP-MAP`, opt-in cue merging) | `vtt` | `.vtt`, `.webvtt` | time-based |
| | Advanced SubStation Alpha | `ass` | `.ass` | time-based |
| | SubStation Alpha | `ssa` | `.ssa` | time-based |
| | YouTube SBV | `sbv` | `.sbv` | time-based |
| | YouTube SRV3 / YTT | `srv3` | `.srv3`, `.ytt` | time-based |
| | YouTube Transcript Markdown | `youtube-markdown` | `.md` | time-based |
| | Wistia JSON | `wistia-json` | `.wistia.json` | time-based |
| | Whisper / AWS Transcribe JSON | `whisper` | `.whisper` | time-based |
| | TTML / DFXP | `ttml` | `.ttml`, `.dfxp`, `.xml` | time-based |
| | EBU-TT-D / IMSC 1.1 (auto RTL) | `ebu-tt-d` | `.ebuttd` | time-based |
| **Broadcast & Cinema** | EBU STL (Tech 3264, `GSI` + `TTI` + extension chaining) | `ebu-stl` | `.stl` | binary |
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

**Additional decoders & parsers**
- **CEA-708 DTVCC** (`subcore::cea708`): service-block extraction, windows (`DF0..7`, `CW`, `DSW`, `HDW`, `TGW`, `DLW`, `CLW`, `RST`), `SPA` italic/underline, `CR`, `G0`/`G1` (`0x7F` → `♪`).
- **Containers (zero FFmpeg)** (`subcore::containers`):
  - **Matroska / WebM** (`S_TEXT/UTF8`, `S_TEXT/ASS`, `S_TEXT/SSA`, `S_TEXT/WEBVTT` + `CodecPrivate`)
  - **MP4 / M4V / MOV** (`tx3g` timed text)
  - **MPEG-2 TS (188) & BDAV M2TS (192)** (`PAT → PMT` track discovery, PES reassembly with `PES_packet_length` clamping, 33-bit 90 kHz PTS)
  - **Chapters** (`OGM`, `Matroska XML`, `YouTube` timestamps + conversion to `Subtitle`)
- **Bitmap codecs** (`subbitmap`):
  - **Blu-ray PGS (`.sup`)**: full load & save (`PCS`, `WDS`, `PDS`, multi-fragment `ODS`, `END`)
  - **DVD VobSub (`.idx`/`.sub`)**: `.idx` load & save (`rrggbb` & `aarrggbb`), PS demuxer, SPU 2-bpp interlaced RLE load & save
  - **DVB Subtitles (ETS 300 743)**: safe clamped `PES` parser (`parse_dvbsub_pes`) + `DDS`/`PCS`/`RCS`/`CDS`/`ODS` 2/4/8-bpp RLE decoder
  - **BDN XML + PNG export**: `export_pgs_to_bdn` using an internal zero-dependency PNG encoder (stored DEFLATE + CRC32 + Adler-32)

---

## Character Encodings (21 Encodings, Zero Dependencies)

- **Unicode:** UTF-8, UTF-8 BOM, UTF-16 LE / BE (with **and without** BOM detection), UTF-32 LE / BE
- **Single-byte Legacy:** Windows-1256 (Persian / Arabic, with `ی → 0xED` compatibility), Windows-1252, Windows-1250, Windows-1251, Windows-1253, Windows-1254, Windows-1255 (Hebrew), KOI8-R, ISO-8859-2, ISO-8859-1
- **East Asian CJK (official bi-directional sorted tables, `O(log N)`):**
  - `Shift_JIS` / CP932 (incl. half-width katakana)
  - `EUC-JP`
  - `GBK` / CP936 (superset of GB2312)
  - `Big5` / CP950
  - `EUC-KR` / CP949

Auto-detection strictly validates multibyte sequences and guards against false positives between Japanese Kana / Korean Hangul / Chinese Hanzi / standalone Compatibility Jamo / half-width Katakana / legacy Persian Windows-1256.

---

## `FixCommonErrors` Engine (42 Rules)

Every rule in `subcore::fix::FixRule` has a canonical execution priority so single-pass runs are naturally idempotent, and supports `dry_run: true` returning a structured `Vec<FixChange>` audit log.

Highlights include:
- **Quotes & Punctuation:** `FixMisreadQuotes` (ported from `libse` — 45 positive/negative cases), `AddMissingQuotes`, `FixDoubleApostrophes`, `FixEllipses`, `FixUnneededPeriods`, `FixMissingPeriodsAtEndOfLine`, `FixSpacesAroundPunctuation`, `FixUnneededSpaces`, `FixMissingOpenBracket`, `FixUnnecessaryLeadingDots`, `FixSpanishInvertedMarks`, `FixContinuationStyle`
- **Dialogue & Lines:** `FixDialogsOnOneLine`, `FixDialogueHyphens`, `FixHyphensAddDash`, `FixHyphensRemoveDashSingleLine`, `FixDoubleDash`, `FixDoubleGreaterThan`, `Fix3PlusLines`, `FixLongLines` (tag-safe linguistic English/Persian `AutoBreakLine`), `FixShortLines`, `RemoveEmptyLinesAndCues`
- **Casing & OCR:** `FixOcrCommonErrors`, `FixCasing` (smart ALL-CAPS → sentence case preserving acronyms & `I`), `FixAloneLowercaseI`, `FixUppercaseIInsideWords`, `FixStartWithUppercaseLetterAfterParagraph`, `FixStartWithUppercaseLetterAfterPeriodInsideParagraph`, `FixStartWithUppercaseLetterAfterColon`, `RemoveSpaceBetweenNumbers`
- **Tags, SDH & Music:** `FixUnbalancedTags`, `RemoveHearingImpaired`, `FixMusicNotation`
- **RTL / Persian:** `FixPersianText`, `FixRtlBiDi`
- **Timing:** `FixShortDisplayTimes`, `FixLongDisplayTimes`, `FixOverlappingTimecodes`, `FixShortGaps`, `MergeSameTimeCodes`
- **Whitespace:** `TrimLines`, `FixDuplicateSpaces`

---

## Broadcast QC Profiles

`subcore::qc` ships with ready-to-use profiles:
- `netflix-en` — Netflix English timed-text rules
- `netflix-fa` — Netflix Persian (RTL) rules
- `bbc` — BBC Subtitle Guidelines
- `ebu` — EBU Broadcast rules

---

## `subtool` CLI Usage

```sh
# List all 28 registered codecs
subtool formats

# Inspect detected format, confidence, encoding, script, and cue stats
subtool info movie.srt

# Convert between formats (text, XML, JSON, or binary EBU STL / PAC / Cavena 890 / SCC)
subtool convert movie.sub movie.srt --fps 23.976
subtool convert en.srt out.stl --fps 25
subtool convert en.srt out.pac --fps 25
subtool convert en.srt out.890 --fps 25

# Clean up common errors (with dry-run preview)
subtool fix raw.srt clean.srt --dry-run
subtool fix raw.fa.srt clean.fa.srt --rules persian,rtl-bidi --bidi rle --persian-digits

# Run broadcast QC
subtool qc clean.srt --profile netflix-en
subtool qc clean.fa.srt --profile netflix-fa

# Sync: shift, rational FPS conversion, or multi-point least-squares drift regression
subtool sync movie.srt synced.srt --shift-ms 1250
subtool sync movie.srt synced.srt --fps-from 25 --fps-to 23.976
subtool sync movie.srt synced.srt \
  --point 00:01:00,000=00:01:02,500 \
  --point 01:00:00,000=01:00:05,200

# Merge primary + secondary subtitles into bilingual output
subtool merge-bilingual en.srt fa.srt dual.srt --color "#FFFF00"

# Unicode-safe, tag-ignoring search & replace
subtool replace movie.srt out.srt "old" "new" --whole-word

# Native container subtitle listing & extraction (no FFmpeg required)
subtool tracks movie.mkv
subtool extract movie.mkv out.srt --track 2
```

---

## Library Example (Rust)

```rust
use subcore::fix::{FixOptions, FixRule, apply_fixes};
use subcore::formats::{FormatRegistry, ParseOptions, SaveOptions};
use subcore::qc::{QcProfile, check_qc};
use subcore::rtl::BidiMode;

fn main() -> subcore::Result<()> {
    let reg = FormatRegistry::with_builtins();
    let mut report = reg.parse_file("input.fa.srt".as_ref(), &ParseOptions::default())?;

    let fix_opts = FixOptions {
        rules: FixRule::all_rules(),
        bidi_mode: BidiMode::Rle,
        persian_digits: false,
        dry_run: false,
        ..Default::default()
    };
    let fixes = apply_fixes(&mut report.subtitle, &fix_opts);
    println!("Applied {} fixes", fixes.total_changes());

    let qc = check_qc(&report.subtitle, &QcProfile::netflix_fa());
    println!("QC issues: {}", qc.issues.len());

    reg.save_file(&report.subtitle, "output.vtt".as_ref(), Some("vtt"), &SaveOptions::default())?;
    Ok(())
}
```

---

## Build, Lint & Test

```sh
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo test --workspace --doc
cargo build --release --workspace
```

**Verified CI (Ubuntu 26.04 + Rust 1.101.0):**
- Strict Clippy (`-D warnings`): **0 errors, 0 warnings**
- Tests: **65 passing** (56 in `subcore` + 9 in `subbitmap`) + doc tests
- End-to-end `subtool` release CLI smoke tests across text, XML, JSON, and binary formats

> **Windows note:** Running `cargo test` or linking native `.exe` binaries for `x86_64-pc-windows-msvc` requires the **Desktop development with C++** workload (for `link.exe`). `cargo clippy` and `cargo check` work without a linker.

---

## License

Dual-licensed under either **MIT** or **Apache-2.0**, at your option (see `Cargo.toml`).
