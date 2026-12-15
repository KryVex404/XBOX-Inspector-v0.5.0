//! Sharpening of the upscaled picture, one strength for whichever upscaler
//! answers the title's (the layer's settings, [`ask`]): FSR sharpens with
//! its own RCAS, given the strength in its dispatch (`crate::fsr`); DLSS
//! has no sharpening of its own, so an NVIDIA Image Scaling pass of ours in
//! its sharpen-only mode runs on DLSS's output, in the title's list where
//! the dispatch stands. With the title's own upscaler nothing is sharpened.
//!
//! The title sharpens neither: its FidelityFX dispatch asks for none (the
//! FSR object's sharpness, 0 from its constructor), and its own sharpening
//! pass runs only below upscaler mode 2, so never with TAA2 (6) or
//! FidelityFX (7). Off
//! by default, as on the console.
//!
//! # The pass ([`record`])
//!
//! NVIDIA's sources (Image Scaling SDK 1.0.3, MIT: `nis/LICENSE.txt`),
//! unchanged, `NVSharpen` with the options NVIDIA's `NISOptimizer` gives
//! sharpening alone on its own cards (DLSS runs on no other), compiled by
//! `D3DCompile` at the first pass (`crate::host::compile`, cs_5_1; NIS's
//! HLSL 5 path takes both compilers it may be, Microsoft's and Wine's
//! vkd3d-shader). NIS reads one texture and writes another; DLSS wrote the
//! title's output, so the output's first subresource is copied into a
//! texture of ours (made for its size and format, again when they change)
//! and NIS writes from that back into the output. The output stands in the
//! unordered access layout the title hands it in (`crate::dlss` `output`):
//! it is taken to the copy's layout and back around the copy, and NIS
//! writes it there. Our texture rests in the common layout, which holds
//! the shader's read, and is taken to the copy's layout and back around
//! the copy; those barriers order the copy after the previous pass's read
//! and before this one's. Root
//! signature, pipeline and the shader-visible heap of the two views are
//! ours; the title's next draw or dispatch sets its own again
//! (`crate::draw::State::after_foreign`, as after NGX).
//!
//! The mode follows the context's FFX_HDR. With it the upscaler's output
//! is linear and scene-referred (the title's tone mapping comes after it):
//! NIS's linear HDR mode, which sharpens the square root of the luminance
//! and scales the colour by the change, never below 0, and with no clamp
//! (its clamp, at 12.5, would cut the highlights the tone mapping has yet
//! to compress). Without it the input is in [0, 1], as FSR takes it: the
//! SDR mode, which adds the change to each channel, clamped to [0, 1].
//! Not known: where the title's unexposed values lie against the scale
//! NIS's linear mode is tuned for (1.0 is 80 nits, 12.5 is 1000); its edge
//! threshold and its luminance ramp are absolute, its correction relative.
//!
//! A failure (the compiler, the host's objects, a format the host cannot
//! sample or store) is said once and gives the pass up for the run: the
//! picture stays as DLSS made it.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use crate::barriers::{ACCESS_COPY_DEST, ACCESS_COPY_SOURCE, LAYOUT_COMMON, LAYOUT_UNORDERED_ACCESS};
use crate::host::HostList;

/// The strength asked for, 0 (off) to 1, as an `f32`'s bits.
static ASKED: AtomicU32 = AtomicU32::new(0);

/// Asks for a strength, 0 (off) to 1; taken at the next dispatch.
pub fn ask(strength: f64) {
    let s = if strength.is_finite() { strength.clamp(0.0, 1.0) as f32 } else { 0.0 };
    ASKED.store(s.to_bits(), Relaxed);
}

/// The strength asked for, 0 (off) to 1.
pub fn strength() -> f32 {
    f32::from_bits(ASKED.load(Relaxed))
}

const NIS_MAIN: &str = include_str!("nis/NIS_Main.hlsl");
const NIS_SCALER: &str = include_str!("nis/NIS_Scaler.h");

/// `NISOptimizer` (`NIS_Config.h`) for sharpening alone on NVIDIA's cards:
/// 32 by 32 pixels to a group of 128 threads.
const BLOCK: u32 = 32;
const THREADS: u32 = 128;

/// Views in our heap, used as a ring: a pass writes two (our texture's
/// shader view, the output's unordered access view), which last until its
/// list has run.
const VIEWS: u32 = 64;

/// The first subresource, as a barrier's range.
const FIRST: [u32; 6] = [0; 6];

/// Why the pass was given up for the run.
static GIVEN_UP: OnceLock<String> = OnceLock::new();
/// The frame of the last DLSS evaluation ([`record`]; 0: none yet) and
/// whether it was HDR.
static LAST_DLSS: AtomicU64 = AtomicU64::new(0);
static HDR: AtomicBool = AtomicBool::new(false);
/// Passes recorded since the last report; copies of the output made since
/// the start.
static PASSES: AtomicU64 = AtomicU64::new(0);
static MADE: AtomicU64 = AtomicU64::new(0);

