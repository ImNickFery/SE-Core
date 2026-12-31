//! # `subcore`
//!
//! A high-precision, zero-dependency Rust subtitle engine inspired by
//! [Subtitle Edit (`libse`)](https://github.com/SubtitleEdit/subtitleedit) and
//! architected to eliminate its legacy limitations:
//!
//! - **Exact microsecond integer timing** ([`Timestamp`]) — zero floating-point drift.
//! - **Rational frame rates & SMPTE drop-frame math** ([`FrameRate`]).
//! - **Structured rich-text AST** ([`RichText`]) instead of fragile regex tag munging.
//! - **Built-in legacy encoding auto-detection** including Persian/Arabic **Windows-1256**,
//!   UTF-8/BOM, UTF-16 LE/BE, UTF-32 LE/BE, and Windows-1252.
//! - **First-class Persian (Farsi) / Arabic / Hebrew RTL & BiDi support** ([`rtl`]).
//! - **Confidence-scored multi-format registry** with 30 codecs ([`formats`]).
//! - **Audit-logged `FixCommonErrors` pipeline** with dry-run diff previews ([`fix`]).
//! - **Smart linguistic `AutoBreakLine`** (English & Persian conjunctions, tag-safe).
//! - **Broadcast QC linter** (Netflix EN/FA, BBC, EBU profiles) ([`qc`]).
//! - **Two-point & multi-point least-squares drift sync** and shot-change snapping ([`sync`]).
//! - **Built-in Undo/Redo history stack** ([`HistoryStack`]).

pub mod autobreak;
pub mod bridge;
pub mod cea708;
pub mod containers;
pub mod converter;
pub mod dictionaries;
pub mod encoding;
pub mod encoding_cjk;
pub mod error;
pub mod fix;
pub mod formats;
pub mod formatting;
pub mod hash;
pub mod history;
pub mod language;
pub mod media;
pub mod merge;
pub mod model;
pub mod multiple_replace;
pub mod ops;
pub mod qc;
pub mod regex;
pub mod richtext;
pub mod rtl;
pub mod search;
pub mod sync;
pub mod text_length;
pub mod time;
pub mod tools;
pub mod translate;

pub use bridge::{OpenDocument, SessionHost, handle_stateless_json};
pub use converter::{apply_position_to_assa, webvtt_to_assa};
pub use dictionaries::{
    AbbreviationList, CasingMode, DialogueStyle, NameList, NoBreakAfterList, apply_dialogue_style,
    change_casing, change_casing_text, fix_dialogue_dashes, fix_dialogue_spaces,
};
pub use encoding::Encoding;
pub use error::{ParseWarning, Result, SubError, WarningSeverity};
pub use fix::{FixChange, FixOptions, FixReport, FixRule, apply_fixes};
pub use formats::{FormatRegistry, ParseOptions, ParseReport, SaveOptions, SubtitleFormat};
pub use formatting::{
    ActorCasing, ActorConvertResult, ActorSource, ActorTarget, DiffEntry, DiffKind,
    RemoveFormattingFlags, SubtitleDiff, convert_actors, convert_colors_to_dialog, diff_subtitles,
    remove_formatting, remove_formatting_subtitle,
};
pub use hash::{movie_hash_bytes, movie_hash_file, movie_hash_reader, murmurhash3_32};
pub use history::HistoryStack;
pub use language::{
    DetectedLanguage, LanguageInfo, detect_language, detect_language_from_filename,
    detect_language_from_subtitle, lookup_language,
};
pub use media::{
    SpeechRegion, VadOptions, WavInfo, WaveformPeak, WaveformPeaks, detect_speech_regions,
    encode_wav_pcm16, extract_wav_peaks, format_shot_changes_frames, format_shot_changes_seconds,
    parse_shot_changes, snap_cues_to_speech,
};
pub use merge::{
    PlainTextImportOptions, PlainTextSplitMode, import_plain_text, merge_lines_same_text,
    merge_roll_up_captions, merge_roll_up_captions_with_max_lines, merge_short_lines,
    qualifies_for_merge,
};
pub use model::{Color, Cue, StyleDef, Subtitle};
pub use multiple_replace::{
    MultipleReplaceReport, MultipleReplaceSet, ReplaceChange, ReplaceGroup, ReplaceRule,
    ReplaceRuleKind, RuleHitCount,
};
pub use qc::{QcIssue, QcProfile, QcReport, QcSeverity, check_qc};
pub use regex::{
    Regex, RegexMatch, RegexOptions, build_whole_word_pattern, count_newline_safe, escape_regex,
    expand_replacement, fix_newline_pattern, replace_newline_safe,
};
pub use richtext::{RichText, Span, TextStyle};
pub use rtl::{BidiMode, DetectedScript};
pub use search::{
    RegexSearchMatch, RegexSearchOptions, SearchMatch, SearchOptions, find_regex, replace_regex,
};
pub use sync::LinearSync;
pub use text_length::{
    TextLengthStrategy, calculate_length, chars_per_second_with, is_cjk_char, max_line_length_with,
};
pub use time::{FrameRate, Timestamp};
pub use translate::{
    CuePair, DualMergeMode, DualMergeOptions, ProtectedText, SplitMode, TranslationApplyReport,
    TranslationBatch, TranslationBatchItem, append_subtitles, apply_translated_items,
    build_translation_batches, merge_dual_subtitles, pair_subtitles, protect_tags, restore_tags,
    split_subtitle,
};
