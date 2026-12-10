//! Remove / Heal / Clone spots, rendered at output resolution in scene-linear light.
//!
//! - **Clone** copies the source patch with a feathered edge.
//! - **Heal** copies the source's *detail* and keeps the target's *tone*: result = src + blur(target − src)
//!   (frequency separation — a fast, stable approximation of gradient-domain healing).
//! - **Remove** picks its own way: a spot with a source (a click: the app chooses the best match
//!   nearby, scored by how well the source's surrounding annulus matches the target's, and chooses
//!   again when the spot moves) heals from it; a spot without one (a brushed stroke, which no single
//!   source fits) is rebuilt from its surroundings like Fill ([`synthesises`]).
//! - **Fill** (Content-Aware) rebuilds the spot from its surroundings instead of one source: a local
//!   network (MI-GAN, or LaMa when chosen in Settings; [`lcc_inpaint::ai`]) sees a window of the photo
//!   around the spot at its own 512 × 512 size and makes the spot's pixels, which are laid back at the
//!   photo's full resolution. The source offset is ignored.

use lcc_develop::{Process, Spot, SpotMode};
use lcc_geom::Point;
use lcc_raster::Rgb32f;

use crate::geometry::Frame;

#[inline]
fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    // Zero feather is a hard edge, including when the pixel lies exactly on the radius.
    // Dividing 0 by 0 here would give that pixel a NaN alpha, even at zero opacity.
    if e0 >= e1 {
        return if x < e1 { 0.0 } else { 1.0 };
    }
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Most a spot's size counts for, in long edges: a size read from a sidecar isn't held to the slider's range, and one
/// far past the picture (or infinite) made the radius, the blur it heals with and the patch it reads from unbounded
/// (issue #1519). Two long edges cover the whole frame from anywhere in it.
const MAX_SPOT_SIZE: f64 = 2.0;

/// A spot's radius in output pixels, `ppl` output pixels to the long edge: at least a pixel (a size that is not a
/// number too), at most [`MAX_SPOT_SIZE`] long edges.
fn radius_px(size: f64, ppl: f64) -> f64 {
    let size = if size.is_nan() { 0.0 } else { size.min(MAX_SPOT_SIZE) };
    (size * ppl).max(1.0)
}

/// Directions (cos, sin) of the 24 spokes [`ring_stats`] samples along.
pub fn ring_dirs() -> [(f32, f32); 24] {
    std::array::from_fn(|i| {
        let a = i as f32 / 24.0 * std::f32::consts::TAU;
        (a.cos(), a.sin())
    })
}

/// The radii (inner, middle, outer) of the rings a source is scored on for a spot of radius `r`:
/// the surroundings (compared between target and source) and the inside of the source.
pub fn score_radii(r: f32) -> [[f32; 3]; 2] {
    let ring = |r0: f32, r1: f32| [r0, (r0 + r1) / 2.0, r1];
    [ring(r * 1.05, r * 1.6), ring(r * 0.2, r * 0.9)]
}

/// Samples of `img` along the spokes at three radii (spoke by spoke); `None` when one falls
/// outside the image.
fn ring_stats(img: &Rgb32f, c: (f32, f32), radii: [f32; 3]) -> Option<Vec<[f32; 3]>> {
    let mut out = Vec::new();
    for (cos, sin) in ring_dirs() {
        for rr in radii {
            let (x, y) = (c.0 + cos * rr, c.1 + sin * rr);
            if x < 0.0 || y < 0.0 || x >= img.width as f32 || y >= img.height as f32 {
                return None;
            }
            out.push(img.sample_bilinear(x, y));
        }
    }
    Some(out)
}

fn score(img: &Rgb32f, target: (f32, f32), source: (f32, f32), r: f32) -> f32 {
    let [around, within] = score_radii(r);
    let (Some(a), Some(b)) = (ring_stats(img, target, around), ring_stats(img, source, around)) else { return f32::MAX };
    // also compare the inside of the source against the target's surroundings (texture continuity)
    let inside = ring_stats(img, source, within);
    let mut s = 0.0;
    for (p, q) in a.iter().zip(&b) {
        for c in 0..3 {
            let (u, v) = (p[c].max(0.0).sqrt(), q[c].max(0.0).sqrt());
            s += (u - v) * (u - v);
        }
    }
    if let Some(ins) = inside {
        let mean_a: f32 = a.iter().map(|p| p[1].max(0.0).sqrt()).sum::<f32>() / a.len() as f32;
        let var: f32 = ins.iter().map(|p| (p[1].max(0.0).sqrt() - mean_a).powi(2)).sum::<f32>() / ins.len() as f32;
        s += var * a.len() as f32 * 0.5;
    }
    s
}

/// Candidate source offsets (output pixels) for a spot of radius `r` at `target`, best first
/// (candidates reaching outside the image are left out).
pub fn ranked_sources(img: &Rgb32f, target: (f32, f32), r: f32) -> Vec<(f32, f32)> {
    let cands = candidates(r);
    let scores: Vec<f32> = cands.iter().map(|d| score(img, target, (target.0 + d.0, target.1 + d.1), r)).collect();
    rank(&cands, &scores)
}

/// The source offsets [`ranked_sources`] tries for a spot of radius `r`, in order: 16 directions
/// on each of three rings.
pub fn candidates(r: f32) -> Vec<(f32, f32)> {
    let mut c = Vec::with_capacity(48);
    for ring in [2.4f32, 3.2, 4.2] {
        for i in 0..16 {
            let a = i as f32 / 16.0 * std::f32::consts::TAU;
            c.push((a.cos() * r * ring, a.sin() * r * ring));
        }
    }
    c
}

/// `candidates` ordered by `scores` (best first, ties in candidate order), leaving out those
/// that scored `f32::MAX` (they reach outside the image).
pub fn rank(candidates: &[(f32, f32)], scores: &[f32]) -> Vec<(f32, f32)> {
    let mut c: Vec<(f32, (f32, f32))> = scores.iter().zip(candidates).filter(|(s, _)| **s < f32::MAX).map(|(s, d)| (*s, *d)).collect();
    c.sort_by(|a, b| a.0.total_cmp(&b.0));
    c.into_iter().map(|(_, d)| d).collect()
}

/// The offset used when no candidate fits in the image.
pub fn fallback_source(r: f32) -> (f32, f32) {
    (r * 2.5, 0.0)
}

/// Pick a source offset (in output pixels) for a remove/heal spot.
pub fn auto_source(img: &Rgb32f, target: (f32, f32), r: f32) -> (f32, f32) {
    ranked_sources(img, target, r).first().copied().unwrap_or_else(|| fallback_source(r))
}

/// A source offset (normalized, as [`Spot::source_offset`]) for `spot` on `src` developed with
/// `s`: the best match, or with `avoid` (the current offset) the best one at least a spot radius
/// away from it ("refresh source"). `None` when no candidate fits in the image.
pub fn pick_source(src: &Rgb32f, info: &crate::SourceInfo, s: &lcc_develop::DevelopSettings, spot: &Spot, avoid: Option<Point>) -> Option<Point> {
    let frame = crate::frame_for(src, info, s, true);
    let (w, h) = frame.fit(512, 512);
    if w == 0 || h == 0 {
        return None;
    }
    let img = frame.sample(src, w, h);
    let (to_out, to_norm) = (frame.norm_to_out(w, h), frame.out_to_norm(w, h));
    let t = to_out.apply(*spot.points.first()?);
    let r = radius_px(spot.size, frame.px_per_long(w)) as f32;
    let avoid = avoid.map(|o| {
        let (a, b) = (to_out.apply(Point::new(0.0, 0.0)), to_out.apply(o));
        ((b.x - a.x) as f32, (b.y - a.y) as f32)
    });
    let far = |d: &(f32, f32)| avoid.is_none_or(|a| ((d.0 - a.0).powi(2) + (d.1 - a.1).powi(2)).sqrt() > r);
    let d = ranked_sources(&img, (t.x as f32, t.y as f32), r).into_iter().find(far)?;
    let (n0, n1) = (to_norm.apply(t), to_norm.apply(Point::new(t.x + d.0 as f64, t.y + d.1 as f64)));
    Some(Point::new(n1.x - n0.x, n1.y - n0.y))
}

/// The most a window grows to take in the spots that touch it.
const MAX_SPOT_SPAN: usize = if cfg!(target_arch = "wasm32") { 4096 } else { 8192 };
/// Strokes with more dabs than this are not examined dab by dab (the render would be too slow anyway).
const MAX_DABS_CONSIDERED: usize = 200_000;

/// `win` (a window of the `full_w × full_h` output of `frame`) grown to hold, for every spot (or
/// Auto Mask stroke) that reaches into it, the whole spot and the patch it reads from: [`apply`] works on the pixels it
/// is given, so a spot cut by the window's edge, or whose source lies outside it, would come out
/// different from the same spot in the whole render. Spots with an automatic source (`None`)
/// search up to 4.2 radii around themselves. Growth that would pass [`MAX_SPOT_SPAN`] pixels is not
/// done (the window comes back as asked; see [`window_for_reads_checked`] to know).
pub fn window_for_reads(
    s: &lcc_develop::DevelopSettings,
    frame: &Frame,
    full_w: usize,
    full_h: usize,
    ppl: f64,
    win: crate::PixelWindow,
) -> crate::PixelWindow {
    window_for_reads_checked(s, frame, full_w, full_h, ppl, win).unwrap_or(win)
}

/// The part of a `w × h` output a network sees to fill the spot laid out as `l`, `[x0, y0, x1, y1]` with a few pixels
/// to spare. A zoomed view is drawn in pieces: each that holds this shows the network the same surroundings, so they
/// fill the spot alike (and one run of it serves them all).
fn network_view(l: &SpotLayout, w: usize, h: usize) -> Option<[f64; 4]> {
    // the stroke's pixels, and the one more [`fill_box`] takes
    let reach = l.reach + 1.5;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in &l.pts {
        x0 = x0.min(p.0 - reach);
        y0 = y0.min(p.1 - reach);
        x1 = x1.max(p.0 + reach);
        y1 = y1.max(p.1 + reach);
    }
    let low = |v: f32| v.max(0.0).floor() as usize;
    let high = |v: f32, edge: usize| (v.max(0.0).ceil() as usize).min(edge);
    let (x, y, side) = model::view(w, h, (low(x0), low(y0), high(x1, w), high(y1, h)))?;
    Some([x as f64 - 4.0, y as f64 - 4.0, x.saturating_add(side) as f64 + 4.0, y.saturating_add(side) as f64 + 4.0])
}

