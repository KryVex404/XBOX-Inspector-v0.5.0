//! The submit path's zones in the profiler (builds that are its client,
//! `larp_tracy::ON`; nothing otherwise): the title's queue calls and
//! present, the frame event wait, the layer's places around a submission
//! ([`enter`]), the stages of a submission one after another inside it
//! ([`submission`], [`to`]), and the waits and host calls inside those
//! ([`within`], [`host`]).
//!
//! A place entered is a zone until its guard goes; a stage is a zone from
//! its [`to`] until the next one or the end of the place it is in. A place
//! entered inside a stage is a zone inside the stage's, its own stages end
//! with it, and the stage goes on after it: zones end in the order they
//! began.
//! A reader of the trace finds the frames by "the title's present".

use std::cell::RefCell;
use larp_tracy::Zone;

/// A place or stage that has a zone.
#[derive(Clone, Copy)]
pub(crate) enum Place {
    // `Host::submit`, stage by stage.
    /// Waiting for the submission lock.
    Lock,
    /// `plan_card_order`.
    Plan,
    /// `late_blocked` and the settle or wait it asks for.
    Blocked,
    /// The sweep, with the settle made for it.
    Sweep,
    /// `make_waiting`, `shadow::preparing`.
    Begin,
    /// The one write-watch asking, its rechecks and the settles they ask for.
    AskOnce,
    /// `run_deferred` of each list (with its planned fills' wait).
    Steps,
    /// `prelude` of each list.
    Preludes,
    /// `Batch::flush`.
    Flush,
    /// `ask_once_end`, `take_snapshots`, the settle for card results.
    Snapshots,
    PiecesSend,
    TextureSend,
    SmallSend,
    CardBefore,
    /// The host's `ExecuteCommandLists` of the lists, its `Signal`, the
    /// card clock's signal.
    Execute,
    /// After the send: the ranges the flight declares, until the return.
    After,
    /// A submission that is waited for: from its execute to the return.
    Sync,
    // Outside `Host::submit`.
    /// The title's `ExecuteCommandLists`, outside what is below.
    Queue,
    /// `execute_late` around its submission: joining the line of flights.
    Join,
    /// `execute_late` after the join: the settle or wait it asks for
    /// (fewer than 256 lists in the air; bottom-of-pipe writes).
    Most,
    /// `land`: landed flights' lists reset and kept.
    Land,
    /// `queue::release_held`, outside the submissions it makes.
    Release,
    /// The title's present, outside the above.
    Present,
    /// The title's queue `Signal`.
    Signal,
    /// The title's queue `Wait`.
    Wait,
    /// The frame event wait (`frame::wait`, sleeping to the tick).
    FrameWait,
}

/// A wait or host call inside a place ([`within`]).
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    /// Waiting for flights to land, or for the card.
    Landings,
    /// Waiting for the submission lock outside a submission.
    Lock,
    /// A host call of the layer's own: list resets and closes,
    /// `ExecuteCommandLists`, `UpdateTileMappings`, signals.
    Host,
}

thread_local! {
    /// The zone of the stage this thread is in.
    static STAGE: RefCell<Option<Zone>> = const { RefCell::new(None) };
}

fn of(place: Place) -> Zone {
    use larp_tracy::location as at;
    if !larp_tracy::connected() {
        return Zone::off();
    }
    Zone::at(match place {
        Place::Lock => at!("submit: the submission lock"),
        Place::Plan => at!("submit: plan_card_order"),
        Place::Blocked => at!("submit: late_blocked"),
        Place::Sweep => at!("submit: sweep"),
        Place::Begin => at!("submit: make_waiting"),
        Place::AskOnce => at!("submit: the write-watch asking"),
        Place::Steps => at!("submit: steps (copies, refreshes, fills)"),
        Place::Preludes => at!("submit: preludes"),
        Place::Flush => at!("submit: flushes"),
        Place::Snapshots => at!("submit: snapshots"),
        Place::PiecesSend => at!("submit: pieces_send"),
        Place::TextureSend => at!("submit: texture_send"),
        Place::SmallSend => at!("submit: small_send"),
        Place::CardBefore => at!("submit: card_before"),
        Place::Execute => at!("submit: execute and signal"),
        Place::After => at!("submit: after the send"),
        Place::Sync => at!("submit: waited-for submission"),
        Place::Queue => at!("the title's ExecuteCommandLists"),
        Place::Join => at!("execute_late: join the line"),
        Place::Most => at!("execute_late: the wait under 256 lists"),
        Place::Land => at!("land: lists reset"),
        Place::Release => at!("release_held"),
        Place::Present => at!("the title's present"),
        Place::Signal => at!("the title's queue Signal"),
        Place::Wait => at!("the title's queue Wait"),
        Place::FrameWait => at!("frame event wait"),
    })
}

/// A place's zone and the stage it interrupts, until the guard goes.
#[must_use]
pub(crate) struct Opened {
    zone: Option<Zone>,
    outer: Option<Zone>,
    clocked: bool,
}

/// XBOX-Inspector's own clock of the same places and stages (`XBS_SUBMIT_TIMES=1`), for builds
/// without the profiler: the time each takes on the threads that run it, per frame of the title,
/// said once a minute (`submit times`).
mod clock {
    use super::Place;
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    use std::time::Instant;

