//! The window round the photo: its name, menus and modules, the filmstrip and the toolbar. It shows the
//! Library with one photo open, with the Library's own columns at its sides.

use egui::{Align, CornerRadius, Rect, Ui, UiBuilder, pos2, vec2};

use crate::icons::Icon;
use crate::kit::{CHOSEN, Kit, Log, Mark, PLAIN, Text};
use crate::library::{self, OPEN, SHOTS};
use crate::paint;
use crate::photo;
use crate::style::{self, State, Style};
use crate::{left, panel::Panel};

pub const SIZE: [f32; 2] = [1920.0, 1080.0];

pub const SHOWN: &[(&str, State)] = &[
    ("menu:Photo", State::Hover),
    ("module:2", State::Hover),
    ("film:HW_0417", State::Hover),
    ("toolFlag:0", State::Hover),
    ("fit", State::Pressed),
];

/// Where the modules stand. The Library is the one on show.
const MODULES: [&str; 9] = ["Import", "Library", "Develop", "Map", "Book", "Slideshow", "Print", "Web", "Export"];
const MENUS: [&str; 8] = ["File", "Edit", "Library", "Photo", "Metadata", "View", "Window", "Help"];

pub fn show(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let area = Rect::from_min_size(ui.max_rect().min, SIZE.into());
    ui.painter().add(paint::block(ui.painter(), area, s.canvas));
    let mut k = Kit { s, ui, log, shown: SHOWN };

    let row = |top: f32, h: f32| Rect::from_min_size(pos2(area.left(), top), vec2(area.width(), h));
    let name = row(area.top(), g.name_bar);
    let menus = row(name.bottom(), g.menu_bar);
    let modules = row(menus.bottom(), g.module_bar);
    title(&mut k, name);
    menu_bar(&mut k, menus);
    module_bar(&mut k, modules);

    let below = modules.bottom();
    let (sides, right) = (style::SIDE.grid.panel_w(), style::FORM.grid.panel_w());
    let west = Rect::from_min_max(pos2(area.left(), below), pos2(area.left() + sides, area.bottom()));
    let east = Rect::from_min_max(pos2(area.right() - right, below), area.max);
    column(&mut k, west, "west", |ui, log| {
        left::library(ui, &style::SIDE, log);
    });
    column(&mut k, east, "east", |ui, log| {
        library::right(ui, &style::FORM, log);
    });
    // each column's own foot stays in sight
    let keys = [("frameImport", "Import…", PLAIN), ("frameExport", "Export…", PLAIN)];
    for (column, style, keys) in [(west, &style::SIDE, keys), (east, &style::FORM, library::SYNC)] {
        let at = pos2(column.left(), column.bottom() - g.footer_h);
        Panel::at(&mut *k.ui, style, &mut *k.log, SHOWN, at).foot(keys);
    }

    let mid = Rect::from_min_max(pos2(west.right(), below), pos2(east.left(), area.bottom()));
    let bar = mid.with_min_y(mid.bottom() - g.footer_h);
    let strip = Rect::from_min_max(pos2(mid.left(), bar.top() - strip_h(&k)), pos2(mid.right(), bar.top()));
    toolbar(&mut k, bar);
    filmstrip(&mut k, strip);
    loupe(&mut k, Rect::from_min_max(mid.min, pos2(mid.right(), strip.top())));
    for x in [west.right(), east.left() - g.line] {
        k.p().add(paint::block(k.p(), Rect::from_min_max(pos2(x, below), pos2(x + g.line, area.bottom())), s.seam));
    }
    area.bottom()
}

/// A finished column in `rect`. What is longer than the window scrolls, so it ends at the window's edge.
fn column(k: &mut Kit<'_>, rect: Rect, id: &str, draw: impl FnOnce(&mut Ui, &mut Log)) {
    let mut child = k.ui.new_child(UiBuilder::new().id_salt(id).max_rect(rect));
    child.set_clip_rect(rect);
    draw(&mut child, &mut Log::default());
}

fn title(k: &mut Kit<'_>, bar: Rect) {
    let g = k.s.grid;
    k.p().add(paint::block(k.p(), bar, k.s.seam));
    let t = k.dim();
    k.text(bar.shrink2(vec2(g.margin, 0.0)), Align::Min, bar.center().y, t, &format!("{}: Harbour Wedding", lcc_brand::DISPLAY_NAME));
    for (i, icon) in [Icon::Close, Icon::Maximize, Icon::Minus].into_iter().enumerate() {
        let x = bar.right() - g.margin - g.tick / 2.0 - i as f32 * 3.0 * g.gutter;
        k.icon(pos2(x, bar.center().y), g.tick, icon, k.s.icon);
    }
}