/// [`window_for_reads`], or `None` when holding everything the window reads would take more than
/// [`MAX_SPOT_SPAN`] pixels along an axis: a caller that can show something else (the loupe's
/// whole-frame render) must, because the window alone would come out wrong.
pub fn window_for_reads_checked(
    s: &lcc_develop::DevelopSettings,
    frame: &Frame,
    full_w: usize,
    full_h: usize,
    ppl: f64,
    win: crate::PixelWindow,
) -> Option<crate::PixelWindow> {
    let spots = &s.spots;
    let autos: Vec<&lcc_develop::BrushStroke> = s
        .masks
        .iter()
        .filter(|m| m.visible)
        .flat_map(|m| &m.components)
        .filter_map(|c| match &c.shape {
            lcc_develop::MaskShape::Brush { strokes } => Some(strokes),
            _ => None,
        })
        .flatten()
        .filter(|st| st.auto_mask)
        .collect();
    if spots.is_empty() && autos.is_empty() {
        return Some(win);
    }
    let to_out = frame.norm_to_out(full_w, full_h);
    let origin = to_out.apply(Point::new(0.0, 0.0));
    // (target box, source box) of each spot, in output pixels: [x0, y0, x1, y1]
    let boxes: Vec<([f64; 4], [f64; 4])> = spots
        .iter()
        .filter_map(|spot| {
            let r = radius_px(spot.size, ppl);
            let pts: Vec<_> = spot.points.iter().map(|p| to_out.apply(*p)).collect();
            let first = pts.first()?;
            let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.x, first.y);
            for p in &pts {
                (x0, y0, x1, y1) = (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y));
            }
            // the box `apply` works in: the stroke plus a radius, plus its padding
            let e = (1.0 + f64::from(box_pad(spot))) * r;
            let t = [x0 - e, y0 - e, x1 + e, y1 + e];
            let s = match spot.source_offset {
                Some(o) => {
                    let b = to_out.apply(o);
                    let (dx, dy) = (b.x - origin.x, b.y - origin.y);
                    [t[0] + dx, t[1] + dy, t[2] + dx, t[3] + dy]
                }
                None => [t[0] - 4.2 * r, t[1] - 4.2 * r, t[2] + 4.2 * r, t[3] + 4.2 * r],
            };
            // a Content-Aware fill also reads the part of the photo its network sees (Generate draws a stored patch)
            let seen = layout(spot, frame, full_w, full_h, ppl)
                .filter(|l| l.fill && spot.mode != SpotMode::Generate)
                .and_then(|l| network_view(&l, full_w, full_h));
            let s = match seen {
                Some(v) => [s[0].min(v[0]), s[1].min(v[1]), s[2].max(v[2]), s[3].max(v[3])],
                None => s,
            };
            Some((t, s)).filter(|(t, s)| t.iter().chain(s).all(|v| v.is_finite()))
        })
        .collect();
    // Auto Mask strokes weigh each dab by its similarity to the pixel under the dab's centre and
    // refine the stroke over a couple of radii: each dab matters to pixels within 2.5 radii
    let mut dab_boxes: Vec<[f64; 4]> = Vec::new();
    for st in autos {
        // One more than the window takes, so a stroke past it is still recognised as past it
        // without the other 1.8 million dabs being built first (#1520).
        let dabs = crate::masks::brush_dabs_within(st, frame, full_w, full_h, MAX_DABS_CONSIDERED + 1);
        let r = dabs.r;
        if dabs.dabs.len() > MAX_DABS_CONSIDERED {
            continue;
        }
        for d in &dabs.dabs {
            let b = [d.x - 2.5 * r, d.y - 2.5 * r, d.x + 2.5 * r, d.y + 2.5 * r];
            if b.iter().all(|v| v.is_finite()) {
                dab_boxes.push(b);
            }
        }
    }
    let (fw, fh) = (full_w as f64, full_h as f64);
    let mut r = [win.x as f64, win.y as f64, (win.x + win.w) as f64, (win.y + win.h) as f64];
    let touches = |r: &[f64; 4], b: &[f64; 4]| b[0] < r[2] && b[2] > r[0] && b[1] < r[3] && b[3] > r[1];
    // a dab reaching the requested window needs its surroundings, once: the pixels that brings in
    // are only read, not drawn on (unlike spots, whose patches other spots may read)
    let asked = r;
    for b in dab_boxes.iter().filter(|b| touches(&asked, b)) {
        r = [r[0].min(b[0]), r[1].min(b[1]), r[2].max(b[2]), r[3].max(b[3])];
    }
    r = [r[0].max(0.0), r[1].max(0.0), r[2].min(fw), r[3].min(fh)];
    if r[2] - r[0] > MAX_SPOT_SPAN as f64 || r[3] - r[1] > MAX_SPOT_SPAN as f64 {
        return None;
    }
    for _ in 0..=boxes.len() {
        let mut grown = r;
        for (t, s) in &boxes {
            if touches(&r, t) {
                for b in [t, s] {
                    grown = [grown[0].min(b[0]), grown[1].min(b[1]), grown[2].max(b[2]), grown[3].max(b[3])];
                }
            }
        }
        let grown = [grown[0].max(0.0), grown[1].max(0.0), grown[2].min(fw), grown[3].min(fh)];
        if grown == r {
            break;
        }
        if grown[2] - grown[0] > MAX_SPOT_SPAN as f64 || grown[3] - grown[1] > MAX_SPOT_SPAN as f64 {
            return None;
        }
        r = grown;
    }
    let (x, y) = (r[0].floor() as usize, r[1].floor() as usize);
    Some(
        crate::PixelWindow { x, y, w: (r[2].ceil() as usize).saturating_sub(x).max(1), h: (r[3].ceil() as usize).saturating_sub(y).max(1) }
            .clamped(full_w, full_h),
    )
}

/// The padding around a spot's stroke box that [`apply`] works in, in spot radii. Content-aware
/// fill reads the spot's surroundings (2 radii); clone, heal and remove read their tone ring (1.5 radii).
/// [`window_for_reads_checked`] grows a render window by the same amount.
fn box_pad(spot: &Spot) -> f32 {
    match spot.mode {
        // a cable is thin: the fill reads grain from beside it, a good way off
        SpotMode::Cable => 12.0,
        _ if synthesises(spot) => 2.0,
        _ => 1.5,
    }
}

/// Whether `spot` is rebuilt from its surroundings (content-aware synthesis) rather than copied from
/// one source: Fill, Generate (until its patch is there) and a Remove spot without a source.
pub fn synthesises(spot: &Spot) -> bool {
    matches!(spot.mode, SpotMode::Fill | SpotMode::Generate | SpotMode::Cable) || (spot.mode == SpotMode::Remove && spot.source_offset.is_none())
}

/// Whether a Remove spot's stroke is brushed (its points spread further than its radius): one
/// source rarely fits such an area, so Remove rebuilds it from its surroundings instead.
pub fn brushed(spot: &Spot) -> bool {
    let Some(first) = spot.points.first() else { return false };
    let r = if spot.size.is_finite() { spot.size.max(0.0) } else { 0.0 };
    spot.points.iter().any(|p| (p.x - first.x).hypot(p.y - first.y) > r)
}

/// Whether Heal takes its tone from the stroke's edge ([`heal_patch`], process V9, this branch's newest) rather than
/// from a blur of everything around the spot (how V1-V8 edits keep rendering). The GPU renderer asks here too.
pub fn heals_from_edge(process: Process) -> bool {
    match process {
        Process::V1 | Process::V2 | Process::V3 | Process::V4 | Process::V5 | Process::V6 | Process::V7 | Process::V8 => false,
        Process::V9 => true,
    }
}

/// A pixel whose stroke alpha is under this is outside the stroke: the surroundings Heal reads.
pub const OUTSIDE_ALPHA: f32 = 0.02;
/// The least a blurred weight counts as, where the stroke leaves no surroundings in reach.
pub const WEIGHT_FLOOR: f32 = 1e-4;

/// The least a channel counts as where Heal compares the patch with the surroundings by ratio (linear light).
const HEAL_FLOOR: f32 = 1.0 / 1024.0;
/// How far (natural log of the ratio) a pixel may stand off the edge's overall trend before it counts as something
/// else than what is being healed: a lock of hair, the edge of a dress.
const HEAL_OTHER: f32 = 0.22;
/// How far an edge value may stand off the trend and be followed as it is. From there it fades back to the trend,
/// which it reaches at twice this.
const HEAL_OUTLIER: f32 = 0.12;
/// How far a value may stand off while the trend is being fitted; further off it counts for nothing.
const HEAL_FIT_LIMIT: f64 = 0.25;
/// Relaxation sweeps at each size of the membrane solve.
const HEAL_SWEEPS: usize = 16;

/// One pixel of the membrane: not part of it, to be solved, or held at the edge's value.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cell {
    Away,
    Free,
    Held,
}

/// Heal: gives the patch `src` the colour and brightness of the target's surroundings, and keeps the patch's texture.
/// `alpha`, `tgt` and `src` hold the `bw × bh` box around the stroke; `r` is the spot's radius in pixels. Both
/// renderers call this.
///
/// The ratio target / patch is read along the stroke's edge and spread across the stroke as a membrane (the smoothest
/// surface that meets those edge values), so the tone follows a gradient across the spot and meets the surroundings
/// without a seam. As a ratio, the patch's texture keeps its contrast relative to its new brightness.
///
/// Where the stroke runs into something else that carries on past it (hair beside skin, the edge of a dress), that part
/// of the target is left as it is ([`kept_structures`]) and the colour is read from the rest of the edge only. Healing
/// over it would end it in the shape of the brush, and following its colour would smear it across the patch. A mark
/// that lies inside the stroke, or something thin crossing it, is healed.
pub fn heal_patch(alpha: &[f32], tgt: &[[f32; 3]], src: &mut [[f32; 3]], bw: usize, bh: usize, r: f32) {
    let n = bw.saturating_mul(bh);
    if n == 0 || alpha.len() != n || tgt.len() != n || src.len() != n {
        return;
    }
    let r = if r.is_finite() { r.max(1.0) } else { 1.0 };
    let inside: Vec<bool> = alpha.iter().map(|a| *a >= OUTSIDE_ALPHA).collect();
    let outside: Vec<bool> = inside.iter().map(|i| !i).collect();
    let rim = ring(&inside, bw);
    let value = surround_ratio(tgt, src, &outside, bw, bh, r);
    let trend = Trend::fit(&rim, &value, bw, r);

    // how far each pixel is from "the patch, in the surroundings' tone"
    let sigma = (r * 0.05).max(1.0);
    let smooth_of = |data: &[[f32; 3]]| lcc_raster::blur::gaussian(&Rgb32f { width: bw, height: bh, data: data.to_vec() }, sigma).data;
    let off: Vec<f32> = smooth_of(tgt)
        .iter()
        .zip(smooth_of(src))
        .enumerate()
        .map(|(i, (t, s))| {
            let want = trend.at(i % bw, i / bw);
            let log = log_ratio(*t, s);
            (0..3).map(|c| (log[c] - want[c]).abs()).fold(0.0, f32::max)
        })
        .collect();
    let keep = kept_structures(&off, &inside, &rim, bw, bh, r);

    let solve: Vec<bool> = inside.iter().zip(&keep).map(|(i, k)| *i && *k <= 0.9).collect();
    let beside = dilate(&keep.iter().map(|k| *k > 0.25).collect::<Vec<_>>(), bw, bh, 2);
    // the colour comes only from surroundings of the same material
    let same: Vec<bool> = (0..n).map(|i| !inside[i] && !beside[i] && off[i] < HEAL_OTHER * 0.7).collect();
    let solve_rim = ring(&solve, bw);
    let same = if solve_rim.iter().zip(&same).filter(|(a, b)| **a && **b).count() < 8 { outside } else { same };
    let mut value = surround_ratio(tgt, src, &same, bw, bh, r);
    let mut held: Vec<bool> = solve_rim.iter().zip(&same).map(|(a, b)| *a && *b).collect();
    if held.iter().filter(|h| **h).count() < 8 {
        held = rim;
    }
    let trend = Trend::fit(&held, &value, bw, r);
    for (i, v) in value.iter_mut().enumerate() {
        let want = trend.at(i % bw, i / bw);
        let far = (0..3).map(|c| (v[c] - want[c]).abs()).fold(0.0, f32::max);
        if far > HEAL_OUTLIER {
            let left = (2.0 * HEAL_OUTLIER - far).max(0.0) / far;
            *v = std::array::from_fn(|c| want[c] + (v[c] - want[c]) * left);
        }
    }
    let cells: Vec<Cell> = (0..n)
        .map(|i| {
            if solve[i] {
                Cell::Free
            } else if held[i] {
                Cell::Held
            } else {
                Cell::Away
            }
        })
        .collect();
    let membrane = membrane_over_stroke(&cells, &value, bw);
    for (i, s) in src.iter_mut().enumerate() {
        if alpha[i] <= 0.0 {
            continue;
        }
        let m = if solve[i] {
            membrane[i]
        } else if inside[i] {
            trend.at(i % bw, i / bw)
        } else {
            value[i]
        };
        let healed: [f32; 3] = std::array::from_fn(|c| ((s[c].max(0.0) + HEAL_FLOOR) * m[c].clamp(-4.0, 4.0).exp() - HEAL_FLOOR).max(0.0));
        let k = keep[i];
        *s = if k > 0.0 { std::array::from_fn(|c| healed[c] + (finite_or(tgt[i][c], healed[c]) - healed[c]) * k) } else { healed };
    }
}

