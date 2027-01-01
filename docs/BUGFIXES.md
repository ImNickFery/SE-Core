# `SE-Core` Bugfix & Security Hardening Log

[English](BUGFIXES.md) · [فارسی](BUGFIXES.fa.md) · [README](../README.md) · [20-Shard Simulator](../simulator/README.md)

This document provides a complete, root-cause-level engineering record of every security, stability, idempotency, and correctness bug discovered and permanently fixed in `SE-Core` — including the **13 bugs extracted by the 20-worker `EXTREME` adversarial simulator (`848,953` cases)** for **`v0.1.3`**, earlier fixes during `v0.1.2`, and the deep 34-bug audit in `v0.1.1`.

Every bug listed below is locked down by a permanent automated regression test in [`crates/subcore/tests/simulator_regressions.rs`](../crates/subcore/tests/simulator_regressions.rs), [`crates/subbitmap/tests/dos_guard_tests.rs`](../crates/subbitmap/tests/dos_guard_tests.rs), or [`crates/subcore/tests/audit_v011_tests.rs`](../crates/subcore/tests/audit_v011_tests.rs).

---

## `v0.1.3` — 20-Worker Adversarial Bug Hunt (13 Bugs Extracted & Squashed)

To stress-test every subsystem of `subcore`, `subbitmap`, and `subffi` beyond unit tests, we built [`se-sim`](../simulator) — a zero-dependency, deterministic 20-shard adversarial simulator running across **20 concurrent Ubuntu 26.04 GitHub Actions workers** (`.github/workflows/simulator.yml`). Across 5 progressive bug-hunt rounds escalating up to `intensity=extreme` (**848,953 adversarial cases** + a 50,000-cue movie endurance pipeline + 60-file recursive Batch Convert), the simulator uncovered **13 genuine bugs** — including a critical **4.29 GB bitmap DoS/OOM bomb** that triggered on a 1-in-200,000 mutation.

### Summary Matrix (`v0.1.3`)

| # | Severity | Component | Discovery Shard | Summary | Fix Commit |
| :-: | :---: | :--- | :--- | :--- | :---: |
| **1** | **CRITICAL (Security / DoS)** | `subbitmap::pgs`, `subbitmap::dvbsub` | `s17_bitmap_codecs` (iter `20605`) | Crafted 212-byte PGS/DVB stream with `65535×65535` dimensions allocated **4.29 GB** RAM (`2.91s` freeze) + divide-by-zero on `width == 0` | `3146c69` |
| **2** | **HIGH (Data Corruption)** | `subcore::selection` | `s09_selection_history` (iter `1`) | `apply_fixes_selected` overwrote original document cue numbers with subset-local `1..K` | `f5a36ef` |
| **3** | **HIGH (Markup Corruption)** | `subcore::fix` | `s06_fix_idempotency` (iter `7864`) | `fix_ocr_errors` mutated ASS vector drawing command `l` (`{\p1}m 0 0 l 50 50{\p0}`) into `I` | `dd0936d` |
| **4** | **HIGH (Infinite Growth)** | `subcore::fix`, `subcore::autobreak` | `s06_fix_idempotency` (iter `252`) | `FixHyphensAddDash` ignored leading BiDi controls (`\u{2067}`, `\u{200f}`), prepending `- - - ` infinitely on RTL dialogue cues | `f5a36ef` |
| **5** | **HIGH (Infinite Oscillation)** | `subcore::fix` | `s06_fix_idempotency` (iter `1`) | `FixShortDisplayTimes` vs `FixOverlappingTimecodes` infinite ping-pong when next cue starts simultaneously or within `min_gap_ms` | `38ef162` |
| **6** | **HIGH (URL Corruption)** | `subcore::persian` | `s12_persian_rtl` (iter `11242`, `22859`) | Persian→Latin digit conversion (`۱۲۳https://...` → `123https://...`) disabled URL protection on Pass 2, corrupting `,` and `?` inside URLs | `3146c69` |
| **7** | **MEDIUM (Cue Swallowing)** | `subcore::fix` | `s06_fix_idempotency` (iter `456`, `600`) | `FixLongLines` unconditionally unwrapped short 2-line cues merged by `FixShortLines`, triggering multi-pass cue merging cascades | `f5a36ef` |
| **8** | **MEDIUM (Infinite Oscillation)** | `subcore::fix` | `s06_fix_idempotency` (iter `164`, `2668`) | `FixUnneededPeriods` stripped one dot off `؟...` / `،...` → `؟..`, oscillating infinitely with `FixEllipses` | `f5a36ef` |
| **9** | **MEDIUM (Infinite Oscillation)** | `subcore::fix` | `s06_fix_idempotency` (iter `14820`, `18764`) | `FixUnneededSpaces` (`- </b>` → `-</b>`) vs `FixDialogueHyphens` (`-</b>` → `- </b>`) infinite ping-pong | `3146c69` |
| **10** | **MEDIUM (Idempotency)** | `subcore::persian` | `s12_persian_rtl` (70 hits) | Multi-space runs before closing punctuation (`   ؟`) or ZWNJ prefixes (`می   خواهم`) required 2 passes instead of 1 | `38ef162` |
| **11** | **MEDIUM (Oscillation)** | `subcore::fix` | `s06_fix_idempotency` (audit) | `FixShortGaps` stretched cues past `max_duration_ms`, oscillating with `FixLongDisplayTimes` | `38ef162` |
| **12** | **MEDIUM (Dialogue Format)** | `subcore::fix`, `subcore::persian` | `s06_fix_idempotency` (iter `1520`, `4356`) | `FixSpacesAroundPunctuation` and `fix_persian_spacing` stripped the space after a line-leading dialogue dash (`- ؟` → `-؟`) | `a2701bb`, `3d3bd1d` |
| **13** | **MEDIUM (BiDi / Tag Edge)** | `subcore::fix` | `s06_fix_idempotency` (iter `992`, `7428`, `7952`) | `FixContinuationStyle` produced 6 dots (`......`) after trailing diacritics/BiDi; `FixMissingPeriods` appended `.` after `{\i0}\u{202c}`; suboptimal priority cascade | `a2701bb`, `dd0936d` |

