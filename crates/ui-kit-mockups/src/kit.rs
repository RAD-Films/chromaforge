//! The parts. Each one takes its place from the grid and its look from the [`Style`]; a screen only
//! says what goes where. Raised parts can be pressed. Sunken parts can be typed in or hold content.

use std::collections::BTreeMap;
use std::sync::Arc;

use egui::epaint::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Painter, Rect, Response, Sense, Shape, Ui, pos2, vec2};

use crate::icons::{self, Icon};
use crate::paint;
use crate::style::{Backing, Caption, Face, Faces, State, Style, Track};

const SEMIBOLD: &str = "semibold";

/// Inter for everything, no text thickening, and the style's own text size as egui's default.
pub fn install(ctx: &egui::Context, s: &Style) {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        ("Inter", include_bytes!("../../../assets/fonts/Inter-Regular.ttf").as_slice()),
        (SEMIBOLD, include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf").as_slice()),
    ] {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "Inter".into());
    fonts.families.insert(FontFamily::Name(SEMIBOLD.into()), vec![SEMIBOLD.into(), "Inter".into()]);
    ctx.set_fonts(fonts);
    let mut v = egui::Visuals::dark();
    // as the app's `theme::apply_kind`: egui's dark default thickens and smears light text
    v.text_options.color_transfer_function = egui::epaint::FontColorTransferFunction::Off;
    v.panel_fill = s.panel;
    v.window_fill = s.window.top;
    v.window_stroke = egui::Stroke::new(s.grid.line, s.window.edge);
    v.menu_corner_radius = CornerRadius::same(s.grid.radius);
    v.window_corner_radius = CornerRadius::same(s.grid.radius);
    v.override_text_color = Some(s.ink);
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);
    ctx.set_theme(egui::Theme::Dark);
    let body = FontId::proportional(s.text.body);
    ctx.all_styles_mut(|style| {
        for font in style.text_styles.values_mut() {
            *font = body.clone();
        }
        style.animation_time = 0.0;
    });
}

/// One slider: what it is called, what it can be, and what its track shows.
#[derive(Clone, Copy, Debug)]
pub struct Slider {
    pub id: &'static str,
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    /// The value a double-click brings back.
    pub reset: f32,
    /// Where the lit span starts: the value a new photo has. `None`: it depends on the photo.
    pub rest: Option<f32>,
    pub decimals: usize,
    pub signed: bool,
    /// Even steps in ratio (colour temperature).
    pub log: bool,
    pub track: Track,
}

impl Slider {
    /// Where `v` sits on the track, 0 to 1.
    pub fn share(&self, v: f32) -> f32 {
        let t = if self.log { (v / self.min).ln() / (self.max / self.min).ln() } else { (v - self.min) / (self.max - self.min) };
        if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 }
    }
    fn value(&self, share: f32) -> f32 {
        let t = share.clamp(0.0, 1.0);
        let v = if self.log { self.min * (self.max / self.min).powf(t) } else { self.min + (self.max - self.min) * t };
        let k = 10f32.powi(self.decimals as i32);
        (v * k).round() / k
    }
    pub fn text(&self, v: f32) -> String {
        let t = format!("{v:.*}", self.decimals);
        if self.signed && v > 0.0 { format!("+{t}") } else { t }
    }
}

/// A painted piece of text: where its letters are, and the box it has to stay inside.
#[derive(Clone, Debug)]
pub struct Ink {
    pub text: String,
    pub rect: Rect,
    pub inside: Rect,
    pub elided: bool,
}

/// What a frame drew, for the density table and the tests.
#[derive(Clone, Debug, Default)]
pub struct Log {
    pub inks: Vec<Ink>,
    /// Rows in order: name, centre, and the track or bar they hold.
    pub rows: Vec<(String, f32, Rect)>,
}

/// What a part is told about itself.
#[derive(Clone, Copy, Debug)]
pub struct Is {
    pub selected: bool,
    pub enabled: bool,
}
pub const CHOSEN: Is = Is { selected: true, enabled: true };
pub const PLAIN: Is = Is { selected: false, enabled: true };
pub const OFF: Is = Is { selected: false, enabled: false };

