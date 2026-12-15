//! XBOX-Inspector's clock of the title's command-list calls (`XBS_CALL_TIMES=1`): the time the
//! core spends inside each kind of call of the title's (a draw, a barrier, a table, ...), per
//! frame of the title, with the calls made, said once a minute (`call times`). What it is for:
//! the title records a frame in ~25 ms and submits it at the end, and the card waits for that;
//! the part of the recording that is the core's own work is what the submission plugin can cut.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

pub(crate) const KINDS: usize = 96;
static NANOS: [AtomicU64; KINDS] = [const { AtomicU64::new(0) }; KINDS];
static CALLS: [AtomicU64; KINDS] = [const { AtomicU64::new(0) }; KINDS];
static NAMES: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
static FRAMES: AtomicU64 = AtomicU64::new(0);

pub(crate) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("XBS_CALL_TIMES").is_ok_and(|v| v.trim() == "1"))
}

thread_local! {
    /// How deep this thread is in timed calls: a call inside another is the outer's.
    static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Times a call until it goes.
pub(crate) struct Timed {
    kind: usize,
    at: Option<Instant>,
}

impl Drop for Timed {
    fn drop(&mut self) {
        if let Some(at) = self.at {
            NANOS[self.kind].fetch_add(at.elapsed().as_nanos() as u64, Relaxed);
            CALLS[self.kind].fetch_add(1, Relaxed);
            DEPTH.with(|d| d.set(d.get() - 1));
        }
    }
}

thread_local! {
    /// SLOP `sync-slim` survey: whether this thread recorded work (a draw, dispatch, copy,
    /// clear, ...) since its last barrier call; none before the first.
    static WORK_SINCE_BARRIER: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// Barrier calls of the title's [all, with no work recorded since the thread's previous one].
pub(crate) static ADJACENT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Whether a title call of this name records work on the card (not state alone).
fn is_work(name: &str) -> bool {
    name.starts_with("draw")
        || name.starts_with("dispatch")
        || name.starts_with("execute_indirect")
        || name.starts_with("copy")
        || name.starts_with("clear")
        || name.starts_with("resolve")
        || name.starts_with("write")
        || name.starts_with("wait")
        || name == "close"
        || name.starts_with("reset")
        || name == "barrier"
        || name.contains("query")
}

/// The call of kind `kind` named `name` starts.
#[inline]
pub(crate) fn enter(kind: usize, name: &'static str) -> Timed {
    if name == "barrier_groups" {
        ADJACENT[0].fetch_add(1, Relaxed);
        if !WORK_SINCE_BARRIER.with(|w| w.replace(false)) {
            ADJACENT[1].fetch_add(1, Relaxed);
        }
    } else if is_work(name) {
        WORK_SINCE_BARRIER.with(|w| w.set(true));
    }
    if !on() {
        return Timed { kind, at: None };
    }
    if DEPTH.with(|d| {
        let n = d.get();
        d.set(n + 1);
        n
    }) > 0
    {
        DEPTH.with(|d| d.set(d.get() - 1));
        return Timed { kind, at: None };
    }
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if names.len() <= kind {
        names.resize(kind + 1, "?");
    }
    names[kind] = name;
    drop(names);
    Timed { kind, at: Some(Instant::now()) }
}

/// A part of a call (its own kind, 64 and up), timed whatever it is inside.
#[inline]
pub(crate) fn part(kind: usize, name: &'static str) -> Timed {
    if !on() {
        return Timed { kind, at: None };
    }
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if names.len() <= kind {
        names.resize(kind + 1, "?");
    }
    names[kind] = name;
    drop(names);
    DEPTH.with(|d| d.set(d.get() + 1));
    Timed { kind, at: Some(Instant::now()) }
}

/// A frame of the title's was presented.
pub(crate) fn frame() {
    if !on() {
        return;
    }
    FRAMES.fetch_add(1, Relaxed);
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let last = LAST.load(Relaxed);
    if now < last + 60 || LAST.compare_exchange(last, now, Relaxed, Relaxed).is_err() {
        return;
    }
    let frames = FRAMES.swap(0, Relaxed).max(1) as f64;
    let names = NAMES.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut rows: Vec<(f64, f64, usize)> = (0..KINDS)
        .map(|k| (NANOS[k].swap(0, Relaxed) as f64 / 1e6 / frames, CALLS[k].swap(0, Relaxed) as f64 / frames, k))
        .filter(|r| r.1 > 0.0)
        .collect();
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    let total: f64 = rows.iter().map(|r| r.0).sum();
    let line: Vec<String> = rows
        .iter()
        .take(30)
        .map(|(ms, n, k)| format!("{} {ms:.2} ms ({n:.0} calls, {:.1} us)", names.get(*k).copied().unwrap_or("?"), ms * 1000.0 / n.max(1.0)))
        .collect();
    tracing::info!(frames, total_ms = format_args!("{total:.2}"), "call times, ms a frame inside the title's list calls (XBS_CALL_TIMES): {}", line.join(", "));
}
