//! XBOX-Inspector: the game's own picture, for the F1 menu's banner and the start screen. `xbs_splash.png`
//! from the game's folder (`XBS_MENU_BANNER`, set by the launcher; else the folder the game
//! started in) is read once with Windows' GDI+, and a band of it across the middle (the
//! game's name) is cut and scaled to the size asked for.

use std::ffi::c_void;
use std::sync::{Arc, Mutex, OnceLock};

const SWITCH: &str = "XBS_MENU_BANNER";

#[repr(C)]
struct StartupInput {
    version: u32,
    callback: *mut c_void,
    no_thread: i32,
    no_codecs: i32,
}

#[repr(C)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

#[repr(C)]
struct BitmapData {
    width: u32,
    height: u32,
    stride: i32,
    format: i32,
    scan0: *mut u8,
    reserved: usize,
}

#[link(name = "gdiplus")]
unsafe extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const StartupInput, output: *mut c_void) -> i32;
    fn GdipCreateBitmapFromFile(file: *const u16, bitmap: *mut *mut c_void) -> i32;
    fn GdipGetImageWidth(image: *mut c_void, width: *mut u32) -> i32;
    fn GdipGetImageHeight(image: *mut c_void, height: *mut u32) -> i32;
    fn GdipBitmapLockBits(bitmap: *mut c_void, rect: *const Rect, flags: u32, format: i32, data: *mut BitmapData) -> i32;
    fn GdipBitmapUnlockBits(bitmap: *mut c_void, data: *mut BitmapData) -> i32;
    fn GdipDisposeImage(image: *mut c_void) -> i32;
}

const READ: u32 = 1;
const ARGB32: i32 = 0x0026_200A;

/// The whole picture: its size and pixels (blue, green, red, alpha).
struct Picture {
    width: u32,
    height: u32,
    bgra: Vec<u8>,
}

fn load(path: &str) -> Option<Picture> {
    let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    // SAFETY: GDI+ started once for the process; the bitmap is ours, locked to read, copied
    // out, unlocked and freed.
    unsafe {
        static TOKEN: OnceLock<Option<usize>> = OnceLock::new();
        TOKEN
            .get_or_init(|| {
                let mut token = 0usize;
                let input = StartupInput { version: 1, callback: std::ptr::null_mut(), no_thread: 0, no_codecs: 0 };
                (GdiplusStartup(&mut token, &input, std::ptr::null_mut()) == 0).then_some(token)
            })
            .as_ref()?;
        let mut bitmap = std::ptr::null_mut();
        if GdipCreateBitmapFromFile(wide.as_ptr(), &mut bitmap) != 0 || bitmap.is_null() {
            return None;
        }
        let (mut width, mut height) = (0u32, 0u32);
        GdipGetImageWidth(bitmap, &mut width);
        GdipGetImageHeight(bitmap, &mut height);
        let mut out = None;
        if width > 0 && height > 0 {
            let rect = Rect { x: 0, y: 0, w: width as i32, h: height as i32 };
            let mut data = BitmapData { width: 0, height: 0, stride: 0, format: 0, scan0: std::ptr::null_mut(), reserved: 0 };
            if GdipBitmapLockBits(bitmap, &rect, READ, ARGB32, &mut data) == 0 && !data.scan0.is_null() && data.stride > 0 {
                let row = width as usize * 4;
                let mut bgra = vec![0u8; row * height as usize];
                for y in 0..height as usize {
                    let src = std::slice::from_raw_parts(data.scan0.add(y * data.stride as usize), row);
                    bgra[y * row..(y + 1) * row].copy_from_slice(src);
                }
                GdipBitmapUnlockBits(bitmap, &mut data);
                out = Some(Picture { width, height, bgra });
            }
        }
        GdipDisposeImage(bitmap);
        out
    }
}

fn picture() -> Option<&'static Picture> {
    static PICTURE: OnceLock<Option<Picture>> = OnceLock::new();
    PICTURE
        .get_or_init(|| {
            let path = std::env::var(SWITCH).ok().filter(|p| !p.is_empty()).or_else(|| {
                let here = std::env::current_dir().ok()?.join("xbs_splash.png");
                here.is_file().then(|| here.to_string_lossy().into_owned())
            })?;
            let picture = load(&path);
            match &picture {
                Some(p) => tracing::info!(path, width = p.width, height = p.height, "menu: banner read"),
                None => tracing::warn!(path, "menu: banner not read"),
            }
            picture
        })
        .as_ref()
}

/// A band of the picture `width` x `height` (blue, green, red), cut across its middle so the
/// band is as wide as the picture, scaled down by averaging. Made once per size.
pub fn band(width: u32, height: u32) -> Option<Arc<Vec<u8>>> {
    cut(width, height, 55)
}

/// The whole picture cut to the shape `width` x `height` (as much of it as that shape holds,
/// `focus` percent of the way down where it is cut) and scaled to it (blue, green, red).
/// Made once per size and focus.
pub fn cut(width: u32, height: u32, focus: u32) -> Option<Arc<Vec<u8>>> {
    if width == 0 || height == 0 {
        return None;
    }
    static MADE: Mutex<Vec<((u32, u32, u32), Arc<Vec<u8>>)>> = Mutex::new(Vec::new());
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, band)) = made.iter().find(|(size, _)| *size == (width, height, focus)) {
        return Some(band.clone());
    }
    let p = picture()?;
    // The part of the picture of the asked shape: its whole width (cut top and bottom), or
    // where the shape is narrower than the picture, its whole height (cut at the sides).
    let wide = u64::from(width) * u64::from(p.height) >= u64::from(height) * u64::from(p.width);
    let (src_w, src_h) = if wide {
        (p.width, (u64::from(p.width) * u64::from(height) / u64::from(width)).min(u64::from(p.height)) as u32)
    } else {
        ((u64::from(p.height) * u64::from(width) / u64::from(height)).min(u64::from(p.width)) as u32, p.height)
    };
    let top = (u64::from(p.height - src_h) * u64::from(focus.min(100)) / 100) as u32;
    let left = (p.width - src_w) / 2;
    let mut out = vec![0u8; width as usize * height as usize * 3];
    for y in 0..height {
        let sy0 = top + y * src_h / height;
        let sy1 = (top + (y + 1) * src_h / height).max(sy0 + 1).min(p.height);
        for x in 0..width {
            let sx0 = left + x * src_w / width;
            let sx1 = (left + (x + 1) * src_w / width).max(sx0 + 1).min(p.width);
            let mut sum = [0u32; 3];
            let mut n = 0u32;
            for sy in sy0..sy1 {
                let row = sy as usize * p.width as usize * 4;
                for sx in sx0..sx1 {
                    let at = row + sx as usize * 4;
                    for c in 0..3 {
                        sum[c] += u32::from(p.bgra[at + c]);
                    }
                    n += 1;
                }
            }
            let at = (y as usize * width as usize + x as usize) * 3;
            for c in 0..3 {
                out[at + c] = (sum[c] / n.max(1)) as u8;
            }
        }
    }
    let band = Arc::new(out);
    if made.len() >= 4 {
        made.remove(0);
    }
    made.push(((width, height, focus), band.clone()));
    Some(band)
}
