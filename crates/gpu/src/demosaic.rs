//! Adaptive Homogeneity-Directed demosaicing of a Bayer mosaic on the graphics card: the twin of
//! `lcc_raw::demosaic::ahd`, which stays the reference (`wgsl/demosaic.wgsl` has the kernels). It computes what the
//! processor's tiles compute, band by band over the whole picture (every stage reads the mirror image past the edge, as
//! the tiles do), so the result of a pixel does not depend on the band. The two paths differ by the rounding of the
//! card's arithmetic (fused multiply-adds, division): a homogeneity comparison that falls either side of a tie may pick
//! the other candidate at a pixel, and the blend keeps such a pixel close to the processor's.
//!
//! Like [`crate::clip`], the runner has devices of its own (one per card), respects the same switches and crash
//! sentinel, never panics, and every failure is an `Err` that makes the caller develop on the processor.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use bytemuck::{Pod, Zeroable};
use lcc_raster::Rgb32f;

pub use crate::ai::Card;
use crate::ai::NO_SECOND_CARD;

/// Longest wait for one band before the device is given up on.
const TIMEOUT: Duration = Duration::from_secs(60);
/// Output rows per band (each band is one submission).
const BAND: usize = 256;
/// The smallest side done on the card: the kernels' mirror reads assume a picture wider than their reach.
pub const MIN_SIDE: usize = 64;
/// Photos that can be on one card at once (each has its mosaic and bands on the card).
const IN_FLIGHT: usize = 2;
const CLOSING: &str = "the app is closing";

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    w: u32,
    h: u32,
    y0: u32,
    rows: u32,
    cfa: [u32; 4],
    blend: u32,
    clip_aware: u32,
    pad0: u32,
    pad1: u32,
}

struct Pipes {
    row_flags: wgpu::ComputePipeline,
    col_flags: wgpu::ComputePipeline,
    greens: wgpu::ComputePipeline,
    cands: wgpu::ComputePipeline,
    homog: wgpu::ComputePipeline,
    pick: wgpu::ComputePipeline,
}

struct Dev {
    device: wgpu::Device,
    queue: wgpu::Queue,
    info: wgpu::AdapterInfo,
    limits: wgpu::Limits,
    card: Card,
    layout: wgpu::BindGroupLayout,
    pipes: Pipes,
}

static DEVS: [OnceLock<Result<Dev, String>>; 2] = [const { OnceLock::new() }, const { OnceLock::new() }];
static BROKEN: [AtomicBool; 2] = [const { AtomicBool::new(false) }, const { AtomicBool::new(false) }];
static BROKEN_WHY: [Mutex<Option<String>>; 2] = [const { Mutex::new(None) }, const { Mutex::new(None) }];
static PERMITS: [(Mutex<usize>, Condvar); 2] = [(Mutex::new(0), Condvar::new()), (Mutex::new(0), Condvar::new())];
static TURN: AtomicUsize = AtomicUsize::new(0);

fn mark_broken(card: Card, why: &str) {
    let i = card.index();
    if let Some(w) = BROKEN_WHY.get(i) {
        let mut w = w.lock().unwrap_or_else(PoisonError::into_inner);
        if w.is_none() {
            *w = Some(why.to_string());
        }
    }
    if let Some(b) = BROKEN.get(i) {
        b.store(true, Ordering::Relaxed);
    }
}

/// Why the demosaic stopped being done on `card` (a device error), if it did.
pub fn broken_reason_on(card: Card) -> Option<String> {
    let i = card.index();
    BROKEN
        .get(i)
        .is_some_and(|b| b.load(Ordering::Relaxed))
        .then(|| BROKEN_WHY.get(i).and_then(|w| w.lock().unwrap_or_else(PoisonError::into_inner).clone()).unwrap_or_else(|| "device error".into()))
}

fn dev_on(card: Card) -> Result<&'static Dev, String> {
    if let Some(why) = broken_reason_on(card) {
        return Err(format!("stopped after a GPU failure: {why}"));
    }
    if let Some(why) = crate::switched_off() {
        return Err(why);
    }
    let slot = DEVS.get(card.index()).ok_or(NO_SECOND_CARD)?;
    let _work = match slot.get() {
        Some(_) => None,
        None => Some(crate::exit::enter().ok_or(CLOSING)?),
    };
    slot.get_or_init(|| create_device(card)).as_ref().map_err(Clone::clone)
}

