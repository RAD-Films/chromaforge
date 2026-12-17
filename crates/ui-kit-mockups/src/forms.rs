//! Parts for windows: a window that is as high as what is in it, pages under named tabs, tables, the blocks a
//! file name is made of, and a running job.

use egui::layers::ShapeIdx;
use egui::{Align, Color32, CornerRadius, Pos2, Rect, Response, Shape, pos2, vec2};

use crate::icons::Icon;
use crate::kit::{Is, Kit, Mark, PLAIN, Text};
use crate::paint;
use crate::panel::Panel;
use crate::pieces::Row;

/// A window that is being filled.
pub struct Window {
    place: ShapeIdx,
    at: Pos2,
    w: f32,
    /// Where its content starts.
    pub top: f32,
}

/// The keys in a window's last row: one at the left that stands apart, then the others at the right, the default
/// one last.
#[derive(Clone, Copy, Default)]
pub struct Foot<'a> {
    pub apart: Option<(&'a str, Is)>,
    pub keys: &'a [(&'a str, Is)],
    pub go: Option<(&'a str, Is)>,
}

/// A column of a table: its name, and how wide it is.
pub type Column<'a> = (&'a str, f32);

/// A part of a file name.
#[derive(Clone, Copy)]
pub enum Part<'a> {
    Block(&'a str),
    Word(&'a str),
}

impl Kit<'_> {
    /// Starts a window at `at`, `w` wide.
    pub fn open_window(&mut self, at: Pos2, w: f32, title: &str) -> Window {
        let place = self.under();
        let bar = self.title_bar(at, w, title);
        Window { place, at, w, top: bar.bottom() }
    }

    /// Ends a window below `y`, with its keys. Returns all of it.
    pub fn close_window(&mut self, window: &Window, y: f32, id: &str, foot: &Foot<'_>) -> Rect {
        let g = self.s.grid;
        // every key is as wide as the one with the longest words
        let names = foot.apart.iter().chain(foot.keys).chain(foot.go.iter()).map(|(n, _)| *n);
        let key = names.map(|n| self.key_w(n)).fold(2.0 * g.number_w, f32::max);
        let (left, right) = (window.at.x + g.gutter, window.at.x + window.w - g.gutter);
        let at = |x: f32| Rect::from_min_size(pos2(x, y), vec2(key, g.footer_key));
        let mut x = right - key;
        if let Some((name, is)) = foot.go {
            self.go(at(x), &format!("{id}:go"), name, is);
            x -= key + g.step;
        }
        for (name, is) in foot.keys.iter().rev() {
            self.key(at(x), &format!("{id}:{name}"), Mark::Text(name), *is);
            x -= key + g.step;
        }
        if let Some((name, is)) = foot.apart {
            self.key(at(left), &format!("{id}:{name}"), Mark::Text(name), is);
        }
        let rect = Rect::from_min_max(window.at, pos2(window.at.x + window.w, y + g.footer_key + g.gutter));
        let face = paint::face(self.p(), rect, self.round(), &self.s.window);
        self.p().set(window.place, Shape::Vec(vec![paint::shadow_shape(rect, g.radius, self.s.shadow), face]));
        rect
    }

    /// A sunken card in `rect`, in a place kept by [`Kit::under`].
    pub fn sink(&self, place: ShapeIdx, rect: Rect, under_tabs: bool) {
        let round = if under_tabs { CornerRadius { nw: 0, ne: 0, ..self.round() } } else { self.round() };
        self.p().set(place, paint::face(self.p(), rect, round, &self.s.tray));
    }

    /// Tabs as wide as their names that together reach from one side of their page to the other.
    pub fn named_tabs(&mut self, [from, to]: [f32; 2], top: f32, id: &str, names: &[&str], chosen: usize) -> Option<usize> {
        let need: Vec<f32> = names.iter().map(|n| self.wide(n)).collect();
        let spare = ((to - from - need.iter().sum::<f32>()) / names.len().max(1) as f32).floor();
        let mut cells = Vec::new();
        let mut x = from;
        for w in &need {
            cells.push([x, w + spare]);
            x += w + spare;
        }
        if let Some([x, w]) = cells.last_mut() {
            *w = to - *x;
        }
        self.tabs_on(&cells, top, id, names, chosen)
    }

    /// Joined keys of two lines: a device, and what it does now. One that says `later` cannot be used yet.
    pub fn state_keys(&mut self, rect: Rect, id: &str, items: &[(&str, &str)], chosen: usize, later: &str) {
        let names: Vec<Mark<'_>> = items.iter().map(|_| Mark::Text("")).collect();
        self.segments(rect, id, &names, Some(chosen), true);
        let g = self.s.grid;
        let w = rect.width() / items.len().max(1) as f32;
        let (body, dim) = (self.body(), self.dim());
        for (i, (name, now)) in items.iter().enumerate() {
            let cell = Rect::from_min_size(pos2(rect.left() + w * i as f32, rect.top()), vec2(w, rect.height())).shrink2(vec2(g.pad, 0.0));
            let mid = cell.center().y;
            let off = Text { color: self.s.ink_off, ..body };
            let (top, low) = if *now == later { (off, off) } else { (body, if i == chosen { body } else { dim }) };
            self.text(cell, Align::Center, mid - g.leading / 2.0, top, name);
            self.text(cell, Align::Center, mid + g.leading / 2.0, low, now);
        }
    }

    /// The names over a table's columns.
    pub fn table_head(&mut self, at: Pos2, columns: &[Column<'_>]) {
        let t = self.strong();
        let mut x = at.x;
        for (name, w) in columns {
            let room = Rect::from_min_size(pos2(x, at.y), vec2(*w - self.s.grid.pad, self.s.grid.list_row));
            self.text(room, Align::Min, room.center().y, t, name);
            x += w;
        }
    }

    /// A row of a table, `h` high, in a list that starts at `x` and is `w` wide. Its words start at `from`.
    pub fn table_row(&mut self, [x, w, from]: [f32; 3], [top, h]: [f32; 2], id: &str, columns: &[Column<'_>], cells: &[&str], is: Is) -> Response {
        let resp = self.row([x, top], [w, h], id, &Row::default(), is);
        let state = self.state(id, &resp, is);
        let mut x = from;
        for (i, ((_, w), cell)) in columns.iter().zip(cells).enumerate() {
            let room = Rect::from_min_size(pos2(x, top), vec2(*w - self.s.grid.pad, h));
            let color = if i == 0 || is.selected || !is.enabled { self.ink(state) } else { self.s.ink_dim };
            self.text(room, Align::Min, room.center().y, Text { color, ..self.body() }, cell);
            x += w;
        }
        resp
    }

    /// A field that holds a file name made of blocks and words.
    pub fn blocks(&mut self, rect: Rect, id: &str, parts: &[Part<'_>], is: Is) {
        let g = self.s.grid;
        self.field(rect, id, "", false, is);
        let mut x = rect.left() + g.step;
        for (i, part) in parts.iter().enumerate() {
            match part {
                Part::Block(name) => {
                    let r = Rect::from_min_size(pos2(x, rect.center().y - g.number_h / 2.0), vec2(self.key_w(name), g.number_h));
                    self.key(r, &format!("{id}:{i}"), Mark::Text(name), is);
                    x = r.right();
                }
                Part::Word(word) => {
                    let room = Rect::from_min_size(pos2(x + g.step, rect.top()), vec2(self.wide(word), rect.height()));
                    let t = self.body();
                    self.text(room, Align::Min, rect.center().y, t, word);
                    x = room.right() + g.step - 2.0 * g.line;
                }
            }
        }
    }

    /// Where a row lands when it is let go.
    pub fn drop_line(&self, x0: f32, x1: f32, y: f32) {
        let g = self.s.grid;
        self.p().add(paint::block(self.p(), Rect::from_min_max(pos2(x0, y - g.line), pos2(x1, y + g.line)), self.s.focus));
    }

    /// A row on its way to another place, over everything else.
    pub fn lifted(&mut self, at: Pos2, w: f32, row: &Row<'_>) {
        let h = self.s.grid.control_h;
        self.float(Rect::from_min_size(at, vec2(w, h)));
        self.row([at.x, at.y], [w, h], "lifted", row, PLAIN);
    }

    /// The mark of something that has changed since it was saved.
    pub fn dot(&self, centre: Pos2, color: Color32) {
        let g = self.s.grid;
        let side = g.badge_h / 2.0 - g.line;
        let r = Rect::from_center_size(centre.round(), vec2(side, side));
        self.p().add(paint::plate(self.p(), r, CornerRadius::same((side / 2.0) as u8), color, color));
    }

    /// A job at work: its name and its Cancel key, how far it is, and what it is doing. Returns its bottom.
    pub fn job(&mut self, at: Pos2, w: f32, name: &str, share: f32, now: &str) -> f32 {
        let g = self.s.grid;
        let line = Rect::from_min_size(at, vec2(w, g.control_h));
        let key = Rect::from_min_max(pos2(line.right() - 1.5 * g.number_w, line.top()), line.max);
        let (body, dim) = (self.body(), self.dim());
        self.text(line.with_max_x(key.left() - g.pad), Align::Min, line.center().y, body, name);
        self.key(key, &format!("cancel:{name}"), Mark::Text("Cancel"), PLAIN);
        let bar = Rect::from_min_size(pos2(at.x, line.bottom() + g.step), vec2(w, g.pad));
        self.progress(bar, share);
        let under = Rect::from_min_size(pos2(at.x, bar.bottom() + g.step), vec2(w, g.leading));
        self.text(under, Align::Min, under.center().y, dim, now);
        under.bottom()
    }
}

impl Panel<'_> {
    /// One line in the second ink under the control it explains.
    pub fn help(&mut self, text: &str) {
        let g = self.k.s.grid;
        let room = Rect::from_min_size(pos2(self.x + g.control_x(), self.y), vec2(g.control_w, g.leading));
        let dim = self.k.dim();
        self.y = self.k.paragraph(room, dim, text).0 + g.step + g.line;
    }

    /// A tick box on a row of its own.
    pub fn choice(&mut self, id: &str, text: &str, mut on: bool, is: Is) {
        let (x, y) = (self.x + self.k.s.grid.control_x(), self.mid());
        self.k.tick(x, y, id, text, false, &mut on, is);
        self.next();
    }

    /// A row of joined keys, one of them chosen.
    pub fn either(&mut self, id: &str, label: &str, names: &[&str], chosen: usize) {
        self.label(label);
        let r = self.control(0.0, self.k.s.grid.control_w);
        let marks: Vec<Mark<'_>> = names.iter().map(|n| Mark::Text(n)).collect();
        self.k.segments(r, id, &marks, Some(chosen), true);
        self.next();
    }

    /// A section's bar that says what is in it while it is closed.
    pub fn summary(&mut self, title: &str, says: &str) {
        self.section(title, false, &[]);
        let g = self.k.s.grid;
        // in line with the words in the fields of an open section
        let at = pos2(self.x + g.control_x() + g.pad, self.y - g.header_h + g.seam);
        let room = Rect::from_min_size(at, vec2(g.control_w - g.pad, g.header_h - g.seam));
        let dim = self.k.dim();
        self.k.text(room, Align::Min, room.center().y, dim, says);
    }

    /// A small row that opens more controls, and what they are for.
    pub fn more(&mut self, says: &str) {
        let g = self.k.s.grid;
        let x = self.x + g.control_x();
        let y = self.mid();
        self.k.icon(pos2(x + g.tick / 2.0, y), g.tick, Icon::ChevronRight, self.k.s.icon);
        let room = Rect::from_min_max(pos2(x + g.tick + g.pad, self.y), pos2(self.right(), self.y + g.control_h));
        let (body, dim) = (self.k.body(), self.k.dim());
        let end = self.k.text(room, Align::Min, y, body, "More options").right();
        self.k.text(room.with_min_x((end + g.gutter).round()), Align::Min, y, dim, says);
        self.next();
    }
}
