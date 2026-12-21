//! Scenarist Closed Caption (`.scc`) / CEA-608 broadcast codec.
//!
//! Supports:
//! - `Scenarist_SCC V1.0` header
//! - SMPTE 29.97 DF (`HH:MM:SS;FF`) and NDF (`HH:MM:SS:FF`) timecodes
//! - Odd-parity CEA-608 byte pair encoding & decoding
//! - Pop-On caption commands (`RCL 9420`, `EOC 942F`, `EDM 942C`, `ENM 942E`)
//! - Preamble Address Codes (PAC) for row positioning (rows 1–15)
//! - Mid-row italic toggle (`912E` on / `9120` off)
//! - Duplicate control-pair suppression per CEA-608 spec

use super::SubtitleFormat;
use crate::error::{ParseWarning, Result, WarningSeverity};
use crate::model::{Cue, Subtitle};
use crate::time::{FrameRate, Timestamp};

/// Scenarist Closed Caption (`.scc`) CEA-608 codec.
pub struct SccFormat;

impl SubtitleFormat for SccFormat {
    fn id(&self) -> &'static str {
        "scc"
    }

    fn name(&self) -> &'static str {
        "Scenarist Closed Caption (CEA-608)"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["scc"]
    }

    fn detect(&self, text: &str) -> u8 {
        let first = text.lines().next().unwrap_or("").trim();
        if first.starts_with("Scenarist_SCC") {
            100
        } else {
            0
        }
    }

    fn parse(
        &self,
        text: &str,
        fps_opt: Option<FrameRate>,
        warnings: &mut Vec<ParseWarning>,
    ) -> Result<Subtitle> {
        let mut sub = Subtitle::new();
        let default_fps = fps_opt.unwrap_or(FrameRate::FPS_29_97_DF);
        let mut fps = default_fps;

        let mut buffer_lines: Vec<String> = Vec::new();
        let mut cur_line = String::new();
        let mut italic = false;
        let mut active_cue_start: Option<Timestamp> = None;
        let mut active_cue_text: Option<String> = None;

        let flush_line = |buf: &mut Vec<String>, line: &mut String, ital: &mut bool| {
            if *ital && !line.is_empty() {
                line.push_str("</i>");
                *ital = false;
            }
            if !line.trim().is_empty() {
                buf.push(std::mem::take(line));
            } else {
                line.clear();
            }
        };

        for (line_idx, raw_line) in text.split('\n').enumerate() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with("Scenarist_SCC") {
                continue;
            }
            let Some((tc_str, codes_str)) = line.split_once('\t').or_else(|| line.split_once(' '))
            else {
                continue;
            };
            if tc_str.contains(':') && !tc_str.contains(';') && fps_opt.is_none() {
                fps = FrameRate::FPS_29_97_NDF;
            }
            let Ok(base_ts) = Timestamp::parse_smpte(tc_str.trim(), fps) else {
                warnings.push(ParseWarning::new(
                    Some(line_idx + 1),
                    WarningSeverity::Warning,
                    "scc.bad_timecode",
                    format!("Invalid SCC timecode: {tc_str}"),
                ));
                continue;
            };

            let mut prev_ctrl: Option<(u8, u8)> = None;
            for (word_idx, tok) in codes_str.split_whitespace().enumerate() {
                if tok.len() != 4 {
                    continue;
                }
                let Ok(val) = u16::from_str_radix(tok, 16) else {
                    continue;
                };
                // Strip odd parity bit to get 7-bit CEA-608 code bytes.
                let b1 = ((val >> 8) & 0x7F) as u8;
                let b2 = (val & 0x7F) as u8;
                let pair_ts = base_ts + Timestamp::from_frame(word_idx as i64, fps);

                // Ignore padding nulls (`8080` -> `00, 00`).
                if b1 == 0 && b2 == 0 {
                    prev_ctrl = None;
                    continue;
                }

                // Control code range (`0x10..=0x1F` in CC1).
                if (0x10..=0x1F).contains(&b1) {
                    // CEA-608 transmits control pairs twice for reliability; skip exact repeat.
                    if prev_ctrl == Some((b1, b2)) {
                        prev_ctrl = None;
                        continue;
                    }
                    prev_ctrl = Some((b1, b2));

                    match (b1, b2) {
                        // RCL: Resume Caption Loading (start Pop-On buffer)
                        (0x14, 0x20) => {
                            buffer_lines.clear();
                            cur_line.clear();
                            italic = false;
                        }
                        // ENM: Erase Non-displayed Memory
                        (0x14, 0x2E) => {
                            buffer_lines.clear();
                            cur_line.clear();
                            italic = false;
                        }
                        // EDM: Erase Displayed Memory (ends current displayed cue)
                        (0x14, 0x2C) => {
                            if let (Some(st), Some(txt)) =
                                (active_cue_start.take(), active_cue_text.take())
                            {
                                let end = pair_ts.max(st + Timestamp::from_millis(100));
                                sub.cues.push(Cue::new(sub.cues.len() + 1, st, end, txt));
                            }
                        }
                        // EOC: End of Caption (swap buffer to screen)
                        (0x14, 0x2F) => {
                            flush_line(&mut buffer_lines, &mut cur_line, &mut italic);
                            if let (Some(st), Some(txt)) =
                                (active_cue_start.take(), active_cue_text.take())
                            {
                                let end = pair_ts.max(st + Timestamp::from_millis(100));
                                sub.cues.push(Cue::new(sub.cues.len() + 1, st, end, txt));
                            }
                            if !buffer_lines.is_empty() {
                                active_cue_start = Some(pair_ts);
                                active_cue_text = Some(buffer_lines.join("\n"));
                                buffer_lines.clear();
                            }
                        }
                        // CR: Carriage Return
                        (0x14, 0x2D) => {
                            flush_line(&mut buffer_lines, &mut cur_line, &mut italic);
                        }
                        // Mid-row italic ON (`11 2E` / `11 2F`)
                        (0x11, 0x2E) | (0x11, 0x2F) => {
                            if !italic {
                                cur_line.push_str("<i>");
                                italic = true;
                            }
                        }
                        // Mid-row color/normal resets italic (`11 20..=2D`)
                        (0x11, 0x20..=0x2D) => {
                            if italic {
                                cur_line.push_str("</i>");
                                italic = false;
                            }
                        }
                        // PAC: Preamble Address Code (new row positioning -> line break if current line non-empty)
                        (0x10..=0x17, 0x40..=0x7F) => {
                            flush_line(&mut buffer_lines, &mut cur_line, &mut italic);
                        }
                        _ => {}
                    }
                    continue;
                }

                prev_ctrl = None;
                // Printable ASCII characters.
                if let Some(ch) = decode_cea608_char(b1) {
                    cur_line.push(ch);
                }
                if let Some(ch) = decode_cea608_char(b2) {
                    cur_line.push(ch);
                }
            }
        }

        // Flush any unclosed active cue.
        if let (Some(st), Some(txt)) = (active_cue_start.take(), active_cue_text.take()) {
            sub.cues.push(Cue::new(
                sub.cues.len() + 1,
                st,
                st + Timestamp::from_millis(3000),
                txt,
            ));
        }
        sub.frame_rate = Some(fps);
        Ok(sub)
    }

    fn format(&self, sub: &Subtitle, fps_opt: Option<FrameRate>) -> Result<String> {
        let fps = fps_opt.or(sub.frame_rate).unwrap_or(FrameRate::FPS_29_97_DF);
        let mut out = String::from("Scenarist_SCC V1.0\n\n");

        for cue in &sub.cues {
            let mut words: Vec<String> = Vec::new();
            // Pop-On preamble: RCL (1420), ENM (142E) — doubled per CEA-608 spec
            push_ctrl_pair(&mut words, 0x14, 0x20);
            push_ctrl_pair(&mut words, 0x14, 0x2E);

            // Parse rich text ONCE for the whole cue so styling (like `<i>line1\nline2</i>`) persists across lines.
            let rt = crate::richtext::RichText::parse(&cue.text);
            let mut styled_lines: Vec<Vec<(char, bool)>> = vec![Vec::new()];
            for span in &rt.spans {
                for ch in span.text.chars() {
                    if ch == '\n' {
                        styled_lines.push(Vec::new());
                    } else {
                        styled_lines.last_mut().unwrap().push((ch, span.style.italic));
                    }
                }
            }
            let line_count = styled_lines.len().min(4);
            let start_row_idx = 15usize.saturating_sub(line_count);

            for (li, chars) in styled_lines.iter().take(4).enumerate() {
                let (pac1, pac2) = row_to_pac(start_row_idx + li + 1);
                push_ctrl_pair(&mut words, pac1, pac2);

                let mut pending_byte: Option<u8> = None;
                let mut italic_on = false;

                let flush_byte = |pending: &mut Option<u8>, dst: &mut Vec<String>| {
                    if let Some(b) = pending.take() {
                        dst.push(format_word(b, 0x00));
                    }
                };

                for &(ch, is_italic) in chars {
                    if is_italic && !italic_on {
                        flush_byte(&mut pending_byte, &mut words);
                        push_ctrl_pair(&mut words, 0x11, 0x2E);
                        italic_on = true;
                    } else if !is_italic && italic_on {
                        flush_byte(&mut pending_byte, &mut words);
                        push_ctrl_pair(&mut words, 0x11, 0x20);
                        italic_on = false;
                    }
                    let b = encode_cea608_char(ch);
                    if let Some(first) = pending_byte.take() {
                        words.push(format_word(first, b));
                    } else {
                        pending_byte = Some(b);
                    }
                }
                flush_byte(&mut pending_byte, &mut words);
            }

            // EOC: swap Pop-On buffer onto screen. Align the *first* EOC word to `cue.start`.
            let lead_frames = words.len() as i64;
            push_ctrl_pair(&mut words, 0x14, 0x2F);

            let lead_in = (cue.start - Timestamp::from_frame(lead_frames, fps)).clamp_non_negative();
            out.push_str(&format!("{}\t{}\n\n", lead_in.format_smpte(fps), words.join(" ")));

            // EDM: erase cue at end time.
            let mut edm_words = Vec::new();
            push_ctrl_pair(&mut edm_words, 0x14, 0x2C);
            out.push_str(&format!(
                "{}\t{}\n\n",
                cue.end.format_smpte(fps),
                edm_words.join(" ")
            ));
        }

        Ok(out)
    }
}

