//! Modular, audit-logged `FixCommonErrors` engine (inspired by Subtitle Edit).
//!
//! Supports dry-run previewing (`dry_run: true`) returning a structured list of
//! every proposed [`FixChange`] before mutating a [`Subtitle`].

use crate::autobreak::{BreakOptions, auto_break_line};
use crate::model::Subtitle;
use crate::richtext::fix_unbalanced_html_tags;
use crate::rtl::{BidiMode, apply_bidi_mode, normalize_persian};
use crate::time::Timestamp;

/// Individual cleanup rules in the `FixCommonErrors` pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FixRule {
    /// Trim leading/trailing whitespace on every line.
    TrimLines,
    /// Collapse duplicate consecutive spaces inside lines.
    FixDuplicateSpaces,
    /// Remove blank lines inside cues and delete completely empty cues.
    RemoveEmptyLinesAndCues,
    /// Fix invalid/zero/negative cue durations (ensure minimum duration).
    FixShortDisplayTimes,
    /// Cap overly long cue durations.
    FixLongDisplayTimes,
    /// Resolve overlapping timestamps between consecutive cues.
    FixOverlappingTimecodes,
    /// Normalize ellipsis (`..`, `....`, `…`) to `...`.
    FixEllipses,
    /// Replace double apostrophes (`''`) with double quote (`"`).
    FixDoubleApostrophes,
    /// Normalize spacing around punctuation (LTR and RTL aware).
    FixSpacesAroundPunctuation,
    /// Balance unclosed/stray HTML tags (`<i>`, `<b>`, `<u>`, `<s>`, `<font>`).
    FixUnbalancedTags,
    /// Normalize dialogue hyphens (`-word` → `- word`).
    FixDialogueHyphens,
    /// Fix common OCR confusions (`|`, standalone `l` → `I`, etc.).
    FixOcrCommonErrors,
    /// Remove Hearing-Impaired / SDH annotations (`[music]`, `(laughs)`, `♪...♪`).
    RemoveHearingImpaired,
    /// Wrap long single-line cues using smart [`auto_break_line`].
    FixLongLines,
    /// Merge consecutive cues with identical start/end timestamps.
    MergeSameTimeCodes,
    /// Normalize Persian/Arabic characters (`ي`→`ی`, `ك`→`ک`), ZWNJ, and punctuation.
    FixPersianText,
    /// Strip stray BiDi control marks or apply consistent RTL line wrapping.
    FixRtlBiDi,
    /// Normalize `--` to em-dash (`—`) inside prose or `- ` at dialogue start.
    FixDoubleDash,
    /// Remove leading `>> ` / `>>> ` speaker markers.
    FixDoubleGreaterThan,
    /// Split two dialogue turns placed on the same line (`- Hi! - Bye!` → two lines).
    FixDialogsOnOneLine,
    /// Remove stray leading dialogue dash on single-line non-dialog cues.
    FixHyphensRemoveDashSingleLine,
    /// Reflow cues with 3 or more lines down to 2 balanced lines.
    Fix3PlusLines,
    /// Normalize music notation (`♫`, `# ` music wrappers) to `♪`.
    FixMusicNotation,
    /// Remove stray spaces inside numeric expressions (`10 : 30`, `3 , 5`, `1 000`).
    RemoveSpaceBetweenNumbers,
    /// Add missing opening `[` or `(` when a closing bracket/paren has no opener.
    FixMissingOpenBracket,
    /// Add missing opening or closing double quote `"` when odd count on a cue.
    AddMissingQuotes,
    /// Strip unnecessary leading `...` when previous cue ended a full sentence.
    FixUnnecessaryLeadingDots,
    /// Remove redundant periods after `!`, `?`, `,` (`!.` → `!`, `?.` → `?`, `,.` → `,`).
    FixUnneededPeriods,
    /// Add missing trailing `.` on narrative cues ending with a letter.
    FixMissingPeriodsAtEndOfLine,
    /// Capitalize first letter of a cue after previous cue ended with `.`/`!`/`?`.
    FixStartWithUppercaseLetterAfterParagraph,
    /// Capitalize first letter after `. `, `! `, `? ` inside a cue.
    FixStartWithUppercaseLetterAfterPeriodInsideParagraph,
    /// Capitalize first letter after `: ` in English text.
    FixStartWithUppercaseLetterAfterColon,
    /// Fix uppercase `I` mistakenly placed inside lowercase words (`thIs` → `this`).
    FixUppercaseIInsideWords,
    /// Close small inter-cue gaps (`<= min_gap_ms * 2`) to `min_gap_ms`.
    FixShortGaps,
    /// Merge consecutive very short cues into 2 balanced lines when duration & CPL allow.
    FixShortLines,
    /// Pair missing Spanish inverted question/exclamation marks (`¿` / `¡`).
    FixSpanishInvertedMarks,
}

