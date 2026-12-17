//! The Export popup, over the Library.

use egui::{Align, Pos2, Rect, Ui, UiBuilder, pos2, vec2};

use crate::forms::{Foot, Part};
use crate::icons::Icon;
use crate::kit::{CHOSEN, Is, Kit, Log, Mark, PLAIN, Slider, Text};
use crate::panel::Panel;
use crate::pieces::Row;
use crate::style::{self, State, Style, Track};
use crate::{library, paint};

const G: style::Grid = style::EXPORT.grid;
const FORM_W: f32 = 2.0 * G.margin + G.label_w + G.gutter + G.control_w;
const L: style::Grid = style::EXPORT_LIST.grid;
const LIST_W: f32 = 2.0 * L.margin + L.label_w + L.gutter + L.control_w;
const WINDOW_W: f32 = LIST_W + FORM_W + 2.0 * G.line;
pub const W: f32 = library::GRID_W;

const QUALITY: &[Slider] = &[Slider {
    id: "quality",
    label: "Quality",
    min: 0.0,
    max: 100.0,
    reset: 90.0,
    rest: Some(90.0),
    decimals: 0,
    signed: false,
    log: false,
    track: Track::Plain,
}];

const SHOWN: &[(&str, State)] = &[("couple", State::Focused), ("export:Album picks", State::Hover), ("Update Preset", State::Hover)];

/// A preset or a group of them: how deep, open, ticked for this export, its name.
type Entry = (u8, Option<bool>, Option<bool>, &'static str, Is);
const PRESETS: [Entry; 10] = [
    (0, None, None, "Last export", PLAIN),
    (0, Some(true), None, "Weddings", PLAIN),
    (1, None, Some(true), LOADED, CHOSEN),
    (1, None, Some(true), "Web copies", PLAIN),
    (1, None, Some(false), "Album picks", PLAIN),
    (1, None, Some(false), "Sneak peek", PLAIN),
    (0, Some(false), None, "Social media", PLAIN),
    (0, Some(false), None, "Full size", PLAIN),
    (0, Some(false), None, "Web and social", PLAIN),
    (0, Some(false), None, "Originals", PLAIN),
];
const LOADED: &str = "Client full size";

/// Export's rows stand a little further apart than a panel's, as Lightroom's do.
fn next(p: &mut Panel<'_>) {
    p.next();
    p.y += p.k.s.grid.step;
}

fn end(p: &mut Panel<'_>, card: &crate::panel::Card) {
    p.last();
    p.y -= p.k.s.grid.step;
    p.end(card);
}

fn choose(p: &mut Panel<'_>, label: &str, text: &str) {
    library::pick(p, label, text, PLAIN);
    p.y += p.k.s.grid.step;
}

pub fn show(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let area = ui.max_rect();
    let mut behind = ui.new_child(UiBuilder::new().id_salt("behind").max_rect(area));
    library::grid(&mut behind, &style::APPROVED, &mut Log::default());
    let mut k = Kit { s, ui, log, shown: SHOWN };
    k.p().add(paint::block(k.p(), area, s.behind));
    let at = pos2((area.center().x - WINDOW_W / 2.0).floor(), area.top() + 3.0 * g.gutter);
    let window = k.open_window(at, WINDOW_W, "Export 412 Photos");
    // in the title bar, left of the cross
    let w = 2.0 * g.number_w;
    let preview =
        Rect::from_min_size(pos2(at.x + WINDOW_W - 3.0 * g.gutter - w, at.y + g.line + (g.header_h - g.control_h) / 2.0), vec2(w, g.control_h));
    k.key(preview, "Preview", Mark::Text("Preview"), PLAIN);

    let bottom = form(&mut k, pos2(at.x + g.line + LIST_W, window.top + g.pad));
    presets(&mut k, pos2(at.x + g.line, window.top + g.pad), bottom);

    // how many files, and where they go
    let y = bottom + g.gutter;
    let (body, dim) = (k.body(), k.dim());
    for (i, (t, words)) in [(body, "824 JPEGs into W:\\Weddings\\2026\\Smith-Jones"), (dim, "Using both graphics cards")].into_iter().enumerate() {
        let line = Rect::from_min_size(pos2(at.x + g.gutter, y - g.line + i as f32 * g.leading), vec2(FORM_W, g.leading));
        k.text(line, Align::Min, line.center().y, t, words);
    }
    let foot = Foot { keys: &[("Cancel", PLAIN)], go: Some(("Export 412 × 2", PLAIN)), apart: None };
    k.close_window(&window, y, "export", &foot).bottom() + 3.0 * g.gutter
}

/// The presets in their groups, and the two keys that add to them.
fn presets(k: &mut Kit<'_>, at: Pos2, bottom: f32) {
    let g = k.s.grid;
    let mut p = Panel::at(&mut *k.ui, &style::EXPORT_LIST, &mut *k.log, SHOWN, at + vec2(0.0, g.step));
    let card = p.card(Some(("Presets", at.x + g.margin + g.tick + g.step)));
    for (depth, fold, ticked, name, is) in PRESETS {
        let tick = ticked.map(|on| on.then_some(Icon::Check));
        let y = p.y + p.k.s.grid.list_row / 2.0;
        p.row(&format!("export:{name}"), &Row { depth, fold, tick, name, ..Row::default() }, is);
        if name == LOADED {
            p.k.dot(pos2(p.right() - g.tick / 2.0, y), p.k.s.ink);
        }
    }
    // the card reaches down to its keys
    p.y = bottom - g.pad - g.footer_key;
    let w = (p.width() - 2.0 * g.margin - g.step) / 2.0;
    let x = p.left();
    for (i, name) in ["New Preset", "New Group"].into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(x + i as f32 * (w + g.step), p.y), vec2(w, g.footer_key));
        // the keys keep the size every key has
        let mut k = Kit { s: &style::SIDE, ui: &mut *p.k.ui, log: &mut *p.k.log, shown: SHOWN };
        k.key(r, name, Mark::Both(Icon::Plus, name), PLAIN);
    }
    p.y += g.footer_key + g.step;
    p.end(&card);
}