fn give_up(why: String) {
    if GIVEN_UP.set(why.clone()).is_ok() {
        tracing::warn!("sharpening: NVIDIA Image Scaling given up for the run; DLSS's picture is not sharpened: {why}");
    }
}

/// `NISConfig` (`NIS_Config.h`), the shader's constants in their order
/// (read by the shader alone, from the bytes).
#[repr(C)]
#[derive(Clone, Copy)]
#[allow(dead_code)]
struct Config {
    detect_ratio: f32,
    detect_thres: f32,
    min_contrast_ratio: f32,
    ratio_norm: f32,
    contrast_boost: f32,
    eps: f32,
    sharp_start_y: f32,
    sharp_scale_y: f32,
    sharp_strength_min: f32,
    sharp_strength_scale: f32,
    sharp_limit_min: f32,
    sharp_limit_scale: f32,
    scale: [f32; 2],
    dst_norm: [f32; 2],
    src_norm: [f32; 2],
    input_viewport: [u32; 4],
    output_viewport: [u32; 4],
    reserved: [f32; 2],
}

/// The constants' 32-bit values.
const CONSTANTS: u32 = (size_of::<Config>() / 4) as u32;
const _: () = assert!(CONSTANTS == 28);

/// `NVSharpenUpdateConfig` (`NIS_Config.h`) for the whole of a `width` x
/// `height` texture, sharpness `sharpness`, linear HDR (`hdr`) or SDR.
fn config(sharpness: f32, width: u32, height: u32, hdr: bool) -> Config {
    let slider = sharpness.clamp(0.0, 1.0) - 0.5;
    // Different scales below and above the middle: 0 sharpens nothing, 1
    // not too much.
    let (max_scale, min_scale, limit_scale) = if slider >= 0.0 { (1.25, 1.25, 1.25) } else { (1.75, 1.0, 1.0) };
    let (detect_thres, min_contrast, max_contrast, start_y, end_y) =
        if hdr { (32.0 / 1024.0, 1.5, 5.0, 0.3, 0.5) } else { (64.0 / 1024.0, 2.0, 10.0, 0.45, 0.9) };
    let (strength_min, strength_max, limit_min, limit_max) = if hdr {
        (
            (0.4 + slider * min_scale * 1.1f32).max(0.0),
            2.2 + slider * max_scale * 1.8,
            (0.10 + slider * limit_scale * 0.28f32).max(0.06),
            0.6 + slider * limit_scale * 0.6,
        )
    } else {
        (
            (0.4 + slider * min_scale * 1.2f32).max(0.0),
            1.6 + slider * max_scale * 1.8,
            (0.14 + slider * limit_scale * 0.32f32).max(0.1),
            0.5 + slider * limit_scale * 0.6,
        )
    };
    let norm = [1.0 / width as f32, 1.0 / height as f32];
    Config {
        detect_ratio: 2.0 * 1127.0 / 1024.0,
        detect_thres,
        min_contrast_ratio: min_contrast,
        ratio_norm: 1.0 / (max_contrast - min_contrast),
        contrast_boost: 1.0,
        eps: 1.0 / 255.0,
        sharp_start_y: start_y,
        sharp_scale_y: 1.0 / (end_y - start_y),
        sharp_strength_min: strength_min,
        sharp_strength_scale: strength_max - strength_min,
        sharp_limit_min: limit_min,
        sharp_limit_scale: limit_max - limit_min,
        scale: [1.0, 1.0],
        dst_norm: norm,
        src_norm: norm,
        input_viewport: [0, 0, width, height],
        output_viewport: [0, 0, width, height],
        reserved: [0.0; 2],
    }
}

/// The shader's source: NIS's options ahead of its main file, its header
/// in the place the main file includes it.
fn source(hdr: bool) -> String {
    let options = format!(
        "#define NIS_SCALER 0\n#define NIS_HDR_MODE {}\n#define NIS_CLAMP_OUTPUT {}\n#define NIS_BLOCK_WIDTH {BLOCK}\n\
         #define NIS_BLOCK_HEIGHT {BLOCK}\n#define NIS_THREAD_GROUP_SIZE {THREADS}\n",
        u8::from(hdr),
        u8::from(!hdr)
    );
    options + &NIS_MAIN.replacen("#include \"NIS_Scaler.h\"", NIS_SCALER, 1)
}

/// What the pass records with: the heap of its views, the root signature,
/// a pipeline for each mode (SDR, linear HDR; made at its first pass, None
/// if it could not be), and our texture.
struct Pass {
    views: ID3D12DescriptorHeap,
    cpu: usize,
    gpu: u64,
    step: u32,
    next: AtomicU32,
    root: ID3D12RootSignature,
    pipelines: [OnceLock<Option<ID3D12PipelineState>>; 2],
    copy: Mutex<Option<ID3D12Resource>>,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Pass {}
// SAFETY: as above.
unsafe impl Sync for Pass {}

fn pass(device: &ID3D12Device) -> Option<&'static Pass> {
    static PASS: OnceLock<Option<Pass>> = OnceLock::new();
    PASS.get_or_init(|| Pass::new(device).map_err(|e| give_up(format!("its heap or root signature ({e})"))).ok())
        .as_ref()
}

