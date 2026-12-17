//! The Library module: the grid with its filter bar, and the right column.

use egui::{Rect, Ui, pos2, vec2};

use crate::develop;
use crate::icons::Icon;
use crate::kit::{CHOSEN, Is, Kit, Log, Mark, OFF, PLAIN};
use crate::paint;
use crate::panel::Panel;
use crate::photo;
use crate::pieces::{Cell, Row};
use crate::remove::around;
use crate::style::{self, State, Style};

/// The colour labels on keys, by number.
pub(crate) fn labels(s: &Style) -> [Mark<'static>; 5] {
    let [red, yellow, green, blue, purple] = s.labels;
    [Mark::Chip(red, "Red"), Mark::Chip(yellow, "Yellow"), Mark::Chip(green, "Green"), Mark::Chip(blue, "Blue"), Mark::Chip(purple, "Purple")]
}

const PICK: Option<Icon> = Some(Icon::FlagPickFilled);
const REJECT: Option<Icon> = Some(Icon::FlagReject);

/// A photo of the folder on show: how it is chosen, and what is on it.
pub(crate) struct Shot {
    pub cell: Cell<'static>,
    pub is: Is,
    pub active: bool,
}

const fn shot(scene: usize, name: &'static str, kind: &'static str, stars: usize, flag: Option<Icon>, label: Option<usize>, edited: bool) -> Shot {
    Shot { cell: Cell { scene, name, kind, stars, flag, label, edited, stack: "" }, is: PLAIN, active: false }
}
const fn chosen(shot: Shot) -> Shot {
    Shot { is: CHOSEN, ..shot }
}

/// The photo that is open, in every picture of the Library.
pub(crate) const OPEN: &str = "HW_0415";

pub(crate) const SHOTS: [Shot; 12] = [
    shot(1, "HW_0412", "CR3", 0, None, None, false),
    shot(2, "HW_0413", "CR3", 3, None, None, true),
    chosen(shot(5, "HW_0414", "CR3", 4, PICK, Some(2), true)),
    Shot { active: true, ..chosen(shot(photo::LAKE, OPEN, "CR3", 5, PICK, Some(1), true)) },
    chosen(shot(4, "HW_0416", "CR3", 3, PICK, None, false)),
    shot(8, "HW_0417", "DNG", 2, None, None, false),
    shot(9, "HW_0418", "CR3", 0, REJECT, None, false),
    chosen(shot(7, "HW_0419", "CR3", 4, None, Some(3), true)),
    shot(3, "HW_0420", "CR3", 0, None, None, false),
    Shot { is: OFF, ..shot(11, "HW_0421", "CR3", 1, None, Some(0), false) },
    shot(14, "HW_0422", "DNG", 3, PICK, None, true),
    shot(23, "HW_0423", "CR3", 0, None, None, false),
];

pub const GRID: &[(&str, State)] = &[("shot:HW_0417", State::Hover), ("filterLabel:1", State::Hover), ("clearFilter", State::Pressed)];

const ACROSS: usize = 4;
/// The columns of keys at the right end of the filter bar, and the lists at its left end.
const SIDE_KEY: f32 = 156.0;
const LIST: f32 = 130.0;
const G: crate::style::Grid = style::APPROVED.grid;
pub const GRID_W: f32 = 2.0 * G.margin + ACROSS as f32 * (G.grid_w + G.step) + G.scroll_w;