fn create_device(card: Card) -> Result<Dev, String> {
    let Some(backends) = crate::backend::compute_backends() else { return Err(format!("disabled by {}=off", lcc_brand::env_var("GPU_BACKEND"))) };
    crate::init::create(backends, move || make_device(backends, card))
}

fn entry(binding: u32, ty: wgpu::BufferBindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    }
}

fn make_device(backends: wgpu::Backends, card: Card) -> Result<Dev, String> {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = backends;
    desc.backend_options = crate::backend::backend_options();
    desc.flags = crate::backend::instance_flags_from_env(desc.flags);
    let instance = crate::new_instance(desc);
    let adapter = crate::ai_adapter_on(&instance, backends, card == Card::Second)?;
    let info = adapter.get_info();
    if info.device_type == wgpu::DeviceType::Cpu {
        return Err(format!("software adapter ({}) skipped: the CPU is faster", info.name));
    }
    let limits = adapter.limits();
    if limits.max_storage_buffers_per_shader_stage < 7 || limits.max_compute_invocations_per_workgroup < 256 || limits.max_compute_workgroup_size_x < 16 {
        return Err(format!("{} is too limited for the demosaic kernels", info.name));
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some(match card {
            Card::Second => "lcc-demosaic-second",
            Card::Editing => "lcc-demosaic",
        }),
        required_limits: limits.clone(),
        ..Default::default()
    }))
    .map_err(|e| format!("{}: device creation failed ({e})", info.name))?;
    let which = card.id();
    device.on_uncaptured_error(std::sync::Arc::new(move |e| {
        log::error!("gpu (demosaic, {which} card): {e}");
        mark_broken(card, &format!("device error: {e}"));
    }));
    device.set_device_lost_callback(move |reason, msg| {
        log::error!("gpu (demosaic, {which} card): device lost ({reason:?}): {msg}");
        mark_broken(card, &format!("device lost ({reason:?}): {msg}"));
    });
    use wgpu::BufferBindingType::{Storage, Uniform};
    let rw = Storage { read_only: false };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("demosaic"),
        entries: &[entry(0, Uniform), entry(1, rw), entry(2, rw), entry(3, rw), entry(4, rw), entry(5, rw), entry(6, rw), entry(7, rw)],
    });
    // a kernel the driver or the shader checker refuses is an error here, not a broken device later
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    // the driver compiles the kernels here: a crash in it is reported at the next launch (issue #250)
    let pipes = crate::backend::with_marker("demosaic kernel compilation", || {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("demosaic"),
            source: wgpu::ShaderSource::Wgsl(include_str!("wgsl/demosaic.wgsl").into()),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let make = |name: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: Some(&pl),
                module: &module,
                entry_point: Some(name),
                compilation_options: wgpu::PipelineCompilationOptions { zero_initialize_workgroup_memory: false, ..Default::default() },
                cache: None,
            })
        };
        Pipes {
            row_flags: make("row_flags"),
            col_flags: make("col_flags"),
            greens: make("greens"),
            cands: make("cands"),
            homog: make("homog"),
            pick: make("pick"),
        }
    });
    if let Some(e) = pollster::block_on(scope.pop()) {
        return Err(format!("{}: the demosaic kernels did not compile: {e}", info.name));
    }
    log::info!("gpu (demosaic, {which} card): {} ({:?})", info.name, info.backend);
    Ok(Dev { device, queue, info, limits, card, layout, pipes })
}

/// A mosaic to develop: normalised samples (black 0, white 1), a Bayer pattern.
#[derive(Clone, Copy)]
pub struct Job<'a> {
    pub mosaic: &'a [f32],
    pub width: usize,
    pub height: usize,
    /// The colours (0 red, 1 green, 2 blue) of the 2 × 2 pattern at (0, 0), (1, 0), (0, 1), (1, 1).
    pub cfa: [u8; 4],
    /// The blend of the two candidates where their homogeneity is close (process V9), else the more homogeneous one.
    pub blend: bool,
    /// Candidates kept within their samples' range near clipped ones (process V9).
    pub clip_aware: bool,
}

/// Which cards [`ahd`] would try, the one whose turn it is first.
fn order() -> [Card; 2] {
    if TURN.fetch_add(1, Ordering::Relaxed) % 2 == 0 { [Card::Second, Card::Editing] } else { [Card::Editing, Card::Second] }
}

/// Develop `job` on a graphics card (the cards in turn, the other when one can't), or say why not.
pub fn ahd(job: &Job<'_>) -> Result<Rgb32f, String> {
    let mut why = String::new();
    for card in order() {
        match ahd_on(card, job) {
            Ok(img) => return Ok(img),
            Err(e) => {
                if why.is_empty() {
                    why = e;
                }
            }
        }
    }
    Err(why)
}