fn finite_or(v: f32, other: f32) -> f32 {
    if v.is_finite() { v } else { other }
}

/// ln(target / patch) per channel; 0 where that is not a number.
fn log_ratio(t: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|c| {
        let v = ((t[c].max(0.0) + HEAL_FLOOR) / (s[c].max(0.0) + HEAL_FLOOR)).ln();
        if v.is_finite() { v } else { 0.0 }
    })
}

/// The ratio target / patch around each pixel, taken from the pixels marked `from` alone and smoothed a little, so that
/// single grains don't set the tone.
fn surround_ratio(tgt: &[[f32; 3]], src: &[[f32; 3]], from: &[bool], bw: usize, bh: usize, r: f32) -> Vec<[f32; 3]> {
    let ratio: Vec<[f32; 3]> = tgt.iter().zip(src).zip(from).map(|((t, s), f)| if *f { log_ratio(*t, *s) } else { [0.0; 3] }).collect();
    let weight: Vec<f32> = from.iter().map(|f| if *f { 1.0 } else { 0.0 }).collect();
    let sigma = (r * 0.15).max(1.0);
    let sum = lcc_raster::blur::gaussian(&Rgb32f { width: bw, height: bh, data: ratio }, sigma);
    let weight = lcc_raster::blur::gaussian(&lcc_raster::Plane { width: bw, height: bh, data: weight }, sigma);
    sum.data.iter().zip(&weight.data).map(|(s, w)| s.map(|v| v / w.max(WEIGHT_FLOOR))).collect()
}

/// The pixels just outside `mask`: those that touch it on a side.
fn ring(mask: &[bool], bw: usize) -> Vec<bool> {
    let at = |i: Option<usize>| i.and_then(|i| mask.get(i)).copied().unwrap_or(false);
    (0..mask.len())
        .map(|i| {
            let x = i % bw;
            !mask[i] && (at((x > 0).then(|| i - 1)) || at((x + 1 < bw).then(|| i + 1)) || at(i.checked_sub(bw)) || at(Some(i + bw)))
        })
        .collect()
}

/// How many set pixels each pixel has within `k` in both directions, and how many pixels that window holds in the box.
fn window_counts(mask: &[bool], bw: usize, bh: usize, k: usize) -> Vec<(u32, u32)> {
    let stride = bw + 1;
    let mut sums = vec![0u32; stride * (bh + 1)];
    for y in 0..bh {
        let mut row = 0u32;
        for x in 0..bw {
            row += u32::from(mask.get(y * bw + x).copied().unwrap_or(false));
            let above = sums.get(y * stride + x + 1).copied().unwrap_or(0);
            if let Some(s) = sums.get_mut((y + 1) * stride + x + 1) {
                *s = above + row;
            }
        }
    }
    let sum = |x: usize, y: usize| sums.get(y * stride + x).copied().unwrap_or(0);
    (0..bw * bh)
        .map(|i| {
            let (x, y) = (i % bw, i / bw);
            let (x0, y0, x1, y1) = (x.saturating_sub(k), y.saturating_sub(k), (x + k + 1).min(bw), (y + k + 1).min(bh));
            let count = (sum(x1, y1) + sum(x0, y0)).saturating_sub(sum(x0, y1) + sum(x1, y0));
            (count, ((x1 - x0) * (y1 - y0)) as u32)
        })
        .collect()
}

/// `mask` grown by a square of reach `k`.
fn dilate(mask: &[bool], bw: usize, bh: usize, k: usize) -> Vec<bool> {
    window_counts(mask, bw, bh, k).into_iter().map(|(set, _)| set > 0).collect()
}

/// `mask` shrunk by a square of reach `k`.
fn erode(mask: &[bool], bw: usize, bh: usize, k: usize) -> Vec<bool> {
    window_counts(mask, bw, bh, k).into_iter().map(|(set, all)| set == all).collect()
}

/// The pixels of `within` that connect to a pixel of `seeds` inside it.
fn connected(seeds: &[bool], within: &[bool], bw: usize) -> Vec<bool> {
    let mut out = vec![false; within.len()];
    let mut next: Vec<usize> = (0..within.len()).filter(|&i| within[i] && seeds.get(i).copied().unwrap_or(false)).collect();
    for &i in &next {
        out[i] = true;
    }
    while let Some(i) = next.pop() {
        let x = i % bw;
        let around = [(x > 0).then(|| i - 1), (x + 1 < bw).then(|| i + 1), i.checked_sub(bw), Some(i + bw)];
        for j in around.into_iter().flatten() {
            if within.get(j).copied().unwrap_or(false)
                && let Some(o) = out.get_mut(j)
                && !*o
            {
                *o = true;
                next.push(j);
            }
        }
    }
    out
}

/// How much of each pixel of the target Heal leaves alone (0..1). `off` is how far each pixel is from the patch in the
/// surroundings' tone. Left alone: what differs from it, is thick somewhere, and runs out of the stroke there, with the
/// strands joined to it and the small gaps between them. All zero when that would be most of the stroke: the user is
/// then painting that thing out.
fn kept_structures(off: &[f32], inside: &[bool], rim: &[bool], bw: usize, bh: usize, r: f32) -> Vec<f32> {
    let other: Vec<bool> = off.iter().map(|o| *o > HEAL_OTHER).collect();
    let k = ((r * 0.15).round() as usize).max(2);
    let thick = dilate(&erode(&other, bw, bh, k), bw, bh, k);
    let seeds: Vec<bool> = dilate(rim, bw, bh, 2).iter().zip(&thick).map(|(a, b)| *a && *b).collect();
    let core = connected(&seeds, &thick, bw);
    let strands = connected(&core, &other, bw);
    let closed = erode(&dilate(&strands, bw, bh, k), bw, bh, k);
    let kept: Vec<bool> = closed.iter().zip(&strands).map(|(a, b)| *a || *b).collect();
    let covered = inside.iter().filter(|i| **i).count();
    let left = kept.iter().zip(inside).filter(|(k, i)| **k && **i).count();
    if left == 0 || left * 5 > covered * 3 {
        return vec![0.0; off.len()];
    }
    // soft where the structure itself fades out
    let near = dilate(&kept, bw, bh, k);
    let weight: Vec<f32> = (0..off.len())
        .map(|i| {
            if kept[i] {
                1.0
            } else if near[i] {
                ((off[i] - HEAL_OTHER * 0.5) / (HEAL_OTHER * 0.7)).clamp(0.0, 1.0)
            } else {
                0.0
            }
        })
        .collect();
    lcc_raster::blur::gaussian(&lcc_raster::Plane { width: bw, height: bh, data: weight }, 0.8).data.into_iter().map(|w| w.clamp(0.0, 1.0)).collect()
}

/// The overall tone of the stroke's edge: per channel a value and its slope across the spot.
struct Trend {
    /// Rows: the value, the slope along x, the slope along y; one column per channel.
    plane: [[f64; 3]; 3],
    origin: (f64, f64),
    scale: f64,
}

impl Trend {
    /// Fitted to `value` at the pixels marked `on`, with those that stand far off it (in any channel) left out.
    fn fit(on: &[bool], value: &[[f32; 3]], bw: usize, r: f32) -> Trend {
        let held: Vec<usize> = (0..on.len().min(value.len())).filter(|&i| on[i]).collect();
        let count = held.len().max(1) as f64;
        // from the middle of the edge, so the same pixels give the same plane whatever box they are in
        let origin = (held.iter().map(|&i| (i % bw) as f64).sum::<f64>() / count, held.iter().map(|&i| (i / bw) as f64).sum::<f64>() / count);
        let mut trend = Trend { plane: [[0.0; 3]; 3], origin, scale: 1.0 / f64::from(r.max(1.0)) };
        if held.is_empty() {
            return trend;
        }
        // start from the median, which a minority of outliers can't move
        for c in 0..3 {
            let mut sorted: Vec<f32> = held.iter().map(|&i| value[i][c]).collect();
            sorted.sort_by(f32::total_cmp);
            trend.plane[0][c] = f64::from(sorted[sorted.len() / 2]);
        }
        for pass in 0..8 {
            // the sums of the weighted least squares: the same matrix for every channel
            let mut m = [[0.0f64; 3]; 3];
            let mut rhs = [[0.0f64; 3]; 3];
            for &i in &held {
                let (x, y) = trend.offset(i % bw, i / bw);
                let want = trend.at(i % bw, i / bw);
                let far = f64::from((0..3).map(|c| (value[i][c] - want[c]).abs()).fold(0.0, f32::max));
                let w = if pass < 4 {
                    if far <= HEAL_FIT_LIMIT * 0.5 { 1.0 } else { (HEAL_FIT_LIMIT * 0.5 / far).powi(2) }
                } else {
                    (1.0 - (far / HEAL_FIT_LIMIT).powi(2)).max(0.0).powi(2) + 1e-6
                };
                let row = [1.0, x, y];
                for a in 0..3 {
                    for b in 0..3 {
                        m[a][b] += w * row[a] * row[b];
                    }
                    for c in 0..3 {
                        rhs[a][c] += w * row[a] * f64::from(value[i][c]);
                    }
                }
            }
            let mut next = trend.plane;
            for c in 0..3 {
                let system = std::array::from_fn(|a| [m[a][0], m[a][1], m[a][2], rhs[a][c]]);
                let Some(solved) = solve3(system) else { return trend };
                for a in 0..3 {
                    next[a][c] = solved[a];
                }
            }
            trend.plane = next;
        }
        trend
    }

    fn offset(&self, x: usize, y: usize) -> (f64, f64) {
        ((x as f64 - self.origin.0) * self.scale, (y as f64 - self.origin.1) * self.scale)
    }

    fn at(&self, x: usize, y: usize) -> [f32; 3] {
        let (x, y) = self.offset(x, y);
        std::array::from_fn(|c| (self.plane[0][c] + self.plane[1][c] * x + self.plane[2][c] * y) as f32)
    }
}

/// Solves the 3 × 3 system `m` (three rows of coefficients and the right-hand side); `None` when it has no one answer
/// (every edge pixel in a line). A slight pull of the two slopes towards flat keeps a thin edge from tilting wildly.
fn solve3(m: [[f64; 4]; 3]) -> Option<[f64; 3]> {
    let [mut a, mut b, mut c] = m;
    b[1] += 1e-3 * a[0];
    c[2] += 1e-3 * a[0];
    let det = |p: [f64; 3], q: [f64; 3], s: [f64; 3]| {
        p[0] * (q[1] * s[2] - q[2] * s[1]) - p[1] * (q[0] * s[2] - q[2] * s[0]) + p[2] * (q[0] * s[1] - q[1] * s[0])
    };
    let rows = |a: [f64; 4]| [a[0], a[1], a[2]];
    let d = det(rows(a), rows(b), rows(c));
    if !d.is_finite() || d.abs() < 1e-9 {
        return None;
    }
    let mut out = [0.0; 3];
    for (k, o) in out.iter_mut().enumerate() {
        let swap = |row: &mut [f64; 4]| {
            let mut v = [row[0], row[1], row[2]];
            if let Some(x) = v.get_mut(k) {
                *x = row[3];
            }
            v
        };
        *o = det(swap(&mut a), swap(&mut b), swap(&mut c)) / d;
    }
    out.iter().all(|v| v.is_finite()).then_some(out)
}

