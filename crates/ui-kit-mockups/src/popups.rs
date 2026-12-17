//! What opens over the app: the menu of a photo, the menu of a Remove pin, the Profile list, and messages.

use egui::{Align, Pos2, Rect, Sense, Ui, UiBuilder, pos2, vec2};

use crate::develop::{self, Model};
use crate::icons::Icon;
use crate::kit::{CHOSEN, Kit, Log, Mark, PLAIN};
use crate::pieces::Item;
use crate::style::{State, Style};
use crate::{library, masks, paint, photo};

const fn pick<'a>(name: &'a str, keys: &'a str) -> Item<'a> {
    Item::Pick { name, keys, ticked: false, more: false, is: State::Normal }
}
const fn more(name: &str) -> Item<'_> {
    Item::Pick { name, keys: "", ticked: false, more: true, is: State::Normal }
}
const fn open(name: &str) -> Item<'_> {
    Item::Pick { name, keys: "", ticked: false, more: true, is: State::Hover }
}
const fn off<'a>(name: &'a str, keys: &'a str) -> Item<'a> {
    Item::Pick { name, keys, ticked: false, more: false, is: State::Disabled }
}
const fn ticked<'a>(name: &'a str, is: State) -> Item<'a> {
    Item::Pick { name, keys: "", ticked: true, more: false, is }
}

const PHOTO: [Item<'_>; 26] = [
    pick("Open in Detail", "E"),
    pick("Show Alternatives", ""),
    more("Edit In"),
    Item::Line,
    more("Set Flag"),
    more("Set Rating"),
    more("Set Color Label"),
    Item::Line,
    pick("Add to Quick Collection", "B"),
    more("Add to Collection"),
    more("Virtual Copy & Version"),
    open("Stack"),
    Item::Line,
    pick("Copy Edit Settings", ""),
    off("Paste Edit Settings", "Ctrl+Shift+V"),
    more("Develop Settings"),
    more("Photo Merge"),
    Item::Line,
    more("Rotate"),
    more("File"),
    pick("Find Similar Photos", ""),
    Item::Line,
    pick("Export…", "Ctrl+Shift+E"),
    more("Export with Preset"),
    Item::Line,
    pick("Delete Photo", "Delete"),
];
const STACK: [Item<'_>; 10] = [
    off("Group into Stack", "Ctrl+G"),
    pick("Ungroup Stack", "Ctrl+Shift+G"),
    pick("Remove from Stack", ""),
    off("Set as Top of Stack", ""),
    off("Move Up in Stack", ""),
    pick("Move Down in Stack", ""),
    pick("Split Stack", ""),
    pick("Expand/Collapse Stack", "S"),
    Item::Line,
    pick("Auto-Stack by Capture Time…", ""),
];

pub const MENU_W: f32 = library::GRID_W;

/// The menu of a photo in the Library grid, with Stack open.
pub fn photo_menu(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let area = ui.max_rect();
    // the grid without its filter bar
    let bar = 2.0 * (g.control_h + g.step) + g.gutter;
    let mut grid = ui.new_child(UiBuilder::new().id_salt("grid").max_rect(area.with_min_y(area.top() - bar)));
    grid.set_clip_rect(area);
    library::grid(&mut grid, s, &mut Log::default());
    let mut k = Kit { s, ui, log, shown: &[] };
    // the pointer is on the third photo
    let at = pos2(area.left() + g.margin + 2.0 * g.grid_w + g.number_w, area.top() + g.grid_h / 3.0).round();
    let items = &PHOTO;
    let top = k.menu(at, 5.0 * g.number_w, items);
    k.menu(pos2(at.x + 5.0 * g.number_w - g.line, top - g.step), 5.5 * g.number_w, &STACK);
    at.y + k.menu_h(items) + 3.0 * g.gutter
}

pub const PIN_W: f32 = 640.0;

/// The menu of a removed spot. Its own ring and the place it takes from are on the photo.
pub fn pin_menu(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let area = Rect::from_min_size(ui.max_rect().min, vec2(PIN_W, PIN_W * 2.0 / 3.0).floor());
    let mut k = Kit { s, ui, log, shown: &[] };
    k.photo(area, photo::LAVENDER);
    let at = |u: f32, v: f32| (area.min + area.size() * vec2(u, v)).floor() + vec2(0.5, 0.5);
    let (spot, source) = (at(0.36, 0.46), at(0.2, 0.3));
    let r = 2.0 * g.pin;
    let ring = |c: Pos2| -> Vec<Pos2> { (0..=90).map(|i| c + r * egui::Vec2::angled((i as f32 * 4.0).to_radians())).collect() };
    masks::guide(&k, &ring(spot), false);
    masks::guide(&k, &ring(source), true);
    let toward = (source - spot).normalized();
    masks::guide(&k, &[spot + toward * r, source - toward * r], true);
    masks::pin(&mut k, spot, "spot", Icon::Bandage, CHOSEN);
    masks::pin(&mut k, at(0.83, 0.7), "other", Icon::Stamp, PLAIN);
    let items = [
        pick("Remove", ""),
        pick("Content-Aware", ""),
        ticked("Heal", State::Normal),
        Item::Pick { name: "Clone", keys: "", ticked: false, more: false, is: State::Hover },
        Item::Line,
        pick("Refresh Source", "/"),
        pick("Delete", "Delete"),
        pick("Reset", ""),
    ];
    k.menu((spot + vec2(g.pin, g.pin)).floor(), 4.0 * g.number_w, &items);
    area.bottom()
}