/// Whether some card could do a demosaic (a device exists or can be made): asks the drivers the first time.
pub fn available() -> bool {
    [Card::Second, Card::Editing].into_iter().any(|c| dev_on(c).is_ok())
}

struct Permit(usize);

impl Permit {
    fn take(card: Card) -> Permit {
        let i = card.index();
        let (lock, wake) = &PERMITS[i.min(1)];
        let mut n = lock.lock().unwrap_or_else(PoisonError::into_inner);
        while *n >= IN_FLIGHT {
            n = wake.wait(n).unwrap_or_else(PoisonError::into_inner);
        }
        *n += 1;
        Permit(i.min(1))
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        let (lock, wake) = &PERMITS[self.0];
        let mut n = lock.lock().unwrap_or_else(PoisonError::into_inner);
        *n = n.saturating_sub(1);
        drop(n);
        wake.notify_one();
    }
}

/// [`ahd`] on `card`.
pub fn ahd_on(card: Card, job: &Job<'_>) -> Result<Rgb32f, String> {
    let (w, h) = (job.width, job.height);
    if w < MIN_SIDE || h < MIN_SIDE || w.checked_mul(h) != Some(job.mosaic.len()) || w > u32::MAX as usize / 8 {
        return Err("the picture is not one the kernels do".into());
    }
    let _work = crate::exit::enter().ok_or(CLOSING)?;
    let d = dev_on(card)?;
    let _permit = Permit::take(card);
    if card == Card::Editing {
        // the card that draws the window gives way while the interface is busy (as the other batch work does)
        while crate::interface_busy() && !crate::shutting_down() {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(d, job))) {
        Ok(r) => r,
        Err(_) => {
            mark_broken(card, "a demosaic panicked");
            Err("the GPU runner gave up".into())
        }
    }
}

fn buffer(d: &Dev, label: &str, bytes: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    d.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: bytes.max(16), usage, mapped_at_creation: false })
}