impl Pass {
    fn new(device: &ID3D12Device) -> windows::core::Result<Pass> {
        let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        let range = |kind, at| D3D12_DESCRIPTOR_RANGE {
            RangeType: kind,
            NumDescriptors: 1,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: at,
        };
        // t0, then u0.
        let ranges = [range(D3D12_DESCRIPTOR_RANGE_TYPE_SRV, 0), range(D3D12_DESCRIPTOR_RANGE_TYPE_UAV, 1)];
        let params = [
            crate::host::root_param_constants(0, CONSTANTS),
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                        NumDescriptorRanges: ranges.len() as u32,
                        pDescriptorRanges: ranges.as_ptr(),
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
        ];
        // s0: NIS's `samplerLinearClamp`.
        let sampler = D3D12_STATIC_SAMPLER_DESC {
            Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
            MaxLOD: f32::MAX,
            ShaderRegister: 0,
            RegisterSpace: 0,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            ..Default::default()
        };
        let desc = D3D12_ROOT_SIGNATURE_DESC {
            NumParameters: params.len() as u32,
            pParameters: params.as_ptr(),
            NumStaticSamplers: 1,
            pStaticSamplers: &sampler,
            Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
        };
        // SAFETY: the description points at the live parameters, ranges and
        // sampler; the blob's bytes are used before it is dropped; plain
        // heap creation and queries.
        unsafe {
            let mut blob: Option<windows::Win32::Graphics::Direct3D::ID3DBlob> = None;
            D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)?;
            let blob = blob.ok_or_else(windows::core::Error::empty)?;
            let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
            let root: ID3D12RootSignature = device.CreateRootSignature(0, bytes)?;
            let views: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: kind,
                NumDescriptors: VIEWS,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })?;
            Ok(Pass {
                cpu: views.GetCPUDescriptorHandleForHeapStart().ptr,
                gpu: views.GetGPUDescriptorHandleForHeapStart().ptr,
                step: device.GetDescriptorHandleIncrementSize(kind),
                views,
                next: AtomicU32::new(0),
                root,
                pipelines: [OnceLock::new(), OnceLock::new()],
                copy: Mutex::new(None),
            })
        }
    }

    /// The pipeline of the linear HDR mode (`hdr`) or the SDR one.
    fn pipeline(&self, device: &ID3D12Device, hdr: bool) -> Option<&ID3D12PipelineState> {
        self.pipelines[usize::from(hdr)]
            .get_or_init(|| {
                let made = self.make(device, hdr);
                made.map_err(|e| give_up(format!("its pipeline, HDR {hdr} ({e})"))).ok()
            })
            .as_ref()
    }

    fn make(&self, device: &ID3D12Device, hdr: bool) -> windows::core::Result<ID3D12PipelineState> {
        use windows::core::s;
        let code = crate::host::compile(&source(hdr), s!("main"), s!("cs_5_1"))?;
        // SAFETY: the description points at the live code and root
        // signature through the call.
        unsafe {
            device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&self.root),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            })
        }
    }

    /// Our texture for an output of `desc`: the one there is if it has the
    /// output's size and format, else a new one in the common layout.
    fn copy(&self, device: &ID3D12Device, desc: &D3D12_RESOURCE_DESC, hdr: bool) -> Option<ID3D12Resource> {
        let mut copy = self.copy.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = copy.as_ref() {
            // SAFETY: a live resource.
            let d = unsafe { c.GetDesc() };
            if (d.Width, d.Height, d.Format) == (desc.Width, desc.Height, desc.Format) {
                return Some(c.clone());
            }
        }
        if desc.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D || desc.DepthOrArraySize != 1 || desc.SampleDesc.Count != 1 {
            give_up(format!("the output is no plain 2D texture ({desc:?})"));
            return None;
        }
        if !usable(device, desc.Format) {
            give_up(format!("the output's format {} cannot be sampled and stored by shaders on this host", desc.Format.0));
            return None;
        }
        let made_desc = D3D12_RESOURCE_DESC {
            MipLevels: 1,
            Alignment: 0,
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: D3D12_RESOURCE_FLAG_NONE,
            ..*desc
        };
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let mut made: Option<ID3D12Resource> = None;
        // SAFETY: plain creation of a texture; the common state is the
        // common layout.
        let result = unsafe {
            device.CreateCommittedResource(
                &heap,
                D3D12_HEAP_FLAG_NONE,
                &made_desc,
                D3D12_RESOURCE_STATE_COMMON,
                None,
                &mut made,
            )
        };
        let made = match (result, made) {
            (Ok(()), Some(t)) => t,
            (result, _) => {
                give_up(format!("a copy of the output ({}x{}, format {}: {result:?})", desc.Width, desc.Height, desc.Format.0));
                return None;
            }
        };
        crate::hostmem::committed(crate::hostmem::Pool::Sharpen, &heap, &made);
        crate::residency::set_resource(device, &made, crate::residency::Priority::Critical);
        MADE.fetch_add(1, Relaxed);
        tracing::info!(
            size = format_args!("{}x{}", desc.Width, desc.Height),
            format = desc.Format.0,
            mode = if hdr { "linear HDR" } else { "SDR" },
            strength = strength(),
            "sharpening: NVIDIA Image Scaling on DLSS's picture; a copy of the output made for its size and format"
        );
        *copy = Some(made.clone());
        Some(made)
    }
}

