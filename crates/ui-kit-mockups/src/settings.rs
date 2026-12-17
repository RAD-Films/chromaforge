//! Settings: the window with its pages under one row of tabs, the Performance page and the Controls page.

use egui::{Align, Rect, Ui, pos2, vec2};

use crate::forms::{Column, Foot, Window};
use crate::icons::Icon;
use crate::kit::{CHOSEN, Is, Kit, Log, Mark, OFF, PLAIN};
use crate::library::pick;
use crate::paint;
use crate::panel::Panel;
use crate::pieces::Row;
use crate::style::{self, State, Style};

/// The pages, in the app's own order.
const PAGES: [&str; 16] = [
    "General",
    "Import",
    "Folders",
    "Performance",
    "Display",
    "Interface",
    "Slideshow",
    "Faces",
    "Profiles",
    "AI Denoise",
    "AI Models",
    "Generative Fill",
    "Shortcuts",
    "Controls",
    "Connections",
    "Sync",
];

const G: style::Grid = style::PREFS.grid;
/// One column of a page.
const COLUMN: f32 = G.margin + G.label_w + G.gutter + G.control_w + G.margin;
const WINDOW_W: f32 = 2.0 * COLUMN + 2.0 * G.pad;
/// The window, and the room its shadow takes.
pub const W: f32 = WINDOW_W + 2.0 * G.margin;

/// A page being filled: its window, and the card under the tabs.
struct Page {
    window: Window,
    place: egui::layers::ShapeIdx,
    card: Rect,
    /// Where its first row starts.
    top: f32,
}

fn open(k: &mut Kit<'_>, chosen: usize) -> Page {
    let g = k.s.grid;
    let area = k.ui.max_rect();
    k.p().add(paint::block(k.p(), area, k.s.canvas));
    let at = area.min + vec2(g.margin, g.margin);
    let window = k.open_window(at, WINDOW_W, "Settings");
    let top = window.top + g.pad + g.control_h;
    let card = Rect::from_min_max(pos2(at.x + g.pad, top), pos2(at.x + WINDOW_W - g.pad, top));
    let place = k.under();
    k.named_tabs([card.left(), card.right()], top, "page", &PAGES, chosen);
    Page { window, place, card, top: top + g.pad + g.line }
}

fn close(k: &mut Kit<'_>, page: &Page, bottom: f32) -> f32 {
    let g = k.s.grid;
    k.sink(page.place, page.card.with_max_y(bottom), true);
    let foot = Foot { go: Some(("Close", PLAIN)), ..Foot::default() };
    k.close_window(&page.window, bottom + g.gutter, "settings", &foot).bottom() + g.margin
}

const PERFORMANCE: &[(&str, State)] = &[("cacheCustom", State::Focused), ("cacheClear", State::Hover), ("prepPreviews:Library", State::Focused)];

/// What is made ready ahead of time, for one place in the app.
fn ahead(p: &mut Panel<'_>, name: &str, all: bool, photos: usize, eyes: usize, which: &str) {
    let names = p.x + p.k.s.grid.control_x();
    let card = p.card(Some((name, names)));
    p.label("Previews");
    p.choice(&format!("prepPreviews:{name}"), "Build previews for every photo in view", all, PLAIN);
    p.either(&format!("ahead:{name}"), "Photos ahead", &["Off", "3", "5", "10", "20"], photos);
    p.either(&format!("eyes:{name}"), "Eye focus ahead", &["Off", "3", "5", "8", "10", "20"], eyes);
    p.label("Which photos");
    let r = p.control(0.0, p.k.s.grid.control_w);
    p.k.dropdown(r, &format!("which:{name}"), which, PLAIN);
    p.next();
    p.last();
    p.end(&card);
}

