//! Shard 07: Linear-time PikeVM Regex adversarial ReDoS bomb gauntlet, lookahead/lookbehind,
//! Unicode properties, case escapes & random pattern/text fuzzing.

use crate::prng::{Rng, truncate_utf8};
use crate::report::{BugKind, SimContext};
use std::time::Instant;
use subcore::regex::{
    Regex, RegexOptions, build_whole_word_pattern, count_newline_safe, escape_regex,
    fix_newline_pattern, replace_newline_safe,
};
use subcore::search::{RegexSearchOptions, SearchOptions, find_all, find_regex, replace_all, replace_regex};

const REDOS_BOMBS: &[(&str, &str)] = &[
    ("(a+)+b", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaac"),
    ("((a*)*)*b", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaac"),
    ("(a|aa)+b", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaac"),
    ("([a-zA-Z]+)*!", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaac"),
    ("(a+){1,5}b", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaac"),
    ("^(a+)+$", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab"),
    ("(.*a){15}b", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaac"),
    ("(?<=a+)(a+)+b", "aaaaaaaaaaaaaaaaaaaaaaaaaac"),
    ("(?:a|a?)+b", "aaaaaaaaaaaaaaaaaaaaaaaaaac"),
    ("\\p{Arabic}+\\s+\\p{Arabic}+", "سلام دنیا تست بسیار طولانی متن فارسی بدون تطابق 12345"),
];

pub fn run(ctx: &mut SimContext) {
    // 1. Deterministic ReDoS bomb deadline gauntlet (MUST stay linear-time < 100ms each!)
    for (idx, &(pat, input)) in REDOS_BOMBS.iter().enumerate() {
        ctx.run_case(
            "redos_bomb_deadline",
            idx as u64,
            || format!("pat={pat:?} input_len={}", input.len()),
            |oracle| {
                let t0 = Instant::now();
                if let Ok(rx) = Regex::new(pat) {
                    let _ = rx.is_match(input);
                    let _ = rx.find_all(input);
                    let _ = rx.replace_all(input, "X");
                }
                let ms = t0.elapsed().as_millis();
                oracle.check(
                    ms < 150,
                    BugKind::PerformanceBudgetExceeded,
                    || format!("ReDoS bomb took {ms}ms (> 150ms) on pat={pat:?}"),
                );
            },
        );
    }

    // 2. Random adversarial regex pattern compilation + execution + replacement fuzzing
    const PAT_ATOMS: &[&str] = &[
        "a", "b", ".", "\\d", "\\w", "\\s", "\\D", "\\W", "\\S", "\\b", "\\B", "^", "$",
        "\\p{L}", "\\p{Arabic}", "\\p{N}", "\\P{L}", "[a-z]", "[^0-9]", "[\\w-]", "(", ")",
        "(?:", "(?P<g>", "(?=", "(?!", "(?<=", "(?<!", "|", "*", "+", "?", "*?", "+?", "??",
        "{0,3}", "{2,5}", "{1,}", "\\n", "\\r", "\\t", "\\\\", "[", "]", "{", "}", "\\1",
    ];
    const REPL_ATOMS: &[&str] = &[
        "$0", "$1", "${1}", "$g", "\\u", "\\l", "\\U", "\\L", "\\E", "{\\u1}", "{\\u0}", "X", "\\n", "$$",
    ];

    for iter in 0..ctx.iterations {
        if ctx.should_stop() {
            break;
        }
        let mut rng = Rng::derive(ctx.base_seed, 7, iter);

        let atom_count = 1 + rng.gen_range_usize(14);
        let mut pat = String::new();
        for _ in 0..atom_count {
            pat.push_str(rng.pick(PAT_ATOMS));
        }
        let mut repl = String::new();
        for _ in 0..(1 + rng.gen_range_usize(5)) {
            repl.push_str(rng.pick(REPL_ATOMS));
        }
        let text = rng.adversarial_text(16);

        ctx.run_case(
            "regex_fuzz_compile_and_exec",
            iter,
            || format!("pat={:?} repl={:?} text={:?}", pat, repl, truncate_utf8(&text, 64)),
            |oracle| {
                let opts = RegexOptions {
                    case_insensitive: rng.gen_bool(1, 2),
                    multiline: rng.gen_bool(1, 2),
                    dot_all: rng.gen_bool(1, 2),
                };
                let t0 = Instant::now();
                if let Ok(rx) = Regex::with_options(&pat, opts) {
                    let matches = rx.find_all(&text);
                    // Validate every returned match span is valid UTF-8 char boundary & non-overlapping
                    let mut prev_end = 0usize;
                    for m in &matches {
                        oracle.check(
                            m.start <= m.end
                                && m.end <= text.len()
                                && text.is_char_boundary(m.start)
                                && text.is_char_boundary(m.end),
                            BugKind::InvariantViolation,
                            || format!("invalid match span {}..{} on len {}", m.start, m.end, text.len()),
                        );
                        oracle.check(
                            m.start >= prev_end,
                            BugKind::InvariantViolation,
                            || format!("overlapping matches: prev_end={prev_end} > start={}", m.start),
                        );
                        prev_end = m.end;
                    }
                    let _ = rx.replace_n(&text, &repl, Some(32));
                    let _ = count_newline_safe(&rx, &text);
                    let _ = replace_newline_safe(&rx, &text, &repl, Some(32));
                }
                let ms = t0.elapsed().as_millis();
                oracle.check(
                    ms < 200,
                    BugKind::PerformanceBudgetExceeded,
                    || format!("random regex took {ms}ms (> 200ms) for pat={pat:?}"),
                );

                // Helpers: escape_regex literal MUST always compile and match itself!
                let lit = truncate_utf8(&text, 24);
                if !lit.is_empty() {
                    let esc = escape_regex(&lit);
                    let rx_lit = Regex::new(&esc);
                    oracle.check(
                        rx_lit.as_ref().is_ok_and(|r| r.is_match(&lit)),
                        BugKind::InvariantViolation,
                        || format!("escape_regex failed to match literal {lit:?} (esc={esc:?})"),
                    );
                    let _ = build_whole_word_pattern(&lit);
                    let _ = fix_newline_pattern(&pat);
                }
            },
        );

        // 3. Search & Replace on Subtitle with both literal and regex modes
        if iter % 5 == 0 {
            let mut sub = rng.adversarial_subtitle(8);
            let cue_count = sub.cues.len();
            let q = (*rng.pick(&["Hello", "سلام", "\\w+", "(\\p{Arabic}+)", "<i>", "a+"])).to_string();
            ctx.run_case(
                "subtitle_search_and_replace",
                iter,
                || format!("q={q:?} cues={cue_count}"),
                |_oracle| {
                    let _ = find_all(&sub, &q, &SearchOptions::default());
                    let _ = find_regex(&sub, &q, &RegexSearchOptions::default());
                    let _ = replace_all(&mut sub, &q, "REPL", &SearchOptions::default());
                    let _ = replace_regex(&mut sub, &q, "X", &RegexSearchOptions::default());
                },
            );
        }
    }
}
