<div dir="rtl">

# گزارش کامل باگ‌ها و مقاوم‌سازی امنیتی `SE-Core`

[English](BUGFIXES.md) · [فارسی](BUGFIXES.fa.md) · [راهنمای فارسی (README)](../README.fa.md) · [شبیه‌ساز ۲۰ شارده](../simulator/README.md)

این سند شرح فنی، ریشه‌ای و دقیق تمام باگ‌های امنیتی، پایداری، Idempotency و منطقی کشف و برطرف‌شده در `SE-Core` است — به‌ویژه **۱۳ باگ واقعی** که توسط شبیه‌ساز خصمانه ۲۰ ورکر در حالت `EXTREME` (**۸۴۸٬۹۵۳ کیس**) برای نسخه **`v0.1.3`** شکار شدند، به‌علاوه اصلاحات `v0.1.2` و ممیزی عمیق ۳۴ باگ در `v0.1.1`.

تمام باگ‌های زیر با تست رگرسیون دائمی در [`crates/subcore/tests/simulator_regressions.rs`](../crates/subcore/tests/simulator_regressions.rs)، [`crates/subbitmap/tests/dos_guard_tests.rs`](../crates/subbitmap/tests/dos_guard_tests.rs) و [`crates/subcore/tests/audit_v011_tests.rs`](../crates/subcore/tests/audit_v011_tests.rs) قفل شده‌اند تا هیچ‌گاه بازنگردند.

---

## نسخه `v0.1.3` — شکار زنده باگ روی ۲۰ ورکر هم‌زمان (۱۳ باگ واقعی)

برای به چالش کشیدن تمام زیرسیستم‌های `subcore`، `subbitmap` و `subffi` فراتر از تست‌های واحد معمولی، شبیه‌ساز بدون وابستگی و دترمینستیک [`se-sim`](../simulator) در ۲۰ شارد مستقل ساخته و روی **۲۰ ورکر هم‌زمان Ubuntu 26.04 در GitHub Actions** (`.github/workflows/simulator.yml`) اجرا شد. طی ۵ دور شکار پیوسته تا حالت `intensity=extreme` (**۸۴۸٬۹۵۳ کیس خصمانه** + فیلم استقامتی ۵۰٬۰۰۰ کیویی + تبدیل گروهی ۶۰ فایل خراب/سالم)، **۱۳ باگ واقعی** از جمله یک **بمب امنیتی DoS/OOM ۴.۲۹ گیگابایتی** با احتمال وقوع ۱ در ۲۰۰٬۰۰۰ استخراج و ریشه‌کن شد.

### جدول خلاصه باگ‌های `v0.1.3`