    const PLACES: usize = 40;
    static NANOS: [AtomicU64; PLACES] = [const { AtomicU64::new(0) }; PLACES];
    static FRAMES: AtomicU64 = AtomicU64::new(0);

    pub(super) fn on() -> bool {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ON.get_or_init(|| std::env::var("XBS_SUBMIT_TIMES").is_ok_and(|v| v.trim() == "1"))
    }

    thread_local! {
        /// The stage running now on this thread, and the ones it interrupted.
        static NOW: RefCell<(Option<(Place, Instant)>, Vec<Option<Place>>)> = const { RefCell::new((None, Vec::new())) };
    }

    fn add(cur: Option<(Place, Instant)>) {
        if let Some((p, t)) = cur {
            NANOS[(p as usize).min(PLACES - 1)].fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
        }
    }

    /// `place` starts inside what runs (which pauses).
    pub(super) fn push(place: Place) {
        if matches!(place, Place::Present) {
            FRAMES.fetch_add(1, Relaxed);
            report();
        }
        NOW.with(|n| {
            let mut n = n.borrow_mut();
            let cur = n.0.take();
            n.1.push(cur.map(|c| c.0));
            add(cur);
            n.0 = Some((place, Instant::now()));
        });
    }

    /// The next stage in place of the one running.
    pub(super) fn next(place: Place) {
        NOW.with(|n| {
            let mut n = n.borrow_mut();
            add(n.0.take());
            n.0 = Some((place, Instant::now()));
        });
    }

    /// The place opened last ends; what it interrupted goes on.
    pub(super) fn pop() {
        NOW.with(|n| {
            let mut n = n.borrow_mut();
            add(n.0.take());
            n.0 = n.1.pop().flatten().map(|p| (p, Instant::now()));
        });
    }

    fn report() {
        static LAST: AtomicU64 = AtomicU64::new(0);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let last = LAST.load(Relaxed);
        if now < last + 60 || LAST.compare_exchange(last, now, Relaxed, Relaxed).is_err() {
            return;
        }
        let frames = FRAMES.swap(0, Relaxed).max(1) as f64;
        let mut rows: Vec<(f64, usize)> = (0..PLACES).map(|i| (NANOS[i].swap(0, Relaxed) as f64 / 1e6 / frames, i)).filter(|r| r.0 > 0.005).collect();
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        let names = [
            "lock", "plan", "blocked", "sweep", "begin", "ask_once", "steps", "preludes", "flush", "snapshots", "pieces_send",
            "texture_send", "small_send", "card_before", "execute", "after", "sync", "queue", "join", "most", "land", "release",
            "present", "signal", "wait", "frame_wait",
        ];
        let line: Vec<String> = rows.iter().map(|(ms, i)| format!("{} {ms:.2}", names.get(*i).copied().unwrap_or("?"))).collect();
        tracing::info!(frames, "submit times, ms a frame by place (XBS_SUBMIT_TIMES): {}", line.join(", "));
    }
}

/// In `place` until the guard goes.
pub(crate) fn enter(place: Place) -> Opened {
    if clock::on() {
        clock::push(place);
        return Opened { zone: None, outer: None, clocked: true };
    }
    if !larp_tracy::ON {
        return Opened { zone: None, outer: None, clocked: false };
    }
    let zone = of(place);
    let outer = STAGE.with(|s| s.take());
    Opened { zone: Some(zone), outer, clocked: false }
}

/// `Host::submit` until the guard goes: its first stage is the lock.
pub(crate) fn submission() -> Opened {
    if clock::on() {
        clock::push(Place::Lock);
        return Opened { zone: None, outer: None, clocked: true };
    }
    if !larp_tracy::ON {
        return Opened { zone: None, outer: None, clocked: false };
    }
    let zone = larp_tracy::zone!("submission");
    let outer = STAGE.with(|s| s.replace(Some(of(Place::Lock))));
    Opened { zone: Some(zone), outer, clocked: false }
}

impl Drop for Opened {
    fn drop(&mut self) {
        if self.clocked {
            clock::pop();
            return;
        }
        if !larp_tracy::ON {
            return;
        }
        // Its last stage, then itself, then the stage it interrupted
        // goes on: zones end in the order they began.
        drop(STAGE.with(|s| s.take()));
        drop(self.zone.take());
        let outer = self.outer.take();
        STAGE.with(|s| *s.borrow_mut() = outer);
    }
}

/// The next stage of a submission (or the next part of a place).
pub(crate) fn to(place: Place) {
    if clock::on() {
        clock::next(place);
        return;
    }
    if !larp_tracy::ON {
        return;
    }
    drop(STAGE.with(|s| s.take()));
    let next = of(place);
    STAGE.with(|s| *s.borrow_mut() = Some(next));
}

/// A wait or host call, a zone until it goes.
pub(crate) fn within(kind: Kind) -> Zone {
    use larp_tracy::location as at;
    if !larp_tracy::connected() {
        return Zone::off();
    }
    Zone::at(match kind {
        Kind::Landings => at!("wait: landings or the card"),
        Kind::Lock => at!("wait: the submission lock"),
        Kind::Host => at!("host call"),
    })
}

/// `f`, a host call of the layer's own ([`Kind::Host`]).
pub(crate) fn host<R>(f: impl FnOnce() -> R) -> R {
    let _host = within(Kind::Host);
    f()
}