/// Whether shaders on the host can sample `format` and store to it through
/// a typed unordered access view.
fn usable(device: &ID3D12Device, format: DXGI_FORMAT) -> bool {
    let mut support = D3D12_FEATURE_DATA_FORMAT_SUPPORT { Format: format, ..Default::default() };
    // SAFETY: a plain query into a struct of its size.
    let asked = unsafe {
        device.CheckFeatureSupport(D3D12_FEATURE_FORMAT_SUPPORT, (&raw mut support).cast(), size_of_val(&support) as u32)
    };
    asked.is_ok()
        && support.Support1.0 & D3D12_FORMAT_SUPPORT1_SHADER_SAMPLE.0 != 0
        && support.Support1.0 & D3D12_FORMAT_SUPPORT1_TYPED_UNORDERED_ACCESS_VIEW.0 != 0
        && support.Support2.0 & D3D12_FORMAT_SUPPORT2_UAV_TYPED_STORE.0 != 0
}

/// A DLSS evaluation was recorded into `list` (`crate::dlss` `dispatch`),
/// writing `output` (the host texture of the title's output) in linear HDR
/// (`hdr`, the context's FFX_HDR) or not: where a strength is asked, the
/// pass is recorded behind it (module comment), and the title's state is
/// set again by its next draw or dispatch.
/// The realism level in force (0 off, up to 5).
pub(crate) fn realism_level() -> f32 {
    realism()
}