fn menu_bar(k: &mut Kit<'_>, bar: Rect) {
    let g = k.s.grid;
    k.p().add(paint::block(k.p(), bar, k.s.panel));
    let mut line = k.line(bar, g.control_h);
    let r = line.take(g.control_h);
    k.key(r, "leftPanel", Mark::Icon(Icon::Sidebar, "Show or hide the left panel"), CHOSEN);
    line.left += g.pad;
    let t = k.body();
    for name in MENUS {
        let r = line.take(k.key_w(name));
        let id = format!("menu:{name}");
        let resp = k.touch(r, &id, egui::Sense::click());
        if k.state(&id, &resp, PLAIN) == State::Hover {
            let [hover, ..] = k.s.row;
            k.p().add(paint::plate(k.p(), r, CornerRadius::same(g.radius), hover, hover));
        }
        k.text(r, Align::Center, r.center().y, t, name);
    }
    for (icon, name) in [(Icon::SidebarTop, "Show or hide the modules"), (Icon::SidebarRight, "Show or hide the right panel")] {
        let r = line.back(g.control_h);
        k.key(r, name, Mark::Icon(icon, name), CHOSEN);
    }
    line.part_back();
    let keys = [
        (Icon::Moon, "Appearance Mode"),
        (Icon::Plus, "Import…"),
        (Icon::Share, "Export"),
        (Icon::Help, "Keyboard shortcuts"),
        (Icon::Cloud, "Sync"),
    ];
    let r = line.back(keys.len() as f32 * g.control_h);
    k.tools(r, "topKeys", &keys, None);

    // in the middle of the window, as wide as the right column's own controls
    let w = k.s.grid.control_w;
    let r = Rect::from_center_size(bar.center(), vec2(w, g.control_h));
    k.search(r, "searchPhotos", "", "Search Photos", PLAIN);
    let mut after = k.line(bar, g.control_h);
    after.left = r.right() + g.step;
    let r = after.take(2.0 * g.control_h - g.pad);
    k.key(r, "searchAi", Mark::Text("AI"), PLAIN);
    let r = after.take(g.control_h);
    k.key(r, "filters", Mark::Icon(Icon::Filter, "Filters"), PLAIN);
}

fn module_bar(k: &mut Kit<'_>, bar: Rect) {
    let g = k.s.grid;
    k.bar(bar);
    let t = Text { size: k.s.text.window, ..k.strong() };
    k.text(bar.shrink2(vec2(g.margin, 0.0)), Align::Min, bar.center().y, t, lcc_brand::DISPLAY_NAME);
    let mut k = Kit { s: &style::MODULES, ui: &mut *k.ui, log: &mut *k.log, shown: k.shown };
    let w = MODULES.len() as f32 * g.module_w;
    let r = k.line(bar, g.footer_key).back(w);
    k.segments(r, "module", &MODULES.map(Mark::Text), Some(1), true);
}

/// The open photo with room round it, and how it was taken.
fn loupe(k: &mut Kit<'_>, room: Rect) {
    let g = k.s.grid;
    let space = Rect::from_min_max(room.min + vec2(g.margin, g.margin), room.max - vec2(g.margin, g.reading_row));
    let h = space.height().min((space.width() * 2.0 / 3.0).floor()).floor();
    let size = vec2((h * 1.5).floor(), h);
    let photo = Rect::from_min_size(pos2((space.center().x - size.x / 2.0).floor(), (space.center().y - h / 2.0).floor()), size);
    k.photo(photo, photo::LAKE);
    let dim = k.dim();
    let under = Rect::from_min_max(pos2(photo.left(), photo.bottom()), pos2(photo.right(), photo.bottom() + g.reading_row));
    k.text(under, Align::Center, under.center().y, dim, "f/8    1/60 s    ISO 100    35 mm    24 to 70 mm f/2.8    8192 × 5464");
}

fn strip_h(k: &Kit<'_>) -> f32 {
    let g = k.s.grid;
    g.form_row + g.cell_h + g.step + g.scroll_w + g.step
}

