//! `subtool` — headless subtitle processing CLI powered by `subcore`.

use std::env;
use std::path::Path;
use std::process::ExitCode;
use subcore::encoding::Encoding;
use subcore::fix::{FixOptions, FixRule};
use subcore::formats::{FormatRegistry, ParseOptions, SaveOptions};
use subcore::ops::merge_bilingual;
use subcore::qc::{QcProfile, check_qc};
use subcore::rtl::{BidiMode, detect_script};
use subcore::search::{SearchOptions, replace_all};
use subcore::sync::{LinearSync, change_frame_rate, shift_all};
use subcore::time::{FrameRate, Timestamp};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        print_help();
        return ExitCode::SUCCESS;
    }

    let reg = FormatRegistry::with_builtins();
    let res = match args[0].as_str() {
        "formats" => cmd_formats(&reg),
        "info" => cmd_info(&reg, &args[1..]),
        "convert" => cmd_convert(&reg, &args[1..]),
        "fix" => cmd_fix(&reg, &args[1..]),
        "qc" => cmd_qc(&reg, &args[1..]),
        "sync" => cmd_sync(&reg, &args[1..]),
        "sync-ref" => cmd_sync_ref(&reg, &args[1..]),
        "merge-bilingual" => cmd_merge_bilingual(&reg, &args[1..]),
        "replace" => cmd_replace(&reg, &args[1..]),
        "multi-replace" => cmd_multi_replace(&reg, &args[1..]),
        "tracks" => cmd_tracks(&args[1..]),
        "extract" => cmd_extract(&reg, &args[1..]),
        "detect-lang" => cmd_detect_lang(&reg, &args[1..]),
        "diff" => cmd_diff(&reg, &args[1..]),
        "movie-hash" => cmd_movie_hash(&args[1..]),
        "strip-formatting" => cmd_strip_formatting(&reg, &args[1..]),
        "sort" => cmd_sort(&reg, &args[1..]),
        "casing" => cmd_casing(&reg, &args[1..]),
        "dialog-style" => cmd_dialog_style(&reg, &args[1..]),
        "merge-rollup" => cmd_merge_rollup(&reg, &args[1..]),
        "merge-short" => cmd_merge_short(&reg, &args[1..]),
        "import-text" => cmd_import_text(&reg, &args[1..]),
        "split" => cmd_split(&reg, &args[1..]),
        "waveform" => cmd_waveform(&args[1..]),
        "bookmarks" => cmd_bookmarks(&reg, &args[1..]),
        "strip-comments" => cmd_strip_comments(&reg, &args[1..]),
        "assa-resample" => cmd_assa_resample(&reg, &args[1..]),
        "assa-karaoke" => cmd_assa_karaoke(&reg, &args[1..]),
        "assa-strip-comments" => cmd_assa_strip_comments(&reg, &args[1..]),
        "persian-fix" => cmd_persian_fix(&reg, &args[1..]),
        "ocr-fix" => cmd_ocr_fix(&reg, &args[1..]),
        "ocr-check" => cmd_ocr_check(&reg, &args[1..]),
        "batch-convert" => cmd_batch_convert(&args[1..]),
        "serve" => cmd_serve(),
        other => Err(format!("unknown command: {other} (run `subtool --help`)")),
    };

    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn print_help() {
    println!(
        "\
subtool {} — ultra-fast Rust subtitle engine CLI (powered by subcore)

USAGE:
  subtool formats
  subtool info <input>
  subtool convert <input> <output> [--format ID] [--encoding ENC] [--fps FPS] [--crlf]
  subtool fix <input> <output> [--rules RULE1,RULE2] [--select 1-5,8] [--dry-run] [--bidi strip|rle|isolate|rlm] [--persian-digits]
  subtool qc <input> [--profile netflix-en|netflix-fa|netflix-cjk|bbc|ebu]
  subtool sync <input> <output> [--shift-ms MS] [--fps-from FPS --fps-to FPS] [--point OLD=NEW ...] [--piecewise] [--extrapolation constant|edge|global]
  subtool sync-ref <target> <reference> <output> [--no-fps] [--no-cuts] [--snap-ms MS] [--dry-run]
  subtool merge-bilingual <primary> <secondary> <output> [--color #FFFF00]
  subtool replace <input> <output> <find> <replace> [--regex] [--case-sensitive] [--whole-word] [--dot-all]
  subtool multi-replace <input> <output> [--xml rules.xml | --preset common|persian] [--dry-run]
  subtool tracks <video.mkv|video.mp4|video.ts|video.vob>
  subtool extract <video.mkv|video.mp4|video.ts> <output> [--track N] [--page 888]
  subtool detect-lang <input>
  subtool diff <file_a> <file_b>
  subtool movie-hash <video>
  subtool strip-formatting <input> <output> [--rules all|italic,color,...]
  subtool sort <input> <output> [--by start|end|duration|text|lines|cps|cpl|style|actor] [--desc]
  subtool casing <input> <output> [--mode normal|names|upper|lower|title]
  subtool dialog-style <input> <output> [--style both-space|both-no-space|second-space|second-no-space]
  subtool merge-rollup <input> <output> [--max-gap-ms 250]
  subtool merge-short <input> <output> [--max-gap-ms 500] [--max-cpl 42] [--all]
  subtool import-text <input.txt> <output.srt> [--mode auto|one-line|paragraph] [--cps 17]
  subtool split <input> <output-prefix> [--parts 2] [--no-rebase]
  subtool waveform <audio.wav> [--pps 50] [--vad]
  subtool bookmarks <input.subjson>
  subtool strip-comments <input> <output>
  subtool assa-resample <input.ass> <output.ass> --width W --height H [--layout-width LW --layout-height LH]
  subtool assa-karaoke <input> <output.ass> [--kind k|kf|ko|K] [--strip]
  subtool assa-strip-comments <input.ass> <output.ass>
  subtool persian-fix <input> <output> [--preset standard|strict|minimal] [--digits keep|persian|latin] [--ezafe hamza|ye|keep] [--guillemets] [--select SPEC] [--dry-run]
  subtool ocr-fix <input> <output> [--lang auto|en|fa] [--xml rules.xml] [--select SPEC] [--dry-run]
  subtool ocr-check <input> [--lang auto|en|fa] [--limit 30]
  subtool batch-convert <inputs...> --to <format> [--out-dir DIR] [--recursive] [--suffix .clean] [--encoding ENC] [--fps FPS] [--fix-rules R1,R2] [--persian standard|strict] [--ocr auto|en|fa] [--shift-ms MS] [--qc PROFILE] [--overwrite] [--dry-run]
  subtool serve                                      # JSON-RPC 2.0 server over stdin/stdout",
        env!("CARGO_PKG_VERSION")
    );
}

fn cmd_formats(reg: &FormatRegistry) -> Result<(), String> {
    println!("{:<12} {:<28} {:<16} TIMING", "ID", "NAME", "EXTENSIONS");
    for f in reg.all() {
        let timing = if f.is_binary() {
            "binary"
        } else if f.is_frame_based() {
            "frame-based"
        } else {
            "time-based"
        };
        println!(
            "{:<12} {:<36} {:<16} {}",
            f.id(),
            f.name(),
            f.extensions().join(", "),
            timing
        );
    }
    Ok(())
}

fn cmd_info(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    let path = args.first().ok_or("missing <input> path")?;
    let report = reg
        .parse_file(Path::new(path), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let sample: String = report
        .subtitle
        .cues
        .iter()
        .take(50)
        .map(|c| c.plain_text())
        .collect::<Vec<_>>()
        .join("\n");
    let script = detect_script(&sample);
    let qc = check_qc(&report.subtitle, &QcProfile::NETFLIX_EN);

    println!("File:       {path}");
    println!("Format:     {} ({}, confidence {}%)", report.format_name, report.format_id, report.confidence);
    println!("Encoding:   {}", report.encoding.name());
    println!("Script:     {:?} (lang hint: {})", script, script.lang_hint());
    println!("Cues:       {}", report.subtitle.len());
    if let Some(span) = report.subtitle.total_span() {
        println!("Span:       {}", span.format_srt());
    }
    println!("Avg CPS:    {:.2} (max {:.2})", qc.avg_cps, qc.max_cps);
    println!("Warnings:   {}", report.warnings.len());
    for w in report.warnings.iter().take(10) {
        println!("  - {w}");
    }
    Ok(())
}

fn cmd_convert(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool convert <input> <output> [--format ID] [--encoding ENC] [--fps FPS] [--crlf]".into());
    }
    let input = &args[0];
    let output = &args[1];
    let mut format = None;
    let mut save_opts = SaveOptions::default();

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--format" => {
                i += 1;
                format = args.get(i).cloned();
            }
            "--encoding" => {
                i += 1;
                let s = args.get(i).ok_or("missing encoding value")?;
                save_opts.encoding = Encoding::parse(s).map_err(|e| e.to_string())?;
            }
            "--fps" => {
                i += 1;
                let s = args.get(i).ok_or("missing fps value")?;
                save_opts.frame_rate = Some(FrameRate::parse(s).map_err(|e| e.to_string())?);
            }
            "--crlf" => save_opts.line_ending = "\r\n",
            other => return Err(format!("unknown flag: {other}")),
        }
        i += 1;
    }

    let report = reg
        .parse_file(Path::new(input), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    reg.save_file(
        &report.subtitle,
        Path::new(output),
        format.as_deref(),
        &save_opts,
    )
    .map_err(|e| e.to_string())?;
    println!(
        "Converted {} ({}) -> {output} ({} cues, {})",
        input,
        report.format_id,
        report.subtitle.len(),
        save_opts.encoding.name()
    );
    Ok(())
}