/// A copy of the upscaled picture `output`, recorded into `list` (the texture the list keeps),
/// for a pass that reads it while writing `output` (DLSS 5, `crate::neural`).
pub(crate) fn copy_output(list: &HostList, output: *mut c_void, hdr: bool) -> Option<ID3D12Resource> {
    if GIVEN_UP.get().is_some() {
        return None;
    }
    // SAFETY: the host texture of the title's output, alive through this call.
    let output = unsafe { ID3D12Resource::from_raw_borrowed(&output) }?;
    let host = crate::host::host()?;
    let pass = pass(&host.device)?;
    // SAFETY: a live resource.
    let desc = unsafe { output.GetDesc() };
    let copy = pass.copy(&host.device, &desc, hdr)?;
    let location = |texture: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: a borrowed pointer the location never releases.
        pResource: unsafe { std::mem::transmute_copy(texture) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    let [output_there, output_back] = crate::barriers::around(output, FIRST, LAYOUT_UNORDERED_ACCESS, ACCESS_COPY_SOURCE);
    let [copy_there, copy_back] = crate::barriers::around(&copy, FIRST, LAYOUT_COMMON, ACCESS_COPY_DEST);
    let l = &list.list;
    // SAFETY: an open list; the output, live, and our texture, which the list keeps.
    unsafe {
        crate::barriers::record_textures(l, &[output_there, copy_there]);
        l.CopyTextureRegion(&location(&copy), 0, 0, 0, &location(output), None);
        crate::barriers::record_textures(l, &[output_back, copy_back]);
    }
    list.keep(&copy);
    Some(copy)
}

pub(crate) fn record(list: &HostList, state: &mut crate::draw::State, output: *mut c_void, hdr: bool) {
    LAST_DLSS.store(crate::frame::current().max(1), Relaxed);
    HDR.store(hdr, Relaxed);
    let strength = strength();
    let real = realism();
    if (strength <= 0.0 && real <= 0.0) || GIVEN_UP.get().is_some() {
        return;
    }
    // SAFETY: the host texture of the title's output, alive while the
    // title's resource is, through this call.
    let Some(output) = (unsafe { ID3D12Resource::from_raw_borrowed(&output) }) else { return };
    let Some(host) = crate::host::host() else { return };
    let Some(pass) = pass(&host.device) else { return };
    let Some(pipeline) = (if real > 0.0 { realism_pipeline(&host.device, &pass.root) } else { pass.pipeline(&host.device, hdr) }) else { return };
    // SAFETY: a live resource.
    let desc = unsafe { output.GetDesc() };
    let Some(copy) = pass.copy(&host.device, &desc, hdr) else { return };
    let (width, height) = (desc.Width as u32, desc.Height);
    let constants = config(strength, width, height, hdr);
    // XBOX-Inspector's realism pass takes its own few constants in the same root slots.
    let mut real_constants = [0u32; CONSTANTS as usize];
    if real > 0.0 {
        let vals = [real.to_bits(), (0.35 + real * 0.1).to_bits(), width, height, crate::frame::current() as u32, u32::from(hdr)];
        real_constants[..vals.len()].copy_from_slice(&vals);
    }
    let slot = pass.next.fetch_add(1, Relaxed) % (VIEWS / 2) * 2;
    let cpu = |at: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: pass.cpu + ((slot + at) * pass.step) as usize };
    let read = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: desc.Format,
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Texture2D: D3D12_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1, ..Default::default() },
        },
    };
    let write = D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: desc.Format,
        ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
        Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV { MipSlice: 0, PlaneSlice: 0 } },
    };
    let location = |texture: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: a borrowed pointer the location never releases.
        pResource: unsafe { std::mem::transmute_copy(texture) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    let [output_there, output_back] = crate::barriers::around(output, FIRST, LAYOUT_UNORDERED_ACCESS, ACCESS_COPY_SOURCE);
    let [copy_there, copy_back] = crate::barriers::around(&copy, FIRST, LAYOUT_COMMON, ACCESS_COPY_DEST);
    crate::cardzones::own(list, "layer: NIS sharpening of DLSS's picture");
    #[cfg(feature = "diagnostics")]
    list.note_op(|| "NIS sharpening (ours): DLSS's output copied, sharpened back into it".to_owned());
    let l = &list.list;
    // SAFETY: an open list; slots of our heap; the output, live, and our
    // texture, which the list keeps; our heap, root signature and pipeline,
    // live as long as the process; constants of the root signature's count.
    unsafe {
        host.device.CreateShaderResourceView(&copy, Some(&read), cpu(0));
        crate::shows::wrote(cpu(0), Some(&copy), "as NIS's view of its copy of the upscaled picture");
        host.device.CreateUnorderedAccessView(output, None::<&ID3D12Resource>, Some(&write), cpu(1));
        crate::shows::wrote(cpu(1), Some(output), "as NIS's view of the upscaled picture");
        crate::barriers::record_textures(l, &[output_there, copy_there]);
        l.CopyTextureRegion(&location(&copy), 0, 0, 0, &location(output), None);
        crate::barriers::record_textures(l, &[output_back, copy_back]);
        l.SetDescriptorHeaps(&[Some(pass.views.clone())]);
        l.SetComputeRootSignature(&pass.root);
        l.SetPipelineState(pipeline);
        if real > 0.0 {
            l.SetComputeRoot32BitConstants(0, CONSTANTS, real_constants.as_ptr().cast(), 0);
        } else {
            l.SetComputeRoot32BitConstants(0, CONSTANTS, (&raw const constants).cast(), 0);
        }
        l.SetComputeRootDescriptorTable(1, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: pass.gpu + u64::from(slot * pass.step) });
        if real > 0.0 {
            l.Dispatch(width.div_ceil(8), height.div_ceil(8), 1);
        } else {
            l.Dispatch(width.div_ceil(BLOCK), height.div_ceil(BLOCK), 1);
        }
    }
    list.keep(&copy);
    state.after_foreign(list);
    PASSES.fetch_add(1, Relaxed);
}

/// XBOX-Inspector's realism pass in the place of NIS on DLSS's picture, at a level from 0 (off)
/// to 5 (`XBS_REALISM`, `2x` by default; the F1 menu's Realism row changes it at once). What it
/// does to the light, as a real lens, eye and camera do:
/// - a veil of glare round bright sources (the light a lens and the eye's media scatter);
/// - local tone: the shadows and the highlights of each region rolled toward its own middle in
///   log luminance, as a camera's dynamic range holds them, the detail kept;
/// - contrast raised in the band of spatial frequencies the eye is most sensitive to, on the
///   luminance alone (the colour kept by the ratio), less where it is already strong;
/// - a faint luminance grain that changes each frame, more in the shadows.
static REAL_LEVEL: AtomicU32 = AtomicU32::new(u32::MAX);

fn realism() -> f32 {
    let bits = REAL_LEVEL.load(Relaxed);
    if bits != u32::MAX {
        return f32::from_bits(bits);
    }
    let level = std::env::var("XBS_REALISM")
        .ok()
        .and_then(|v| v.trim().trim_end_matches(['x', 'X']).parse::<f32>().ok())
        .unwrap_or(2.0)
        .clamp(0.0, 5.0);
    REAL_LEVEL.store(level.to_bits(), Relaxed);
    tracing::info!(level, "realism pass (XBS_REALISM): level");
    level
}

/// The F1 menu's Realism row: 0 (off) to 5, taken at the next frame.
pub fn ask_realism(level: f64) {
    let l = if level.is_finite() { level.clamp(0.0, 5.0) as f32 } else { 2.0 };
    REAL_LEVEL.store(l.to_bits(), Relaxed);
}

