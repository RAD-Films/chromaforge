//! Masks: the panel, the brush's settings, and what lies on the photo.

use egui::{Color32, ColorImage, CornerRadius, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::develop::{self, amount, centred};
use crate::icons::{self, Icon};
use crate::kit::{CHOSEN, Is, Kit, Log, Mark, PLAIN, Slider};
use crate::paint;
use crate::panel::Panel;
use crate::photo::{self, Area};
use crate::pieces::{Row, Tail};
use crate::remove::around;
use crate::style::{self, HUE, SATURATION, State, Style, TEMP, TINT, Track};

const LIGHT: &[Slider] = &[
    Slider { min: -4.0, max: 4.0, decimals: 2, ..centred("maskExposure", "Exposure", Track::Rise) },
    centred("maskContrast", "Contrast", Track::Fall),
    centred("maskHighlights", "Highlights", Track::Rise),
    centred("maskShadows", "Shadows", Track::Rise),
    centred("maskWhites", "Whites", Track::Rise),
    centred("maskBlacks", "Blacks", Track::Rise),
];
const COLOR: &[Slider] = &[
    centred("maskTemp", "Temp", TEMP),
    centred("maskTint", "Tint", TINT),
    Slider { min: -180.0, max: 180.0, ..centred("maskHue", "Hue", HUE) },
    centred("maskSaturation", "Saturation", SATURATION),
];
const EFFECTS: &[Slider] = &[
    centred("maskTexture", "Texture", Track::Plain),
    centred("maskClarity", "Clarity", Track::Plain),
    centred("maskDehaze", "Dehaze", Track::Plain),
];
const EDGES: &[Slider] = &[amount("refineEdges", "Refine Edges", 0.0, Track::Plain), amount("maskFeather", "Feather", 0.0, Track::Plain)];
const WHOLE: &[Slider] = &[Slider { max: 200.0, ..amount("maskAmount", "Amount", 100.0, Track::Plain) }];

const EYE: Tail<'static> = Tail { icon: Icon::Eye, name: "The mask's effect is on", on_hover: false };
const EYE_OFF: Tail<'static> = Tail { icon: Icon::EyeOff, name: "The mask's effect is off", on_hover: false };
const DELETE: Tail<'static> = Tail { icon: Icon::Trash, name: "Delete", on_hover: true };
const LESS: Tail<'static> = Tail { icon: Icon::Minus, name: "Subtract from this mask", on_hover: true };
const MORE: Tail<'static> = Tail { icon: Icon::Plus, name: "Add to this mask", on_hover: true };
const LINKED: Tail<'static> = Tail { icon: Icon::Link, name: "Several photos share this mask", on_hover: false };
const PART: &[Tail<'static>] =
    &[Tail { icon: Icon::More, name: "Options", on_hover: true }, DELETE, Tail { icon: Icon::MaskInvert, name: "Invert", on_hover: true }];

pub const PANEL: &[(&str, State)] = &[
    ("maskExposure", State::Focused),
    ("maskShadows", State::Hover),
    ("maskSaturation", State::Pressed),
    ("mask:Subtract Object", State::Hover),
    ("newMask:7", State::Hover),
];

/// The Masks panel.
pub fn panel(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let mut p = Panel::new(ui, s, log, PANEL);
    let mut m = around(4);
    p.y = develop::head(&mut p.k, &mut m, pos2(p.x, p.y)) + g.step;

    // a kind starts a mask
    let card = p.card(Some(("Create New Mask", p.left())));
    let r = p.whole();
    let r = Rect::from_min_size(r.min, vec2(r.width(), 4.0 * g.control_h));
    let kinds: [&[Mark<'_>]; 4] = [
        &[Mark::Both(Icon::Object, "Object"), Mark::Both(Icon::Describe, "Describe"), Mark::Both(Icon::Subject, "Subject")],
        &[Mark::Both(Icon::Sky, "Sky"), Mark::Both(Icon::Background, "Background"), Mark::Both(Icon::People, "People")],
        &[Mark::Both(Icon::Tag, "Remembered"), Mark::Both(Icon::Brush, "Brush"), Mark::Both(Icon::Linear, "Linear")],
        &[Mark::Both(Icon::Radial, "Radial"), Mark::Both(Icon::Luminance, "Luminance"), Mark::Both(Icon::Picker, "Color")],
    ];
    p.k.array(r, "newMask", &kinds, None, true);
    p.y = r.bottom() + g.step;
    p.label("Describe");
    let w = 2.0 * g.number_w;
    let r = p.control(0.0, g.control_w - w - g.step);
    p.k.field(r, "describe", "e.g. sky, the red car, the road", true, PLAIN);
    let r = p.control(g.control_w - w, w);
    p.k.key(r, "aiModels", Mark::Text("AI Models…"), PLAIN);
    p.next();
    p.last();
    p.end(&card);

    // the masks on this photo, named after what made them
    let card = p.card(Some(("Masks", p.left() + g.tick + g.step)));
    let thumb = |area: Area| move |size: [usize; 2]| -> ColorImage { photo::mask(area, size) };
    let (sky, tree, brush, linear, radial) = (thumb(Area::Sky), thumb(Area::Tree), thumb(Area::Brush), thumb(Area::Linear), thumb(Area::Radial));
    let whole = [EYE, DELETE, LESS, MORE];
    let off = [EYE_OFF, DELETE, LESS, MORE];
    let shared = [EYE, DELETE, LESS, MORE, LINKED];
    let mut line =
        |row: Row<'_>, is: Is| p.row(&format!("mask:{}{}", if row.depth == 1 && row.name == "Sky" { "part " } else { "" }, row.name), &row, is);
    line(Row { fold: Some(true), picture: Some(&sky), name: "Sky", tail: &whole, ..Row::default() }, CHOSEN);
    line(Row { depth: 1, picture: Some(&sky), name: "Sky", tail: PART, ..Row::default() }, PLAIN);
    line(Row { depth: 1, picture: Some(&brush), name: "Add Brush", tail: PART, ..Row::default() }, PLAIN);
    line(Row { depth: 1, picture: Some(&tree), name: "Subtract Object", tail: PART, ..Row::default() }, PLAIN);
    line(Row { fold: Some(false), picture: Some(&linear), name: "Linear Gradient", end: "3 photos", tail: &shared, ..Row::default() }, PLAIN);
    line(Row { fold: Some(false), picture: Some(&radial), name: "Radial Gradient", tail: &off, quiet: true, ..Row::default() }, PLAIN);
    p.y += g.pad;
    // what the next kind does: a mask of its own, or a part of the chosen one
    let r = Rect::from_min_size(pos2(p.left(), p.y), vec2(g.label_w, g.control_h));
    p.k.key(r, "maskNew", Mark::Both(Icon::Plus, "New"), CHOSEN);
    let r = p.control(0.0, g.control_w);
    let parts = [
        Mark::Both(Icon::MaskAdd, "Add"),
        Mark::Both(Icon::MaskSubtract, "Subtract"),
        Mark::Both(Icon::MaskIntersect, "Intersect"),
        Mark::Both(Icon::MaskInvert, "Invert"),
    ];
    p.k.segments(r, "maskPart", &parts, None, true);
    p.next();
    p.last();
    p.end(&card);

    let card = p.card(None);
    p.values.insert("refineEdges", 20.0);
    p.off.push("maskFeather");
    p.sliders(&[EDGES]);
    p.end(&card);

    let card = p.card(None);
    let r = p.control(0.0, g.control_w);
    let mut on = true;
    p.k.tick(r.left(), r.center().y, "maskOverlay", "Show Overlay", false, &mut on, PLAIN);
    let w = 3.0 * g.form_row;
    let r = p.control(g.track_w() - w, w);
    let keys = [
        Mark::Chip(s.overlay, "Overlay Color and Opacity"),
        Mark::Icon(Icon::Stack, "Show all overlays"),
        Mark::Icon(Icon::More, "Mask Overlay Options"),
    ];
    p.k.segments(r, "overlay", &keys, None, true);
    p.next();
    p.label("Effect");
    let r = p.control(0.0, g.track_w());
    p.k.dropdown(r, "maskEffect", "Custom", PLAIN);
    p.next();
    p.sliders(&[WHOLE]);
    p.end(&card);

    p.values.extend([
        ("maskExposure", -0.45),
        ("maskHighlights", -30.0),
        ("maskShadows", 12.0),
        ("maskTemp", -8.0),
        ("maskSaturation", 18.0),
        ("maskDehaze", 10.0),
    ]);
    p.off.push("maskClarity");
    for (title, set) in [("Light", Some(LIGHT)), ("Color", Some(COLOR)), ("Color Grading", None), ("Effects", Some(EFFECTS))] {
        p.section(title, set.is_some(), &[]);
        if let Some(set) = set {
            let card = p.card(None);
            p.sliders(&[set]);
            p.end(&card);
        }
    }
    for title in ["Detail", "Curve", "Color Mixer", "Point Color"] {
        p.section(title, false, &[]);
    }
    let bar = Rect::from_min_size(pos2(p.x, p.y), vec2(p.width(), g.footer_h));
    let mut k = Kit { s, ui: &mut *p.k.ui, log: &mut *p.k.log, shown: &[] };
    develop::foot(&mut k, &mut m, bar);
    bar.bottom()
}

const STROKE: &[Slider] = &[
    Slider { min: 1.0, max: 250.0, ..amount("brushSize", "Size", 20.0, Track::Plain) },
    amount("brushFeather", "Feather", 50.0, Track::Plain),
    amount("brushFlow", "Flow", 100.0, Track::Plain),
];
const DENSITY: &[Slider] = &[amount("brushDensity", "Density", 100.0, Track::Plain)];

/// The brush: what paints on the left, what erases on the right, each with settings of its own.
pub fn brush(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let mut p = Panel::new(ui, s, log, &[]);
    let top = p.y;
    p.section("Brush", true, &[]);
    let done =
        Rect::from_min_size(pos2(p.right() - g.label_w, top + g.seam + (g.header_h - g.seam - g.control_h) / 2.0), vec2(g.label_w, g.control_h));
    p.k.key(done, "brushDone", Mark::Text("Done"), PLAIN);

    let (x, y) = (p.x, p.y);
    let mut below = y;
    for (side, (name, icon, values, auto)) in
        [("Paint", Icon::Brush, [64.0, 35.0, 80.0], true), ("Erase", Icon::Eraser, [22.0, 10.0, 100.0], false)].into_iter().enumerate()
    {
        let active = side == 0;
        let style = if active { &style::PAIR } else { &style::PAIR_WAITS };
        let shown: &[(&str, State)] =
            if active { &[("brushFeather", State::Pressed)] } else { &[("brushSize", State::Hover), ("autoMask", State::Hover)] };
        let from = x + side as f32 * (style.grid.panel_w() - style.grid.step);
        let mut child = p.k.ui.new_child(egui::UiBuilder::new().id_salt(name).max_rect(p.k.ui.max_rect()));
        let mut h = Panel::at(&mut child, style, &mut *p.k.log, shown, pos2(from, y));
        let card = h.card(None);
        // on the sliders' own columns: the key over the tracks, the two slots over the numbers
        let key = h.control(0.0, style.grid.track_w());
        h.k.key(key, name, Mark::Both(icon, name), if active { CHOSEN } else { PLAIN });
        if active {
            let slots = h.control(style.grid.control_w - g.number_w, g.number_w);
            h.k.segments(slots, "brushSlot", &[Mark::Text("A"), Mark::Text("B")], Some(0), true);
        }
        h.next();
        h.values = STROKE.iter().map(|s| s.id).zip(values).collect();
        h.sliders(&[STROKE]);
        let r = h.control(0.0, g.label_w);
        let mut on = auto;
        h.k.tick(r.left(), r.center().y, "autoMask", "Auto Mask", false, &mut on, PLAIN);
        h.next();
        h.last();
        h.end(&card);
        below = h.y;
    }
    p.y = below;
    let card = p.card(None);
    p.sliders(&[DENSITY]);
    let r = p.control(0.0, g.label_w);
    let mut on = false;
    p.k.tick(r.left(), r.center().y, "penPressure", "Pen Pressure", false, &mut on, PLAIN);
    p.next();
    p.last();
    p.end(&card);
    p.y
}

/// A thin line that reads on any photo: light, with a dark line on either side.
pub(crate) fn guide(k: &Kit<'_>, points: &[Pos2], dashed: bool) {
    let (w, light, dark) = (k.s.grid.line, k.s.guide, k.s.guide_shade);
    let p = k.p();
    if dashed {
        p.extend(egui::Shape::dashed_line(points, Stroke::new(3.0 * w, dark), k.s.grid.pad, k.s.grid.pad));
        p.extend(egui::Shape::dashed_line(points, Stroke::new(w, light), k.s.grid.pad, k.s.grid.pad));
    } else {
        p.add(egui::Shape::line(points.to_vec(), Stroke::new(3.0 * w, dark)));
        p.add(egui::Shape::line(points.to_vec(), Stroke::new(w, light)));
    }
}

pub(crate) fn handle(k: &Kit<'_>, at: Pos2) {
    let side = k.s.grid.handle;
    let r = Rect::from_min_size((at - vec2(side, side) / 2.0).round(), vec2(side, side));
    let p = k.p();
    p.add(paint::plate(p, r.expand(k.s.grid.line), CornerRadius::same(2), k.s.guide_shade, k.s.guide_shade));
    p.add(paint::block(p, r, k.s.guide));
}

/// A mask's pin: filled blue while the mask is selected.
pub(crate) fn pin(k: &mut Kit<'_>, at: Pos2, id: &str, icon: Icon, is: Is) {
    let g = k.s.grid;
    let r = Rect::from_min_size((at - vec2(g.pin, g.pin) / 2.0).round(), vec2(g.pin, g.pin));
    let resp = k.touch(r, id, Sense::click_and_drag());
    let state = k.state(id, &resp, is);
    let round = CornerRadius::same((g.pin / 2.0) as u8);
    let fill = match state {
        State::Selected => k.s.accent,
        State::Hover => k.s.row[2],
        _ => k.s.panel,
    };
    let p = k.p();
    p.add(paint::plate(p, r.expand(g.line), round, k.s.guide_shade, k.s.guide_shade));
    p.add(paint::plate(p, r, round, k.s.guide, k.s.guide));
    p.add(paint::plate(p, r.shrink(g.line), round, fill, fill));
    icons::paint(p, Rect::from_center_size(r.center(), vec2(g.tick, g.tick)), icon, Color32::WHITE);
}

/// How big the part of the window that holds the photo is here.
pub const PHOTO: [f32; 2] = [1200.0, 800.0];

/// Three masks on a photo. The linear gradient is selected and the pointer is on the radial one.
pub fn on_photo(ui: &mut Ui, s: &Style, log: &mut Log, overlay: bool) -> f32 {
    let area = Rect::from_min_size(ui.max_rect().min, vec2(PHOTO[0], PHOTO[1]));
    let mut k = Kit { s, ui, log, shown: &[("radial", State::Hover)] };
    if overlay {
        k.image(area, "overlaid", |size| photo::overlaid(Area::Linear, s.overlay, size));
    } else {
        k.photo(area, photo::LAVENDER);
    }
    let at = |u: f32, v: f32| (area.min + area.size() * vec2(u, v)).floor() + vec2(0.5, 0.5);

    let ring = |grow: f32| -> Vec<Pos2> {
        let ([cx, cy], [rx, ry], _) = photo::RADIAL;
        (0..=180)
            .map(|i| {
                let (y, x) = (i as f32 * 2.0).to_radians().sin_cos();
                area.min + area.size() * vec2(cx + rx * grow * x, cy + ry * grow * y)
            })
            .collect()
    };
    guide(&k, &ring(1.0), false);
    guide(&k, &ring(1.0 - photo::RADIAL.2), true);

    let [full, mid, none] = photo::LINEAR;
    for (v, dashed) in [(full, false), (mid, true), (none, false)] {
        guide(&k, &[at(0.0, v), at(1.0, v)], dashed);
    }
    let across = 0.46;
    handle(&k, at(across, full));
    handle(&k, at(across, none));
    pin(&mut k, at(across, mid), "linear", Icon::Linear, CHOSEN);

    let ([cx, cy], _, _) = photo::RADIAL;
    pin(&mut k, at(cx, cy), "radial", Icon::Radial, PLAIN);
    let [u, v] = photo::STROKE.0[0];
    pin(&mut k, at(u, v), "brush", Icon::Brush, PLAIN);
    k.tip(at(cx, cy).floor() + vec2(s.grid.pin, s.grid.pad), "Radial Gradient", "");
    area.bottom()
}