impl FixRule {
    /// Short CLI/config identifier (matching `seconv` ergonomics).
    pub const fn id(self) -> &'static str {
        match self {
            Self::TrimLines => "trim-lines",
            Self::FixDuplicateSpaces => "duplicate-spaces",
            Self::RemoveEmptyLinesAndCues => "empty-lines",
            Self::FixShortDisplayTimes => "short-duration",
            Self::FixLongDisplayTimes => "long-duration",
            Self::FixOverlappingTimecodes => "overlaps",
            Self::FixEllipses => "ellipses",
            Self::FixDoubleApostrophes => "double-apostrophes",
            Self::FixSpacesAroundPunctuation => "punctuation-spaces",
            Self::FixUnbalancedTags => "unbalanced-tags",
            Self::FixDialogueHyphens => "dialogue-hyphens",
            Self::FixOcrCommonErrors => "ocr-errors",
            Self::RemoveHearingImpaired => "remove-hi",
            Self::FixLongLines => "long-lines",
            Self::MergeSameTimeCodes => "merge-same-time",
            Self::FixPersianText => "persian",
            Self::FixRtlBiDi => "rtl-bidi",
            Self::FixDoubleDash => "double-dash",
            Self::FixDoubleGreaterThan => "double-greater-than",
            Self::FixDialogsOnOneLine => "dialogs-on-one-line",
            Self::FixHyphensRemoveDashSingleLine => "remove-dash-single-line",
            Self::Fix3PlusLines => "fix-3plus-lines",
            Self::FixMusicNotation => "music-notation",
            Self::RemoveSpaceBetweenNumbers => "space-between-numbers",
            Self::FixMissingOpenBracket => "missing-open-bracket",
            Self::AddMissingQuotes => "missing-quotes",
            Self::FixUnnecessaryLeadingDots => "unnecessary-leading-dots",
            Self::FixUnneededPeriods => "unneeded-periods",
            Self::FixMissingPeriodsAtEndOfLine => "missing-periods",
            Self::FixStartWithUppercaseLetterAfterParagraph => "uppercase-after-paragraph",
            Self::FixStartWithUppercaseLetterAfterPeriodInsideParagraph => "uppercase-after-period",
            Self::FixStartWithUppercaseLetterAfterColon => "uppercase-after-colon",
            Self::FixUppercaseIInsideWords => "uppercase-i-inside-words",
            Self::FixShortGaps => "short-gaps",
            Self::FixShortLines => "short-lines",
            Self::FixSpanishInvertedMarks => "spanish-inverted-marks",
        }
    }

    /// Parses a rule ID (case-insensitive).
    pub fn from_id(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "trim-lines" | "trim" => Some(Self::TrimLines),
            "duplicate-spaces" | "spaces" => Some(Self::FixDuplicateSpaces),
            "empty-lines" | "empty" => Some(Self::RemoveEmptyLinesAndCues),
            "short-duration" | "short" => Some(Self::FixShortDisplayTimes),
            "long-duration" | "long" => Some(Self::FixLongDisplayTimes),
            "overlaps" | "overlap" => Some(Self::FixOverlappingTimecodes),
            "ellipses" | "ellipsis" => Some(Self::FixEllipses),
            "double-apostrophes" | "apostrophes" => Some(Self::FixDoubleApostrophes),
            "punctuation-spaces" | "punctuation" => Some(Self::FixSpacesAroundPunctuation),
            "unbalanced-tags" | "tags" => Some(Self::FixUnbalancedTags),
            "dialogue-hyphens" | "hyphens" | "dialogs" => Some(Self::FixDialogueHyphens),
            "ocr-errors" | "ocr" => Some(Self::FixOcrCommonErrors),
            "remove-hi" | "hi" | "sdh" => Some(Self::RemoveHearingImpaired),
            "long-lines" | "break-lines" | "autobreak" => Some(Self::FixLongLines),
            "merge-same-time" => Some(Self::MergeSameTimeCodes),
            "persian" | "farsi" | "fa" => Some(Self::FixPersianText),
            "rtl-bidi" | "rtl" | "bidi" => Some(Self::FixRtlBiDi),
            "double-dash" => Some(Self::FixDoubleDash),
            "double-greater-than" | ">>" => Some(Self::FixDoubleGreaterThan),
            "dialogs-on-one-line" => Some(Self::FixDialogsOnOneLine),
            "remove-dash-single-line" => Some(Self::FixHyphensRemoveDashSingleLine),
            "fix-3plus-lines" | "3plus-lines" => Some(Self::Fix3PlusLines),
            "music-notation" | "music" => Some(Self::FixMusicNotation),
            "space-between-numbers" => Some(Self::RemoveSpaceBetweenNumbers),
            "missing-open-bracket" => Some(Self::FixMissingOpenBracket),
            "missing-quotes" => Some(Self::AddMissingQuotes),
            "unnecessary-leading-dots" => Some(Self::FixUnnecessaryLeadingDots),
            "unneeded-periods" => Some(Self::FixUnneededPeriods),
            "missing-periods" => Some(Self::FixMissingPeriodsAtEndOfLine),
            "uppercase-after-paragraph" => Some(Self::FixStartWithUppercaseLetterAfterParagraph),
            "uppercase-after-period" => Some(Self::FixStartWithUppercaseLetterAfterPeriodInsideParagraph),
            "uppercase-after-colon" => Some(Self::FixStartWithUppercaseLetterAfterColon),
            "uppercase-i-inside-words" => Some(Self::FixUppercaseIInsideWords),
            "short-gaps" => Some(Self::FixShortGaps),
            "short-lines" => Some(Self::FixShortLines),
            "spanish-inverted-marks" | "spanish" => Some(Self::FixSpanishInvertedMarks),
            _ => None,
        }
    }

    /// Canonical execution priority so rules are naturally idempotent in a single pass
    /// (e.g. `RemoveHearingImpaired` runs before `FixDialogueHyphens`, `RemoveEmptyLinesAndCues`,
    /// and `FixLongLines` regardless of insertion order).
    const fn priority(self) -> u8 {
        match self {
            Self::FixPersianText => 1,
            Self::FixOcrCommonErrors => 2,
            Self::FixUppercaseIInsideWords => 3,
            Self::FixDoubleGreaterThan => 4,
            Self::FixMusicNotation => 5,
            Self::RemoveHearingImpaired => 6,
            Self::TrimLines => 7,
            Self::FixDuplicateSpaces => 8,
            Self::RemoveSpaceBetweenNumbers => 9,
            Self::FixUnbalancedTags => 10,
            Self::FixEllipses => 11,
            Self::FixUnneededPeriods => 12,
            Self::FixDoubleApostrophes => 13,
            Self::FixDoubleDash => 14,
            Self::FixSpacesAroundPunctuation => 15,
            Self::FixMissingOpenBracket => 16,
            Self::AddMissingQuotes => 17,
            Self::FixDialogsOnOneLine => 18,
            Self::FixDialogueHyphens => 19,
            Self::FixHyphensRemoveDashSingleLine => 20,
            Self::MergeSameTimeCodes => 21,
            Self::RemoveEmptyLinesAndCues => 22,
            Self::FixUnnecessaryLeadingDots => 23,
            Self::FixMissingPeriodsAtEndOfLine => 24,
            Self::FixStartWithUppercaseLetterAfterPeriodInsideParagraph => 25,
            Self::FixStartWithUppercaseLetterAfterColon => 26,
            Self::FixStartWithUppercaseLetterAfterParagraph => 27,
            Self::FixSpanishInvertedMarks => 28,
            Self::FixShortLines => 29,
            Self::FixShortDisplayTimes => 30,
            Self::FixLongDisplayTimes => 31,
            Self::FixOverlappingTimecodes => 32,
            Self::FixShortGaps => 33,
            Self::Fix3PlusLines => 34,
            Self::FixLongLines => 35,
            Self::FixRtlBiDi => 36,
        }
    }

    /// Every available rule in canonical execution order.
    pub fn all_rules() -> Vec<Self> {
        let mut all = vec![
            Self::FixPersianText,
            Self::FixOcrCommonErrors,
            Self::FixUppercaseIInsideWords,
            Self::FixDoubleGreaterThan,
            Self::FixMusicNotation,
            Self::RemoveHearingImpaired,
            Self::TrimLines,
            Self::FixDuplicateSpaces,
            Self::RemoveSpaceBetweenNumbers,
            Self::FixUnbalancedTags,
            Self::FixEllipses,
            Self::FixUnneededPeriods,
            Self::FixDoubleApostrophes,
            Self::FixDoubleDash,
            Self::FixSpacesAroundPunctuation,
            Self::FixMissingOpenBracket,
            Self::AddMissingQuotes,
            Self::FixDialogsOnOneLine,
            Self::FixDialogueHyphens,
            Self::FixHyphensRemoveDashSingleLine,
            Self::MergeSameTimeCodes,
            Self::RemoveEmptyLinesAndCues,
            Self::FixUnnecessaryLeadingDots,
            Self::FixMissingPeriodsAtEndOfLine,
            Self::FixStartWithUppercaseLetterAfterPeriodInsideParagraph,
            Self::FixStartWithUppercaseLetterAfterColon,
            Self::FixStartWithUppercaseLetterAfterParagraph,
            Self::FixSpanishInvertedMarks,
            Self::FixShortLines,
            Self::FixShortDisplayTimes,
            Self::FixLongDisplayTimes,
            Self::FixOverlappingTimecodes,
            Self::FixShortGaps,
            Self::Fix3PlusLines,
            Self::FixLongLines,
            Self::FixRtlBiDi,
        ];
        all.sort_by_key(|r| r.priority());
        all
    }

    /// Default safe rule set suitable for general-purpose subtitle cleanup.
    pub fn default_rules() -> Vec<Self> {
        vec![
            Self::TrimLines,
            Self::FixDuplicateSpaces,
            Self::FixUnbalancedTags,
            Self::FixEllipses,
            Self::FixDoubleApostrophes,
            Self::FixSpacesAroundPunctuation,
            Self::FixDialogueHyphens,
            Self::MergeSameTimeCodes,
            Self::RemoveEmptyLinesAndCues,
            Self::FixShortDisplayTimes,
            Self::FixLongDisplayTimes,
            Self::FixOverlappingTimecodes,
            Self::FixLongLines,
        ]
    }
}