/// For the settings menu: the realism level in use.
pub fn realism_status() -> String {
    let l = realism();
    if l <= 0.0 { "off".to_owned() } else { format!("{l:.0}x: glare, local tone, eye contrast, grain") }
}

const REALISM_HLSL: &str = r#"
Texture2D<float4> src : register(t0);
RWTexture2D<float4> dst : register(u0);
cbuffer cb : register(b0) { float level; float grain; uint width; uint height; uint frame; uint hdr; };
float luma(float3 c) { return dot(c, float3(0.2126, 0.7152, 0.0722)); }
float3 at(int2 p) { p = clamp(p, int2(0, 0), int2(width - 1, height - 1)); return src.Load(int3(p, 0)).rgb; }
float pl(float3 c) { return hdr != 0 ? sqrt(max(luma(c), 0.0)) : luma(c); }
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= width || id.y >= height) return;
    int2 p = int2(id.xy);
    float4 c4 = src.Load(int3(p, 0));
    float3 c = max(c4.rgb, 0.0);
    float k = level / 5.0;
    float sc = float(height) / 1080.0;
    float range = hdr != 0 ? 2.0 : 1.0;
    // Perceptual luminance and two local means (3 x 3, and 3 x 3 at 3 px apart).
    float l0 = pl(c);
    float s1 = 0.0, w1 = 0.0;
    [unroll] for (int y = -1; y <= 1; y++) [unroll] for (int x = -1; x <= 1; x++) {
        float w = (x == 0 && y == 0) ? 4.0 : ((x == 0 || y == 0) ? 2.0 : 1.0);
        s1 += w * pl(at(p + int2(x, y))); w1 += w;
    }
    float s2 = 0.0;
    [unroll] for (int v = -1; v <= 1; v++) [unroll] for (int u = -1; u <= 1; u++) s2 += pl(at(p + int2(u, v) * 3));
    float b1 = s1 / w1, b2 = s2 / 9.0;
    // Wider surround (radius 24 px at 1080 lines) for local tone and glare: 16 taps on two rings.
    float3 glare = 0.0; float wide = 0.0;
    float thr = hdr != 0 ? 2.0 : 0.9;
    [unroll] for (int i = 0; i < 16; i++) {
        float ang = (float(i) + 0.5) * 0.3926991;
        float r = (i % 2 == 0 ? 9.0 : 24.0) * sc;
        float3 t = at(p + int2(round(cos(ang) * r), round(sin(ang) * r)));
        wide += pl(t);
        float tl = luma(t);
        glare += t * (max(tl - thr, 0.0) / max(tl, 1e-4)) * (i % 2 == 0 ? 1.0 : 0.55);
    }
    wide /= 16.0;
    glare /= 16.0;
    // Local tone: the pixel's distance from its surround's level, in log2 luminance, eased.
    float L = log2(max(l0, 1e-4));
    float M = log2(max(wide, 1e-4));
    float Lt = M + (L - M) * (1.0 - 0.06 * k);
    // Two tone curves at once (NLR A10): shadows under the surround lifted, highlights over
    // it compressed, each on its own, in place of one S-curve.
    float dsh = min(Lt - M, 0.0), dhi = max(Lt - M, 0.0);
    Lt = M + dsh * (1.0 - 0.10 * k) + dhi / (1.0 + 0.12 * k * dhi);
    // Eye-sensitivity band and the finest detail back on top.
    float band = b1 - b2;
    float gain = (0.45 + 0.75 * k) / (1.0 + abs(band) * 14.0 / range);
    float lt = exp2(Lt) + band * gain + (l0 - b1) * 0.10 * k;
    // Grain.
    float n = frac(sin(dot(float2(p) + float(frame % 64u) * 17.13, float2(12.9898, 78.233))) * 43758.5453) - 0.5;
    lt += n * grain * 0.016 * range * (1.0 - saturate(b1 / range));
    lt = max(lt, 0.0);
    // Back to colour: the ratio in the perceptual domain, then the glare added as light.
    float ratio = lt / max(l0, 1e-4);
    float3 o = (hdr != 0) ? c * ratio * ratio : c * ratio;
    if (l0 < 1e-4) o = c;
    o += glare * (0.03 + 0.10 * k);
    // An elliptical lens (NLR A5): a falloff stronger along the short side, and the red and
    // blue images split by a fraction of a pixel growing toward the edges.
    float2 q = (float2(p) + 0.5) / float2(width, height) - 0.5;
    float e = dot(q * q, float2(1.0, 1.35)) * 4.0;
    float2 dir = q * float2(1.0, 1.35) * (1.2 * k * sc);
    float3 cr = at(p + int2(round(dir * 2.0)));
    float3 cb = at(p - int2(round(dir * 2.0)));
    float ca = saturate(e) * 0.5 * k;
    o.r = lerp(o.r, cr.r * ratio * (hdr != 0 ? ratio : 1.0), ca);
    o.b = lerp(o.b, cb.b * ratio * (hdr != 0 ? ratio : 1.0), ca);
    o *= 1.0 - 0.14 * k * pow(saturate(e), 1.5);
    // Luminance and colour budgets apart (NLR B1): luminance detail stays everywhere, the
    // colour's saturation eases toward the edges as the eye's cones thin out.
    float lo = luma(o);
    o = lerp(o, lo.xxx, saturate(e - 0.35) * 0.10 * k);
    // One optical field over every highlight (NLR B4): all speculars breathe together by a
    // fraction of a percent, as seen through one lens.
    float hl = saturate((lo - (hdr != 0 ? 1.5 : 0.75)) * 2.0);
    float breathe = sin(float(frame) * 0.37) * 0.6 + sin(float(frame) * 0.113) * 0.4;
    o *= 1.0 + hl * breathe * 0.006 * k;
    if (hdr == 0) o = saturate(o);
    dst[p] = float4(o, c4.a);
}
"#;

