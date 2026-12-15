//! SLOP-Injector `census`, the scene's render size: where the title really draws its scene.
//!
//! A console title draws its scene into targets of the output's size at a dynamic resolution
//! (a viewport over part of them), or into targets of the render size; its own upscaler always
//! renders two thirds of the output. A setting's name says nothing of it. So the draws into the
//! G-buffer (three targets or more with a depth buffer) are counted by target size and the
//! viewport set on them, and once a minute the most drawn is said:
//! `slop: scene render <w>x<h> in targets <W>x<H>`. The stability gate reads that line.

use std::sync::Mutex;

/// (target size, viewport extent) -> draws' target sets since the last line.
static SEEN: Mutex<Vec<([u32; 2], [u32; 2], u64)>> = Mutex::new(Vec::new());

/// The G-buffer's targets were set (`size`, `targets` of them, a depth buffer bound or not),
/// with `viewport` the last set.
pub(crate) fn note(size: [u32; 2], targets: usize, depth: bool, viewport: Option<&windows::Win32::Graphics::Direct3D12::D3D12_VIEWPORT>) {
    if !depth || targets < 3 || !crate::slop::on("census") {
        return;
    }
    let extent = viewport.map_or(size, |vp| {
        [
            ((vp.TopLeftX + vp.Width).round().max(1.0) as u32).min(size[0]),
            ((vp.TopLeftY + vp.Height).round().max(1.0) as u32).min(size[1]),
        ]
    });
    let mut s = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(at) = s.iter().position(|(z, e, _)| *z == size && *e == extent) {
        s[at].2 += 1;
    } else if s.len() < 32 {
        s.push((size, extent, 1));
    }
    drop(s);
    report();
}

fn report() {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let last = LAST.load(Relaxed);
    if now < last + 60 || LAST.compare_exchange(last, now, Relaxed, Relaxed).is_err() {
        return;
    }
    let mut s = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    s.sort_by(|a, b| b.2.cmp(&a.2));
    if let Some(&(size, extent, n)) = s.first() {
        let others: Vec<String> = s.iter().skip(1).take(4).map(|(z, e, n)| format!("{}x{} in {}x{}: {n}", e[0], e[1], z[0], z[1])).collect();
        tracing::info!(
            sets = n,
            others = %others.join(", "),
            "slop: scene render {}x{} in targets {}x{}",
            extent[0],
            extent[1],
            size[0],
            size[1]
        );
    }
    s.clear();
}
