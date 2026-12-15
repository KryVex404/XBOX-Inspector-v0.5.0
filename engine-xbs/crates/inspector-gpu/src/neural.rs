//! XBOX-Inspector's DLSS 5 stage: NVIDIA's neural rendering (DLSS-NR, `nvngx_dlssnr.dll`,
//! NGX feature 18 on drivers from 621.47) run on the finished frame: tone mapped, right
//! before the title draws its interface over it (`crate::hudless` finds that draw), so the
//! interface is never touched. Depth and motion vectors are our copies of the ones the
//! title hands its upscaler (`crate::dlssfg::dispatched`).
//!
//! Its strengths follow the realism level (F1, 1x to 5x): full DLSS 5 neural rendering,
//! intensity 0.76 at 1x to 1.0 at 5x, tone and structure with it.
//!
//! On by default where the driver and `nvngx_dlssnr.dll` are there; `XBS_DLSS5=0` off.
//! Strengths by hand: `XBS_DLSS5_INTENSITY`, `_TONE`, `_LOCAL_TONE`, `_STRUCTURE`, `_SKIN`
//! (0 to 1).

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

use crate::dlss::{Map, Ngx, succeeded};

/// NGX's feature number of DLSS-NR (found by asking 12 to 40 on driver 621.47).
const FEATURE_NR: i32 = 18;

struct Made {
    handle: usize,
    params: usize,
    size: [u32; 2],
}

/// The frame's depth and motion vectors (our copies, at rest as non-pixel shader resources).
struct Inputs {
    depth: ID3D12Resource,
    vectors: ID3D12Resource,
    render: [u32; 2],
    vectors_size: [u32; 2],
    scale: [f32; 2],
    depth_inverted: bool,
    reset: bool,
    frame: u64,
}

/// Our colour copy (at rest: non-pixel shader resource) and output (unordered access).
struct Pictures {
    color: ID3D12Resource,
    output: ID3D12Resource,
    key: (u64, u32, i32),
}

// SAFETY: D3D12 resources are free-threaded.
unsafe impl Send for Inputs {}
unsafe impl Send for Pictures {}

static MADE: Mutex<Option<Made>> = Mutex::new(None);

/// A feature given up for the card's memory: released once the list that last used it has run.
struct Release {
    handle: usize,
    params: usize,
}

impl Drop for Release {
    fn drop(&mut self) {
        if let Some(ngx) = crate::dlss::ngx() {
            let _held = crate::dlss::lock();
            // SAFETY: the feature and map this module made; no list still to run names them.
            unsafe {
                (ngx.release)(self.handle as *mut c_void);
                (ngx.destroy)(self.params as *mut _);
            }
        }
    }
}

/// DLSS-NR's memory on the card for a frame of `size`: about 500 MB at 2560x1440 (measured
/// on an RTX 5060: 6.19 GB in use without it, 6.69 GB with it), growing with the pixels.
fn memory_for(size: [u32; 2]) -> u64 {
    (500u64 << 20) * u64::from(size[0]) * u64::from(size[1]) / (2560 * 1440)
}
static INPUTS: Mutex<Option<Inputs>> = Mutex::new(None);
static PICTURES: Mutex<Option<Pictures>> = Mutex::new(None);
static REFUSED: AtomicBool = AtomicBool::new(false);
static EVALUATED: AtomicU64 = AtomicU64::new(0);
static FAILED: AtomicU64 = AtomicU64::new(0);
static LAST_FRAME: AtomicU64 = AtomicU64::new(u64::MAX);

fn wanted() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("XBS_DLSS5").map_or(true, |v| v.trim() != "0");
        let file = crate::dlss::model_folder().is_some_and(|dir| std::path::Path::new(&dir).join("nvngx_dlssnr.dll").is_file());
        if on && !file {
            tracing::info!("DLSS 5 (DLSS-NR): no nvngx_dlssnr.dll in the DLSS folder; off");
        }
        on && file
    })
}

/// Whether DLSS 5 wants the frame's depth and motion vectors copied (and the interface
/// composite looked for).
pub(crate) fn wants_inputs() -> bool {
    // SLOP `lean-read` keeps the title's shader-resource layout, from which the copies of the
    // inputs (no barriers of their own) may not read: DLSS 5 stays off with it.
    !crate::slop::on("lean-read")
        && !REFUSED.load(Relaxed) && crate::sharpen::realism_level() > 0.0 && crate::dlss::ngx().is_some() && wanted()
}