const REALISM_FAST_HLSL: &str = r#"
Texture2D<float4> src : register(t0);
RWTexture2D<float4> dst : register(u0);
cbuffer cb : register(b0) { float level; float grain; uint width; uint height; uint frame; uint hdr; };
float luma(float3 c) { return dot(c, float3(0.2126, 0.7152, 0.0722)); }
float3 at(int2 p) { p = clamp(p, int2(0, 0), int2(width - 1, height - 1)); return src.Load(int3(p, 0)).rgb; }
float pl(float3 c) { return hdr != 0 ? sqrt(max(luma(c), 0.0)) : luma(c); }
groupshared float4 ring[16];
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID, uint3 gt : SV_GroupThreadID) {
    bool inside = id.x < width && id.y < height;
    int2 p = int2(min(id.xy, uint2(width - 1, height - 1)));
    float sc = float(height) / 1080.0;
    float thr = hdr != 0 ? 2.0 : 0.9;
    // SLOP realism-fast: the wide surround and the glare (rings of 9 and 24 px at 1080 lines)
    // taken once for each 2 x 2 block of pixels, at its first pixel, and shared.
    uint blk = (gt.y >> 1) * 4u + (gt.x >> 1);
    if ((gt.x & 1u) == 0u && (gt.y & 1u) == 0u) {
        float3 gl = 0.0; float wd = 0.0;
        [unroll] for (int i = 0; i < 16; i++) {
            float ang = (float(i) + 0.5) * 0.3926991;
            float r = (i % 2 == 0 ? 9.0 : 24.0) * sc;
            float3 t = at(p + int2(round(cos(ang) * r), round(sin(ang) * r)));
            wd += pl(t);
            float tl = luma(t);
            gl += t * (max(tl - thr, 0.0) / max(tl, 1e-4)) * (i % 2 == 0 ? 1.0 : 0.55);
        }
        ring[blk] = float4(gl / 16.0, wd / 16.0);
    }
    GroupMemoryBarrierWithGroupSync();
    if (!inside) return;
    float4 c4 = src.Load(int3(p, 0));
    float3 c = max(c4.rgb, 0.0);
    float k = level / 5.0;
    float range = hdr != 0 ? 2.0 : 1.0;
    // Perceptual luminance and two local means (3 x 3, and 3 x 3 at 3 px apart).
    float l0 = pl(c);
    float s1 = 0.0, w1 = 0.0;
    [unroll] for (int y = -1; y <= 1; y++) [unroll] for (int x = -1; x <= 1; x++) {
        float w = (x == 0 && y == 0) ? 4.0 : ((x == 0 || y == 0) ? 2.0 : 1.0);
        s1 += w * pl(at(p + int2(x, y))); w1 += w;
    }
    float s2 = 0.0;
    [unroll] for (int v = -1; v <= 1; v++) [unroll] for (int u = -1; u <= 1; u++) s2 += pl(at(p + int2(u, v) * 3));
    float b1 = s1 / w1, b2 = s2 / 9.0;
    float3 glare = ring[blk].rgb;
    float wide = ring[blk].a;
    // Local tone: the pixel's distance from its surround's level, in log2 luminance, eased.
    float L = log2(max(l0, 1e-4));
    float M = log2(max(wide, 1e-4));
    float Lt = M + (L - M) * (1.0 - 0.06 * k);
    // Two tone curves at once (NLR A10): shadows under the surround lifted, highlights over
    // it compressed, each on its own, in place of one S-curve.
    float dsh = min(Lt - M, 0.0), dhi = max(Lt - M, 0.0);
    Lt = M + dsh * (1.0 - 0.10 * k) + dhi / (1.0 + 0.12 * k * dhi);
    // Eye-sensitivity band and the finest detail back on top.
    float band = b1 - b2;
    float gain = (0.45 + 0.75 * k) / (1.0 + abs(band) * 14.0 / range);
    float lt = exp2(Lt) + band * gain + (l0 - b1) * 0.10 * k;
    // Grain.
    float n = frac(sin(dot(float2(p) + float(frame % 64u) * 17.13, float2(12.9898, 78.233))) * 43758.5453) - 0.5;
    lt += n * grain * 0.016 * range * (1.0 - saturate(b1 / range));
    lt = max(lt, 0.0);
    // Back to colour: the ratio in the perceptual domain, then the glare added as light.
    float ratio = lt / max(l0, 1e-4);
    float3 o = (hdr != 0) ? c * ratio * ratio : c * ratio;
    if (l0 < 1e-4) o = c;
    o += glare * (0.03 + 0.10 * k);
    // An elliptical lens (NLR A5): a falloff stronger along the short side, and the red and
    // blue images split by a fraction of a pixel growing toward the edges.
    float2 q = (float2(p) + 0.5) / float2(width, height) - 0.5;
    float e = dot(q * q, float2(1.0, 1.35)) * 4.0;
    float2 dir = q * float2(1.0, 1.35) * (1.2 * k * sc);
    float3 cr = at(p + int2(round(dir * 2.0)));
    float3 cb = at(p - int2(round(dir * 2.0)));
    float ca = saturate(e) * 0.5 * k;
    o.r = lerp(o.r, cr.r * ratio * (hdr != 0 ? ratio : 1.0), ca);
    o.b = lerp(o.b, cb.b * ratio * (hdr != 0 ? ratio : 1.0), ca);
    o *= 1.0 - 0.14 * k * pow(saturate(e), 1.5);
    // Luminance and colour budgets apart (NLR B1): luminance detail stays everywhere, the
    // colour's saturation eases toward the edges as the eye's cones thin out.
    float lo = luma(o);
    o = lerp(o, lo.xxx, saturate(e - 0.35) * 0.10 * k);
    // One optical field over every highlight (NLR B4): all speculars breathe together by a
    // fraction of a percent, as seen through one lens.
    float hl = saturate((lo - (hdr != 0 ? 1.5 : 0.75)) * 2.0);
    float breathe = sin(float(frame) * 0.37) * 0.6 + sin(float(frame) * 0.113) * 0.4;
    o *= 1.0 + hl * breathe * 0.006 * k;
    if (hdr == 0) o = saturate(o);
    dst[p] = float4(o, c4.a);
}
"#;

