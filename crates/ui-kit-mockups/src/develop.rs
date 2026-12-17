//! Screen 1: the Develop right panel, with the sections open that the owner keeps open.

use std::collections::{BTreeMap, BTreeSet};

use egui::{Align, CornerRadius, Rect, Ui, pos2, vec2};

use crate::icons::Icon;
use crate::kit::{Is, Kit, Log, Mark, PLAIN, Slider};
use crate::paint;
use crate::style::{self, Backing, SATURATION, State, Style, TEMP, TINT, Track, VIBRANCE};

/// The space this panel has on a 2560 x 1600 screen.
pub const SIZE: [f32; 2] = [450.0, 1444.0];

pub(crate) const fn centred(id: &'static str, label: &'static str, track: Track) -> Slider {
    Slider { id, label, min: -100.0, max: 100.0, reset: 0.0, rest: Some(0.0), decimals: 0, signed: true, log: false, track }
}
pub(crate) const fn amount(id: &'static str, label: &'static str, reset: f32, track: Track) -> Slider {
    Slider { id, label, min: 0.0, max: 100.0, reset, rest: Some(reset), decimals: 0, signed: false, log: false, track }
}

const WHITE_BALANCE: &[Slider] = &[
    Slider { min: 2000.0, max: 50000.0, reset: 5458.0, rest: None, signed: false, log: true, ..centred("temp", "Temp", TEMP) },
    Slider { min: -150.0, max: 150.0, rest: None, ..centred("tint", "Tint", TINT) },
];
const TONE: [&[Slider]; 2] = [
    &[Slider { min: -5.0, max: 5.0, decimals: 2, ..centred("exposure", "Exposure", Track::Rise) }, centred("contrast", "Contrast", Track::Fall)],
    &[
        centred("highlights", "Highlights", Track::Rise),
        centred("shadows", "Shadows", Track::Rise),
        centred("whites", "Whites", Track::Rise),
        centred("blacks", "Blacks", Track::Rise),
    ],
];
const PRESENCE: [&[Slider]; 2] = [
    &[centred("texture", "Texture", Track::Plain), centred("clarity", "Clarity", Track::Fall), centred("dehaze", "Dehaze", Track::Plain)],
    &[centred("vibrance", "Vibrance", VIBRANCE), centred("saturation", "Saturation", SATURATION)],
];
const MIXER: &[Slider] = &[
    centred("red", "Red", style::RED),
    centred("orange", "Orange", style::ORANGE),
    centred("yellow", "Yellow", style::YELLOW),
    centred("green", "Green", style::GREEN),
    centred("aqua", "Aqua", style::AQUA),
    centred("blue", "Blue", style::BLUE),
    centred("purple", "Purple", style::PURPLE),
    centred("magenta", "Magenta", style::MAGENTA),
];
const SHARPENING: &[Slider] = &[
    Slider { max: 150.0, ..amount("sharpen", "Amount", 40.0, Track::Rise) },
    Slider { min: 0.5, max: 3.0, decimals: 1, ..amount("radius", "Radius", 1.0, Track::Rise) },
    amount("sharpenDetail", "Detail", 25.0, Track::Rise),
    amount("masking", "Masking", 0.0, Track::Fall),
];
const DENOISE: &[Slider] = &[amount("denoise", "Amount", 0.0, Track::Rise)];
const NOISE: [&[Slider]; 2] = [
    &[
        amount("luminance", "Luminance", 0.0, Track::Rise),
        amount("luminanceDetail", "Detail", 50.0, Track::Rise),
        amount("luminanceContrast", "Contrast", 0.0, Track::Rise),
    ],
    &[
        amount("color", "Color", 25.0, Track::Rise),
        amount("colorDetail", "Detail", 50.0, Track::Rise),
        amount("smoothness", "Smoothness", 50.0, Track::Rise),
    ],
];

/// The states one picture shows at once: a hover, a drag and a number being typed.
pub const SHOWN: &[(&str, State)] = &[("exposure", State::Hover), ("highlights", State::Pressed), ("clarity", State::Focused)];