/// Parameters controlling `FixCommonErrors` execution.
#[derive(Debug, Clone)]
pub struct FixOptions {
    /// Ordered list of rules to execute.
    pub rules: Vec<FixRule>,
    /// Minimum cue duration in milliseconds (default: 1000 ms).
    pub min_duration_ms: i64,
    /// Maximum cue duration in milliseconds (default: 7000 ms).
    pub max_duration_ms: i64,
    /// Minimum gap between consecutive cues in milliseconds (default: 40 ms).
    pub min_gap_ms: i64,
    /// Maximum visible line length for [`FixRule::FixLongLines`] (default: 42).
    pub max_line_length: usize,
    /// BiDi wrapping mode used by [`FixRule::FixRtlBiDi`].
    pub bidi_mode: BidiMode,
    /// Convert digits to Persian numerals when [`FixRule::FixPersianText`] runs.
    pub persian_digits: bool,
    /// When `true`, computes changes on a clone without mutating input.
    pub dry_run: bool,
}

impl Default for FixOptions {
    fn default() -> Self {
        Self {
            rules: FixRule::default_rules(),
            min_duration_ms: 1_000,
            max_duration_ms: 7_000,
            min_gap_ms: 40,
            max_line_length: 42,
            bidi_mode: BidiMode::Strip,
            persian_digits: false,
            dry_run: false,
        }
    }
}

/// Audit record describing a single modification performed by a fixer rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixChange {
    /// 1-based cue index affected.
    pub cue_number: usize,
    /// Rule that produced this change.
    pub rule: FixRule,
    /// Short summary before change.
    pub before: String,
    /// Short summary after change.
    pub after: String,
}

/// Report returned by [`apply_fixes`].
#[derive(Debug, Clone, Default)]
pub struct FixReport {
    /// Every individual change made (or proposed if `dry_run` is true).
    pub changes: Vec<FixChange>,
}

impl FixReport {
    /// Total number of changes recorded.
    pub fn total_changes(&self) -> usize {
        self.changes.len()
    }
}