pub fn grid(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let area = ui.max_rect();
    ui.painter().add(paint::block(ui.painter(), area, s.canvas));
    let mut k = Kit { s, ui, log, shown: GRID };

    // the filter bar, in the two rows it takes in a window of this width
    let bar = Rect::from_min_size(area.min, vec2(area.width(), 2.0 * (g.control_h + g.step) + g.gutter));
    k.p().add(paint::block(k.p(), bar, s.panel));
    let row = |i: f32| Rect::from_min_size(pos2(bar.left(), bar.top() + g.pad + i * (g.control_h + g.step)), vec2(bar.width(), g.control_h));
    let body = k.body();

    let mut line = k.line(row(0.0), g.control_h);
    k.word(&mut line, body, "Rating");
    let r = line.take(2.0 * g.control_h);
    k.dropdown(r, "ratingOp", "≥", PLAIN);
    let r = line.take(k.stars_w());
    k.stars(r, "filterStars", 0, 0, PLAIN);
    line.part();
    k.word(&mut line, body, "Flag");
    let r = line.take(3.0 * g.control_h);
    k.tools(r, "filterFlag", &[(Icon::FlagPick, "Picked"), (Icon::FlagReject, "Rejected"), (Icon::Circle, "Unflagged")], None);
    line.part();
    k.word(&mut line, body, "Label");
    let r = line.take(5.0 * g.control_h);
    k.segments(r, "filterLabel", &labels(s), None, true);
    let r = line.back(SIDE_KEY);
    k.dropdown(r, "edited", "Edited or not", PLAIN);
    let r = line.back(SIDE_KEY);
    k.dropdown(r, "kind", "Raw", CHOSEN);

    let mut line = k.line(row(1.0), g.control_h);
    for name in ["Camera", "Lens", "Keyword", "Faces"] {
        let r = line.take(LIST);
        k.dropdown(r, name, name, PLAIN);
    }
    let r = line.take(g.control_h);
    k.key(r, "columns", Mark::Icon(Icon::Columns, "Metadata columns"), PLAIN);
    let r = line.back(SIDE_KEY);
    k.dropdown(r, "filterPresets", "Presets", PLAIN);
    let r = line.back(SIDE_KEY);
    k.key(r, "clearFilter", Mark::Text("Clear"), PLAIN);
    let r = line.back(SIDE_KEY);
    k.key(r, "saveFilter", Mark::Text("Save as Smart Collection…"), PLAIN);

    let top = bar.bottom() + g.margin;
    for (i, shot) in SHOTS.iter().enumerate() {
        let (x, y) = ((i % ACROSS) as f32, (i / ACROSS) as f32);
        let at = pos2(area.left() + g.margin + x * (g.grid_w + g.step), top + y * (g.grid_h + g.step));
        let r = Rect::from_min_size(at, vec2(g.grid_w, g.grid_h));
        k.cell(r, &format!("shot:{}", shot.cell.name), &shot.cell, shot.active, shot.is);
    }
    let end = top + (SHOTS.len() / ACROSS) as f32 * (g.grid_h + g.step) - g.step;
    let lane = Rect::from_min_max(pos2(area.right() - g.margin / 2.0 - g.scroll_w, top), pos2(area.right() - g.margin / 2.0, end));
    k.scroll(lane, "gridScroll", [0.1, 0.18]);
    end + g.margin
}

pub const RIGHT: &[(&str, State)] = &[
    ("Title", State::Focused),
    ("step:Exposure:2", State::Pressed),
    ("step:Contrast:1", State::Hover),
    ("keyword:Harbour", State::Hover),
    ("word:Guests", State::Hover),
];

/// A name, and a list to choose from.
pub(crate) fn pick(p: &mut Panel<'_>, label: &str, text: &str, is: Is) {
    p.label(label);
    let r = p.control(0.0, p.k.s.grid.control_w);
    p.k.dropdown(r, label, text, is);
    p.next();
}

/// Rows of step keys. They stand a little closer than other keys, as they are read as one table.
fn steps(p: &mut Panel<'_>, names: &[&str]) {
    let g = p.k.s.grid;
    for name in names {
        p.label(name);
        let r = p.control(0.0, g.control_w);
        p.k.steps(r, &format!("step:{name}"));
        p.y += g.step_row;
    }
    p.y += g.control_h + g.step - g.step_row;
}