/// What the panel holds. All of it is invented.
pub struct Model {
    pub values: BTreeMap<&'static str, f32>,
    pub open: BTreeSet<&'static str>,
    pub ticks: BTreeMap<&'static str, bool>,
    pub chosen: BTreeMap<&'static str, usize>,
    /// Sliders that cannot be used on this photo.
    pub off: Vec<&'static str>,
}

impl Default for Model {
    fn default() -> Self {
        Model {
            values: BTreeMap::from([
                ("temp", 5458.0),
                ("tint", 15.0),
                ("exposure", 0.35),
                ("highlights", -42.0),
                ("shadows", 18.0),
                ("blacks", -6.0),
                ("clarity", 12.0),
                ("vibrance", 9.0),
                ("orange", -8.0),
                ("yellow", -15.0),
                ("green", -20.0),
                ("blue", 6.0),
            ]),
            open: BTreeSet::from(["Basic", "Color Mixer", "Detail", "Retouch"]),
            ticks: BTreeMap::from([("remove", true), ("fix", true), ("autosync", true)]),
            chosen: BTreeMap::from([("channel", 1)]),
            off: vec!["dehaze"],
        }
    }
}

struct Screen<'a> {
    k: Kit<'a>,
    m: &'a mut Model,
    x: f32,
    y: f32,
}

/// Draws the whole panel into `ui`.
pub fn show(ui: &mut Ui, s: &Style, m: &mut Model, shown: &[(&str, State)], log: &mut Log) {
    let area = ui.max_rect();
    let g = s.grid;
    let p = ui.painter();
    p.add(paint::block(p, area, s.panel));
    let footer = area.with_min_y(area.bottom() - g.footer_h);
    let mut top = Screen { k: Kit { s, ui, log, shown }, m, x: area.left(), y: area.top() };
    top.histogram();
    top.tools();
    let start = top.y;
    top.footer(footer);

    let room = Rect::from_min_max(pos2(area.left(), start), pos2(area.right(), footer.top()));
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(room).id_salt("sections"));
    inner.set_clip_rect(room.intersect(ui.clip_rect()));
    let mut body = Screen { k: Kit { s, ui: &mut inner, log, shown }, m, x: area.left(), y: start };
    body.sections();
}

/// The histogram and the tool strip, which stay at the top of the column whatever tool is in use.
/// Returns the y below them.
pub fn head(k: &mut Kit<'_>, m: &mut Model, at: egui::Pos2) -> f32 {
    let mut s = Screen { k: Kit { s: k.s, ui: &mut *k.ui, log: &mut *k.log, shown: k.shown }, m, x: at.x, y: at.y };
    s.histogram();
    s.tools();
    s.y
}

/// The histogram alone, for a column without tools. Returns the y below it.
pub fn histogram(k: &mut Kit<'_>, m: &mut Model, at: egui::Pos2) -> f32 {
    let mut s = Screen { k: Kit { s: k.s, ui: &mut *k.ui, log: &mut *k.log, shown: k.shown }, m, x: at.x, y: at.y };
    s.histogram();
    s.y
}

/// The bar at the foot of the column.
pub fn foot(k: &mut Kit<'_>, m: &mut Model, bar: Rect) {
    let mut s = Screen { k: Kit { s: k.s, ui: &mut *k.ui, log: &mut *k.log, shown: k.shown }, m, x: bar.left(), y: bar.top() };
    s.footer(bar);
}