---

### Detailed Root-Cause Breakdown (`v0.1.3`)

#### Bug #1 — 4.29 GB Bitmap DoS / OOM Bomb in PGS & DVBSub Decoders (**CRITICAL**)
- **Location:** `crates/subbitmap/src/pgs.rs` (`parse_pgs`, `decode_pgs_rle`) & `crates/subbitmap/src/dvbsub.rs` (`decode_dvbsub_segments`)
- **Discovery:** Shard `s17_bitmap_codecs`, `EXTREME` iteration `20605` (seed `0x5ec0de20270101`), flagged by the `< 150 ms` performance budget oracle (`PGS fuzz took 2908ms` on a 212-byte input).
- **Root Cause:** Both `parse_pgs` / `decode_pgs_rle` and `decode_dvbsub_segments` read 16-bit `width` and `height` directly from untrusted binary headers and unconditionally allocated `width as usize * height as usize` bytes (`Vec::with_capacity(total)` followed by `pixels.resize(total, 0)`). A mutated 212-byte `.sup` file with `ods_w = 0xFFFF, ods_h = 0xFFFF` triggered a **4,294,836,225-byte (~4.29 GB)** allocation and zero-fill. Additionally, `decode_pgs_rle` computed `pixels.len() % width as usize` on end-of-line markers (`0x00 0x00`), which would panic on `width == 0`.
- **Impact:** Instant OOM kill on mobile/Android/32-bit/WASM targets and a multi-second CPU/memory DoS on desktop servers from a 212-byte untrusted subtitle file.
- **Fix (`3146c69`):** Enforced safe 8K UHD maximum bounds (`MAX_DIM = 8_192`, `MAX_PIXELS = 33_554_432` = 32 MiB) using saturating multiplication plus explicit `width == 0 || height == 0` guards in both `pgs.rs` and `dvbsub.rs`.
- **Measured Result:** Worst-case `s17_bitmap_codecs` fuzz latency across 77,500 cases dropped from **`2,908.65 ms`** to **`1.26 ms`** (**2,300× faster**, 0 OOM).
- **Regression Test:** `regression_pgs_huge_dimensions_dos_bomb_rejected_instantly` in [`crates/subbitmap/tests/dos_guard_tests.rs`](../crates/subbitmap/tests/dos_guard_tests.rs).

