# `subcore` — Next-Generation Subtitle Engine in Rust 1.100.1

یک هسته‌ی فوق‌سریع، مدرن و بدون وابستگی خارجی (Zero-Dependency) به زبان **Rust 1.100.1 (Edition 2024)** که با الهام از تجربیات چندین‌ساله‌ی [Subtitle Edit (`libse`)](https://github.com/SubtitleEdit/subtitleedit) طراحی و از پایه‌ریزی **بهتر** مهندسی شده است.

## چرا از `libse` بهتر است؟

| ویژگی | Subtitle Edit (`libse`) | `subcore` (Rust) |
|---|---|---|
| دقت زمان‌بندی | `double` میلی‌ثانیه (احتمال خطای ممیز شناور در تبدیل FPS) | عدد صحیح `i64` میکروثانیه (**دقت ۱۰۰۰× بیشتر و صفر drift**) |
| نرخ فریم (FPS) | عددی/اعشاری | کسری دقیق (`num / den`) + پشتیبانی کامل **SMPTE Drop-Frame** (`29.97 DF`, `59.94 DF`) |
| مدیریت تگ‌ها و استایل | Regex روی رشته‌های HTML/ASS | **AST ساخت‌یافته (`RichText` / `Span` / `TextStyle`)** با تبدیل دقیق و ایمن |
| فارسی / RTL / BiDi | اضافه‌شده به‌عنوان افزونه روی رشته‌ها | پشتیبانی بومی: تشخیص خودکار **Windows-1256**، تبدیل `ي`/`ك` به `ی`/`ک`، اصلاح نیم‌فاصله (`ZWNJ`)، علائم نگارشی فارسی و حالت‌های `Strip` / `RLE-PDF` / `Isolate` / `RLM` |
| تشخیص فرمت | زنجیرهٔ شرطی | رجیستری امتیازدهی‌شده (Confidence 0–100) + `ParseWarning` با شماره خط |
| کانتینر ویدیو | MKV/MP4/TS | **استخراج بومی بدون FFmpeg از `MKV (EBML)`، `MP4 (tx3g)` و `MPEG-TS / M2TS` + پارسر `Chapters`** (`subcore::containers`) |
| انکودینگ | کدپیج‌های متعدد | UTF-8/BOM, UTF-16 LE/BE (با و بدون BOM), UTF-32, **Win-1250..1256 (فارسی)**, **KOI8-R**, **ISO-8859-1/2** + **CJK شرق آسیا (`Shift_JIS`, `EUC-JP`, `GBK`, `Big5`, `EUC-KR`)** |
| CEA-608 / CEA-708 | Pop-On / Roll-Up / Paint-On + DTVCC | **CEA-608 SCC (هر ۳ حالت)** + **دکودر CEA-708 DTVCC** (`subcore::cea708`) |
| فرمت‌های پخش و وب | 429 فرمت (بسیاری legacy) | **28 کدک کامل** (شامل باینری **EBU STL**, **PAC**, **Cavena 890**, **D-Cinema SMPTE/Interop**, **BDN XML**, **Apple DVD Studio Pro**, **CEA-608 SCC**, **EBU-TT-D / IMSC 1.1**, **Whisper/AWS JSON**, **Wistia JSON**, **F4 Text**, **YouTube Markdown**) |
| Fix Common Errors | 42 فایل قانون | **42 قانون** با **اولویت‌بندی کانونیکال، Dry-Run / Audit Log (`FixChange`)** و طراحی idempotent (شامل `FixMisreadQuotes`، `FixContinuationStyle`، `FixCasing`، `FixAloneLowercaseI`، `FixUnneededSpaces` و `FixHyphensAddDash`) |
| همگام‌سازی (Sync) | Shift و ۲ نقطه | Shift، تبدیل کسری FPS، **رگرسیون خطی چندنقطه‌ای (Least Squares)** و **Shot-Change Snapping** |
| تاریخچه تغییرات | وابسته به UI | `HistoryStack` (Undo/Redo) داخلی در هسته |
| ایمنی و وابستگی | .NET Runtime + ده‌ها پکیج | `#![forbid(unsafe_code)]` و **صفر وابستگی خارجی** (آماده برای CLI، GUI، WASM، Python/C FFI) |

## ساختار Workspace

- `crates/subcore` — کتابخانه‌ی هسته متنی و کانتینر (کاملاً مستقل و بدون وابستگی)
- `crates/subbitmap` — کدک‌های باینری زیرنویس تصویری (**Blu-ray PGS `.sup`** Load+Save، **DVD VobSub `.idx`/`.sub`** Load+Save، **DVB Subtitles ETS 300 743** 2/4/8-bpp، **BDN XML + PNG export**، BT.709 YCbCr، trim، binarization برای OCR و خروجی PNG بدون وابستگی)
- `crates/subtool` — ابزار خط فرمان (الهام‌گرفته از `seconv`)

## فرمت‌های پشتیبانی‌شده (۲۸ کدک کامل Load + Save)

1. **SubRip** (`.srt`) — پارسر مقاوم در برابر فایل‌های ناقص و به‌هم‌ریخته
2. **WebVTT** (`.vtt`) — پشتیبانی از `NOTE`، `STYLE`، `REGION`، تنظیمات cue، تگ `<v Speaker>`، `X-TIMESTAMP-MAP` (HLS/Apple TV) و ادغام اختیاری زمان‌های یکسان
3. **ASS** (`.ass`) — پشتیبانی از ترتیب دلخواه ستون‌های `Format:` و خطوط `Dialogue:`/`Comment:`
4. **SSA** (`.ssa`)
5. **SAMI** (`.smi`, `.sami`) — `<SYNC Start=ms>`، کلاس‌ها و پاک‌سازی `&nbsp;`
6. **YouTube SBV** (`.sbv`)
7. **YouTube SRV3 / YTT** (`.srv3`, `.ytt`) — `<timedtext format="3">` با استایل‌های `<pen>` و `<s>`
8. **Scenarist Closed Caption / CEA-608** (`.scc`) — هر ۳ حالت Pop-On، Roll-Up و Paint-On با parity فرد
9. **EBU STL (Tech 3264)** (`.stl`) — باینری استاندارد پخش اروپا: هدر ۱۰۲۴ بایتی `GSI` و بلوک‌های ۱۲۸ بایتی `TTI`
10. **EBU-TT-D / IMSC 1.1** (`.ebuttd`) — با پشتیبانی خودکار RTL
11. **Screen Electronics PAC** (`.pac`) — کدک باینری پخش (Load + Save)
12. **Cavena 890** (`.890`) — کدک باینری پخش با هدر ۱۲۸ بایتی و رکوردهای ۱۲۸ بایتی (Load + Save)
13. **D-Cinema SMPTE / Interop** (`.dcxml`) — XML سینمای دیجیتال
14. **Blu-ray BDN XML** (`.bdn`) — توصیف‌گر گرافیک PNG برای Blu-ray
15. **Apple DVD Studio Pro** (`.dsp.stl`) — فرمت متنی بدون تداخل با باینری EBU STL
16. **F4 Text** (`.f4`) — مارکرهای زمانی درون‌خطی `#HH:MM:SS-d#`
17. **YouTube Transcript Markdown** (`.md`) — فرمت‌های `**m:ss**` و `- [mm:ss]`
18. **Wistia JSON** (`.wistia.json`)
19. **MicroDVD** (`.sub`) — مبتنی بر فریم با تشخیص خودکار هدر `{1}{1}FPS`
20. **TTML / DFXP** (`.ttml`, `.dfxp`, `.xml`) — با پشتیبانی از `tickRate` و offset time
21. **SubViewer 2.0** (`.sub`)
22. **MPL2** (`.txt`)
23. **TMPlayer** (`.txt`)
24. **LRC Lyrics** (`.lrc`)
25. **CSV Subtitle Table** (`.csv`) — مطابق RFC 4180
26. **Whisper / AWS Transcribe JSON** (`.whisper`)
27. **SubCore JSON** (`.subjson`, `.json`) — فرمت داخلی lossless با حفظ میکروثانیه و metadata
28. **Plain Text** (`.txt`)

## ماژول‌های تکمیلی (بخش A)
- **دکودر `CEA-708 DTVCC`** (`subcore::cea708`): استخراج `service_block` و رمزگشایی پنجره‌ها، `SPA` (ایتالیک/زیرخط)، `CR` و کاراکترهای `G0`/`G1`
- **دماکسر `MPEG-TS (188) / M2TS (192)`** (`subcore::containers::ts`): کشف ترک‌های زیرنویس از `PAT → PMT` و استخراج بسته‌های `PES` همراه با `PTS` ۳۳ بیتی
- **پارسر و فرمت‌کننده `Chapters`** (`subcore::containers::chapters`): پشتیبانی از `OGM`، `Matroska XML` و `YouTube` + تبدیل به `Subtitle`

## استفاده از `subtool`

```powershell
cargo run -p subtool -- formats
cargo run -p subtool -- info movie.srt
cargo run -p subtool -- convert movie.sub movie.srt --fps 23.976
cargo run -p subtool -- fix movie.fa.srt fixed.fa.srt --rules all --bidi rle
cargo run -p subtool -- qc fixed.fa.srt --profile netflix-fa
cargo run -p subtool -- sync movie.srt synced.srt --point 00:01:00,000=00:01:02,500 --point 01:00:00,000=01:00:05,200
cargo run -p subtool -- merge-bilingual en.srt fa.srt dual.srt --color #FFFF00
cargo run -p subtool -- replace movie.srt out.srt "old" "new" --whole-word
```

## بررسی و تست

```powershell
cargo clippy --workspace --all-targets
cargo test --workspace
```

> **نکته برای ویندوز:** اجرای `cargo test` و تولید باینری `.exe` با هدف `x86_64-pc-windows-msvc` نیاز به نصب **Desktop development with C++** در Visual Studio 2022 Installer (یا Build Tools for Visual Studio) دارد تا `link.exe` در دسترس باشد.
