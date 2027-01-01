//! Deterministic **Xoshiro256\*\*** PRNG and structure-aware adversarial generators/mutators.
//!
//! Zero external dependencies; given the exact `(seed, iteration)`, every single generated
//! input is 100% reproducible across Windows, Linux, and macOS!

use subcore::{Cue, StyleDef, Subtitle, Timestamp};

/// Fast, statistically strong deterministic PRNG (`Xoshiro256**`, seeded via `SplitMix64`).
#[derive(Debug, Clone)]
pub struct Rng {
    s: [u64; 4],
}

impl Rng {
    /// Seeds a new generator from an arbitrary 64-bit seed.
    pub fn new(mut seed: u64) -> Self {
        let mut splitmix = || -> u64 {
            seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = seed;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        Self {
            s: [splitmix(), splitmix(), splitmix(), splitmix()],
        }
    }

    /// Derives an independent child stream for `(suite_index, iteration)` so every single
    /// iteration can be replayed directly without re-running prior iterations!
    pub fn derive(base_seed: u64, suite_index: u64, iteration: u64) -> Self {
        let mixed = base_seed
            ^ suite_index.wrapping_mul(0xD1B5_4A32_D192_ED03)
            ^ iteration.wrapping_mul(0x94D0_49BB_1331_11EB);
        Self::new(mixed)
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let result = (self.s[1].wrapping_mul(5)).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        result
    }

    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    #[inline]
    pub fn next_u8(&mut self) -> u8 {
        (self.next_u64() >> 56) as u8
    }

    #[inline]
    pub fn gen_bool(&mut self, numerator: u32, denominator: u32) -> bool {
        self.gen_range_usize(denominator as usize) < numerator as usize
    }

    #[inline]
    pub fn gen_range_usize(&mut self, upper_exclusive: usize) -> usize {
        if upper_exclusive <= 1 {
            return 0;
        }
        (self.next_u64() as usize) % upper_exclusive
    }

    #[inline]
    pub fn gen_range_i64(&mut self, low: i64, high_inclusive: i64) -> i64 {
        if low >= high_inclusive {
            return low;
        }
        let span = (high_inclusive as i128 - low as i128 + 1) as u128;
        let off = (self.next_u64() as u128) % span;
        (low as i128 + off as i128) as i64
    }

    #[inline]
    pub fn gen_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64)
    }

    pub fn pick<'a, T>(&mut self, slice: &'a [T]) -> &'a T {
        &slice[self.gen_range_usize(slice.len())]
    }

    /// Generates arbitrary random bytes (including empty, NULs, invalid UTF-8, and boundary lengths).
    pub fn random_bytes(&mut self, max_len: usize) -> Vec<u8> {
        let len = match self.gen_range_usize(10) {
            0 => 0,
            1 => 1,
            2 => self.gen_range_usize(16),
            _ => self.gen_range_usize(max_len.max(1)),
        };
        let mut buf = vec![0u8; len];
        for b in &mut buf {
            *b = self.next_u8();
        }
        buf
    }

    /// Structure-aware binary mutator: takes a valid seed payload and applies brutal bit-flips,
    /// truncation, length-field corruption (`0`, `0xFF`, `0xFFFF`, `0xFFFFFFFF`), splicing, and repeats!
    pub fn mutate_bytes(&mut self, seed: &[u8], max_len: usize) -> Vec<u8> {
        let mut out = seed.to_vec();
        let ops = 1 + self.gen_range_usize(6);
        for _ in 0..ops {
            match self.gen_range_usize(9) {
                // Bit flip
                0 if !out.is_empty() => {
                    let idx = self.gen_range_usize(out.len());
                    let bit = self.gen_range_usize(8);
                    out[idx] ^= 1u8 << bit;
                }
                // Interesting byte overwrite
                1 if !out.is_empty() => {
                    let idx = self.gen_range_usize(out.len());
                    out[idx] = *self.pick(&[0x00, 0x01, 0x02, 0x7F, 0x80, 0xFE, 0xFF]);
                }
                // Interesting u16 big/little endian overwrite (breaks length fields!)
                2 if out.len() >= 2 => {
                    let idx = self.gen_range_usize(out.len() - 1);
                    let val: u16 = *self.pick(&[0, 1, 2, 0x7FFF, 0x8000, 0xFFFE, 0xFFFF]);
                    let bytes = if self.gen_bool(1, 2) {
                        val.to_be_bytes()
                    } else {
                        val.to_le_bytes()
                    };
                    out[idx..idx + 2].copy_from_slice(&bytes);
                }
                // Interesting u32 overwrite (tests OOM / integer overflow defenses!)
                3 if out.len() >= 4 => {
                    let idx = self.gen_range_usize(out.len() - 3);
                    let val: u32 = *self.pick(&[
                        0,
                        1,
                        0x7FFF_FFFF,
                        0x8000_0000,
                        0xFFFF_FFFE,
                        0xFFFF_FFFF,
                    ]);
                    let bytes = if self.gen_bool(1, 2) {
                        val.to_be_bytes()
                    } else {
                        val.to_le_bytes()
                    };
                    out[idx..idx + 4].copy_from_slice(&bytes);
                }
                // Truncate at arbitrary byte boundary
                4 if !out.is_empty() => {
                    let cut = self.gen_range_usize(out.len());
                    out.truncate(cut);
                }
                // Delete slice
                5 if out.len() >= 2 => {
                    let a = self.gen_range_usize(out.len());
                    let b = (a + 1 + self.gen_range_usize(32)).min(out.len());
                    out.drain(a..b);
                }
                // Insert random chunk
                6 if out.len() < max_len => {
                    let pos = self.gen_range_usize(out.len() + 1);
                    let ins_len = 1 + self.gen_range_usize(24.min(max_len - out.len()));
                    let extra: Vec<u8> = (0..ins_len).map(|_| self.next_u8()).collect();
                    out.splice(pos..pos, extra);
                }
                // Duplicate internal chunk (tests loop / repeat handling)
                7 if !out.is_empty() && out.len() < max_len => {
                    let a = self.gen_range_usize(out.len());
                    let b = (a + 1 + self.gen_range_usize(32)).min(out.len());
                    let chunk = out[a..b].to_vec();
                    let pos = self.gen_range_usize(out.len() + 1);
                    if out.len() + chunk.len() <= max_len {
                        out.splice(pos..pos, chunk);
                    }
                }
                // Zero-fill range
                _ if !out.is_empty() => {
                    let a = self.gen_range_usize(out.len());
                    let b = (a + 1 + self.gen_range_usize(16)).min(out.len());
                    for byte in &mut out[a..b] {
                        *byte = 0;
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Generates nasty mixed Unicode / HTML / ASS / Persian / CJK / BiDi / Emoji text strings
    /// specifically crafted to trigger char-boundary panics, unbalanced tags, and edge cases!
    pub fn adversarial_text(&mut self, max_tokens: usize) -> String {
        const TOKENS: &[&str] = &[
            "Hello", "world", "l'm", "heIIo", "teh", "corne", "tirne", "vvorld", "TlME", "WElCOME",
            "w0rld", "1080p", "H264", "MP4", "iPhone", "Dr.", "Mr.", "New York", "III", "IV",
            "سلام", "دنیا", "مي خواهم", "نمي دانم", "میخواهم", "میدان", "میگو", "ماه می است",
            "کتاب های", "بزرگ تر", "رفته ام", "رفته است", "بی تو", "بی شک", "هیچ کس", "هم زمان",
            "\u{FEB3}\u{FEFC}\u{FEE1}", "خـیـلـی", "ھم", "خانۀ", "۱۲۳", "1404", "،", "؟", "؛",
            "日本語", "カタカナ", "한국어", "中文測試", "ไม่รู้", "café", "naïve", "ÄÖÜß", "♪",
            "🔥", "👨‍👩‍👧‍👦", "<i>", "</i>", "<b>", "</b>", "<u>", "</u>", "<font color=\"#FF8822\" size=\"24\">",
            "</font>", "<invalid", "< b >", "x < y", "a > b", "{\\an8}", "{\\i1}", "{\\i0}",
            "{\\b1}", "{\\r}", "{\\pos(100,200)}", "{\\pos(-10.5,99999.9)}", "{\\fs30}",
            "{\\fs+20}", "{\\fs0}", "{\\fsabc}", "{\\t(0,500,\\fs10)}", "{\\clip(0,0,100,100)}",
            "{\\iclip(m 0 0 l 100 0 100 100)}", "{\\p1}m 0 0 l 50 50{\\p0}", "{\\kf50}",
            "{TL note}", "{note\\i1}", "{unclosed", "}", "\\N", "\\n", "\\h", "\n", "\r\n",
            " ", "  ", "\t", "\u{200C}", "\u{200C}\u{200C}", "\u{200F}", "\u{200E}", "\u{202B}",
            "\u{202C}", "\u{2067}", "\u{2069}", "\u{064B}", "\u{0301}", "https://example.com/a,b?x=1",
            "www.test.org/x?y=2", "\"quoted\"", "'teh'", "[music]", "(laughs)", "JOHN:", "- ",
            "--", "...", "..", "!", "?", ",", ".", ":", ";", "|", "\u{FB01}", "\u{FB02}", "999999999999",
        ];
        let count = self.gen_range_usize(max_tokens.max(1));
        let mut out = String::new();
        for i in 0..count {
            if i > 0 && self.gen_bool(2, 3) {
                out.push(' ');
            }
            out.push_str(self.pick(TOKENS));
        }
        out
    }

    /// Generates a synthetic adversarial [`Subtitle`] with mixed scripts, edge-case timestamps,
    /// comments, bookmarks, actors, styles, and overlaps.
    pub fn adversarial_subtitle(&mut self, max_cues: usize) -> Subtitle {
        let mut sub = Subtitle::new();
        sub.metadata.insert("PlayResX".into(), "1920".into());
        sub.metadata.insert("PlayResY".into(), "1080".into());
        sub.styles.push(StyleDef::default());
        if self.gen_bool(1, 2) {
            sub.styles.push(StyleDef {
                name: "Sign".into(),
                font_size: 64,
                alignment: 8,
                ..StyleDef::default()
            });
        }

        let n = self.gen_range_usize(max_cues.max(1));
        let mut t_ms = self.gen_range_i64(0, 5_000);
        for i in 0..n {
            let dur = match self.gen_range_usize(12) {
                0 => 0,                                  // zero-duration
                1 => -500,                               // inverted
                2 => 100,                                // ultra-short
                3 => 25_000,                             // ultra-long
                _ => self.gen_range_i64(500, 5_000),
            };
            let start = Timestamp::from_millis(t_ms);
            let end = Timestamp::from_millis(t_ms + dur);
            let text = self.adversarial_text(14);
            let mut cue = Cue::new(i + 1, start, end, text);
            cue.id = sub.alloc_id();
            if self.gen_bool(1, 5) {
                cue.is_comment = true;
            }
            if self.gen_bool(1, 4) {
                cue.bookmark = Some(if self.gen_bool(1, 2) {
                    String::new()
                } else {
                    format!("note-{i}")
                });
            }
            if self.gen_bool(1, 3) {
                cue.style = Some((*self.pick(&["Default", "Sign", "Unknown"])).into());
            }
            if self.gen_bool(1, 3) {
                cue.actor = Some((*self.pick(&["Alice", "Bob", "علی", ""])).into());
            }
            sub.cues.push(cue);
            // Sometimes overlap, sometimes gap
            let step = if self.gen_bool(1, 5) {
                self.gen_range_i64(-800, 500)
            } else {
                dur.max(200) + self.gen_range_i64(0, 1_500)
            };
            t_ms = (t_ms + step).max(0);
        }
        sub
    }
}

/// Formats a byte buffer safely as a compact hex/UTF-8 preview for bug reports.
pub fn format_reproducer_bytes(bytes: &[u8]) -> String {
    let cap = bytes.len().min(96);
    let hex: String = bytes[..cap]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join("");
    if bytes.len() > cap {
        format!("len={} hex={hex}...(truncated)", bytes.len())
    } else {
        format!("len={} hex={hex}", bytes.len())
    }
}

/// Truncates a string safely on a UTF-8 char boundary for concise bug logs.
pub fn truncate_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...(len={})", &s[..end], s.len())
}
