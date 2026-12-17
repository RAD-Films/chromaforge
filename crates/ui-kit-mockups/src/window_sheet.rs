//! The parts sheet of the windows: what they need beyond the parts of the panels.

use egui::{Align, Rect, Ui, pos2, vec2};

use crate::forms::{Column, Foot, Part};
use crate::icons::Icon;
use crate::kit::{CHOSEN, Kit, Log, OFF, PLAIN};
use crate::paint;
use crate::panel::Panel;
use crate::pieces::{Item, Row};
use crate::style::{self, State, Style};

const E: style::Grid = style::EXPORT.grid;
/// As wide as the Export form, which stands here too.
const PART_W: f32 = 2.0 * E.margin + E.label_w + E.gutter + E.control_w;
pub const W: f32 = 2.0 * PART_W + E.gutter;

const SHOWN: &[(&str, State)] = &[
    ("pages:1", State::Hover),
    ("table:Hover", State::Hover),
    ("table:Focused", State::Focused),
    ("typed", State::Focused),
    ("section:Watermark", State::Hover),
];

/// A part's name. Returns where the part starts.
fn title(k: &mut Kit<'_>, x: f32, y: f32, text: &str) -> f32 {
    let g = k.s.grid;
    let t = k.strong();
    let room = Rect::from_min_size(pos2(x, y), vec2(PART_W - 2.0 * g.margin, g.control_h));
    k.text(room, Align::Min, room.center().y, t, text);
    room.bottom() + g.step
}

pub fn show(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let area = ui.max_rect();
    let mut k = Kit { s, ui, log, shown: SHOWN };
    k.p().add(paint::block(k.p(), area, s.panel));
    let a = left(&mut k, area.left() + g.margin, area.top() + g.pad);
    let b = right(&mut k, area.left() + PART_W + g.gutter, area.top() + g.pad);
    a.max(b) + g.gutter
}

fn left(k: &mut Kit<'_>, x: f32, top: f32) -> f32 {
    let g = k.s.grid;
    let w = PART_W - 2.0 * g.margin;

    let y = title(k, x, top, "Pages: chosen, hover, normal") + g.control_h;
    let place = k.under();
    k.named_tabs([x, x + w], y, "pages", &["Performance", "Display", "Generative Fill", "Sync"], 0);
    k.sink(place, Rect::from_min_size(pos2(x, y), vec2(w, g.control_h)), true);

    let y = title(k, x, y + g.control_h + g.pad, "Device: name and what it does now");
    let devices = Rect::from_min_size(pos2(x, y), vec2(w, g.footer_h));
    k.state_keys(
        devices,
        "devices",
        &[("Keypad", "Offline"), ("MIDI controllers", "Connected"), ("Tangent panels", "Coming later")],
        1,
        "Coming later",
    );

    let y = title(k, x, devices.bottom() + g.pad, "Table row");
    let place = k.under();
    let columns: [Column<'_>; 3] = [("Control", w / 3.0), ("Action", w / 3.0), ("Range", w / 3.0 - g.margin)];
    let from = x + g.gutter;
    k.table_head(pos2(from, y + g.step), &columns);
    let mut row = y + g.step + g.list_row;
    let list = [x - g.step, w + 2.0 * g.step, from];
    for (name, is) in [("Normal", PLAIN), ("Hover", PLAIN), ("Focused", PLAIN), ("Selected", CHOSEN), ("Disabled", OFF)] {
        k.table_row(list, [row, g.list_row], &format!("table:{name}"), &columns, &[name, "Exposure", "0 to 100 %"], is);
        row += g.list_row;
    }
    k.sink(place, Rect::from_min_max(pos2(x, y), pos2(x + w, row + g.step)), false);

    let y = title(k, x, row + g.gutter, "Row on its way to another place");
    let place = k.under();
    let half = w / 2.0;
    for (i, name) in ["Weddings", "Portrait Clients", "Film Scans"].into_iter().enumerate() {
        let at = y + g.step + i as f32 * g.list_row;
        k.row([x - g.step, at], [half, g.list_row], &format!("drag:{name}"), &Row { icon: Some(Icon::Folder), name, ..Row::default() }, PLAIN);
    }
    let end = y + 2.0 * g.step + 3.0 * g.list_row;
    k.sink(place, Rect::from_min_max(pos2(x, y), pos2(x + half - 2.0 * g.step, end)), false);
    k.drop_line(x + g.line, x + half - 2.0 * g.step - g.line, y + g.step + g.list_row);
    k.lifted(pos2(x + half, y + g.list_row), half, &Row { icon: Some(Icon::Folder), name: "B&W", end: "4", ..Row::default() });

    let y = title(k, x, end + g.pad, "Running job");
    k.job(pos2(x, y), w, "Exporting 412 photos", 0.43, "177 of 412, about 6 min left")
}

fn right(k: &mut Kit<'_>, x: f32, top: f32) -> f32 {
    let g = k.s.grid;
    let y = title(k, x + g.margin, top, "File name made of blocks, and a field being typed in");
    let mut p = Panel::at(&mut *k.ui, &style::EXPORT, &mut *k.log, SHOWN, pos2(x, y));
    p.label("Name");
    let w = p.k.s.grid.control_w;
    let r = p.control(0.0, w);
    p.k.blocks(r, "name", &[Part::Block("Couple"), Part::Word("-"), Part::Block("2026"), Part::Word("-"), Part::Block("0001")], PLAIN);
    p.next();
    p.label("Couple");
    let r = p.control(0.0, w);
    p.k.field(r, "typed", "Smith-Jones", false, PLAIN);
    p.next();
    p.more("File size limit, HDR");
    p.y += g.step;
    p.summary("Size and sharpening", "Full size, no sharpening");
    p.summary("Watermark", "Off");
    let y = p.y + g.pad;

    let room = x + g.margin;
    let y = title(k, room, y, "Changed since it was saved");
    let line = Rect::from_min_size(pos2(room, y), vec2(PART_W / 2.0, g.control_h));
    k.dot(pos2(line.left() + g.step, line.center().y), k.s.ink);
    let t = k.body();
    k.text(line.with_min_x(line.left() + g.gutter), Align::Min, line.center().y, t, "Client full size");

    let y = title(k, room, line.bottom() + g.pad, "Menu with named groups");
    let items = [
        Item::Head("Favorites"),
        Item::Pick { name: "Craft Colour", keys: "", ticked: true, more: false, is: State::Normal },
        Item::Line,
        Item::Head("Recent"),
        Item::Pick { name: "Warm Print", keys: "", ticked: false, more: false, is: State::Hover },
    ];
    k.menu(pos2(room, y), 4.0 * g.number_w, &items);

    let y = title(k, room, y + k.menu_h(&items) + g.gutter, "Window, its keys as wide as the longest");
    let window = k.open_window(pos2(room, y), PART_W - 2.0 * g.margin, "Delete Photos");
    let foot = Foot { apart: Some(("Delete from Disk", PLAIN)), keys: &[("Cancel", PLAIN)], go: Some(("Remove from Catalog", PLAIN)) };
    k.close_window(&window, window.top + g.gutter, "keys", &foot).bottom()
}
