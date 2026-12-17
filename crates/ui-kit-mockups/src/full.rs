//! The whole design, one picture after another, all in the approved style.

use egui::{Color32, ColorImage, Ui};

use crate::kit::Log;
use crate::style::{self, Style};
use crate::{film, frame, incoming, left, library, masks, remove, render, sheets};

/// One picture of the design.
pub struct Screen {
    pub file: &'static str,
    pub style: &'static Style,
    pub width: f32,
    /// Draws it and returns where it ends.
    pub draw: fn(&mut Ui, &Style, &mut Log) -> f32,
}

/// The right column, and the left one.
const RIGHT: f32 = 450.0;
const LEFT: f32 = 268.0;
/// Room enough for the tallest screen while it is measured.
const TALL: f32 = 2400.0;

const fn screen(file: &'static str, style: &'static Style, width: f32, draw: fn(&mut Ui, &Style, &mut Log) -> f32) -> Screen {
    Screen { file, style, width, draw }
}

pub const ALL: &[Screen] = &[
    screen("22-parts-1", &style::APPROVED, sheets::CONTROLS_W, sheets::controls),
    screen("22-parts-2", &style::APPROVED, sheets::SLIDERS_W, sheets::sliders),
    screen("22-parts-3", &style::APPROVED, sheets::LISTS_W, sheets::lists),
    screen("2-import-left", &style::SIDE, LEFT, left::import),
    screen("3-library-left", &style::SIDE, LEFT, left::library),
    screen("4-develop-left", &style::SIDE, LEFT, left::develop),
    screen("5-masks-panel", &style::APPROVED, RIGHT, masks::panel),
    screen("6-mask-brush", &style::APPROVED, RIGHT, masks::brush),
    screen("7-masks-on-photo-overlay-off", &style::APPROVED, masks::PHOTO[0], |ui, s, log| masks::on_photo(ui, s, log, false)),
    screen("7-masks-on-photo-overlay-on", &style::APPROVED, masks::PHOTO[0], |ui, s, log| masks::on_photo(ui, s, log, true)),
    screen("8-remove-panel", &style::APPROVED, RIGHT, remove::show),
    screen("9-library-grid", &style::APPROVED, library::GRID_W, library::grid),
    screen("10-library-right", &style::FORM, RIGHT, library::right),
    screen("11-import-right", &style::FORM, RIGHT, incoming::settings),
    screen("11-import-bottom-bar", &style::APPROVED, incoming::BAR_W, incoming::bar),
    screen("12-window-frame", &style::APPROVED, frame::SIZE[0], frame::show),
    screen("12a-filmstrip-develop", &style::APPROVED, film::DEVELOP_W, film::develop),
    screen("12b-filmstrip-sizes", &style::APPROVED, film::SIZES_W, film::sizes),
    screen("12c-filmstrip-cells", &style::APPROVED, film::CELLS_W, film::conditions),
    screen("12d-filmstrip-flags", &style::APPROVED, film::FLAGS_W, film::flags),
];

impl Screen {
    /// How big it is: as high as what is in it.
    pub fn size(&self) -> [f32; 2] {
        let mut bottom = 0.0;
        render::picture(self.style, [self.width, TALL], 1.0, |ui| bottom = (self.draw)(ui, self.style, &mut Log::default()));
        [self.width, bottom]
    }

    pub fn picture(&self, size: [f32; 2], scale: f32) -> (ColorImage, Log) {
        let mut log = Log::default();
        let side = ((size[0] * scale).ceil() as usize).max(render::TEXTURE);
        let image = render::picture_of(self.style, size, scale, side, |ui| {
            log = Log::default();
            (self.draw)(ui, self.style, &mut log);
        });
        (image, log)
    }
}

/// How much bigger the second row of [`icon_target`] is.
const CLOSE: usize = 8;

/// The target in four states: at real size, and every pixel of it 8 times as big below.
pub fn icon_target() -> ColorImage {
    let s = &style::APPROVED;
    let size = sheets::TARGET_SIZE;
    let small = render::picture(s, size, 1.0, |ui| sheets::target(ui, s, &mut Log::default(), false));
    let words = render::picture(s, [size[0] * CLOSE as f32, 2.0 * size[1]], 1.0, |ui| sheets::target(ui, s, &mut Log::default(), true));
    let [w, h] = small.size;
    let width = w * CLOSE;
    let mut pixels = words.pixels.clone();
    for y in 0..h * CLOSE {
        pixels.extend((0..width).map(|x| small.pixels.get(y / CLOSE * w + x / CLOSE).copied().unwrap_or(Color32::BLACK)));
    }
    ColorImage::new([width, words.size[1] + h * CLOSE], pixels)
}
