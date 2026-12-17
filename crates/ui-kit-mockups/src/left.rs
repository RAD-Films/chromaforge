//! The left column: Import, Library and Develop.

use egui::{Align, CornerRadius, Rect, Ui, pos2, vec2};

use crate::icons::Icon;
use crate::kit::{CHOSEN, Is, Log, Mark, OFF, PLAIN, Slider, Text};
use crate::paint;
use crate::panel::Panel;
use crate::photo;
use crate::pieces::{Row, Tail};
use crate::style::{State, Style, Track};

const STAR: Tail<'static> = Tail { icon: Icon::StarFilled, name: "Favorite", on_hover: false };
const STAR_OFF: Tail<'static> = Tail { icon: Icon::Star, name: "Add to Favorites", on_hover: true };
const HIDE: Tail<'static> = Tail { icon: Icon::EyeOff, name: "Hide", on_hover: true };

/// A folder of a tree: its depth, whether it is open, its name and its count.
type Folder = (u8, Option<bool>, &'static str, &'static str);

fn folders(p: &mut Panel<'_>, rows: &[Folder], chosen: &str) {
    for (depth, fold, name, end) in rows {
        let row = Row { depth: *depth, fold: *fold, icon: Some(Icon::Folder), name, end, ..Row::default() };
        p.row(name, &row, if *name == chosen { CHOSEN } else { PLAIN });
    }
}

/// The photo in small, with the zoom steps in its bar.
fn navigator(p: &mut Panel<'_>, zoom: usize, scene: usize) {
    let g = p.k.s.grid;
    let top = p.y;
    p.section("Navigator", true, &[]);
    let w = 4.0 * (g.number_w - g.step - 2.0 * g.line);
    let y = top + g.seam + (g.header_h - g.seam - g.control_h) / 2.0;
    let r = Rect::from_min_size(pos2(p.right() - w, y), vec2(w, g.control_h));
    p.k.segments(r, "zoom", &[Mark::Text("Fit"), Mark::Text("Fill"), Mark::Text("1:1"), Mark::Text("3:1")], Some(zoom), true);

    let w = p.right() - p.left();
    let well = Rect::from_min_size(pos2(p.left(), p.y), vec2(w, (w * 2.0 / 3.0).round()));
    let painter = p.k.p();
    painter.add(paint::face(painter, well, CornerRadius::same(g.radius), &p.k.s.well));
    let photo = well.shrink(g.line);
    p.k.photo(photo, scene);
    if zoom == 2 {
        // the part of the photo that fills the window at 1:1
        let part = Rect::from_min_size(photo.min + (photo.size() * vec2(0.45, 0.2)).round(), (photo.size() * 0.32).round());
        let painter = p.k.p();
        painter.rect_stroke(part.expand(g.line), CornerRadius::ZERO, egui::Stroke::new(g.line, p.k.s.guide_shade), egui::StrokeKind::Inside);
        painter.rect_stroke(part, CornerRadius::ZERO, egui::Stroke::new(g.line, p.k.s.guide), egui::StrokeKind::Inside);
    }
    p.y = well.bottom() + g.pad;
}

pub const IMPORT: &[(&str, State)] = &[("CAM_B (G:)", State::Hover)];