fn cmd_fix(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool fix <input> <output> [--rules ...] [--dry-run] [--bidi ...] [--persian-digits]".into());
    }
    let input = &args[0];
    let output = &args[1];
    let mut opts = FixOptions::default();
    let mut selection = subcore::CueSelection::All;

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--rules" => {
                i += 1;
                let list = args.get(i).ok_or("missing --rules value")?;
                if list.eq_ignore_ascii_case("all") {
                    opts.rules = FixRule::all_rules();
                } else {
                    let mut rules = Vec::new();
                    for tok in list.split(',') {
                        let r = FixRule::from_id(tok)
                            .ok_or_else(|| format!("unknown fix rule: {tok}"))?;
                        rules.push(r);
                    }
                    opts.rules = rules;
                }
            }
            "--select" => {
                i += 1;
                let spec = args.get(i).ok_or("missing --select value (e.g. 1-5,8)")?;
                selection = subcore::CueSelection::parse_one_based_spec(spec)
                    .map_err(|e| e.to_string())?;
            }
            "--dry-run" => opts.dry_run = true,
            "--persian-digits" => opts.persian_digits = true,
            "--bidi" => {
                i += 1;
                opts.bidi_mode = match args.get(i).map(String::as_str) {
                    Some("strip") => BidiMode::Strip,
                    Some("rle") => BidiMode::RlePdf,
                    Some("isolate") => BidiMode::Isolate,
                    Some("rlm") => BidiMode::PrefixRlm,
                    _ => return Err("valid --bidi values: strip, rle, isolate, rlm".into()),
                };
            }
            other => return Err(format!("unknown flag: {other}")),
        }
        i += 1;
    }

    let mut report = reg
        .parse_file(Path::new(input), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let fix_report = subcore::apply_fixes_selected(&mut report.subtitle, &selection, &opts);
    println!("Changes: {}", fix_report.total_changes());
    for c in fix_report.changes.iter().take(25) {
        println!("  [cue #{}] {}: {:?} -> {:?}", c.cue_number, c.rule.id(), c.before, c.after);
    }
    if !opts.dry_run {
        reg.save_file(&report.subtitle, Path::new(output), None, &SaveOptions::default())
            .map_err(|e| e.to_string())?;
        println!("Saved fixed subtitle to {output}");
    } else {
        println!("Dry run complete; no file written.");
    }
    Ok(())
}

