<div align="center" dir="rtl">

# `SE-Core`

**یک هستهٔ فوق‌دقیق، سریع و کاملاً بدون وابستگی خارجی برای پردازش زیرنویس به زبان Rust (Edition 2024).**

طراحی‌شده با الهام از تجربیات چندین‌سالهٔ [Subtitle Edit (`libse`)](https://github.com/SubtitleEdit/subtitleedit) و بازمهندسی‌شده از پایه برای زمان‌بندی دقیق عدد صحیح، ایمنی حافظه، پشتیبانی بومی از فارسی/RTL و زبان‌های شرق آسیا (CJK)، اتصال آماده به انواع UI و صفر وابستگی خارجی.

[English](README.md) · [فارسی](README.fa.md) · [گزارش باگ‌ها و اصلاحات](docs/BUGFIXES.fa.md) · [شبیه‌ساز ۲۰ شارده](simulator/README.md) · [راهنمای اتصال به UI](docs/UI_INTEGRATION.md) · [ریلیزهای آماده (۱۶ معماری)](https://github.com/ImNickFery/SE-Core/releases)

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

<div dir="rtl">

## چرا `SE-Core`؟

| ویژگی | Subtitle Edit (`libse`) | `SE-Core` |
|---|---|---|
| **دقت زمان‌بندی** | `double` میلی‌ثانیه (احتمال خطای ممیز شناور در تبدیل FPS) | عدد صحیح `i64` **میکروثانیه** (**۱۰۰۰× دقیق‌تر و صفر drift**) |
| **نرخ فریم (FPS)** | اعشاری / اسمی | کسری دقیق (`num / den`) + **SMPTE Drop-Frame** (`29.97 DF`, `59.94 DF`) |
| **تگ‌ها و استایل** | Regex روی رشته‌های HTML/ASS | **AST ساخت‌یافته (`RichText` / `Span` / `TextStyle`)** با اعتبارسنجی دقیق تگ |
| **فارسی / RTL / BiDi** | افزوده‌شده به‌صورت کمکی روی رشته‌ها | بومی: تشخیص خودکار **Windows-1256**، تبدیل `ي/ك → ی/ک`، نیم‌فاصله (ZWNJ)، علائم نگارشی و ارقام فارسی، حالت‌های `Strip` / `RLE-PDF` / `Isolate` / `RLM` |
| **زبان‌های شرق آسیا (CJK)** | وابسته به کدپیج سیستم‌عامل | **۵ جدول رسمی دوطرفه داخلی** (`Shift_JIS`, `EUC-JP`, `GBK`, `Big5`, `EUC-KR`) با جست‌وجوی `O(log N)` |
| **تشخیص فرمت** | زنجیرهٔ شرطی | رجیستری امتیازدهی‌شده (**Confidence 0–100**) + هشدار ساخت‌یافته (`ParseWarning`) |
| **دماکسر کانتینر** | MKV / MP4 / TS (کتابخانه‌های .NET) | **کاملاً بومی و بدون FFmpeg**: `MKV/WebM (EBML)`، `MP4/MOV (tx3g, elst, DASH)`، `MPEG-TS (188) / M2TS (192)` + **`DVB Teletext` (ETS 300 706)** + **`MPEG-PS / DVD VOB`** + **`Chapters`** |
| **Closed Captions** | CEA-608 / CEA-708 | **CEA-608 SCC** (هر ۳ حالت Pop-On، Roll-Up، Paint-On) + دکودر **CEA-708 DTVCC** |
| **زیرنویس تصویری (Bitmap)** | PGS / VobSub / DVBSub | کریت مستقل `subbitmap`: **Blu-ray PGS `.sup`** (Load+Save)، **DVD VobSub `.idx`/`.sub`** (Load+Save)، **DVBSub ETS 300 743** (2/4/8-bpp)، **خروجی BDN XML + PNG** |
| **Fix Common Errors** | ۴۲ کلاس قانون | **۴۲ قانون با اولویت‌بندی کانونیکال و idempotent**، پیش‌نمایش **`dry-run`** و لاگ تغییرات **`FixChange`** |
| **همگام‌سازی (Sync)** | Shift و ۲ نقطه | Shift، تبدیل کسری FPS، رگرسیون خطی چندنقطه‌ای، **`PiecewiseSync`** (با محافظ کش‌نیامدن کیو روی برش تبلیغاتی)، **همگام‌سازی خودکار با زیرنویس مرجع (`sync_via_other_subtitle`)** (تشخیص FPS و برش‌های میانهٔ فیلم بدون وابستگی به زبان)، اسنپ به تغییر پلان و پر کردن گپ‌ها |
| **اتصال به UI** | .NET / WinForms / Avalonia | موتور **JSON-RPC 2.0 (`SessionHost` / `subtool serve`)**، لایهٔ **C ABI (`subffi` / `subcore.h`)** و **کلاینت TypeScript** — آماده برای Flutter، Tauri، Solid/React، Qt، C#، Python و WASM |
| **تاریخچه (Undo / Redo)** | وابسته به UI | `HistoryStack` داخلی در هسته |
| **اجرا و ایمنی** | .NET Runtime + ده‌ها پکیج | **`#![forbid(unsafe_code)]`** در هسته/بیت‌مپ/CLI و **صفر وابستگی خارجی** |

---

## معماری Workspace

</div>

```mermaid
flowchart LR
    CLI["crates/subtool<br/>(CLI و سرور JSON-RPC 2.0)"] --> Core["crates/subcore<br/>(هستهٔ متنی، پخش، کانتینرها، QC، sync، fix و bridge)"]
    FFI["crates/subffi<br/>(C ABI cdylib/staticlib + subcore.h)"] --> Core
    BMP["crates/subbitmap<br/>(PGS، VobSub، DVBSub، خروجی BDN PNG)"] --> Core
    SIM["simulator<br/>(se-sim: شبیه‌ساز خصمانه ۲۰ شارده)"] --> Core
    SIM --> BMP
    SIM --> FFI
    TS["bindings/typescript<br/>(کلاینت تایپ‌شدهٔ JSON-RPC)"] -.-> CLI
    TS -.-> FFI
```

<div dir="rtl">

| بخش | نقش |
|---|---|
| [`crates/subcore`](crates/subcore) | هستهٔ اصلی (`#![forbid(unsafe_code)]`): زمان‌بندی دقیق، AST، ۲۱ انکودینگ (شامل ۵ CJK)، ۳۰ کدک، CEA-708، دماکسرهای MKV/MP4(elst+DASH)/TS/MPEG-PS(VOB)/Teletext، Chapters، ۴۲ قانون `FixCommonErrors`، پروفایل‌های QC، موتور پیشرفتهٔ ASSA، نیم‌فاصله و نگارش فارسی، `OcrFixEngine`، Regex خطی‌زمان و `MultipleReplace`، `CueSelection`، `Batch Convert`، همگام‌سازی، Undo/Redo و `SessionHost` مبتنی بر JSON-RPC 2.0. |
| [`crates/subbitmap`](crates/subbitmap) | کدک‌های باینری زیرنویس تصویری (`#![forbid(unsafe_code)]` و مقاوم در برابر DoS تا سقف 8K UHD): Blu-ray PGS (`.sup` همراه با تشخیص نرخ فریم از گرید PTS)، DVD VobSub (`.idx`/`.sub`/`decode_vob_stream`)، DVB Subtitles (ETS 300 743)، خروجی BDN XML + PNG بدون وابستگی، BT.709 YCbCr ↔ RGBA، برش شفافیت و binarization برای OCR. |
| [`crates/subffi`](crates/subffi) | کتابخانهٔ استاندارد **C ABI** (`cdylib` + `staticlib`) همراه با [`include/subcore.h`](crates/subffi/include/subcore.h) برای اتصال از C/C++/Qt، C#، Swift، Go، Dart/Flutter و Python. |
| [`crates/subtool`](crates/subtool) | ابزار خط فرمان (`#![forbid(unsafe_code)]`) با الهام از `seconv` به همراه دستور `subtool serve` (سرور JSON-RPC 2.0 روی `stdin`/`stdout`). |
| [`simulator`](simulator) | شبیه‌ساز خصمانهٔ **۲۰ شارده بدون وابستگی (`se-sim`)** جهت به چالش کشیدن هم‌زمان کل هسته روی ۲۰ ورکر GitHub Actions (**۸۴۸٬۹۵۳ کیس `EXTREME` با ۰ باگ**). راهنما در [`simulator/README.md`](simulator/README.md). |
| [`bindings/typescript`](bindings/typescript/subcore-client.ts) | کلاینت TypeScript بدون وابستگی (`SubcoreClient`) برای Tauri، Electron، SolidJS/React و WASM. |

---

## ریلیزهای آماده (۱۶ معماری)

باینری‌های آماده (`subtool`، کتابخانهٔ اشتراکی/استاتیک `subffi`، هدر `subcore.h`، کلاینت TypeScript و `SHA256SUMS.txt`) با الگوی نام‌گذاری استاندارد `se-core-<tag>-<target-triple>.tar.gz` (و `.zip` برای ویندوز) در صفحهٔ [**GitHub Releases**](https://github.com/ImNickFery/SE-Core/releases) منتشر می‌شوند:

- **Linux (۵ تارگت):** `x86_64-unknown-linux-gnu`، `x86_64-unknown-linux-musl` (استاتیک کامل)، `aarch64-unknown-linux-gnu`، `armv7-unknown-linux-gnueabihf`، `riscv64gc-unknown-linux-gnu`
- **Windows (۳ تارگت):** `x86_64-pc-windows-msvc`، `aarch64-pc-windows-msvc`، `i686-pc-windows-msvc`
- **macOS (۲ تارگت):** `aarch64-apple-darwin` (Apple Silicon)، `x86_64-apple-darwin` (Intel)
- **Android NDK API 21 (۴ تارگت):** `aarch64-linux-android` (`arm64-v8a`)، `armv7-linux-androideabi` (`armeabi-v7a`)، `x86_64-linux-android`، `i686-linux-android`
- **WebAssembly (۲ تارگت):** `wasm32-wasip1` (`subtool.wasm`)، `wasm32-unknown-unknown` (`subffi.wasm`)

---

## فرمت‌های زیرنویس پشتیبانی‌شده (۳۰ کدک کامل)

تمام کدک‌ها از trait یکپارچهٔ `SubtitleFormat` در `subcore::formats` پیروی می‌کنند و دارای Load، Save و تشخیص خودکار امتیازدهی‌شده هستند.

| دسته | نام فرمت | شناسه (`ID`) | پسوند | نوع |
|---|---|---|---|---|
| **مدرن و وب** | SubRip | `srt` | `.srt` | زمانی |
| | WebVTT (`NOTE`, `STYLE`, `REGION`, `<v>`, `X-TIMESTAMP-MAP` و ادغام اختیاری زمان یکسان) | `vtt` | `.vtt`, `.webvtt` | زمانی |
| | Advanced SubStation Alpha | `ass` | `.ass` | زمانی |
| | SubStation Alpha | `ssa` | `.ssa` | زمانی |
| | YouTube SBV | `sbv` | `.sbv` | زمانی |
| | YouTube SRV3 / YTT | `srv3` | `.srv3`, `.ytt` | زمانی |
| | YouTube Transcript Markdown | `youtube-markdown` | `.md` | زمانی |
| | Wistia JSON | `wistia-json` | `.wistia.json` | زمانی |
| | Whisper / AWS Transcribe JSON | `whisper` | `.whisper` | زمانی |
| | TTML / DFXP | `ttml` | `.ttml`, `.dfxp`, `.xml` | زمانی |
| | EBU-TT-D / IMSC 1.1 (RTL خودکار) | `ebu-tt-d` | `.ebuttd` | زمانی |
| | Apple iTunes Timed Text (SMPTE + ناحیهٔ بالا/پایین) | `itt` | `.itt` | فریمی |
| **پخش و سینما** | EBU STL (Tech 3264، هدر `GSI` + بلوک‌های `TTI` + extension) | `ebu-stl` | `.stl` | باینری |
| | DaVinci Resolve Marker EDL | `davinci-edl` | `.edl` | فریمی |
| | Scenarist Closed Caption (CEA-608: Pop-On / Roll-Up / Paint-On) | `scc` | `.scc` | زمانی |
| | Screen Electronics PAC | `pac` | `.pac` | باینری |
| | Cavena 890 (هدر و رکوردهای ۱۲۸ بایتی) | `cavena890` | `.890` | باینری |
| | D-Cinema SMPTE / Interop XML | `dcinema` | `.dcxml` | زمانی |
| | Blu-ray BDN XML | `bdn-xml` | `.bdn` | فریمی |
| | Apple DVD Studio Pro (متنی، بدون تداخل با EBU STL باینری) | `dvd-studio-pro` | `.dsp.stl` | فریمی |
| **قدیمی و کاربردی** | SAMI | `sami` | `.smi`, `.sami` | زمانی |
| | MicroDVD | `microdvd` | `.sub` | فریمی |
| | SubViewer 2.0 | `subviewer` | `.sub` | زمانی |
| | MPL2 | `mpl2` | `.txt` | زمانی |
| | TMPlayer | `tmplayer` | `.txt` | زمانی |
| | LRC Lyrics (با `[offset:]`) | `lrc` | `.lrc` | زمانی |
| | F4 / f4transkript (`#HH:MM:SS-d#`) | `f4` | `.f4` | زمانی |
| | CSV Subtitle Table (RFC 4180) | `csv` | `.csv` | زمانی |
| | SubCore JSON (فرمت داخلی lossless با میکروثانیه و metadata) | `json` | `.subjson`, `.json` | زمانی |
| | Plain Text | `plaintext` | `.txt` | زمانی |

**دکودرها و دماکسرهای تکمیلی**
- **CEA-708 DTVCC** (`subcore::cea708`): استخراج `service_block`، پنجره‌ها، `SPA` (ایتالیک و زیرخط)، `CR` و کاراکترهای `G0`/`G1` (`0x7F` = `♪`).
- **کانتینرهای ویدیویی (بدون FFmpeg)** (`subcore::containers`): Matroska/WebM (`S_TEXT/UTF8`, `S_TEXT/ASS/SSA` + `CodecPrivate`, `S_TEXT/WEBVTT`)، MP4/MOV (`tx3g`/`wvtt`/`stpp`، پشتیبانی کامل از **`elst` Edit Lists**، محافظ زبان QuickTime `0x7FFF`، نام ترک و **Fragmented DASH `moof`/`trun`**)، MPEG-2 TS (188) و M2TS (192) (`PAT → PMT`, بازسازی `PES`, باز کردن سرریز ۳۳ بیتی `PTS` 90kHz و **دکودر کامل `DVB Teletext` ETS 300 706 / EN 300 472**)، دماکسر **`MPEG-PS / DVD VOB`** (`0xBD` Private Stream 1 زیرنویس `0x20..=0x3F` با resync ایمن، بازسازی SPU چندپکی و `subbitmap::vobsub::decode_vob_stream`) و Chapters (`OGM`, `Matroska XML`, `YouTube`).
- **زیرنویس‌های تصویری** (`subbitmap`): Blu-ray PGS (`.sup`) همراه با **تشخیصگر هوشمند نرخ فریم از گرید PTS 90kHz**، DVD VobSub (`.idx`/`.sub`)، DVB Subtitles (ETS 300 743، 2/4/8-bpp RLE + برش ایمن `PES`) و خروجی BDN XML + PNG بدون وابستگی.

---

## پشتیبانی از انکودینگ‌ها (۲۱ انکودینگ، بدون وابستگی)

- **یونیکد:** UTF-8، UTF-8 BOM، UTF-16 LE / BE (**با و بدون BOM**)، UTF-32 LE / BE
- **تک‌بایتی کلاسیک:** Windows-1256 (فارسی / عربی با سازگاری `ی → 0xED`)، Windows-1252، Windows-1250، Windows-1251، Windows-1253، Windows-1254، Windows-1255 (عبری)، KOI8-R، ISO-8859-2، ISO-8859-1
- **شرق آسیا (جداول رسمی دوطرفه، `O(log N)`):** `Shift_JIS` / CP932، `EUC-JP`، `GBK` / CP936 (ابرمجموعهٔ GB2312)، `Big5` / CP950، `EUC-KR` / CP949

---

## موتور `FixCommonErrors` (۴۲ قانون) و کنترل کیفیت (QC)

تمام قوانین در `subcore::fix::FixRule` با **اولویت‌بندی کانونیکال** (idempotent در یک پاس) اجرا می‌شوند و حالت `dry_run: true` لیست دقیق تغییرات (`FixChange`) را برمی‌گرداند:
- **نقل‌قول و نگارش:** `FixMisreadQuotes`، `AddMissingQuotes`، `FixDoubleApostrophes`، `FixEllipses`، `FixUnneededPeriods`، `FixMissingPeriodsAtEndOfLine`، `FixSpacesAroundPunctuation`، `FixUnneededSpaces`، `FixMissingOpenBracket`، `FixUnnecessaryLeadingDots`، `FixSpanishInvertedMarks`، `FixContinuationStyle`
- **دیالوگ و خطوط:** `FixDialogsOnOneLine`، `FixDialogueHyphens`، `FixHyphensAddDash`، `FixHyphensRemoveDashSingleLine`، `FixDoubleDash`، `FixDoubleGreaterThan`، `Fix3PlusLines`، `FixLongLines` (`AutoBreakLine` هوشمند انگلیسی و فارسی و ایمن در برابر تگ)، `FixShortLines`، `RemoveEmptyLinesAndCues`
- **حروف بزرگ/کوچک و OCR:** `FixOcrCommonErrors`، `FixCasing`، `FixAloneLowercaseI`، `FixUppercaseIInsideWords`، `FixStartWithUppercaseLetterAfterParagraph`، `FixStartWithUppercaseLetterAfterPeriodInsideParagraph`، `FixStartWithUppercaseLetterAfterColon`، `RemoveSpaceBetweenNumbers`
- **تگ‌ها، SDH، فارسی/RTL و زمان‌بندی:** `FixUnbalancedTags`، `RemoveHearingImpaired`، `FixMusicNotation`، `FixPersianText`، `FixRtlBiDi`، `FixShortDisplayTimes`، `FixLongDisplayTimes`، `FixOverlappingTimecodes`، `FixShortGaps`، `MergeSameTimeCodes`، `TrimLines`، `FixDuplicateSpaces`

**پروفایل‌های QC آماده (`subcore::qc`):** `netflix-en`، `netflix-fa` (با نادیده گرفتن اعراب و کشیده)، `netflix-cjk` (عرض دوبرابر CJK)، `bbc` و `ebu`.

**ماژول‌های تکمیلی هسته (الهام‌گرفته از `libse`):**
- **محاسبه‌گر چنداستراتژی طول متن (`subcore::text_length`):** `All`، `NoSpace`، `NoSpaceOrPunctuation`، `Cjk` (مطابق `CalcCjkTest`)، `CjkNoSpace`، `IgnoreArabicDiacritics` و `IncludeCompositionCharacters`
- **تشخیص خودکار زبان (`subcore::language`):** تشخیص ۲۲ زبان از متن، استخراج زبان از نام فایل (`Movie.fa.forced.srt`) و تبدیل ISO-639-1 ↔ ISO-639-2
- **فرمت‌دهی، گویندگان و مقایسه (`subcore::formatting`):** حذف انتخابی فرمت (`RemoveFormattingFlags` با حفظ `{\pos}` در حالت‌های جزئی)، تبدیل رنگ گویندگان به دیالوگ (`convert_colors_to_dialog`)، مبدل `ActorConverter` و مقایسهٔ دو زیرنویس (`diff_subtitles`)
- **مبدل غنی (`subcore::converter`):** تبدیل کامل `WebVTT` (قوانین CSS `::cue`، تگ‌های `<c.class>` و موقعیت) به `ASS` (`webvtt_to_assa`)
- **موتور پیشرفتهٔ ASS / SSA (`subcore::assa`):** پارسر و AST تگ‌های override با درک پرانتز (`\t(...)` و `\clip(...)`)، حذف و شمارش ایمن بلوک‌های کامنت `{note}`، تحلیلگر دقیق مقیاس فونت `font_scale_runs`، ریسَمپلر کامل رزولوشن (شامل `\fs`، `\blur`، `\pos`، `\move`، `\org`، `\clip`/`\iclip`، اشکال برداری `\p1..`، استایل‌ها، حاشیه‌ها و **`LayoutResX`/`LayoutResY`** در libass 0.17+)، موتور کارائوکه (`\k`/`\kf`/`\ko`/`\K`)، مدیر استایل (`upsert`/`duplicate`/`rename`/`delete`/`apply_background_box`)، اعمال تگ روی انتخاب و تبدیل تمیز `ASS → SRT/HTML`
- **موتور هوشمند نیم‌فاصله و نگارش فارسی (`subcore::persian`):** کاملاً ایمن در برابر تگ‌های HTML/ASS، لینک‌ها و شناسه‌های لاتین (`MP4`/`1080p`/`H264`)؛ تبدیل فرم‌های نمایشی یونیکد (`U+FB50..=U+FEFF` مثل `ﺳﻼﻡ`) و حروف عربی/اردو (`ي/ى/ك/ھ/ە/ة/ۀ`)، انتخاب سبک کسرهٔ اضافه (`خانهٔ`/`خانه‌ی`) و ارقام، پیشوند `می`/`نمی` با محافظ لغات غیرفعلی (`ماه می است`، `جام می`)، تفکیک هوشمند افعال چسبیده (`میخواهم`/`میشه` بدون خراب کردن `میدان`/`میگو`/`میمون`)، پسوندهای `ها`/`تر`/`ترین`/`رفته‌ام` (با حفظ فاصلهٔ `رفته است`)، ترکیبات (`بی‌شک` با حفظ `بی تو`)، فاصله‌گذاری نگارشی، گیومهٔ `«...»` اختیاری و تضمین Idempotency
- **موتور اصلاح OCR و دیکشنری املا (`subcore::ocr_fix`):** سازگار با هر ۷ بخش XML استاندارد Subtitle Edit (`<OCRFixReplaceList>`)، اصلاح کلمات جزئیِ تاییدشده با دیکشنری (`corne`→`come` و `tirne`→`time` بدون دست زدن به `morning`/`burn`/`turn`)، ابهام‌زدایی زمینه‌ای `I`/`l`/`1`/`0` (`TlME`→`TIME` در برابر `WElCOME`→`WELCOME`، `heIIo`→`hello` با محافظت از اعداد رومی و کدها)، دیکشنری پایهٔ انگلیسی و فارسی، اسکنر کلمات ناشناخته و پیشنهاد املا با الگوریتم Damerau-Levenshtein وزن‌دهی‌شده برای خطاهای OCR
- **دکودر/انکودر `DVB Teletext` (`subcore::teletext`) و `Batch Convert` (`subcore::batch`):** پشتیبانی کامل ETS 300 706 / EN 300 472 (Hamming 8/4 و 24/18 با اصلاح خطای تک‌بیتی، جداول مستقل Latin G0 و زیرمجموعه‌های ملی، کاراکترهای G2 مثل `♪`، اعراب‌های X/26، جدول رنگ ۳۲تایی ۱۲ بیتی Level 2.5 در X/28/0، تشخیص `{\an8}` و هدرهای `.dvbttx`) + موتور تبدیل گروهی **`Batch Convert`** چندمرحله‌ای با پیمایش بازگشتی پوشه‌ها، حفظ ساختار درختی، QC، محافظت از بازنویسی، `dry-run` و ادامهٔ پردازش در صورت خرابی یک فایل
- **محدودهٔ انتخاب، بوکمارک و کامنت (`subcore::selection`):** انتخابگر ترکیبی `CueSelection` (ایندکس‌ها، بازه، بازهٔ زمانی، بوکمارک‌ها، کامنت‌ها، استایل، گوینده، معکوس و اجتماع/اشتراک) همراه با عملیات دسته‌ایِ اتمیک (حذف، کپی، ادغام، شیفت، تنظیم مدت نمایش، `FixCommonErrors`، `Casing`، `MultipleReplace` و استخراج) و پیمایش سریع بوکمارک‌ها (`F2`/`Shift+F2`)
- **موتور Regex خطی‌زمان و `MultipleReplace` (`subcore::regex`، `subcore::multiple_replace`):** موتور NFA بدون وابستگی و مقاوم در برابر ReDoS با پشتیبانی از یونیکد (`\p{Arabic}`، `\p{L}`)، گروه‌های نام‌دار، lookahead و lookbehind طول متغیر (`(?=...)`/`(?<=...)`)، تبدیل حروف `\u \l \U \L \E` با محافظ تگ `{\u1}` در ASS، ایمپورت/اکسپورت XML سابتایتل ادیت، پیش‌نمایش `dry-run` و پروفایل آمادهٔ فارسی/عمومی
- **هش ویدیو، تحلیل موج صوتی و سکانس (`subcore::hash`، `subcore::media`):** الگوریتم ۶۴ بیتی **OpenSubtitles `MovieHasher`**، `MurmurHash3`، خوانش خالص WAV (`8/16/24/32-bit` PCM و float) با تولید پیک‌های Waveform، **تشخیص گفتار VAD** و اسنپ به گفتار، و پارسر `.shotchanges` و لاگ `showinfo`/`scdet` در FFmpeg
- **دیکشنری، Casing هوشمند و استایل دیالوگ (`subcore::dictionaries`):** `NameList` (سازگار با XML سابتایتل ادیت + اسامی چندکلمه‌ای)، `AbbreviationList`، `NoBreakAfterList`، تبدیل حروف ایمن در برابر تگ (`change_casing`) و ۴ حالت خط تیرهٔ دیالوگ (`DialogueStyle`)
- **ادغام Roll-Up، خطوط کوتاه و ایمپورت متن خام (`subcore::merge`):** بازچینی زیرنویس‌های زندهٔ Roll-Up (`merge_roll_up_captions`)، ادغام خطوط تکراری و کوتاه (`merge_short_lines`) و تبدیل متن ساده به زیرنویس زمان‌بندی‌شده بر اساس CPS (`import_plain_text`)
- **خط لولهٔ ترجمه و زیرنویس دوزبانه (`subcore::translate`):** محافظت/بازیابی تگ‌ها با Placeholder برای ترجمه توسط LLM/API (`protect_tags`/`restore_tags`)، دسته‌بندی خودکار (`build_translation_batches`)، ادغام دوزبانه (`merge_dual_subtitles`)، جفت‌سازی دوپنلی (`pair_subtitles`)، تقسیم و الحاق (`split_subtitle`، `append_subtitles`)
- **ابزارهای ویرایش (`subcore::tools`):** مرتب‌سازی (`sort_cues` بر ۹ معیار)، `fix_duration_limits`، `unbreak_lines`، حذف انتخابی SDH/HI (`remove_text_for_hi`)، `split_long_lines`، `move_word_up`/`down`، `resample_ass_resolution` و `beautify_timecodes`

---

## شروع سریع (`subtool` و سرور UI)

</div>

```sh
# نمایش فهرست ۳۰ کدک ثبت‌شده
subtool formats

# نمایش فرمت، میزان اطمینان، انکودینگ، اسکریپت و آمار خطوط
subtool info movie.srt

# تبدیل بین فرمت‌های متنی، XML، JSON و باینری پخش
subtool convert movie.sub movie.srt --fps 23.976
subtool convert en.srt out.stl --fps 25

# اصلاح خطاهای رایج (پیش‌نمایش dry-run یا اجرای واقعی)
subtool fix raw.srt clean.srt --dry-run
subtool fix raw.fa.srt clean.fa.srt --rules persian,rtl-bidi --bidi rle --persian-digits

# کنترل کیفیت پخش (QC)
subtool qc clean.fa.srt --profile netflix-fa

# همگام‌سازی: جابه‌جایی، تبدیل کسری FPS، رگرسیون چندنقطه‌ای / تکه‌ای یا همگام‌سازی خودکار با زیرنویس مرجع
subtool sync movie.srt synced.srt \
  --point 00:01:00,000=00:01:02,500 \
  --point 01:00:00,000=01:00:05,200
subtool sync-ref drifted.srt reference.srt aligned.srt

# نگارش هوشمند فارسی، اصلاح OCR و ابزارهای ASSA
subtool persian-fix raw.fa.srt clean.fa.srt --preset standard --digits persian
subtool ocr-fix ocr.srt clean.srt --lang en
subtool assa-resample sub.ass sub.1080p.ass --width 1920 --height 1080 --layout-width 1920 --layout-height 1080
subtool assa-karaoke sub.1080p.ass sub.kar.ass --kind kf

# تبدیل گروهی بازگشتی چندمرحله‌ای (Batch Convert)
subtool batch-convert ./subs_in --to vtt --out-dir ./subs_out --persian standard --ocr auto --qc netflix-fa

# ادغام دوزبانه و جست‌وجو/جایگزینی ایمن در برابر تگ و MultipleReplace
subtool merge-bilingual en.srt fa.srt dual.srt --color "#FFFF00"
subtool replace movie.srt out.srt "old" "new" --whole-word
subtool multi-replace raw.fa.srt clean.fa.srt --preset persian

# فهرست و استخراج بومی زیرنویس از کانتینر (بدون FFmpeg)
subtool tracks movie.mkv
subtool extract movie.mkv out.srt --track 2

# اجرای سرور دائمی JSON-RPC 2.0 روی stdin/stdout (برای اتصال هر نوع UI)
subtool serve
```

<div dir="rtl">

برای نمونه کدهای کامل اتصال به **Tauri، Electron، Python (`ctypes`) و C/C++** فایل [`docs/UI_INTEGRATION.md`](docs/UI_INTEGRATION.md) را ببینید.

---

## شبیه‌ساز خصمانه ۲۰ ورکر و گزارش کامل باگ‌های برطرف‌شده

`SE-Core` دارای یک شبیه‌ساز بدون وابستگی ۲۰ شارده ([`simulator/`](simulator/README.md)) است که روی **۲۰ ورکر هم‌زمان GitHub Actions** ([`.github/workflows/simulator.yml`](.github/workflows/simulator.yml)) اجرا می‌شود و تمام بخش‌های هسته را با فازینگ باینری structure-aware، بمب‌های ReDoS، اوراکل Idempotency و Dry-Run، مدل‌چکینگ Undo/Redo در `HistoryStack`، آزمون Chaos روی C ABI و استقامت فیلم ۵۰٬۰۰۰ کیویی محک می‌زند.

</div>

```sh
# نمایش فهرست ۲۰ شارد شبیه‌ساز
cargo run --release -p se-sim -- list

# اجرای یک شارد به‌صورت محلی با Seed دترمینستیک
cargo run --release -p se-sim -- --suite s17_bitmap_codecs --seed 0x5EC0DE20270101 --iterations 8000

# اجرای هم‌زمان هر ۲۰ ورکر روی GitHub Actions (standard / heavy / extreme)
gh workflow run simulator.yml -f intensity=extreme -f seed=0x5EC0DE20270101
```

<div dir="rtl">

در نسخه **`v0.1.3`** این شبیه‌ساز طی **۸۴۸٬۹۵۳ کیس خصمانه** موفق به استخراج و ریشه‌کنی **۱۳ باگ واقعی و امنیتی** (از جمله بمب DoS/OOM ۴.۲۹ گیگابایتی در فایل ۲۱۲ بایتی PGS/DVB، خراب‌شدن شماره کیوها در `apply_fixes_selected`، خراب‌شدن دستور وکتور ASS در `fix_ocr_errors`، خرابی URL پشت اعداد فارسی و نوسان‌های `FixCommonErrors`) شد و در نهایت **۲۰ از ۲۰ شارد با ۰ باگ** سبز شدند.

شرح دقیق و ریشه‌ای تمام باگ‌های برطرف‌شده از `v0.1.1` تا `v0.1.3` را در [**`docs/BUGFIXES.fa.md`**](docs/BUGFIXES.fa.md) ([نسخه انگلیسی](docs/BUGFIXES.md)) بخوانید.

---

## ساخت، بررسی کیفیت و تست

</div>

```sh
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo test --workspace --doc
cargo build --release --workspace
```

<div dir="rtl">

**وضعیت تأییدشده روی CI و شبیه‌ساز (Ubuntu 26.04 + Rust 1.101.0):**
- **Strict Clippy (`-D warnings`):** صفر خطا، صفر هشدار در هر ۵ کریت workspace
- **تست‌های خودکار:** **۱۵۶ تست موفق** (`۱۴۰` در `subcore` + `۱۵` در `subbitmap` + `۱` در `subffi`) + doc-testها
- **شبیه‌ساز ۲۰ ورکر (`EXTREME`):** **۸۴۸٬۹۵۳ کیس**، **۲۰/۲۰ موفق**، **۰ باگ** و **۰ Panic** (اجرا در `1m52s`)
- **Release build و smoke testهای کامل `subtool` و `subtool serve`**

> **نکته برای ویندوز:** اجرای `cargo test` و لینک کردن باینری `.exe`/`.dll` با هدف `x86_64-pc-windows-msvc` نیاز به نصب **Desktop development with C++** (برای `link.exe`) دارد. دستورات `cargo clippy` و `cargo check` بدون لینکر نیز اجرا می‌شوند.

---

## مجوز (License)

دوگانه تحت مجوز **MIT** یا **Apache-2.0** به انتخاب شما (ثبت‌شده در `Cargo.toml`).

</div>