| # | شدت | بخش | شارد کاشف | شرح کوتاه | کامیت |
| :-: | :---: | :--- | :--- | :--- | :---: |
| **۱** | **بحرانی (امنیتی / DoS)** | `subbitmap::pgs`، `subbitmap::dvbsub` | `s17_bitmap_codecs` (تکرار `20605`) | فایل ۲۱۲ بایتی PGS/DVB با ابعاد `65535×65535` باعث تخصیص **۴.۲۹ گیگابایت** رم (`2.91s` فریز) + تقسیم بر صفر در `width == 0` می‌شد | `3146c69` |
| **۲** | **بالا (خرابی داده)** | `subcore::selection` | `s09_selection_history` (تکرار `1`) | `apply_fixes_selected` شماره واقعی کیوهای سند را با شماره‌های محلی `1..K` بازنویسی می‌کرد | `f5a36ef` |
| **۳** | **بالا (خرابی ASS)** | `subcore::fix` | `s06_fix_idempotency` (تکرار `7864`) | `fix_ocr_errors` دستور وکتور `l` در نقاشی‌های ASS (`{\p1}m 0 0 l 50 50{\p0}`) را به `I` تغییر می‌داد | `dd0936d` |
| **۴** | **بالا (رشد بی‌نهایت)** | `subcore::fix`، `subcore::autobreak` | `s06_fix_idempotency` (تکرار `252`) | `FixHyphensAddDash` کاراکترهای BiDi ابتدای خط (`\u{2067}`، `\u{200f}`) را نادیده نمی‌گرفت و روی دیالوگ فارسی مدام `- - - ` اضافه می‌کرد | `f5a36ef` |
| **۵** | **بالا (نوسان بی‌نهایت)** | `subcore::fix` | `s06_fix_idempotency` (تکرار `1`) | نوسان پینگ‌پنگی بین `FixShortDisplayTimes` و `FixOverlappingTimecodes` در کیوهای هم‌زمان یا با فاصله کمتر از `min_gap_ms` | `38ef162` |
| **۶** | **بالا (خرابی URL)** | `subcore::persian` | `s12_persian_rtl` (تکرار `11242`، `22859`) | تبدیل عدد فارسی به لاتین (`۱۲۳https://...` → `123https://...`) محافظ URL را در پاس دوم از کار می‌انداخت و `,` و `?` داخل لینک را خراب می‌کرد | `3146c69` |
| **۷** | **متوسط (ادغام آبشاری)** | `subcore::fix` | `s06_fix_idempotency` (تکرار `456`، `600`) | `FixLongLines` خطوط کوتاه دوخطیِ ادغام‌شده توسط `FixShortLines` را دوباره یک‌خطی می‌کرد و باعث بلعیدن آبشاری کیوها می‌شد | `f5a36ef` |
| **۸** | **متوسط (نوسان بی‌نهایت)** | `subcore::fix` | `s06_fix_idempotency` (تکرار `164`، `2668`) | `FixUnneededPeriods` یک نقطه از `؟...` و `،...` می‌برید (`؟..`) و با `FixEllipses` وارد چرخه بی‌نهایت می‌شد | `f5a36ef` |
| **۹** | **متوسط (نوسان بی‌نهایت)** | `subcore::fix` | `s06_fix_idempotency` (تکرار `14820`، `18764`) | نوسان بی‌نهایت `FixUnneededSpaces` (`- </b>` → `-</b>`) و `FixDialogueHyphens` (`-</b>` → `- </b>`) | `3146c69` |
| **۱۰** | **متوسط (Idempotency)** | `subcore::persian` | `s12_persian_rtl` (۷۰ مورد) | فاصله‌های متعدد پیش از علائم (`   ؟`) یا پیش از افعال نیم‌فاصلی (`می   خواهم`) در پاس اول کامل پاک نمی‌شدند | `38ef162` |
| **۱۱** | **متوسط (نوسان زمانی)** | `subcore::fix` | `s06_fix_idempotency` (ممیزی) | `FixShortGaps` کیو را فراتر از `max_duration_ms` می‌کشید و با `FixLongDisplayTimes` نوسان می‌کرد | `38ef162` |
| **۱۲** | **متوسط (قالب دیالوگ)** | `subcore::fix`، `subcore::persian` | `s06_fix_idempotency` (تکرار `1520`، `4356`) | `FixSpacesAroundPunctuation` و `fix_persian_spacing` فاصله خط‌تیره دیالوگ ابتدای خط (`- ؟`) را حذف و به `-؟` تبدیل می‌کردند | `a2701bb`، `3d3bd1d` |
| **۱۳** | **متوسط (BiDi و اولویت)** | `subcore::fix` | `s06_fix_idempotency` (تکرار `992`، `7428`، `7952`) | افزودن ۶ نقطه (`......`) در `FixContinuationStyle` پشت اعراب/BiDi، افزودن نقطه بعد از `{\i0}\u{202c}` در `FixMissingPeriods` و بهینه‌سازی ترتیب ۴۲ قانون | `a2701bb`، `dd0936d` |

---

### تشریح ریشه‌ای تک‌تک باگ‌های `v0.1.3`