fn cmd_qc(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    let path = args.first().ok_or("missing <input> path")?;
    let mut profile = QcProfile::NETFLIX_EN;
    if args.len() >= 3 && args[1] == "--profile" {
        profile = QcProfile::by_name(&args[2])
            .ok_or_else(|| format!("unknown QC profile: {}", args[2]))?;
    }

    let report = reg
        .parse_file(Path::new(path), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let qc = check_qc(&report.subtitle, &profile);
    println!(
        "QC Profile: {} | Errors: {} | Warnings: {} | Info: {} | Avg CPS: {:.2} | Max CPS: {:.2}",
        profile.name, qc.error_count, qc.warning_count, qc.info_count, qc.avg_cps, qc.max_cps
    );
    for issue in &qc.issues {
        println!("  [{:?}] cue #{} ({}): {}", issue.severity, issue.cue_number, issue.code, issue.message);
    }
    Ok(())
}

fn cmd_sync(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool sync <input> <output> [--shift-ms MS] [--fps-from FPS --fps-to FPS] [--point OLD=NEW ...]".into());
    }
    let input = &args[0];
    let output = &args[1];
    let mut report = reg
        .parse_file(Path::new(input), &ParseOptions::default())
        .map_err(|e| e.to_string())?;

    let mut fps_from = None;
    let mut fps_to = None;
    let mut points = Vec::new();
    let mut piecewise = false;
    let mut extrapolation = subcore::ExtrapolationMode::ConstantOffset;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--shift-ms" => {
                i += 1;
                let ms: i64 = args
                    .get(i)
                    .ok_or("missing --shift-ms value")?
                    .parse()
                    .map_err(|_| "invalid --shift-ms integer")?;
                shift_all(&mut report.subtitle, Timestamp::from_millis(ms));
            }
            "--fps-from" => {
                i += 1;
                fps_from = Some(FrameRate::parse(args.get(i).ok_or("missing --fps-from")?).map_err(|e| e.to_string())?);
            }
            "--fps-to" => {
                i += 1;
                fps_to = Some(FrameRate::parse(args.get(i).ok_or("missing --fps-to")?).map_err(|e| e.to_string())?);
            }
            "--point" => {
                i += 1;
                let spec = args.get(i).ok_or("missing --point OLD=NEW")?;
                let (old_s, new_s) = spec.split_once('=').ok_or("expected OLD=NEW")?;
                let old_t = Timestamp::parse_any(old_s).map_err(|e| e.to_string())?;
                let new_t = Timestamp::parse_any(new_s).map_err(|e| e.to_string())?;
                points.push((old_t, new_t));
            }
            "--piecewise" => piecewise = true,
            "--extrapolation" => {
                i += 1;
                let val = args.get(i).ok_or("missing --extrapolation value")?;
                extrapolation = subcore::ExtrapolationMode::parse(val)
                    .ok_or_else(|| format!("unknown extrapolation mode: {val}"))?;
            }
            other => return Err(format!("unknown flag: {other}")),
        }
        i += 1;
    }

    if let (Some(src), Some(dst)) = (fps_from, fps_to) {
        change_frame_rate(&mut report.subtitle, src, dst).map_err(|e| e.to_string())?;
    }
    if !points.is_empty() {
        if piecewise {
            let pw = subcore::PiecewiseSync::from_anchors(&points, extrapolation)
                .map_err(|e| e.to_string())?;
            println!("Applied piecewise sync across {} anchor(s)", pw.anchors().len());
            pw.apply(&mut report.subtitle);
        } else {
            let model = LinearSync::fit_points(&points).map_err(|e| e.to_string())?;
            println!("Applied linear sync: scale={:.8}, offset_ms={:.2}", model.scale, model.offset_us / 1000.0);
            model.apply(&mut report.subtitle);
        }
    }

    reg.save_file(&report.subtitle, Path::new(output), None, &SaveOptions::default())
        .map_err(|e| e.to_string())?;
    println!("Saved synced subtitle to {output}");
    Ok(())
}