/// [`solve_membrane`] on the part of the box the stroke and its edge take up. The box can be a pixel larger or smaller
/// in a zoomed render than in the whole one; solved from the stroke's own corner, both get the same answer.
fn membrane_over_stroke(cells: &[Cell], value: &[[f32; 3]], bw: usize) -> Vec<[f32; 3]> {
    let mut out = value.to_vec();
    let used = || cells.iter().enumerate().filter(|(_, c)| **c != Cell::Away).map(|(i, _)| (i % bw, i / bw));
    let Some((x0, y0, x1, y1)) = used().fold(None, |b: Option<(usize, usize, usize, usize)>, (x, y)| {
        let (x0, y0, x1, y1) = b.unwrap_or((x, y, x, y));
        Some((x0.min(x), y0.min(y), x1.max(x), y1.max(y)))
    }) else {
        return out;
    };
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    let at = |i: usize| (y0 + i / w) * bw + x0 + i % w;
    let part_cells: Vec<Cell> = (0..w * h).map(|i| cells.get(at(i)).copied().unwrap_or(Cell::Away)).collect();
    let part: Vec<[f32; 3]> = (0..w * h).map(|i| value.get(at(i)).copied().unwrap_or_default()).collect();
    for (i, v) in solve_membrane(&part_cells, &part, w, h, 0).into_iter().enumerate() {
        if let Some(o) = out.get_mut(at(i)) {
            *o = v;
        }
    }
    out
}

/// The membrane over the free pixels that meets the held ones: solved at half size first (and so on down) for a start,
/// then relaxed. Away pixels take no part.
fn solve_membrane(cells: &[Cell], value: &[[f32; 3]], w: usize, h: usize, depth: usize) -> Vec<[f32; 3]> {
    let mut out = value.to_vec();
    let small = w <= 4 || h <= 4 || depth >= 16;
    if small {
        let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
        for (_, v) in cells.iter().zip(value).filter(|(c, _)| **c == Cell::Held) {
            sum = [sum[0] + v[0], sum[1] + v[1], sum[2] + v[2]];
            n += 1.0;
        }
        let mean = sum.map(|s| s / n.max(1.0));
        for (o, _) in out.iter_mut().zip(cells).filter(|(_, c)| **c == Cell::Free) {
            *o = mean;
        }
    } else {
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        let mut coarse_cells = vec![Cell::Away; cw * ch];
        let mut coarse = vec![[0.0f32; 3]; cw * ch];
        let mut held = vec![0.0f32; cw * ch];
        for (i, (cell, v)) in cells.iter().zip(value).enumerate() {
            let j = (i / w / 2) * cw + (i % w) / 2;
            let (Some(cc), Some(cv), Some(count)) = (coarse_cells.get_mut(j), coarse.get_mut(j), held.get_mut(j)) else { continue };
            match cell {
                Cell::Held => {
                    *cc = Cell::Held;
                    *cv = [cv[0] + v[0], cv[1] + v[1], cv[2] + v[2]];
                    *count += 1.0;
                }
                Cell::Free if *cc == Cell::Away => *cc = Cell::Free,
                _ => {}
            }
        }
        for (v, n) in coarse.iter_mut().zip(&held) {
            *v = v.map(|s| s / n.max(1.0));
        }
        let solved = solve_membrane(&coarse_cells, &coarse, cw, ch, depth + 1);
        for (i, (o, cell)) in out.iter_mut().zip(cells).enumerate() {
            if *cell == Cell::Free
                && let Some(v) = solved.get((i / w / 2) * cw + (i % w) / 2)
            {
                *o = *v;
            }
        }
    }
    let free: Vec<usize> = cells.iter().enumerate().filter(|(_, c)| **c == Cell::Free).map(|(i, _)| i).collect();
    let sweeps = if small { 4 * HEAL_SWEEPS } else { HEAL_SWEEPS };
    for _ in 0..sweeps {
        for &i in &free {
            let (x, y) = (i % w, i / w);
            let around = [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
            let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
            for j in around.into_iter().flatten() {
                if cells.get(j).is_some_and(|c| *c != Cell::Away)
                    && let Some(v) = out.get(j)
                {
                    sum = [sum[0] + v[0], sum[1] + v[1], sum[2] + v[2]];
                    n += 1.0;
                }
            }
            if n > 0.0
                && let Some(o) = out.get_mut(i)
            {
                // over-relaxed, to settle in fewer sweeps
                *o = std::array::from_fn(|c| o[c] + 1.5 * (sum[c] / n - o[c]));
            }
        }
    }
    out
}

/// Even Out ([`SpotMode::Flat`]): per pixel and channel, the gain that lifts the box's smooth tone under the stroke
/// to the tone its surroundings reach there (a membrane-like interpolation from outside the stroke, as Heal's tone
/// correction), so a soft shadow — sensor dust, a transmission dip — is divided out and the texture inside stays.
fn flat_gain(tgt: &[[f32; 3]], alpha: &[f32], bw: usize, bh: usize, r: f32) -> Vec<[f32; 3]> {
    let outside: Vec<f32> = alpha.iter().map(|a| if *a < 0.02 { 1.0 } else { 0.0 }).collect();
    let around = Rgb32f { width: bw, height: bh, data: tgt.iter().zip(&outside).map(|(t, m)| [t[0] * m, t[1] * m, t[2] * m]).collect() };
    let wts = lcc_raster::Plane { width: bw, height: bh, data: outside };
    let sigma = (r * 0.6).max(1.0);
    let (ba, bm) = (lcc_raster::blur::gaussian(&around, sigma), lcc_raster::blur::gaussian(&wts, sigma));
    // the spot's own smooth tone: blurred finer than the shadow, coarser than grain
    let own = lcc_raster::blur::gaussian(&Rgb32f { width: bw, height: bh, data: tgt.to_vec() }, (r * 0.15).max(1.0));
    ba.data
        .iter()
        .zip(&bm.data)
        .zip(&own.data)
        .map(|((a, m), o)| {
            let m = m.max(1e-4);
            std::array::from_fn(|c| {
                let (want, has) = (a[c] / m, o[c]);
                if has > 1e-5 && want.is_finite() { (want / has).clamp(0.5, 3.0) } else { 1.0 }
            })
        })
        .collect()
}

/// One spot as both renderers lay it out, in output pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct SpotLayout {
    /// Radius.
    pub r: f32,
    /// The stroke's points.
    pub pts: Vec<(f32, f32)>,
    /// Where the patch is read from, relative to the target; `None`: chosen automatically
    /// ([`auto_source`] around the first point, on the image as the earlier spots left it).
    pub offset: Option<(f32, f32)>,
    /// The box the spot works in: left, top, width, height (inside the image, never empty).
    pub bx: usize,
    pub by: usize,
    pub bw: usize,
    pub bh: usize,
    /// Alpha at distance d from the stroke: `(1 − smoothstep(inner, reach, d)) · opacity`.
    pub inner: f32,
    /// The stroke's outer edge: `r`, grown by [`GROW`] for the spots rebuilt from their surroundings.
    pub reach: f32,
    pub opacity: f32,
    /// Heal / Remove (tone from the surroundings) rather than Clone or Fill.
    pub heal: bool,
    /// Rebuilt from the box around it ([`synthesises`]: Fill, Generate, a Remove without a source;
    /// CPU only: the GPU renderer runs this stage on the CPU for such a photo).
    pub fill: bool,
    /// Even Out ([`SpotMode::Flat`]: CPU only, as `fill`).
    pub flat: bool,
}

/// `spot`'s layout in a `w × h` output of `frame` (`ppl` = output pixels per long-edge unit);
/// `None` when it has no points or its box misses the image.
pub fn layout(spot: &Spot, frame: &Frame, w: usize, h: usize, ppl: f64) -> Option<SpotLayout> {
    let to_out = frame.norm_to_out(w, h);
    let r = radius_px(spot.size, ppl) as f32;
    let pts: Vec<(f32, f32)> = spot
        .points
        .iter()
        .map(|p| {
            let q = to_out.apply(*p);
            (q.x as f32, q.y as f32)
        })
        .collect();
    pts.first()?;
    let fill = synthesises(spot);
    let flat = spot.mode == SpotMode::Flat;
    let offset = if fill || flat {
        Some((0.0, 0.0))
    } else {
        spot.source_offset.map(|o| {
            let a = to_out.apply(Point::new(0.0, 0.0));
            let b = to_out.apply(o);
            ((b.x - a.x) as f32, (b.y - a.y) as f32)
        })
    };
    // a rebuilt area grows by itself, to take in an object's soft edge
    let reach = if fill { r * GROW + 1.0 } else { r };
    // Bounding box of the stroke.
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in &pts {
        x0 = x0.min(p.0 - reach);
        y0 = y0.min(p.1 - reach);
        x1 = x1.max(p.0 + reach);
        y1 = y1.max(p.1 + reach);
    }
    let pad = box_pad(spot) * r;
    let (bx0, by0) = (((x0 - pad).floor().max(0.0)) as usize, ((y0 - pad).floor().max(0.0)) as usize);
    let (bx1, by1) = (((x1 + pad).ceil() as usize).min(w), ((y1 + pad).ceil() as usize).min(h));
    if bx1 <= bx0 || by1 <= by0 {
        return None;
    }
    let feather = (spot.feather / 100.0).clamp(0.0, 1.0) as f32;
    Some(SpotLayout {
        r,
        pts,
        offset,
        bx: bx0,
        by: by0,
        bw: bx1 - bx0,
        bh: by1 - by0,
        inner: reach * (1.0 - feather * 0.8),
        reach,
        opacity: (spot.opacity / 100.0).clamp(0.0, 1.0) as f32,
        heal: matches!(spot.mode, SpotMode::Remove | SpotMode::Heal),
        fill,
        flat,
    })
}

/// Content-Aware fill of the box: `src` becomes `tgt` with every pixel under the stroke (`alpha > 0`) rebuilt by a local
/// network (MI-GAN, or LaMa when chosen in Settings; [`lcc_inpaint::ai`]), which sees a window of the photo around
/// the hole at its own 512 × 512 size and gives back only the hole's pixels, so the fill is at the photo's full
/// resolution. With no network installed (the first run, before MI-GAN is fetched) it is a smooth membrane fill.
#[allow(clippy::too_many_arguments)]
fn fill_box(img: &Rgb32f, (bx0, by0): (usize, usize), src: &mut [[f32; 3]], tgt: &[[f32; 3]], alpha: &[f32], bw: usize, bh: usize) -> Filled {
    let stop = fill_cancel();
    let cancelled = || stop.load(std::sync::atomic::Ordering::Relaxed);
    if cancelled() {
        return Filled::Cancelled;
    }
    // one more pixel than drawn: the fill's edge never shows
    let hole = lcc_inpaint::dilate(bw, bh, &alpha.iter().map(|a| in_hole(*a)).collect::<Vec<_>>(), 1);
    let done = model::fill(img, (bx0, by0, bw, bh), &hole, &cancelled);
    if cancelled() {
        return Filled::Cancelled;
    }
    if let Some(done) = done
        && done.len() == src.len()
    {
        src.copy_from_slice(&done);
        return Filled::Done;
    }
    let flat: Vec<f32> = tgt.iter().flatten().map(|v| v.max(0.0).sqrt()).collect();
    let out = lcc_inpaint::membrane_fill(bw, bh, 3, &flat, &hole);
    let (pixels, _) = out.as_chunks::<3>();
    for (d, v) in src.iter_mut().zip(pixels) {
        *d = v.map(|c| c * c);
    }
    // a smooth fill is the answer when there is no network; when there is one and it gave nothing, it stands in
    if model::id() == 0 { Filled::Done } else { Filled::StandIn }
}

/// How a fill came out of [`fill_box`].
enum Filled {
    /// Made as it should be: kept in memory and on disk.
    Done,
    /// A smooth fill in place of a network that gave nothing: kept in memory only, so the next session tries again.
    StandIn,
    /// Cancelled: left out of the picture.
    Cancelled,
}

