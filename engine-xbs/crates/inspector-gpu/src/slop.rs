//! SLOP-Injector v0.1.0: XBOX-Inspector's plugin layer.
//!
//! A plugin is one small, separately switchable part of the core that serves one or
//! more goals (card memory, frame time, stability, picture). Every plugin
//!
//! - has a name and the goals it serves ([`PLUGINS`]);
//! - is switched by `XBS_SLOP_<NAME>` (`0`/`off`, `1`/`on`), its default in the table;
//! - measures what it does, and says it in one log line a minute (`slop: <name> ...`),
//!   so a plugin that does not pay is seen and turned off.
//!
//! A plugin may only enter the defaults after the stability gate
//! (`scripts/stability-gate.sh`) passed with it and its measured gain is above the
//! run-to-run spread. See `docs/SLOP-INJECTOR.md`.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// What a plugin is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Goal {
    /// Less card memory for the same picture.
    Memory,
    /// Shorter frames.
    Frames,
    /// Fewer failures and wrong pictures.
    Stability,
    /// Measures only: tells which plugin to make next.
    Survey,
}

pub(crate) struct Plugin {
    pub(crate) name: &'static str,
    pub(crate) goals: &'static [Goal],
    pub(crate) default_on: bool,
    pub(crate) what: &'static str,
}

/// Every plugin of this build.
pub(crate) const PLUGINS: &[Plugin] = &[
    Plugin {
        name: "census",
        goals: &[Goal::Survey, Goal::Memory],
        default_on: true,
        what: "the title's texture objects on the card by format and use (target, depth, unordered, plain)",
    },
    Plugin {
        name: "lean-read",
        goals: &[Goal::Frames],
        default_on: true,
        what: "the title's shader-resource layout kept (not widened to generic read with copy access): compressed targets read in place",
    },
    Plugin {
        name: "realism-fast",
        goals: &[Goal::Frames],
        default_on: true,
        what: "the realism pass's wide surround and glare rings taken once per 2 x 2 pixels and shared in the group",
    },
    Plugin {
        name: "budget-feed",
        goals: &[Goal::Memory, Goal::Stability],
        default_on: true,
        what: "the title's streaming budget follows the card's free memory each second (not the launch's fixed number): no coarse models and grey textures while the card has room",
    },
];

/// Whether the start asks for frame generation (`LARP_FRAME_GENERATION`, anything but off).
fn frame_generation_asked() -> bool {
    std::env::var("LARP_FRAME_GENERATION")
        .is_ok_and(|v| !matches!(v.trim().to_ascii_lowercase().as_str(), "" | "0" | "off" | "false" | "no"))
}

