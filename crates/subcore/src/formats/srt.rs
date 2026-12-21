//! SubRip (`.srt`) codec — permissive parser inspired by Subtitle Edit's battle-tested SRT reader.

use super::SubtitleFormat;
use crate::error::{ParseWarning, Result, WarningSeverity};
use crate::model::{Cue, Subtitle};
use crate::time::{FrameRate, Timestamp};

/// SubRip (`.srt`) format codec.
pub struct SrtFormat;

impl SubtitleFormat for SrtFormat {
    fn id(&self) -> &'static str {
        "srt"
    }

    fn name(&self) -> &'static str {
        "SubRip"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["srt"]
    }

    fn detect(&self, text: &str) -> u8 {
        if text.trim_start().starts_with("WEBVTT") {
            return 5;
        }
        let mut arrows = 0u32;
        let mut comma_arrows = 0u32;
        for line in text.lines().take(200) {
            if let Some((l, r)) = line.split_once("-->")
                && Timestamp::parse_permissive_srt(l.trim()).is_ok()
                && Timestamp::parse_permissive_srt(r.split_whitespace().next().unwrap_or("")).is_ok()
            {
                arrows += 1;
                if l.contains(',') || r.contains(',') {
                    comma_arrows += 1;
                }
            }
        }
        if comma_arrows >= 1 {
            95
        } else if arrows >= 1 {
            78
        } else {
            0
        }
    }

    fn parse(
        &self,
        text: &str,
        _fps: Option<FrameRate>,
        warnings: &mut Vec<ParseWarning>,
    ) -> Result<Subtitle> {
        let mut sub = Subtitle::new();
        let lines: Vec<&str> = text.split('\n').collect();
        let mut i = 0;

        while i < lines.len() {
            // Skip blank lines between cues.
            while i < lines.len() && lines[i].trim().is_empty() {
                i += 1;
            }
            if i >= lines.len() {
                break;
            }

            let line_no = i + 1;
            let trimmed = lines[i].trim();

            // Check if current line is a cue number followed by a timing line, OR directly a timing line.
            let (cue_number, timing_line_idx) = if let Some(num) = trimmed
                .parse::<usize>()
                .ok()
                .filter(|_| i + 1 < lines.len() && lines[i + 1].contains("-->"))
            {
                (num, i + 1)
            } else if trimmed.contains("-->") {
                warnings.push(ParseWarning::new(
                    Some(line_no),
                    WarningSeverity::Warning,
                    "srt.missing_index",
                    "Cue is missing a numeric sequence index",
                ));
                (sub.cues.len() + 1, i)
            } else {
                // Skip stray garbage line gracefully.
                warnings.push(ParseWarning::new(
                    Some(line_no),
                    WarningSeverity::Warning,
                    "srt.skipped_line",
                    format!("Skipped unexpected line: {}", truncate(trimmed, 40)),
                ));
                i += 1;
                continue;
            };

            let timing_line = lines[timing_line_idx].trim();
            let Some((start, end, settings)) = parse_srt_timing_line(timing_line, timing_line_idx + 1, warnings)
            else {
                i = timing_line_idx + 1;
                continue;
            };

            // Collect text lines until next blank line or next cue header.
            let mut body = Vec::new();
            i = timing_line_idx + 1;
            while i < lines.len() {
                let l = lines[i];
                if l.trim().is_empty() {
                    break;
                }
                // Guard against cues missing a blank separator line.
                if l.trim().parse::<usize>().is_ok()
                    && i + 1 < lines.len()
                    && lines[i + 1].contains("-->")
                {
                    warnings.push(ParseWarning::new(
                        Some(i + 1),
                        WarningSeverity::Warning,
                        "srt.missing_blank_line",
                        "Missing blank line between cues",
                    ));
                    break;
                }
                if l.contains("-->") {
                    let (a, b) = l.split_once("-->").unwrap_or(("", ""));
                    if Timestamp::parse_permissive_srt(a.trim()).is_ok()
                        && Timestamp::parse_permissive_srt(b.split_whitespace().next().unwrap_or("")).is_ok()
                    {
                        warnings.push(ParseWarning::new(
                            Some(i + 1),
                            WarningSeverity::Warning,
                            "srt.missing_blank_line",
                            "Missing blank line between cues",
                        ));
                        break;
                    }
                }
                body.push(l);
                i += 1;
            }

            let mut cue = Cue::new(cue_number, start, end, body.join("\n"));
            cue.settings = settings;
            sub.cues.push(cue);
        }

        Ok(sub)
    }

    fn format(&self, sub: &Subtitle, _fps: Option<FrameRate>) -> Result<String> {
        let mut out = String::new();
        for (idx, cue) in sub.cues.iter().enumerate() {
            if idx > 0 {
                out.push('\n');
            }
            out.push_str(&(idx + 1).to_string());
            out.push('\n');
            out.push_str(&cue.start.format_srt());
            out.push_str(" --> ");
            out.push_str(&cue.end.format_srt());
            if let Some(ref settings) = cue.settings
                && !settings.trim().is_empty()
                && settings.contains("X1:")
            {
                out.push(' ');
                out.push_str(settings.trim());
            }
            out.push('\n');
            let final_text = if cue.text.contains("{\\") || cue.text.contains("{y:") || cue.text.contains("{Y:") {
                crate::richtext::RichText::parse(&cue.text).to_srt_html()
            } else {
                cue.text.clone()
            };
            out.push_str(&final_text);
            out.push('\n');
        }
        Ok(out)
    }
}

fn parse_srt_timing_line(
    line: &str,
    line_no: usize,
    warnings: &mut Vec<ParseWarning>,
) -> Option<(Timestamp, Timestamp, Option<String>)> {
    let (left, right) = line.split_once("-->")?;
    if left.contains('.') || right.split_whitespace().next().is_some_and(|s| s.contains('.')) {
        warnings.push(ParseWarning::new(
            Some(line_no),
            WarningSeverity::Info,
            "srt.dot_separator",
            "Used '.' instead of ',' for millisecond separator",
        ));
    }

    let start = match Timestamp::parse_permissive_srt(left) {
        Ok(t) => t,
        Err(e) => {
            warnings.push(ParseWarning::new(
                Some(line_no),
                WarningSeverity::Error,
                "srt.bad_start_time",
                e.to_string(),
            ));
            return None;
        }
    };

    let right_trim = right.trim();
    let (end_str, rest) = match right_trim.find(|c: char| c.is_whitespace()) {
        Some(pos) => (&right_trim[..pos], Some(right_trim[pos..].trim())),
        None => (right_trim, None),
    };

    let end = match Timestamp::parse_permissive_srt(end_str) {
        Ok(t) => t,
        Err(e) => {
            warnings.push(ParseWarning::new(
                Some(line_no),
                WarningSeverity::Error,
                "srt.bad_end_time",
                e.to_string(),
            ));
            return None;
        }
    };

    let settings = rest.filter(|s| !s.is_empty()).map(str::to_string);
    Some((start, end, settings))
}

fn truncate(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let mut out: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        out.push_str("...");
    }
    out
}