fn cmd_sync_ref(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 3 {
        return Err("usage: subtool sync-ref <target> <reference> <output> [--no-fps] [--no-cuts] [--snap-ms MS] [--dry-run]".into());
    }
    let mut opts = subcore::ReferenceSyncOptions::default();
    let mut i = 3;
    while i < args.len() {
        match args[i].as_str() {
            "--no-fps" => opts.detect_fps_drift = false,
            "--no-cuts" => opts.detect_mid_movie_cuts = false,
            "--dry-run" => opts.dry_run = true,
            "--snap-ms" => {
                i += 1;
                opts.snap_threshold_ms = args
                    .get(i)
                    .ok_or("missing --snap-ms value")?
                    .parse()
                    .map_err(|_| "invalid --snap-ms")?;
            }
            other => return Err(format!("unknown flag: {other}")),
        }
        i += 1;
    }

    let mut target_rep = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let ref_rep = reg
        .parse_file(Path::new(&args[1]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let rep = subcore::sync_via_other_subtitle(&mut target_rep.subtitle, &ref_rep.subtitle, &opts)
        .map_err(|e| e.to_string())?;
    println!(
        "Reference sync ({:?}): scale={:.6}, offset={:.1}ms, overlap {:.1}% -> {:.1}%, cuts={}, matched={}",
        rep.mode,
        rep.detected_scale,
        rep.global_offset_ms,
        rep.before_score * 100.0,
        rep.confidence * 100.0,
        rep.detected_cuts,
        rep.matched_cues
    );
    if !opts.dry_run {
        reg.save_file(
            &target_rep.subtitle,
            Path::new(&args[2]),
            None,
            &SaveOptions::default(),
        )
        .map_err(|e| e.to_string())?;
        println!("Saved reference-synced subtitle to {}", args[2]);
    }
    Ok(())
}

fn cmd_merge_bilingual(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 3 {
        return Err("usage: subtool merge-bilingual <primary> <secondary> <output> [--color #FFFF00]".into());
    }
    let color = if args.len() >= 5 && args[3] == "--color" {
        Some(args[4].as_str())
    } else {
        None
    };
    let p = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let s = reg
        .parse_file(Path::new(&args[1]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let merged = merge_bilingual(&p.subtitle, &s.subtitle, color, Timestamp::from_millis(250));
    reg.save_file(&merged, Path::new(&args[2]), None, &SaveOptions::default())
        .map_err(|e| e.to_string())?;
    println!("Merged {} bilingual cues -> {}", merged.len(), args[2]);
    Ok(())
}

fn cmd_replace(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 4 {
        return Err("usage: subtool replace <input> <output> <find> <replace> [--regex] [--case-sensitive] [--whole-word] [--dot-all]".into());
    }
    let mut use_regex = false;
    let mut case_sensitive = false;
    let mut whole_word = false;
    let mut dot_all = false;
    for flag in &args[4..] {
        match flag.as_str() {
            "--regex" => use_regex = true,
            "--case-sensitive" => case_sensitive = true,
            "--whole-word" => whole_word = true,
            "--dot-all" => dot_all = true,
            other => return Err(format!("unknown flag: {other}")),
        }
    }
    let mut report = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let n = if use_regex {
        let ropts = subcore::RegexSearchOptions {
            case_sensitive,
            multiline: true,
            dot_all,
            ignore_tags: false,
            max_replacements_per_cue: None,
        };
        subcore::replace_regex(&mut report.subtitle, &args[2], &args[3], &ropts)
            .map_err(|e| e.to_string())?
    } else {
        let opts = SearchOptions {
            case_sensitive,
            whole_word,
            ignore_tags: true,
        };
        replace_all(&mut report.subtitle, &args[2], &args[3], &opts)
    };
    reg.save_file(&report.subtitle, Path::new(&args[1]), None, &SaveOptions::default())
        .map_err(|e| e.to_string())?;
    println!("Replaced {n} occurrence(s) -> {}", args[1]);
    Ok(())
}

fn cmd_multi_replace(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool multi-replace <input> <output> [--xml rules.xml | --preset common|persian] [--dry-run]".into());
    }
    let mut xml_path: Option<&str> = None;
    let mut preset: Option<&str> = None;
    let mut dry_run = false;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--xml" if i + 1 < args.len() => {
                xml_path = Some(&args[i + 1]);
                i += 2;
            }
            "--preset" if i + 1 < args.len() => {
                preset = Some(&args[i + 1]);
                i += 2;
            }
            "--dry-run" => {
                dry_run = true;
                i += 1;
            }
            other => return Err(format!("unknown flag: {other}")),
        }
    }
    let set = if let Some(xp) = xml_path {
        let xml = std::fs::read_to_string(xp).map_err(|e| e.to_string())?;
        subcore::MultipleReplaceSet::from_subtitle_edit_xml(&xml)
    } else {
        match preset.unwrap_or("common") {
            "common" => subcore::MultipleReplaceSet::preset_common_cleanup(),
            "persian" | "fa" => subcore::MultipleReplaceSet::preset_persian_cleanup(),
            other => return Err(format!("unknown preset: {other}")),
        }
    };
    let mut rep = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let mr = set
        .apply(&mut rep.subtitle, dry_run)
        .map_err(|e| e.to_string())?;
    println!(
        "MultipleReplace ({}): {} replacement(s) across {} cue(s)",
        if dry_run { "dry-run" } else { "applied" },
        mr.total_replacements,
        mr.cues_changed
    );
    if !dry_run {
        reg.save_file(&rep.subtitle, Path::new(&args[1]), None, &SaveOptions::default())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn cmd_tracks(args: &[String]) -> Result<(), String> {
    let path = args.first().ok_or("missing <video> path")?;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let tracks = subcore::containers::list_subtitle_tracks(&bytes).map_err(|e| e.to_string())?;
    if tracks.is_empty() {
        println!("No subtitle tracks found in {path}");
        return Ok(());
    }
    println!("{:<8} {:<16} {:<8} {:<6} NAME", "TRACK", "CODEC", "LANG", "TEXT");
    for t in tracks {
        println!(
            "{:<8} {:<16} {:<8} {:<6} {}",
            t.track_number,
            t.codec_id,
            t.language.as_deref().unwrap_or("-"),
            if t.is_text { "yes" } else { "no" },
            t.name.as_deref().unwrap_or("")
        );
    }
    Ok(())
}

fn cmd_extract(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool extract <video.mkv|video.mp4|video.ts> <output> [--track N] [--page 888]".into());
    }
    let mut track_opt: Option<u64> = None;
    let mut page_opt: Option<u16> = None;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--track" if i + 1 < args.len() => {
                track_opt = Some(args[i + 1].parse().map_err(|_| "invalid --track number")?);
                i += 2;
            }
            "--page" if i + 1 < args.len() => {
                page_opt = Some(args[i + 1].parse().map_err(|_| "invalid --page number")?);
                i += 2;
            }
            other => return Err(format!("unknown flag: {other}")),
        }
    }
    let bytes = std::fs::read(&args[0]).map_err(|e| e.to_string())?;
    let tracks = subcore::containers::list_subtitle_tracks(&bytes).map_err(|e| e.to_string())?;
    let track_no = match track_opt {
        Some(n) => n,
        None => tracks
            .iter()
            .find(|t| t.is_text)
            .map(|t| t.track_number)
            .ok_or("no extractable text subtitle track found")?,
    };
    let sub = if subcore::containers::detect_container(&bytes)
        == Some(subcore::containers::ContainerKind::TransportStream)
    {
        subcore::containers::ts::extract_teletext_subtitle(&bytes, Some(track_no as u16), page_opt)
            .map_err(|e| e.to_string())?
    } else {
        subcore::containers::extract_subtitle_track(&bytes, track_no)
            .map_err(|e| e.to_string())?
    };
    reg.save_file(&sub, Path::new(&args[1]), None, &SaveOptions::default())
        .map_err(|e| e.to_string())?;
    println!(
        "Extracted track #{track_no} ({} cues) -> {}",
        sub.len(),
        args[1]
    );
    Ok(())
}