/// The photos of the folder in one row: where they come from, the cells, and the bar that moves them.
fn filmstrip(k: &mut Kit<'_>, strip: Rect) {
    let g = k.s.grid;
    k.p().add(paint::block(k.p(), strip, k.s.panel));
    k.p().add(paint::block(k.p(), strip.with_max_y(strip.top() + g.line), k.s.seam));
    let head = Rect::from_min_size(strip.min, vec2(strip.width(), g.form_row));
    let mut line = k.line(head, g.control_h);
    let (strong, dim, body) = (k.strong(), k.dim(), k.body());
    line.gap = g.gutter;
    let r = line.take(k.wide("06-20 Harbour Wedding") + g.margin);
    k.text(r, Align::Min, r.center().y, strong, "06-20 Harbour Wedding");
    k.word(&mut line, dim, "1,640 photos");
    line.part();
    k.word(&mut line, dim, "4 selected");
    line.part();
    k.word(&mut line, body, &format!("{OPEN}.CR3"));

    // the last cell runs on past the edge, as the strip does
    let mut child = k.ui.new_child(UiBuilder::new().id_salt("film").max_rect(strip));
    child.set_clip_rect(strip);
    let mut cut = Log::default();
    for (i, shot) in SHOTS.iter().enumerate() {
        let at = pos2(strip.left() + g.step + i as f32 * (g.cell_w + g.step), head.bottom());
        let r = Rect::from_min_size(at, vec2(g.cell_w, g.cell_h));
        if r.left() >= strip.right() {
            break;
        }
        let whole = r.right() <= strip.right();
        let mut film = Kit { s: k.s, ui: &mut child, log: if whole { &mut *k.log } else { &mut cut }, shown: SHOWN };
        film.cell(r, &format!("film:{}", shot.cell.name), &shot.cell, shot.active, shot.is);
    }
    let lane =
        Rect::from_min_max(pos2(strip.left() + g.step, strip.bottom() - g.step - g.scroll_w), pos2(strip.right() - g.step, strip.bottom() - g.step));
    k.scroll(lane, "filmScroll", [0.24, 0.3]);
}

fn toolbar(k: &mut Kit<'_>, bar: Rect) {
    let g = k.s.grid;
    k.bar(bar);
    let mut line = k.line(bar, g.footer_key);
    let key = g.footer_key;
    let views = [
        (Icon::GridPhoto, "Photo Grid"),
        (Icon::GridSquare, "Square Grid"),
        (Icon::Single, "Detail"),
        (Icon::Compare, "Compare"),
        (Icon::Survey, "Survey"),
        (Icon::People, "People"),
    ];
    let r = line.take(views.len() as f32 * key);
    k.tools(r, "view", &views, Some(2));
    line.part();
    let r = line.take(key);
    k.key(r, "sort", Mark::Icon(Icon::Sort, "Sort"), PLAIN);

    // Auto Sync stands here in the Library. In Develop it goes while the panel with the sliders is open.
    let r = line.back(g.switch_w);
    let mut on = true;
    k.switch(Rect::from_center_size(r.center(), vec2(g.switch_w, g.switch_h)), "toolAutoSync", "Auto Sync", &mut on, PLAIN);
    line.right -= g.step;
    let r = line.back(k.wide("Auto Sync"));
    let t = k.body();
    k.text(r, Align::Min, r.center().y, t, "Auto Sync");
    line.part_back();
    let views = [(Icon::Filmstrip, "Filmstrip"), (Icon::FaceBox, "Face boxes"), (Icon::BeforeAfter, "Before and after")];
    let r = line.back(views.len() as f32 * key);
    k.tools(r, "show", &views, Some(0));
    line.part_back();
    let list = 2.0 * g.number_w;
    let r = line.back(list);
    k.dropdown(r, "fit", "Fit", PLAIN);
    let r = line.back(list);
    k.dropdown(r, "clickZoom", "Click 1:1", PLAIN);

    // the marks of the open photo, in the middle of the bar
    let w = k.stars_w() + 8.0 * key + 4.0 * g.gutter;
    let mut line = k.line(bar, key);
    line.left = (bar.center().x - w / 2.0 - 2.0 * g.gutter).floor();
    let r = line.take(k.stars_w());
    k.stars(r, "toolStars", 5, 5, PLAIN);
    line.part();
    let r = line.take(3.0 * key);
    k.tools(r, "toolFlag", &[(Icon::Circle, "Unflagged"), (Icon::FlagPick, "Pick"), (Icon::FlagReject, "Reject")], Some(1));
    line.part();
    let r = line.take(5.0 * key);
    k.segments(r, "toolLabel", &library::labels(k.s), Some(1), true);
}