impl Screen<'_> {
    /// A part of the control column, `top` to `top + h`.
    fn control(&self, from: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(self.x + self.k.s.grid.control_x() + from, self.y), vec2(w, h))
    }
    fn left(&self) -> f32 {
        self.x + self.k.s.grid.margin
    }
    fn right(&self) -> f32 {
        self.x + self.k.s.grid.panel_w() - self.k.s.grid.margin
    }
    fn ticked(&mut self, left: f32, y: f32, id: &'static str, text: &str, strong: bool) -> f32 {
        let mut on = self.m.ticks.get(id).copied().unwrap_or(false);
        let (_, end) = self.k.tick(left, y, id, text, strong, &mut on, PLAIN);
        self.m.ticks.insert(id, on);
        end
    }
    fn choice(&mut self, rect: Rect, id: &'static str, items: &[Mark<'_>]) {
        let chosen = self.m.chosen.get(id).copied().unwrap_or(0);
        if let Some(i) = self.k.segments(rect, id, items, Some(chosen), true) {
            self.m.chosen.insert(id, i);
        }
    }
    fn sliders(&mut self, sets: &[&[Slider]], off: &[&str]) {
        self.y = self.k.sliders(self.x, self.y, sets, &mut self.m.values, off);
    }

    fn histogram(&mut self) {
        let g = self.k.s.grid;
        self.y += g.pad;
        let well = Rect::from_min_max(pos2(self.left(), self.y), pos2(self.right(), self.y + g.histogram_h));
        let p = self.k.p();
        p.add(paint::face(p, well, CornerRadius::same(g.radius), &self.k.s.well));
        let hole = well.shrink(g.line);
        if self.k.s.zone.a() > 0 {
            // the five tone ranges: Blacks, Shadows, Exposure, Highlights, Whites
            for share in [0.1, 0.3, 0.7, 0.9] {
                let x = (hole.left() + hole.width() * share).round();
                p.add(paint::block(p, Rect::from_min_size(pos2(x, hole.top()), vec2(g.line, hole.height())), self.k.s.zone));
            }
        }
        let px = p.pixels_per_point();
        let size = [(hole.width() * px).round() as usize, (hole.height() * px).round() as usize];
        let id = egui::Id::new(("histogram", self.k.s.name, size));
        let ctx = self.k.ui.ctx().clone();
        let picture = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
            let t = ctx.load_texture("histogram", paint::histogram(self.k.s, size), egui::TextureOptions::NEAREST);
            ctx.data_mut(|d| d.insert_temp(id, t.clone()));
            t
        });
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        self.k.p().image(picture.id(), hole, whole, egui::Color32::WHITE);

        // clipping: one key in each top corner
        let key = vec2(g.tick_row, g.number_h);
        for (id, name, to_left, at) in [
            ("clipShadows", "Show clipped shadows", true, pos2(well.left() + g.step + g.line, well.top() + g.step + g.line)),
            ("clipHighlights", "Show clipped highlights", false, pos2(well.right() - g.step - g.line - key.x, well.top() + g.step + g.line)),
        ] {
            let r = Rect::from_min_size(at, key);
            self.k.key(r, id, Mark::Text(""), PLAIN).on_hover_text(name);
            paint::clip_mark(self.k.p(), r.center(), g.pad, to_left, self.k.s.icon);
        }
        self.y = well.bottom();

        // tick box, reading and channel on one line, each where it was: left, centre, right
        let y = self.y + g.reading_row / 2.0;
        self.ticked(self.left(), y, "original", "Original Photo", false);
        let line = Rect::from_min_max(pos2(self.left(), y - g.control_h / 2.0), pos2(self.right(), y + g.control_h / 2.0));
        self.reading(line.shrink2(vec2(g.control_w / 4.0 + g.gutter, 0.0)), y);
        let side = (g.reading_row - g.control_h) / 2.0;
        self.y += side;
        let channel = self.control(g.control_w * 0.75, g.control_w / 4.0, g.control_h);
        self.k.dropdown(channel, "rgb", "RGB", PLAIN);
        self.y += g.reading_row - side;
    }

    fn reading(&mut self, room: Rect, y: f32) {
        let t = self.k.body();
        self.k.text(room, Align::Center, y, t, "R 75.7  G 74.1  B 54.1 %");
    }

    fn tools(&mut self) {
        let g = self.k.s.grid;
        let strip = Rect::from_min_max(pos2(self.left(), self.y), pos2(self.right(), self.y + g.form_row));
        self.choice(
            strip,
            "tool",
            &[
                Mark::Icon(Icon::Sliders, "Edit"),
                Mark::Icon(Icon::Crop, "Crop"),
                Mark::Icon(Icon::Eraser, "Remove"),
                Mark::Icon(Icon::RedEye, "Red Eye"),
                Mark::Icon(Icon::Mask, "Masking"),
                Mark::Icon(Icon::Reset, "Reset"),
            ],
        );
        self.y += g.form_row + g.pad;
    }

    /// A section's bar. True when the section is open.
    fn section(&mut self, title: &'static str) -> bool {
        let g = self.k.s.grid;
        let mut open = self.m.open.contains(title);
        if self.k.header(self.x, self.y, g.panel_w(), &format!("section:{title}"), title, open, PLAIN).clicked() {
            open = !open;
            if open {
                self.m.open.insert(title);
            } else {
                self.m.open.remove(title);
            }
        }
        self.y += g.header_h;
        open
    }

    /// A named group of sliders. `gap` is the space its caption takes above the first row.
    fn group(&mut self, name: &str, gap: f32, sets: &[&[Slider]], off: &[&str]) {
        let g = self.k.s.grid;
        let place = self.k.under();
        let top = self.y + gap - g.caption_first + g.step;
        let end = self.k.caption(self.x, top + (g.caption_first - g.step) / 2.0, name);
        self.y += gap;
        self.sliders(sets, off);
        self.k.tray(place, self.x, top, self.y + g.step, Some(end));
    }

    fn sections(&mut self) {
        let g = self.k.s.grid;
        if self.section("Basic") {
            self.y += g.pad;
            let w = (g.control_w - 2.0 * g.step) / 3.0;
            for (i, (id, name)) in [("auto", "Auto"), ("bw", "B&W"), ("hdr", "HDR")].into_iter().enumerate() {
                let r = self.control((w + g.step) * i as f32, w, g.control_h);
                self.k.key(r, id, Mark::Text(name), PLAIN);
            }
            self.y += g.control_h + g.pad;
            self.profile();
            self.y += g.control_h + g.pad;

            let place = self.k.under();
            let top = self.y - g.step;
            self.white_balance();
            self.y += g.control_h + g.step;
            self.sliders(&[WHITE_BALANCE], &[]);
            self.k.tray(place, self.x, top, self.y + g.step, None);

            let off = self.m.off.clone();
            self.group("Tone", g.caption, &TONE, &off);
            self.group("Presence", g.caption, &PRESENCE, &off);
            self.y += g.pad;
        }
        self.section("Tone Curve");
        if self.section("Color Mixer") {
            self.mixer();
        }
        self.section("Color Grading");
        if self.section("Detail") {
            self.detail();
        }
        self.section("Retouch");
    }

    fn profile(&mut self) {
        let g = self.k.s.grid;
        let y = self.y + g.control_h / 2.0;
        let half = g.control_w / 2.0;
        self.k.label(self.x, y, "Profile", self.k.s.ink);
        let r = self.control(0.0, half, g.control_h);
        self.k.dropdown(r, "profile", "Craft Colour", PLAIN);
        let browse = self.control(g.control_w - g.control_h, g.control_h, g.control_h);
        self.k.key(browse, "browse", Mark::Icon(Icon::ProfileGrid, "Browse profiles"), PLAIN);
        let note = Rect::from_min_max(pos2(r.right() + g.gutter, self.y), pos2(browse.left() - g.pad, r.bottom()));
        let t = self.k.dim();
        self.k.text(note, Align::Min, y, t, "on 074 R5 C");
    }

    /// The square tool key at the panel's left margin.
    fn margin_key(&mut self, id: &str, icon: Icon, name: &str) {
        let g = self.k.s.grid;
        let r = Rect::from_min_size(pos2(self.left(), self.y), vec2(g.control_h, g.control_h));
        self.k.key(r, id, Mark::Icon(icon, name), PLAIN);
    }

    fn white_balance(&mut self) {
        let g = self.k.s.grid;
        self.margin_key("eyedropper", Icon::Picker, "Pick a neutral colour on the photo");
        self.k.label(self.x, self.y + g.control_h / 2.0, "WB", self.k.s.ink);
        let r = self.control(0.0, g.control_w / 2.0, g.control_h);
        self.k.dropdown(r, "wb", "Custom", PLAIN);
    }

    fn mixer(&mut self) {
        let g = self.k.s.grid;
        self.y += g.pad;
        let whole = Rect::from_min_max(pos2(self.left(), self.y), pos2(self.right(), self.y + g.control_h));
        let tabs = self.k.s.card_tabs;
        if !tabs {
            self.choice(whole, "mixer", &[Mark::Text("Mixer"), Mark::Text("Point Color")]);
        }
        self.y += g.control_h + g.pad;

        let place = self.k.under();
        let top = self.y - g.step;
        if tabs {
            let chosen = self.m.chosen.get("mixer").copied().unwrap_or(0);
            if let Some(i) = self.k.tabs(self.x, top, "mixer", &["Mixer", "Point Color"], chosen) {
                self.m.chosen.insert("mixer", i);
            }
        }
        let wide = if tabs { g.track_w() } else { g.control_w };
        self.k.label(self.x, self.y + g.control_h / 2.0, "Adjust", self.k.s.ink);
        let r = self.control(0.0, wide, g.control_h);
        self.choice(r, "adjust", &[Mark::Text("HSL"), Mark::Text("Color")]);
        self.y += g.control_h + g.step;

        self.margin_key("onPhoto", self.k.s.on_photo, "Drag on the photo to adjust the colour under the pointer");
        let r = self.control(0.0, wide, g.control_h);
        self.choice(r, "channel", &[Mark::Text("Hue"), Mark::Text("Saturation"), Mark::Text("Luminance"), Mark::Text("All")]);
        self.y += g.control_h + g.step;
        self.sliders(&[MIXER], &[]);
        if tabs {
            self.k.tray_under_tabs(place, self.x, top, self.y + g.step);
        } else {
            self.k.tray(place, self.x, top, self.y + g.step, None);
        }
        self.y += g.pad;
    }

    fn detail(&mut self) {
        let g = self.k.s.grid;
        self.group("Sharpening", g.caption_first, &[SHARPENING], &[]);

        // the tick box is the group's name: it says what it turns on
        let place = self.k.under();
        let top = self.y + g.caption - g.caption_first + g.step;
        let y = top + (g.caption_first - g.step) / 2.0;
        let end = self.ticked(self.k.caption_x(self.x), y, "aiDenoise", "AI Denoise", true);
        self.k.caption_rule(self.x, y, end);
        self.y += g.caption;
        let on = self.m.ticks.get("aiDenoise").copied().unwrap_or(false);
        self.sliders(&[DENOISE], if on { &[] } else { &["denoise"] });
        self.k.tray(place, self.x, top, self.y + g.step, Some(end));

        self.group("Noise Reduction", g.caption, &NOISE, &[]);
        self.y += g.pad;
        let y = self.y + g.tick_row / 2.0;
        let x = self.x + g.control_x();
        self.ticked(x, y, "remove", "Remove Hot Pixels", false);
        self.ticked(x + g.control_w / 2.0, y, "fix", "Fix Hot and Dead Pixels", false);
        self.k.log.rows.push(("Remove Hot Pixels, Fix Hot and Dead Pixels".into(), y, Rect::NOTHING));
        self.y += g.tick_row + g.pad;
    }

    fn footer(&mut self, bar: Rect) {
        let s = self.k.s;
        let g = s.grid;
        let p = self.k.p();
        p.add(paint::block(p, bar, s.panel));
        if s.backing == Backing::Open {
            p.add(paint::block(p, bar.with_max_y(bar.top() + g.seam), s.seam));
        } else {
            p.add(paint::face(p, bar, CornerRadius::ZERO, &s.header.normal));
            p.add(paint::block(p, bar.with_max_y(bar.top() + g.line), s.seam));
        }
        let back = self.y;
        let h = g.footer_key;
        self.y = bar.top() + (bar.height() - h) / 2.0;
        // on the column grid, or from margin to margin with the switch first
        let (switch_x, from) =
            if s.wide_footer { (g.margin, g.margin + g.switch_w + g.gutter - g.control_x()) } else { (g.margin + g.label_w - g.switch_w, 0.0) };
        let w = (g.control_w - from - g.step) / 2.0;
        let mut on = self.m.ticks.get("autosync").copied().unwrap_or(false);
        let r = Rect::from_min_size(pos2(self.x + switch_x, self.y + (h - g.switch_h) / 2.0), vec2(g.switch_w, g.switch_h));
        self.k.switch(r, "autosync", "Auto Sync", &mut on, PLAIN);
        self.m.ticks.insert("autosync", on);
        let r = self.control(from, w, h);
        self.k.key(r, "sync", Mark::Text("Auto Sync"), Is { selected: on, enabled: true });
        let r = self.control(from + w + g.step, w, h);
        self.k.key(r, "reset", Mark::Text("Reset"), PLAIN);
        self.y = back;
    }
}