#### باگ ۱ — بمب امنیتی DoS/OOM چهار و سه‌دهم گیگابایتی در دکودرهای PGS و DVBSub (**بحرانی**)
- **محل:** `crates/subbitmap/src/pgs.rs` (`parse_pgs`، `decode_pgs_rle`) و `crates/subbitmap/src/dvbsub.rs` (`decode_dvbsub_segments`)
- **کشف:** شارد `s17_bitmap_codecs` در حالت `EXTREME` تکرار `20605` (Seed: `0x5ec0de20270101`) توسط اوراکل سقف زمان (`< 150 ms`) با ثبت `PGS fuzz took 2908ms` روی فایل ۲۱۲ بایتی.
- **علت ریشه‌ای:** هر دو دکودر PGS و DVBSub مقادیر ۱۶ بیتی `width` و `height` را مستقیماً از بایت‌های نامعتبر فایل خوانده و بدون سقف ایمن `width * height` بایت حافظه (`Vec::with_capacity` و سپس `resize(total, 0)`) تخصیص می‌دادند. فایل دستکاری‌شده ۲۱۲ بایتی با `0xFFFF × 0xFFFF` باعث تخصیص **۴.۲۹ گیگابایت رم** و قفل شدن ۲.۹ ثانیه‌ای می‌شد. همچنین در `decode_pgs_rle` هنگام رسیدن به کد پایان خط (`0x00 0x00`) اگر `width == 0` بود، عملیات `pixels.len() % 0` باعث Panic می‌شد.
- **اثر:** کرش فوری (OOM Kill) در اندروید، دستگاه‌های ۳۲ بیتی و WebAssembly یا حمله DoS روی سرور تنها با یک فایل زیرنویس ۲۱۲ بایتی.
- **راه‌حل (`3146c69`):** اعمال سقف ایمن 8K UHD (`MAX_DIM = 8192` و `MAX_PIXELS = 33_554_432` معادل ۳۲ مگابایت) با ضرب اشباعی (`saturating_mul`) و گارد صریح `width == 0 || height == 0` در هر دو ماژول `pgs.rs` و `dvbsub.rs`.
- **نتیجه اندازه‌گیری‌شده:** کندترین کیس در ۷۷٬۵۰۰ تست شارد `s17_bitmap_codecs` از **`2,908.65 ms`** به **`1.26 ms`** کاهش یافت (**۲٬۳۰۰ برابر سریع‌تر**).
- **تست رگرسیون:** `regression_pgs_huge_dimensions_dos_bomb_rejected_instantly` در [`crates/subbitmap/tests/dos_guard_tests.rs`](../crates/subbitmap/tests/dos_guard_tests.rs).

#### باگ ۲ — خراب‌شدن شماره کیوها در `apply_fixes_selected` (**بالا**)
- **محل:** `crates/subcore/src/selection.rs` (`apply_fixes_selected`)
- **کشف:** شارد `s09_selection_history` در جلسه `1` (`cue numbering broken after op 12: idx=1 has number=1`).
- **علت ریشه‌ای:** تابع `apply_fixes_selected` کیوهای انتخاب‌شده را در یک `Subtitle` موقت کپی کرده، `apply_fixes` را اجرا (که کیوهای زیرمجموعه را از `1` تا `K` شماره‌گذاری مجدد می‌کرد) و نتیجه را به سند اصلی برمی‌گرداند؛ اما با وجود بازیابی `updated.id`، بازیابی `updated.number = sub.cues[orig_i].number` فراموش شده بود.
- **راه‌حل (`f5a36ef`):** حفظ و بازیابی دقیق `cue.number` اصلی هنگام بازنویسی کیوها در سند.
- **تست رگرسیون:** `regression_apply_fixes_selected_preserves_document_cue_numbers`.

#### باگ ۳ — خراب‌شدن دستور نقاشی وکتور ASS در `fix_ocr_errors` (**بالا**)
- **محل:** `crates/subcore/src/fix.rs` (`fix_ocr_errors`)
- **کشف:** شارد `s06_fix_idempotency` در تکرار `7864` (`{\p1}m 0 0 l 50 50{\p0}` → `{\p1}m 0 0 I 50 50{\p0}`).
- **علت ریشه‌ای:** تابع `fix_ocr_errors` بدون تشخیص بلوک‌های `{...}`، تگ‌های `<...>` و ناحیه نقاشی وکتور ASS (`\p1..9` تا `\p0`)، حرف مستقل `l` (دستور رسم خط `line-to`) را با خطای OCR اشتباه گرفته و به `I` تبدیل می‌کرد.
- **راه‌حل (`dd0936d`):** بازنویسی `fix_ocr_errors` به اسکنر آگاه از تگ و وضعیت `\p1..9`/`\p0` که تمام تگ‌ها و مختصات وکتور را دست‌نخورده حفظ می‌کند.
- **تست رگرسیون:** `regression_ocr_fix_preserves_ass_vector_drawing_commands`.

