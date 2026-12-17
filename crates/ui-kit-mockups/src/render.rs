//! Runs a screen in egui without a window and turns it into a picture.

use std::path::Path;

use egui::{Color32, ColorImage, RawInput, Rect, Ui, pos2, vec2};

use crate::kit;
use crate::softpaint::{self, TextureStore};
use crate::style::Style;

/// Draws `screen` at `size` points and `scale` pixels per point.
pub fn picture(s: &Style, size: [f32; 2], scale: f32, screen: impl FnMut(&mut Ui)) -> ColorImage {
    picture_of(s, size, scale, TEXTURE, screen)
}

/// The widest texture a picture without photos needs, which is egui's own limit.
pub const TEXTURE: usize = 2048;

/// [`picture`] for a screen whose photos are up to `side` pixels wide.
pub fn picture_of(s: &Style, size: [f32; 2], scale: f32, side: usize, mut screen: impl FnMut(&mut Ui)) -> ColorImage {
    let ctx = egui::Context::default();
    kit::install(&ctx, s);
    let mut textures = TextureStore::default();
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(size[0], size[1]));
    let mut last = None;
    // the first frame loads the fonts, the second one is laid out with them
    for _ in 0..3 {
        let mut raw = RawInput { screen_rect: Some(rect), max_texture_side: Some(side), ..Default::default() };
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
        let mut out = ctx.run_ui(raw, &mut screen);
        textures.apply(std::mem::take(&mut out.textures_delta));
        last = Some((out.shapes, out.pixels_per_point));
    }
    let Some((shapes, scale)) = last else { return ColorImage::new([0, 0], Vec::new()) };
    let px = [(size[0] * scale).round() as usize, (size[1] * scale).round() as usize];
    softpaint::paint(&ctx.tessellate(shapes, scale), &textures, px, scale, Color32::BLACK)
}

pub fn save(path: &Path, image: &ColorImage) -> Result<(), Box<dyn std::error::Error>> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut png = png::Encoder::new(file, u32::try_from(image.size[0])?, u32::try_from(image.size[1])?);
    png.set_color(png::ColorType::Rgb);
    png.set_depth(png::BitDepth::Eight);
    let rgb: Vec<u8> = image.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
    png.write_header()?.write_image_data(&rgb)?;
    Ok(())
}
