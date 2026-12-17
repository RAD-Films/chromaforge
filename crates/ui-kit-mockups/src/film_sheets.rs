//! The pictures of the filmstrip: in Develop, at four heights, cell by cell, and with three ways to show a flag.

use egui::{Align, Pos2, Rect, Ui, UiBuilder, pos2, vec2};

use crate::film::{DEFAULT, File, Film, HEIGHTS, Size, Source, cells, strip, tall, wide};
use crate::frame::{self, Module};
use crate::kit::{Kit, Log};
use crate::paint;
use crate::style::{self, State, Style};

const FROM: &str = "06-20 Harbour Wedding";
const PHOTOS: &str = "1,640 photos";

// ---------------------------------------------------------------- the strip in Develop

pub const DEVELOP_W: f32 = 2560.0;

/// Part of a wedding day: bursts in bright rooms and on a dark evening.
const DAY: [Film<'static>; 23] = [
    wide(15, "HW_0531").shot(1.0, 0.0, 1.8).pick(3).edited(),
    tall(15, "HW_0532").shot(1.0, 0.3, 1.8).reject(),
    wide(5, "HW_0533").pick(4).label(2).edited().active(),
    wide(5, "HW_0534").shot(1.08, 0.2, 1.0).chosen(),
    wide(5, "HW_0535").shot(1.14, 0.4, 1.05).pick(4).chosen(),
    tall(5, "HW_0536").pick(5).label(2).chosen(),
    tall(5, "HW_0537").shot(1.1, 0.2, 1.0).reject().chosen(),
    wide(4, "HW_0538").shot(1.0, 0.0, 2.2).chosen(),
    wide(4, "HW_0539").shot(1.1, 0.3, 2.2).pick(4).chosen(),
    tall(12, "HW_0540").shot(1.0, 0.0, 1.6).pick(3).chosen(),
    tall(12, "HW_0541").shot(1.1, 0.0, 1.6).reject().chosen(),
    wide(1, "HW_0542").shot(1.0, 0.0, 1.5).stars(2).chosen(),
    wide(9, "HW_0543").shot(1.0, 0.0, 0.5).pick(5).label(1).chosen(),
    wide(9, "HW_0544").shot(1.1, 0.3, 0.5).chosen(),
    tall(9, "HW_0545").shot(1.0, -0.2, 0.45).pick(4).chosen(),
    wide(2, "HW_0546").shot(1.0, 0.0, 0.8).reject(),
    wide(2, "HW_0547").shot(1.1, 0.2, 0.8),
    tall(2, "HW_0548").shot(1.0, 0.5, 0.8).pick(5).label(1).edited().chosen(),
    wide(13, "HW_0549").shot(1.0, 0.0, 0.5),
    wide(13, "HW_0550").shot(1.1, 0.2, 0.5).pick(3).chosen(),
    wide(14, "HW_0551").stars(1).chosen(),
    tall(6, "HW_0552"),
    wide(8, "HW_0553"),
];

const DEVELOP_SHOWN: &[(&str, State)] = &[("film:HW_0547", State::Hover), ("copySettings", State::Hover)];

/// The strip across the window in Develop with the side panels closed, and the toolbar under it.
pub fn develop(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let top = ui.max_rect().min;
    let rect = Rect::from_min_size(top, vec2(DEVELOP_W, DEFAULT));
    let mut k = Kit { s, ui, log, shown: DEVELOP_SHOWN };
    let source = Source { from: FROM, photos: PHOTOS, selected: "16 selected", open: "HW_0533.CR3" };
    strip(&mut k, rect, &source, &DAY, [0.32, 0.335], State::Normal);
    let bar = Rect::from_min_size(rect.left_bottom(), vec2(rect.width(), s.grid.footer_h));
    frame::toolbar(&mut k, bar, Module::Develop);
    bar.bottom()
}

// ---------------------------------------------------------------- four heights

/// As wide as the strip is between both side panels in a window of 2560.
pub const SIZES_W: f32 = 1842.0;

/// Photos with many marks first, so the largest strip shows them too, then the day's others.
fn mixed() -> Vec<Film<'static>> {
    let mut shots = vec![
        Film { cropped: true, exported: true, ..wide(0, "HW_0415").pick(5).label(1).edited().active() },
        Film { stack: "5", ..tall(5, "HW_0416").pick(4).chosen() },
        wide(11, "HW_0417").shot(1.0, 0.0, 0.9).reject().label(0).chosen(),
        Film { copy: "Copy 1", ..wide(7, "HW_0418").stars(3).edited() },
        Film { video: "0:42", kind: "MP4", ..wide(8, "HW_0419") },
        Film { stack: "2/5", ..tall(16, "HW_0420").reject() },
        tall(20, "HW_0421").pick(5).label(3),
    ];
    shots.extend(DAY.iter().filter(|f| !f.active));
    shots
}