fn cmd_detect_lang(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    let path = args.first().ok_or("missing <input> path")?;
    let rep = reg
        .parse_file(Path::new(path), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let from_file = subcore::detect_language_from_filename(path);
    match subcore::detect_language_from_subtitle(&rep.subtitle) {
        Some(d) => {
            println!(
                "Language: {} ({} / {}) | RTL: {} | Confidence: {:.0}%",
                d.info.name,
                d.info.iso639_1,
                d.info.iso639_2,
                d.info.is_rtl,
                d.confidence * 100.0
            );
        }
        None => {
            if let Some(f) = from_file {
                println!(
                    "Language (from filename): {} ({} / {}) | RTL: {}",
                    f.name, f.iso639_1, f.iso639_2, f.is_rtl
                );
            } else {
                println!("Language: unknown");
            }
        }
    }
    Ok(())
}

fn cmd_diff(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool diff <file_a> <file_b>".into());
    }
    let a = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let b = reg
        .parse_file(Path::new(&args[1]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let d = subcore::diff_subtitles(&a.subtitle, &b.subtitle);
    println!(
        "Unchanged: {} | Modified: {} | Added: {} | Removed: {}",
        d.unchanged, d.modified, d.added, d.removed
    );
    Ok(())
}

fn cmd_movie_hash(args: &[String]) -> Result<(), String> {
    let path = args.first().ok_or("missing <video> path")?;
    let hash = subcore::movie_hash_file(Path::new(path)).map_err(|e| e.to_string())?;
    println!("{hash}");
    Ok(())
}

fn cmd_strip_formatting(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool strip-formatting <input> <output> [--rules all|italic,color,...]".into());
    }
    let mut rules_s = "all";
    let mut i = 2;
    while i < args.len() {
        if args[i] == "--rules" && i + 1 < args.len() {
            rules_s = &args[i + 1];
            i += 2;
        } else {
            i += 1;
        }
    }
    let mut rep = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let flags = subcore::RemoveFormattingFlags::parse_list(rules_s);
    let n = subcore::remove_formatting_subtitle(&mut rep.subtitle, flags);
    reg.save_file(&rep.subtitle, Path::new(&args[1]), None, &SaveOptions::default())
        .map_err(|e| e.to_string())?;
    println!("Stripped formatting on {n} cue(s) -> {}", args[1]);
    Ok(())
}

fn cmd_sort(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool sort <input> <output> [--by start|end|duration|text|lines|cps|cpl|style|actor] [--desc]".into());
    }
    let mut by_s = "start";
    let mut desc = false;
    let mut i = 2;
    while i < args.len() {
        if args[i] == "--by" && i + 1 < args.len() {
            by_s = &args[i + 1];
            i += 2;
        } else if args[i] == "--desc" {
            desc = true;
            i += 1;
        } else {
            i += 1;
        }
    }
    let by = subcore::tools::SortBy::parse(by_s)
        .ok_or_else(|| format!("unknown sort key: {by_s}"))?;
    let mut rep = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    subcore::tools::sort_cues(&mut rep.subtitle, by, desc);
    reg.save_file(&rep.subtitle, Path::new(&args[1]), None, &SaveOptions::default())
        .map_err(|e| e.to_string())?;
    println!("Sorted {} cue(s) by {by_s} -> {}", rep.subtitle.len(), args[1]);
    Ok(())
}

fn cmd_casing(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool casing <input> <output> [--mode normal|names|upper|lower|title]".into());
    }
    let mut mode_s = "normal";
    let mut i = 2;
    while i < args.len() {
        if args[i] == "--mode" && i + 1 < args.len() {
            mode_s = &args[i + 1];
            i += 2;
        } else {
            i += 1;
        }
    }
    let mode = subcore::CasingMode::parse(mode_s)
        .ok_or_else(|| format!("unknown casing mode: {mode_s}"))?;
    let mut rep = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let names = subcore::NameList::builtin_default();
    let abbrevs = subcore::AbbreviationList::builtin_default();
    let n = subcore::change_casing(&mut rep.subtitle, mode, &names, &abbrevs);
    reg.save_file(&rep.subtitle, Path::new(&args[1]), None, &SaveOptions::default())
        .map_err(|e| e.to_string())?;
    println!("Updated casing on {n} cue(s) -> {}", args[1]);
    Ok(())
}

fn cmd_dialog_style(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool dialog-style <input> <output> [--style both-space|both-no-space|second-space|second-no-space]".into());
    }
    let mut style_s = "both-space";
    let mut i = 2;
    while i < args.len() {
        if args[i] == "--style" && i + 1 < args.len() {
            style_s = &args[i + 1];
            i += 2;
        } else {
            i += 1;
        }
    }
    let style = subcore::DialogueStyle::parse(style_s)
        .ok_or_else(|| format!("unknown dialog style: {style_s}"))?;
    let mut rep = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let n = subcore::apply_dialogue_style(&mut rep.subtitle, style);
    reg.save_file(&rep.subtitle, Path::new(&args[1]), None, &SaveOptions::default())
        .map_err(|e| e.to_string())?;
    println!("Normalized dialogue dashes on {n} cue(s) -> {}", args[1]);
    Ok(())
}

fn cmd_merge_rollup(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool merge-rollup <input> <output> [--max-gap-ms 250]".into());
    }
    let mut max_gap_ms = 250i64;
    let mut i = 2;
    while i < args.len() {
        if args[i] == "--max-gap-ms" && i + 1 < args.len() {
            max_gap_ms = args[i + 1].parse().map_err(|_| "invalid --max-gap-ms")?;
            i += 2;
        } else {
            i += 1;
        }
    }
    let rep = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let merged = subcore::merge_lines_same_text(&rep.subtitle, max_gap_ms, true);
    reg.save_file(&merged, Path::new(&args[1]), None, &SaveOptions::default())
        .map_err(|e| e.to_string())?;
    println!(
        "Merged roll-up/duplicate cues: {} -> {} ({})",
        rep.subtitle.len(),
        merged.len(),
        args[1]
    );
    Ok(())
}

