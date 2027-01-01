//! `se-sim` — 20-shard adversarial simulation, fuzzing, property-testing & stress harness
//! for `SE-Core` (`subcore`, `subbitmap`, `subffi`).
//!
//! Designed to saturate all 20 GitHub Actions workers in parallel (`--suite s01`..`s20`),
//! hunting panics, char-boundary bugs, integer overflows, ReDoS blowups, round-trip drift,
//! idempotency violations, state-machine Undo/Redo bugs, and memory/bound issues.

#![deny(unsafe_code)]

mod prng;
mod report;
mod suites;

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    report::install_panic_hook();

    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| matches!(a.as_str(), "-h" | "--help")) {
        print_help();
        return ExitCode::SUCCESS;
    }
    if args.first().map(String::as_str) == Some("list") {
        for s in suites::all_suites() {
            println!("{:<26} [{}] {}", s.id, s.index, s.description);
        }
        return ExitCode::SUCCESS;
    }

    let mut suite_arg = String::from("all");
    let mut seed: u64 = 0x5E_C0DE_2027_0101;
    let mut iterations: u64 = 2_000;
    let mut report_json: Option<PathBuf> = None;
    let mut fail_fast = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--suite" if i + 1 < args.len() => {
                suite_arg = args[i + 1].clone();
                i += 2;
            }
            "--seed" if i + 1 < args.len() => {
                let raw = args[i + 1].trim();
                seed = if let Some(hex) = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X"))
                {
                    u64::from_str_radix(hex, 16).unwrap_or(seed)
                } else {
                    raw.parse().unwrap_or(seed)
                };
                i += 2;
            }
            "--iterations" if i + 1 < args.len() => {
                iterations = args[i + 1].parse().unwrap_or(iterations).max(1);
                i += 2;
            }
            "--report-json" if i + 1 < args.len() => {
                report_json = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--fail-fast" => {
                fail_fast = true;
                i += 1;
            }
            other => {
                eprintln!("unknown argument: {other}");
                return ExitCode::FAILURE;
            }
        }
    }

    let selected: Vec<&suites::SuiteSpec> = if suite_arg.eq_ignore_ascii_case("all") {
        suites::all_suites().iter().collect()
    } else {
        suites::all_suites()
            .iter()
            .filter(|s| {
                s.id.eq_ignore_ascii_case(&suite_arg)
                    || s.id.starts_with(&format!("{suite_arg}_"))
            })
            .collect()
    };

    if selected.is_empty() {
        eprintln!("no matching suite for '{suite_arg}' (run `se-sim list`)");
        return ExitCode::FAILURE;
    }

    let mut total_cases = 0u64;
    let mut total_bugs = 0usize;
    let mut reports_json = Vec::new();

    for spec in selected {
        let mut ctx = report::SimContext::new(spec.id, seed, iterations, fail_fast);
        (spec.run)(&mut ctx);

        total_cases += ctx.cases_executed;
        total_bugs += ctx.bugs.len();
        let status = if ctx.bugs.is_empty() { "PASS" } else { "BUGS" };
        println!(
            "[{status}] {:<26} cases={:<8} elapsed={}ms max_case={}us bugs={}",
            spec.id,
            ctx.cases_executed,
            ctx.elapsed_ms(),
            ctx.max_case_us,
            ctx.bugs.len()
        );
        for (bi, bug) in ctx.bugs.iter().take(15).enumerate() {
            println!(
                "  BUG #{}: [{}] {} (seed=0x{:x} iter={}): {}\n    repro: {}",
                bi + 1,
                bug.kind.as_str(),
                bug.subcase,
                bug.seed,
                bug.iteration,
                bug.message,
                bug.reproducer
            );
        }
        reports_json.push(ctx.to_json());
    }

    if let Some(path) = report_json {
        let body = if reports_json.len() == 1 {
            reports_json.into_iter().next().unwrap_or_default()
        } else {
            format!("[{}]", reports_json.join(","))
        };
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(e) = std::fs::write(&path, body) {
            eprintln!("failed writing JSON report {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
    }

    println!("=== SUMMARY: total_cases={total_cases} total_bugs={total_bugs} ===");
    if total_bugs == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn print_help() {
    println!(
        "\
se-sim — 20-shard adversarial simulator for SE-Core

USAGE:
  se-sim list
  se-sim --suite <s01..s20|full_id|all> [--seed 0x...] [--iterations N] [--report-json PATH] [--fail-fast]"
    );
}