pub fn performance(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let mut k = Kit { s, ui, log, shown: &[("page:4", State::Hover)] };
    let page = open(&mut k, 3);
    let left = page.card.left();

    let mut p = Panel::at(&mut *k.ui, s, &mut *k.log, PERFORMANCE, pos2(left, page.top + g.step));
    let names = p.x + g.control_x();
    let card = p.card(Some(("Rendering", names)));
    p.choice("flicker", "Prevent G-SYNC/FreeSync flicker (applies at next launch)", false, PLAIN);
    p.choice("gpu", "Use the GPU for rendering", true, PLAIN);
    p.either("graphics", "Graphics interface", &["Automatic", "DirectX 12", "Vulkan"], 0);
    p.help("Applies at next launch. Vulkan starts faster on some computers.");
    p.choice("hdr", "HDR display where the screen supports it (applies at next launch)", true, PLAIN);
    p.help("GPU: Aurora Studio 16 GB");
    pick(&mut p, "Preview size", "Automatic", PLAIN);
    p.help("Automatic matches the size on screen. A smaller size is faster.");
    p.choice("quality", "High quality adjustment previews", true, PLAIN);
    pick(&mut p, "Memory for caches", "Automatic (16 GB)", PLAIN);
    p.last();
    p.end(&card);

    let card = p.card(Some(("Thumbnail cache", names)));
    let part = g.control_w / 4.0;
    p.label("Size limit");
    let r = p.control(0.0, 2.0 * part - g.step);
    p.k.dropdown(r, "cacheSize", "Custom…", PLAIN);
    let r = p.control(2.0 * part, part - g.step);
    p.k.field(r, "cacheCustom", "24", false, PLAIN);
    let r = p.control(3.0 * part, part);
    let t = p.k.body();
    p.k.text(r, Align::Min, r.center().y, t, "GB");
    p.next();
    p.label("In use");
    let r = p.control(0.0, 2.0 * part - g.step);
    p.k.text(r.with_min_x(r.left() + g.pad), Align::Min, r.center().y, t, "6.2 GB");
    let r = p.control(2.0 * part, 2.0 * part);
    p.k.key(r, "cacheClear", Mark::Text("Clear Cache"), PLAIN);
    p.next();
    p.last();
    p.end(&card);

    let card = p.card(Some(("Prepare photos in the background", names)));
    p.choice("prepOwn", "Use different settings for this catalog", true, PLAIN);
    p.help("The next photos are ready before you reach them.");
    p.last();
    p.end(&card);
    ahead(&mut p, "Culling (a folder before import)", true, 3, 2, "Every photo");
    let first = p.y;

    let mut p = Panel::at(&mut *k.ui, s, &mut *k.log, PERFORMANCE, pos2(left + COLUMN, page.top + g.step));
    let names = p.x + g.control_x();
    ahead(&mut p, "Library", true, 2, 0, "Picks, rated and labelled");
    let card = p.card(Some(("Editing", names)));
    p.either("editAhead", "Photos ahead", &["Off", "1", "2", "3", "5"], 2);
    pick(&mut p, "Which photos", "Every photo", PLAIN);
    p.help("The photos each side of the open one are ready to edit.");
    p.last();
    p.end(&card);

    let card = p.card(Some(("Local folders", names)));
    pick(&mut p, "Forget unchanged photos", "After 30 days", PLAIN);
    p.help("Your files stay on disk. Browsing the folder shows them again.");
    p.last();
    p.end(&card);

    let card = p.card(Some(("Smart previews", names)));
    p.label("Folder");
    let half = g.control_w / 2.0;
    let r = p.control(0.0, g.control_w);
    p.k.field(r, "smartFolder", "D:\\Catalogs\\2026\\Smart Previews", false, PLAIN);
    p.next();
    let r = p.control(0.0, half - g.step);
    p.k.key(r, "smartChoose", Mark::Text("Choose Folder…"), PLAIN);
    let r = p.control(half, half);
    p.k.key(r, "smartReset", Mark::Text("Use Catalog Folder"), OFF);
    p.next();
    p.either("existing", "Existing previews", &["Move them", "Leave them", "Delete them"], 0);
    p.help("12,408 smart previews, 11.9 GB. Keep them on a drive with room.");
    p.last();
    p.end(&card);
    let bottom = first.max(p.y) - g.divide + 2.0 * g.step + g.pad - g.step;
    close(&mut k, &page, bottom)
}

