//! Rename Photos: the name as blocks, what was typed last time, and the new names before they are given.

use egui::{Align, Rect, Ui, pos2, vec2};

use crate::forms::{Foot, Part, Window};
use crate::icons::Icon;
use crate::kit::{Kit, Log, Mark, PLAIN, Text};
use crate::paint;
use crate::panel::Panel;
use crate::pieces::Item;
use crate::style::{self, State, Style};

const G: style::Grid = style::APPROVED.grid;
const FORM_W: f32 = 2.0 * G.margin + G.label_w + G.gutter + G.control_w;
const WINDOW_W: f32 = FORM_W + 2.0 * G.pad;
pub const W: f32 = WINDOW_W + 2.0 * G.margin;

/// The first files and their new names.
const FILES: [&str; 6] = ["R5C_4121", "R5C_4122", "R5C_4123", "R5C_4124", "R5C_4125", "R5C_4126"];
const LAST: &str = "R5C_4962";
const TYPED: &[(&str, State)] = &[("couple", State::Focused)];
const CHANGED: &[(&str, State)] = &[("add", State::Focused), ("Start at 4", State::Hover)];

/// Opened again for the next wedding: the couple and the number are the ones used last.
pub fn again(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    window(ui, s, log, false)
}

/// Some names belong to other files already, and the list of blocks is open.
pub fn taken(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    window(ui, s, log, true)
}

fn window(ui: &mut Ui, s: &Style, log: &mut Log, taken: bool) -> f32 {
    let g = s.grid;
    let area = ui.max_rect();
    let shown = if taken { CHANGED } else { TYPED };
    let mut k = Kit { s, ui, log, shown };
    k.p().add(paint::block(k.p(), area, s.canvas));
    let at = area.min + vec2(g.margin, g.margin);
    let window: Window = k.open_window(at, WINDOW_W, "Rename 842 Photos");

    let mut p = Panel::at(&mut *k.ui, s, &mut *k.log, shown, pos2(at.x + g.pad, window.top + g.gutter));
    // the two keys beside the fields, as wide as the longer one's words
    let key = 2.0 * (g.number_w + g.step);
    let wide = g.control_w - key - g.step;
    let card = p.card(None);
    p.y += g.step;
    p.label("Preset");
    let r = p.control(0.0, if taken { wide } else { g.control_w });
    p.k.dropdown(r, "preset", "Weddings", PLAIN);
    if taken {
        let r = p.control(wide + g.step, key);
        p.k.key(r, "presetSave", Mark::Text("Save Changes"), PLAIN);
    }
    p.next();
    p.label("Couple");
    let r = p.control(0.0, g.control_w);
    p.k.field(r, "couple", "Smith-Jones", false, PLAIN);
    p.next();
    p.label("Start at");
    let r = p.control(0.0, key);
    p.k.field(r, "start", "1", false, PLAIN);
    p.next();
    p.label("Name");
    let r = p.control(0.0, wide);
    let name = [Part::Block("Couple"), Part::Word("-"), Part::Block("0001")];
    let with_date = [Part::Block("Couple"), Part::Word("-"), Part::Block("2026"), Part::Word("-"), Part::Block("0001")];
    p.k.blocks(r, "name", if taken { &with_date } else { &name }, PLAIN);
    let add = p.control(wide + g.step, key);
    p.k.dropdown(add, "add", "Add", PLAIN);
    p.next();
    p.end(&card);

    // the new names
    let names = p.x + g.control_x();
    let card = p.card(None);
    let (body, dim) = (p.k.body(), p.k.dim());
    let year = if taken { "2026-" } else { "" };
    let files = |p: &mut Panel<'_>, from: &str, number: usize| {
        // the first three of these names are in use
        let used = taken && number <= 3;
        let more = if used { "-1" } else { "" };
        let line = Rect::from_min_size(pos2(p.left(), p.y), vec2(p.right() - p.left(), g.list_row));
        let y = line.center().y;
        p.k.text(line.with_max_x(names - g.pad), Align::Min, y, dim, &format!("{from}.CR3"));
        p.k.icon(pos2(names + g.tick / 2.0, y), g.tick, Icon::ChevronRight, p.k.s.icon);
        let color = if used { p.k.s.alarm_ink } else { p.k.s.ink };
        let to = format!("Smith-Jones-{year}{number:04}{more}.CR3");
        p.k.text(line.with_min_x(names + g.tick + g.pad), Align::Min, y, Text { color, ..body }, &to);
        p.y += g.list_row;
    };
    for (i, from) in FILES.iter().enumerate() {
        files(&mut p, from, i + 1);
    }
    let line = Rect::from_min_size(pos2(names + g.tick + g.pad, p.y), vec2(g.control_w / 2.0, g.list_row));
    p.k.text(line, Align::Min, line.center().y, dim, "and 835 more");
    p.y += g.list_row;
    files(&mut p, LAST, 842);
    p.end(&card);

    // what the names meet on the disk
    let line = Rect::from_min_size(pos2(p.left(), p.y - g.step), vec2(p.right() - p.left(), g.control_h));
    let y = line.center().y;
    let (icon, color, words) = if taken {
        (Icon::Warning, p.k.s.alarm_ink, "3 names are in use. These files get -1 at the end.")
    } else {
        (Icon::Check, p.k.s.ink, "All 842 names are free")
    };
    p.k.icon(pos2(line.left() + g.tick / 2.0, y), g.tick, icon, color);
    p.k.text(line.with_min_x(line.left() + g.tick + g.pad), Align::Min, y, body, words);
    if taken {
        p.k.key(line.with_min_x(line.right() - key), "Start at 4", Mark::Text("Start at 4"), PLAIN);
    }
    let low = line.bottom() + g.gutter;
    let foot = Foot { keys: &[("Cancel", PLAIN)], go: Some(("Rename 842", PLAIN)), apart: None };
    let all = k.close_window(&window, low, "rename", &foot);
    if taken {
        let item = |name, more, is| Item::Pick { name, keys: "", ticked: false, more, is };
        let items = [
            item("Text", false, State::Normal),
            item("Number", false, State::Normal),
            item("Date", true, State::Hover),
            item("Original File Name", false, State::Normal),
            item("Camera", true, State::Normal),
        ];
        let w = 3.5 * g.number_w;
        let at = pos2(add.right() - w, add.bottom() + g.line);
        let open = k.menu(at, w, &items);
        let dates = ["Year", "Month", "Day", "Full Date", "Time"].map(|n| item(n, false, State::Normal));
        let side = 2.0 * g.number_w;
        k.menu(pos2(at.x - side + g.line, open - g.step), side, &dates);
    }
    all.bottom() + g.margin
}