/// `XBS_DLSS5_RATIO`: the share of the frame's size DLSS-NR works at inside (0.25 to 1).
fn scaling_ratio() -> f32 {
    std::env::var("XBS_DLSS5_RATIO").ok().and_then(|v| v.trim().parse::<f32>().ok()).map_or(1.0, |v| v.clamp(0.25, 1.0))
}

/// `XBS_DLSS5_PERF`: NGX's performance/quality value at the feature's making (0 most speed).
fn perf_quality() -> i32 {
    std::env::var("XBS_DLSS5_PERF").ok().and_then(|v| v.trim().parse::<i32>().ok()).unwrap_or(1)
}

fn knob(name: &str, default: f32) -> f32 {
    std::env::var(name).ok().and_then(|v| v.trim().parse::<f32>().ok()).map_or(default, |v| v.clamp(0.0, 1.0))
}

/// The strengths for realism `level` (0 to 5): intensity, global tone, local tone, local
/// structure, skin structure.
fn strengths(level: f32) -> [f32; 5] {
    let k = (level / 5.0).clamp(0.0, 1.0);
    [
        knob("XBS_DLSS5_INTENSITY", 0.70 + 0.30 * k),
        knob("XBS_DLSS5_TONE", 0.40 + 0.40 * k),
        knob("XBS_DLSS5_LOCAL_TONE", 0.50 + 0.50 * k),
        knob("XBS_DLSS5_STRUCTURE", 0.60 + 0.40 * k),
        knob("XBS_DLSS5_SKIN", 0.50 + 0.50 * k),
    ]
}

/// At the title's upscaler dispatch: our copies of its depth and motion vectors.
pub(crate) fn remember(
    depth: &ID3D12Resource,
    vectors: &ID3D12Resource,
    render: [u32; 2],
    vectors_size: [u32; 2],
    scale: [f32; 2],
    depth_inverted: bool,
    reset: bool,
) {
    *INPUTS.lock().unwrap_or_else(|e| e.into_inner()) = Some(Inputs {
        depth: depth.clone(),
        vectors: vectors.clone(),
        render,
        vectors_size,
        scale,
        depth_inverted,
        reset,
        frame: crate::frame::current(),
    });
}

fn make(ngx: &Ngx, list: *mut c_void, size: [u32; 2]) -> Option<Made> {
    let mut params = std::ptr::null_mut();
    // SAFETY: a map the core makes, kept with the feature.
    if !succeeded(unsafe { (ngx.allocate)(&mut params) }) || params.is_null() {
        return None;
    }
    let map = Map { params, layout: ngx.layout };
    map.set_u32(c"CreationNodeMask", 1);
    map.set_u32(c"VisibilityNodeMask", 1);
    for (name, v) in [(c"Width", size[0]), (c"Height", size[1]), (c"OutWidth", size[0]), (c"OutHeight", size[1])] {
        map.set_u32(name, v);
    }
    map.set_u32(c"DLSSNR.Width", size[0]);
    map.set_u32(c"DLSSNR.Height", size[1]);
    map.set_u32(c"DLSSNR.Hint.Render.Preset", 0);
    map.set_i32(c"FreeMemOnReleaseFeature", 1);
    map.set_i32(c"PerfQualityValue", perf_quality());
    map.set_f32(c"DLSSNR.ScalingRatio", scaling_ratio());
    let mut handle = std::ptr::null_mut();
    // SAFETY: an open host list, the map and an out pointer.
    let result = unsafe { (ngx.create)(list, FEATURE_NR, params, &mut handle) };
    if !succeeded(result) || handle.is_null() {
        tracing::warn!(result = format_args!("{result:#x}"), "DLSS 5 (DLSS-NR): the feature was not made; the picture goes on without it");
        // SAFETY: the map from `allocate`.
        unsafe { (ngx.destroy)(params) };
        return None;
    }
    tracing::info!(size = format_args!("{}x{}", size[0], size[1]), "DLSS 5 (DLSS-NR): feature made, run on every finished frame before its interface");
    Some(Made { handle: handle as usize, params: params as usize, size })
}

