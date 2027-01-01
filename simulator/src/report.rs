//! Structured bug extraction, panic capture, and zero-dependency JSON reporting.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Instant;

thread_local! {
    static LAST_PANIC_INFO: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Installs a global panic hook that records exact `file:line:col` and message into thread-local
/// storage so `run_guarded` can extract rich diagnostics without aborting the shard.
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "<unknown>".into());
        let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "<non-string panic payload>".into()
        };
        LAST_PANIC_INFO.with(|slot| {
            *slot.borrow_mut() = Some(format!("{loc}: {msg}"));
        });
    }));
}

/// Severity/category of an extracted bug.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BugKind {
    Panic,
    InvariantViolation,
    IdempotencyViolation,
    DifferentialMismatch,
    PerformanceBudgetExceeded,
    MemoryOrBoundViolation,
}

impl BugKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Panic => "panic",
            Self::InvariantViolation => "invariant",
            Self::IdempotencyViolation => "idempotency",
            Self::DifferentialMismatch => "differential",
            Self::PerformanceBudgetExceeded => "performance",
            Self::MemoryOrBoundViolation => "memory_bound",
        }
    }
}

/// One reproducible defect discovered by the simulator.
#[derive(Debug, Clone)]
pub struct BugFinding {
    pub suite: String,
    pub subcase: String,
    pub kind: BugKind,
    pub seed: u64,
    pub iteration: u64,
    pub message: String,
    pub reproducer: String,
}

/// Mutable execution context passed to every simulation suite.
pub struct SimContext {
    pub suite_id: String,
    pub base_seed: u64,
    pub iterations: u64,
    pub fail_fast: bool,
    pub cases_executed: u64,
    pub max_case_us: u64,
    pub bugs: Vec<BugFinding>,
    started_at: Instant,
    max_bugs_stored: usize,
}

impl SimContext {
    pub fn new(suite_id: &str, base_seed: u64, iterations: u64, fail_fast: bool) -> Self {
        Self {
            suite_id: suite_id.to_string(),
            base_seed,
            iterations,
            fail_fast,
            cases_executed: 0,
            max_case_us: 0,
            bugs: Vec::new(),
            started_at: Instant::now(),
            max_bugs_stored: 100,
        }
    }

    pub fn should_stop(&self) -> bool {
        (self.fail_fast && !self.bugs.is_empty()) || self.bugs.len() >= self.max_bugs_stored
    }

    /// Runs a single simulation step inside `catch_unwind`, timing it and automatically
    /// recording any panic as a reproducible [`BugFinding`].
    pub fn run_case<F>(&mut self, subcase: &str, iteration: u64, reproducer: impl FnOnce() -> String, f: F)
    where
        F: FnOnce(&mut CaseOracle),
    {
        if self.should_stop() {
            return;
        }
        self.cases_executed += 1;
        LAST_PANIC_INFO.with(|slot| *slot.borrow_mut() = None);

        let mut oracle = CaseOracle::default();
        let t0 = Instant::now();
        let res = catch_unwind(AssertUnwindSafe(|| f(&mut oracle)));
        let elapsed_us = t0.elapsed().as_micros() as u64;
        if elapsed_us > self.max_case_us {
            self.max_case_us = elapsed_us;
        }

        match res {
            Ok(()) => {
                if !oracle.failures.is_empty() {
                    let repro = reproducer();
                    for (kind, msg) in oracle.failures {
                        if self.bugs.len() < self.max_bugs_stored {
                            self.bugs.push(BugFinding {
                                suite: self.suite_id.clone(),
                                subcase: subcase.to_string(),
                                kind,
                                seed: self.base_seed,
                                iteration,
                                message: msg,
                                reproducer: repro.clone(),
                            });
                        }
                    }
                }
            }
            Err(_) => {
                let panic_msg = LAST_PANIC_INFO
                    .with(|slot| slot.borrow_mut().take())
                    .unwrap_or_else(|| "panic with unknown location".into());
                if self.bugs.len() < self.max_bugs_stored {
                    self.bugs.push(BugFinding {
                        suite: self.suite_id.clone(),
                        subcase: subcase.to_string(),
                        kind: BugKind::Panic,
                        seed: self.base_seed,
                        iteration,
                        message: panic_msg,
                        reproducer: reproducer(),
                    });
                }
            }
        }
    }

    pub fn elapsed_ms(&self) -> u64 {
        self.started_at.elapsed().as_millis() as u64
    }

    /// Serializes the complete suite report to compact JSON (zero external dependencies).
    pub fn to_json(&self) -> String {
        let mut out = String::from("{");
        push_kv_str(&mut out, "suite", &self.suite_id, true);
        push_kv_u64(&mut out, "seed", self.base_seed, false);
        push_kv_u64(&mut out, "iterations", self.iterations, false);
        push_kv_u64(&mut out, "cases_executed", self.cases_executed, false);
        push_kv_u64(&mut out, "elapsed_ms", self.elapsed_ms(), false);
        push_kv_u64(&mut out, "max_case_us", self.max_case_us, false);
        push_kv_u64(&mut out, "bug_count", self.bugs.len() as u64, false);
        out.push_str(",\"bugs\":[");
        for (i, b) in self.bugs.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push('{');
            push_kv_str(&mut out, "suite", &b.suite, true);
            push_kv_str(&mut out, "subcase", &b.subcase, false);
            push_kv_str(&mut out, "kind", b.kind.as_str(), false);
            push_kv_u64(&mut out, "seed", b.seed, false);
            push_kv_u64(&mut out, "iteration", b.iteration, false);
            push_kv_str(&mut out, "message", &b.message, false);
            push_kv_str(&mut out, "reproducer", &b.reproducer, false);
            out.push('}');
        }
        out.push_str("]}");
        out
    }
}

/// Assertion collector inside a guarded simulation case (records violations without panicking).
#[derive(Default)]
pub struct CaseOracle {
    failures: Vec<(BugKind, String)>,
}

impl CaseOracle {
    pub fn check(&mut self, cond: bool, kind: BugKind, msg: impl FnOnce() -> String) {
        if !cond {
            self.failures.push((kind, msg()));
        }
    }

    #[allow(dead_code)]
    pub fn fail(&mut self, kind: BugKind, msg: impl Into<String>) {
        self.failures.push((kind, msg.into()));
    }
}

fn write_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_kv_str(out: &mut String, k: &str, v: &str, first: bool) {
    if !first {
        out.push(',');
    }
    write_json_str(out, k);
    out.push(':');
    write_json_str(out, v);
}

fn push_kv_u64(out: &mut String, k: &str, v: u64, first: bool) {
    if !first {
        out.push(',');
    }
    write_json_str(out, k);
    out.push(':');
    out.push_str(&v.to_string());
}