/// The settings of the loaded preset.
fn form(k: &mut Kit<'_>, at: Pos2) -> f32 {
    let g = k.s.grid;
    let mut p = Panel::at(&mut *k.ui, &style::EXPORT, &mut *k.log, SHOWN, at);
    let r = p.whole();
    let title = Text { size: p.k.s.text.title, ..p.k.strong() };
    let name = p.k.text(r, Align::Min, r.center().y, title, LOADED).right();
    let dot = pos2((name + g.gutter).round(), r.center().y);
    p.k.dot(dot, p.k.s.ink);
    let dim = p.k.dim();
    p.k.text(r.with_min_x(dot.x + g.pad), Align::Min, r.center().y, dim, "Changed");
    let w = 3.0 * g.number_w;
    p.k.key(r.with_min_x(r.right() - w), "Update Preset", Mark::Text("Update Preset"), PLAIN);
    p.y += g.control_h + g.pad;

    let part = g.control_w / 4.0;
    p.section("Save to", true, &[]);
    let card = p.card(None);
    p.y += g.step;
    choose(&mut p, "Save in", "This folder");
    p.label("Folder");
    let r = p.control(0.0, 3.0 * part - g.step);
    p.k.field(r, "folder", "W:\\Weddings\\2026\\Smith-Jones", false, PLAIN);
    let r = p.control(3.0 * part, part);
    p.k.key(r, "folderChoose", Mark::Text("Choose…"), PLAIN);
    next(&mut p);
    p.choice("rememberFolder", "Remember this folder in the preset", false, PLAIN);
    p.y += g.step;
    p.label("Subfolder");
    let r = p.control(0.0, g.control_w);
    p.k.field(r, "subfolder", "Final", false, PLAIN);
    next(&mut p);
    p.either("exists", "If the file is there", &["Keep both", "Replace it", "Skip it"], 0);
    p.y += g.step;
    end(&mut p, &card);

    p.section("File name", true, &[]);
    let card = p.card(None);
    p.y += g.step;
    choose(&mut p, "Name preset", "Couple and number");
    p.label("Name");
    let r = p.control(0.0, 3.0 * part - g.step);
    p.k.blocks(r, "name", &[Part::Block("Couple"), Part::Word("-"), Part::Block("001")], PLAIN);
    let r = p.control(3.0 * part, part);
    p.k.dropdown(r, "nameAdd", "Add", PLAIN);
    next(&mut p);
    p.label("Couple");
    let r = p.control(0.0, 3.0 * part - g.step);
    p.k.field(r, "couple", "Smith-Jones", false, PLAIN);
    next(&mut p);
    p.label("Start at");
    let r = p.control(0.0, part);
    p.k.field(r, "start", "1", false, PLAIN);
    let first = p.control(part + g.gutter, g.control_w - part - g.gutter);
    p.k.text(first, Align::Min, first.center().y, dim, "First file: Smith-Jones-001.jpg");
    next(&mut p);
    end(&mut p, &card);

    p.section("File type", true, &[]);
    let card = p.card(None);
    p.y += g.step;
    choose(&mut p, "Type", "JPEG");
    p.values.insert("quality", 85.0);
    p.sliders(&[QUALITY]);
    p.y += g.pad;
    choose(&mut p, "Color", "sRGB (web, phones, clients)");
    p.more("File size limit, HDR");
    p.y += g.step;
    end(&mut p, &card);

    p.summary("Size and sharpening", "Full size, no sharpening");
    p.summary("Watermark", "Off");
    p.summary("Photo info", "Everything included");
    p.y + g.step
}