#### باگ ۴ — تکرار بی‌نهایت خط‌تیره دیالوگ پشت کاراکترهای BiDi (**بالا**)
- **محل:** `crates/subcore/src/fix.rs` (`fix_hyphens_add_dash`، `fix_short_lines`) و `crates/subcore/src/autobreak.rs` (`auto_break_line`)
- **کشف:** شارد `s06_fix_idempotency` در تکرارهای `252`، `444`، `1080`.
- **علت ریشه‌ای:** پس از اینکه `FixRtlBiDi` کاراکترهای نامرئی `\u{2067}`، `\u{202B}` یا `\u{200F}` را به ابتدای خط دیالوگ فارسی (`- سلام`) اضافه می‌کرد، در پاس بعدی `fix_hyphens_add_dash` به‌جای `-` کاراکتر BiDi می‌دید و دوباره `- ` اضافه می‌کرد (`- - - سلام`). همچنین `auto_break_line` دیالوگ‌های دارای BiDi را به‌عنوان دیالوگ تشخیص نمی‌داد.
- **راه‌حل (`f5a36ef`):** نادیده گرفتن کاراکترهای کنترلی BiDi ابتدای خط (`strip_leading_bidi_and_ws`) در هر سه تابع و حفظ تمیز BiDi بیرون از خط‌تیره.
- **تست رگرسیون:** `regression_unneeded_periods_preserves_ellipsis_and_add_dash_ignores_bidi`.

#### باگ ۵ — نوسان بی‌نهایت بین `FixShortDisplayTimes` و `FixOverlappingTimecodes` (**بالا**)
- **محل:** `crates/subcore/src/fix.rs` (`fix_short_durations`)
- **کشف:** شارد `s06_fix_idempotency` در تکرار `1` (`"00:00:29,238" -> "00:00:30,237"`).
- **علت ریشه‌ای:** وقتی کیوی بعدی هم‌زمان با کیوی فعلی یا در فاصله کمتر از `min_gap_ms` شروع می‌شد (`cap <= start`)، شرط `if cap > start && desired_end > cap` غلط می‌شد و `fix_short_durations` بدون سقف، زمان پایان را تا `start + min_dur` جلو می‌برد (تداخل با کیو بعدی) و بلافاصله `fix_overlaps` آن را به ۱ میلی‌ثانیه برمی‌گرداند.
- **راه‌حل (`38ef162`):** در حالت `cap <= sub.cues[i].start` چون هیچ فضای غیرهم‌پوشانی وجود ندارد، افزایش مدت نمایش رد (`continue`) می‌شود.
- **تست رگرسیون:** `regression_fix_short_duration_and_overlap_reaches_fixed_point`.

#### باگ ۶ — خراب‌شدن URL چسبیده به عدد فارسی پس از تبدیل به لاتین (**بالا**)
- **محل:** `crates/subcore/src/persian.rs` (`split_protected_pieces`)
- **کشف:** شارد `s12_persian_rtl` در حالت `EXTREME` تکرارهای `11242` و `22859` (`۱۲۳https://example.com/a,b?x=1` و `۱۲۳www.test.org/x?y=2`).
- **علت ریشه‌ای:** شرط تشخیص URL (`!bytes[i - 1].is_ascii_alphanumeric()`) در پاس اول پشت عدد فارسی `۳` درست بود (بایت غیرASCII) و لینک را محافظت می‌کرد و `۱۲۳` را به `123` تبدیل می‌کرد؛ اما در پاس دوم پشت کاراکتر ASCII `'3'` شرط غلط می‌شد، لینک را متن معمولی می‌پنداشت و `,` و `?` داخل آدرس را به `، ` و `؟ ` تبدیل می‌کرد!
- **راه‌حل (`3146c69`):** محدود کردن گارد کاراکتر قبلی به `!bytes[i - 1].is_ascii_alphabetic()` تا ارقام (فارسی یا انگلیسی) هیچ‌گاه تشخیص URL را غیرفعال نکنند.
- **تست رگرسیون:** `regression_persian_url_after_digits_and_dialogue_closing_tag_idempotent`.

