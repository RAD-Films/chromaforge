//! Small dialogs: Create Preset, the settings to copy, and the question before a photo goes.

use egui::{Align, Rect, Ui, pos2, vec2};

use crate::forms::Foot;
use crate::icons::Icon;
use crate::kit::{Kit, Log, Mark, PLAIN, Text};
use crate::paint;
use crate::panel::Panel;
use crate::pieces::Row;
use crate::style::{self, State, Style};

const G: style::Grid = style::APPROVED.grid;
const FORM_W: f32 = 2.0 * G.margin + G.label_w + G.gutter + G.control_w;
const WINDOW_W: f32 = FORM_W + 2.0 * G.pad;
pub const W: f32 = WINDOW_W + 2.0 * G.margin;

/// The settings a preset or a copy can hold, in the panels' order, and the single ones in a group.
const SETTINGS: [(&str, &[&str]); 23] = [
    ("Profile", &[]),
    ("Treatment", &[]),
    ("White Balance", &[]),
    ("Light", &["Exposure", "Contrast", "Highlights", "Shadows", "Whites", "Blacks", "HDR Output"]),
    ("Tone Curve", &["Point Curve", "Refine Saturation"]),
    ("Color", &["Vibrance", "Saturation"]),
    ("Color Mixer", &["Color Mixer", "B&W Mix", "Point Color"]),
    ("Color Grading", &[]),
    ("Primaries", &[]),
    ("Effects", &["Texture", "Clarity", "Dehaze"]),
    ("Vignette", &[]),
    ("Grain", &[]),
    ("Detail", &["Sharpening", "Noise Reduction", "Color Noise Reduction", "AI Denoise and Enhance"]),
    ("Optics", &["Lens Profile Corrections"]),
    ("Geometry", &["Upright", "Constrain Crop"]),
    ("Crop", &["Crop and Straighten", "Rotation and Flip"]),
    ("Masking", &[]),
    ("Remove", &[]),
    ("Red Eye", &[]),
    ("Lens Blur", &[]),
    ("Calibration", &[]),
    ("Plug-in Filters", &[]),
    ("Retouch", &[]),
];

/// The tree of tick boxes in two columns: `open` shows its single settings, `off` are the ones without a tick.
fn tree(p: &mut Panel<'_>, open: &str, off: &[&str]) {
    let g = p.k.s.grid;
    let names = p.x + g.margin + g.tick + g.step;
    let card = p.card(Some(("Settings to include", names)));
    let top = p.y;
    let half = SETTINGS.len().div_ceil(2);
    let w = p.width() / 2.0;
    let mut low = top;
    for (column, groups) in SETTINGS.chunks(half).enumerate() {
        let x = p.x + w * column as f32;
        let mut y = top;
        for (name, single) in groups {
            let ticked = |n: &str| !off.contains(&n);
            let all = single.iter().filter(|n| ticked(n)).count();
            let mark = match (ticked(name), all == single.len()) {
                (false, _) => None,
                (true, true) => Some(Icon::Check),
                (true, false) => Some(Icon::Minus),
            };
            let fold = (!single.is_empty()).then_some(*name == open);
            p.k.row([x, y], [w, g.list_row], &format!("include:{name}"), &Row { fold, tick: Some(mark), name, ..Row::default() }, PLAIN);
            y += g.list_row;
            for one in single.iter().filter(|_| *name == open) {
                let tick = Some(ticked(one).then_some(Icon::Check));
                p.k.row([x, y], [w, g.list_row], &format!("single:{one}"), &Row { depth: 1, tick, name: one, ..Row::default() }, PLAIN);
                y += g.list_row;
            }
        }
        low = low.max(y);
    }
    p.y = low + g.pad;
    let key = 2.0 * g.number_w;
    for (i, name) in ["Check All", "Check None"].into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(p.left() + i as f32 * (key + g.step), p.y), vec2(key, g.control_h));
        p.k.key(r, name, Mark::Text(name), PLAIN);
    }
    let words = p.whole().with_min_x(p.left() + 2.0 * (key + g.step) + g.pad);
    let dim = p.k.dim();
    p.k.text(words, Align::Min, words.center().y, dim, "Open a group to pick single settings.");
    p.next();
    p.last();
    p.end(&card);
}