/// Set by the "Filling spots" row's cancel: a fill being solved stops, and is left out of the picture.
pub fn fill_cancel() -> std::sync::Arc<std::sync::atomic::AtomicBool> {
    static FLAG: std::sync::OnceLock<std::sync::Arc<std::sync::atomic::AtomicBool>> = std::sync::OnceLock::new();
    FLAG.get_or_init(Default::default).clone()
}

/// Fills the user cancelled, by key: left out of renders until the spot or the photo around it changes
/// (a new key), so a cancelled fill is not started again by the next render.
static FILLS_CANCELLED: std::sync::Mutex<Vec<u128>> = std::sync::Mutex::new(Vec::new());

fn cancelled_fills() -> std::sync::MutexGuard<'static, Vec<u128>> {
    FILLS_CANCELLED.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The network side of [`fill_box`]; the web build has none (its fills are smooth).
#[cfg(not(target_arch = "wasm32"))]
mod model {
    use lcc_raster::Rgb32f;

    /// The box with its hole filled by the model in use, or `None` (none installed or loaded, or the hole does not fit).
    pub fn fill(img: &Rgb32f, rect: (usize, usize, usize, usize), hole: &[bool], stop: &(dyn Fn() -> bool + Sync)) -> Option<Vec<[f32; 3]>> {
        let Some(runner) = lcc_inpaint::ai::active() else {
            lcc_inpaint::ai::note_wanted();
            return None;
        };
        lcc_inpaint::ai::fill_box(&runner, &img.data, (img.width, img.height), rect, hole, stop)
    }

    /// The square `(x, y, side)` of a `w × h` picture a network sees around a hole bounded by `[x0, x1) × [y0, y1)`.
    pub fn view(w: usize, h: usize, hole: (usize, usize, usize, usize)) -> Option<(usize, usize, usize)> {
        lcc_inpaint::ai::choose_window(w, h, hole).map(|v| (v.x0, v.y0, v.side))
    }

    /// What a network fill depends on besides the box's pixels (see [`lcc_inpaint::ai::context_key`]).
    pub fn context(img: &Rgb32f, rect: (usize, usize, usize, usize), hole: &[bool]) -> u128 {
        lcc_inpaint::ai::context_key(&img.data, (img.width, img.height), rect, hole)
    }

    /// The model in use ([`lcc_inpaint::ai::active_id`]).
    pub fn id() -> u64 {
        lcc_inpaint::ai::active_id()
    }
}

#[cfg(target_arch = "wasm32")]
mod model {
    use lcc_raster::Rgb32f;

    pub fn fill(_: &Rgb32f, _: (usize, usize, usize, usize), _: &[bool], _: &(dyn Fn() -> bool + Sync)) -> Option<Vec<[f32; 3]>> {
        None
    }

    pub fn view(_: usize, _: usize, _: (usize, usize, usize, usize)) -> Option<(usize, usize, usize)> {
        None
    }

    pub fn context(_: &Rgb32f, _: (usize, usize, usize, usize), _: &[bool]) -> u128 {
        0
    }

    pub fn id() -> u64 {
        0
    }
}

/// Which network the Content-Aware spots among `spots` are filled with, as a stamp for render caches: `0` when no spot
/// is filled by one. It changes when another model is chosen, or one arrives or goes, so a picture made without it is
/// drawn again.
pub fn fill_model_stamp(spots: &[Spot]) -> u64 {
    // (Generate draws a stored patch, not a network fill)
    if !spots.iter().any(|s| s.mode != SpotMode::Generate && synthesises(s)) {
        return 0;
    }
    #[cfg(test)]
    if let Some(id) = TEST_MODEL_ID.get() {
        return stamp_of(id);
    }
    stamp_of(model::id())
}

fn stamp_of(id: u64) -> u64 {
    id.wrapping_add(1).wrapping_mul(0x9fb2_1c65_1e98_df25)
}

#[cfg(test)]
thread_local! {
    /// The model a test on this thread pretends is in use (the real choice is process-wide).
    pub(crate) static TEST_MODEL_ID: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// A cable spot's fill: the thin `hole` rebuilt smooth across the line with the grain of its sides
/// (`lcc_cable::fill`). `src` comes out holding the whole box (the pixels outside the hole as they were).
fn fill_cable(src: &mut [[f32; 3]], tgt: &[[f32; 3]], hole: &[bool], bw: usize, bh: usize, seed: u64) {
    let flat: Vec<f32> = tgt.iter().flatten().copied().collect();
    let out = lcc_cable::fill(bw, bh, &flat, hole, seed);
    let (pixels, _) = out.as_chunks::<3>();
    for (d, v) in src.iter_mut().zip(pixels) {
        *d = *v;
    }
}

/// Dabs carrying a cable's stroke on past both its ends, the way it was going, for three radii. A stroke often stops
/// partway along a cable, and a fill that read the cable just past it as surroundings smeared its colour back into the
/// end. These only widen what the fill solves: the stroke's alpha still decides which pixels of the photo change.
fn past_the_ends(pts: &[(f32, f32)], reach: f32) -> Vec<(f32, f32)> {
    let (Some(&first), Some(&last)) = (pts.first(), pts.last()) else { return Vec::new() };
    // the direction at an end is measured from the nearest dab two radii back along the stroke
    let far = |end: (f32, f32), q: &(f32, f32)| (q.0 - end.0).hypot(q.1 - end.1) >= 2.0 * reach;
    let ends = [(first, pts.iter().find(|q| far(first, q))), (last, pts.iter().rev().find(|q| far(last, q)))];
    ends.into_iter()
        .filter_map(|(end, back)| back.map(|b| (end, (end.0 - b.0, end.1 - b.1))))
        .flat_map(|(end, (dx, dy))| {
            let len = dx.hypot(dy);
            (1..=6u8).map(move |k| {
                let t = f32::from(k) * 0.5 * reach / len;
                (end.0 + dx * t, end.1 + dy * t)
            })
        })
        .collect()
}

/// How far Fill and Generate grow the painted area by themselves (to take in an object's soft
/// edge and the start of its shadow): radius `r` becomes `r · GROW + 1` px.
pub const GROW: f32 = 1.12;

/// For each pixel of the `bw × bh` box at (`bx0`, `by0`): the distance from its centre to the
/// nearest of `pts`, where one lies within `reach` (elsewhere `f32::MAX`: the stroke paints nothing
/// there). Each point stamps only the pixels it can reach, instead of every pixel of the box
/// measuring every point: a patch outline of hundreds of points over a large box took seconds per
/// render (a OneSlips test note). The same distances as measuring every point.
fn nearest_point_distance(pts: &[(f32, f32)], bx0: usize, by0: usize, bw: usize, bh: usize, reach: f32) -> Vec<f32> {
    let mut near = vec![f32::MAX; bw.saturating_mul(bh)];
    // (one pixel of slack: the stamp holds every pixel centre within `reach`)
    let r = if reach.is_finite() { reach.max(0.0) + 1.0 } else { f32::MAX };
    for p in pts {
        if !(p.0.is_finite() && p.1.is_finite()) {
            continue; // measured as NaN, which the nearest-point minimum skips
        }
        let (lx, ly) = (p.0 - bx0 as f32, p.1 - by0 as f32);
        let (xa, xb) = (((lx - r).floor().max(0.0)) as usize, ((lx + r).ceil().max(0.0) as usize).min(bw));
        let (ya, yb) = (((ly - r).floor().max(0.0)) as usize, ((ly + r).ceil().max(0.0) as usize).min(bh));
        for y in ya..yb {
            let py = (by0 + y) as f32 + 0.5;
            for x in xa..xb {
                let px = (bx0 + x) as f32 + 0.5;
                let d = ((px - p.0).powi(2) + (py - p.1).powi(2)).sqrt();
                if let Some(n) = near.get_mut(y * bw + x) {
                    *n = n.min(d);
                }
            }
        }
    }
    near
}

/// Content-aware fills already solved (their box's pixels after the fill), by everything the fill
/// reads ([`fill_key`]): every render of the photo that holds the same box — the loupe and its
/// drafts, the before view, a thumbnail at the same size — takes the patch instead of solving it
/// again (a network run per spot per render made one finished patch outline keep every
/// core busy for over a minute: a OneSlips test note).
struct FillCache {
    entries: Vec<(u128, std::sync::Arc<Vec<[f32; 3]>>)>,
    bytes: usize,
}

/// Most bytes of solved fills kept (least recently used dropped first).
const FILL_CACHE_BYTES: usize = if cfg!(target_arch = "wasm32") { 32 << 20 } else { 192 << 20 };

impl FillCache {
    fn get(&mut self, key: u128) -> Option<std::sync::Arc<Vec<[f32; 3]>>> {
        let i = self.entries.iter().position(|(k, _)| *k == key)?;
        let e = self.entries.remove(i);
        let v = e.1.clone();
        self.entries.push(e);
        Some(v)
    }

    fn put(&mut self, key: u128, v: std::sync::Arc<Vec<[f32; 3]>>) {
        let size = v.len().saturating_mul(12);
        if size > FILL_CACHE_BYTES / 2 {
            return;
        }
        if let Some(i) = self.entries.iter().position(|(k, _)| *k == key) {
            let (_, old) = self.entries.remove(i);
            self.bytes = self.bytes.saturating_sub(old.len().saturating_mul(12));
        }
        while self.bytes.saturating_add(size) > FILL_CACHE_BYTES && !self.entries.is_empty() {
            let (_, old) = self.entries.remove(0);
            self.bytes = self.bytes.saturating_sub(old.len().saturating_mul(12));
        }
        self.bytes = self.bytes.saturating_add(size);
        self.entries.push((key, v));
    }
}

/// The process's [`FillCache`] (a poisoned lock is taken over: the cache only holds finished results).
fn fills() -> std::sync::MutexGuard<'static, FillCache> {
    static CACHE: std::sync::Mutex<FillCache> = std::sync::Mutex::new(FillCache { entries: Vec::new(), bytes: 0 });
    CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The folder solved fills are also kept in, so a restart or another session of the same library takes them instead of
/// solving them again (a big fill takes a minute): the library's own folder, set by the engine. `None`: memory only.
static FILL_DISK: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

/// Most files kept in the fill folder; the least recently written are removed past it.
const FILL_DISK_FILES: usize = 400;
const FILL_MAGIC: &[u8; 8] = b"CFFILL1\0";

/// Where fills are kept on disk (`None`: nowhere). The key already covers the box's pixels, the stroke and the seed.
pub fn set_fill_cache_dir(dir: Option<std::path::PathBuf>) {
    let mut d = FILL_DISK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if *d != dir {
        *d = dir;
    }
}

fn fill_file(key: u128) -> Option<std::path::PathBuf> {
    let d = FILL_DISK.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()?;
    Some(d.join(format!("{key:032x}.fill")))
}

/// A fill kept on disk, `pixels` long; `None` when absent, damaged or of another size.
fn fill_from_disk(key: u128, pixels: usize) -> Option<Vec<[f32; 3]>> {
    let bytes = std::fs::read(fill_file(key)?).ok()?;
    let body = bytes.strip_prefix(FILL_MAGIC.as_slice())?;
    if body.len() != pixels.checked_mul(12)? {
        return None;
    }
    let (px, _) = body.as_chunks::<12>();
    let v: Vec<[f32; 3]> = px
        .iter()
        .map(|c| [0, 4, 8].map(|o| c.get(o..o + 4).and_then(|b| <[u8; 4]>::try_from(b).ok()).map_or(f32::NAN, f32::from_le_bytes)))
        .collect();
    v.iter().all(|p| p.iter().all(|c| c.is_finite())).then_some(v)
}

/// Keep a solved fill on disk (best effort: a full disk or a missing folder just means it is solved again next time).
fn fill_to_disk(key: u128, v: &[[f32; 3]]) {
    let Some(path) = fill_file(key) else { return };
    let Some(dir) = path.parent() else { return };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let mut bytes = Vec::with_capacity(8 + v.len() * 12);
    bytes.extend_from_slice(FILL_MAGIC);
    for p in v {
        for c in p {
            bytes.extend_from_slice(&c.to_le_bytes());
        }
    }
    let tmp = path.with_extension("fill.tmp");
    if std::fs::write(&tmp, &bytes).is_err() || std::fs::rename(&tmp, &path).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return;
    }
    // keep the folder bounded
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<(std::time::SystemTime, std::path::PathBuf)> = rd
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "fill"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if files.len() > FILL_DISK_FILES {
        files.sort();
        for (_, f) in files.iter().take(files.len() - FILL_DISK_FILES * 3 / 4) {
            let _ = std::fs::remove_file(f);
        }
    }
}

