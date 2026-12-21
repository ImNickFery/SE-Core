//! WebVTT (`.vtt`) codec with support for `NOTE`, `STYLE`, `REGION`, cue IDs,
//! cue settings (`align`, `line`, `position`, `size`), and `<v Speaker>` voice tags.

use super::SubtitleFormat;
use crate::error::{ParseWarning, Result, WarningSeverity};
use crate::model::{Cue, Subtitle};
use crate::time::{FrameRate, Timestamp};

/// WebVTT (`.vtt`) format codec.
pub struct VttFormat;

impl SubtitleFormat for VttFormat {
    fn id(&self) -> &'static str {
        "vtt"
    }

    fn name(&self) -> &'static str {
        "WebVTT"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["vtt", "webvtt"]
    }

    fn detect(&self, text: &str) -> u8 {
        let first = text.lines().next().unwrap_or("").trim();
        if first == "WEBVTT" || first.starts_with("WEBVTT ") || first.starts_with("WEBVTT\t") {
            100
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
        let blocks: Vec<&str> = text.split("\n\n").collect();

        for (b_idx, raw_block) in blocks.iter().enumerate() {
            let block = raw_block.trim_matches('\n');
            if block.trim().is_empty() {
                continue;
            }
            let first_line = block.lines().next().unwrap_or("").trim();

            if b_idx == 0 && first_line.starts_with("WEBVTT") {
                if let Some(title) = first_line.strip_prefix("WEBVTT").map(str::trim)
                    && !title.is_empty()
                {
                    sub.metadata.insert("title".into(), title.to_string());
                }
                for hdr in block.lines().skip(1) {
                    if let Some((k, v)) = hdr.split_once(':') {
                        sub.metadata
                            .insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
                    }
                }
                continue;
            }

            if first_line == "NOTE"
                || first_line.starts_with("NOTE ")
                || first_line == "STYLE"
                || first_line == "REGION"
            {
                sub.header_extras.push(block.to_string());
                continue;
            }

            let lines: Vec<&str> = block.lines().collect();
            let (cue_id, timing_idx) = if lines[0].contains("-->") {
                (None, 0)
            } else if lines.len() > 1 && lines[1].contains("-->") {
                (Some(lines[0].trim().to_string()), 1)
            } else {
                warnings.push(ParseWarning::new(
                    None,
                    WarningSeverity::Warning,
                    "vtt.skipped_block",
                    format!("Skipped non-cue block starting with '{}'", first_line),
                ));
                continue;
            };

            let timing = lines[timing_idx].trim();
            let Some((left, right)) = timing.split_once("-->") else {
                continue;
            };
            let Ok(start) = Timestamp::parse_any(left.trim()) else {
                warnings.push(ParseWarning::new(
                    None,
                    WarningSeverity::Error,
                    "vtt.bad_start_time",
                    format!("Invalid WebVTT start time: {}", left.trim()),
                ));
                continue;
            };
            let right_trim = right.trim();
            let (end_str, settings) = match right_trim.find(|c: char| c.is_whitespace()) {
                Some(pos) => (&right_trim[..pos], Some(right_trim[pos..].trim().to_string())),
                None => (right_trim, None),
            };
            let Ok(end) = Timestamp::parse_any(end_str) else {
                warnings.push(ParseWarning::new(
                    None,
                    WarningSeverity::Error,
                    "vtt.bad_end_time",
                    format!("Invalid WebVTT end time: {end_str}"),
                ));
                continue;
            };

            let mut raw_text = lines[timing_idx + 1..].join("\n");
            // Only hoist `<v Speaker>` into `cue.actor` when there is a single speaker tag wrapping the cue.
            let actor = if raw_text.matches("<v ").count() == 1 {
                let a = extract_voice_tag(&raw_text);
                if a.is_some()
                    && let Some(stripped) = strip_outer_voice_tag(&raw_text)
                {
                    raw_text = stripped;
                }
                a
            } else {
                None
            };

            let mut cue = Cue::new(sub.cues.len() + 1, start, end, raw_text);
            cue.cue_id = cue_id;
            cue.settings = settings.filter(|s| !s.is_empty());
            cue.actor = actor;
            sub.cues.push(cue);
        }

        Ok(sub)
    }

    fn format(&self, sub: &Subtitle, _fps: Option<FrameRate>) -> Result<String> {
        let mut out = String::from("WEBVTT");
        if let Some(title) = sub.metadata.get("title")
            && !title.is_empty()
        {
            out.push(' ');
            out.push_str(title);
        }
        out.push_str("\n\n");

        for extra in &sub.header_extras {
            if extra.starts_with("NOTE")
                || extra.starts_with("STYLE")
                || extra.starts_with("REGION")
            {
                out.push_str(extra);
                out.push_str("\n\n");
            }
        }

        for cue in &sub.cues {
            if let Some(ref cid) = cue.cue_id
                && !cid.is_empty()
            {
                out.push_str(cid);
                out.push('\n');
            }
            out.push_str(&cue.start.format_vtt());
            out.push_str(" --> ");
            out.push_str(&cue.end.format_vtt());
            if let Some(ref settings) = cue.settings
                && !settings.trim().is_empty()
                && !settings.contains("X1:")
            {
                out.push(' ');
                out.push_str(settings.trim());
            }
            out.push('\n');

            let body = if cue.text.contains("{\\") {
                crate::richtext::RichText::parse(&cue.text).to_vtt_text()
            } else {
                cue.text.clone()
            };
            if let Some(ref actor) = cue.actor
                && !actor.is_empty()
                && !body.starts_with("<v ")
            {
                out.push_str(&format!("<v {actor}>{body}</v>\n\n"));
            } else {
                out.push_str(&body);
                out.push_str("\n\n");
            }
        }

        Ok(out)
    }
}

fn extract_voice_tag(text: &str) -> Option<String> {
    let trimmed = text.trim_start();
    let rest = trimmed.strip_prefix("<v ")?;
    let end = rest.find('>')?;
    let speaker = rest[..end].trim();
    if speaker.is_empty() {
        None
    } else {
        Some(speaker.to_string())
    }
}

fn strip_outer_voice_tag(text: &str) -> Option<String> {
    let trimmed = text.trim_start();
    let rest = trimmed.strip_prefix("<v ")?;
    let end = rest.find('>')?;
    let inner = &rest[end + 1..];
    Some(inner.strip_suffix("</v>").unwrap_or(inner).to_string())
}