struct RealPipe(Option<ID3D12PipelineState>);
// SAFETY: D3D12 pipeline states are free-threaded.
unsafe impl Send for RealPipe {}
// SAFETY: as above.
unsafe impl Sync for RealPipe {}

fn realism_pipeline(device: &ID3D12Device, root: &ID3D12RootSignature) -> Option<&'static ID3D12PipelineState> {
    static PIPE: OnceLock<RealPipe> = OnceLock::new();
    PIPE.get_or_init(|| {
        use windows::core::s;
        let source = if crate::slop::on("realism-fast") { REALISM_FAST_HLSL } else { REALISM_HLSL };
        let made = crate::host::compile(source, s!("main"), s!("cs_5_1")).and_then(|code| {
            // SAFETY: the description points at the live code and root signature through the call.
            unsafe {
                device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(root),
                    CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                    ..Default::default()
                })
            }
        });
        RealPipe(made.map_err(|e| give_up(format!("the realism pass's pipeline ({e})"))).ok())
    })
    .0
    .as_ref()
}

/// For the settings menu: which sharpener runs, or why none.
pub fn status() -> String {
    if strength() <= 0.0 {
        return inspector_core::i18n::text("status.sharpen_off").to_owned();
    }
    if let Some(why) = GIVEN_UP.get() {
        return inspector_core::i18n::format("status.sharpen_nis_failed", &[why]);
    }
    match crate::dlss::upscaler() {
        crate::dlss::DLSS if LAST_DLSS.load(Relaxed) != 0 => {
            let mode = if HDR.load(Relaxed) {
                inspector_core::i18n::text("status.sharpen_mode_hdr")
            } else {
                "SDR"
            };
            inspector_core::i18n::format("status.sharpen_nis_mode", &[&mode])
        }
        crate::dlss::DLSS => inspector_core::i18n::text("status.sharpen_nis").to_owned(),
        crate::dlss::FSR => inspector_core::i18n::text("status.sharpen_fsr").to_owned(),
        _ => inspector_core::i18n::text("status.sharpen_title_unsupported").to_owned(),
    }
}

/// The report's line (diagnostics builds), once DLSS has evaluated.
#[cfg(feature = "diagnostics")]
pub(crate) fn report(frames: f64) {
    if LAST_DLSS.load(Relaxed) == 0 {
        return;
    }
    tracing::debug!(
        "  sharpening (NIS on DLSS's picture) per frame: {:.2} passes; strength {:.2}; since the start {} copies of the \
         output made{}",
        PASSES.swap(0, Relaxed) as f64 / frames,
        strength(),
        MADE.load(Relaxed),
        GIVEN_UP.get().map_or(String::new(), |why| format!("; given up: {why}")),
    );
}