/// Runs the configured [`FixOptions`] pipeline over `sub`.
pub fn apply_fixes(sub: &mut Subtitle, opts: &FixOptions) -> FixReport {
    let mut working = if opts.dry_run {
        sub.clone()
    } else {
        std::mem::take(sub)
    };
    let mut report = FixReport::default();

    let mut ordered_rules = opts.rules.clone();
    ordered_rules.sort_by_key(|r| r.priority());

    for rule in ordered_rules {
        match rule {
            FixRule::TrimLines => fix_text_rule(&mut working, rule, &mut report, |t| {
                t.split('\n')
                    .map(str::trim)
                    .collect::<Vec<_>>()
                    .join("\n")
            }),
            FixRule::FixDuplicateSpaces => fix_text_rule(&mut working, rule, &mut report, collapse_spaces_per_line),
            FixRule::FixEllipses => fix_text_rule(&mut working, rule, &mut report, fix_ellipses),
            FixRule::FixDoubleApostrophes => {
                fix_text_rule(&mut working, rule, &mut report, |t| t.replace("''", "\""))
            }
            FixRule::FixSpacesAroundPunctuation => {
                fix_text_rule(&mut working, rule, &mut report, fix_punctuation_spaces)
            }
            FixRule::FixUnbalancedTags => fix_text_rule(&mut working, rule, &mut report, |t| {
                if t.contains('<') && t.contains('>') && !t.contains("{\\") {
                    fix_unbalanced_html_tags(t)
                } else {
                    t.to_string()
                }
            }),
            FixRule::FixDialogueHyphens => {
                fix_text_rule(&mut working, rule, &mut report, fix_dialogue_hyphens)
            }
            FixRule::FixOcrCommonErrors => {
                fix_text_rule(&mut working, rule, &mut report, fix_ocr_errors)
            }
            FixRule::RemoveHearingImpaired => {
                fix_text_rule(&mut working, rule, &mut report, remove_hi_annotations)
            }
            FixRule::FixLongLines => {
                let bo = BreakOptions {
                    max_line_length: opts.max_line_length,
                    single_line_max: opts.max_line_length,
                    preserve_dialogue: true,
                };
                fix_text_rule(&mut working, rule, &mut report, |t| auto_break_line(t, &bo));
            }
            FixRule::FixPersianText => {
                let digits = opts.persian_digits;
                fix_text_rule(&mut working, rule, &mut report, |t| {
                    normalize_persian(t, digits)
                });
            }
            FixRule::FixRtlBiDi => {
                let mode = opts.bidi_mode;
                fix_text_rule(&mut working, rule, &mut report, |t| apply_bidi_mode(t, mode));
            }
            FixRule::MergeSameTimeCodes => merge_same_timecodes(&mut working, &mut report),
            FixRule::RemoveEmptyLinesAndCues => remove_empty(&mut working, &mut report),
            FixRule::FixShortDisplayTimes => {
                fix_short_durations(&mut working, opts.min_duration_ms, opts.min_gap_ms, &mut report);
            }
            FixRule::FixLongDisplayTimes => {
                fix_long_durations(&mut working, opts.max_duration_ms, &mut report);
            }
            FixRule::FixOverlappingTimecodes => {
                fix_overlaps(&mut working, opts.min_gap_ms, &mut report);
            }
            FixRule::FixDoubleDash => {
                fix_text_rule(&mut working, rule, &mut report, fix_double_dash)
            }
            FixRule::FixDoubleGreaterThan => {
                fix_text_rule(&mut working, rule, &mut report, fix_double_greater_than)
            }
            FixRule::FixDialogsOnOneLine => {
                fix_text_rule(&mut working, rule, &mut report, fix_dialogs_on_one_line)
            }
            FixRule::FixHyphensRemoveDashSingleLine => {
                fix_text_rule(&mut working, rule, &mut report, fix_remove_dash_single_line)
            }
            FixRule::Fix3PlusLines => {
                let bo = BreakOptions {
                    max_line_length: opts.max_line_length,
                    single_line_max: opts.max_line_length,
                    preserve_dialogue: false,
                };
                fix_text_rule(&mut working, rule, &mut report, |t| {
                    if t.split('\n').count() >= 3 {
                        auto_break_line(t, &bo)
                    } else {
                        t.to_string()
                    }
                })
            }
            FixRule::FixMusicNotation => {
                fix_text_rule(&mut working, rule, &mut report, fix_music_notation)
            }
            FixRule::RemoveSpaceBetweenNumbers => {
                fix_text_rule(&mut working, rule, &mut report, remove_space_between_numbers)
            }
            FixRule::FixMissingOpenBracket => {
                fix_text_rule(&mut working, rule, &mut report, fix_missing_open_bracket)
            }
            FixRule::AddMissingQuotes => {
                fix_text_rule(&mut working, rule, &mut report, add_missing_quotes)
            }
            FixRule::FixUnnecessaryLeadingDots => {
                fix_unnecessary_leading_dots(&mut working, &mut report);
            }
            FixRule::FixUnneededPeriods => {
                fix_text_rule(&mut working, rule, &mut report, fix_unneeded_periods)
            }
            FixRule::FixMissingPeriodsAtEndOfLine => {
                fix_text_rule(&mut working, rule, &mut report, fix_missing_periods)
            }
            FixRule::FixStartWithUppercaseLetterAfterParagraph => {
                fix_uppercase_after_paragraph(&mut working, &mut report);
            }
            FixRule::FixStartWithUppercaseLetterAfterPeriodInsideParagraph => {
                fix_text_rule(&mut working, rule, &mut report, fix_uppercase_after_period)
            }
            FixRule::FixStartWithUppercaseLetterAfterColon => {
                fix_text_rule(&mut working, rule, &mut report, fix_uppercase_after_colon)
            }
            FixRule::FixUppercaseIInsideWords => {
                fix_text_rule(&mut working, rule, &mut report, fix_uppercase_i_inside_words)
            }
            FixRule::FixShortGaps => {
                fix_short_gaps(&mut working, opts.min_gap_ms, &mut report);
            }
            FixRule::FixShortLines => {
                fix_short_lines(&mut working, opts.max_line_length, opts.max_duration_ms, &mut report);
            }
            FixRule::FixSpanishInvertedMarks => {
                fix_text_rule(&mut working, rule, &mut report, fix_spanish_inverted_marks)
            }
        }
    }

    working.renumber();
    if !opts.dry_run {
        *sub = working;
    }
    report
}