fn cmd_merge_short(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool merge-short <input> <output> [--max-gap-ms 500] [--max-cpl 42] [--all]".into());
    }
    let mut max_gap_ms = 500i64;
    let mut max_cpl = 42usize;
    let mut only_cont = true;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--max-gap-ms" if i + 1 < args.len() => {
                max_gap_ms = args[i + 1].parse().map_err(|_| "invalid --max-gap-ms")?;
                i += 2;
            }
            "--max-cpl" if i + 1 < args.len() => {
                max_cpl = args[i + 1].parse().map_err(|_| "invalid --max-cpl")?;
                i += 2;
            }
            "--all" => {
                only_cont = false;
                i += 1;
            }
            _ => i += 1,
        }
    }
    let rep = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let merged = subcore::merge_short_lines(&rep.subtitle, max_gap_ms, max_cpl, only_cont);
    reg.save_file(&merged, Path::new(&args[1]), None, &SaveOptions::default())
        .map_err(|e| e.to_string())?;
    println!(
        "Merged short lines: {} -> {} ({})",
        rep.subtitle.len(),
        merged.len(),
        args[1]
    );
    Ok(())
}

fn cmd_import_text(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool import-text <input.txt> <output.srt> [--mode auto|one-line|paragraph] [--cps 17]".into());
    }
    let mut opts = subcore::PlainTextImportOptions::default();
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--mode" if i + 1 < args.len() => {
                opts.split_mode = match args[i + 1].as_str() {
                    "one-line" | "line" => subcore::PlainTextSplitMode::OneLinePerCue,
                    "paragraph" | "para" => subcore::PlainTextSplitMode::ParagraphPerCue,
                    _ => subcore::PlainTextSplitMode::AutoSplit,
                };
                i += 2;
            }
            "--cps" if i + 1 < args.len() => {
                opts.target_cps = args[i + 1].parse().map_err(|_| "invalid --cps")?;
                i += 2;
            }
            _ => i += 1,
        }
    }
    let raw = std::fs::read_to_string(&args[0]).map_err(|e| e.to_string())?;
    let sub = subcore::import_plain_text(&raw, &opts);
    reg.save_file(&sub, Path::new(&args[1]), None, &SaveOptions::default())
        .map_err(|e| e.to_string())?;
    println!("Imported {} cue(s) -> {}", sub.len(), args[1]);
    Ok(())
}

fn cmd_split(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool split <input> <output-prefix> [--parts 2] [--no-rebase]".into());
    }
    let mut parts_n = 2usize;
    let mut rebase = true;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--parts" if i + 1 < args.len() => {
                parts_n = args[i + 1].parse().map_err(|_| "invalid --parts")?;
                i += 2;
            }
            "--no-rebase" => {
                rebase = false;
                i += 1;
            }
            _ => i += 1,
        }
    }
    let rep = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let parts = subcore::split_subtitle(
        &rep.subtitle,
        &subcore::SplitMode::ByPartCount {
            parts: parts_n,
            rebase_to_zero: rebase,
        },
    );
    for (idx, part) in parts.iter().enumerate() {
        let out_path = format!("{}_part{}.srt", args[1], idx + 1);
        reg.save_file(part, Path::new(&out_path), None, &SaveOptions::default())
            .map_err(|e| e.to_string())?;
        println!("Wrote {} cue(s) -> {out_path}", part.len());
    }
    Ok(())
}

fn cmd_waveform(args: &[String]) -> Result<(), String> {
    let path = args.first().ok_or("usage: subtool waveform <audio.wav> [--pps 50] [--vad]")?;
    let mut pps = 50u32;
    let mut run_vad = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--pps" if i + 1 < args.len() => {
                pps = args[i + 1].parse().map_err(|_| "invalid --pps")?;
                i += 2;
            }
            "--vad" => {
                run_vad = true;
                i += 1;
            }
            _ => i += 1,
        }
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let wf = subcore::extract_wav_peaks(&bytes, pps).map_err(|e| e.to_string())?;
    println!(
        "WAV: {} Hz, {} ch, {}-bit | Duration: {} | Peaks: {} ({}/s)",
        wf.info.sample_rate,
        wf.info.channels,
        wf.info.bits_per_sample,
        wf.info.duration.format_srt(),
        wf.peaks.len(),
        wf.peaks_per_second
    );
    if run_vad {
        let regions = subcore::detect_speech_regions(&wf, &subcore::VadOptions::default());
        println!("Detected {} speech region(s):", regions.len());
        for (idx, r) in regions.iter().enumerate() {
            println!(
                "  #{}: {} --> {} (peak rms {:.3})",
                idx + 1,
                r.start.format_srt(),
                r.end.format_srt(),
                r.peak_rms
            );
        }
    }
    Ok(())
}

fn cmd_bookmarks(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    let path = args.first().ok_or("usage: subtool bookmarks <input.subjson>")?;
    let rep = reg
        .parse_file(Path::new(path), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let list = subcore::list_bookmarks(&rep.subtitle);
    if list.is_empty() {
        println!("No bookmarks found in {path}");
    } else {
        print!("{}", subcore::export_bookmarks_text(&rep.subtitle));
    }
    Ok(())
}

fn cmd_strip_comments(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool strip-comments <input> <output>".into());
    }
    let mut rep = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let removed = subcore::strip_comments(&mut rep.subtitle);
    reg.save_file(&rep.subtitle, Path::new(&args[1]), None, &SaveOptions::default())
        .map_err(|e| e.to_string())?;
    println!("Stripped {removed} comment cue(s) -> {}", args[1]);
    Ok(())
}