fn run(d: &Dev, job: &Job<'_>) -> Result<Rgb32f, String> {
    let (w, h) = (job.width, job.height);
    let sw = w + 6;
    let band = BAND.min(h);
    let (mos_bytes, rowf_bytes) = ((w * h * 4) as u64, (sw * (band + 16) * 4) as u64);
    let (flags_bytes, gr_bytes) = ((sw * (band + 4) * 4) as u64, (sw * (band + 6) * 8) as u64);
    let (cand_bytes, hom_bytes) = ((sw * (band + 4) * 48) as u64, (sw * (band + 2) * 4) as u64);
    let out_bytes = (w * band * 12) as u64;
    let biggest = mos_bytes.max(rowf_bytes).max(flags_bytes).max(gr_bytes).max(cand_bytes).max(hom_bytes).max(out_bytes);
    if biggest > d.limits.max_storage_buffer_binding_size.into() || biggest > d.limits.max_buffer_size {
        return Err(format!("{} cannot hold a {w} x {h} picture's buffers ({} MB)", d.info.name, biggest >> 20));
    }
    let scopes = [
        d.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory),
        d.device.push_error_scope(wgpu::ErrorFilter::Validation),
        d.device.push_error_scope(wgpu::ErrorFilter::Internal),
    ];
    let result = (|| -> Result<Rgb32f, String> {
        let store = wgpu::BufferUsages::STORAGE;
        let mos = buffer(d, "demosaic mosaic", mos_bytes, store | wgpu::BufferUsages::COPY_DST);
        let rowf = buffer(d, "demosaic row flags", rowf_bytes, store);
        let flags = buffer(d, "demosaic flags", flags_bytes, store);
        let gr = buffer(d, "demosaic greens", gr_bytes, store);
        let cand = buffer(d, "demosaic candidates", cand_bytes, store);
        let hom = buffer(d, "demosaic homogeneity", hom_bytes, store);
        let outp = buffer(d, "demosaic out", out_bytes, store | wgpu::BufferUsages::COPY_SRC);
        let staging = buffer(d, "demosaic readback", out_bytes, wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);
        let uniform = d.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("demosaic params"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let entries: Vec<wgpu::BindGroupEntry> = [&uniform, &mos, &rowf, &flags, &gr, &cand, &hom, &outp]
            .iter()
            .enumerate()
            .map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() })
            .collect();
        let bind = d.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &d.layout, entries: &entries });
        d.queue.write_buffer(&mos, 0, bytemuck::cast_slice(job.mosaic));
        let mut img = Rgb32f::try_new(w, h).map_err(|_| "not enough memory for the picture".to_string())?;
        let cfa = job.cfa.map(u32::from);
        let mut y0 = 0usize;
        while y0 < h {
            let rows = band.min(h - y0);
            let u = Uniforms {
                w: w as u32,
                h: h as u32,
                y0: y0 as u32,
                rows: rows as u32,
                cfa,
                blend: u32::from(job.blend),
                clip_aware: u32::from(job.clip_aware),
                pad0: 0,
                pad1: 0,
            };
            d.queue.write_buffer(&uniform, 0, bytemuck::bytes_of(&u));
            let mut enc = d.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
            {
                let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("demosaic band"), timestamp_writes: None });
                let across = (sw as u32).div_ceil(16);
                let stages: [(&wgpu::ComputePipeline, usize); 6] = [
                    (&d.pipes.row_flags, rows + 16),
                    (&d.pipes.col_flags, rows + 4),
                    (&d.pipes.greens, rows + 6),
                    (&d.pipes.cands, rows + 4),
                    (&d.pipes.homog, rows + 2),
                    (&d.pipes.pick, rows),
                ];
                for (pipe, high) in stages {
                    pass.set_pipeline(pipe);
                    pass.set_bind_group(0, &bind, &[]);
                    pass.dispatch_workgroups(across, (high as u32).div_ceil(16), 1);
                }
            }
            let bytes = (rows * w * 12) as u64;
            enc.copy_buffer_to_buffer(&outp, 0, &staging, 0, bytes);
            d.queue.submit([enc.finish()]);
            let slice = staging.slice(..bytes);
            let (tx, rx) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |r| {
                let _ = tx.send(r);
            });
            d.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(TIMEOUT) }).map_err(|e| {
                mark_broken(d.card, &format!("the GPU did not finish a band: {e}"));
                format!("the GPU did not finish: {e}")
            })?;
            match rx.recv_timeout(Duration::from_secs(10)) {
                Ok(Ok(())) => {}
                Ok(Err(e)) => return Err(format!("reading the result back failed: {e}")),
                Err(e) => return Err(format!("reading the result back failed: {e}")),
            }
            {
                let data = slice.get_mapped_range().map_err(|e| format!("reading the result back failed: {e:?}"))?;
                let dst = img.data.get_mut(y0 * w..(y0 + rows) * w).ok_or("the picture is smaller than its bands")?;
                bytemuck::cast_slice_mut::<[f32; 3], u8>(dst).copy_from_slice(&data);
            }
            staging.unmap();
            y0 += rows;
        }
        Ok(img)
    })();
    let [oom, validation, internal] = scopes;
    let errors = [pollster::block_on(internal.pop()), pollster::block_on(validation.pop()), pollster::block_on(oom.pop())];
    let [internal, validation, oom] = errors;
    if let Some(e) = oom {
        // not a broken device: this photo develops on the processor, and the next may fit
        return Err(format!("the GPU ran out of memory: {e}"));
    }
    if let Some(e) = internal.or(validation) {
        mark_broken(d.card, &format!("device error: {e}"));
        return Err(format!("the GPU reported an error: {e}"));
    }
    result
}

#[cfg(test)]
mod tests {
    use lcc_raw::demosaic::{Method, demosaic};
    use lcc_raw::{Cfa, Normalized};

    use super::*;