#### Bug #2 — `apply_fixes_selected` Corrupted Document Cue Numbers (**HIGH**)
- **Location:** `crates/subcore/src/selection.rs` (`apply_fixes_selected`)
- **Discovery:** Shard `s09_selection_history`, session `1` (`cue numbering broken after op 12: idx=1 has number=1`).
- **Root Cause:** `apply_fixes_selected` cloned selected cues into a temporary subset `Subtitle`, ran `apply_fixes(&mut subset, opts)` (which renumbered `subset.cues` to `1..=K`), and copied surviving cues back into `sub.cues[orig_i]`. While it restored `updated.id = real_id`, it forgot to restore `updated.number = sub.cues[orig_i].number`.
- **Impact:** Running any scoped `FixCommonErrors` pass on a selection (e.g., cues `#5, #12, #15`) silently corrupted their display numbers in the live document to `#1, #2, #3`.
- **Fix (`f5a36ef`):** Preserved `updated.number = sub.cues[orig_i].number` when writing modified cues back to the parent document.
- **Regression Test:** `regression_apply_fixes_selected_preserves_document_cue_numbers` in [`crates/subcore/tests/simulator_regressions.rs`](../crates/subcore/tests/simulator_regressions.rs).

#### Bug #3 — `fix_ocr_errors` Corrupted ASS Vector Drawing Commands (**HIGH**)
- **Location:** `crates/subcore/src/fix.rs` (`fix_ocr_errors`)
- **Discovery:** Shard `s06_fix_idempotency`, iteration `7864` (`{\p1}m 0 0 l 50 50{\p0}` mutated to `{\p1}m 0 0 I 50 50{\p0}`).
- **Root Cause:** `fix_ocr_errors` scanned the raw string for standalone lowercase `l` (converting OCR-confused `l` to `I` on English cues) without skipping `{...}` ASS override blocks, `<...>` HTML tags, or active ASS vector drawing payloads (`\p1..9` through `\p0`). Because `l` is the ASS vector "line-to" command, `m 0 0 l 50 50` was corrupted into invalid drawing syntax `m 0 0 I 50 50`.
- **Impact:** Any styled ASS subtitle containing vector shapes/signs had its vector drawings silently destroyed by `FixOcrCommonErrors`.
- **Fix (`dd0936d`):** Rewrote `fix_ocr_errors` as a tag- and state-aware scanner that preserves `{...}` blocks, `<...>` tags, and all coordinates inside `\p1..9` … `\p0` drawing spans verbatim.
- **Regression Test:** `regression_ocr_fix_preserves_ass_vector_drawing_commands` in [`crates/subcore/tests/simulator_regressions.rs`](../crates/subcore/tests/simulator_regressions.rs).

#### Bug #4 — Infinite Dialogue Dash Prepending Behind BiDi Controls (**HIGH**)
- **Location:** `crates/subcore/src/fix.rs` (`fix_hyphens_add_dash`, `fix_short_lines`) & `crates/subcore/src/autobreak.rs` (`auto_break_line`)
- **Discovery:** Shard `s06_fix_idempotency`, iterations `252`, `444`, `1080` (`"\u{2067}- ..."` → `"- \u{2067}- ..."`).
- **Root Cause:** `FixRtlBiDi` (priority 42) wraps RTL lines in invisible Unicode directional controls (`RLI \u{2067}`, `RLE \u{202B}`, `RLM \u{200F}`). On the next pass, `fix_hyphens_add_dash` checked `!l1_t.starts_with('-')` without stripping leading BiDi marks. Seeing `\u{2067}` instead of `-`, it assumed the first speaker line was missing a dash and prepended `- ` on every single pass (`- - - - سلام`). Similarly, `auto_break_line` failed to recognize BiDi-wrapped dialogue lines under `preserve_dialogue`.
- **Impact:** Repeated cleanups on Persian/Arabic dialogue subtitles with BiDi mode enabled multiplied speaker dashes indefinitely.
- **Fix (`f5a36ef`):** Added `strip_leading_bidi_and_ws` across `fix_hyphens_add_dash`, `fix_short_lines`, and `auto_break_line`, keeping leading BiDi controls intact outside the dash.
- **Regression Test:** `regression_unneeded_periods_preserves_ellipsis_and_add_dash_ignores_bidi` in [`crates/subcore/tests/simulator_regressions.rs`](../crates/subcore/tests/simulator_regressions.rs).