pub fn import(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let mut p = Panel::new(ui, s, log, IMPORT);
    let g = s.grid;
    let names = p.left() + g.tick + g.step;

    let bar = Rect::from_min_size(pos2(p.left(), p.y), vec2(p.right() - p.left(), g.header_h));
    let title = Text { size: s.text.title, ..p.k.body() };
    let end = p.k.text(bar, Align::Min, bar.center().y, title, "Import from").right();
    let dim = p.k.dim();
    p.k.text(bar.with_min_x(end + g.gutter), Align::Max, bar.center().y, dim, "A card, a drive or a folder");
    p.y += g.header_h + g.step;

    let card = p.card(Some(("Cards and Cameras", names)));
    for name in ["CAM_A (F:)", "CAM_B (G:)"] {
        p.row_of(g.drive_row, name, &Row { icon: Some(Icon::Card), name, strong: true, ..Row::default() }, PLAIN);
    }
    p.end(&card);

    let card = p.card(Some(("This PC", names)));
    let drive = |p: &mut Panel<'_>, name: &str, open: bool, end: &str, is: Is| {
        p.row_of(g.drive_row, name, &Row { fold: Some(open), icon: Some(Icon::Drive), name, strong: true, end, ..Row::default() }, is);
    };
    drive(&mut p, "System (C:)", false, "", PLAIN);
    drive(&mut p, "Photos (E:)", true, "", PLAIN);
    folders(
        &mut p,
        &[
            (1, Some(true), "2026", ""),
            (2, Some(true), "Weddings", ""),
            (3, Some(true), "06-20 Harbour Wedding", ""),
            (4, None, "Ceremony", ""),
            (4, None, "Portraits by the Pier", ""),
            (4, None, "Reception", ""),
            (3, Some(false), "07-11 Garden Wedding", ""),
            (3, Some(false), "08-14 Lake House", ""),
            (2, Some(false), "Portraits", ""),
            (2, Some(false), "Travel", ""),
            (1, Some(false), "2025", ""),
            (1, Some(false), "2024", ""),
        ],
        "06-20 Harbour Wedding",
    );
    drive(&mut p, "Backup (H:)", false, "", PLAIN);
    drive(&mut p, "Studio (N:)", false, "Offline", OFF);
    p.end(&card);

    let card = p.card(Some(("Folders", names)));
    folders(&mut p, &[(0, Some(false), "Pictures", ""), (0, Some(false), "Client Deliveries", "")], "");
    p.row("browse", &Row { icon: Some(Icon::Plus), name: "Browse Folder…", ..Row::default() }, PLAIN);
    p.end(&card);

    let card = p.card(Some(("Recent", names)));
    folders(
        &mut p,
        &[
            (0, None, "08-14 Lake House, second camera", ""),
            (0, None, "Northlight Studio Portraits", ""),
            (0, None, "07-11 Garden Wedding, drone", ""),
            (0, None, "Coast Road Trip", ""),
        ],
        "",
    );
    p.end(&card);

    let r = p.whole();
    p.k.key(r, "importFiles", Mark::Text("Import Individual Files…"), PLAIN);
    p.y + g.control_h + g.margin
}

pub const LIBRARY: &[(&str, State)] = &[("Picks", State::Hover), ("section:Collections:keys:0", State::Pressed)];

pub fn library(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let mut p = Panel::new(ui, s, log, LIBRARY);
    navigator(&mut p, 0, photo::LAKE);

    p.section("Catalog", true, &[]);
    let card = p.card(None);
    for (icon, name, end) in [
        (Icon::Photos, "All Photographs", "24,816"),
        (Icon::Album, "Quick Collection", "12"),
        (Icon::Clock, "Previous Import", ""),
        (Icon::Clock, "Recently Added", ""),
        (Icon::FlagPick, "Picks", "1,204"),
        (Icon::Clock, "Previous Export", ""),
        (Icon::Folder, "Missing Photos", "6"),
        (Icon::Trash, "Recently Deleted", "38"),
    ] {
        p.row(name, &Row { icon: Some(icon), name, end, ..Row::default() }, PLAIN);
    }
    p.end(&card);
    let card = p.card(None);
    p.row("byDate", &Row { fold: Some(true), name: "By Date", strong: true, ..Row::default() }, PLAIN);
    for (name, end) in [("2026", "6,412"), ("2025", "9,377"), ("2024", "9,027")] {
        p.row(&format!("date:{name}"), &Row { depth: 1, fold: Some(false), name, end, ..Row::default() }, PLAIN);
    }
    p.end(&card);

    p.section("Folders", true, &[(Icon::More, "Folder options"), (Icon::Plus, "Add Folder")]);
    let card = p.card(None);
    p.row(
        "Photos (E:)",
        &Row { fold: Some(true), icon: Some(Icon::Drive), name: "Photos (E:)", strong: true, end: "21,604", ..Row::default() },
        PLAIN,
    );
    folders(
        &mut p,
        &[
            (1, Some(true), "2026", "6,412"),
            (2, Some(true), "Weddings", "4,210"),
            (3, Some(true), "06-20 Harbour Wedding", "1,640"),
            (4, None, "Ceremony", "512"),
            (4, None, "Reception", "1,064"),
            (3, Some(false), "07-11 Garden Wedding", "1,182"),
            (3, Some(false), "08-14 Lake House", "1,388"),
            (2, Some(false), "Portraits", "1,386"),
            (2, Some(false), "Travel", "816"),
            (1, Some(false), "2025", "9,377"),
        ],
        "06-20 Harbour Wedding",
    );
    p.row(
        "Archive (K:)",
        &Row { fold: Some(false), icon: Some(Icon::Drive), name: "Archive (K:)", strong: true, end: "Offline", ..Row::default() },
        OFF,
    );
    p.end(&card);

    p.section("Collections", true, &[(Icon::Plus, "Create Collection")]);
    let card = p.card(None);
    for (depth, fold, icon, name, end) in [
        (0, None, Icon::SmartAlbum, "Five Stars", "318"),
        (0, None, Icon::SmartAlbum, "Without Keywords", "2,950"),
        (0, Some(true), Icon::Folder, "Clients", "472"),
        (1, Some(true), Icon::Folder, "Harbour Wedding", "276"),
        (2, None, Icon::Album, "Album", "84"),
        (2, None, Icon::Album, "Gallery for Family", "192"),
        (1, None, Icon::Album, "Northlight Studio", "196"),
        (0, None, Icon::Album, "Portfolio", "64"),
    ] {
        p.row(&format!("set:{name}"), &Row { depth, fold, icon: Some(icon), name, end, ..Row::default() }, PLAIN);
    }
    p.end(&card);
    for title in ["Versions", "Publish Services", "Favorites"] {
        p.section(title, false, &[]);
    }
    p.foot([("import", "Import…", PLAIN), ("export", "Export…", PLAIN)])
}

