//! The Presets Manager: the groups at the left, the presets of one group at the right.

use egui::{Align, Rect, Ui, pos2, vec2};

use crate::forms::Foot;
use crate::icons::Icon;
use crate::kit::{CHOSEN, Is, Kit, Log, Mark, PLAIN};
use crate::paint;
use crate::panel::Panel;
use crate::pieces::{Row, Tail};
use crate::style::{self, State, Style};

const G: style::Grid = style::MANAGER.grid;
const LIST_W: f32 = 2.0 * G.margin + G.label_w + G.gutter + G.control_w;
const SIDE: style::Grid = style::SIDE.grid;
const SIDE_W: f32 = 2.0 * SIDE.margin + SIDE.label_w + SIDE.gutter + SIDE.control_w;
const WINDOW_W: f32 = SIDE_W + LIST_W + 2.0 * G.pad;
pub const W: f32 = WINDOW_W + 2.0 * G.margin;

/// The groups, in the order they have in the Presets panel.
const GROUPS: [(&str, &str); 10] = [
    ("Weddings", "14"),
    ("Portrait Clients", "8"),
    ("Film Scans", "11"),
    ("Color", "5"),
    ("Film", "3"),
    ("B&W", "4"),
    ("Landscape", "8"),
    ("Portrait", "5"),
    ("Style", "2"),
    ("Urban", "4"),
];
/// The group that is on its way, and the one it will stand under.
const DRAGGED: &str = "B&W";
const LANDS_UNDER: &str = "Weddings";

/// What a preset's row shows.
#[derive(Clone, Copy, PartialEq)]
enum Now {
    Plain,
    Hidden,
    Renaming,
    Deleting,
}

const PRESETS: [(&str, bool, bool, Now, Is); 14] = [
    ("Soft Evening", true, true, Now::Plain, PLAIN),
    ("Clean Skin", true, true, Now::Plain, CHOSEN),
    ("Ceremony Warm", false, true, Now::Plain, CHOSEN),
    ("Ceremony Cool", false, false, Now::Plain, PLAIN),
    ("Church Candlelight", false, false, Now::Plain, PLAIN),
    ("Garden Light", true, false, Now::Plain, PLAIN),
    ("Golden Hour Couple", false, false, Now::Renaming, PLAIN),
    ("Reception Flash", false, true, Now::Plain, PLAIN),
    ("Reception Ambient", false, false, Now::Plain, PLAIN),
    ("First Dance", false, false, Now::Plain, PLAIN),
    ("Old Matte", false, false, Now::Deleting, PLAIN),
    ("Rings and Details", false, false, Now::Plain, PLAIN),
    ("Album Print", false, false, Now::Hidden, PLAIN),
    ("Black Tie Mono", false, false, Now::Plain, PLAIN),
];

const SHOWN: &[(&str, State)] = &[("rename", State::Focused), ("preset:Garden Light", State::Hover), ("Import…", State::Hover)];