const LATER: &str = "Coming later";
const DEVICES: [(&str, &str); 7] = [
    ("MX Creative Keypad", "Offline"),
    ("MX Creative Dialpad", "Offline"),
    ("Actions Ring", "Off"),
    ("Loupedeck+", "Off"),
    ("Loupedeck Live / CT", LATER),
    ("MIDI controllers", "Connected"),
    ("Tangent panels", LATER),
];
const SECTIONS: [&str; 5] = ["Keys and Dials", "Pages and Tools", "Dial Feel", "Readout and Look", "Profiles and Setup"];

const COLUMNS: [Column<'_>; 6] = [("Control", 112.0), ("Sends", 108.0), ("It is", 164.0), ("Action", 164.0), ("Range", 140.0), ("Set on", 74.0)];

const FADER: &str = "Knob or fader with ends";
const KNOB: &str = "Endless knob";
const BUTTON: &str = "Button";
const ALL: &str = "All pages";
const FULL: &str = "0 to 100 %";

/// The control that is being set up.
const EDITED: &str = "Fader 3";

const BOUND: [[&str; 6]; 24] = [
    ["Fader 1", "Channel 1, CC 0", FADER, "Exposure", "40 to 60 %", ALL],
    ["Fader 2", "Channel 1, CC 1", FADER, "Contrast", FULL, ALL],
    [EDITED, "Channel 1, CC 2", FADER, "Highlights", "", "Develop"],
    ["Fader 4", "Channel 1, CC 3", FADER, "Shadows", FULL, ALL],
    ["Fader 5", "Channel 1, CC 4", FADER, "Whites", FULL, ALL],
    ["Fader 6", "Channel 1, CC 5", FADER, "Blacks", FULL, ALL],
    ["Fader 7", "Channel 1, CC 6", FADER, "Temp", "20 to 70 %", ALL],
    ["Fader 8", "Channel 1, CC 7", FADER, "Tint", "45 to 55 %", ALL],
    ["Knob 1", "Channel 1, CC 16", KNOB, "Texture", "", ALL],
    ["Knob 2", "Channel 1, CC 17", KNOB, "Clarity", "", ALL],
    ["Knob 3", "Channel 1, CC 18", KNOB, "Dehaze", "", ALL],
    ["Knob 4", "Channel 1, CC 19", KNOB, "Vibrance", "", ALL],
    ["Knob 5", "Channel 1, CC 20", KNOB, "Saturation", "", ALL],
    ["Knob 6", "Channel 1, CC 21", KNOB, "Vignette", "", "Develop"],
    ["Knob 7", "Channel 1, CC 22", KNOB, "Brush Size", "", "Masks"],
    ["Knob 8", "Channel 1, CC 23", KNOB, "Brush Feather", "", "Masks"],
    ["Button 1", "Channel 1, note 89", BUTTON, "Previous Photo", "", ALL],
    ["Button 2", "Channel 1, note 90", BUTTON, "Next Photo", "", ALL],
    ["Button 3", "Channel 1, note 40", BUTTON, "Pick", "", ALL],
    ["Button 4", "Channel 1, note 41", BUTTON, "Reject", "", ALL],
    ["Button 5", "Channel 1, note 42", BUTTON, "Copy Edit Settings", "", ALL],
    ["Button 6", "Channel 1, note 43", BUTTON, "Paste Edit Settings", "", ALL],
    ["Button 7", "Channel 1, note 44", BUTTON, "Preset: Soft Evening", "", "Develop"],
    ["Button 8", "Channel 1, note 45", BUTTON, "Free: pick an action", "", ""],
];

const CONTROLS: &[(&str, State)] = &[("rangeFrom", State::Focused), ("bound:Knob 4", State::Hover), ("action:Whites", State::Hover)];

/// The row that is open for changes: its name, what it is, its action and its range.
fn edited(k: &mut Kit<'_>, [x, w, from]: [f32; 3], top: f32, cells: &[&str; 6]) {
    let g = k.s.grid;
    k.row([x, top], [w, g.form_row], "bound:edited", &Row::default(), CHOSEN);
    let t = k.body();
    let mut left = from;
    for (i, ((_, w), cell)) in COLUMNS.iter().zip(cells).enumerate() {
        let room = Rect::from_min_size(pos2(left, top + (g.form_row - g.control_h) / 2.0), vec2(*w - g.pad - g.step, g.control_h));
        // the words in a field start where the words over and under it do
        let field = room.with_min_x(room.left() - g.pad);
        match i {
            0 => drop(k.field(field, "controlName", cell, false, PLAIN)),
            2 | 3 => drop(k.dropdown(field, &format!("pick:{i}"), cell, PLAIN)),
            4 => {
                let to = k.wide("to");
                let one = ((field.width() - to - 2.0 * g.step) / 2.0).floor();
                k.field(field.with_max_x(field.left() + one), "rangeFrom", "25 %", false, PLAIN);
                let last = field.with_min_x(field.right() - one);
                k.text(Rect::from_min_max(pos2(field.left() + one, field.top()), last.left_bottom()), Align::Center, field.center().y, t, "to");
                k.field(last, "rangeTo", "75 %", false, PLAIN);
            }
            _ => drop(k.text(room, Align::Min, room.center().y, t, cell)),
        }
        left += w;
    }
}

/// The list an action is picked or dragged from.
fn actions(p: &mut Panel<'_>) {
    let g = p.k.s.grid;
    let names = p.x + g.margin;
    let card = p.card(Some(("Action for Fader 3", names)));
    let r = p.whole();
    p.k.key(r, "learn", Mark::Text("Learn: touch a control"), PLAIN);
    p.next();
    let r = p.whole();
    p.k.search(r, "actionSearch", "", "Search actions", PLAIN);
    p.next();
    let rows: &[(u8, Option<bool>, &str, Is)] = &[
        (0, Some(true), "Light", PLAIN),
        (1, None, "Exposure", PLAIN),
        (1, None, "Contrast", PLAIN),
        (1, None, "Highlights", CHOSEN),
        (1, None, "Shadows", PLAIN),
        (1, None, "Whites", PLAIN),
        (1, None, "Blacks", PLAIN),
        (0, Some(false), "White Balance", PLAIN),
        (0, Some(false), "Color", PLAIN),
        (0, Some(false), "Color Mixer", PLAIN),
        (0, Some(false), "Color Grading", PLAIN),
        (0, Some(false), "Effects", PLAIN),
        (0, Some(false), "Detail", PLAIN),
        (0, Some(false), "Masks", PLAIN),
        (0, Some(false), "Crop", PLAIN),
        (0, Some(false), "Presets", PLAIN),
        (0, Some(false), "Pages and Profiles", PLAIN),
        (0, Some(false), "All commands", PLAIN),
    ];
    for (depth, fold, name, is) in rows {
        p.row(&format!("action:{name}"), &Row { depth: *depth, fold: *fold, name, ..Row::default() }, *is);
    }
    p.y += g.pad;
    let half = (g.panel_w() - 2.0 * g.margin) / 2.0;
    for (i, name) in ["Clear Action", "Forget Control"].into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(p.left() + i as f32 * half, p.y), vec2(half - if i == 0 { g.step } else { 0.0 }, g.control_h));
        p.k.key(r, name, Mark::Text(name), PLAIN);
    }
    p.next();
    p.last();
    p.end(&card);
}