#### باگ ۷ — بازکردن ناخواسته خطوط ادغام‌شده `FixShortLines` توسط `FixLongLines` (**متوسط**)
- **محل:** `crates/subcore/src/fix.rs` (`FixRule::FixLongLines`)
- **علت ریشه‌ای:** `FixLongLines` تابع `auto_break_line` را حتی روی کیوهای کوتاهِ دوخطی صدا می‌زد که باعث یک‌خطی شدن دوباره کیوهای ادغام‌شده توسط `FixShortLines` و ادغام زنجیره‌ای کیوهای بعدی می‌شد.
- **راه‌حل (`f5a36ef`):** اجرای `auto_break_line` در `FixLongLines` تنها زمانی که دست‌کم یک خط کیو از `opts.max_line_length` طولانی‌تر باشد.

#### باگ ۸ — نوسان بی‌نهایت `FixUnneededPeriods` با `FixEllipses` (**متوسط**)
- **محل:** `crates/subcore/src/fix.rs` (`fix_unneeded_periods`)
- **علت ریشه‌ای:** جایگزینی ساده `.replace("؟.", "؟")` یک نقطه از سه‌نقطه `؟...` و `،...` می‌برید (`؟..`) و در پاس بعدی `FixEllipses` آن را دوباره به `؟...` برمی‌گرداند.
- **راه‌حل (`f5a36ef`):** حذف تک‌نقطه اضافه پس از `!`، `?`، `؟`، `,`، `،` تنها زمانی که کاراکتر بعدی نقطه نباشد.

#### باگ ۹ — نوسان بی‌نهایت `FixUnneededSpaces` و `FixDialogueHyphens` روی تگ بسته (**متوسط**)
- **محل:** `crates/subcore/src/fix.rs` (`fix_dialogue_hyphens`)
- **علت ریشه‌ای:** `FixUnneededSpaces` فاصله قبل از تگ بسته (`- </b>` → `-</b>`) را حذف می‌کرد و `FixDialogueHyphens` با دیدن `<` دوباره فاصله را برمی‌گرداند (`-</b>` → `- </b>`).
- **راه‌حل (`3146c69`):** درج فاصله پس از `-` تنها پیش از تگ‌های باز (`<` و نه `</`).

#### باگ ۱۰ — نقض Idempotency در فاصله‌های متعدد فارسی و افعال نیم‌فاصلی (**متوسط**)
- **محل:** `crates/subcore/src/persian.rs` (`fix_persian_spacing`، `normalize_persian_line`)
- **علت ریشه‌ای:** `fix_persian_spacing` تنها کاراکتر `i + 1` را می‌دید؛ پس در `ماه می است   ؟` فاصله اول بعد از خود یک فاصله دیگر می‌دید و باقی می‌ماند تا در پاس دوم پاک شود. همچنین فاصله‌های متعدد بین `می   خواهم` بعد از مرحله نیم‌فاصله جمع می‌شدند.
- **راه‌حل (`38ef162`):** جمع کردن فاصله‌های تکراری پیش از مرحله نیم‌فاصله و مصرف کامل رشته فاصله‌های پیوسته پیش از بررسی علامت نگارشی بعدی.

#### باگ ۱۱ — نوسان `FixShortGaps` با `FixLongDisplayTimes` (**متوسط**)
- **محل:** `crates/subcore/src/fix.rs` (`fix_short_gaps`)
- **راه‌حل (`38ef162`):** ارسال `opts.max_duration_ms` به `fix_short_gaps` و جلوگیری از کشیدن `cue.end` فراتر از حداکثر مدت نمایش.