/// The right column, and the room beside it that the second list opens over.
const BESIDE: f32 = 190.0;
pub const PROFILE_W: f32 = BESIDE + develop::SIZE[0];

/// The Profile list in Develop, with one of its groups open.
pub fn profiles(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let area = ui.max_rect();
    // from the Basic section down
    let up = 2.0 * g.pad + g.histogram_h + g.reading_row + g.form_row;
    let column = Rect::from_min_size(pos2(area.left() + BESIDE, area.top() - up), develop::SIZE.into());
    let mut under = ui.new_child(UiBuilder::new().id_salt("column").max_rect(column));
    under.set_clip_rect(area);
    let mut drawn = Log::default();
    let shown = [("profile", State::Focused)];
    develop::show(&mut under, s, &mut Model::default(), &shown, &mut drawn);
    let mut k = Kit { s, ui, log, shown: &[] };
    let beside = area.with_max_x(column.left());
    k.p().add(paint::block(k.p(), beside, s.canvas));
    let row = drawn.inks.iter().find(|i| i.text == "Craft Colour").map_or(area, |i| i.inside);
    let items = [
        Item::Head("Favorites"),
        ticked("Craft Colour", State::Normal),
        pick("Portrait", ""),
        Item::Line,
        Item::Head("Recent"),
        pick("Warm Print", ""),
        pick("Mono Rich", ""),
        Item::Line,
        open("Basic"),
        more("Film"),
        more("Cinematic"),
        more("Muted"),
        more("B&W"),
        more("Camera Profiles"),
        Item::Line,
        pick("Browse…", ""),
    ];
    let at = pos2(row.left() - g.pad, row.bottom() + g.line);
    let w = g.control_w / 2.0;
    let side = BESIDE - g.pad;
    let top = k.menu(at, w, &items);
    let basic = [
        pick("Vivid", ""),
        pick("Neutral", ""),
        ticked("Craft Colour", State::Hover),
        pick("Landscape", ""),
        pick("Portrait", ""),
        pick("Monochrome", ""),
    ];
    k.menu(pos2(at.x - side + g.line, top - g.step), side, &basic);
    at.y + k.menu_h(&items) + 2.0 * g.gutter
}

pub const MESSAGES: [f32; 2] = [900.0, 600.0];

/// A tooltip, a short notice, an error with the way out, and the jobs at work, over the photo.
pub fn messages(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let area = Rect::from_min_size(ui.max_rect().min, MESSAGES.into());
    let mut k = Kit { s, ui, log, shown: &[("view:Survey", State::Hover)] };
    k.photo(area, photo::LAKE);

    let bar = area.with_min_y(area.bottom() - g.footer_h);
    k.bar(bar);
    let mut line = k.line(bar, g.footer_key);
    let views = [Icon::GridPhoto, Icon::GridSquare, Icon::Single, Icon::Compare, Icon::Survey, Icon::People];
    let r = line.take(views.len() as f32 * g.footer_key);
    let keys = views.map(|icon| Mark::Icon(icon, "View"));
    // the pointer rests on Survey
    let survey = Rect::from_min_size(pos2(r.left() + 4.0 * g.footer_key, r.top()), vec2(g.footer_key, g.footer_key));
    k.segments(r, "view", &keys, Some(2), true);
    k.tip(pos2(survey.left(), bar.top() - g.control_h - g.step), "Survey: see the selected photos side by side", "N");

    let w = develop::SIZE[0];
    let x = (area.center().x - w / 2.0).floor();
    let y = k.notice(pos2(x, area.top() + 2.0 * g.gutter), w, false, ["12 photos added to Album Picks", ""], "Undo");
    k.notice(
        pos2(x, y + g.gutter),
        w,
        true,
        ["Import stopped at photo 96", "Drive P: is full. Free 2.1 GB or choose another folder, then try again."],
        "Try Again",
    );

    // the jobs at work, over the toolbar's right end
    let w = 2.0 * g.grid_w * 2.0 / 3.0;
    let rect = Rect::from_min_max(pos2((area.right() - g.gutter - w).floor(), area.bottom()), pos2(area.right() - g.gutter, area.bottom()));
    let rows = [("Exporting 412 photos", 0.43, "177 of 412, about 6 min left"), ("Detecting faces", 0.73, "1,204 of 1,640, less than a minute left")];
    let one = g.control_h + g.pad + g.leading + 2.0 * g.step;
    let h = g.gutter + g.control_h + rows.len() as f32 * (one + g.gutter) + g.step;
    let rect = rect.with_min_y(bar.top() - g.gutter - h).with_max_y(bar.top() - g.gutter);
    k.touch(rect, "activity", Sense::hover());
    k.float(rect);
    let room = rect.shrink2(vec2(g.gutter, 0.0));
    let mut y = rect.top() + g.pad;
    let head = Rect::from_min_size(pos2(room.left(), y), vec2(room.width(), g.control_h));
    let t = k.strong();
    k.text(head, Align::Min, head.center().y, t, "Activity");
    k.key(head.with_min_x(head.right() - 1.5 * g.number_w), "stopAll", Mark::Text("Stop All"), PLAIN);
    y = head.bottom() + g.gutter;
    for (name, share, now) in rows {
        y = k.job(pos2(room.left(), y), room.width(), name, share, now) + g.gutter;
    }
    area.bottom()
}
