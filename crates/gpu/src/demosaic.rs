//! GPU AHD Bayer demosaic (`wgsl/demosaic.wgsl`, #1377 step 3): pass-for-pass port of `lcc_raw::demosaic`'s AHD and
//! of process V9's blend of its two candidates, over mirror-padded strips to bound device buffer sizes. Each demosaic
//! takes whichever graphics card has fewer running. Any failure returns `None` for CPU fallback.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use lcc_raster::Rgb32f;

use crate::ctx::{self, FailKind, Gpu};

/// Strip padding rows: even (keeps the Bayer phase), and wide enough for the blend's reach around clipped samples.
const MARGIN: usize = 8;
/// Max output rows per strip (~100 MB device buffers at 8256 cols).
const MAX_ROWS: usize = 512;
const MIN_ROWS: usize = 16;
/// Demosaics running on one card at once: their buffers come on top of the renders' device memory.
const PER_CARD: usize = 2;
/// How long to wait for a card before leaving the photo to the CPU.
const PATIENCE: Duration = Duration::from_secs(30);

/// Demosaics running on the editing card and on the second card.
static RUNNING: Mutex<[usize; 2]> = Mutex::new([0; 2]);
static FREED: Condvar = Condvar::new();

/// A place on a card, given back on drop.
struct Seat(usize);

impl Drop for Seat {
    fn drop(&mut self) {
        let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(n) = running.get_mut(self.0) {
            *n = n.saturating_sub(1);
        }
        drop(running);
        FREED.notify_all();
    }
}

/// The card for one demosaic: the less busy of the two, the second one on a tie (the editing card draws the window).
fn take_seat() -> Option<(Arc<Gpu>, Seat)> {
    let cards = [(1, crate::helper::current()), (0, crate::device())];
    let started = Instant::now();
    let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
    loop {
        let (i, gpu) = cards.iter().filter_map(|(i, g)| g.as_ref().map(|g| (*i, g))).min_by_key(|(i, _)| running.get(*i).copied())?;
        let n = running.get_mut(i)?;
        if *n < PER_CARD {
            *n += 1;
            return Some((gpu.clone(), Seat(i)));
        }
        if crate::shutting_down() || started.elapsed() > PATIENCE {
            return None;
        }
        running = FREED.wait_timeout(running, Duration::from_millis(50)).unwrap_or_else(PoisonError::into_inner).0;
    }
}

/// Mirror-reflect `i` into `0..n` (preserves Bayer parity).
fn reflect(i: isize, n: usize) -> usize {
    if i >= 0 && (i as usize) < n {
        return i as usize;
    }
    let n = n as isize;
    if n <= 1 {
        return 0;
    }
    let period = 2 * (n - 1);
    let mut i = i.rem_euclid(period);
    if i >= n {
        i = period - i;
    }
    i as usize
}

/// GPU AHD demosaic of `w × h` Bayer `data` (`pattern[(y & 1) * 2 + (x & 1)]` in `0..=2` = R/G/B); `blend` is
/// `Method::AhdBlend`. Returns `None` if unavailable, disabled, < 4×4, non-Bayer, or on device failure.
pub fn ahd(w: usize, h: usize, data: &[f32], pattern: [u8; 4], blend: bool) -> Option<Rgb32f> {
    ahd_in_strips(w, h, data, pattern, blend, MAX_ROWS)
}

fn ahd_in_strips(w: usize, h: usize, data: &[f32], pattern: [u8; 4], blend: bool, max_rows: usize) -> Option<Rgb32f> {
    if w < 4 || h < 4 || data.len() != w.checked_mul(h)? || pattern.iter().any(|&c| c > 2) {
        return None;
    }
    if !crate::allowed() || crate::gate::cpu_only() {
        return None;
    }
    let (gpu, _seat) = take_seat()?;
    let _work = crate::exit::enter()?;
    let _ = ctx::take_failure();
    let result = {
        let _scope = ctx::RenderScope::new(&gpu);
        let errors = ctx::ErrorScopes::push(&gpu);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&gpu, w, h, data, pattern, blend, max_rows)));
        let scoped = errors.pop();
        match r {
            Ok(img) => scoped.or_else(ctx::take_failure).map_or(img, Err),
            Err(_) => Err(ctx::Failure { kind: FailKind::Fatal, reason: "the demosaic panicked".into() }),
        }
    };
    match result {
        Ok(img) => Some(img),
        Err(f) => {
            log::warn!("gpu: demosaic on the CPU: {}", f.reason);
            if matches!(f.kind, FailKind::Fatal) {
                crate::mark_broken(gpu.generation, &f.reason);
            }
            None
        }
    }
}