/// The same photos at four heights.
pub fn sizes(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let top = ui.max_rect().min;
    ui.painter().add(paint::block(ui.painter(), ui.max_rect(), s.panel));
    let mut y = top.y;
    let names = [
        (
            "Smallest, 96 px",
            "Flag, stars, label and stack stay. Edited, cropped and exported show where there is room. The name shows under the pointer.",
            State::Normal,
        ),
        ("Default, 142 px", "The name and every mark.", State::Normal),
        ("Medium, 220 px", "The name and every mark. The pointer is on the top edge.", State::Hover),
        ("Largest, 360 px", "The name and every mark. The top edge is being dragged.", State::Pressed),
    ];
    let shots = mixed();
    for (i, (height, (name, what, edge))) in HEIGHTS.into_iter().zip(names).enumerate() {
        let line = Rect::from_min_size(pos2(top.x, y), vec2(SIZES_W, g.header_h));
        let rect = Rect::from_min_size(line.left_bottom(), vec2(SIZES_W, height));
        let mut child = ui.new_child(UiBuilder::new().id_salt(i).max_rect(line.union(rect)));
        let mut k = Kit { s, ui: &mut child, log: &mut *log, shown: &[] };
        caption(&mut k, line.with_min_x(line.left() + g.margin), name, what);
        let source = Source { from: FROM, photos: PHOTOS, selected: "18 selected", open: "HW_0415.CR3" };
        let part = SIZES_W / Size::of(s, height).pitch(s) / 100.0;
        strip(&mut k, rect, &source, &shots, [0.24, 0.24 + part], edge);
        y = rect.bottom() + g.gutter;
    }
    y - top.y
}

/// A name and what it shows, over the picture they belong to.
fn caption(k: &mut Kit<'_>, line: Rect, name: &str, what: &str) {
    let g = k.s.grid;
    let y = line.bottom() - g.number_h / 2.0 - g.step;
    let (strong, dim) = (k.strong(), k.dim());
    let r = Rect::from_min_size(pos2(line.left(), line.top()), vec2(k.wide(name) + g.margin, line.height()));
    k.text(r, Align::Min, y, strong, name);
    if !what.is_empty() {
        k.text(Rect::from_min_max(r.right_top(), line.max), Align::Min, y, dim, what);
    }
}

// ---------------------------------------------------------------- three ways to show a flag

const FLAG_CELLS: usize = 12;
pub const FLAGS_W: f32 = 1450.0;

/// Twelve photos of a ceremony: picks, rejects and plain ones, bright and dark, some selected.
const CEREMONY: [Film<'static>; FLAG_CELLS] = [
    wide(15, "HW_0601").shot(1.0, 0.0, 1.8),
    wide(15, "HW_0602").shot(1.1, 0.3, 1.8).pick(3),
    tall(5, "HW_0603").reject(),
    tall(5, "HW_0604").shot(1.1, 0.2, 1.0).pick(4).label(2),
    wide(4, "HW_0605").shot(1.0, 0.0, 2.2).chosen(),
    wide(4, "HW_0606").shot(1.1, 0.3, 2.2).pick(5).edited().active(),
    tall(12, "HW_0607").shot(1.0, 0.0, 1.6).pick(4).chosen(),
    wide(1, "HW_0608").shot(1.0, 0.0, 1.5).reject().label(0).chosen(),
    wide(9, "HW_0609").shot(1.0, 0.0, 0.5),
    wide(9, "HW_0610").shot(1.1, 0.3, 0.5).reject(),
    tall(9, "HW_0611").shot(1.0, -0.2, 0.45).pick(5).label(3),
    wide(13, "HW_0612").shot(1.0, 0.0, 0.5).label(1),
];