    /// A scene with edges, a clipped disc and thin dark bars (as the CPU demosaic's own tests), mosaicked through an RGGB
    /// pattern, 3 stops of light over white clipped to 1.
    fn scene(w: usize, h: usize) -> Vec<f32> {
        let cfa = [0u8, 1, 1, 2];
        (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f32, (i / w) as f32);
                let disc = (x - w as f32 * 0.5).powi(2) + (y - h as f32 * 0.5).powi(2) < (h as f32 * 0.35).powi(2);
                let bar = ((i % w) + (i / w) / 2) % 13 < 2 || ((i % w) * 3 + (i / w)) % 17 == 0;
                let t = 0.5 + 0.5 * ((x * 0.37).sin() * (y * 0.23).cos());
                let rgb = if disc && !bar { [7.2, 8.0, 5.6] } else { [0.08 + 0.3 * t, 0.12 + 0.1 * t, 0.03 + 0.05 * (1.0 - t)] };
                let c = cfa[((i / w) % 2) * 2 + (i % w) % 2] as usize;
                // (a little deterministic noise, so that ties are not the rule)
                let noise = ((i as u32).wrapping_mul(2_654_435_761) >> 20) as f32 / 4096.0 * 0.01;
                (rgb[c] + noise).min(1.0)
            })
            .collect()
    }

    /// The card against the processor on one scene: the largest and the mean difference per channel.
    fn compare(w: usize, h: usize, blend: bool) -> Option<([f32; 3], [f32; 3], f32)> {
        let data = scene(w, h);
        let job = Job { mosaic: &data, width: w, height: h, cfa: [0, 1, 1, 2], blend, clip_aware: blend };
        let gpu = match ahd(&job) {
            Ok(g) => g,
            Err(why) => {
                assert!(!why.contains("did not compile") && !why.contains("GPU reported an error"), "{why}");
                eprintln!("no card for the demosaic: {why}");
                lcc_testkit::skip!(Gpu, "no card for the demosaic");
                return None;
            }
        };
        let n = Normalized { width: w, height: h, cpp: 1, data: data.clone(), cfa: Some(Cfa::bayer("RGGB").unwrap()) };
        let cpu = demosaic(&n, if blend { Method::AhdBlend } else { Method::Ahd });
        let (mut worst, mut sum, mut differing) = ([0f32; 3], [0f64; 3], 0usize);
        for (g, c) in gpu.data.iter().zip(&cpu.data) {
            let mut any = false;
            for k in 0..3 {
                let e = (g[k] - c[k]).abs();
                worst[k] = worst[k].max(e);
                sum[k] += f64::from(e);
                any |= e > 1e-4;
            }
            differing += usize::from(any);
        }
        let px = (w * h) as f64;
        Some((worst, [sum[0] / px, sum[1] / px, sum[2] / px].map(|v| v as f32), differing as f32 / (w * h) as f32))
    }

    #[test]
    fn the_card_develops_what_the_processor_does() {
        // (the engine asks the card for the blend of process V9 on; the outright pick of V1-V8 flips a few pixels
        // between the two candidates on rounding alone, 0.3 of the white at worst on this scene)
        let Some((worst, mean, differing)) = compare(300, 220, true) else { return };
        eprintln!("worst {worst:?}, mean {mean:?}, pixels over 1e-4 apart: {:.4} %", differing * 100.0);
        assert!(worst.iter().all(|&e| e < 0.05), "worst differences {worst:?}");
        assert!(mean.iter().all(|&e| e < 2e-4), "mean differences {mean:?}");
    }

    /// The card against the processor on real raws: the folder `LCC_DEMOSAIC_RAWS` names (the first `LCC_DEMOSAIC_N`,
    /// 20 unless set). Prints each channel's largest and mean difference (camera RGB, white = 1), and the time each took.
    #[test]
    #[ignore = "needs real raw files: set LCC_DEMOSAIC_RAWS"]
    fn real_raws_match_the_processor() {
        let Ok(dir) = std::env::var("LCC_DEMOSAIC_RAWS") else { return };
        let count = std::env::var("LCC_DEMOSAIC_N").ok().and_then(|v| v.parse().ok()).unwrap_or(20usize);
        let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_file()).collect();
        files.sort();
        if std::env::var_os("LCC_DEMOSAIC_SCAN").is_some() {
            // how much of each file is clipped, to pick bright skies and white cloth for the highlight sheets
            for file in &files {
                let n = lcc_raw::decode(&std::fs::read(file).unwrap()).unwrap().normalized().unwrap();
                let clipped = n.data.iter().filter(|&&v| v >= 0.99).count() as f64 / n.data.len() as f64;
                eprintln!("scan {:.4} {}", clipped * 100.0, file.display());
            }
        }
        let step = (files.len() / count.max(1)).max(1);
        let (mut all_worst, mut all_sum, mut all_px) = ([0f32; 3], [0f64; 3], 0f64);
        for (i, file) in files.iter().step_by(step).take(count).enumerate() {
            let raw = lcc_raw::decode(&std::fs::read(file).unwrap()).unwrap();
            let n = raw.normalized().unwrap();
            let cfa = n.cfa.clone().unwrap();
            assert!(cfa.is_bayer());
            let pattern = [cfa.color_at(0, 0), cfa.color_at(1, 0), cfa.color_at(0, 1), cfa.color_at(1, 1)];
            if std::env::var_os("LCC_DEMOSAIC_CARDS").is_some() {
                // each card against itself and against the other, bit for bit
                let job = Job { mosaic: &n.data, width: n.width, height: n.height, cfa: pattern, blend: true, clip_aware: true };
                let apart = |a: &[[f32; 3]], b: &[[f32; 3]]| {
                    let (mut values, mut worst) = (0usize, 0f32);
                    for (x, y) in a.iter().flatten().zip(b.iter().flatten()) {
                        values += usize::from(x.to_bits() != y.to_bits());
                        worst = worst.max((x - y).abs());
                    }
                    (values, worst)
                };
                let first = ahd_on(Card::Editing, &job).unwrap();
                let second = ahd_on(Card::Second, &job).unwrap();
                let first_again = ahd_on(Card::Editing, &job).unwrap();
                let second_again = ahd_on(Card::Second, &job).unwrap();
                eprintln!(
                    "cards {i}: card to card {:?}, first card twice {:?}, second card twice {:?} (values that differ, largest difference)",
                    apart(&first.data, &second.data),
                    apart(&first.data, &first_again.data),
                    apart(&second.data, &second_again.data),
                );
                continue;
            }
            for blend in [true, false] {
                let job = Job { mosaic: &n.data, width: n.width, height: n.height, cfa: pattern, blend, clip_aware: blend };
                let t = std::time::Instant::now();
                let gpu = ahd(&job).unwrap();
                let gpu_ms = t.elapsed().as_secs_f64() * 1e3;
                let t = std::time::Instant::now();
                let cpu = demosaic(&n, if blend { Method::AhdBlend } else { Method::Ahd });
                let cpu_ms = t.elapsed().as_secs_f64() * 1e3;
                let (mut worst, mut sum, mut over, mut over12) = ([0f32; 3], [0f64; 3], 0usize, 0usize);
                for (g, c) in gpu.data.iter().zip(&cpu.data) {
                    let mut most = 0f32;
                    for k in 0..3 {
                        let e = (g[k] - c[k]).abs();
                        worst[k] = worst[k].max(e);
                        sum[k] += f64::from(e);
                        most = most.max(e);
                    }
                    over += usize::from(most > 1e-4);
                    over12 += usize::from(most > 1.0 / 4096.0);
                }
                if blend && let Ok(out) = std::env::var("LCC_DEMOSAIC_SPOTS") {
                    // 64 px of each around the pixel where the two are furthest apart, for a comparison sheet
                    const S: usize = 64;
                    let apart = |g: &[f32; 3], c: &[f32; 3]| (0..3).map(|k| (g[k] - c[k]).abs()).fold(0f32, f32::max);
                    let (at, most) = gpu.data.iter().zip(&cpu.data).enumerate().map(|(j, (g, c))| (j, apart(g, c))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                    let (x0, y0) = ((at % n.width).saturating_sub(S / 2).min(n.width - S), (at / n.width).saturating_sub(S / 2).min(n.height - S));
                    let mut bytes = Vec::new();
                    for img in [&cpu.data, &gpu.data] {
                        for y in y0..y0 + S {
                            bytes.extend(img[y * n.width + x0..y * n.width + x0 + S].iter().flatten().flat_map(|v| v.to_le_bytes()));
                        }
                    }
                    let out = std::path::Path::new(&out);
                    std::fs::write(out.join(format!("spot-{i}.bin")), bytes).unwrap();
                    let wb = raw.wb_multipliers.unwrap_or([1.0; 3]);
                    std::fs::write(out.join(format!("spot-{i}.txt")), format!("{most} {x0} {y0} {} {} {}\n", wb[0], wb[1], wb[2])).unwrap();
                }
                let px = gpu.data.len() as f64;
                for k in 0..3 {
                    all_worst[k] = all_worst[k].max(worst[k]);
                    all_sum[k] += sum[k];
                }
                all_px += px;
                let clipped = n.data.iter().filter(|&&v| v >= 0.99).count() as f64 / n.data.len() as f64;
                eprintln!(
                    "photo {i} blend {blend}: clipped {:.2} %, worst {worst:?}, mean {:?}, over 1e-4: {:.5} %, over 1/4096: {:.5} %, card {gpu_ms:.0} ms, processor {cpu_ms:.0} ms",
                    clipped * 100.0,
                    sum.map(|v| (v / px) as f32),
                    over as f64 * 100.0 / px,
                    over12 as f64 * 100.0 / px,
                );
            }
        }
        eprintln!("all: worst {all_worst:?}, mean {:?}", all_sum.map(|v| (v / all_px) as f32));
    }
}