/// Applies odd parity to a 7-bit CEA-608 byte (standard SCC wire encoding).
#[inline]
fn odd_parity(b: u8) -> u8 {
    let v = b & 0x7F;
    if v.count_ones().is_multiple_of(2) {
        v | 0x80
    } else {
        v
    }
}

#[inline]
fn format_word(b1: u8, b2: u8) -> String {
    format!("{:02x}{:02x}", odd_parity(b1), odd_parity(b2))
}

#[inline]
fn push_ctrl_pair(dst: &mut Vec<String>, b1: u8, b2: u8) {
    let w = format_word(b1, b2);
    dst.push(w.clone());
    dst.push(w);
}

fn row_to_pac(row: usize) -> (u8, u8) {
    // CEA-608 Channel 1 bottom-row PAC table (rows 11–15).
    match row {
        11 => (0x10, 0x40),
        12 => (0x13, 0x60),
        13 => (0x13, 0x40),
        14 => (0x14, 0x60),
        _ => (0x14, 0x40), // row 15 (default bottom)
    }
}

fn decode_cea608_char(b: u8) -> Option<char> {
    match b {
        0x20..=0x7E => match b {
            0x2A => Some('á'),
            0x5C => Some('é'),
            0x5E => Some('í'),
            0x5F => Some('ó'),
            0x60 => Some('ú'),
            0x7B => Some('ç'),
            0x7C => Some('÷'),
            0x7D => Some('Ñ'),
            0x7E => Some('ñ'),
            _ => Some(b as char),
        },
        0x7F => Some('█'),
        _ => None,
    }
}

fn encode_cea608_char(ch: char) -> u8 {
    match ch {
        'á' => 0x2A,
        'é' => 0x5C,
        'í' => 0x5E,
        'ó' => 0x5F,
        'ú' => 0x60,
        'ç' => 0x7B,
        '÷' => 0x7C,
        'Ñ' => 0x7D,
        'ñ' => 0x7E,
        c if (0x20..=0x7E).contains(&(c as u32)) => c as u8,
        _ => b'?',
    }
}