/// One row of photo information.
enum Info {
    /// What the file says, with a small key for what can be done with it.
    Read(&'static str, &'static str, Option<(Icon, &'static str)>),
    /// A field, how many lines it has, and whether its words are a hint, as when the selected photos differ.
    Type(&'static str, &'static str, f32, bool),
}

const INFO: &[Info] = &[
    Info::Read("File Name", "HW_0415.CR3", Some((Icon::Pencil, "Rename…"))),
    Info::Type("Title", "Harbour at first light", 1.0, false),
    Info::Type("Headline", "", 1.0, false),
    Info::Type("Caption", "The boats wait in still water before the first guests arrive.", 2.0, false),
    Info::Type("Keywords", "< mixed >", 2.0, true),
    Info::Read("Capture Time", "20 June 2026, 05:48:12", Some((Icon::Pencil, "Edit Capture Time…"))),
    Info::Type("Sublocation", "Old Pier", 1.0, false),
    Info::Type("City", "Port Elver", 1.0, false),
    Info::Type("State / Province", "", 1.0, false),
    Info::Type("Country", "", 1.0, false),
    Info::Type("Country Code", "", 1.0, false),
    Info::Type("GPS", "latitude, longitude", 1.0, true),
];

fn info(p: &mut Panel<'_>, rows: &[Info]) {
    let g = p.k.s.grid;
    for row in rows {
        let (x, ink) = (p.x, p.k.s.ink);
        let field = |p: &Panel<'_>, h: f32| Rect::from_min_size(pos2(p.x + g.control_x(), p.y), vec2(g.control_w, h));
        match *row {
            Info::Read(name, value, key) => {
                let r = field(p, g.number_h);
                p.k.label(x, r.center().y, name, ink);
                let t = p.k.body();
                p.k.text(r.shrink2(vec2(g.pad, 0.0)), egui::Align::Min, r.center().y, t, value);
                if let Some((icon, what)) = key {
                    let side = Rect::from_min_max(pos2(r.right() - g.control_h, r.top()), r.max);
                    p.k.key(side, what, Mark::Icon(icon, what), PLAIN);
                }
                p.y += g.list_row;
            }
            Info::Type(name, value, lines, mixed) if lines > 1.0 => {
                let r = field(p, lines * g.list_row - (g.list_row - g.number_h));
                p.k.label(x, r.top() + g.number_h / 2.0, name, ink);
                let (text, hint) = if mixed { ("", value) } else { (value, "") };
                p.k.prompt(r, name, text, hint, PLAIN);
                p.y += lines * g.list_row;
            }
            Info::Type(name, value, _, mixed) => {
                let r = field(p, g.number_h);
                p.k.label(x, r.center().y, name, ink);
                p.k.field(r, name, value, mixed, PLAIN);
                p.y += g.list_row;
            }
        }
    }
}

/// Keys that stand side by side and start a new line when the room ends.
fn chips(p: &mut Panel<'_>, words: &[&str]) {
    let g = p.k.s.grid;
    let from = p.x + g.control_x();
    let h = g.number_h + 2.0 * g.line;
    let mut x = from;
    for word in words {
        let w = p.k.chip_w(word);
        if x + w > p.right() {
            x = from;
            p.y += h + g.step;
        }
        p.k.chip(pos2(x, p.y), &format!("keyword:{word}"), word, PLAIN);
        x += w + g.step;
    }
    p.y += h + g.step;
}

/// Nine words on joined keys, three to a row.
fn nine(p: &mut Panel<'_>, id: &str, words: [&str; 9], on: Option<usize>) {
    let g = p.k.s.grid;
    let [a, b, c, d, e, f, h, i, j] = words.map(Mark::Text);
    let r = p.control(0.0, g.control_w);
    let r = Rect::from_min_size(r.min, vec2(r.width(), 3.0 * g.control_h));
    p.k.array(r, id, &[&[a, b, c], &[d, e, f], &[h, i, j]], on, true);
    p.y = r.bottom() + g.step;
}

pub fn right(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let mut p = Panel::new(ui, s, log, RIGHT);
    let at = pos2(p.x, p.y);
    p.y = {
        let mut k = Kit { s: &style::APPROVED, ui: &mut *p.k.ui, log: &mut *p.k.log, shown: RIGHT };
        develop::histogram(&mut k, &mut around(0), at)
    };

    p.section("Quick Develop", true, &[]);
    let card = p.card(Some(("4 selected", p.x + g.control_x())));
    pick(&mut p, "Saved Preset", "Choose…", PLAIN);
    pick(&mut p, "Crop Ratio", "Choose…", PLAIN);
    pick(&mut p, "Treatment", "Color", PLAIN);
    p.last();
    p.end(&card);
    let card = p.card(Some(("White Balance", p.x + g.control_x())));
    pick(&mut p, "White Balance", "As Shot", PLAIN);
    steps(&mut p, &["Temperature", "Tint"]);
    p.last();
    p.end(&card);
    let card = p.card(Some(("Tone Control", p.x + g.control_x())));
    let r = p.control(0.0, g.control_w);
    p.k.key(r, "autoTone", Mark::Text("Auto Tone"), PLAIN);
    p.next();
    steps(&mut p, &["Exposure", "Contrast", "Highlights", "Shadows", "Whites", "Blacks", "Clarity", "Vibrance"]);
    let r = p.control(0.0, g.control_w);
    p.k.key(r, "resetAll", Mark::Text("Reset All"), PLAIN);
    p.next();
    p.last();
    p.end(&card);

    p.section("Keywording", true, &[]);
    let card = p.card(None);
    p.label("Keywords");
    let r = p.control(0.0, g.control_w);
    p.k.field(r, "addKeyword", "Add keyword", true, PLAIN);
    p.next();
    p.last();
    p.end(&card);
    let card = p.tabbed("keywordView", &["Keywords", "& Containing", "Will Export"], 0);
    p.y += g.step;
    p.label("On 4 photos");
    p.y += g.line;
    chips(&mut p, &["Harbour", "Morning", "Boats", "Wedding", "Pier *", "Guests *"]);
    p.last();
    p.end(&card);
    let card = p.card(None);
    pick(&mut p, "Keyword Set", "Wedding Photography", PLAIN);
    nine(&mut p, "setWord", ["Ceremony", "Portrait", "Family", "Reception", "Guests", "Details", "Dance", "Rings", "Flowers"], None);
    p.label("Keyword to paint");
    let w = g.control_w / 3.0;
    let r = p.control(0.0, 2.0 * w - g.step);
    p.k.field(r, "paintWord", "Family", false, PLAIN);
    let r = p.control(2.0 * w, w);
    p.k.key(r, "paint", Mark::Text("Paint"), PLAIN);
    p.next();
    p.label("Suggestions");
    nine(&mut p, "suggested", ["Sunrise", "Lake", "Summer", "Mist", "Reflection", "Coast", "Water", "Sky", "Trees"], None);
    p.last();
    p.end(&card);

    p.section("Keyword List", true, &[(Icon::Plus, "Create Keyword Tag"), (Icon::Minus, "Delete Keyword")]);
    let card = p.card(None);
    let r = p.whole();
    p.k.search(r, "filterKeywords", "", "Filter Keywords", PLAIN);
    p.next();
    let (some, all) = (Some(Some(Icon::Minus)), Some(Some(Icon::Check)));
    for (depth, fold, tick, name, end, is) in [
        (0, Some(true), all, "Places", "8,214", PLAIN),
        (1, None, all, "Harbour", "1,127", CHOSEN),
        (1, None, some, "Pier", "342", PLAIN),
        (0, Some(true), some, "Wedding", "4,210", PLAIN),
        (1, None, Some(None), "Ceremony", "512", PLAIN),
        (1, None, some, "Guests", "1,064", PLAIN),
        (0, Some(false), Some(None), "Wildlife", "733", PLAIN),
    ] {
        p.row(&format!("word:{name}"), &Row { depth, fold, tick, name, end, ..Row::default() }, is);
    }
    p.end(&card);

    p.section("Metadata", true, &[]);
    let card = p.card(None);
    pick(&mut p, "View", "Location", PLAIN);
    p.label("Preset");
    let w = g.control_w / 4.0;
    let r = p.control(0.0, 2.0 * w - g.step);
    p.k.dropdown(r, "metadataPreset", "Apply…", PLAIN);
    for (i, (name, is)) in [("Copy", PLAIN), ("Paste", OFF)].into_iter().enumerate() {
        let from = (2 + i) as f32 * w;
        let r = p.control(from, w - if i == 0 { g.step } else { 0.0 });
        p.k.key(r, name, Mark::Text(name), is);
    }
    p.next();
    p.last();
    p.end(&card);
    let card = p.card(Some(("4 selected photos", p.x + g.control_x())));
    info(&mut p, INFO);
    p.y += g.step - 2.0 * g.line;
    let r = p.control(0.0, g.control_w);
    let half = (r.width() - g.step) / 2.0;
    for (i, (name, is)) in [("Show on Map", OFF), ("Fill Location", OFF)].into_iter().enumerate() {
        let r = Rect::from_min_size(r.min + vec2(i as f32 * (half + g.step), 0.0), vec2(half, r.height()));
        p.k.key(r, name, Mark::Text(name), is);
    }
    p.next();
    p.last();
    p.end(&card);
    p.foot(SYNC)
}

/// The foot of the right column: the open photo's settings for the other selected ones.
pub(crate) const SYNC: [(&str, &str, Is); 2] = [("syncMetadata", "Sync Metadata", PLAIN), ("syncSettings", "Sync Settings", PLAIN)];