#### Bug #5 — Infinite Ping-Pong Between `FixShortDisplayTimes` and `FixOverlappingTimecodes` (**HIGH**)
- **Location:** `crates/subcore/src/fix.rs` (`fix_short_durations`)
- **Discovery:** Shard `s06_fix_idempotency`, iteration `1` (`rule=short-duration "00:00:29,238" -> "00:00:30,237"` repeating infinitely).
- **Root Cause:** When cue `i + 1` started simultaneously with or within `min_gap_ms` of cue `i`, `cap = next.start - min_gap` satisfied `cap <= cue[i].start`. Because `fix_short_durations` wrote `if cap > sub.cues[i].start && desired_end > cap { desired_end = cap; }`, the false branch bypassed the cap completely and expanded `cue[i].end` to `start + min_dur`, colliding into `cue[i + 1]`. `fix_overlaps` then truncated `cue[i].end` back to `start + 1ms`, causing infinite oscillation across passes.
- **Impact:** Overlapping/simultaneous subtitles never converged under `FixCommonErrors` and reported phantom timing edits on every run.
- **Fix (`38ef162`):** When `cap <= sub.cues[i].start`, `fix_short_durations` now skips extension (`continue`) because zero non-overlapping room exists before the next cue.
- **Regression Test:** `regression_fix_short_duration_and_overlap_reaches_fixed_point` in [`crates/subcore/tests/simulator_regressions.rs`](../crates/subcore/tests/simulator_regressions.rs).

#### Bug #6 — URL Corruption After Persian→Latin Digit Conversion (**HIGH**)
- **Location:** `crates/subcore/src/persian.rs` (`split_protected_pieces`)
- **Discovery:** Shard `s12_persian_rtl`, `EXTREME` iterations `11242` and `22859` (`۱۲۳https://example.com/a,b?x=1` and `۱۲۳www.test.org/x?y=2`).
- **Root Cause:** URL protection guarded the start of `http://`/`https://`/`www.` with `!bytes[i - 1].is_ascii_alphanumeric()`. On Pass 1, the preceding character was the Persian digit `۳` (non-ASCII UTF-8 byte `0xB3`), so the URL was protected while `۱۲۳` was converted to ASCII `123`. On Pass 2, the preceding byte was ASCII `'3'` (`is_ascii_alphanumeric() == true`), causing `split_protected_pieces` to treat the URL as plain Persian text and rewrite `,` and `?` into `، ` and `؟ ` (`123https://example.com/a، b؟ x=1`).
- **Impact:** Broken URLs whenever Latin-digit normalization ran more than once on text with a digit immediately before a URL.
- **Fix (`3146c69`):** Changed the preceding-character guard to `!bytes[i - 1].is_ascii_alphabetic()` so digits (Persian or ASCII) never suppress URL detection.
- **Regression Test:** `regression_persian_url_after_digits_and_dialogue_closing_tag_idempotent` in [`crates/subcore/tests/simulator_regressions.rs`](../crates/subcore/tests/simulator_regressions.rs).

#### Bug #7 — `FixLongLines` Collapsing Short 2-Line Cues Merged by `FixShortLines` (**MEDIUM**)
- **Location:** `crates/subcore/src/fix.rs` (`FixRule::FixLongLines`)
- **Discovery:** Shard `s06_fix_idempotency`, iterations `456`, `600`, `692`.
- **Root Cause:** `FixRule::FixLongLines` invoked `auto_break_line` unconditionally on every cue, even when every line was already `<= max_line_length`. Because `auto_break_line` unwraps short 2-line cues into 1 line when `visible_len <= single_line_max`, it undid 2-line merges produced by `FixShortLines`, causing `FixShortLines` to swallow the next cue on the following pass in a cascading chain.
- **Fix (`f5a36ef`):** Gated `FixRule::FixLongLines` so it only re-wraps cues that actually contain a line exceeding `opts.max_line_length`.
- **Regression Test:** `regression_unneeded_periods_preserves_ellipsis_and_add_dash_ignores_bidi` in [`crates/subcore/tests/simulator_regressions.rs`](../crates/subcore/tests/simulator_regressions.rs).