/// Whether plugin `name` is on (`XBS_SLOP_<NAME>`, else its default).
pub(crate) fn on(name: &str) -> bool {
    static STATES: OnceLock<Vec<(&'static str, bool)>> = OnceLock::new();
    let states = STATES.get_or_init(|| {
        let states: Vec<(&'static str, bool)> = PLUGINS
            .iter()
            .map(|p| {
                let var = format!("XBS_SLOP_{}", p.name.to_ascii_uppercase().replace('-', "_"));
                let mut on = match std::env::var(&var).ok().as_deref().map(str::trim) {
                    Some("0" | "off") => false,
                    Some("1" | "on") => true,
                    _ => p.default_on,
                };
                // `lean-read` keeps the title's shader-resource layout, which holds no copy
                // reads: the copies frame generation makes of the title's textures without
                // barriers of their own would then read in a layout that does not allow it.
                // Decided once, so every barrier of the run agrees on the layouts.
                if p.name == "lean-read" && on && frame_generation_asked() {
                    tracing::info!("SLOP lean-read: off, frame generation is asked for at the start");
                    on = false;
                }
                (p.name, on)
            })
            .collect();
        let list: Vec<String> =
            states.iter().map(|(n, o)| format!("{n}={}", if *o { "on" } else { "off" })).collect();
        tracing::info!(plugins = %list.join(" "), "SLOP-Injector v0.1.0");
        states
    });
    states.iter().any(|&(n, o)| n == name && o)
}

/// Plugin `census`: live bytes of the title's texture objects by DXGI format and use.
pub(crate) mod census {
    use super::*;

    /// Uses: render target, depth, unordered access, none of these.
    pub(crate) const USES: [&str; 4] = ["target", "depth", "unordered", "plain"];
    const FORMATS: usize = 192;
    static BYTES: [[AtomicU64; 4]; FORMATS] = [const { [const { AtomicU64::new(0) }; 4] }; FORMATS];
    static COUNT: [[AtomicU64; 4]; FORMATS] = [const { [const { AtomicU64::new(0) }; 4] }; FORMATS];

    /// The census class of a texture of `format` with resource flags `flags`, or
    /// `u16::MAX` when the census is off.
    pub(crate) fn class(format: u32, flags: i32) -> u16 {
        if !on("census") || format as usize >= FORMATS {
            return u16::MAX;
        }
        let used = if flags & 0x1 != 0 {
            0
        } else if flags & 0x2 != 0 {
            1
        } else if flags & 0x4 != 0 {
            2
        } else {
            3
        };
        (format as u16) << 2 | used
    }

    pub(crate) fn add(class: u16, bytes: u64) {
        if class == u16::MAX {
            return;
        }
        let (f, u) = ((class >> 2) as usize, (class & 3) as usize);
        BYTES[f][u].fetch_add(bytes, Relaxed);
        COUNT[f][u].fetch_add(1, Relaxed);
        report();
    }

    pub(crate) fn sub(class: u16, bytes: u64) {
        if class == u16::MAX {
            return;
        }
        let (f, u) = ((class >> 2) as usize, (class & 3) as usize);
        BYTES[f][u].fetch_sub(bytes, Relaxed);
        COUNT[f][u].fetch_sub(1, Relaxed);
    }

    /// The largest classes once a minute: `fmt<n>/<use> <MB> MB in <count>`.
    fn report() {
        static LAST: AtomicU64 = AtomicU64::new(0);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let last = LAST.load(Relaxed);
        if now < last + 60 || LAST.compare_exchange(last, now, Relaxed, Relaxed).is_err() {
            return;
        }
        let mut rows: Vec<(u64, usize, usize, u64)> = Vec::new();
        for (f, uses) in BYTES.iter().enumerate() {
            for (u, b) in uses.iter().enumerate() {
                let b = b.load(Relaxed);
                if b > 0 {
                    rows.push((b, f, u, COUNT[f][u].load(Relaxed)));
                }
            }
        }
        rows.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        let total: u64 = rows.iter().map(|r| r.0).sum();
        let plain_mb: u64 = rows.iter().filter(|r| r.2 == 3).map(|r| r.0).sum::<u64>() >> 20;
        let top: Vec<String> = rows
            .iter()
            .take(14)
            .map(|&(b, f, u, n)| format!("fmt{f}/{} {} MB in {n}", USES[u], b >> 20))
            .collect();
        let twins = crate::resource::TWINS[0].load(Relaxed);
        let twins_asked = crate::resource::TWINS_ASKED.load(Relaxed);
        let g = &crate::rt::GEOMETRY_CENSUS;
        let gc = |k: usize, i: usize| g[k][i].swap(0, Relaxed);
        let (og, ot, ng, nt) = (gc(0, 0), gc(0, 1), gc(1, 0), gc(1, 1));
        tracing::info!(
            opaque_geometries = og,
            opaque_triangles = ot,
            other_geometries = ng,
            other_triangles = nt,
            "slop: census of ray-tracing geometry built in the last minute"
        );
        tracing::info!(
            total_mb = total >> 20,
            plain_mb,
            twins,
            twins_asked,
            top = %top.join(", "),
            "slop: census of texture objects"
        );
    }
}