#### باگ ۱۲ — حذف فاصله خط‌تیره دیالوگ پیش از علامت نگارشی (`- ؟` → `-؟`) (**متوسط**)
- **محل:** `crates/subcore/src/fix.rs` (`fix_punctuation_spaces`) و `crates/subcore/src/persian.rs` (`fix_persian_spacing`)
- **راه‌حل (`a2701bb`، `3d3bd1d`):** محافظت از فاصله بلافاصله پس از خط‌تیره دیالوگ ابتدای خط (`-`، `–`، `—`).

#### باگ ۱۳ — شش‌نقطه شدن `FixContinuationStyle`، نقطه بعد از `{\i0}\u{202c}` و بهینه‌سازی اولویت ۴۲ قانون (**متوسط**)
- **محل:** `crates/subcore/src/fix.rs` (`fix_continuation_style`، `fix_missing_periods`، `FixRule::priority`)
- **راه‌حل (`a2701bb`، `dd0936d`):** نادیده گرفتن اعراب و کاراکترهای BiDi انتهایی در `fix_continuation_style`، عدم افزودن نقطه پس از تگ‌های بسته `>`/`}` و کنترل‌های BiDi در `fix_missing_periods`، و مرتب‌سازی بهینه اولویت قوانین برای همگرایی سریع.

---

### نتایج تایید نهایی روی ۲۰ ورکر در حالت `EXTREME` (`v0.1.3`)

اجرای زنده [`#53128296689`](https://github.com/ImNickFery/SE-Core/actions/runs/53128296689) (`intensity=extreme`، `seed=0x5EC0DE20270101`، Ubuntu 26.04، Rust `1.101.0`، زمان واقعی اجرا `1m52s`):
- **شاردهای گزارش‌شده:** `20 / 20` (**۱۰۰٪ موفق**)
- **کل کیس‌های خصمانه اجراشده:** **`848,953`**
- **مجموع زمان CPU:** `85.39s`
- **باگ / Panic / ReDoS / OOM:** **`0`**

---

## اصلاحات نسخه `v0.1.2`

| بخش | کامیت | شرح |
| :--- | :---: | :--- |
| `subcore::ocr_fix` | `afdc3cb` | حفظ حرف کوچک `'l'` هنگام اصلاح اشتباه OCR حرف `'I'` به‌جای `'l'` در ابتدای کلمه (`a Iittle` → `a little`). |
| `subcore::persian` | `7a18d95` | محافظت از برش `&line[i..]` روی مرز ASCII (`h`/`w`) برای جلوگیری از Panic مرز کاراکتر UTF-8 در تشخیص URL. |
| `subcore::regex` | `c167ebc` | ادامه پیمایش موقعیت‌های بعدی هنگام شکست anchor یا lookaround در موقعیت فعلی موتور PikeVM. |
| `subcore::merge`، `itt` | `137c3aa` | نادیده گرفتن اعراب‌های انتهایی در بررسی ادامه جمله و اولویت‌دهی تشخیص Apple iTT بر TTML عمومی. |
| `subcore::text_length` | `9495fe9` | محاسبه کاتاکانای تمام‌عرض (`U+30A0..=U+30FF`) در عرض دوبرابر CJK. |

---

## ممیزی عمیق نسخه `v0.1.1` (اصلاح ۳۴ باگ)

در کامیت `bfa9e33` (قفل‌شده با تست‌های [`crates/subcore/tests/audit_v011_tests.rs`](../crates/subcore/tests/audit_v011_tests.rs)) طی بررسی جامع `subcore`، `subbitmap` و `subffi` تعداد **۳۴ باگ** شامل بررسی مرز بافر و سرریز عدد صحیح در دماکسرها و فرمت‌های باینری، موارد لبه‌ای SRT/WebVTT/ASS/CEA-608/708/CJK، و گارد اشاره‌گر `NULL` و UTF-8 نامعتبر در `subffi` و `SessionHost` برطرف شد.

</div>