fn strip_rows(gpu: &Gpu, bw: usize, h: usize, max_rows: usize) -> Option<usize> {
    let limit = gpu.limit() as usize / 4;
    // Lab buffer is largest: 6 floats per padded pixel.
    let rows = (limit / 6 / bw.max(1)).saturating_sub(2 * MARGIN).min(max_rows.max(1)).min(h);
    (rows >= MIN_ROWS.min(h).min(max_rows.max(1))).then_some(rows)
}

fn run(gpu: &Arc<Gpu>, w: usize, h: usize, data: &[f32], pattern: [u8; 4], blend: bool, max_rows: usize) -> Result<Rgb32f, ctx::Failure> {
    let failure = |reason: String| ctx::Failure { kind: FailKind::Limit, reason };
    let bw = w + 2 * MARGIN;
    let rows = strip_rows(gpu, bw, h, max_rows).ok_or_else(|| failure(format!("a {w}-pixel-wide mosaic does not fit the device's buffers")))?;
    let mut out = Rgb32f::try_new(w, h).map_err(|_| ctx::Failure { kind: FailKind::OutOfMemory, reason: "no memory for the picture".into() })?;
    let mut y0 = 0;
    let mut padded = Vec::new();
    while y0 < h {
        let th = rows.min(h - y0);
        let bh = th + 2 * MARGIN;
        padded.clear();
        padded.reserve(bw * bh);
        for by in 0..bh {
            let ry = reflect(y0 as isize + by as isize - MARGIN as isize, h);
            let row = data.get(ry * w..ry * w + w).ok_or_else(|| failure("the mosaic is shorter than its size".into()))?;
            padded.extend((0..MARGIN).map(|k| row.get(reflect(k as isize - MARGIN as isize, w)).copied().unwrap_or(0.0)));
            padded.extend_from_slice(row);
            padded.extend((0..MARGIN).map(|k| row.get(reflect((w + k) as isize, w)).copied().unwrap_or(0.0)));
        }
        // Padded strip (bx, by) maps to (bx - MARGIN, y0 + by - MARGIN); MARGIN is even so x parity is preserved.
        let mut pat = 0u32;
        for py in 0..2 {
            for px in 0..2 {
                let c = pattern.get(((py + y0) & 1) * 2 + px).copied().unwrap_or(1);
                pat |= u32::from(c & 3) << ((py * 2 + px) * 2);
            }
        }
        let n = bw * bh;
        let mos = gpu.upload(&padded);
        let (gr, lab, homo, rgb) = (gpu.buffer(2 * n), gpu.buffer(6 * n), gpu.buffer(n), gpu.buffer(3 * w * th));
        let clipped = gpu.buffer(2 * n);
        let p = [bw as u32, bh as u32, pat, u32::from(blend)];
        let mut enc = gpu.encoder();
        let bufs = [Some(&mos), Some(&gr), Some(&lab), Some(&homo), Some(&rgb), Some(&clipped)];
        let first: &[&str] = if blend { &["ahd_clip_rows", "ahd_clip_cols"] } else { &[] };
        for kernel in first.iter().copied().chain(["ahd_green", "ahd_to_lab", "ahd_homogeneity", "ahd_choose"]) {
            gpu.run(&mut enc, kernel, &p, &bufs, ctx::groups1(n));
        }
        let back: Vec<f32> = gpu.finish_and_read(enc, &rgb, 3 * w * th);
        if let Some(f) = ctx::take_failure() {
            return Err(f);
        }
        let dst = out.data.get_mut(y0 * w..(y0 + th) * w).ok_or_else(|| failure("a strip outside the picture".into()))?;
        for (d, s) in dst.iter_mut().zip(back.as_chunks::<3>().0) {
            *d = *s;
        }
        y0 += th;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{ahd_in_strips, reflect};
    use lcc_raster::Rgb32f;
    use lcc_raw::{Cfa, Method};

    #[test]
    fn reflection_keeps_the_bayer_parity() {
        for n in [4usize, 5, 9] {
            for i in -8isize..(n as isize + 8) {
                let r = reflect(i, n);
                assert!(r < n);
                assert_eq!(r % 2, i.rem_euclid(2) as usize, "{i} in {n}");
            }
        }
    }

    /// A photo-like scene: luminance edges (a disc past the clip, fine stripes, a diagonal, texture) over a slow
    /// colour change.
    fn scene(w: usize, h: usize) -> Rgb32f {
        Rgb32f::from_fn(w, h, |x, y| {
            let (fx, fy) = (x as f32, y as f32);
            let d = ((fx - w as f32 * 0.35).powi(2) + (fy - h as f32 * 0.4).powi(2)).sqrt();
            let lum = if d < w as f32 * 0.18 {
                1.15
            } else if x > w * 2 / 3 && (y / 3) % 2 == 0 {
                0.15
            } else if fx + fy * 0.5 > w as f32 * 1.1 {
                0.7
            } else {
                0.35 + 0.1 * ((fx * 0.7).sin() * (fy * 0.9).cos())
            };
            [lum * (0.9 + 0.1 * fx / w as f32), lum * 0.8, lum * (0.55 + 0.3 * fy / h as f32)].map(|v| v.min(1.0))
        })
    }

    /// The GPU's AHD and blend against the CPU's, the reference, for every Bayer phase, odd sizes, clipped samples and
    /// strips that split the picture (their seams must not show): the same picture but for the device's rounding. A
    /// pixel may take the other direction's candidate where rounding tips a homogeneity count, so the bound is on how
    /// many differ by more than rounding, and on the mean.
    #[test]
    fn the_gpu_demosaic_matches_the_cpu() {
        if crate::device().is_none() {
            lcc_testkit::skip!(Gpu, "no GPU device");
            return;
        }
        for (method, blend) in [(Method::Ahd, false), (Method::AhdBlend, true)] {
            for (pattern, w, h, rows) in [("RGGB", 160, 120, 512), ("BGGR", 157, 97, 16), ("GRBG", 64, 81, 20), ("GBRG", 33, 50, 17)] {
                let cfa = Cfa::bayer(pattern).unwrap();
                let n = lcc_raw::demosaic::mosaic_from_rgb(&scene(w, h), &cfa);
                let cpu = lcc_raw::demosaic(&n, method);
                let colours = [cfa.color_at(0, 0), cfa.color_at(1, 0), cfa.color_at(0, 1), cfa.color_at(1, 1)];
                let Some(gpu) = ahd_in_strips(w, h, &n.data, colours, blend, rows) else { panic!("{pattern}: the GPU demosaic failed") };
                assert_eq!((gpu.width, gpu.height), (w, h));
                let (mut off, mut sum) = (0usize, 0f64);
                for (a, b) in gpu.data.iter().zip(&cpu.data) {
                    let d = (0..3).map(|c| (a[c] - b[c]).abs()).fold(0f32, f32::max);
                    assert!(d.is_finite() && d < 0.2, "{method:?} {pattern}: {a:?} vs {b:?}");
                    off += usize::from(d > 1e-4);
                    sum += f64::from(d);
                }
                let px = (w * h) as f64;
                assert!((off as f64) < px * 0.005, "{method:?} {pattern} {w}x{h}: {off} of {px} pixels differ");
                assert!(sum / px < 1e-4, "{method:?} {pattern}: mean difference {}", sum / px);
            }
        }
    }

    /// What it does not do is `None`, not a panic or a wrong picture: too small, a short buffer, a colour that is not
    /// red, green or blue.
    #[test]
    fn mosaics_it_does_not_do_are_left_to_the_cpu() {
        let data = vec![0.5f32; 64];
        assert!(ahd_in_strips(3, 3, &data, [0, 1, 1, 2], false, 512).is_none());
        assert!(ahd_in_strips(8, 9, &data, [0, 1, 1, 2], false, 512).is_none());
        assert!(ahd_in_strips(8, 8, &data, [0, 1, 1, 3], false, 512).is_none());
    }
}