/// The keys of the fills solved so far, in order (tests).
#[cfg(test)]
static FILLS_SOLVED: std::sync::Mutex<Vec<u128>> = std::sync::Mutex::new(Vec::new());

/// Key of a fill: the box's pixels, the stroke's alpha, where the box is and the seed (two independent 64-bit hashes).
fn fill_key(tgt: &[[f32; 3]], alpha: &[f32], geometry: [u64; 4], seed: u64) -> u128 {
    use std::hash::{Hash, Hasher};
    let half = |salt: u64| {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        salt.hash(&mut h);
        geometry.hash(&mut h);
        seed.hash(&mut h);
        for c in tgt {
            c.map(f32::to_bits).hash(&mut h);
        }
        for a in alpha {
            a.to_bits().hash(&mut h);
        }
        h.finish()
    };
    (u128::from(half(0x9e37_79b9_7f4a_7c15)) << 64) | u128::from(half(0x2545_f491_4f6c_dd1d))
}

/// The seed of `spot`'s fill: what its stored source offset hashes to, or 1.
fn fill_seed(spot: &Spot) -> u64 {
    spot.source_offset.map(|o| (o.x.to_bits() ^ o.y.to_bits().rotate_left(32)).wrapping_add(1)).unwrap_or(1)
}

/// Whether a pixel of stroke alpha `a` is part of the hole a fill rebuilds: the stroke covers it at all.
fn in_hole(a: f32) -> bool {
    a > 0.0
}

/// Apply all spots to `img` (output resolution). `ppl` = output pixels per long-edge unit.
pub fn apply(img: &mut Rgb32f, spots: &[Spot], frame: &Frame, ppl: f64) {
    apply_skipping(img, spots, frame, ppl, &[], &[], Process::LATEST);
}

