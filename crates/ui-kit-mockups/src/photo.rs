//! The photos in the mockups: the project's own procedural scenes, developed for the screen, and the
//! areas their masks cover.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock, PoisonError};

use egui::{Color32, ColorImage};
use lcc_scenes::Scene;

/// A mountain lake, a field of lavender under a low sun, and other places by number.
pub const LAKE: usize = 0;
pub const LAVENDER: usize = 5;

type Drawn = Mutex<BTreeMap<(usize, [usize; 2]), ColorImage>>;

/// Demo photo `scene` at `size` pixels. Each one is drawn once.
pub fn of(scene: usize, size: [usize; 2]) -> ColorImage {
    static SCENES: OnceLock<Vec<Scene>> = OnceLock::new();
    static DRAWN: OnceLock<Drawn> = OnceLock::new();
    let drawn = DRAWN.get_or_init(Drawn::default);
    if let Some(image) = drawn.lock().unwrap_or_else(PoisonError::into_inner).get(&(scene, size)) {
        return image.clone();
    }
    let image = match SCENES.get_or_init(lcc_scenes::demo_library).get(scene) {
        Some(s) => develop(s, size),
        None => ColorImage::filled(size, Color32::BLACK),
    };
    drawn.lock().unwrap_or_else(PoisonError::into_inner).insert((scene, size), image.clone());
    image
}

/// Where a mask lies on [`LAVENDER`], from 0 to 1 across and down the photo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Sky,
    Tree,
    Linear,
    Radial,
    Brush,
}

/// The linear gradient: full above the first line, gone below the last one, the pin on the middle one.
pub const LINEAR: [f32; 3] = [0.14, 0.3, 0.46];
/// The radial gradient: its centre, its two radii, and how much of them is feather.
pub const RADIAL: ([f32; 2], [f32; 2], f32) = ([0.645, 0.37], [0.16, 0.2], 0.4);
/// The brush stroke: points along it, and its radius.
pub const STROKE: ([[f32; 2]; 4], f32) = ([[0.08, 0.86], [0.24, 0.78], [0.4, 0.8], [0.5, 0.88]], 0.06);