/// A, B and C: the same strip with three treatments of picked and rejected.
pub fn flags(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let top = ui.max_rect().min;
    ui.painter().add(paint::block(ui.painter(), ui.max_rect(), s.panel));
    let mut y = top.y;
    let names = [
        ("A", "Picked: a white foot under the photo. Rejected: a black foot, and the photo is darkened."),
        ("B", "Picked: the whole frame is raised, with a light edge. Rejected: the frame has a black edge, and the photo is darkened."),
        ("C", "Picked: a white left side. Rejected: a red left side, and the photo is darkened."),
    ];
    for (i, (look, (name, what))) in style::FLAGS.iter().zip(names).enumerate() {
        let line = Rect::from_min_size(pos2(top.x + g.margin, y), vec2(FLAGS_W - 2.0 * g.margin, g.header_h));
        let mut child = ui.new_child(UiBuilder::new().id_salt(i).max_rect(line));
        let mut k = Kit { s: look, ui: &mut child, log: &mut *log, shown: &[] };
        caption(&mut k, line, name, what);
        let size = Size::of(look, DEFAULT);
        let well = Rect::from_min_size(pos2(top.x, line.bottom()), vec2(FLAGS_W, size.cell.y + 2.0 * g.step));
        k.p().add(paint::block(k.p(), well, look.canvas));
        cells(&mut k, well.shrink2(vec2(g.margin, g.step)), &size, &CEREMONY);
        y = well.bottom() + g.step;
    }
    y + g.step - top.y
}

// ---------------------------------------------------------------- every condition

pub const CELLS_W: f32 = 2208.0;
const PAIRS: usize = 8;

const CELLS_SHOWN: &[(&str, State)] = &[
    ("Hover:0", State::Hover),
    ("Hover:1", State::Hover),
    ("Selected, hover:0", State::Hover),
    ("Selected, hover:1", State::Hover),
    ("Keyboard focus:0", State::Focused),
    ("Keyboard focus:1", State::Focused),
    ("Focus on the active photo:0", State::Focused),
    ("Focus on the active photo:1", State::Focused),
    ("Stack count, hover:0:stack", State::Hover),
    ("Stack count, hover:1:stack", State::Hover),
];