#### Bug #8 — Infinite Ping-Pong Between `FixUnneededPeriods` and `FixEllipses` (**MEDIUM**)
- **Location:** `crates/subcore/src/fix.rs` (`fix_unneeded_periods`)
- **Discovery:** Shard `s06_fix_idempotency`, 32 occurrences (`iter=164`, `420`, `424`, `2668`, `3052`, `3328`).
- **Root Cause:** `fix_unneeded_periods` used naive `.replace("؟.", "؟")` / `.replace("،.", "،")` / `.replace("?.", "?")` calls, which stripped one dot from valid 3-dot ellipses (`؟...` → `؟..`). On the next pass, `FixEllipses` expanded `؟..` back to `؟...` indefinitely.
- **Fix (`f5a36ef`):** Replaced substring `.replace(...)` with a lookahead character loop that strips a stray `.` after `!`, `?`, `؟`, `,`, `،` only when NOT followed by another `.`.
- **Regression Test:** `regression_unneeded_periods_preserves_ellipsis_and_add_dash_ignores_bidi` in [`crates/subcore/tests/simulator_regressions.rs`](../crates/subcore/tests/simulator_regressions.rs).

#### Bug #9 — Infinite Ping-Pong Between `FixUnneededSpaces` and `FixDialogueHyphens` on Closing Tags (**MEDIUM**)
- **Location:** `crates/subcore/src/fix.rs` (`fix_dialogue_hyphens`)
- **Discovery:** Shard `s06_fix_idempotency`, `EXTREME` iterations `14820` and `18764` (`"- </b>"` ↔ `"-</b>"`, `"- </i>"` ↔ `"-</i>"`).
- **Root Cause:** `FixUnneededSpaces` stripped the space before closing HTML tags (`"- </b>"` → `"-</b>"`), and then `FixDialogueHyphens` matched `rest.starts_with('<')` and re-inserted a space (`"-</b>"` → `"- </b>"`), oscillating forever.
- **Fix (`3146c69`):** Restricted `fix_dialogue_hyphens` to insert a space after `-` before opening tags (`rest.starts_with('<') && !rest.starts_with("</")`), never before closing tags.
- **Regression Test:** `regression_persian_url_after_digits_and_dialogue_closing_tag_idempotent` in [`crates/subcore/tests/simulator_regressions.rs`](../crates/subcore/tests/simulator_regressions.rs).

#### Bug #10 — Persian Multi-Space Punctuation & ZWNJ Single-Pass Idempotency Violation (**MEDIUM**)
- **Location:** `crates/subcore/src/persian.rs` (`fix_persian_spacing`, `normalize_persian_line`)
- **Discovery:** Shard `s12_persian_rtl`, 70 occurrences (e.g. `"ماه می است   ؟"` → Pass 1: `"ماه می است ؟"` → Pass 2: `"ماه می است؟"`).
- **Root Cause:** `fix_persian_spacing` only checked `chars.get(i + 1)` when deciding whether to drop a space before closing punctuation. When 2+ consecutive spaces preceded `؟`, `،`, `؛`, or `!`, the first space saw another space (not punctuation) and was emitted; subsequent spaces were collapsed, leaving one residual space until Pass 2. Likewise, multi-space runs between ZWNJ pairs (`می   خواهم`, `کتاب   ها`) were collapsed only after ZWNJ passes had already run.
- **Fix (`38ef162`):** Collapsed repeated ASCII spaces prior to ZWNJ passes when `is_rtl && opts.fix_spacing`, and updated `fix_persian_spacing` to consume entire contiguous space runs and inspect the true first non-space character.
- **Regression Test:** `regression_persian_multi_space_before_punctuation_and_zwnj_is_single_pass_idempotent` in [`crates/subcore/tests/simulator_regressions.rs`](../crates/subcore/tests/simulator_regressions.rs).