const ON_HOVER: [Tail<'_>; 4] = [
    Tail { icon: Icon::Trash, name: "Delete", on_hover: true },
    Tail { icon: Icon::Eye, name: "Hide from the Presets panel", on_hover: true },
    Tail { icon: Icon::Folder, name: "Group", on_hover: true },
    Tail { icon: Icon::Pencil, name: "Rename", on_hover: true },
];
const HIDDEN: [Tail<'_>; 4] =
    [ON_HOVER[0], Tail { icon: Icon::EyeOff, name: "Show in the Presets panel", on_hover: false }, ON_HOVER[2], ON_HOVER[3]];

pub fn show(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let area = ui.max_rect();
    let mut k = Kit { s, ui, log, shown: SHOWN };
    k.p().add(paint::block(k.p(), area, s.canvas));
    let at = area.min + vec2(g.margin, g.margin);
    let window = k.open_window(at, WINDOW_W, "Presets Manager");
    let left = at.x + g.pad;
    let list = left + SIDE_W;

    let mut y = window.top + g.gutter;
    let across = Rect::from_min_max(pos2(left + g.step, y), pos2(left + SIDE_W + LIST_W - g.step, y + g.control_h));
    let dim = k.dim();
    k.search(across.with_max_x(list - g.step), "managerSearch", "", "Search by name or group", PLAIN);
    k.text(
        across.with_min_x(list + g.margin),
        Align::Min,
        across.center().y,
        dim,
        "Drag groups and presets into your own order. At Import presets come first when you import.",
    );
    y += g.control_h + g.gutter;

    let bottom = presets(&mut k, list, y);
    groups(&mut k, left, y, bottom);

    // the keys of each side under it
    let y = bottom + g.pad;
    let right = list + LIST_W;
    for (from, to, keys) in [
        (left, list, &["New Group…", "Restore Built-ins"][..]),
        (list, right, &["Import…", "Import Folder…", "Export User Presets…", "Export for Lightroom…"][..]),
    ] {
        let room = [from + g.step, to - g.step];
        let w = ((room[1] - room[0] + g.step) / keys.len() as f32).floor() - g.step;
        for (i, name) in keys.iter().enumerate() {
            let x = room[0] + i as f32 * (w + g.step);
            let end = if i + 1 == keys.len() { room[1] } else { x + w };
            k.key(Rect::from_min_max(pos2(x, y), pos2(end, y + g.footer_key)), name, Mark::Text(name), PLAIN);
        }
    }
    let foot = Foot { go: Some(("Close", PLAIN)), ..Foot::default() };
    let low = y + g.footer_key + 2.0 * g.gutter;
    let all = k.close_window(&window, low, "manager", &foot);
    let words = Rect::from_min_max(pos2(left + g.step, low), pos2(list, low + g.footer_key));
    k.text(words, Align::Min, words.center().y, dim, "64 presets, 3 hidden");
    all.bottom() + g.margin
}

fn groups(k: &mut Kit<'_>, x: f32, top: f32, bottom: f32) {
    let g = k.s.grid;
    let place = k.under();
    let w = SIDE_W;
    let mut p = Panel::at(&mut *k.ui, &style::SIDE, &mut *k.log, SHOWN, pos2(x, top + g.step));
    let strong = p.k.strong();
    let names = Rect::from_min_size(pos2(x + g.margin + g.tick + g.step, p.y), vec2(w / 2.0, g.list_row));
    p.k.text(names, Align::Min, names.center().y, strong, "Groups");
    p.y += g.list_row;
    let (mut gap, mut from) = (p.y, p.y);
    for (name, count) in GROUPS {
        let hidden: &[Tail<'_>] = if name == "Urban" { &HIDDEN[1..2] } else { &[] };
        let is = if name == "Weddings" { CHOSEN } else { PLAIN };
        if name == DRAGGED {
            from = p.y;
        }
        let quiet = name == DRAGGED || name == "Urban";
        p.row(&format!("group:{name}"), &Row { icon: Some(Icon::Folder), name, end: count, tail: hidden, quiet, ..Row::default() }, is);
        if name == LANDS_UNDER {
            gap = p.y;
        }
    }
    let tray = Rect::from_min_max(pos2(x + g.step, top), pos2(x + w - g.step, bottom));
    k.sink(place, tray, false);
    k.drop_line(tray.left() + g.line, tray.right() - g.line, gap);
    // the group under the pointer, between its old place and the line
    let at = pos2(x + w / 3.0, ((gap + from) / 2.0).round());
    k.lifted(at.round(), (w * 2.0 / 3.0).round(), &Row { icon: Some(Icon::Folder), name: DRAGGED, end: "4", ..Row::default() });
}

fn presets(k: &mut Kit<'_>, x: f32, top: f32) -> f32 {
    let g = k.s.grid;
    let place = k.under();
    let name_x = x + g.margin + 2.0 * (g.tick + g.step) + 2.0 * g.line;
    // At Import stands in a column of its own, before the keys that come with the pointer
    let import = x + LIST_W / 2.0;
    let strong = k.strong();
    let mut y = top + g.step;
    for (from, name) in [(name_x, "Weddings"), (import, "At Import")] {
        let room = Rect::from_min_max(pos2(from, y), pos2(x + LIST_W - g.margin, y + g.list_row));
        k.text(room, Align::Min, room.center().y, strong, name);
    }
    y += g.list_row;
    for (name, favourite, at_import, now, is) in PRESETS {
        let icon = Some(if favourite { Icon::StarFilled } else { Icon::Star });
        let id = format!("preset:{name}");
        match now {
            Now::Plain | Now::Hidden => {
                let hidden = now == Now::Hidden;
                let tail: &[Tail<'_>] = if hidden { &HIDDEN } else { &ON_HOVER };
                k.row([x, y], [LIST_W, g.list_row], &id, &Row { icon, name, tail, quiet: hidden, ..Row::default() }, is);
                let mark = at_import.then_some(Icon::Check);
                k.tick_as(import, y + g.list_row / 2.0, &format!("{id}:import"), "", false, mark, PLAIN);
                y += g.list_row;
            }
            Now::Renaming => {
                k.row([x, y], [LIST_W, g.form_row], &id, &Row { icon, ..Row::default() }, is);
                let field = Rect::from_min_max(pos2(name_x - g.step, y + g.step / 2.0), pos2(import - g.gutter, y + g.form_row - g.step / 2.0));
                k.field(field, "rename", name, false, PLAIN);
                k.tick_as(import, y + g.form_row / 2.0, &format!("{id}:import"), "", false, None, PLAIN);
                y += g.form_row;
            }
            Now::Deleting => {
                let w = 1.5 * g.number_w;
                let ask = format!("Delete “{name}”?");
                k.row([x, y], [LIST_W, g.form_row], &id, &Row { icon, name: &ask, ..Row::default() }, PLAIN);
                let mut right = x + LIST_W - g.margin;
                for word in ["Cancel", "Delete"] {
                    let r = Rect::from_min_size(pos2(right - w, y + g.step / 2.0), vec2(w, g.control_h));
                    k.key(r, &format!("{id}:{word}"), Mark::Text(word), PLAIN);
                    right -= w + g.step;
                }
                y += g.form_row;
            }
        }
    }
    let bottom = y + g.step;
    k.sink(place, Rect::from_min_max(pos2(x + g.step, top), pos2(x + LIST_W - g.step, bottom)), false);
    bottom
}