type Change = fn(Film<'static>) -> Film<'static>;

/// One cell of the strip for every condition, landscape and portrait.
pub fn conditions(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let top = ui.max_rect().min;
    ui.painter().add(paint::block(ui.painter(), ui.max_rect(), s.panel));
    let size = Size::of(s, DEFAULT);
    let pitch = size.pitch(s);
    let mut k = Kit { s, ui, log, shown: CELLS_SHOWN };
    let left = top.x + g.margin;
    let block = size.cell.y + g.header_h;
    let across = CELLS_W - 2.0 * g.margin;

    // every flag in every way to be chosen, without a label and with each of the five
    let mut y = top.y;
    let flags: [(&str, Change); 3] = [("Unflagged", |f| f), ("Picked", |f| f.pick(0)), ("Rejected", Film::reject)];
    let ways: [(&str, Change); 3] = [("plain", |f| f), ("selected", Film::chosen), ("active", Film::active)];
    let scenes = [
        wide(5, "HW_0621"),
        tall(4, "HW_0622").shot(1.0, 0.0, 2.0),
        wide(9, "HW_0623").shot(1.0, 0.0, 0.5),
        tall(12, "HW_0624").shot(1.0, 0.0, 1.6),
        wide(1, "HW_0625").shot(1.0, 0.0, 1.5),
        tall(9, "HW_0626").shot(1.0, 0.0, 0.5),
    ];
    let wide_block = scenes.len() as f32 * pitch - g.film_gap;
    let step = wide_block + (across - ways.len() as f32 * wide_block) / (ways.len() - 1) as f32;
    for (flag, flagged) in flags {
        for (col, (way, chosen)) in ways.iter().enumerate() {
            let mut shots = scenes.map(|f| chosen(flagged(f)));
            for (i, f) in shots.iter_mut().enumerate() {
                f.label = i.checked_sub(1);
            }
            let at = pos2(left + col as f32 * step, y);
            run(&mut k, at, &format!("{flag}, {way}"), "No label, then red, yellow, green, blue and purple", &shots, &size);
        }
        y += block;
    }

    let (a, b) = (wide(5, "HW_0611"), tall(5, "HW_0612"));
    let pair = |f: Change| vec![f(a), f(b)];
    let pairs = [
        ("Plain", pair(|f| f)),
        ("Hover", pair(|f| f)),
        ("Selected", pair(Film::chosen)),
        ("Selected, hover", pair(Film::chosen)),
        ("Active", pair(Film::active)),
        ("Active, others selected", vec![a.active(), b.chosen()]),
        ("Keyboard focus", pair(|f| f)),
        ("Focus on the active photo", pair(Film::active)),
        ("0 stars", pair(|f| f)),
        ("1 star", pair(|f| f.stars(1))),
        ("2 stars", pair(|f| f.stars(2))),
        ("3 stars", pair(|f| f.stars(3))),
        ("4 stars", pair(|f| f.stars(4))),
        ("5 stars", pair(|f| f.stars(5))),
        ("Pick", pair(|f| f.pick(0))),
        ("Reject", pair(Film::reject)),
        ("Edited", pair(Film::edited)),
        ("Cropped", pair(|f| Film { cropped: true, ..f.edited() })),
        ("Exported", pair(|f| Film { exported: true, ..f })),
        ("Every mark at once", pair(|f| Film { cropped: true, exported: true, ..f.pick(5).label(3).edited() })),
        ("Virtual copy", pair(|f| Film { copy: "Copy 1", ..f })),
        ("Stack, closed", pair(|f| Film { stack: "5", ..f })),
        ("Stack, open", vec![Film { stack: "1/5", ..a }, Film { stack: "2/5", ..b }]),
        ("Stack count, hover", pair(|f| Film { stack: "5", ..f })),
        ("Small preview, loading", pair(|f| Film { file: File::Loading, ..f })),
        ("File away", pair(|f| Film { file: File::Away, ..f })),
        ("Unreadable file", pair(|f| Film { file: File::Unreadable, ..f })),
        ("Video", pair(|f| Film { video: "0:42", kind: "MP4", ..f })),
        ("File names off", pair(|f| f)),
    ];
    let gap = (across - PAIRS as f32 * (2.0 * pitch - g.film_gap)) / (PAIRS - 1) as f32;
    let stride = 2.0 * pitch - g.film_gap + gap;
    for (i, (name, shots)) in pairs.iter().enumerate() {
        let at = pos2(left + (i % PAIRS) as f32 * stride, y + (i / PAIRS) as f32 * block);
        let own = if *name == "File names off" { Size::with(s, DEFAULT, false) } else { size };
        run(&mut k, at, name, "", shots, &own);
    }

    // a drag, beside the last pair: two photos on their way to a new place
    y += (pairs.len() / PAIRS) as f32 * block;
    y += block;
    let shots = [
        wide(15, "HW_0631").shot(1.0, 0.0, 1.8),
        wide(5, "HW_0632").pick(4).active(),
        tall(5, "HW_0633").chosen(),
        wide(4, "HW_0634").shot(1.0, 0.0, 2.0),
        tall(12, "HW_0635").reject(),
        wide(9, "HW_0636").shot(1.0, 0.0, 0.5),
    ];
    run(&mut k, pos2(left, y), "Dragged to a new place", "The blue line shows where they land", &shots, &size);
    let x = left + 5.0 * pitch - g.film_gap / 2.0;
    let line = Rect::from_min_max(pos2(x - g.border, y + g.header_h), pos2(x + g.border, y + block));
    k.p().add(paint::block(k.p(), line, k.s.focus));
    let words = "2 photos";
    let tag = Rect::from_min_size(pos2(x + g.gutter, line.center().y), vec2(k.key_w(words), g.number_h));
    k.p().add(paint::face(k.p(), tag, k.round(), &k.s.go.normal));
    let t = k.body();
    k.text(tag, Align::Center, tag.center().y, t, words);

    // a strip that has no photos says why
    for (i, (name, why)) in [
        ("Empty folder", "No photos"),
        ("Filter at work", "No photos match the filters (View → Clear Filters)"),
        ("Map, with a Location Filter", "No photos match the Location Filter"),
    ]
    .into_iter()
    .enumerate()
    {
        let w = (across - step - 2.0 * gap) / 3.0;
        let x = (left + step + i as f32 * (w + gap)).round();
        caption(&mut k, Rect::from_min_size(pos2(x, y), vec2(w, g.header_h)), name, "");
        let room = Rect::from_min_size(pos2(x, y + g.header_h), vec2(w.floor(), size.cell.y));
        k.p().add(paint::block(k.p(), room, k.s.canvas));
        let t = k.dim();
        k.text(room, Align::Center, room.center().y, t, why);
    }
    y + block + g.margin - top.y
}

/// A caption, and `shots` side by side under it.
fn run(k: &mut Kit<'_>, at: Pos2, name: &str, what: &str, shots: &[Film<'_>], size: &Size) {
    let g = k.s.grid;
    let w = shots.len() as f32 * size.pitch(k.s) - g.film_gap;
    caption(k, Rect::from_min_size(at, vec2(w, g.header_h)), name, what);
    let well = Rect::from_min_size(at + vec2(0.0, g.header_h), vec2(w, size.cell.y));
    k.p().add(paint::block(k.p(), well, k.s.canvas));
    for (i, f) in shots.iter().enumerate() {
        let r = Rect::from_min_size(well.min + vec2(i as f32 * size.pitch(k.s), 0.0), size.cell);
        k.film(r, &format!("{name}:{i}"), f, size);
    }
}
