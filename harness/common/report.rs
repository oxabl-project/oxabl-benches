//! Timing and reporting shared by the Rust throughput harnesses. Each harness
//! includes this file as `mod report;`; `scripts/base.sh` copies it into the
//! harness before the build.
//!
//! One result line per measurement, the same in every harness:
//! `name bytes= lines= | med= (min= max=, n=) | MB/s (MiB/s) | lines/s`.
//! `MB/s` is decimal (1 MB = 1,000,000 bytes).

#![allow(dead_code)]

use std::hint::black_box;
use std::time::{Duration, Instant};

/// How many times a measurement runs.
#[derive(Clone, Copy)]
pub struct Plan {
    /// Runs before the first sample.
    pub warmup: usize,
    /// Timed samples; the report is their median, minimum and maximum.
    pub samples: usize,
    /// Calls of the function inside one sample. `0` picks it from the first call
    /// so that a sample lasts about 100 ms.
    pub iters: usize,
}

/// `BENCH_SMOKE=1` runs every plan with the fewest samples, to show that a
/// harness works. Such a run is not a result.
pub fn smoke() -> bool {
    std::env::var_os("BENCH_SMOKE").is_some_and(|v| v != "0" && !v.is_empty())
}

impl Plan {
    /// For a call of up to a few hundred milliseconds: 11 samples, each as
    /// many calls as fit in 100 ms.
    pub fn auto() -> Plan {
        if smoke() {
            return Plan {
                warmup: 1,
                samples: 3,
                iters: 1,
            };
        }
        Plan {
            warmup: 0,
            samples: 11,
            iters: 0,
        }
    }

    /// For a call of seconds: one call per sample, no warm-up.
    pub fn slow(samples: usize) -> Plan {
        if smoke() {
            return Plan {
                warmup: 0,
                samples: 2,
                iters: 1,
            };
        }
        Plan {
            warmup: 0,
            samples,
            iters: 1,
        }
    }
}

/// What one measurement covers, for the result line.
#[derive(Clone, Copy)]
pub struct Input<'a> {
    pub name: &'a str,
    pub bytes: usize,
    pub lines: usize,
    pub tokens: Option<usize>,
}

impl<'a> Input<'a> {
    pub fn new(name: &'a str, bytes: usize, lines: usize, tokens: Option<usize>) -> Input<'a> {
        Input {
            name,
            bytes,
            lines,
            tokens,
        }
    }
}

/// The lines of `s`: its newlines, one more when the last line has none.
pub fn count_lines(s: &str) -> usize {
    if s.is_empty() {
        return 0;
    }
    let newlines = s.as_bytes().iter().filter(|&&b| b == b'\n').count();
    if s.ends_with('\n') {
        newlines
    } else {
        newlines + 1
    }
}

fn median(sorted: &[f64]) -> f64 {
    let n = sorted.len();
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    }
}

/// Print the line of a measurement from its per-call times in seconds.
pub fn report(input: &Input, mut runs: Vec<f64>) {
    assert!(!runs.is_empty());
    runs.sort_by(|a, b| a.total_cmp(b));
    let med = median(&runs);
    let (min, max) = (runs[0], runs[runs.len() - 1]);
    let mb_s = input.bytes as f64 / 1e6 / med;
    let mib_s = input.bytes as f64 / (1024.0 * 1024.0) / med;
    let lines_s = input.lines as f64 / med;
    let tokens = match input.tokens {
        Some(t) => format!(" tokens={t:>10}"),
        None => String::new(),
    };
    let tail = match input.tokens {
        Some(t) => format!(" | {:>10.0} tok/s", t as f64 / med),
        None => String::new(),
    };
    println!(
        "{:<42} bytes={:>11} lines={:>9}{tokens} | med={:>9.5}s (min={:.5}s max={:.5}s, n={}) | {:>7.2} MB/s ({:>7.2} MiB/s) | {:>9.0} lines/s{tail}",
        input.name,
        input.bytes,
        input.lines,
        med,
        min,
        max,
        runs.len(),
        mb_s,
        mib_s,
        lines_s
    );
}

/// Calls per sample: `plan.iters`, or what makes a sample last 100 ms, judged
/// from one call that also warms the code up.
fn iters_for<T>(plan: &Plan, f: &mut impl FnMut() -> T) -> usize {
    if plan.iters > 0 {
        return plan.iters;
    }
    let t0 = Instant::now();
    black_box(f());
    let one = t0.elapsed().as_secs_f64().max(1e-7);
    ((0.1 / one).ceil() as usize).clamp(1, 10_000)
}

/// The per-call times of `f`, with its result dropped inside the timed region:
/// what a caller that parses and then lets go of the tree pays.
pub fn runs_with_drop<T>(plan: Plan, mut f: impl FnMut() -> T) -> Vec<f64> {
    let iters = iters_for(&plan, &mut f);
    for _ in 0..plan.warmup {
        black_box(f());
    }
    let mut runs = Vec::with_capacity(plan.samples);
    for _ in 0..plan.samples {
        let t0 = Instant::now();
        for _ in 0..iters {
            black_box(f());
        }
        runs.push(t0.elapsed().as_secs_f64() / iters as f64);
    }
    runs
}

/// Median, minimum and maximum of the runs, in seconds.
pub fn summarize(runs: &[f64]) -> (f64, f64, f64) {
    let mut sorted = runs.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    (median(&sorted), sorted[0], sorted[sorted.len() - 1])
}

/// Time `f` with its result dropped inside the timed region and print the line.
pub fn bench_with_drop<T>(input: &Input, plan: Plan, f: impl FnMut() -> T) {
    report(input, runs_with_drop(plan, f));
}

/// Time `f` and drop its result outside the timed region, so that the cost of
/// freeing the tree is not counted.
pub fn bench_no_drop<T>(input: &Input, plan: Plan, mut f: impl FnMut() -> T) {
    let iters = iters_for(&plan, &mut f);
    for _ in 0..plan.warmup {
        black_box(f());
    }
    let mut runs = Vec::with_capacity(plan.samples);
    for _ in 0..plan.samples {
        let mut total = Duration::ZERO;
        for _ in 0..iters {
            let t0 = Instant::now();
            let value = f();
            total += t0.elapsed();
            black_box(value);
        }
        runs.push(total.as_secs_f64() / iters as f64);
    }
    report(input, runs);
}

/// Both of the above, as two lines; the second has `(no-drop)` in its name.
pub fn bench_both<T>(input: &Input, plan: Plan, mut f: impl FnMut() -> T) {
    bench_with_drop(input, plan, &mut f);
    let name = format!("{} (no-drop)", input.name);
    let second = Input {
        name: &name,
        ..*input
    };
    bench_no_drop(&second, plan, &mut f);
}
