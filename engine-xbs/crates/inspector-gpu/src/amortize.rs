//! XBOX-Inspector's amortized passes: a few of the title's heaviest compute
//! passes (by their shader's hash) run every other frame, and the frames
//! between keep what they wrote last. Every frame is still rendered by the
//! title; only those passes' results are a frame older half the time, as
//! engines do with their reflections and lighting caches.
//!
//! `XBS_AMORTIZE`: unset or `0` off; `1` or `auto` the built-in list; else
//! a comma-separated list of shader hashes. Passes are spread over the two
//! frames by their place in the list, so the saving is even.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// The heaviest compute passes in the open world at 1440p (card times):
/// ray-traced reflections and the lighting passes after them.
const AUTO: &[&str] = &["6d7fe7745ab9c6d8", "87df99711607dd60", "8bbcbda6008eaa37", "6f225b641c5b0708"];

static SKIPPED: AtomicU64 = AtomicU64::new(0);

fn list() -> &'static [String] {
    static LIST: OnceLock<Vec<String>> = OnceLock::new();
    LIST.get_or_init(|| {
        let text = std::env::var("XBS_AMORTIZE").unwrap_or_default();
        let text = text.trim();
        let list: Vec<String> = match text {
            "" | "0" | "off" => Vec::new(),
            "1" | "auto" | "on" => AUTO.iter().map(|s| (*s).to_owned()).collect(),
            _ => text.split(',').map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()).collect(),
        };
        if !list.is_empty() {
            tracing::info!(passes = ?list, "amortized passes: every other frame (XBS_AMORTIZE)");
        }
        list
    })
}

/// Whether the dispatch of the compute shader `hash` is left out this
/// frame (it ran the frame before).
pub(crate) fn skip(hash: &str) -> bool {
    let list = list();
    if list.is_empty() {
        return false;
    }
    let Some(at) = list.iter().position(|h| hash.eq_ignore_ascii_case(h)) else {
        return false;
    };
    let skip = (crate::frame::current() + at as u64) % 2 == 1;
    if skip {
        SKIPPED.fetch_add(1, Ordering::Relaxed);
    }
    skip
}

/// Dispatches left out so far.
pub fn skipped() -> u64 {
    SKIPPED.load(Ordering::Relaxed)
}