#### Bug #11 — `FixShortGaps` Stretching Cues Past `max_duration_ms` (**MEDIUM**)
- **Location:** `crates/subcore/src/fix.rs` (`fix_short_gaps`)
- **Discovery:** Identified during timing-rule fixed-point audit alongside Bug #5.
- **Root Cause:** When `FixLongDisplayTimes` trimmed a long cue to `max_duration_ms` leaving a small gap (`min_gap < gap < max_close`) to the next cue, `fix_short_gaps` extended `cue.end` forward to close the gap — pushing duration back above `max_duration_ms` and oscillating with `FixLongDisplayTimes`.
- **Fix (`38ef162`):** Passed `opts.max_duration_ms` into `fix_short_gaps` and prevented any forward extension that would exceed `max_duration_ms`.
- **Regression Test:** `regression_fix_short_gaps_respects_max_duration_no_oscillation` in [`crates/subcore/tests/simulator_regressions.rs`](../crates/subcore/tests/simulator_regressions.rs).

#### Bug #12 — Dialogue Dash Space Stripped Before Punctuation (`- ؟` → `-؟`) (**MEDIUM**)
- **Location:** `crates/subcore/src/fix.rs` (`fix_punctuation_spaces`) & `crates/subcore/src/persian.rs` (`fix_persian_spacing`)
- **Discovery:** Shard `s06_fix_idempotency`, iterations `1520` and `4356` (`"- ؟\n- بی‌شک هم"` → `"-؟\n- بی‌شک هم"`).
- **Root Cause:** Both punctuation-spacing rules stripped every space immediately preceding `؟`, `?`, `!`, `...` — including the mandatory space after a line-leading speaker dialogue dash (`- ` / `– `).
- **Fix (`a2701bb`, `3d3bd1d`):** Guarded space removal whenever the preceding line prefix (ignoring outer tags and BiDi marks) is solely a leading dialogue dash (`-`, `–`, `—`).
- **Regression Test:** `regression_dialogue_dash_before_punct_and_continuation_bidi_no_six_dots` in [`crates/subcore/tests/simulator_regressions.rs`](../crates/subcore/tests/simulator_regressions.rs).

#### Bug #13 — BiDi/Diacritic 6-Dot Ellipses, Period After `{\i0}\u{202c}`, and Rule Priority Cascade (**MEDIUM**)
- **Location:** `crates/subcore/src/fix.rs` (`fix_continuation_style`, `fix_missing_periods`, `FixRule::priority`)
- **Discovery:** Shard `s06_fix_idempotency`, iterations `572`, `992`, `2548`, `7428`, `7952`.
- **Root Cause:**
  1. `fix_continuation_style` checked `cur_t.ends_with('.')` without trimming trailing Unicode combining marks or BiDi controls (`...\u{64b}\u{2069}`), appending a second `...` to produce 6 dots (`......`).
  2. `fix_missing_periods` only rejected trailing `>` (HTML tags) and checked RTL across the whole cue, appending `.` after trailing ASS override tags `}` and BiDi controls (`{\i0}\u{202c}.`).
  3. Several rule pairs ran in suboptimal order (`FixSpacesAroundPunctuation` after `FixEllipses`, `FixUnneededSpaces`/`FixUnbalancedTags` after `TrimLines`, `FixUnnecessaryLeadingDots` before `FixMissingPeriodsAtEndOfLine`), requiring extra passes to converge.
- **Fix (`a2701bb`, `dd0936d`):** Made `fix_continuation_style` and `fix_missing_periods` fully BiDi/combining-mark/ASS-tag aware, and reordered `FixRule::priority` for fast single-/multi-pass convergence across all 42 rules.
- **Regression Test:** `regression_dialogue_dash_before_punct_and_continuation_bidi_no_six_dots` in [`crates/subcore/tests/simulator_regressions.rs`](../crates/subcore/tests/simulator_regressions.rs).

---

### Verified 20-Worker `EXTREME` Benchmark After All Fixes (`v0.1.3`)