const AMOUNT: &[Slider] = &[Slider {
    id: "presetAmount",
    label: "Amount",
    min: 0.0,
    max: 200.0,
    reset: 100.0,
    rest: Some(100.0),
    decimals: 0,
    signed: false,
    log: false,
    track: Track::Plain,
}];

pub const DEVELOP: &[(&str, State)] = &[("presetAmount", State::Focused), ("preset:Pine Shade", State::Hover)];

pub fn develop(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let mut p = Panel::new(ui, s, log, DEVELOP);
    navigator(&mut p, 2, photo::LAVENDER);

    p.section("Presets", true, &[(Icon::More, "More preset options"), (Icon::Plus, "Create Preset or Folder")]);
    // the amount of the preset that was used last
    let card = p.card(None);
    p.values.insert("presetAmount", 75.0);
    p.sliders(&[AMOUNT]);
    p.end(&card);
    let group = |p: &mut Panel<'_>, name: &str, presets: &[(&str, bool)]| {
        let card = p.card(None);
        p.row(&format!("group:{name}"), &Row { fold: Some(true), name, strong: true, ..Row::default() }, PLAIN);
        for (preset, starred) in presets {
            let tail = [if *starred { STAR } else { STAR_OFF }, HIDE];
            let id = if name == "Favorites" { format!("favorite:{preset}") } else { format!("preset:{preset}") };
            let is = if id == "preset:Soft Evening" { CHOSEN } else { PLAIN };
            p.row(&id, &Row { name: preset, tail: &tail, ..Row::default() }, is);
        }
        p.end(&card);
    };
    group(&mut p, "Favorites", &[("Soft Evening", true), ("Clean Skin", true), ("Deep Blacks", true)]);
    let shut = |p: &mut Panel<'_>, names: &[&str]| {
        let card = p.card(None);
        for name in names {
            p.row(&format!("group:{name}"), &Row { fold: Some(false), name, strong: true, ..Row::default() }, PLAIN);
        }
        p.end(&card);
    };
    shut(&mut p, &["At Import", "Black and White"]);
    group(
        &mut p,
        "Landscape",
        &[
            ("Alpine Morning", false),
            ("Coast Haze", false),
            ("Desert Warmth", false),
            ("Pine Shade", false),
            ("Soft Evening", true),
            ("Storm Light", false),
        ],
    );
    group(
        &mut p,
        "Portrait",
        &[("Clean Skin", true), ("Golden Window", false), ("Matte Studio", false), ("Open Shade", false), ("Quiet Colour", false)],
    );
    shut(&mut p, &["Film Grain", "Travel", "User Presets"]);

    p.section("Versions", true, &[]);
    let r = p.whole();
    p.k.key(r, "versionCreate", Mark::Text("Create Version"), PLAIN);
    p.bare();
    let card = p.tabbed("versions", &["Named", "Auto"], 0);
    for (name, end, is) in [("Client choice", "Today, 14:05", CHOSEN), ("Black and white", "Today, 11:32", PLAIN), ("First edit", "Yesterday", PLAIN)]
    {
        let now = [Tail { icon: Icon::Check, name: "The photo has these settings", on_hover: false }];
        let tail: &[Tail<'_>] = if is.selected { &now } else { &[] };
        p.row(&format!("version:{name}"), &Row { name, end, tail, ..Row::default() }, is);
    }
    p.end(&card);

    p.section("History", true, &[]);
    let card = p.card(None);
    for (i, name) in ["Clarity +12", "Vibrance +9", "Highlights -42", "Shadows +18", "Preset: Soft Evening", "Exposure +0.35", "Crop", "Import"]
        .into_iter()
        .enumerate()
    {
        // the steps above the current one are undone and come back with Redo
        p.row(&format!("history:{i}"), &Row { icon: Some(Icon::Clock), name, quiet: i < 2, ..Row::default() }, if i == 2 { CHOSEN } else { PLAIN });
    }
    p.end(&card);
    p.section("Collections", false, &[]);
    p.foot([("copy", "Copy…", PLAIN), ("paste", "Paste", OFF)])
}
