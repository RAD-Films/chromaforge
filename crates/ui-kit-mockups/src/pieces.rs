//! More parts of the kit: fields with a job, choices, list rows, thumbnails, and what floats over the app.

use egui::{Align, Color32, ColorImage, CornerRadius, Rect, Response, Sense, Shape, Stroke, pos2, vec2};

use crate::icons::Icon;
use crate::kit::{Is, Kit, Mark, OFF, PLAIN, Text};
use crate::paint;
use crate::photo;
use crate::style::{Face, State};

/// A row of a list or a tree.
#[derive(Clone, Copy, Default)]
pub struct Row<'a> {
    /// How deep it sits in its tree.
    pub depth: u8,
    /// Whether it is open, when it holds other rows.
    pub fold: Option<bool>,
    pub icon: Option<Icon>,
    /// A tick box in front of the name: ticked, a dash when some of the photos have it, or empty.
    pub tick: Option<Option<Icon>>,
    /// A small picture in the icon's place: what to draw at the size it is asked for.
    pub picture: Option<&'a dyn Fn([usize; 2]) -> ColorImage>,
    pub name: &'a str,
    pub strong: bool,
    /// A count, a time or a note at the right end.
    pub end: &'a str,
    /// Icons at the right end, from the right.
    pub tail: &'a [Tail<'a>],
    /// Its name waits in the second ink: a step that is undone, a mask that is off.
    pub quiet: bool,
}

/// An icon at the end of a row.
#[derive(Clone, Copy)]
pub struct Tail<'a> {
    pub icon: Icon,
    pub name: &'a str,
    /// Shown only while the pointer is on the row.
    pub on_hover: bool,
}

/// One line of a menu.
#[derive(Clone, Copy)]
pub enum Item<'a> {
    Line,
    /// The name of the group below it.
    Head(&'a str),
    Pick {
        name: &'a str,
        keys: &'a str,
        ticked: bool,
        more: bool,
        is: State,
    },
}

/// What a photo's thumbnail says about it.
#[derive(Clone, Copy)]
pub struct Cell<'a> {
    pub scene: usize,
    pub name: &'a str,
    pub kind: &'a str,
    pub stars: usize,
    pub flag: Option<Icon>,
    pub label: Option<usize>,
    pub edited: bool,
    /// How many photos its stack holds.
    pub stack: &'a str,
}