impl Area {
    /// How much of the mask covers the point, 0 to 1. `shape` is the photo's width over its height.
    pub fn cover(self, u: f32, v: f32, shape: f32) -> f32 {
        let smooth = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        match self {
            Area::Sky => smooth((0.452 - v) * 160.0) * (1.0 - Area::Tree.cover(u, v, shape)),
            Area::Tree => {
                let crown = ((u - 0.301) / 0.064).hypot((v - 0.337) / 0.078);
                let trunk = if (u - 0.302).abs() < 0.004 && (0.4..0.452).contains(&v) { 1.0 } else { 0.0 };
                smooth((1.0 - crown) * 12.0).max(trunk)
            }
            Area::Linear => smooth((LINEAR[2] - v) / (LINEAR[2] - LINEAR[0])),
            Area::Radial => {
                let ([cx, cy], [rx, ry], feather) = RADIAL;
                smooth((1.0 - ((u - cx) / rx).hypot((v - cy) / ry)) / feather)
            }
            Area::Brush => {
                let (points, r) = STROKE;
                let near = points.windows(2).filter_map(|w| <[[f32; 2]; 2]>::try_from(w).ok()).map(|[a, b]| {
                    let (dx, dy) = (b[0] - a[0], (b[1] - a[1]) / shape);
                    let (px, py) = (u - a[0], (v - a[1]) / shape);
                    let t = ((px * dx + py * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
                    (px - t * dx).hypot(py - t * dy)
                });
                smooth((1.0 - near.fold(f32::MAX, f32::min) / r) / 0.6)
            }
        }
    }
}

/// A mask's thumbnail: white where it works, black where it does not.
pub fn mask(area: Area, size: [usize; 2]) -> ColorImage {
    each(size, |u, v, shape| Color32::from_gray((area.cover(u, v, shape) * 235.0) as u8 + 14))
}

/// [`LAVENDER`] with the overlay of one mask in `color`.
pub fn overlaid(area: Area, color: Color32, size: [usize; 2]) -> ColorImage {
    let photo = of(LAVENDER, size);
    let tint = each(size, |u, v, shape| Color32::from_gray((area.cover(u, v, shape) * 255.0) as u8));
    let pixels = photo.pixels.iter().zip(&tint.pixels).map(|(c, t)| c.lerp_to_gamma(color, f32::from(t.r()) / 255.0 * 0.5)).collect();
    ColorImage::new(size, pixels)
}

fn each([w, h]: [usize; 2], f: impl Fn(f32, f32, f32) -> Color32) -> ColorImage {
    let (fw, fh) = (w.max(1) as f32, h.max(1) as f32);
    let pixels = (0..w * h).map(|i| f(((i % w.max(1)) as f32 + 0.5) / fw, ((i / w.max(1)) as f32 + 0.5) / fh, fw / fh)).collect();
    ColorImage::new([w, h], pixels)
}

/// One frame of a shoot: a scene, how close the camera is, where it points from left (-1) to right (1), and how much
/// light there is.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub scene: usize,
    pub zoom: f32,
    pub x: f32,
    pub light: f32,
}

/// `frame` at `size` pixels.
pub fn framed(frame: Frame, size: [usize; 2]) -> ColorImage {
    static SCENES: OnceLock<Vec<Scene>> = OnceLock::new();
    match SCENES.get_or_init(lcc_scenes::demo_library).get(frame.scene) {
        Some(s) => shoot(s, size, frame),
        None => ColorImage::filled(size, Color32::BLACK),
    }
}

/// The small preview a camera puts in its file, enlarged to `size` until the better one is there.
pub fn preview(frame: Frame, size: [usize; 2], scale: usize) -> ColorImage {
    let small = size.map(|n| n.div_ceil(scale.max(1)).max(2));
    let from = framed(frame, small);
    let at = |x: usize, y: usize| from.pixels.get(y.min(small[1] - 1) * small[0] + x.min(small[0] - 1)).copied().unwrap_or(Color32::BLACK);
    each(size, |u, v, _| {
        let (x, y) = ((u * small[0] as f32 - 0.5).max(0.0), (v * small[1] as f32 - 0.5).max(0.0));
        let (i, j) = (x as usize, y as usize);
        let row = |j| at(i, j).lerp_to_gamma(at(i + 1, j), x.fract());
        row(j).lerp_to_gamma(row(j + 1), y.fract())
    })
}

/// `scene` at `size` pixels, ready for an sRGB screen. A frame of another shape shows the middle.
fn develop(scene: &Scene, size: [usize; 2]) -> ColorImage {
    shoot(scene, size, Frame { scene: 0, zoom: 1.0, x: 0.0, light: 1.0 })
}

fn shoot(scene: &Scene, size: [usize; 2], frame: Frame) -> ColorImage {
    let [w, h] = size;
    let (tw, th) = ((w as f32 * frame.zoom).round(), (h as f32 * frame.zoom).round());
    let (want, has) = (tw / th.max(1.0), scene.aspect());
    let (fw, fh) = if has >= want { ((th * has).round() as usize, th as usize) } else { (tw as usize, (tw / has).round() as usize) };
    let (fw, fh) = (fw.max(w), fh.max(h));
    let full = scene.render(fw, fh);
    let (x0, y0) = (((fw - w) as f32 * (0.5 + frame.x.clamp(-1.0, 1.0) / 2.0)) as usize, (fh - h) / 2);
    let light = |c: &[f32; 3]| screen(c.map(|v| v * frame.light));
    let pixels = (0..w * h).map(|i| full.data.get((y0 + i / w) * fw + x0 + i % w).map_or(Color32::BLACK, light)).collect();
    ColorImage::new(size, pixels)
}

/// Linear Rec. 2020 light to an sRGB pixel, with a soft shoulder for the highlights.
fn screen([r, g, b]: [f32; 3]) -> Color32 {
    let linear = [1.6605 * r - 0.5876 * g - 0.0728 * b, -0.1246 * r + 1.1329 * g - 0.0083 * b, -0.0182 * r - 0.1006 * g + 1.1187 * b];
    let [r, g, b] = linear.map(|v| {
        let v = 1.0 - (-1.35 * v.max(0.0)).exp();
        let v = if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (v * 255.0).round() as u8
    });
    Color32::from_rgb(r, g, b)
}