fn cmd_assa_resample(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool assa-resample <input.ass> <output.ass> --width W --height H [--layout-width LW --layout-height LH]".into());
    }
    let mut width: Option<u32> = None;
    let mut height: Option<u32> = None;
    let mut layout_w: Option<u32> = None;
    let mut layout_h: Option<u32> = None;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--width" if i + 1 < args.len() => {
                width = Some(args[i + 1].parse().map_err(|_| "invalid --width")?);
                i += 2;
            }
            "--height" if i + 1 < args.len() => {
                height = Some(args[i + 1].parse().map_err(|_| "invalid --height")?);
                i += 2;
            }
            "--layout-width" if i + 1 < args.len() => {
                layout_w = Some(args[i + 1].parse().map_err(|_| "invalid --layout-width")?);
                i += 2;
            }
            "--layout-height" if i + 1 < args.len() => {
                layout_h = Some(args[i + 1].parse().map_err(|_| "invalid --layout-height")?);
                i += 2;
            }
            other => return Err(format!("unknown flag: {other}")),
        }
    }
    let w = width.ok_or("missing --width")?;
    let h = height.ok_or("missing --height")?;
    let mut rep = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let changed = subcore::resample_ass_full(&mut rep.subtitle, w, h).map_err(|e| e.to_string())?;
    if let (Some(lw), Some(lh)) = (layout_w, layout_h) {
        subcore::set_layout_resolution(&mut rep.subtitle, lw, lh);
    }
    reg.save_file(&rep.subtitle, Path::new(&args[1]), Some("ass"), &SaveOptions::default())
        .map_err(|e| e.to_string())?;
    println!("Resampled ASS to {w}x{h} ({changed} cue(s) updated) -> {}", args[1]);
    Ok(())
}

fn cmd_assa_karaoke(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool assa-karaoke <input> <output.ass> [--kind k|kf|ko|K] [--strip]".into());
    }
    let mut kind = subcore::KaraokeKind::Kf;
    let mut strip = false;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--kind" if i + 1 < args.len() => {
                kind = subcore::KaraokeKind::parse(&args[i + 1])
                    .ok_or_else(|| format!("unknown karaoke kind: {}", args[i + 1]))?;
                i += 2;
            }
            "--strip" => {
                strip = true;
                i += 1;
            }
            other => return Err(format!("unknown flag: {other}")),
        }
    }
    let mut rep = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    for cue in &mut rep.subtitle.cues {
        cue.text = if strip {
            subcore::strip_karaoke(&cue.text)
        } else {
            subcore::generate_word_karaoke(cue, kind)
        };
    }
    reg.save_file(&rep.subtitle, Path::new(&args[1]), Some("ass"), &SaveOptions::default())
        .map_err(|e| e.to_string())?;
    println!(
        "{} karaoke on {} cue(s) -> {}",
        if strip { "Stripped" } else { "Generated" },
        rep.subtitle.len(),
        args[1]
    );
    Ok(())
}

fn cmd_assa_strip_comments(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool assa-strip-comments <input.ass> <output.ass>".into());
    }
    let rep = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let cleaned = subcore::remove_comment_blocks_subtitle(&rep.subtitle);
    let dropped = rep.subtitle.len().saturating_sub(cleaned.len());
    reg.save_file(&cleaned, Path::new(&args[1]), Some("ass"), &SaveOptions::default())
        .map_err(|e| e.to_string())?;
    println!(
        "Stripped inline ASS comment blocks ({dropped} comment-only cue(s) dropped) -> {}",
        args[1]
    );
    Ok(())
}