impl Kit<'_> {
    /// `make`'s picture in `rect`, one pixel of it on each pixel of the screen.
    pub fn image(&mut self, rect: Rect, key: &str, make: impl FnOnce([usize; 2]) -> ColorImage) {
        let px = self.p().pixels_per_point();
        let size = [(rect.width() * px).round() as usize, (rect.height() * px).round() as usize];
        let id = egui::Id::new(("picture", key, size));
        let ctx = self.ui.ctx().clone();
        let picture = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
            let t = ctx.load_texture(key, make(size), egui::TextureOptions::NEAREST);
            ctx.data_mut(|d| d.insert_temp(id, t.clone()));
            t
        });
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        self.p().image(picture.id(), rect, whole, Color32::WHITE);
    }

    /// One of the demo photos.
    pub fn photo(&mut self, rect: Rect, scene: usize) {
        self.image(rect, &format!("photo {scene}"), |size| photo::of(scene, size));
    }

    /// Text on as many lines as it needs. Returns the y below the last one and where the last one ends.
    pub fn paragraph(&mut self, room: Rect, t: Text, text: &str) -> (f32, f32) {
        let g = self.s.grid;
        let galley = self.p().layout(text.to_owned(), egui::FontId::proportional(t.size), t.color, room.width());
        let lines: Vec<String> = galley.rows.iter().map(|r| r.text().trim_end().to_owned()).collect();
        let (mut y, mut end) = (room.top(), room.left());
        for line in lines {
            let r = Rect::from_min_size(pos2(room.left(), y), vec2(room.width(), g.leading));
            end = self.text(r, Align::Min, r.center().y.floor(), t, &line).right();
            y += g.leading;
        }
        (y, end)
    }

    /// A sunken field with a magnifier; a field with words in it can be cleared at its right end.
    pub fn search(&mut self, rect: Rect, id: &str, text: &str, hint: &str, is: Is) -> Response {
        let g = self.s.grid;
        let resp = self.touch(rect, id, if is.enabled { Sense::click() } else { Sense::hover() });
        let state = self.state(id, &resp, is);
        self.p().add(paint::face(self.p(), rect, self.round(), self.s.field.at(state)));
        let quiet = if is.enabled { self.s.icon } else { self.s.ink_off };
        let y = rect.center().y;
        self.icon(pos2(rect.left() + g.pad + g.tick / 2.0, y), g.tick, Icon::Search, quiet);
        let clear = pos2(rect.right() - g.pad - g.tick / 2.0 + g.line, y);
        let room = Rect::from_min_max(pos2(rect.left() + 1.5 * g.pad + g.tick, rect.top()), pos2(clear.x - g.pad, rect.bottom()));
        let (color, shown) = match (text.is_empty(), is.enabled) {
            (_, false) => (self.s.ink_off, if text.is_empty() { hint } else { text }),
            (true, _) => (self.s.ink_dim, hint),
            (false, _) => (self.s.ink, text),
        };
        let r = self.text(room, Align::Min, y, Text { color, ..self.body() }, shown);
        if !text.is_empty() {
            self.icon(clear, g.tick, Icon::Close, quiet);
        }
        if state == State::Focused {
            self.caret(if text.is_empty() { room.left() - g.line } else { r.right() + g.line }, rect);
        }
        resp
    }

    /// A sunken field of several lines, for a sentence.
    pub fn prompt(&mut self, rect: Rect, id: &str, text: &str, hint: &str, is: Is) -> Response {
        let g = self.s.grid;
        let resp = self.touch(rect, id, if is.enabled { Sense::click() } else { Sense::hover() });
        let state = self.state(id, &resp, is);
        self.p().add(paint::face(self.p(), rect, self.round(), self.s.field.at(state)));
        let room = rect.shrink2(vec2(g.pad, g.step));
        let (color, shown) = if text.is_empty() { (self.s.ink_dim, hint) } else { (self.s.ink, text) };
        let color = if is.enabled { color } else { self.s.ink_off };
        let (y, end) = self.paragraph(room, Text { color, ..self.body() }, shown);
        if state == State::Focused {
            let line = Rect::from_min_size(pos2(room.left(), y - g.leading), vec2(room.width(), g.leading));
            self.caret(if text.is_empty() { room.left() - g.line } else { end + g.line }, line);
        }
        resp
    }

    /// The height a prompt field needs for `lines` lines.
    pub fn prompt_h(&self, lines: f32) -> f32 {
        self.s.grid.leading * lines + 2.0 * self.s.grid.step
    }

    /// A field whose value needs another look: a red outline, and what to type right below it.
    pub fn alarm(&mut self, rect: Rect, advice: &str) {
        let g = self.s.grid;
        self.p().rect_stroke(rect, self.round(), Stroke::new(g.line, self.s.alarm), egui::StrokeKind::Inside);
        if !advice.is_empty() {
            let room = Rect::from_min_size(pos2(rect.left(), rect.bottom() + g.line), vec2(rect.width(), g.leading));
            self.text(room, Align::Min, room.center().y, Text { color: self.s.alarm_ink, ..self.body() }, advice);
        }
    }

    /// One of several choices, of which exactly one holds.
    pub fn radio(&mut self, left: f32, y: f32, id: &str, text: &str, on: bool, is: Is) -> (Response, f32) {
        let g = self.s.grid;
        let ring = Rect::from_min_size(pos2(left, y - g.tick / 2.0), vec2(g.tick, g.tick));
        let room = Rect::from_min_size(pos2(ring.right() + g.pad, y - g.control_h / 2.0), vec2(g.control_w / 2.0 - g.tick - g.pad, g.control_h));
        let color = if is.enabled { self.s.ink } else { self.s.ink_off };
        let r = self.text(room, Align::Min, y, Text { color, ..self.body() }, text);
        let resp = self.touch(ring.union(r).expand2(vec2(0.0, g.step)), id, if is.enabled { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, is.enabled, on, text));
        let state = self.state(id, &resp, is);
        let round = CornerRadius::same((g.tick / 2.0) as u8);
        let f = *self.s.field.at(state);
        let p = self.p();
        p.add(paint::plate(p, ring, round, f.edge, f.edge));
        p.add(paint::plate(p, ring.shrink(g.line), round, f.top, f.bottom));
        if on {
            let ink = self.ink(state);
            p.add(paint::plate(p, ring.shrink(g.step - g.line), round, ink, ink));
        }
        (resp, r.right())
    }

    /// Five stars in a sunken field: `lit` are given, `under` are under the pointer.
    pub fn stars(&mut self, rect: Rect, id: &str, lit: usize, under: usize, is: Is) -> Response {
        let g = self.s.grid;
        let resp = self.touch(rect, id, if is.enabled { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Slider, is.enabled, "Stars"));
        let state = self.state(id, &resp, is);
        self.p().add(paint::face(self.p(), rect, self.round(), self.s.field.at(state)));
        for i in 0..5 {
            let c = pos2(rect.left() + g.pad + g.icon / 2.0 + i as f32 * (g.icon + g.step), rect.center().y);
            let (icon, color) = match state {
                State::Disabled => (if i < lit { Icon::StarFilled } else { Icon::Star }, self.s.ink_off),
                _ if i < lit => (Icon::StarFilled, self.s.ink),
                _ if i < under => (Icon::Star, self.s.ink),
                _ => (Icon::Star, self.s.ink_off),
            };
            self.icon(c, g.icon, icon, color);
        }
        resp
    }

    /// The room five stars take.
    pub fn stars_w(&self) -> f32 {
        let g = self.s.grid;
        2.0 * g.pad + 5.0 * g.icon + 4.0 * g.step
    }

    /// A file type or a count on a dark plate. `right` is where it ends. Returns where it starts.
    pub fn badge(&mut self, right: f32, y: f32, text: &str) -> f32 {
        let g = self.s.grid;
        let w = self.badge_w(text);
        let r = Rect::from_min_size(pos2(right - w, y - g.badge_h / 2.0), vec2(w, g.badge_h));
        self.p().add(paint::plate(self.p(), r, CornerRadius::same(2), self.s.badge, self.s.badge));
        let t = self.body();
        self.text(r.shrink2(vec2(g.step, 0.0)), Align::Center, y, t, text);
        r.left()
    }

    pub fn badge_w(&self, text: &str) -> f32 {
        let g = self.s.grid;
        self.p().layout_no_wrap(text.to_owned(), egui::FontId::proportional(self.s.text.body), self.s.ink).size().x.ceil() + 2.0 * (g.step + g.line)
    }

    /// A row of a list, as wide as the card in a panel that starts at `x` and is `w` wide. Names start in
    /// one column; what opens a row stands left of it.
    pub fn row(&mut self, [x, top]: [f32; 2], [w, h]: [f32; 2], id: &str, row: &Row<'_>, is: Is) -> Response {
        let g = self.s.grid;
        let whole = Rect::from_min_size(pos2(x + g.step + g.line, top), vec2(w - 2.0 * (g.step + g.line), h));
        let resp = self.touch(whole, id, if is.enabled { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, is.enabled, is.selected, row.name));
        let state = self.state(id, &resp, is);
        let [hover, pressed, chosen] = self.s.row;
        let fill = match state {
            State::Hover => hover,
            State::Pressed => pressed,
            State::Selected => chosen,
            _ => Color32::TRANSPARENT,
        };
        self.p().add(paint::plate(self.p(), whole, CornerRadius::ZERO, fill, fill));
        if state == State::Focused {
            self.p().rect_stroke(whole, CornerRadius::ZERO, Stroke::new(g.line, self.s.focus), egui::StrokeKind::Inside);
        }
        let ink = match state {
            State::Disabled => self.s.ink_off,
            State::Selected => self.s.ink,
            _ if row.quiet => self.s.ink_dim,
            _ => self.s.ink,
        };
        let quiet = match state {
            State::Disabled => self.s.ink_off,
            State::Selected => self.s.ink,
            _ => self.s.icon,
        };
        let y = top + h / 2.0;
        let mut from = x + g.margin + f32::from(row.depth) * g.gutter;
        if let Some(open) = row.fold {
            self.icon(pos2(from + g.tick / 2.0, y), g.tick, if open { Icon::ChevronDown } else { Icon::ChevronRight }, quiet);
        }
        from += g.tick + g.step;
        if let Some(make) = row.picture {
            let r = Rect::from_min_size(pos2(from, y - g.number_h / 2.0), vec2(g.thumb_w, g.number_h));
            self.image(r, &format!("row {id}"), make);
            from += g.thumb_w + g.step + 2.0 * g.line;
        }
        if let Some(mark) = row.tick {
            let square = Rect::from_min_size(pos2(from, y - g.tick / 2.0), vec2(g.tick, g.tick));
            let face = self.s.field.at(if state == State::Disabled { state } else { State::Normal });
            self.p().add(paint::face(self.p(), square, CornerRadius::same(g.radius.min(2)), face));
            if let Some(mark) = mark {
                self.icon(square.center(), g.tick - 2.0 * g.line, mark, ink);
            }
            from += g.tick + g.step + 2.0 * g.line;
        }
        if let Some(icon) = row.icon {
            self.icon(pos2(from + g.tick / 2.0, y), g.tick, icon, quiet);
            from += g.tick + g.step + 2.0 * g.line;
        }
        let mut right = x + w - g.margin;
        let over = matches!(state, State::Hover | State::Pressed);
        for tail in row.tail {
            let c = pos2(right - g.tick / 2.0, y);
            if !tail.on_hover || over {
                self.icon(c, g.tick, tail.icon, if over { self.s.ink } else { quiet });
                let hit = Rect::from_center_size(c, vec2(g.list_row, h));
                self.touch(hit, &format!("{id}:{}", tail.name), Sense::click()).on_hover_text(tail.name);
            }
            // the place stays free, so a name keeps its length under the pointer
            right -= g.list_row;
        }
        if !row.end.is_empty() {
            let room = Rect::from_min_max(pos2(from, top), pos2(right, top + h));
            let color = if matches!(state, State::Selected | State::Disabled) { ink } else { self.s.ink_dim };
            right = self.text(room, Align::Max, y, Text { color, ..self.body() }, row.end).left() - g.pad;
        }
        let room = Rect::from_min_max(pos2(from, top), pos2(right, top + h));
        self.text(room, Align::Min, y, Text { color: ink, strong: row.strong, ..self.body() }, row.name);
        self.log.rows.push((row.name.to_owned(), y, whole));
        resp
    }

    /// A photo in the grid: its name and type above it, its rating, flag, label and edits below it. The
    /// cell's own grey says whether it is selected, and the lightest one is the active photo.
    pub fn cell(&mut self, rect: Rect, id: &str, c: &Cell<'_>, active: bool, is: Is) -> Response {
        let g = self.s.grid;
        let resp = self.touch(rect, id, Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, is.enabled, is.selected, c.name));
        let state = self.state(id, &resp, is);
        let strip = rect.with_min_y(rect.bottom() - g.grid_marks);
        let marks = self.thumb_frame(rect, strip, c.flag, state, is, active);
        if state == State::Focused {
            self.p().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(g.line, self.s.focus), egui::StrokeKind::Inside);
        }
        let (left, right) = (rect.left() + g.pad, rect.right() - g.pad);
        let (head, foot) = (rect.top() + g.step + g.number_h / 2.0, strip.center().y);
        let ink = self.ink(state);
        let mut from = self.badge(right, head, c.kind);
        if state == State::Disabled {
            // its drive or folder is away; the picture stays
            let at = Rect::from_min_size(pos2(from - g.step - g.badge_h, head - g.badge_h / 2.0), vec2(g.badge_h, g.badge_h));
            self.p().add(paint::plate(self.p(), at, CornerRadius::same(2), self.s.alarm, self.s.alarm));
            self.icon(at.center(), g.mark, Icon::Warning, self.s.ink);
            from = at.left();
        }
        if !c.stack.is_empty() {
            from = self.badge(from - g.step, head, c.stack);
        }
        let name = Rect::from_min_max(pos2(left, rect.top() + g.step), pos2(from - g.step, rect.top() + g.step + g.number_h));
        self.text(name, Align::Min, head, Text { color: ink, ..self.body() }, c.name);
        let w = rect.width() - 2.0 * g.pad;
        let h = (w * 2.0 / 3.0).floor();
        let mid = (rect.top() + rect.bottom() - h) / 2.0;
        let photo = Rect::from_min_size(pos2(left, mid.floor()), vec2(w, h));
        self.photo(photo, c.scene);
        self.thumb_over(photo, c.flag, active);
        let ink = marks;
        let mut from = left;
        if let Some(icon) = c.flag {
            self.icon(pos2(from + g.tick / 2.0, foot), g.tick, icon, ink);
            from += g.tick + g.step;
        }
        for i in 0..c.stars {
            self.icon(pos2(from + g.tick / 2.0 + i as f32 * g.tick, foot), g.tick, Icon::StarFilled, ink);
        }
        let mut x = right;
        if let Some(color) = c.label.and_then(|i| self.s.labels.get(i)) {
            let chip = Rect::from_min_size(pos2(x - g.tick, foot - g.tick / 2.0), vec2(g.tick, g.tick));
            self.p().add(paint::plate(self.p(), chip, CornerRadius::same(2), self.s.badge, self.s.badge));
            self.p().add(paint::plate(self.p(), chip.shrink(g.line), CornerRadius::same(1), *color, *color));
            x -= g.tick + g.step;
        }
        if c.edited {
            self.icon(pos2(x - g.tick / 2.0, foot), g.tick, Icon::Sliders, ink);
        }
        resp
    }

    /// The bar beside a list that is longer than its room, or under a strip that is. `at` is the part in view, 0 to 1.
    pub fn scroll(&mut self, lane: Rect, id: &str, at: [f32; 2]) -> Response {
        let g = self.s.grid;
        let y = |t: f32| (lane.top() + lane.height() * t).round();
        let x = |t: f32| (lane.left() + lane.width() * t).round();
        let thumb = if lane.width() > lane.height() {
            Rect::from_min_max(pos2(x(at[0]), lane.top()), pos2(x(at[1]), lane.bottom()))
        } else {
            Rect::from_min_max(pos2(lane.left(), y(at[0])), pos2(lane.right(), y(at[1])))
        };
        let resp = self.touch(thumb, id, Sense::click_and_drag());
        let [back, rest, hover, held] = self.s.scroll;
        let color = match self.state(id, &resp, PLAIN) {
            State::Pressed => held,
            State::Hover => hover,
            _ => rest,
        };
        let p = self.p();
        let round = CornerRadius::same(g.radius);
        p.add(paint::plate(p, lane, round, back, back));
        p.add(paint::plate(p, thumb.shrink2(vec2(g.line, g.line)), round, color, color));
        resp
    }

    /// How far a job is.
    pub fn progress(&mut self, rect: Rect, share: f32) {
        let g = self.s.grid;
        let p = self.p();
        p.add(paint::face(p, rect, CornerRadius::same(2), &self.s.field.normal));
        let full = rect.shrink(g.line);
        let done = full.with_max_x((full.left() + full.width() * share.clamp(0.0, 1.0)).round());
        p.add(paint::plate(p, done, CornerRadius::same(1), self.s.accent, self.s.accent));
    }

    /// The line between two parts of a window or a menu, cut in from side to side.
    pub fn divider(&self, x0: f32, x1: f32, y: f32) {
        paint::rule(self.p(), self.s, x0, x1, y);
    }

    /// A surface that floats over the app: a window, a menu, a tooltip.
    pub fn float(&self, r: Rect) {
        let p = self.p();
        paint::shadow(p, r, self.s.grid.radius, self.s.shadow);
        p.add(paint::face(p, r, self.round(), &self.s.window));
    }

    /// How tall a menu of `items` is.
    pub fn menu_h(&self, items: &[Item<'_>]) -> f32 {
        let g = self.s.grid;
        items.iter().map(|i| if matches!(i, Item::Line) { g.pad } else { g.control_h }).sum::<f32>() + 2.0 * g.step
    }

    /// A menu. Returns the top of the item that has another menu open beside it.
    pub fn menu(&mut self, at: egui::Pos2, w: f32, items: &[Item<'_>]) -> f32 {
        let g = self.s.grid;
        let rect = Rect::from_min_size(at, vec2(w, self.menu_h(items)));
        self.float(rect);
        let (mut y, mut open) = (rect.top() + g.step, rect.top());
        for item in items {
            if let Item::Head(name) = *item {
                let room = Rect::from_min_max(pos2(rect.left() + 1.5 * g.pad + g.tick + g.line, y), pos2(rect.right() - g.pad, y + g.control_h));
                let t = self.strong();
                self.text(room, Align::Min, room.center().y, t, name);
                y += g.control_h;
                continue;
            }
            let Item::Pick { name, keys, ticked, more, is } = *item else {
                self.divider(rect.left() + g.line, rect.right() - g.line, y + g.step - g.line);
                y += g.pad;
                continue;
            };
            let r = Rect::from_min_size(pos2(rect.left() + g.line, y), vec2(w - 2.0 * g.line, g.control_h));
            if is == State::Hover {
                let fill = self.s.row[2];
                self.p().add(paint::block(self.p(), r, fill));
                if more {
                    open = y;
                }
            }
            let ink = self.ink(is);
            let mid = r.center().y;
            if ticked {
                self.icon(pos2(r.left() + g.pad + g.tick / 2.0, mid), g.tick, Icon::Check, ink);
            }
            let left = r.left() + 1.5 * g.pad + g.tick;
            let mut right = r.right() - g.pad;
            if more {
                self.icon(pos2(right - g.tick / 2.0, mid), g.tick, Icon::ChevronRight, if is == State::Hover { ink } else { self.s.icon });
                right -= g.tick;
            }
            if !keys.is_empty() {
                let color = if is == State::Normal { self.s.ink_dim } else { ink };
                right = self.text(r.with_max_x(right), Align::Max, mid, Text { color, ..self.body() }, keys).left() - g.pad;
            }
            let room = Rect::from_min_max(pos2(left, r.top()), pos2(right, r.bottom()));
            self.text(room, Align::Min, mid, Text { color: ink, ..self.body() }, name);
            y += g.control_h;
        }
        open
    }

    /// What a part is for, under the pointer. Returns its right edge.
    pub fn tip(&mut self, at: egui::Pos2, text: &str, keys: &str) -> f32 {
        let g = self.s.grid;
        let t = self.body();
        let font = egui::FontId::proportional(t.size);
        let wide = |s: &str| self.p().layout_no_wrap(s.to_owned(), font.clone(), t.color).size().x.ceil();
        let (a, b) = (wide(text), if keys.is_empty() { 0.0 } else { wide(keys) + g.gutter });
        let rect = Rect::from_min_size(at, vec2(a + b + 2.0 * g.pad, g.control_h));
        self.float(rect);
        let room = rect.shrink2(vec2(g.pad - g.line / 2.0, 0.0));
        self.text(room, Align::Min, rect.center().y, t, text);
        if !keys.is_empty() {
            let dim = self.dim();
            self.text(room, Align::Max, rect.center().y, dim, keys);
        }
        rect.right()
    }

    /// A message over the photo: an icon, what happened, a line about it, and what to do next. Returns its bottom.
    pub fn notice(&mut self, at: egui::Pos2, w: f32, alarm: bool, words: [&str; 2], action: &str) -> f32 {
        let g = self.s.grid;
        let place = self.under();
        let icon = if alarm { (Icon::Warning, self.s.alarm_ink) } else { (Icon::Info, self.s.ink) };
        let top = at.y + g.pad;
        let mid = top + g.control_h / 2.0;
        self.icon(pos2(at.x + g.gutter + g.icon / 2.0, mid), g.tool_icon, icon.0, icon.1);
        let left = at.x + g.gutter + g.tool_icon + g.pad;
        let close = pos2(at.x + w - g.gutter - g.tick / 2.0, mid);
        self.icon(close, g.icon, Icon::Close, self.s.icon);
        let mut right = close.x - g.gutter - g.tick / 2.0;
        if !action.is_empty() {
            let key = Rect::from_min_max(pos2(right - 2.0 * g.number_w, top), pos2(right, top + g.control_h));
            self.key(key, &format!("notice:{action}"), Mark::Text(action), PLAIN);
            right = key.left() - g.pad;
        }
        let strong = self.strong();
        self.text(Rect::from_min_max(pos2(left, top), pos2(right, top + g.control_h)), Align::Min, mid, strong, words[0]);
        let mut y = top + g.control_h;
        if !words[1].is_empty() {
            let dim = self.dim();
            y = self.paragraph(Rect::from_min_max(pos2(left, y), pos2(close.x - g.gutter, y)), dim, words[1]).0;
        }
        let rect = Rect::from_min_max(at, pos2(at.x + w, y + g.pad));
        let p = self.p();
        let face = paint::face(p, rect, self.round(), &self.s.window);
        p.set(place, Shape::Vec(vec![paint::shadow_shape(rect, g.radius, self.s.shadow), face]));
        rect.bottom()
    }

    /// A window: its title bar, its body, and its keys in one row at the bottom right, the default one last.
    /// Returns the body.
    pub fn window(&mut self, rect: Rect, id: &str, title: &str, keys: &[(&str, Is)], go: (&str, Is)) -> Rect {
        let g = self.s.grid;
        self.float(rect);
        let bar = self.title_bar(rect.min, rect.width(), title);
        let w = 2.0 * g.number_w;
        let low = rect.bottom() - g.gutter - g.footer_key;
        let mut x = rect.right() - g.gutter - w;
        self.go(Rect::from_min_size(pos2(x, low), vec2(w, g.footer_key)), &format!("{id}:go"), go.0, go.1);
        for (name, is) in keys.iter().rev() {
            x -= w + g.step;
            self.key(Rect::from_min_size(pos2(x, low), vec2(w, g.footer_key)), &format!("{id}:{name}"), Mark::Text(name), *is);
        }
        Rect::from_min_max(pos2(rect.left() + g.gutter, bar.bottom() + g.gutter), pos2(rect.right() - g.gutter, low - g.gutter))
    }

    /// The bar with a window's name and its cross.
    pub fn title_bar(&mut self, at: egui::Pos2, w: f32, title: &str) -> Rect {
        let g = self.s.grid;
        let bar = Rect::from_min_size(at + vec2(g.line, g.line), vec2(w - 2.0 * g.line, g.header_h));
        let p = self.p();
        let face = Face { under: Color32::TRANSPARENT, ..self.s.header.normal };
        p.add(paint::face(p, bar, CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, &face));
        p.add(paint::block(p, Rect::from_min_size(bar.left_bottom(), vec2(bar.width(), g.line)), self.s.seam));
        let t = Text { size: self.s.text.window, ..self.body() };
        self.text(bar.shrink2(vec2(g.gutter - g.line, 0.0)).with_max_x(bar.right() - 3.0 * g.gutter), Align::Min, bar.center().y, t, title);
        self.icon(pos2(bar.right() - g.gutter - g.tick / 2.0 + g.line, bar.center().y), g.icon, Icon::Close, self.s.icon);
        bar
    }

    /// The keys at the end of a section's bar, from the right, joined.
    pub fn header_keys(&mut self, x: f32, top: f32, id: &str, keys: &[(Icon, &str)]) {
        let g = self.s.grid;
        let w = g.control_h * keys.len() as f32;
        let y = top + g.seam + (g.header_h - g.seam - g.control_h) / 2.0;
        let r = Rect::from_min_size(pos2(x + g.panel_w() - g.margin - w, y), vec2(w, g.control_h));
        let marks: Vec<Mark<'_>> = keys.iter().map(|(icon, name)| Mark::Icon(*icon, name)).collect();
        self.segments(r, id, &marks, None, true);
    }

    pub fn is(&self, off: bool) -> Is {
        if off { OFF } else { PLAIN }
    }
}
