//! Parts that stand in a row: the toolbars, the filter bar, the Import bar, and the small keys of the
//! Library's right column.

use egui::{Align, Rect, Response, pos2, vec2};

use crate::icons::Icon;
use crate::kit::{Is, Kit, Mark, PLAIN, Text};
use crate::paint;

/// A row that fills from both ends.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub left: f32,
    pub right: f32,
    /// The middle of the row, and how tall its parts are.
    pub y: f32,
    pub h: f32,
    /// Between two parts that belong together, and between two groups.
    pub step: f32,
    pub gap: f32,
}

impl Line {
    fn at(&self, x: f32, w: f32) -> Rect {
        Rect::from_min_size(pos2(x, self.y - self.h / 2.0), vec2(w, self.h))
    }
    /// The next `w` points from the left.
    pub fn take(&mut self, w: f32) -> Rect {
        let r = self.at(self.left, w);
        self.left += w + self.step;
        r
    }
    /// The next `w` points from the right.
    pub fn back(&mut self, w: f32) -> Rect {
        let r = self.at(self.right - w, w);
        self.right -= w + self.step;
        r
    }
    /// Starts another group at the left, or at the right.
    pub fn part(&mut self) {
        self.left += self.gap - self.step;
    }
    pub fn part_back(&mut self) {
        self.right -= self.gap - self.step;
    }
}

impl Kit<'_> {
    /// A row in `bar` with the panel's margins.
    pub fn line(&self, bar: Rect, h: f32) -> Line {
        let g = self.s.grid;
        Line { left: bar.left() + g.margin, right: bar.right() - g.margin, y: bar.center().y, h, step: g.step, gap: 2.0 * g.gutter }
    }

    /// How wide `text` is in the size of the panels.
    pub fn wide(&self, text: &str) -> f32 {
        let font = egui::FontId::proportional(self.s.text.body);
        self.p().layout_no_wrap(text.to_owned(), font, self.s.ink).size().x.ceil() + 2.0 * self.s.grid.line
    }
    /// The room a key with `text` on it takes.
    pub fn key_w(&self, text: &str) -> f32 {
        self.wide(text) + 2.0 * (self.s.grid.pad + self.s.grid.line)
    }

    /// Words in a row of controls, with the gap before the control they name.
    pub fn word(&mut self, line: &mut Line, t: Text, text: &str) {
        let r = line.take(self.wide(text));
        self.text(r, Align::Min, r.center().y, t, text);
        line.left += self.s.grid.step;
    }

    /// A bar across the window, lit from above, with a dark line where it meets what is over it.
    pub fn bar(&mut self, bar: Rect) {
        let p = self.p();
        p.add(paint::face(p, bar, egui::CornerRadius::ZERO, &self.s.header.normal));
        p.add(paint::block(p, bar.with_max_y(bar.top() + self.s.grid.line), self.s.seam));
    }

    /// Square keys side by side, joined.
    pub fn tools(&mut self, r: Rect, id: &str, tools: &[(Icon, &str)], chosen: Option<usize>) {
        let marks: Vec<Mark<'_>> = tools.iter().map(|(icon, name)| Mark::Icon(*icon, name)).collect();
        self.segments(r, id, &marks, chosen, true);
    }

    /// The room a [`Kit::chip`] takes.
    pub fn chip_w(&self, text: &str) -> f32 {
        let g = self.s.grid;
        self.wide(text) + 2.0 * g.pad + g.step + g.tick
    }
    /// A word on a key of its own, with a cross that takes it away.
    pub fn chip(&mut self, at: egui::Pos2, id: &str, text: &str, is: Is) -> Response {
        let g = self.s.grid;
        let r = Rect::from_min_size(at, vec2(self.chip_w(text), g.number_h + 2.0 * g.line));
        let resp = self.key(r, id, Mark::Text(""), is);
        let state = self.state(id, &resp, is);
        let ink = self.ink(state);
        let cross = pos2(r.right() - g.pad - g.tick / 2.0 + g.line, r.center().y);
        let room = Rect::from_min_max(pos2(r.left() + g.pad, r.top()), pos2(cross.x - g.tick / 2.0, r.bottom()));
        self.text(room, Align::Min, r.center().y, Text { color: ink, ..self.body() }, text);
        self.icon(cross, g.tick - 2.0 * g.line, Icon::Close, if is.enabled { self.s.icon } else { ink });
        resp
    }

    /// Four joined keys that move a value on every selected photo: a big and a small step down, then up.
    pub fn steps(&mut self, r: Rect, id: &str) {
        let keys = [
            (Icon::ChevronDoubleLeft, "Big step down"),
            (Icon::ChevronLeft, "Step down"),
            (Icon::ChevronRight, "Step up"),
            (Icon::ChevronDoubleRight, "Big step up"),
        ];
        self.tools(r, id, &keys, None);
    }

    /// Small keys of one size beside a value.
    pub fn small_keys(&mut self, right: f32, y: f32, id: &str, keys: &[(Icon, &str)]) {
        let g = self.s.grid;
        let side = g.number_h + 2.0 * g.line;
        for (i, (icon, name)) in keys.iter().rev().enumerate() {
            let x = right - (side + g.step) * i as f32 - side;
            let r = Rect::from_min_size(pos2(x, y - side / 2.0), vec2(side, side));
            self.key(r, &format!("{id}:{name}"), Mark::Icon(*icon, name), PLAIN);
        }
    }
}