fn pictures(target: &ID3D12Resource) -> Option<(ID3D12Resource, ID3D12Resource)> {
    // SAFETY: a live resource.
    let desc = unsafe { target.GetDesc() };
    if desc.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D || desc.DepthOrArraySize != 1 || desc.SampleDesc.Count != 1 {
        return None;
    }
    let key = (desc.Width, desc.Height, desc.Format.0);
    let mut slot = PICTURES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = slot.as_ref().filter(|p| p.key == key) {
        return Some((p.color.clone(), p.output.clone()));
    }
    let base = D3D12_RESOURCE_DESC { MipLevels: 1, Alignment: 0, Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN, Flags: D3D12_RESOURCE_FLAG_NONE, ..desc };
    let color = crate::dlssfg::texture(&base, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE)?;
    let output = crate::dlssfg::texture(
        &D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, ..base },
        D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
    )?;
    *slot = Some(Pictures { color: color.clone(), output: output.clone(), key });
    Some((color, output))
}

fn transition(resource: &ID3D12Resource, before: D3D12_RESOURCE_STATES, after: D3D12_RESOURCE_STATES) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                // SAFETY: a borrowed pointer the barrier never releases.
                pResource: unsafe { std::mem::transmute_copy(resource) },
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: before,
                StateAfter: after,
            }),
        },
    }
}

fn location(texture: &ID3D12Resource) -> D3D12_TEXTURE_COPY_LOCATION {
    D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: a borrowed pointer the location never releases.
        pResource: unsafe { std::mem::transmute_copy(texture) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    }
}