Run [`#53128296689`](https://github.com/ImNickFery/SE-Core/actions/runs/53128296689) (`intensity=extreme`, `seed=0x5EC0DE20270101`, Ubuntu 26.04, Rust `1.101.0`, wall-clock `1m52s`):

- **Shards Reported:** `20 / 20` (**100% PASS**)
- **Total Adversarial Cases Executed:** `848,953`
- **Combined CPU Time:** `85.39s`
- **Bugs / Panics / ReDoS / OOMs:** **`0`**

| Shard | Status | Cases | Time (ms) | Max Case (µs) | Bugs |
| :--- | :---: | ---: | ---: | ---: | ---: |
| `s01_time_fps` | ✅ PASS | 50,011 | 45 | 33 | 0 |
| `s02_encodings` | ✅ PASS | 75,000 | 1,327 | 195 | 0 |
| `s03_formats_text` | ✅ PASS | 58,334 | 1,530 | 711 | 0 |
| `s04_formats_broadcast` | ✅ PASS | 31,250 | 672 | 228 | 0 |
| `s05_richtext_autobreak` | ✅ PASS | 31,250 | 2,224 | 1,116 | 0 |
| `s06_fix_idempotency` | ✅ PASS | 25,000 | 4,058 | 2,360 | 0 |
| `s07_regex_redos` | ✅ PASS | 30,010 | 282 | 2,408 | 0 |
| `s08_multiple_replace` | ✅ PASS | 50,000 | 3,311 | 1,105 | 0 |
| `s09_selection_history` | ✅ PASS | 5,000 | 560 | 6,219 | 0 |
| `s10_sync_autosync` | ✅ PASS | 26,666 | 19,250 | 14,722 | 0 |
| `s11_assa_engine` | ✅ PASS | 30,000 | 545 | 186 | 0 |
| `s12_persian_rtl` | ✅ PASS | 35,417 | 859 | 187 | 0 |
| `s13_ocr_dictionary` | ✅ PASS | 55,000 | 30,626 | 27,167 | 0 |
| `s14_containers_mkv_mp4` | ✅ PASS | 56,250 | 23 | 15 | 0 |
| `s15_containers_ts_vob` | ✅ PASS | 75,000 | 136 | 37 | 0 |
| `s16_teletext` | ✅ PASS | 56,250 | 78 | 96 | 0 |
| `s17_bitmap_codecs` | ✅ PASS | 77,500 | 95 | 1,262 | 0 |
| `s18_media_merge_trans` | ✅ PASS | 55,000 | 1,603 | 837 | 0 |
| `s19_bridge_ffi_chaos` | ✅ PASS | 26,013 | 17,612 | 83,014 | 0 |
| `s20_scale_batch_perf` (50k cues + 60 files) | ✅ PASS | 2 | 559 | 530,204 | 0 |

---

## `v0.1.2` — Feature Expansion & Hardening Fixes

| Component | Commit | Summary |
| :--- | :---: | :--- |
| `subcore::ocr_fix` | `afdc3cb` | Preserved lowercase `'l'` instead of capitalizing when correcting OCR leading `'I'`-for-`'l'` confusions (e.g. `a Iittle` → `a little`, not `a Little`). |
| `subcore::persian` | `7a18d95` | Guarded URL prefix slice (`&line[i..]`) on ASCII `h`/`w` byte check, preventing UTF-8 char-boundary panic on multi-byte Persian/Unicode characters. |
| `subcore::regex` | `c167ebc` | Continued scanning subsequent byte positions when a leading anchor or lookaround assertion failed at the current index in the PikeVM engine. |
| `subcore::merge`, `subcore::formats::itt` | `137c3aa` | Skipped trailing combining/tone marks in continuation checks and prioritized Apple iTT auto-detection ahead of generic TTML. |
| `subcore::text_length` | `9495fe9` | Included full-width Katakana (`U+30A0..=U+30FF`) in double-width CJK visual length calculations. |

---

## `v0.1.1` — Deep Codebase Audit (34 Bugs Fixed)

In commit `bfa9e33` (verified by [`crates/subcore/tests/audit_v011_tests.rs`](../crates/subcore/tests/audit_v011_tests.rs)), a comprehensive audit across `subcore`, `subbitmap`, and `subffi` fixed **34 bugs**, including:
- **Container & binary safety:** bounds checks, integer overflow guards, and malformed packet resilience across MKV/EBML, MP4/MOV, MPEG-TS/M2TS, EBU STL, PAC, Cavena 890, PGS, VobSub, and DVBSub.
- **Parser & codec accuracy:** SRT malformed header/timestamp spacing recovery, WebVTT tag/header edge cases, ASS/SSA quoting & style parsing, CEA-608/708 control codes, and UTF-16/CJK encoding edge cases.
- **FFI & JSON-RPC safety:** null-pointer validation, invalid UTF-8 input rejection, and clean session teardown in `subffi` and `SessionHost`.