fn fix_text_rule<F>(sub: &mut Subtitle, rule: FixRule, report: &mut FixReport, f: F)
where
    F: Fn(&str) -> String,
{
    for (i, cue) in sub.cues.iter_mut().enumerate() {
        let after = f(&cue.text);
        if after != cue.text {
            report.changes.push(FixChange {
                cue_number: i + 1,
                rule,
                before: cue.text.clone(),
                after: after.clone(),
            });
            cue.text = after;
        }
    }
}

fn collapse_spaces_per_line(text: &str) -> String {
    text.split('\n')
        .map(|line| {
            let mut out = String::with_capacity(line.len());
            let mut prev_space = false;
            for ch in line.chars() {
                if ch == ' ' || ch == '\t' {
                    if !prev_space {
                        out.push(' ');
                    }
                    prev_space = true;
                } else {
                    out.push(ch);
                    prev_space = false;
                }
            }
            out
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn fix_ellipses(text: &str) -> String {
    let mut s = text.replace('…', "...");
    // Normalize runs of 4+ dots down to 3 dots.
    while s.contains("....") {
        s = s.replace("....", "...");
    }
    // Normalize exactly `..` (not preceded/followed by `.`) to `...`.
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '.' {
            let start = i;
            while i < chars.len() && chars[i] == '.' {
                i += 1;
            }
            let count = i - start;
            if count == 2 {
                out.push_str("...");
            } else {
                for _ in 0..count {
                    out.push('.');
                }
            }
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn fix_punctuation_spaces(text: &str) -> String {
    text.split('\n')
        .map(|line| {
            let mut out = String::with_capacity(line.len());
            let mut in_tag = false;
            let chars: Vec<char> = line.chars().collect();
            for (i, &ch) in chars.iter().enumerate() {
                if ch == '<' || ch == '{' {
                    in_tag = true;
                }
                if !in_tag {
                    let is_punct = matches!(
                        ch,
                        ',' | '،' | ';' | '؛' | ':' | '!' | '?' | '؟' | '.'
                    );
                    if is_punct {
                        // Do not collapse a space inside `...` followed by a new word;
                        // only strip spaces immediately BEFORE punctuation (not between dots).
                        let prev_is_dot = i > 0 && chars[i - 1] == '.';
                        let prev_is_space = i > 0 && chars[i - 1] == ' ';
                        if !prev_is_dot && prev_is_space {
                            // Keep space before standalone leading ellipsis only if preceded by punctuation/start?
                            // Standard typography: no space before `.`, `,`, `!`, `?`, `:`, `;`, `...`.
                            while out.ends_with(' ') {
                                out.pop();
                            }
                        }
                        out.push(ch);
                        // Ensure space after `,`/`،`/`;`/`؛` if followed directly by a letter.
                        if matches!(ch, ',' | '،' | ';' | '؛')
                            && let Some(&next) = chars.get(i + 1)
                            && next.is_alphabetic()
                        {
                            out.push(' ');
                        }
                        continue;
                    }
                }
                out.push(ch);
                if ch == '>' || ch == '}' {
                    in_tag = false;
                }
            }
            out
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn fix_dialogue_hyphens(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    if lines.len() < 2 {
        return text.to_string();
    }
    let has_dialog = lines.iter().any(|l| {
        let t = l.trim_start();
        t.starts_with("- ") || t.starts_with("– ") || t.starts_with("— ") || (t.starts_with('-') && t.chars().nth(1).is_some_and(|c| c.is_alphabetic()))
    });
    if !has_dialog {
        return text.to_string();
    }
    lines
        .into_iter()
        .map(|l| {
            let trimmed = l.trim_start();
            if let Some(rest) = trimmed.strip_prefix('-')
                && rest.starts_with(|c: char| c.is_alphabetic() || c == '<')
                && !rest.starts_with("--")
            {
                format!("- {rest}")
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn fix_ocr_errors(text: &str) -> String {
    let mut out = text.replace('|', "I");
    // Fix standalone lowercase `l` surrounded by spaces / punctuation in English lines.
    if !crate::rtl::line_is_rtl(&out) {
        let chars: Vec<char> = out.chars().collect();
        let mut rebuilt = String::with_capacity(out.len());
        for i in 0..chars.len() {
            if chars[i] == 'l' {
                let prev_bound = i == 0 || !chars[i - 1].is_alphabetic();
                let next_bound = i + 1 == chars.len()
                    || (!chars[i + 1].is_alphabetic() && chars[i + 1] != '.');
                let prev_tag = i > 0 && chars[i - 1] == '<';
                let next_tag = i + 1 < chars.len() && chars[i + 1] == '>';
                if prev_bound && next_bound && !prev_tag && !next_tag {
                    rebuilt.push('I');
                    continue;
                }
            }
            rebuilt.push(chars[i]);
        }
        out = rebuilt;
    }
    out
}

fn remove_hi_annotations(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '[' || ch == '(' {
            let close = if ch == '[' { ']' } else { ')' };
            if let Some(rel) = chars[i + 1..].iter().position(|&c| c == close) {
                i += rel + 2;
                continue;
            }
        }
        if ch == '♪' || ch == '♫' {
            // Skip entire musical cue line up to newline.
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        out.push(ch);
        i += 1;
    }

    // Strip leading ALL-CAPS speaker prefixes like `JOHN: `
    out.split('\n')
        .map(|line| {
            let t = line.trim();
            if let Some((prefix, rest)) = t.split_once(':') {
                let p = prefix.trim();
                if !p.is_empty()
                    && p.len() <= 24
                    && p.chars().all(|c| c.is_ascii_uppercase() || c == ' ' || c == '.')
                    && p.chars().any(|c| c.is_ascii_uppercase())
                {
                    return rest.trim().to_string();
                }
            }
            t.to_string()
        })
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn remove_empty(sub: &mut Subtitle, report: &mut FixReport) {
    let mut kept = Vec::with_capacity(sub.cues.len());
    for (idx, mut cue) in sub.cues.drain(..).enumerate() {
        let cleaned = cue
            .text
            .split('\n')
            .filter(|l| !l.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        if cleaned.is_empty() {
            report.changes.push(FixChange {
                cue_number: idx + 1,
                rule: FixRule::RemoveEmptyLinesAndCues,
                before: cue.text,
                after: "<removed>".into(),
            });
            continue;
        }
        if cleaned != cue.text {
            report.changes.push(FixChange {
                cue_number: idx + 1,
                rule: FixRule::RemoveEmptyLinesAndCues,
                before: cue.text,
                after: cleaned.clone(),
            });
            cue.text = cleaned;
        }
        kept.push(cue);
    }
    sub.cues = kept;
}

fn merge_same_timecodes(sub: &mut Subtitle, report: &mut FixReport) {
    if sub.cues.len() < 2 {
        return;
    }
    let mut out: Vec<crate::model::Cue> = Vec::with_capacity(sub.cues.len());
    for (idx, cue) in sub.cues.drain(..).enumerate() {
        if let Some(prev) = out.last_mut()
            && prev.start == cue.start
            && prev.end == cue.end
        {
            let before = prev.text.clone();
            prev.text.push('\n');
            prev.text.push_str(&cue.text);
            report.changes.push(FixChange {
                cue_number: idx + 1,
                rule: FixRule::MergeSameTimeCodes,
                before,
                after: prev.text.clone(),
            });
        } else {
            out.push(cue);
        }
    }
    sub.cues = out;
}

fn fix_short_durations(sub: &mut Subtitle, min_ms: i64, min_gap_ms: i64, report: &mut FixReport) {
    let min_dur = Timestamp::from_millis(min_ms);
    let min_gap = Timestamp::from_millis(min_gap_ms);
    let len = sub.cues.len();
    for i in 0..len {
        let cur_dur = sub.cues[i].duration();
        if cur_dur < min_dur {
            let before = sub.cues[i].end.format_srt();
            let mut desired_end = sub.cues[i].start + min_dur;
            if i + 1 < len {
                let cap = sub.cues[i + 1].start - min_gap;
                if cap > sub.cues[i].start && desired_end > cap {
                    desired_end = cap;
                }
            }
            if desired_end > sub.cues[i].end {
                sub.cues[i].end = desired_end;
                report.changes.push(FixChange {
                    cue_number: i + 1,
                    rule: FixRule::FixShortDisplayTimes,
                    before,
                    after: desired_end.format_srt(),
                });
            }
        }
    }
}

fn fix_long_durations(sub: &mut Subtitle, max_ms: i64, report: &mut FixReport) {
    let max_dur = Timestamp::from_millis(max_ms);
    for (i, cue) in sub.cues.iter_mut().enumerate() {
        if cue.duration() > max_dur {
            let before = cue.end.format_srt();
            cue.end = cue.start + max_dur;
            report.changes.push(FixChange {
                cue_number: i + 1,
                rule: FixRule::FixLongDisplayTimes,
                before,
                after: cue.end.format_srt(),
            });
        }
    }
}

fn fix_overlaps(sub: &mut Subtitle, min_gap_ms: i64, report: &mut FixReport) {
    let gap = Timestamp::from_millis(min_gap_ms);
    for i in 0..sub.cues.len().saturating_sub(1) {
        let next_start = sub.cues[i + 1].start;
        let max_end = next_start - gap;
        if sub.cues[i].end > max_end {
            let before = sub.cues[i].end.format_srt();
            // Always prefer resolving overlap; fall back to at least 1 ms duration only if next cue starts before current.
            let min_end = sub.cues[i].start + Timestamp::from_millis(1);
            let safe_end = if max_end >= min_end {
                max_end
            } else {
                next_start.max(min_end)
            };
            if safe_end != sub.cues[i].end {
                sub.cues[i].end = safe_end;
                report.changes.push(FixChange {
                    cue_number: i + 1,
                    rule: FixRule::FixOverlappingTimecodes,
                    before,
                    after: safe_end.format_srt(),
                });
            }
        }
    }
}

fn fix_double_dash(text: &str) -> String {
    text.split('\n')
        .map(|l| {
            let trimmed = l.trim_start();
            if let Some(rest) = trimmed.strip_prefix("--")
                && !rest.starts_with('-')
            {
                let inner = rest.trim_start();
                if inner.is_empty() {
                    l.to_string()
                } else {
                    format!("- {inner}")
                }
            } else {
                l.replace(" -- ", " — ")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn fix_double_greater_than(text: &str) -> String {
    text.split('\n')
        .map(|l| {
            let mut s = l.trim_start();
            let mut stripped = false;
            while let Some(rest) = s.strip_prefix(">>") {
                s = rest.trim_start_matches('>').trim_start();
                stripped = true;
            }
            if stripped { s } else { l }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn fix_dialogs_on_one_line(text: &str) -> String {
    text.split('\n')
        .map(|line| {
            let trimmed = line.trim();
            if let Some(pos) = trimmed.find(" - ")
                && pos > 0
            {
                let left = trimmed[..pos].trim_end();
                let right = trimmed[pos + 3..].trim_start();
                let left_ends_sentence = left
                    .chars()
                    .last()
                    .is_some_and(|c| matches!(c, '.' | '?' | '؟' | '!' | '…' | '"'));
                if left_ends_sentence
                    && right.chars().next().is_some_and(|c| c.is_alphabetic() || c == '<')
                {
                    let l_pref = if left.starts_with('-') {
                        left.to_string()
                    } else {
                        format!("- {left}")
                    };
                    return format!("{l_pref}\n- {right}");
                }
            }
            line.to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn fix_remove_dash_single_line(text: &str) -> String {
    if text.contains('\n') {
        return text.to_string();
    }
    let trimmed = text.trim_start();
    if let Some(rest) = trimmed.strip_prefix("- ") {
        rest.to_string()
    } else if let Some(rest) = trimmed.strip_prefix("– ") {
        rest.to_string()
    } else if let Some(rest) = trimmed.strip_prefix("— ") {
        rest.to_string()
    } else {
        text.to_string()
    }
}

fn fix_music_notation(text: &str) -> String {
    text.split('\n')
        .map(|line| {
            let mut s = line.replace(['♫', '♬'], "♪");
            let t = s.trim();
            if t.starts_with("# ") && t.ends_with(" #") && t.len() > 4 {
                s = format!("♪ {} ♪", t[2..t.len() - 2].trim());
            } else if t.starts_with('*') && t.ends_with('*') && t.len() > 2 && !t[1..t.len() - 1].contains('*') {
                s = format!("♪ {} ♪", t[1..t.len() - 1].trim());
            }
            s
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn remove_space_between_numbers(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == ' '
            && i > 0
            && i + 1 < chars.len()
            && chars[i - 1].is_ascii_digit()
            && chars[i + 1].is_ascii_digit()
            && (i + 3 >= chars.len() || chars[i + 2].is_ascii_digit())
            && (i + 4 >= chars.len() || chars[i + 3].is_ascii_digit())
        {
            // Collapse thousands separator space like `1 000` -> `1000` (3 trailing digits).
            if i + 3 < chars.len()
                && chars[i + 1].is_ascii_digit()
                && chars[i + 2].is_ascii_digit()
                && chars[i + 3].is_ascii_digit()
                && (i + 4 == chars.len() || !chars[i + 4].is_ascii_digit())
            {
                i += 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn fix_missing_open_bracket(text: &str) -> String {
    let mut s = text.to_string();
    for (open, close) in [('[', ']'), ('(', ')')] {
        let opens = s.chars().filter(|&c| c == open).count();
        let closes = s.chars().filter(|&c| c == close).count();
        if closes == opens + 1 && s.trim_end().ends_with(close) && !s.trim_start().starts_with(open) {
            s = format!("{open}{s}");
        }
    }
    s
}

fn add_missing_quotes(text: &str) -> String {
    let quotes = text.chars().filter(|&c| c == '"').count();
    if quotes != 1 {
        return text.to_string();
    }
    let trimmed = text.trim();
    if trimmed.starts_with('"') && !trimmed.ends_with('"') {
        format!("{trimmed}\"")
    } else if !trimmed.starts_with('"') && trimmed.ends_with('"') {
        format!("\"{trimmed}")
    } else {
        text.to_string()
    }
}

fn fix_unnecessary_leading_dots(sub: &mut Subtitle, report: &mut FixReport) {
    for i in 1..sub.cues.len() {
        let prev_ends_sentence = sub.cues[i - 1]
            .plain_text()
            .trim_end()
            .chars()
            .last()
            .is_some_and(|c| matches!(c, '.' | '!' | '?' | '؟'));
        let prev_ends_ellipsis = sub.cues[i - 1].plain_text().trim_end().ends_with("...");
        if prev_ends_sentence && !prev_ends_ellipsis {
            let trimmed = sub.cues[i].text.trim_start();
            if let Some(rest) = trimmed.strip_prefix("...") {
                let after = rest.trim_start().to_string();
                if !after.is_empty() {
                    let before = sub.cues[i].text.clone();
                    sub.cues[i].text = after.clone();
                    report.changes.push(FixChange {
                        cue_number: i + 1,
                        rule: FixRule::FixUnnecessaryLeadingDots,
                        before,
                        after,
                    });
                }
            }
        }
    }
}

fn fix_unneeded_periods(text: &str) -> String {
    text.replace("!.", "!")
        .replace("?.", "?")
        .replace("؟.", "؟")
        .replace(",.", ",")
        .replace("،.", "،")
}

fn fix_missing_periods(text: &str) -> String {
    let plain = crate::richtext::strip_tags(text);
    let trimmed = plain.trim_end();
    if trimmed.is_empty() || crate::rtl::line_is_rtl(trimmed) {
        return text.to_string();
    }
    let last = trimmed.chars().last().unwrap();
    if last.is_ascii_alphanumeric() && !text.trim_end().ends_with('>') {
        format!("{}.", text.trim_end())
    } else {
        text.to_string()
    }
}

fn fix_uppercase_after_paragraph(sub: &mut Subtitle, report: &mut FixReport) {
    for i in 1..sub.cues.len() {
        let prev = sub.cues[i - 1].plain_text();
        let prev_end = prev.trim_end();
        let sentence_ended = prev_end.ends_with('.') && !prev_end.ends_with("...")
            || prev_end.ends_with('!')
            || prev_end.ends_with('?');
        if !sentence_ended || crate::rtl::line_is_rtl(&sub.cues[i].text) {
            continue;
        }
        let after = capitalize_first_ascii_outside_tags(&sub.cues[i].text);
        if after != sub.cues[i].text {
            let before = sub.cues[i].text.clone();
            sub.cues[i].text = after.clone();
            report.changes.push(FixChange {
                cue_number: i + 1,
                rule: FixRule::FixStartWithUppercaseLetterAfterParagraph,
                before,
                after,
            });
        }
    }
}

fn capitalize_first_ascii_outside_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    let mut done = false;
    for ch in s.chars() {
        if ch == '<' || ch == '{' {
            in_tag = true;
        }
        if !done && !in_tag && ch.is_ascii_alphabetic() {
            out.push(ch.to_ascii_uppercase());
            done = true;
        } else {
            if !done && !in_tag && ch != ' ' && ch != '-' && ch != '"' && ch != '\'' {
                done = true;
            }
            out.push(ch);
        }
        if ch == '>' || ch == '}' {
            in_tag = false;
        }
    }
    out
}

fn fix_uppercase_after_period(text: &str) -> String {
    if crate::rtl::line_is_rtl(text) {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut cap_next = false;
    let mut in_tag = false;
    for i in 0..chars.len() {
        let ch = chars[i];
        if ch == '<' || ch == '{' {
            in_tag = true;
        }
        if !in_tag && cap_next && ch.is_ascii_alphabetic() {
            out.push(ch.to_ascii_uppercase());
            cap_next = false;
        } else {
            out.push(ch);
            if !in_tag {
                if matches!(ch, '!' | '?') {
                    cap_next = true;
                } else if ch == '.' {
                    let is_ellipsis = (i > 0 && chars[i - 1] == '.')
                        || (i + 1 < chars.len() && chars[i + 1] == '.');
                    if !is_ellipsis {
                        cap_next = true;
                    }
                } else if ch != ' ' && ch != '\n' {
                    cap_next = false;
                }
            }
        }
        if ch == '>' || ch == '}' {
            in_tag = false;
        }
    }
    out
}

fn fix_uppercase_after_colon(text: &str) -> String {
    if crate::rtl::line_is_rtl(text) {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut after_colon = false;
    let mut in_tag = false;
    for ch in chars {
        if ch == '<' || ch == '{' {
            in_tag = true;
        }
        if !in_tag && after_colon && ch.is_ascii_alphabetic() {
            out.push(ch.to_ascii_uppercase());
            after_colon = false;
        } else {
            out.push(ch);
            if !in_tag {
                if ch == ':' {
                    after_colon = true;
                } else if ch != ' ' {
                    after_colon = false;
                }
            }
        }
        if ch == '>' || ch == '}' {
            in_tag = false;
        }
    }
    out
}

fn fix_uppercase_i_inside_words(text: &str) -> String {
    if crate::rtl::line_is_rtl(text) {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for i in 0..chars.len() {
        let ch = chars[i];
        if ch == '<' || ch == '{' {
            in_tag = true;
        }
        if !in_tag
            && ch == 'I'
            && i > 0
            && i + 1 < chars.len()
            && chars[i - 1].is_ascii_lowercase()
            && chars[i + 1].is_ascii_lowercase()
        {
            out.push('i');
        } else {
            out.push(ch);
        }
        if ch == '>' || ch == '}' {
            in_tag = false;
        }
    }
    out
}

fn fix_short_gaps(sub: &mut Subtitle, min_gap_ms: i64, report: &mut FixReport) {
    let min_gap = Timestamp::from_millis(min_gap_ms);
    let max_close = Timestamp::from_millis(min_gap_ms.saturating_mul(2).max(100));
    for i in 0..sub.cues.len().saturating_sub(1) {
        let gap = sub.cues[i + 1].start - sub.cues[i].end;
        if gap > Timestamp::ZERO && gap < max_close && gap != min_gap && sub.cues[i + 1].start - min_gap > sub.cues[i].start {
            let before = sub.cues[i].end.format_srt();
            let new_end = sub.cues[i + 1].start - min_gap;
            if new_end != sub.cues[i].end && new_end > sub.cues[i].start {
                sub.cues[i].end = new_end;
                report.changes.push(FixChange {
                    cue_number: i + 1,
                    rule: FixRule::FixShortGaps,
                    before,
                    after: new_end.format_srt(),
                });
            }
        }
    }
}

fn fix_short_lines(
    sub: &mut Subtitle,
    max_line_len: usize,
    max_dur_ms: i64,
    report: &mut FixReport,
) {
    let max_dur = Timestamp::from_millis(max_dur_ms);
    let max_gap = Timestamp::from_millis(350);
    let mut i = 0;
    while i + 1 < sub.cues.len() {
        let c1_lines = sub.cues[i].line_count();
        let c2_lines = sub.cues[i + 1].line_count();
        let gap = sub.cues[i + 1].start - sub.cues[i].end;
        let combined_dur = sub.cues[i + 1].end - sub.cues[i].start;
        let c1_len = crate::rtl::visible_char_count(&sub.cues[i].plain_text());
        let c2_len = crate::rtl::visible_char_count(&sub.cues[i + 1].plain_text());

        if c1_lines == 1
            && c2_lines == 1
            && c1_len <= max_line_len
            && c2_len <= max_line_len
            && (c1_len <= 18 || c2_len <= 18)
            && gap <= max_gap
            && combined_dur <= max_dur
            && !sub.cues[i].text.trim_start().starts_with('-')
            && !sub.cues[i + 1].text.trim_start().starts_with('-')
        {
            let before = sub.cues[i].text.clone();
            let second = sub.cues.remove(i + 1);
            sub.cues[i].end = second.end;
            sub.cues[i].text = format!("{}\n{}", sub.cues[i].text.trim(), second.text.trim());
            report.changes.push(FixChange {
                cue_number: i + 1,
                rule: FixRule::FixShortLines,
                before,
                after: sub.cues[i].text.clone(),
            });
            continue;
        }
        i += 1;
    }
}

fn fix_spanish_inverted_marks(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.ends_with('?') && !trimmed.contains('¿') && !crate::rtl::line_is_rtl(trimmed) {
        return format!("¿{trimmed}");
    }
    if trimmed.ends_with('!') && !trimmed.contains('¡') && !crate::rtl::line_is_rtl(trimmed) {
        return format!("¡{trimmed}");
    }
    text.to_string()
}