/// [`apply`], leaving out the spots marked in `skip` (generative spots whose patch was composited
/// already, see [`crate::genpatch`]); the caller also marks a generative spot that has no patch (not generated yet, moved
/// since, or its file missing): it changes nothing, with no content-aware stand-in.
/// (`_avoid`, the boxes of faces in output pixels, is kept for the callers: a Content-Aware network makes the hole's
/// pixels itself and copies nothing, so there is nothing to keep out of a source.)
pub fn apply_skipping(img: &mut Rgb32f, spots: &[Spot], frame: &Frame, ppl: f64, skip: &[bool], _avoid: &[[f32; 4]], process: Process) {
    let from_edge = heals_from_edge(process);
    if spots.is_empty() {
        return;
    }
    let (w, h) = (img.width, img.height);
    for (k, spot) in spots.iter().enumerate() {
        if skip.get(k).copied().unwrap_or(false) {
            continue;
        }
        let Some(SpotLayout { r, pts, offset, bx: bx0, by: by0, bw, bh, inner, reach, opacity, heal, fill, flat }) = layout(spot, frame, w, h, ppl)
        else {
            continue;
        };
        let Some(&first) = pts.first() else { continue };
        let offset = offset.unwrap_or_else(|| auto_source(img, first, r));
        // alpha of the stroke and source patch in the box
        let mut alpha = vec![0.0f32; bw * bh];
        let mut src = vec![[0.0f32; 3]; bw * bh];
        let mut tgt = vec![[0.0f32; 3]; bw * bh];
        let near = nearest_point_distance(&pts, bx0, by0, bw, bh, reach);
        for y in 0..bh {
            for x in 0..bw {
                let (px, py) = ((bx0 + x) as f32 + 0.5, (by0 + y) as f32 + 0.5);
                let d = near.get(y * bw + x).copied().unwrap_or(f32::MAX);
                alpha[y * bw + x] = (1.0 - smooth(inner, reach, d)) * opacity;
                src[y * bw + x] = img.sample_bilinear(px + offset.0, py + offset.1);
                tgt[y * bw + x] = img.get(bx0 + x, by0 + y);
            }
        }
        if fill {
            let seed = fill_seed(spot);
            // what the fill depends on besides the box: the model in use and the window of the photo it sees
            let hole = lcc_inpaint::dilate(bw, bh, &alpha.iter().map(|a| in_hole(*a)).collect::<Vec<_>>(), 1);
            let mut key = fill_key(&tgt, &alpha, [bw, bh, bx0, by0].map(|v| v as u64), seed) ^ model::context(img, (bx0, by0, bw, bh), &hole);
            // a cable's fill solves the same stroke its own way: it is cached apart, so a spot whose mode changes gets
            // its new fill
            if spot.mode == SpotMode::Cable {
                key = !key;
            }
            if cancelled_fills().contains(&key) {
                continue;
            }
            // the memory lock is released before the disk is read (a held guard would deadlock the put)
            let in_memory = fills().get(key);
            let cached = in_memory.or_else(|| {
                let v = std::sync::Arc::new(fill_from_disk(key, bw * bh)?);
                fills().put(key, v.clone());
                Some(v)
            });
            src = match cached {
                Some(done) => done.as_ref().clone(),
                None => {
                    #[cfg(test)]
                    FILLS_SOLVED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(key);
                    let made = if spot.mode == SpotMode::Cable {
                        let past = nearest_point_distance(&past_the_ends(&pts, reach), bx0, by0, bw, bh, reach);
                        let hole: Vec<bool> = alpha.iter().zip(&past).map(|(a, d)| in_hole(*a) || *d <= reach).collect();
                        fill_cable(&mut src, &tgt, &hole, bw, bh, seed);
                        Filled::Done
                    } else {
                        fill_box(img, (bx0, by0), &mut src, &tgt, &alpha, bw, bh)
                    };
                    match made {
                        Filled::Cancelled => {
                            let mut gone = cancelled_fills();
                            gone.push(key);
                            if gone.len() > 64 {
                                gone.remove(0);
                            }
                            continue;
                        }
                        Filled::Done => fill_to_disk(key, &src),
                        Filled::StandIn => {}
                    }
                    fills().put(key, std::sync::Arc::new(src.clone()));
                    src
                }
            };
            // the network's picture is cleaner than a photo: give the fill the noise of its surroundings
            let ring: Vec<usize> = alpha.iter().enumerate().filter(|(_, a)| **a <= 0.0).map(|(i, _)| i).collect();
            let around = Rgb32f { width: bw, height: bh, data: tgt.clone() };
            // (a cable's fill takes its grain from beside the line already)
            if spot.mode != SpotMode::Cable
                && let Some(photo) = lcc_genfill::noise::estimate(&around, &ring)
            {
                let mut filled = Rgb32f { width: bw, height: bh, data: std::mem::take(&mut src) };
                let inner: Vec<usize> = alpha.iter().enumerate().filter(|(_, a)| **a >= 0.99 * opacity.max(1e-3)).map(|(i, _)| i).collect();
                let own = lcc_genfill::noise::estimate(&filled, &inner);
                let changed: Vec<(usize, f32)> = alpha.iter().enumerate().filter(|(_, a)| **a > 0.0).map(|(i, _)| (i, 1.0)).collect();
                let (vx, vy) = frame.view.map_or((0, 0), |v| (v.x.max(0.0) as u64, v.y.max(0.0) as u64));
                let noise_seed = spot.stroke_key() ^ k as u64;
                lcc_genfill::noise::add(&mut filled, &changed, &photo, own.as_ref(), noise_seed, |i| {
                    ((by0 + i / bw) as u64 + vy) << 32 | ((bx0 + i % bw) as u64 + vx)
                });
                src = filled.data;
            }
        }
        // Clone: Direct 1:1 copy of source patch, feathered and opacity-blended.
        // Heal: Texture transfer from source patch with tone/gradient separation matching target surroundings.
        // Remove: with a source, Heal from it; without one (a brushed stroke) it is a Fill ([`synthesises`]).
        // Fill: Content-Aware, made by the local network ([`fill_box`]).
        if heal && from_edge {
            heal_patch(&alpha, &tgt, &mut src, bw, bh, r);
        }
        let low = if heal && !from_edge {
            // Tone correction from the spot's *surroundings* only: normalized convolution of
            // (target − source) over pixels outside the stroke (a membrane-like interpolation).
            let outside: Vec<f32> = alpha.iter().map(|a| if *a < 0.02 { 1.0 } else { 0.0 }).collect();
            let diff = Rgb32f {
                width: bw,
                height: bh,
                data: tgt.iter().zip(&src).zip(&outside).map(|((t, s), m)| [(t[0] - s[0]) * m, (t[1] - s[1]) * m, (t[2] - s[2]) * m]).collect(),
            };
            let wts = lcc_raster::Plane { width: bw, height: bh, data: outside };
            let sigma = (r * 0.6).max(1.0);
            let (bd, bm) = (lcc_raster::blur::gaussian(&diff, sigma), lcc_raster::blur::gaussian(&wts, sigma));
            Some(Rgb32f {
                width: bw,
                height: bh,
                data: bd
                    .data
                    .iter()
                    .zip(&bm.data)
                    .map(|(d, m)| {
                        let m = m.max(1e-4);
                        [d[0] / m, d[1] / m, d[2] / m]
                    })
                    .collect(),
            })
        } else {
            None
        };
        let gain = if flat { Some(flat_gain(&tgt, &alpha, bw, bh, r)) } else { None };
        for y in 0..bh {
            for x in 0..bw {
                let i = y * bw + x;
                let a = alpha[i];
                if a <= 0.0 {
                    continue;
                }
                let mut v = src[i];
                if let Some(l) = &low {
                    let d = l.data[i];
                    v = [v[0] + d[0], v[1] + d[1], v[2] + d[2]];
                }
                if let Some(g) = gain.as_ref().and_then(|g| g.get(i)) {
                    v = [tgt[i][0] * g[0], tgt[i][1] * g[1], tgt[i][2] * g[2]];
                }
                let t = tgt[i];
                img.set(bx0 + x, by0 + y, [t[0] + (v[0] - t[0]) * a, t[1] + (v[1] - t[1]) * a, t[2] + (v[2] - t[2]) * a].map(|c| c.max(0.0)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lcc_develop::DevelopSettings;

    #[test]
    fn hard_edge_spots_at_zero_opacity_leave_every_pixel_unchanged() {
        for mode in [SpotMode::Clone, SpotMode::Heal, SpotMode::Remove, SpotMode::Fill] {
            for (cx, cy) in [(32.5, 24.5), (0.5, 0.5)] {
                let original = Rgb32f::from_fn(64, 48, |x, y| [0.2 + x as f32 / 128.0, 0.3 + y as f32 / 128.0, 0.4]);
                let mut img = original.clone();
                let frame = Frame::new(64, 48, &DevelopSettings::default(), true);
                let spot = Spot {
                    mode,
                    points: vec![Point::new(cx / 64.0, cy / 48.0)],
                    size: 5.0 / 64.0,
                    feather: 0.0,
                    opacity: 0.0,
                    source_offset: Some(Point::new(8.0 / 64.0, 0.0)),
                    generated: None,
                    auto: None,
                    selection: None,
                };
                apply(&mut img, &[spot], &frame, frame.px_per_long(64));
                for (i, (actual, expected)) in img.data.iter().zip(&original.data).enumerate() {
                    assert_eq!(actual, expected, "zero-opacity {mode:?} at ({cx}, {cy}), pixel {i}");
                }
            }
        }
    }

    #[test]
    fn hard_edge_clone_copies_inside_and_preserves_pixels_on_the_radius() {
        for (w, h, cx, cy, radius) in [(64, 48, 32.5, 24.5, 5.0), (128, 96, 64.5, 48.5, 10.0)] {
            let original = Rgb32f::from_fn(w, h, |x, y| [0.2 + x as f32 / w as f32, y as f32 / h as f32, 0.4]);
            let mut img = original.clone();
            let frame = Frame::new(w, h, &DevelopSettings::default(), true);
            let spot = Spot {
                mode: SpotMode::Clone,
                points: vec![Point::new(cx / w as f64, cy / h as f64)],
                size: radius / w as f64,
                feather: 0.0,
                opacity: 100.0,
                source_offset: Some(Point::new(0.125, 0.0)),
                generated: None,
                auto: None,
                selection: None,
            };
            apply(&mut img, &[spot], &frame, frame.px_per_long(w));
            let (x, y) = (cx as usize, cy as usize);
            assert_eq!(img.get(x, y), original.get(x + w / 8, y), "inside copies the source at {w}px");
            assert_eq!(img.get(x + radius as usize, y), original.get(x + radius as usize, y), "radius stays unchanged at {w}px");
            assert!(img.data.iter().flatten().all(|v| v.is_finite()));
        }
    }

    /// The tools differ: a brushed Remove without a source is rebuilt from its surroundings (as with Content-Aware:
    /// the blot is gone, the pixels are the picture's tones) and has no GPU kernel; a Remove with a source
    /// heals from it (as Heal); Clone copies it as it is. (No network is installed in a test: the rebuild is the smooth one.)
    #[test]
    fn remove_rebuilds_a_brushed_stroke_and_heals_a_click() {
        let (w, h) = (200, 160);
        let frame = Frame::new(w, h, &DevelopSettings::default(), true);
        let stroke = Spot {
            mode: SpotMode::Remove,
            points: vec![Point::new(0.47, 0.5), Point::new(0.53, 0.5)],
            size: 0.05,
            feather: 0.0,
            ..Default::default()
        };
        let mut img = striped_with_blot(w, h, 8);
        apply(&mut img, std::slice::from_ref(&stroke), &frame, frame.px_per_long(w));
        for x in 90..110 {
            let v = img.get(x, 80)[0];
            assert!((0.15..=0.75).contains(&v), "the blot is rebuilt from the stripes' tones at x = {x}: {v}");
        }
        // with a source: the same pixels as Heal from it
        let click = Spot { points: vec![Point::new(0.5, 0.5)], source_offset: Some(Point::new(0.0, 0.3)), ..stroke };
        let (mut a, mut b) = (striped_with_blot(w, h, 8), striped_with_blot(w, h, 8));
        apply(&mut a, std::slice::from_ref(&click), &frame, frame.px_per_long(w));
        apply(&mut b, &[Spot { mode: SpotMode::Heal, ..click.clone() }], &frame, frame.px_per_long(w));
        assert_eq!(a.data, b.data);
    }

    /// Even Out lifts a soft dust shadow on a textured gradient and keeps the texture inside it.
    #[test]
    fn even_out_divides_out_a_soft_shadow_and_keeps_texture() {
        let tex = |x: usize, y: usize| 0.02 * (((x * 7 + y * 13) % 5) as f32 - 2.0) / 2.0;
        let clean = Rgb32f::from_fn(160, 120, |x, y| [0.3 + 0.001 * x as f32 + tex(x, y); 3]);
        let mut img = clean.clone();
        for y in 0..120 {
            for x in 0..160 {
                let d2 = (x as f32 - 80.0).powi(2) + (y as f32 - 60.0).powi(2);
                let t = 1.0 - 0.12 * (-d2 / (2.0 * 6.0 * 6.0)).exp();
                let c = img.get(x, y);
                img.set(x, y, c.map(|v| v * t));
            }
        }
        let frame = Frame::new(160, 120, &DevelopSettings::default(), true);
        let spot = Spot { mode: SpotMode::Flat, points: vec![Point::new(0.5, 0.5)], size: 16.0 / 160.0, feather: 50.0, ..Default::default() };
        apply(&mut img, &[spot], &frame, frame.px_per_long(160));
        // the centre is back to its tone, and the pattern is still there (not a smooth patch)
        let err = |x: usize, y: usize| (img.get(x, y)[0] - clean.get(x, y)[0]).abs();
        assert!(err(80, 60) < 0.012, "{} vs {}", img.get(80, 60)[0], clean.get(80, 60)[0]);
        let (a, b) = (img.get(80, 60)[0] - img.get(81, 60)[0], clean.get(80, 60)[0] - clean.get(81, 60)[0]);
        assert!((a - b).abs() < 0.008, "texture kept: {a} vs {b}");
    }

    /// Vertical stripes (period `period` px) with a black blot over the middle.
    fn striped_with_blot(w: usize, h: usize, period: usize) -> Rgb32f {
        let mut img = Rgb32f::from_fn(w, h, |x, _| if (x / period).is_multiple_of(2) { [0.2; 3] } else { [0.7; 3] });
        let (cx, cy, r) = (w as f32 / 2.0, h as f32 / 2.0, w as f32 * 0.04);
        for y in 0..h {
            for x in 0..w {
                if (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) < r {
                    img.set(x, y, [0.0; 3]);
                }
            }
        }
        img
    }

    fn fill_spot() -> Spot {
        // a source offset is ignored by Fill
        Spot {
            mode: SpotMode::Fill,
            points: vec![Point::new(0.5, 0.5)],
            size: 0.06,
            feather: 0.0,
            source_offset: Some(Point::new(0.3, 0.0)),
            ..Default::default()
        }
    }

    /// A fill is solved once: the next render holding the same box (another view of the photo, a
    /// queued render of the same edit) takes the solved patch, with the same pixels.
    #[test]
    fn a_fill_is_solved_once_for_every_render_of_the_same_box() {
        let (w, h) = (210, 150);
        let frame = Frame::new(w, h, &DevelopSettings::default(), true);
        let solved = || FILLS_SOLVED.lock().unwrap().clone();
        let before = solved().len();
        let mut a = striped_with_blot(w, h, 7);
        apply(&mut a, &[fill_spot()], &frame, frame.px_per_long(w));
        let first: Vec<u128> = solved()[before..].to_vec();
        assert!(!first.is_empty(), "the first render solves it");
        let mid = solved().len();
        let mut b = striped_with_blot(w, h, 7);
        apply(&mut b, &[fill_spot()], &frame, frame.px_per_long(w));
        assert!(solved()[mid..].iter().all(|k| !first.contains(k)), "the second render solved it again");
        assert_eq!(a.data, b.data);
    }

    /// A solved fill is kept in the library's fill folder: after the memory cache is gone (a restart) the same
    /// render takes it from there, with the same pixels, without solving.
    #[test]
    fn a_solved_fill_survives_a_restart_on_disk() {
        let dir = std::env::temp_dir().join(format!("lcc-fills-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        set_fill_cache_dir(Some(dir.clone()));
        let (w, h) = (230, 150);
        let frame = Frame::new(w, h, &DevelopSettings::default(), true);
        let mut a = striped_with_blot(w, h, 9);
        apply(&mut a, &[fill_spot()], &frame, frame.px_per_long(w));
        let files = std::fs::read_dir(&dir).map(|r| r.flatten().count()).unwrap_or(0);
        assert!(files >= 1, "the solved fill was not written to {}", dir.display());
        // a restart: the memory cache is empty
        fills().entries.clear();
        fills().bytes = 0;
        let mid = FILLS_SOLVED.lock().unwrap().len();
        let mut b = striped_with_blot(w, h, 9);
        apply(&mut b, &[fill_spot()], &frame, frame.px_per_long(w));
        // other tests solve fills at the same time: only the keys kept in this folder count
        let kept: Vec<u128> = std::fs::read_dir(&dir)
            .map(|r| r.flatten().filter_map(|e| u128::from_str_radix(e.path().file_stem()?.to_str()?, 16).ok()).collect())
            .unwrap_or_default();
        let solved_again: Vec<u128> = FILLS_SOLVED.lock().unwrap()[mid..].iter().copied().filter(|k| kept.contains(k)).collect();
        set_fill_cache_dir(None);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(solved_again.is_empty(), "the fill was solved again instead of read from disk");
        assert_eq!(a.data, b.data);
    }

    /// The stamped nearest-point distance is the one measuring every point gives, for an outline of
    /// many points, points off the box and a point that is not a number.
    #[test]
    fn stamped_distances_match_measuring_every_point() {
        let (bx, by, bw, bh) = (10, 20, 90, 70);
        let mut pts: Vec<(f32, f32)> = (0..300).map(|i| (5.0 + 0.4 * i as f32, 30.0 + 25.0 * ((i as f32) * 0.05).sin())).collect();
        pts.push((f32::NAN, 40.0));
        pts.push((-500.0, -500.0));
        for reach in [0.5f32, 6.0, 30.0, 1e6] {
            let near = nearest_point_distance(&pts, bx, by, bw, bh, reach);
            for y in 0..bh {
                for x in 0..bw {
                    let (px, py) = ((bx + x) as f32 + 0.5, (by + y) as f32 + 0.5);
                    let d = pts.iter().map(|p| ((px - p.0).powi(2) + (py - p.1).powi(2)).sqrt()).fold(f32::MAX, f32::min);
                    let got = near[y * bw + x];
                    if d < reach {
                        assert_eq!(got, d, "({x}, {y}) reach {reach}");
                    } else {
                        assert!(got >= reach, "({x}, {y}) reach {reach}: {got}");
                    }
                }
            }
        }
    }

    // Switching the Content-Aware model (or its download finishing) has to draw the photo again: the settings are the
    // same, so the render caches need the model in their keys.
    #[test]
    fn another_fill_model_is_another_picture_to_the_render_caches() {
        let src = Rgb32f::from_fn(64, 48, |x, _| [x as f32 / 64.0; 3]);
        let keys = |mode: SpotMode, model: u64| {
            let mut s = lcc_develop::DevelopSettings::default();
            let source_offset = (mode == SpotMode::Clone).then(|| Point::new(0.2, 0.0));
            s.spots.push(Spot { mode, points: vec![Point::new(0.5, 0.5)], size: 0.1, source_offset, ..Default::default() });
            super::TEST_MODEL_ID.set(Some(model));
            let plan = crate::plan(&src, &crate::SourceInfo::default(), &s, &crate::RenderRequest::fit(64, 48));
            let keys = [plan.lin_key, plan.frame_lin_key, plan.pre_nr_key, super::fill_model_stamp(&s.spots)];
            super::TEST_MODEL_ID.set(None);
            keys
        };
        let (smooth, migan, lama) = (keys(SpotMode::Fill, 0), keys(SpotMode::Fill, 1), keys(SpotMode::Fill, 2));
        for i in 0..4 {
            assert!(smooth[i] != migan[i] && migan[i] != lama[i] && smooth[i] != lama[i], "key {i}");
        }
        assert_eq!(keys(SpotMode::Fill, 1), migan, "the same model, the same keys");
        // a photo with no network fill keeps its caches whatever the model
        assert_eq!(keys(SpotMode::Clone, 1), keys(SpotMode::Clone, 2));
        assert_eq!(keys(SpotMode::Clone, 1)[3], 0);
    }

    #[test]
    fn fill_removes_the_blot_deterministically() {
        let (w, h) = (200, 160);
        let mut img = striped_with_blot(w, h, 8);
        let frame = Frame::new(w, h, &DevelopSettings::default(), true);
        apply(&mut img, &[fill_spot()], &frame, frame.px_per_long(w));
        // the blot is gone: the pixels in its place are the surroundings' tones
        for x in 90..110 {
            let v = img.get(x, 80)[0];
            assert!((0.15..=0.75).contains(&v), "x = {x}: {v}");
        }
        let mut again = striped_with_blot(w, h, 8);
        apply(&mut again, &[fill_spot()], &frame, frame.px_per_long(w));
        assert_eq!(img.data, again.data);
    }

    #[test]
    fn fill_matches_between_preview_and_export_size() {
        // the same photo at two sizes: the half-size fill matches the full-size one, downsampled
        let (mut big, mut small) = (striped_with_blot(320, 240, 16), striped_with_blot(160, 120, 8));
        let (fb, fs) = (Frame::new(320, 240, &DevelopSettings::default(), true), Frame::new(160, 120, &DevelopSettings::default(), true));
        apply(&mut big, &[fill_spot()], &fb, fb.px_per_long(320));
        apply(&mut small, &[fill_spot()], &fs, fs.px_per_long(160));
        let (mut err, mut n) = (0.0f32, 0);
        for y in 50..70 {
            for x in 70..90 {
                let b: f32 = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(dx, dy)| big.get(2 * x + dx, 2 * y + dy)[0]).sum::<f32>() / 4.0;
                err += (b - small.get(x, y)[0]).abs();
                n += 1;
            }
        }
        assert!(err / n as f32 <= 0.08, "mean difference {}", err / n as f32);
    }

    #[test]
    fn fill_survives_hostile_spots() {
        let frame = Frame::new(40, 30, &DevelopSettings::default(), true);
        for (p, size) in [((0.0, 0.0), 2.0), ((-5.0, 9.0), 0.1), ((0.5, 0.5), 0.0), ((f64::NAN, 0.5), 0.1), ((0.5, 0.5), f64::INFINITY)] {
            let mut img = Rgb32f::from_fn(40, 30, |x, _| [x as f32 / 40.0; 3]);
            let spot = Spot { mode: SpotMode::Fill, points: vec![Point::new(p.0, p.1)], size, ..Default::default() };
            apply(&mut img, &[spot], &frame, frame.px_per_long(40));
            assert!(img.data.iter().flatten().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn heal_and_remove_render_with_tone_matching_and_respect_source_offset() {
        // Image with smooth gradient: dark on left (0.2), bright on right (0.8)
        let (w, h) = (100, 100);
        let orig = Rgb32f::from_fn(w, h, |x, _| [0.2 + 0.6 * (x as f32 / w as f32); 3]);
        let frame = Frame::new(w, h, &DevelopSettings::default(), true);

        // Put a bright blot in the dark area (target at x=25, y=50)
        let mut with_blot = orig.clone();
        for dy in 47..=53 {
            for dx in 22..=28 {
                with_blot.set(dx, dy, [1.0; 3]);
            }
        }

        // 1. Remove spot reading from source offset (+0.3, 0.0) -> donor at x=55
        let remove_spot = Spot {
            mode: SpotMode::Remove,
            points: vec![Point::new(0.25, 0.50)],
            size: 0.05,
            feather: 0.0,
            source_offset: Some(Point::new(0.30, 0.0)),
            ..Default::default()
        };
        let mut img_remove = with_blot.clone();
        apply(&mut img_remove, &[remove_spot], &frame, frame.px_per_long(w));

        // Blot has been healed: target tone matched with surroundings, not 1.0 blot anymore
        let target_val = img_remove.get(25, 50)[0];
        assert!(target_val < 0.5, "Remove healed blot with tone matching: {target_val}");

        // Pixels outside radius + pad (pad is r = 5px, radius is 5px) are completely unchanged
        for y in 0..h {
            for x in 0..w {
                let dx = (x as isize - 25).abs();
                let dy = (y as isize - 50).abs();
                if dx * dx + dy * dy > 12 * 12 {
                    assert_eq!(img_remove.get(x, y), with_blot.get(x, y), "outside pixels untouched at ({x}, {y})");
                }
            }
        }

        // 2. Heal spot with same settings matches Remove spot with same source_offset
        let heal_spot = Spot {
            mode: SpotMode::Heal,
            points: vec![Point::new(0.25, 0.50)],
            size: 0.05,
            feather: 0.0,
            source_offset: Some(Point::new(0.30, 0.0)),
            ..Default::default()
        };
        let mut img_heal = with_blot.clone();
        apply(&mut img_heal, &[heal_spot], &frame, frame.px_per_long(w));
        assert_eq!(img_remove.data, img_heal.data, "Heal and Remove render identically given the same source_offset");
    }

    #[test]
    fn clone_copies_source() {
        let mut img = Rgb32f::from_fn(100, 100, |x, _| if x < 50 { [0.1; 3] } else { [0.9; 3] });
        let frame = Frame::new(100, 100, &DevelopSettings::default(), true);
        let spot = Spot {
            mode: SpotMode::Clone,
            points: vec![Point::new(0.25, 0.5)],
            size: 0.05,
            feather: 0.0,
            source_offset: Some(Point::new(0.5, 0.0)),
            ..Default::default()
        };
        apply(&mut img, &[spot], &frame, frame.px_per_long(100));
        assert!(img.get(25, 50)[0] > 0.8);
        assert!(img.get(5, 50)[0] < 0.2);
    }

    fn with_spots(spots: Vec<Spot>) -> DevelopSettings {
        DevelopSettings { spots, ..Default::default() }
    }

    fn spot_at(x: f64, y: f64, size: f64, offset: Option<Point>) -> Spot {
        Spot { points: vec![Point::new(x, y)], size, source_offset: offset, ..Default::default() }
    }

    #[test]
    fn a_window_grows_to_hold_the_spots_that_touch_it_and_their_sources() {
        use crate::PixelWindow;
        let frame = Frame::new(4000, 3000, &DevelopSettings::default(), true);
        let ppl = frame.px_per_long(4000);
        let win = PixelWindow { x: 1000, y: 1000, w: 400, h: 300 };
        // none: the window is left alone
        assert_eq!(window_for_reads(&with_spots(vec![]), &frame, 4000, 3000, ppl, win), win);
        // a spot far away is no business of this window
        let far = spot_at(0.9, 0.9, 0.01, Some(Point::new(0.02, 0.0)));
        assert_eq!(window_for_reads(&with_spots(vec![far]), &frame, 4000, 3000, ppl, win), win);
        // a spot inside it, reading from 300 px to the right, widens it to the source
        let near = spot_at(0.30, 0.38, 0.01, Some(Point::new(0.075, 0.0)));
        let g = window_for_reads(&with_spots(vec![near]), &frame, 4000, 3000, ppl, win);
        assert!(g.x <= win.x && g.x + g.w >= 1200 + 300 + 80 && g.y <= win.y && g.y + g.h >= win.y + win.h, "{g:?}");
        // a spot that only reaches in with its edge counts too
        let edge = spot_at(0.24, 0.38, 0.01, Some(Point::new(-0.05, 0.0)));
        assert!(window_for_reads(&with_spots(vec![edge]), &frame, 4000, 3000, ppl, win).x < win.x);
    }

    #[test]
    fn spot_windows_are_bounded_and_survive_hostile_spots() {
        use crate::PixelWindow;
        let frame = Frame::new(40_000, 30_000, &DevelopSettings::default(), true);
        let ppl = frame.px_per_long(40_000);
        let win = PixelWindow { x: 1000, y: 1000, w: 400, h: 300 };
        // a spot whose source is a long way off would need an enormous window: not granted
        let wide = spot_at(0.03, 0.04, 0.01, Some(Point::new(0.6, 0.0)));
        let g = window_for_reads(&with_spots(vec![wide]), &frame, 40_000, 30_000, ppl, win);
        assert!(g.w <= MAX_SPOT_SPAN && g.h <= MAX_SPOT_SPAN, "{g:?}");
        for bad in [f64::NAN, f64::INFINITY, 1e300, -1e300] {
            let s = spot_at(bad, bad, bad, Some(Point::new(bad, bad)));
            let g = window_for_reads(&with_spots(vec![s]), &frame, 40_000, 30_000, ppl, win);
            assert_eq!(g, win);
        }
        let empty = Spot { points: vec![], ..Default::default() };
        assert_eq!(window_for_reads(&with_spots(vec![empty]), &frame, 40_000, 30_000, ppl, win), win);
    }

    // Given an Auto Mask stroke reaching into the window, the window grows to hold all of it
    #[test]
    fn a_window_grows_to_hold_an_auto_mask_stroke() {
        use crate::PixelWindow;
        use lcc_develop::{BrushStroke, Mask, MaskComponent, MaskOp, MaskShape};
        let frame = Frame::new(4000, 3000, &DevelopSettings::default(), true);
        let ppl = frame.px_per_long(4000);
        let win = PixelWindow { x: 1000, y: 1000, w: 400, h: 300 };
        let stroke =
            |auto| BrushStroke { points: vec![Point::new(0.30, 0.38), Point::new(0.5, 0.38)], size: 0.01, auto_mask: auto, ..Default::default() };
        let mask = |auto| Mask {
            components: vec![MaskComponent {
                anchor: None,
                name: None,
                op: MaskOp::Add,
                invert: false,
                shape: MaskShape::Brush { strokes: vec![stroke(auto)] },
            }],
            ..Default::default()
        };
        let plain = DevelopSettings { masks: vec![mask(false)], ..Default::default() };
        assert_eq!(window_for_reads(&plain, &frame, 4000, 3000, ppl, win), win, "a plain stroke reads nothing around it");
        let auto = DevelopSettings { masks: vec![mask(true)], ..Default::default() };
        let g = window_for_reads(&auto, &frame, 4000, 3000, ppl, win);
        // the dabs near the window, not the whole stroke (it runs on to x = 2000)
        assert!(g.x <= 1000 && g.x + g.w > 1400 && g.x + g.w < 1700, "{g:?}");
        // a window at the far end of a long stroke does not grow back along all of it
        let far = window_for_reads(&auto, &frame, 4000, 3000, ppl, PixelWindow { x: 1900, ..win });
        assert!(far.x > 1500, "{far:?}");
        // a hidden mask reads nothing
        let hidden = DevelopSettings { masks: vec![Mask { visible: false, ..auto.masks[0].clone() }], ..Default::default() };
        assert_eq!(window_for_reads(&hidden, &frame, 4000, 3000, ppl, win), win);
    }

    // Given a window that would have to grow past the cap, there is no answer (never a wrong one)
    #[test]
    fn a_window_that_cannot_hold_what_it_reads_is_refused() {
        use crate::PixelWindow;
        let frame = Frame::new(40_000, 30_000, &DevelopSettings::default(), true);
        let ppl = frame.px_per_long(40_000);
        let win = PixelWindow { x: 1000, y: 1000, w: 400, h: 300 };
        let far = with_spots(vec![spot_at(0.03, 0.04, 0.01, Some(Point::new(0.6, 0.0)))]);
        assert_eq!(window_for_reads_checked(&far, &frame, 40_000, 30_000, ppl, win), None);
        let near = with_spots(vec![spot_at(0.03, 0.04, 0.01, Some(Point::new(0.02, 0.0)))]);
        assert!(window_for_reads_checked(&near, &frame, 40_000, 30_000, ppl, win).is_some());
        // a spot that doesn't touch the window is no business of it, however far it reads
        let elsewhere = with_spots(vec![spot_at(0.9, 0.9, 0.01, Some(Point::new(-0.8, 0.0)))]);
        assert_eq!(window_for_reads_checked(&elsewhere, &frame, 40_000, 30_000, ppl, win), Some(win));
    }
}