fn cmd_persian_fix(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool persian-fix <input> <output> [--preset standard|strict|minimal] [--digits keep|persian|latin] [--ezafe hamza|ye|keep] [--guillemets] [--select SPEC] [--dry-run]".into());
    }
    let mut opts = subcore::PersianOrthographyOptions::standard();
    let mut sel = subcore::CueSelection::All;
    let mut dry_run = false;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--preset" if i + 1 < args.len() => {
                opts = subcore::PersianOrthographyOptions::by_preset(&args[i + 1])
                    .ok_or_else(|| format!("unknown preset: {}", args[i + 1]))?;
                i += 2;
            }
            "--digits" if i + 1 < args.len() => {
                opts.digits = subcore::DigitStyle::parse(&args[i + 1])
                    .ok_or_else(|| format!("unknown --digits value: {}", args[i + 1]))?;
                i += 2;
            }
            "--ezafe" if i + 1 < args.len() => {
                opts.ezafe_style = subcore::EzafeStyle::parse(&args[i + 1])
                    .ok_or_else(|| format!("unknown --ezafe value: {}", args[i + 1]))?;
                i += 2;
            }
            "--guillemets" => {
                opts.convert_quotes_to_guillemets = true;
                i += 1;
            }
            "--select" if i + 1 < args.len() => {
                sel = subcore::CueSelection::parse_one_based_spec(&args[i + 1])
                    .map_err(|e| e.to_string())?;
                i += 2;
            }
            "--dry-run" => {
                dry_run = true;
                i += 1;
            }
            other => return Err(format!("unknown flag: {other}")),
        }
    }
    let mut rep = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let p_rep = subcore::normalize_persian_subtitle(&mut rep.subtitle, &sel, &opts, dry_run);
    println!(
        "Persian orthography ({}): {} cue(s) modified",
        if dry_run { "dry-run" } else { "applied" },
        p_rep.changes.len()
    );
    if !dry_run {
        reg.save_file(&rep.subtitle, Path::new(&args[1]), None, &SaveOptions::default())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn cmd_ocr_fix(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage: subtool ocr-fix <input> <output> [--lang auto|en|fa] [--xml rules.xml] [--select SPEC] [--dry-run]".into());
    }
    let mut lang = "auto";
    let mut xml_path: Option<&str> = None;
    let mut sel = subcore::CueSelection::All;
    let mut dry_run = false;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--lang" if i + 1 < args.len() => {
                lang = &args[i + 1];
                i += 2;
            }
            "--xml" if i + 1 < args.len() => {
                xml_path = Some(&args[i + 1]);
                i += 2;
            }
            "--select" if i + 1 < args.len() => {
                sel = subcore::CueSelection::parse_one_based_spec(&args[i + 1])
                    .map_err(|e| e.to_string())?;
                i += 2;
            }
            "--dry-run" => {
                dry_run = true;
                i += 1;
            }
            other => return Err(format!("unknown flag: {other}")),
        }
    }
    let mut rep = reg
        .parse_file(Path::new(&args[0]), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let sample: String = rep
        .subtitle
        .cues
        .iter()
        .take(40)
        .map(|c| c.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let mut engine = subcore::OcrFixEngine::for_language(lang, &sample);
    if let Some(xp) = xml_path {
        let xml = std::fs::read_to_string(xp).map_err(|e| e.to_string())?;
        engine
            .replace_list
            .merge(subcore::OcrFixReplaceList::from_subtitle_edit_xml(&xml));
    }
    let o_rep = engine.fix_subtitle(&mut rep.subtitle, &sel, dry_run);
    println!(
        "OcrFixEngine ({}): {} cue(s) repaired",
        if dry_run { "dry-run" } else { "applied" },
        o_rep.changes.len()
    );
    if !dry_run {
        reg.save_file(&rep.subtitle, Path::new(&args[1]), None, &SaveOptions::default())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn cmd_ocr_check(reg: &FormatRegistry, args: &[String]) -> Result<(), String> {
    let path = args
        .first()
        .ok_or("usage: subtool ocr-check <input> [--lang auto|en|fa] [--limit 30]")?;
    let mut lang = "auto";
    let mut limit = 30usize;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--lang" if i + 1 < args.len() => {
                lang = &args[i + 1];
                i += 2;
            }
            "--limit" if i + 1 < args.len() => {
                limit = args[i + 1].parse().map_err(|_| "invalid --limit")?;
                i += 2;
            }
            other => return Err(format!("unknown flag: {other}")),
        }
    }
    let rep = reg
        .parse_file(Path::new(path), &ParseOptions::default())
        .map_err(|e| e.to_string())?;
    let sample: String = rep
        .subtitle
        .cues
        .iter()
        .take(40)
        .map(|c| c.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let engine = subcore::OcrFixEngine::for_language(lang, &sample);
    let hits = engine.find_unknown_words(&rep.subtitle, &subcore::CueSelection::All, 5);
    println!("Unknown words found: {}", hits.len());
    for h in hits.iter().take(limit) {
        println!(
            "  [cue #{}] {:?} -> {:?}",
            h.cue_number, h.word, h.suggestions
        );
    }
    Ok(())
}

fn cmd_batch_convert(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return Err("usage: subtool batch-convert <inputs...> --to <format> [--out-dir DIR] [--recursive] [--suffix .clean] [--overwrite] [--dry-run]".into());
    }
    let mut inputs: Vec<std::path::PathBuf> = Vec::new();
    let mut opts = subcore::BatchOptions::default();
    let mut pipe = subcore::BatchPipeline::default();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--to" | "--format" if i + 1 < args.len() => {
                opts.target_format = args[i + 1].clone();
                i += 2;
            }
            "--out-dir" if i + 1 < args.len() => {
                opts.output_dir = Some(std::path::PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--recursive" | "-r" => {
                opts.recursive = true;
                i += 1;
            }
            "--suffix" if i + 1 < args.len() => {
                opts.suffix = args[i + 1].clone();
                i += 2;
            }
            "--encoding" if i + 1 < args.len() => {
                opts.save_options.encoding =
                    Encoding::parse(&args[i + 1]).map_err(|e| e.to_string())?;
                i += 2;
            }
            "--fps" if i + 1 < args.len() => {
                opts.save_options.frame_rate =
                    Some(FrameRate::parse(&args[i + 1]).map_err(|e| e.to_string())?);
                i += 2;
            }
            "--fix-rules" if i + 1 < args.len() => {
                let list = &args[i + 1];
                let rules = if list.eq_ignore_ascii_case("all") {
                    FixRule::all_rules()
                } else {
                    let mut out = Vec::new();
                    for tok in list.split(',') {
                        out.push(
                            FixRule::from_id(tok)
                                .ok_or_else(|| format!("unknown fix rule: {tok}"))?,
                        );
                    }
                    out
                };
                pipe.fix_options = Some(FixOptions {
                    rules,
                    ..FixOptions::default()
                });
                i += 2;
            }
            "--persian" if i + 1 < args.len() => {
                pipe.persian = Some(
                    subcore::PersianOrthographyOptions::by_preset(&args[i + 1])
                        .ok_or_else(|| format!("unknown Persian preset: {}", args[i + 1]))?,
                );
                i += 2;
            }
            "--ocr" if i + 1 < args.len() => {
                pipe.ocr_fix_language = Some(args[i + 1].clone());
                i += 2;
            }
            "--shift-ms" if i + 1 < args.len() => {
                pipe.shift_ms = Some(args[i + 1].parse().map_err(|_| "invalid --shift-ms")?);
                i += 2;
            }
            "--qc" if i + 1 < args.len() => {
                pipe.qc_profile = Some(args[i + 1].clone());
                i += 2;
            }
            "--overwrite" => {
                opts.overwrite = true;
                i += 1;
            }
            "--dry-run" => {
                opts.dry_run = true;
                i += 1;
            }
            other if other.starts_with("--") => return Err(format!("unknown flag: {other}")),
            path_arg => {
                inputs.push(std::path::PathBuf::from(path_arg));
                i += 1;
            }
        }
    }
    if inputs.is_empty() {
        return Err("provide at least one input file or directory".into());
    }
    opts.pipeline = pipe;

    let rep = subcore::batch_convert(&inputs, &opts).map_err(|e| e.to_string())?;
    println!(
        "Batch convert ({} -> {}): total={} succeeded={} skipped={} failed={}",
        if rep.dry_run { "dry-run" } else { "written" },
        opts.target_format,
        rep.total,
        rep.succeeded,
        rep.skipped,
        rep.failed
    );
    for f in &rep.files {
        println!(
            "  [{:?}] {} -> {} ({} -> {} cues, qc_err={}, qc_warn={})",
            f.status,
            f.input_path.display(),
            f.output_path.display(),
            f.cue_count_before,
            f.cue_count_after,
            f.qc_errors,
            f.qc_warnings
        );
    }
    Ok(())
}

fn cmd_serve() -> Result<(), String> {
    use std::io::{BufRead, Write};
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    let mut host = subcore::SessionHost::new();

    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let resp = host.handle_json(trimmed);
        writeln!(out, "{resp}").map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}
