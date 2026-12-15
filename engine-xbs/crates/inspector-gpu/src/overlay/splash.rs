//! XBOX-Inspector's start screen: while the title is held at its start for the pipelines to be
//! made (`crate::pipeline::make`, the hold), the whole picture is the game's own art
//! (`crate::banner`, `xbs_splash.png`) under a dark veil, the tool's name, what is being done,
//! a bar of the progress with a light running along it, and who made the tool. It goes when
//! the hold ends and the title gets its input.

use std::sync::{Arc, OnceLock};
use std::time::Instant;

use super::painted::canvas::{Align, Canvas};

/// The accents of the game's art: pink to orange, as the F1 menu's.
const PINK: [u8; 3] = [236, 72, 153];
const ORANGE: [u8; 3] = [250, 172, 84];
const WHITE: [u8; 3] = [246, 240, 250];
const SOFT: [u8; 3] = [206, 194, 222];
/// The ground where the art is not there.
const NIGHT: [u8; 3] = [24, 14, 36];

fn started() -> Instant {
    static START: OnceLock<Instant> = OnceLock::new();
    *START.get_or_init(Instant::now)
}

/// The start screen's painter for `made` of `of` pipelines (`loading`: from the cache).
pub(crate) fn painter(made: u64, of: u64, loading: bool) -> super::Painter {
    let t = started().elapsed().as_secs_f32();
    Arc::new(move |w, h| paint(w, h, made, of, loading, t))
}

fn lerp(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t.clamp(0.0, 1.0)).round() as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])]
}

fn paint(w: u32, h: u32, made: u64, of: u64, loading: bool, t: f32) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    if w < 64 || h < 36 {
        return None;
    }
    let mut c = Canvas::new(w, h);
    let k = (h as f32 / 1080.0).min(w as f32 / 1920.0);
    c.k = k;
    // The art over the whole screen, darkened more toward the bottom where the words are.
    let art = crate::banner::cut(w, h, 45);
    for y in 0..h as usize {
        let fy = y as f32 / h as f32;
        let veil = 0.82 - 0.62 * ((fy - 0.35).max(0.0) / 0.65).powf(0.8);
        for x in 0..w as usize {
            let i = y * w as usize + x;
            let rgb = match &art {
                Some(a) => [a[i * 3 + 2], a[i * 3 + 1], a[i * 3]],
                None => lerp(NIGHT, [60, 28, 80], 1.0 - fy),
            };
            let d = lerp(NIGHT, rgb, veil);
            c.px[i * 4..i * 4 + 4].copy_from_slice(&[d[0], d[1], d[2], 255]);
        }
    }
    let x0 = 96.0 * k;
    let x1 = w as f32 - 96.0 * k;
    // The tool's name and a short accent under it.
    let title_y = h as f32 * 0.64;
    c.text(x0, title_y, 64.0 * k, 700, WHITE, 1.0, Align::Left, "XBOX-INSPECTOR");
    let accent_y = (title_y + 84.0 * k) as u32;
    for y in accent_y..(accent_y + (4.0 * k).max(2.0) as u32).min(h) {
        for x in x0 as u32..(x0 + 120.0 * k) as u32 {
            let f = (x as f32 - x0) / (120.0 * k);
            let col = lerp(PINK, ORANGE, f);
            let i = ((y * w + x) * 4) as usize;
            c.px[i..i + 4].copy_from_slice(&[col[0], col[1], col[2], 255]);
        }
    }
    // What is being done, with dots that come and go.
    let what = inspector_core::i18n::text(if loading { "overlay.loading_pipelines" } else { "overlay.compiling_pipelines" });
    let dots = ".".repeat(1 + (t * 2.0) as usize % 3);
    c.text(x0, title_y + 104.0 * k, 30.0 * k, 400, SOFT, 1.0, Align::Left, &format!("{what}{dots}"));
    // The bar: its track, the part done in pink to orange, a light running along the done part.
    let (by0, by1) = (h as f32 * 0.84, h as f32 * 0.84 + (10.0 * k).max(4.0));
    let part = if of == 0 { 0.0 } else { (made as f32 / of as f32).clamp(0.0, 1.0) };
    let done_x = x0 + (x1 - x0) * part;
    let shine = x0 + (done_x - x0) * ((t * 0.5).fract());
    for y in by0 as u32..(by1 as u32).min(h) {
        for x in x0 as u32..(x1 as u32).min(w) {
            let i = ((y * w + x) * 4) as usize;
            let fx = x as f32;
            let base = [c.px[i], c.px[i + 1], c.px[i + 2]];
            let col = if fx < done_x {
                let g = lerp(PINK, ORANGE, (fx - x0) / (x1 - x0));
                let glow = (1.0 - ((fx - shine).abs() / (90.0 * k)).min(1.0)) * 0.55;
                lerp(g, [255, 255, 255], glow)
            } else {
                lerp(base, [255, 255, 255], 0.16)
            };
            c.px[i..i + 4].copy_from_slice(&[col[0], col[1], col[2], 255]);
        }
    }
    // The count and the share, under the bar's right end.
    let count = format!("{made} / {of}   {:.0}%", part * 100.0);
    let size = 26.0 * k;
    let width = c.text(-1.0e6, 0.0, size, 600, WHITE, 1.0, Align::Left, &count);
    c.text(x1 - width, by1 + 18.0 * k, size, 600, WHITE, 1.0, Align::Left, &count);
    // Who made the tool, at the bottom left.
    c.text(x0, h as f32 - 64.0 * k, 20.0 * k, 600, PINK, 1.0, Align::Left, inspector_core::i18n::text("look.credit"));
    let px = c.px.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect();
    Some((w, h, px))
}
