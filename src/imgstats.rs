//! Image pipeline counters for performance work (`TETRON_WM_IMAGE_STATS=1`).
//!
//! Each process (client, daemon, app host) adds counts, bytes and time per
//! named step; once a second the totals go to the debug log as per-second
//! rates. Off (one cached env check) unless the variable is set.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

struct Stats {
    since: Instant,
    /// step -> (count, bytes, time)
    steps: BTreeMap<&'static str, (u64, u64, Duration)>,
}

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("TETRON_WM_IMAGE_STATS").is_some())
}

fn stats() -> &'static Mutex<Stats> {
    static S: OnceLock<Mutex<Stats>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(Stats { since: Instant::now(), steps: BTreeMap::new() }))
}

/// Count one `step` of `bytes` bytes that took `time`.
pub fn add(step: &'static str, bytes: usize, time: Duration) {
    if !on() {
        return;
    }
    let Ok(mut s) = stats().lock() else { return };
    let e = s.steps.entry(step).or_default();
    e.0 += 1;
    e.1 += bytes as u64;
    e.2 += time;
    let span = s.since.elapsed();
    if span < Duration::from_secs(1) {
        return;
    }
    let secs = span.as_secs_f64();
    let line: Vec<String> = s
        .steps
        .iter()
        .map(|(k, (n, b, t))| format!("{k}: {:.1}/s {:.0} KB/s {:.0} ms/s", *n as f64 / secs, *b as f64 / 1024.0 / secs, t.as_secs_f64() * 1000.0 / secs))
        .collect();
    crate::dbg_log(&format!("imgstats {}", line.join(" | ")));
    s.steps.clear();
    s.since = Instant::now();
}

/// Time `f` as one `step`; `bytes` reads the size from its result.
pub fn time<T>(step: &'static str, f: impl FnOnce() -> T, bytes: impl FnOnce(&T) -> usize) -> T {
    if !on() {
        return f();
    }
    let t = Instant::now();
    let r = f();
    add(step, bytes(&r), t.elapsed());
    r
}