pub fn controls(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let mut k = Kit { s, ui, log, shown: CONTROLS };
    let page = open(&mut k, 13);
    let room = page.card.shrink2(vec2(g.margin, 0.0));

    // whether surfaces work at all, the profile, and the devices
    let mut y = page.top + g.step;
    let row = |y: f32| Rect::from_min_size(pos2(page.card.left(), y), vec2(page.card.width(), g.control_h));
    let mut on = true;
    let mut line = k.line(row(y), g.control_h);
    let (_, end) = k.tick(line.left, line.y, "surfaces", "Use control surfaces", false, &mut on, PLAIN);
    line.left = end.ceil() + line.gap;
    let body = k.body();
    k.word(&mut line, body, "Profile");
    let r = line.take(4.0 * g.number_w);
    k.dropdown(r, "surfaceProfile", "Wedding Edit", PLAIN);
    y += g.control_h + g.pad;
    let devices = Rect::from_min_size(pos2(room.left(), y), vec2(room.width(), g.footer_h));
    k.state_keys(devices, "device", &DEVICES, 5, LATER);
    y = devices.bottom() + g.gutter + g.control_h;

    // the parts of a device's settings, in tabs on their own card
    let card = Rect::from_min_max(pos2(page.card.left() + g.step, y), pos2(page.card.right() - g.step, y));
    let place = k.under();
    k.tabs_at([card.left(), card.right()], card.top(), "part", &SECTIONS, 0);
    let side = &style::SIDE;
    // a field in the table keeps clear of the card's side
    let from = card.left() + g.margin + g.step;
    let (x, w) = (page.card.left(), page.card.width() - side.grid.panel_w());
    y += g.pad;
    let mut line = k.line(row(y), g.control_h);
    line.left = from;
    for (id, name, mut on) in [
        ("midi", "Use MIDI controllers", true),
        ("pickup", "Faders take over at the photo's value", true),
        ("feedback", "Send values back to the controller", false),
    ] {
        let (_, end) = k.tick(line.left, line.y, id, name, false, &mut on, PLAIN);
        line.left = end.ceil() + line.gap;
    }
    y += g.control_h + g.step;
    for (name, now, layout, tick) in [
        ("Studio Faders 8", "Connected", "Built-in layout: Faders 8", Some(Some(Icon::Check))),
        ("Pad Board 16", "Left for other programs", "", Some(None)),
    ] {
        let line = Rect::from_min_size(pos2(x, y), vec2(w, g.list_row));
        k.row([from - g.margin - g.tick - g.step, y], [w, g.list_row], &format!("port:{name}"), &Row { tick, name, ..Row::default() }, PLAIN);
        let dim = k.dim();
        let mut at = from;
        for (i, (_, w)) in COLUMNS.iter().enumerate() {
            let words = [(2, now), (3, layout)].into_iter().find(|(n, _)| *n == i);
            if let Some((_, text)) = words {
                k.text(Rect::from_min_size(pos2(at, y), vec2(2.0 * w, g.list_row)), Align::Min, line.center().y, dim, text);
            }
            at += w;
        }
        y += g.list_row;
    }
    y += g.pad;
    let mut line = k.line(row(y), g.control_h);
    line.left = from;
    k.word(&mut line, body, "Page");
    let r = line.take(4.0 * g.number_w);
    k.dropdown(r, "midiPage", "Develop", PLAIN);
    line.left += g.pad;
    let dim = k.dim();
    k.word(&mut line, dim, "A control that is free here does what All pages says.");
    y += g.control_h + g.pad;
    k.table_head(pos2(from, y), &COLUMNS);
    y += g.list_row;
    for cells in &BOUND {
        if cells[0] == EDITED {
            edited(&mut k, [x, w, from], y, cells);
            y += g.form_row;
        } else {
            let at = [x, w, from];
            k.table_row(at, [y, g.list_row], &format!("bound:{}", cells[0]), &COLUMNS, cells, PLAIN);
            y += g.list_row;
        }
    }
    let mut p = Panel::at(&mut *k.ui, side, &mut *k.log, CONTROLS, pos2(x + w - g.step, card.top() + g.pad + g.step));
    actions(&mut p);
    let bottom = y.max(p.y - g.divide + g.step) + g.pad;
    k.sink(place, card.with_max_y(bottom), true);
    close(&mut k, &page, bottom + g.pad)
}
