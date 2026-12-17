//! Import: the settings at the right, and the bar under the photos that counts and starts.

use egui::{Align, Rect, Ui, pos2, vec2};

use crate::icons::Icon;
use crate::kit::{CHOSEN, Kit, Log, Mark, OFF, PLAIN, Text};
use crate::library::pick;
use crate::panel::Panel;
use crate::style::{State, Style};

pub const SETTINGS: &[(&str, State)] = &[("rename", State::Focused), ("Metadata", State::Hover), ("transfer:1", State::Hover)];

/// Words that explain the row above them.
fn help(p: &mut Panel<'_>, text: &str) {
    let g = p.k.s.grid;
    let room = Rect::from_min_size(pos2(p.x + g.control_x(), p.y), vec2(g.control_w, 2.0 * g.leading));
    let dim = p.k.dim();
    p.y = p.k.paragraph(room, dim, text).0 + g.step + g.line;
}

/// Tick boxes in the tall rows of the Import settings.
fn choice(p: &mut Panel<'_>, id: &str, text: &str, mut on: bool) {
    let g = p.k.s.grid;
    let left = p.x + g.control_x();
    let y = p.y + g.choice_row / 2.0 - g.line / 2.0;
    p.k.tick(left, y, id, text, false, &mut on, PLAIN);
    p.y += g.choice_row;
}

pub fn settings(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let mut p = Panel::new(ui, s, log, SETTINGS);
    let names = p.x + g.control_x();
    let bar = Rect::from_min_size(pos2(p.left(), p.y), vec2(p.right() - p.left(), g.header_h));
    let title = Text { size: s.text.title, ..p.k.body() };
    p.k.text(bar, Align::Min, bar.center().y, title, "Import Settings");
    p.y += g.header_h + g.step;
    let key = g.control_w / 4.0;

    let card = p.card(Some(("Import Preset", names)));
    pick(&mut p, "Preset", "Wedding Cards", PLAIN);
    p.label("Save as");
    let r = p.control(0.0, 3.0 * key - g.step);
    p.k.field(r, "presetName", "Preset name", true, PLAIN);
    let r = p.control(3.0 * key, key);
    p.k.key(r, "presetSave", Mark::Text("Save"), OFF);
    p.next();
    p.last();
    p.end(&card);

    let card = p.card(Some(("How", names)));
    p.label("Transfer");
    let r = p.control(0.0, g.control_w);
    p.k.segments(r, "transfer", &[Mark::Text("Copy"), Mark::Text("Move"), Mark::Text("Add in place")], Some(0), true);
    p.next();
    help(&mut p, "The files are copied; the originals stay where they are.");
    p.label("Into");
    let r = p.control(0.0, 3.0 * key - g.step);
    p.k.dropdown(r, "into", "E:\\Photos\\2026\\Weddings", PLAIN);
    let r = p.control(3.0 * key, key);
    p.k.key(r, "intoChoose", Mark::Text("Choose…"), PLAIN);
    p.next();
    pick(&mut p, "Folders", "By day", PLAIN);
    p.label("Rename");
    let r = p.control(0.0, 3.0 * key - g.step);
    p.k.field(r, "rename", "HW_{seq:4}", false, PLAIN);
    let r = p.control(3.0 * key, key);
    p.k.key(r, "renameTags", Mark::Text("Tags"), PLAIN);
    p.next();
    help(&mut p, "Example: 2026-06-20 \\ HW_0412.CR3");
    choice(&mut p, "dng", "Raws as DNG", false);
    choice(&mut p, "skipDuplicates", "Skip Suspected Duplicates", true);
    p.end(&card);

    let card = p.card(Some(("Apply", names)));
    for (i, name) in ["Soft Evening", "Clean Skin"].into_iter().enumerate() {
        if i == 0 {
            p.label("Presets");
        }
        let r = p.control(0.0, g.control_w);
        let t = p.k.body();
        let room = r.shrink2(vec2(g.pad, 0.0));
        p.k.text(room, Align::Min, r.center().y, t, &format!("{}. {name}", i + 1));
        let keys = [(Icon::ChevronUp, "Apply earlier"), (Icon::ChevronDown, "Apply later"), (Icon::Close, "Remove from the list")];
        let w = keys.len() as f32 * g.control_h;
        let at = Rect::from_min_size(pos2(r.right() - w, r.top()), vec2(w, g.control_h));
        p.k.tools(at, &format!("stack:{i}"), &keys, None);
        p.next();
    }
    let r = p.control(0.0, 2.0 * key - g.step);
    p.k.dropdown(r, "addPreset", "Add another preset…", PLAIN);
    let r = p.control(2.0 * key, 2.0 * key);
    p.k.key(r, "managePresets", Mark::Text("Manage Presets…"), PLAIN);
    p.next();
    pick(&mut p, "Camera Profile", "Automatic", PLAIN);
    pick(&mut p, "Metadata", "Northlight Studio", PLAIN);
    p.label("Keywords");
    let r = p.control(0.0, g.control_w);
    p.k.field(r, "keywords", "Wedding, Harbour", false, PLAIN);
    p.next();
    pick(&mut p, "Collection", "Harbour Wedding", PLAIN);
    p.last();
    p.end(&card);

    let card = p.card(Some(("After the Import", names)));
    p.label("Previews");
    let r = p.control(0.0, g.control_w);
    p.k.segments(r, "previews", &[Mark::Text("None"), Mark::Text("Standard"), Mark::Text("1:1")], Some(1), true);
    p.next();
    help(&mut p, "Built in the background once the photos are in, starting with the one on screen.");
    p.last();
    p.end(&card);
    p.y
}

pub const BAR: &[(&str, State)] = &[("uncheckAll", State::Hover)];
/// The window's width without the left and the right column.
pub const BAR_W: f32 = 1842.0;

pub fn bar(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let area = ui.max_rect();
    let mut k = Kit { s, ui, log, shown: BAR };
    let bar = Rect::from_min_size(area.min, vec2(area.width(), g.footer_h));
    k.bar(bar);
    let mut line = k.line(bar, g.footer_key);
    let (body, dim) = (k.body(), k.dim());

    let each = 2.0 * g.number_w;
    let r = line.take(3.0 * (each + g.gutter));
    let counts = [Mark::Text("All 412"), Mark::Text("New 398"), Mark::Text("Duplicates 14")];
    k.segments(r, "importFilter", &counts, Some(1), true);
    line.part();
    for (id, name) in [("checkAll", "Check All"), ("uncheckAll", "Uncheck All")] {
        let r = line.take(each);
        k.key(r, id, Mark::Text(name), PLAIN);
    }
    line.left += g.step;
    k.word(&mut line, dim, "286 of 398 selected");
    line.part();
    k.word(&mut line, body, "File types");
    for (name, is) in [("CR3 380", CHOSEN), ("DNG 12", CHOSEN), ("JPG 20", PLAIN)] {
        let r = line.take(each - g.gutter);
        k.key(r, name, Mark::Text(name), is);
    }
    line.part();
    let mut on = true;
    k.tick(line.left, line.y, "subfolders", "Include subfolders", false, &mut on, PLAIN);

    let r = line.back(4.0 * g.number_w);
    k.go(r, "import", "Import 286 Photos", PLAIN);
    bar.bottom()
}