fn dialog(ui: &mut Ui, s: &Style, log: &mut Log, shown: &[(&str, State)], title: &str, go: &str, fill: impl FnOnce(&mut Panel<'_>)) -> f32 {
    let g = s.grid;
    let area = ui.max_rect();
    let mut k = Kit { s, ui, log, shown };
    k.p().add(paint::block(k.p(), area, s.canvas));
    let at = area.min + vec2(g.margin, g.margin);
    let window = k.open_window(at, WINDOW_W, title);
    let mut p = Panel::at(&mut *k.ui, s, &mut *k.log, shown, pos2(at.x + g.pad, window.top + g.gutter));
    fill(&mut p);
    let low = p.y - g.divide + g.step + g.gutter;
    let foot = Foot { keys: &[("Cancel", PLAIN)], go: Some((go, PLAIN)), apart: None };
    k.close_window(&window, low, "dialog", &foot).bottom() + g.margin
}

pub fn create(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let shown = [("presetName", State::Focused), ("include:Grain", State::Hover)];
    dialog(ui, s, log, &shown, "Create Preset", "Create", |p| {
        let w = p.k.s.grid.control_w;
        let card = p.card(None);
        p.y += p.k.s.grid.step;
        p.label("Name");
        let r = p.control(0.0, w);
        p.k.field(r, "presetName", "Garden Light", false, PLAIN);
        p.next();
        crate::library::pick(p, "Group", "Weddings", PLAIN);
        p.end(&card);
        tree(p, "Light", &["Exposure", "Crop", "Masking", "Remove", "Red Eye", "Lens Blur", "Plug-in Filters"]);
    })
}

pub fn copy(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let shown = [("include:White Balance", State::Hover), ("single:AI Denoise and Enhance", State::Focused)];
    dialog(ui, s, log, &shown, "Choose Edit Settings to Copy", "Copy", |p| {
        tree(p, "Detail", &["AI Denoise and Enhance", "Crop", "Masking", "Remove", "Red Eye"]);
    })
}

/// The question before a photo goes, with a file name that needs two lines.
pub fn delete(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let area = ui.max_rect();
    let mut k = Kit { s, ui, log, shown: &[] };
    k.p().add(paint::block(k.p(), area, s.canvas));
    let at = area.min + vec2(g.margin, g.margin);
    let window = k.open_window(at, WINDOW_W, "Delete Photos");
    let room = Rect::from_min_size(pos2(at.x + g.gutter, window.top + g.gutter), vec2(WINDOW_W - 2.0 * g.gutter, g.leading));
    let (body, dim) = (k.body(), k.dim());
    let mut y = room.top();
    for (t, gap, words) in [
        (body, g.pad, "Delete this photo from disk, or only remove it from the catalog?"),
        (
            Text { strong: true, ..body },
            g.pad,
            "HW_0412 Harbour Wedding, First Look on the Pier with Both Families, Panorama of 7, Print Version for the Album 2.tif",
        ),
        (dim, 0.0, "Delete from Disk moves 1 file to the system trash."),
        (dim, g.gutter, "Remove from Catalog keeps the file on disk and moves the photo to Recently Deleted."),
    ] {
        y = k.paragraph(room.translate(vec2(0.0, y - room.top())), t, words).0 + gap;
    }
    let foot = Foot { apart: Some(("Delete from Disk", PLAIN)), keys: &[("Cancel", PLAIN)], go: Some(("Remove from Catalog", PLAIN)) };
    k.close_window(&window, y, "delete", &foot).bottom() + g.margin
}