/// What a key shows.
#[derive(Clone, Copy, Debug)]
pub enum Mark<'a> {
    Text(&'a str),
    /// An icon and its name (tooltip, screen reader).
    Icon(Icon, &'a str),
    /// An icon with its name beside it.
    Both(Icon, &'a str),
    /// A chip of colour, and its name.
    Chip(Color32, &'a str),
}

#[derive(Clone, Copy, Debug)]
pub struct Text {
    pub size: f32,
    pub strong: bool,
    pub color: Color32,
}

pub struct Kit<'a> {
    pub s: &'a Style,
    pub ui: &'a mut Ui,
    pub log: &'a mut Log,
    /// States to show whatever the pointer does, by id: how one picture holds a hover, a drag and typing.
    pub shown: &'a [(&'a str, State)],
}

impl Kit<'_> {
    pub fn p(&self) -> &Painter {
        self.ui.painter()
    }
    pub fn body(&self) -> Text {
        Text { size: self.s.text.body, strong: false, color: self.s.ink }
    }
    pub fn dim(&self) -> Text {
        Text { color: self.s.ink_dim, ..self.body() }
    }
    pub fn strong(&self) -> Text {
        Text { strong: true, ..self.body() }
    }
    pub fn round(&self) -> CornerRadius {
        CornerRadius::same(self.s.grid.radius)
    }
    pub fn touch(&mut self, rect: Rect, id: &str, sense: Sense) -> Response {
        let id = self.ui.id().with(id);
        self.ui.interact(rect, id, sense)
    }
    pub fn state(&self, id: &str, resp: &Response, is: Is) -> State {
        if !is.enabled {
            return State::Disabled;
        }
        if let Some((_, s)) = self.shown.iter().find(|(n, _)| *n == id) {
            return *s;
        }
        if resp.is_pointer_button_down_on() || resp.dragged() {
            State::Pressed
        } else if is.selected {
            State::Selected
        } else if resp.has_focus() {
            State::Focused
        } else if resp.hovered() {
            State::Hover
        } else {
            State::Normal
        }
    }
    pub fn ink(&self, state: State) -> Color32 {
        if state == State::Disabled { self.s.ink_off } else { self.s.ink }
    }

    /// One line of text in `inside`, its capitals centred on `y` and its baseline on a whole pixel, so
    /// every label, value and button on a row shares one baseline. Returns where the letters are.
    pub fn text(&mut self, inside: Rect, align: Align, y: f32, t: Text, text: &str) -> Rect {
        // Inter's capitals are 0.727 of its size
        const CAPS: f32 = 0.727;
        let family = if t.strong { FontFamily::Name(SEMIBOLD.into()) } else { FontFamily::Proportional };
        let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(FontId::new(t.size, family), t.color));
        job.wrap = TextWrapping { max_width: inside.width(), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
        let galley = self.p().layout_job(job);
        let base = galley.rows.first().and_then(|r| r.glyphs.first().map(|g| r.pos.y + g.pos.y)).unwrap_or_default();
        let px = self.p().pixels_per_point();
        let snap = |v: f32| (v * px).round() / px;
        let w = galley.size().x;
        let x = snap(match align {
            Align::Min => inside.left(),
            Align::Center => inside.center().x - w / 2.0,
            Align::Max => inside.right() - w,
        });
        let baseline = snap(y + t.size * CAPS / 2.0);
        let rect = Rect::from_min_max(pos2(x, baseline - t.size * CAPS), pos2(x + w, baseline));
        let elided = galley.elided;
        self.p().galley(pos2(x, baseline - base), galley, t.color);
        if !text.is_empty() {
            self.log.inks.push(Ink { text: text.to_owned(), rect, inside, elided });
        }
        if elided {
            // text that is cut off shows in full under the pointer
            self.touch(inside, &format!("full:{text}"), Sense::hover()).on_hover_text(text);
        }
        rect
    }

    pub fn icon(&self, centre: egui::Pos2, size: f32, icon: Icon, color: Color32) {
        icons::paint(self.p(), Rect::from_center_size(centre, vec2(size, size)), icon, color);
    }

    /// A raised key: a button, a tool, or one part of a switch. `quiet` text waits in the second ink.
    fn key_in(&mut self, faces: &Faces, [rect, content]: [Rect; 2], radius: CornerRadius, id: &str, what: Mark<'_>, is: Is, quiet: bool) -> Response {
        let resp = self.touch(rect, id, if is.enabled { Sense::click() } else { Sense::hover() });
        let (Mark::Text(name) | Mark::Icon(_, name) | Mark::Both(_, name) | Mark::Chip(_, name)) = what;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, is.enabled, is.selected, name));
        let state = self.state(id, &resp, is);
        let face = *faces.at(state);
        self.p().add(paint::face(self.p(), rect, radius, &face));
        match what {
            Mark::Text(text) => {
                let color = if quiet && state == State::Normal { self.s.ink_dim } else { self.ink(state) };
                // a square key holds one letter
                let pad = if content.width() <= self.s.grid.control_h { self.s.grid.step } else { self.s.grid.pad };
                let room = content.shrink2(vec2(pad, 0.0));
                self.text(room, Align::Center, content.center().y, Text { color, ..self.body() }, text);
                resp
            }
            Mark::Icon(icon, _) => {
                let color = match state {
                    State::Disabled => self.s.ink_off,
                    State::Normal => self.s.icon,
                    _ => self.s.ink,
                };
                let size = if content.height() > self.s.grid.control_h { self.s.grid.tool_icon } else { self.s.grid.icon };
                self.icon(content.center(), size, icon, color);
                resp.on_hover_text(name)
            }
            Mark::Both(icon, text) => {
                let g = self.s.grid;
                let color = if quiet && state == State::Normal { self.s.ink_dim } else { self.ink(state) };
                let at = pos2(content.left() + g.pad + g.icon / 2.0, content.center().y);
                self.icon(at, g.icon, icon, if state == State::Normal { self.s.icon } else { color });
                let room =
                    Rect::from_min_max(pos2(content.left() + g.pad + g.icon + g.step + 2.0 * g.line, content.top()), content.max - vec2(g.step, 0.0));
                self.text(room, Align::Min, content.center().y, Text { color, ..self.body() }, text);
                resp
            }
            Mark::Chip(color, _) => {
                let side = self.s.grid.tick - 2.0 * self.s.grid.line;
                let chip = Rect::from_center_size(content.center(), vec2(side, side));
                let color = if state == State::Disabled { color.lerp_to_gamma(self.s.panel, 0.65) } else { color };
                self.p().add(paint::plate(self.p(), chip, CornerRadius::same(2), color, color));
                resp.on_hover_text(name)
            }
        }
    }

    pub fn key(&mut self, rect: Rect, id: &str, what: Mark<'_>, is: Is) -> Response {
        let faces = self.s.key;
        self.key_in(&faces, [rect, rect], self.round(), id, what, is, false)
    }

    /// The default key of a window or a card: the one Enter presses.
    pub fn go(&mut self, rect: Rect, id: &str, text: &str, is: Is) -> Response {
        let faces = self.s.go;
        self.key_in(&faces, [rect, rect], self.round(), id, Mark::Text(text), is, false)
    }

    /// Joined keys of one width, one of them chosen. Returns the key that was clicked.
    pub fn segments(&mut self, rect: Rect, id: &str, items: &[Mark<'_>], chosen: Option<usize>, enabled: bool) -> Option<usize> {
        self.array(rect, id, &[items], chosen, enabled)
    }

    /// Joined keys in rows of one height; each row fills the whole width. They count from the top left.
    pub fn array(&mut self, rect: Rect, id: &str, rows: &[&[Mark<'_>]], chosen: Option<usize>, enabled: bool) -> Option<usize> {
        let r = self.s.grid.radius;
        let h = rect.height() / rows.len().max(1) as f32;
        let mut cells = Vec::new();
        for (j, items) in rows.iter().enumerate() {
            let w = rect.width() / items.len().max(1) as f32;
            let (first, last) = (j == 0, j + 1 == rows.len());
            for (i, item) in items.iter().enumerate() {
                let cell = Rect::from_min_size(rect.min + vec2(w * i as f32, h * j as f32), vec2(w, h));
                // neighbours share one outline
                let left = if i > 0 { cell.left() - self.s.grid.line } else { cell.left() };
                let top = if first { cell.top() } else { cell.top() - self.s.grid.line };
                let at = |x: bool, y: bool| if x && y { r } else { 0 };
                let (start, end) = (i == 0, i + 1 == items.len());
                let radius = CornerRadius { nw: at(start, first), sw: at(start, last), ne: at(end, first), se: at(end, last) };
                cells.push(([Rect::from_min_max(pos2(left, top), cell.max), cell], radius, *item));
            }
        }
        let faces = self.s.key;
        let mut clicked = None;
        // the chosen key last: its outline lies over its neighbours'
        let order = (0..cells.len()).filter(|i| Some(*i) != chosen).chain(chosen);
        for i in order {
            let Some((rects, radius, item)) = cells.get(i) else { continue };
            let is = Is { selected: Some(i) == chosen, enabled };
            if self.key_in(&faces, *rects, *radius, &format!("{id}:{i}"), *item, is, true).clicked() {
                clicked = Some(i);
            }
        }
        clicked
    }

    /// Tabs on top of the card whose top edge is `top`, sharing its whole width. The chosen one opens
    /// into the card: one surface, no line between them. Returns the tab that was clicked.
    pub fn tabs(&mut self, x: f32, top: f32, id: &str, items: &[&str], chosen: usize) -> Option<usize> {
        let g = self.s.grid;
        self.tabs_at([x + g.step, x + g.panel_w() - g.step], top, id, items, chosen)
    }

    /// [`Self::tabs`] from one x to another.
    pub fn tabs_at(&mut self, [from, to]: [f32; 2], top: f32, id: &str, items: &[&str], chosen: usize) -> Option<usize> {
        let w = (to - from) / items.len().max(1) as f32;
        let cells: Vec<[f32; 2]> = (0..items.len()).map(|i| [from + w * i as f32, w]).collect();
        self.tabs_on(&cells, top, id, items, chosen)
    }

    /// [`Self::tabs`] that each have their own start and width.
    pub fn tabs_on(&mut self, cells: &[[f32; 2]], top: f32, id: &str, items: &[&str], chosen: usize) -> Option<usize> {
        let g = self.s.grid;
        let round = CornerRadius { sw: 0, se: 0, ..self.round() };
        let mut clicked = None;
        // the chosen tab last: it lies in front
        for i in (0..items.len()).filter(|i| *i != chosen).chain([chosen]) {
            let (Some(name), Some([x, w])) = (items.get(i), cells.get(i)) else { continue };
            let cell = Rect::from_min_size(pos2(*x, top - g.control_h), vec2(*w, g.control_h));
            let is = Is { selected: i == chosen, enabled: true };
            let key = format!("{id}:{i}");
            let resp = self.touch(cell, &key, Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, is.selected, *name));
            let state = if is.selected { State::Selected } else { self.state(&key, &resp, is) };
            // neighbours share one outline, and so do a tab and the card
            let left = if i > 0 { cell.left() - g.line } else { cell.left() };
            let body = Rect::from_min_max(pos2(left, cell.top()), pos2(cell.right(), top + g.line));
            let face = *self.s.tab.at(state);
            self.p().add(paint::face(self.p(), body, round, &face));
            let ink = if is.selected {
                let join = Rect::from_min_max(pos2(body.left() + g.line, top), pos2(body.right() - g.line, top + g.line));
                self.p().add(paint::block(self.p(), join, face.bottom));
                self.strong()
            } else {
                Text { color: if state == State::Normal { self.s.ink_dim } else { self.s.ink }, ..self.body() }
            };
            self.text(cell.shrink2(vec2(g.pad, 0.0)), Align::Center, cell.center().y, ink, name);
            if resp.clicked() {
                clicked = Some(i);
            }
        }
        clicked
    }

    /// The tray under [`Self::tabs`], its top corners square where they meet the tabs.
    pub fn tray_under_tabs(&self, place: egui::layers::ShapeIdx, x: f32, top: f32, bottom: f32) {
        let g = self.s.grid;
        let r = Rect::from_min_max(pos2(x + g.step, top), pos2(x + g.panel_w() - g.step, bottom));
        self.p().set(place, paint::face(self.p(), r, CornerRadius { nw: 0, ne: 0, ..self.round() }, &self.s.tray));
    }

    /// A sunken drop-down: the choice, and a chevron at its right end.
    pub fn dropdown(&mut self, rect: Rect, id: &str, text: &str, is: Is) -> Response {
        let g = self.s.grid;
        let resp = self.touch(rect, id, if is.enabled { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, is.enabled, text));
        let state = self.state(id, &resp, is);
        self.p().add(paint::face(self.p(), rect, self.round(), self.s.field.at(state)));
        if state == State::Selected {
            // a list that is at work, such as a filter: the solid grey of every selection
            let [.., chosen] = self.s.row;
            self.p().add(paint::plate(self.p(), rect.shrink(g.line), self.round(), chosen, chosen));
        }
        let chevron = pos2(rect.right() - g.pad - g.tick / 2.0 + g.line, rect.center().y);
        self.icon(chevron, g.tick, Icon::ChevronDown, if is.enabled { self.s.icon } else { self.s.ink_off });
        let room = Rect::from_min_max(pos2(rect.left() + g.pad, rect.top()), pos2(chevron.x - g.pad, rect.bottom()));
        self.text(room, Align::Min, rect.center().y, Text { color: self.ink(state), ..self.body() }, text);
        resp
    }

    /// A sunken text field. `hint` text waits in the second ink; a focused field shows its caret.
    pub fn field(&mut self, rect: Rect, id: &str, text: &str, hint: bool, is: Is) -> Response {
        let g = self.s.grid;
        let resp = self.touch(rect, id, if is.enabled { Sense::click() } else { Sense::hover() });
        let state = self.state(id, &resp, is);
        self.p().add(paint::face(self.p(), rect, self.round(), self.s.field.at(state)));
        let color = if hint && is.enabled && state != State::Focused { self.s.ink_dim } else { self.ink(state) };
        let room = rect.shrink2(vec2(g.pad, 0.0));
        let r = self.text(room, Align::Min, rect.center().y, Text { color, ..self.body() }, text);
        if state == State::Focused {
            self.caret(r.right() + g.line, rect);
        }
        resp
    }

    pub fn caret(&self, x: f32, rect: Rect) {
        let h = self.s.grid.tick;
        let r = Rect::from_min_size(pos2(x.round(), (rect.center().y - h / 2.0).round()), vec2(self.s.grid.line, h));
        self.p().add(paint::block(self.p(), r, self.s.ink));
    }

    /// The number at the end of a slider row. Right aligned, so digits line up down the panel.
    pub fn number(&mut self, cell: Rect, text: &str, state: State) {
        let g = self.s.grid;
        let rect = Rect::from_center_size(cell.center(), vec2(cell.width(), g.number_h));
        // inside a recess the cell keeps clear of the recess's own outline
        let rect = if self.s.backing == Backing::Bay { rect.with_max_x(rect.right() - g.line) } else { rect };
        self.p().add(paint::face(self.p(), rect, self.round(), self.s.number.at(state)));
        let room = Rect::from_min_max(pos2(rect.left() + g.step, rect.top()), pos2(cell.right() - g.pad, rect.bottom()));
        let r = self.text(room, Align::Max, rect.center().y, Text { color: self.ink(state), ..self.body() }, text);
        if state == State::Focused {
            self.caret(r.right() + g.line, rect);
        }
    }

    /// A row's label: right aligned in the label column, right beside the control it names.
    pub fn label(&mut self, x: f32, y: f32, text: &str, color: Color32) {
        let g = self.s.grid;
        let room = Rect::from_min_max(pos2(x + g.margin, y - g.control_h / 2.0), pos2(x + g.margin + g.label_w, y + g.control_h / 2.0));
        self.text(room, Align::Max, y, Text { color, ..self.body() }, text);
    }

    /// The track of a slider row centred at `y`, in a panel that starts at `x`.
    pub fn track_rect(&self, x: f32, y: f32) -> Rect {
        let g = self.s.grid;
        Rect::from_min_size(pos2(x + g.control_x() + g.track_inset, y - g.track_h / 2.0), vec2(g.track_w(), g.track_h))
    }

    /// Label, track, number. Drag the track; double-click it to reset.
    pub fn slider(&mut self, x: f32, top: f32, spec: &Slider, value: &mut f32, is: Is) -> Response {
        let g = self.s.grid;
        let y = top + (g.slider_row / 2.0).floor();
        let track = self.track_rect(x, y);
        let control = Rect::from_min_size(pos2(x + g.control_x(), top), vec2(g.control_w, g.slider_row));
        let hit = control.with_max_x(control.right() - g.number_w);
        let resp = self.touch(hit, spec.id, if is.enabled { Sense::click_and_drag() } else { Sense::hover() });
        if is.enabled {
            if resp.double_clicked() {
                *value = spec.reset;
            } else if resp.dragged()
                && let Some(at) = resp.interact_pointer_pos()
            {
                *value = spec.value((at.x - track.left()) / track.width());
            }
        }
        let shown = *value;
        resp.widget_info(|| egui::WidgetInfo::slider(is.enabled, f64::from(shown), spec.label));
        let state = self.state(spec.id, &resp, is);
        if matches!(state, State::Hover | State::Pressed) && self.s.row_hover.a() > 0 {
            let hole = Rect::from_min_max(pos2(hit.left() + g.line, hit.top() + g.line), pos2(hit.right(), hit.bottom() - g.line));
            self.p().add(paint::block(self.p(), hole, self.s.row_hover));
        }
        let on = state != State::Disabled;
        self.label(x, y, spec.label, self.ink(state));
        let at = spec.share(*value);
        let stops = spec.track.stops(self.s);
        let rest = spec.rest.or(self.s.lit_all.then_some(spec.reset));
        paint::track(self.p(), self.s, track, &stops, rest.map(|v| spec.share(v)), at, on);
        // typing changes the number, so only the number shows it
        let grip = paint::Grip {
            state: if state == State::Focused { State::Normal } else { state },
            moved: (*value - spec.reset).abs() > f32::EPSILON,
            colour: paint::stop_at(&stops, at),
        };
        paint::thumb(self.p(), self.s, track.left() + track.width() * at, y, grip);
        let cell = Rect::from_min_max(pos2(control.right() - g.number_w, y - g.control_h / 2.0), pos2(control.right(), y + g.control_h / 2.0));
        self.number(cell, &spec.text(*value), state);
        self.log.rows.push((spec.label.to_owned(), y, track));
        resp
    }

    /// Sliders that belong together, with a smaller gap between `sets`. Returns the y below the last row.
    pub fn sliders(&mut self, x: f32, top: f32, sets: &[&[Slider]], values: &mut BTreeMap<&'static str, f32>, off: &[&str]) -> f32 {
        let g = self.s.grid;
        let mut y = top;
        for (i, set) in sets.iter().enumerate() {
            if i > 0 {
                if self.s.backing != Backing::Bay && self.s.caption == Caption::Rule {
                    let x0 = x + g.control_x();
                    paint::rule(self.p(), self.s, x0, x0 + g.control_w, y + g.divide / 2.0 - g.line);
                }
                y += g.divide;
            }
            if self.s.backing == Backing::Bay {
                self.bay(x, y, g.slider_row * set.len() as f32, set);
            }
            for spec in *set {
                let mut v = values.get(spec.id).copied().unwrap_or(spec.reset);
                let is = if off.contains(&spec.id) { OFF } else { PLAIN };
                self.slider(x, y, spec, &mut v, is);
                values.insert(spec.id, v);
                y += g.slider_row;
            }
        }
        y
    }

    /// The recess a set of tracks sits in: the number lane at its right end, and the line through the
    /// shared zero when every slider in it rests in the middle.
    fn bay(&self, x: f32, top: f32, h: f32, set: &[Slider]) {
        let g = self.s.grid;
        let p = self.p();
        let r = Rect::from_min_size(pos2(x + g.control_x(), top), vec2(g.control_w, h));
        p.add(paint::face(p, r, self.round(), &self.s.tray));
        let hole = r.shrink(g.line);
        let lane = Rect::from_min_max(pos2(r.right() - g.number_w, hole.top()), hole.max);
        p.add(paint::block(p, lane, self.s.lane));
        let centred = |s: &Slider| s.rest.is_some_and(|v| (s.share(v) - 0.5).abs() < 0.001);
        if set.iter().all(centred) {
            let mid = self.track_rect(x, top).center().x.floor();
            p.add(paint::block(p, Rect::from_min_max(pos2(mid, hole.top()), pos2(mid + g.line, hole.bottom())), self.s.axis));
        }
    }

    /// Keeps a place under what comes next, for [`Self::tray`].
    pub fn under(&self) -> egui::layers::ShapeIdx {
        self.p().add(Shape::Noop)
    }

    /// The sunken tray that holds a group, in the styles that have one. `name_end` is where the
    /// group's name ends, when it has one: the strip or the tab is drawn for it.
    pub fn tray(&self, place: egui::layers::ShapeIdx, x: f32, top: f32, bottom: f32, name_end: Option<f32>) {
        if self.s.backing != Backing::Tray {
            return;
        }
        let g = self.s.grid;
        let p = self.p();
        let tray = &self.s.tray;
        let r = Rect::from_min_max(pos2(x + g.step, top), pos2(x + g.panel_w() - g.step, bottom));
        let name_h = g.caption_first - g.step;
        let shape = match (self.s.caption, name_end) {
            (Caption::Strip, Some(_)) => {
                let strip = Rect::from_min_max(r.min + vec2(g.line, g.line), pos2(r.right() - g.line, top + name_h));
                let round = CornerRadius { sw: 0, se: 0, ..CornerRadius::same(g.radius.saturating_sub(1)) };
                Shape::Vec(vec![paint::face(p, r, self.round(), tray), paint::face(p, strip, round, &self.s.strip)])
            }
            (Caption::Tab, Some(end)) => {
                let body = r.with_min_y(top + name_h - 2.0 * g.line);
                let tab = Rect::from_min_max(r.min, pos2((end + g.pad).round(), body.top() + 2.0 * g.line));
                let round = CornerRadius { sw: 0, se: 0, ..self.round() };
                let open = Face { bottom: tray.top, under: Color32::TRANSPARENT, ..*tray };
                // the tray's own top edge goes where the tab joins it
                let join = Rect::from_min_max(pos2(tab.left() + g.line, body.top() - g.line), pos2(tab.right() - g.line, body.top() + 2.0 * g.line));
                Shape::Vec(vec![
                    paint::face(p, tab, round, &open),
                    paint::face(p, body, CornerRadius { nw: 0, ..self.round() }, tray),
                    paint::block(p, join, tray.top),
                ])
            }
            _ => paint::face(p, r, self.round(), tray),
        };
        p.set(place, shape);
    }

    /// Where a group's name starts, in a panel that starts at `x`.
    pub fn caption_x(&self, x: f32) -> f32 {
        let g = self.s.grid;
        x + if self.s.caption == Caption::Column { g.control_x() } else { g.margin }
    }

    /// A group's name, with a line to the right margin in the styles that draw one. Returns where it ends.
    pub fn caption(&mut self, x: f32, y: f32, text: &str) -> f32 {
        let g = self.s.grid;
        let half = (g.caption_first - g.step) / 2.0;
        let room = Rect::from_min_max(pos2(self.caption_x(x), y - half), pos2(x + g.panel_w() - g.margin, y + half));
        let r = self.text(room, Align::Min, y, self.strong(), text);
        self.caption_rule(x, y, r.right());
        r.right()
    }

    /// The line from a caption to the panel's right margin.
    pub fn caption_rule(&self, x: f32, y: f32, from: f32) {
        let g = self.s.grid;
        if self.s.backing != Backing::Bay && self.s.caption == Caption::Rule {
            paint::rule(self.p(), self.s, (from + g.pad).round(), x + g.panel_w() - g.margin, y);
        }
    }

    /// A tick box and its name, one target; `strong` when it names a group. Returns the response and where the name ends.
    pub fn tick(&mut self, left: f32, y: f32, id: &str, text: &str, strong: bool, on: &mut bool, is: Is) -> (Response, f32) {
        let (resp, end) = self.tick_as(left, y, id, text, strong, if *on { Some(Icon::Check) } else { None }, is);
        if resp.clicked() {
            *on = !*on;
        }
        (resp, end)
    }

    /// A tick box that shows `mark`: a tick, a dash when some of its photos have it, or nothing.
    pub fn tick_as(&mut self, left: f32, y: f32, id: &str, text: &str, strong: bool, mark: Option<Icon>, is: Is) -> (Response, f32) {
        let g = self.s.grid;
        let side = g.tick;
        let square = Rect::from_min_size(pos2(left, y - side / 2.0), vec2(side, side));
        // a group's name is short; measured in the other weight it would only fill the font atlas
        let need = if strong { 0.0 } else { self.wide(text) };
        let room =
            Rect::from_min_size(pos2(square.right() + g.pad, y - g.control_h / 2.0), vec2((g.control_w / 2.0 - side - g.pad).max(need), g.control_h));
        let ink = if is.enabled { self.s.ink } else { self.s.ink_off };
        let r = self.text(room, Align::Min, y, Text { color: ink, strong, ..self.body() }, text);
        // the whole name answers the pointer
        let resp = self.touch(square.union(r).expand2(vec2(0.0, g.step)), id, if is.enabled { Sense::click() } else { Sense::hover() });
        let checked = mark == Some(Icon::Check);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, is.enabled, checked, text));
        let state = self.state(id, &resp, is);
        self.p().add(paint::face(self.p(), square, CornerRadius::same(g.radius.min(2)), self.s.field.at(state)));
        if let Some(mark) = mark {
            self.icon(square.center(), side - 2.0 * g.line, mark, self.ink(state));
        }
        (resp, r.right())
    }

    /// A sunken slot with a raised cap: right and blue is on.
    pub fn switch(&mut self, rect: Rect, id: &str, name: &str, on: &mut bool, is: Is) -> Response {
        let resp = self.touch(rect, id, if is.enabled { Sense::click() } else { Sense::hover() });
        if resp.clicked() {
            *on = !*on;
        }
        let lit = *on;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, is.enabled, lit, name));
        let state = self.state(id, &resp, is);
        let mut slot = *self.s.field.at(state);
        if lit && state != State::Disabled {
            slot = Face { top: self.s.accent, bottom: self.s.accent, ..slot };
        }
        self.p().add(paint::face(self.p(), rect, self.round(), &slot));
        let half = vec2(rect.width() / 2.0, rect.height());
        let left = if lit { rect.center().x } else { rect.left() };
        let cap = Rect::from_min_size(pos2(left, rect.top()), half).shrink(2.0 * self.s.grid.line);
        let face = Face { under: Color32::TRANSPARENT, ..*self.s.cap.at(if state == State::Focused { State::Normal } else { state }) };
        self.p().add(paint::face(self.p(), cap, CornerRadius::same(self.s.grid.radius.min(2)), &face));
        resp
    }

    /// The bar that opens and closes a section.
    pub fn header(&mut self, x: f32, top: f32, w: f32, id: &str, title: &str, open: bool, is: Is) -> Response {
        let g = self.s.grid;
        let rect = Rect::from_min_size(pos2(x, top), vec2(w, g.header_h));
        let resp = self.touch(rect, id, Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, is.enabled, open, title));
        let state = self.state(id, &resp, is);
        self.p().add(paint::block(self.p(), rect.with_max_y(top + g.seam), self.s.seam));
        let bar = rect.with_min_y(top + g.seam);
        self.p().add(paint::face(self.p(), bar, CornerRadius::ZERO, self.s.header.at(state)));
        let y = bar.center().y;
        self.icon(pos2(x + g.margin + g.tick / 2.0, y), g.icon, if open { Icon::ChevronDown } else { Icon::ChevronRight }, self.ink(state));
        let room = Rect::from_min_max(pos2(x + g.margin + g.tick + g.pad, bar.top()), pos2(bar.right() - g.margin, bar.bottom()));
        self.text(room, Align::Min, y, Text { size: self.s.text.title, strong: false, color: self.ink(state) }, title);
        self.log.rows.push((title.to_owned(), top + g.header_h / 2.0, rect));
        resp
    }
}