/// Right before the title's interface composite into the texture it presents (`target`,
/// in `layout` at this point of `list`): DLSS 5 on it, the result copied back. Whether
/// anything of NGX's was recorded (the caller sets the title's state again).
pub(crate) fn before_interface(list: &crate::host::HostList, target: &ID3D12Resource, layout: u32, auto_mask: bool) -> bool {
    let frame = crate::frame::current();
    if LAST_FRAME.swap(frame, Relaxed) == frame {
        return false;
    }
    let Some(ngx) = crate::dlss::ngx() else { return false };
    let level = crate::sharpen::realism_level();
    let guard = INPUTS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(inputs) = guard.as_ref().filter(|i| frame.saturating_sub(i.frame) <= 1) else { return false };
    let Some((color, output)) = pictures(target) else { return false };
    // SAFETY: a live resource.
    let desc = unsafe { target.GetDesc() };
    let size = [desc.Width as u32, desc.Height];
    let raw = list.list.as_raw();
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if made.as_ref().is_some_and(|m| m.size != size) {
        *made = None;
    }
    if made.is_none() {
        if let Some(f) = crate::cardmem::figures()
            && f.used + memory_for(size) > f.budget
        {
            tracing::warn!(
                size = format_args!("{}x{}", size[0], size[1]),
                in_use_mb = f.used >> 20,
                needs_mb = memory_for(size) >> 20,
                budget_mb = f.budget >> 20,
                "DLSS 5 (DLSS-NR): not made, it would not fit in the card's memory (the frame would fall to a few per second)"
            );
            REFUSED.store(true, Relaxed);
            return false;
        }
        let fresh = {
            let _held = crate::dlss::lock();
            make(ngx, raw, size)
        };
        if fresh.is_none() {
            REFUSED.store(true, Relaxed);
            return true;
        }
        *made = fresh;
    }
    // Over the card's budget while it runs: given up, its memory freed after this list.
    if let Some(f) = crate::cardmem::figures()
        && f.used > f.budget
    {
        if let Some(m) = made.take() {
            tracing::warn!(in_use_mb = f.used >> 20, budget_mb = f.budget >> 20, "DLSS 5 (DLSS-NR): turned off, the card's memory is over its budget");
            list.hold(Box::new(Release { handle: m.handle, params: m.params }));
        }
        REFUSED.store(true, Relaxed);
        return false;
    }
    let Some(m) = made.as_ref() else { return false };
    let l = &list.list;
    let rest_in = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
    // The finished frame into our colour copy.
    let [src_to, src_back] = crate::barriers::around(target, crate::barriers::WHOLE, layout, crate::barriers::ACCESS_COPY_SOURCE);
    // SAFETY: an open list; the target, live, and our textures, which the list keeps.
    unsafe {
        crate::barriers::record_textures(l, std::slice::from_ref(&src_to));
        l.ResourceBarrier(&[transition(&color, rest_in, D3D12_RESOURCE_STATE_COPY_DEST)]);
        l.CopyTextureRegion(&location(&color), 0, 0, 0, &location(target), None);
        l.ResourceBarrier(&[transition(&color, D3D12_RESOURCE_STATE_COPY_DEST, rest_in)]);
        crate::barriers::record_textures(l, std::slice::from_ref(&src_back));
    }
    let map = Map { params: m.params as *mut _, layout: ngx.layout };
    let [intensity, tone, local_tone, structure, skin] = strengths(level);
    let result = {
        let _held = crate::dlss::lock();
        map.set_resource(c"DLSSNR.Color", color.as_raw());
        map.set_resource(c"DLSSNR.Output", output.as_raw());
        map.set_resource(c"DLSSNR.Depth", inputs.depth.as_raw());
        map.set_resource(c"DLSSNR.MVec", inputs.vectors.as_raw());
        map.set_u32(c"DLSSNR.Enabled", 1);
        map.set_f32(c"DLSSNR.ScalingRatio", scaling_ratio());
        map.set_u32(c"DLSSNR.Width", size[0]);
        map.set_u32(c"DLSSNR.Height", size[1]);
        for (base, sub) in [("Color", size), ("Output", size), ("Depth", inputs.render), ("MVec", inputs.vectors_size)] {
            let w = std::ffi::CString::new(format!("DLSSNR.{base}SubrectWidth")).unwrap_or_default();
            let h = std::ffi::CString::new(format!("DLSSNR.{base}SubrectHeight")).unwrap_or_default();
            map.set_u32(&w, sub[0]);
            map.set_u32(&h, sub[1]);
        }
        map.set_u32(c"DLSSNR.DepthInverted", u32::from(inputs.depth_inverted));
        map.set_f32(c"DLSSNR.MVecScaleX", if inputs.scale[0] == 0.0 { 1.0 } else { inputs.scale[0] });
        map.set_f32(c"DLSSNR.MVecScaleY", if inputs.scale[1] == 0.0 { 1.0 } else { inputs.scale[1] });
        map.set_u32(c"DLSSNR.Reset", u32::from(inputs.reset));
        map.set_u32(c"DLSSNR.UseAutoMask", u32::from(auto_mask));
        map.set_f32(c"DLSSNR.Intensity", intensity);
        map.set_f32(c"DLSSNR.GlobalToneStrength", tone);
        map.set_f32(c"DLSSNR.LocalToneStrength", local_tone);
        map.set_f32(c"DLSSNR.LocalStructureStrength", structure);
        map.set_f32(c"DLSSNR.SkinStructureStrength", skin);
        // SAFETY: an open host list, a live feature and its map.
        unsafe { (ngx.evaluate)(raw, m.handle as *const c_void, map.params, std::ptr::null()) }
    };
    list.keep(&color);
    list.keep(&output);
    if !succeeded(result) {
        if FAILED.fetch_add(1, Relaxed) < 3 {
            tracing::warn!(result = format_args!("{result:#x}"), "DLSS 5 (DLSS-NR): evaluation failed (said 3 times at most)");
        }
        return true;
    }
    // Our output back into the frame.
    let [dst_to, dst_back] = crate::barriers::around(target, crate::barriers::WHOLE, layout, crate::barriers::ACCESS_COPY_DEST);
    // SAFETY: as above.
    unsafe {
        crate::barriers::record_textures(l, std::slice::from_ref(&dst_to));
        l.ResourceBarrier(&[transition(&output, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
        l.CopyTextureRegion(&location(target), 0, 0, 0, &location(&output), None);
        l.ResourceBarrier(&[transition(&output, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_UNORDERED_ACCESS)]);
        crate::barriers::record_textures(l, std::slice::from_ref(&dst_back));
    }
    if EVALUATED.fetch_add(1, Relaxed) == 0 {
        tracing::info!(level, intensity, tone, local_tone, structure, skin, format = desc.Format.0, "DLSS 5 (DLSS-NR): first frame evaluated");
    }
    true
}

/// Frames DLSS 5 ran on, and failed on.
#[allow(dead_code)]
pub fn counts() -> (u64, u64) {
    (EVALUATED.load(Relaxed), FAILED.load(Relaxed))
}
