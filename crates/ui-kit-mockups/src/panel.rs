//! A column of the window: section bars, sunken cards, and rows on the grid's columns. A screen only
//! says what comes next; the gaps between things are always the same ones.

use std::collections::BTreeMap;

use egui::{Align, Rect, Response, Ui, pos2, vec2};

use crate::icons::Icon;
use crate::kit::{Is, Kit, Log, Mark, PLAIN, Slider};
use crate::paint;
use crate::pieces::Row;
use crate::style::{State, Style};

pub struct Panel<'a> {
    pub k: Kit<'a>,
    pub x: f32,
    /// Where the next thing starts.
    pub y: f32,
    pub values: BTreeMap<&'static str, f32>,
    /// Sliders that wait for something else.
    pub off: Vec<&'static str>,
    /// The last thing was a card: a section bar moves closer to it than another card does.
    carded: bool,
}

/// A card that is being filled.
pub struct Card {
    place: egui::layers::ShapeIdx,
    top: f32,
    tabs: bool,
}

impl<'a> Panel<'a> {
    pub fn new(ui: &'a mut Ui, s: &'a Style, log: &'a mut Log, shown: &'a [(&'a str, State)]) -> Panel<'a> {
        let area = ui.max_rect();
        ui.painter().add(paint::block(ui.painter(), area, s.panel));
        Panel::at(ui, s, log, shown, area.min)
    }

    /// A column that starts at `at`, on whatever is there.
    pub fn at(ui: &'a mut Ui, s: &'a Style, log: &'a mut Log, shown: &'a [(&'a str, State)], at: egui::Pos2) -> Panel<'a> {
        let k = Kit { s, ui, log, shown };
        Panel { k, x: at.x, y: at.y, values: BTreeMap::new(), off: Vec::new(), carded: false }
    }

    pub fn width(&self) -> f32 {
        self.k.s.grid.panel_w()
    }
    pub fn left(&self) -> f32 {
        self.x + self.k.s.grid.margin
    }
    pub fn right(&self) -> f32 {
        self.x + self.width() - self.k.s.grid.margin
    }
    /// A part of the control column on the current row.
    pub fn control(&self, from: f32, w: f32) -> Rect {
        Rect::from_min_size(pos2(self.x + self.k.s.grid.control_x() + from, self.y), vec2(w, self.k.s.grid.control_h))
    }
    /// From margin to margin on the current row.
    pub fn whole(&self) -> Rect {
        Rect::from_min_max(pos2(self.left(), self.y), pos2(self.right(), self.y + self.k.s.grid.control_h))
    }
    /// Below a row of controls that has another one under it.
    pub fn next(&mut self) {
        self.y += self.k.s.grid.control_h + self.k.s.grid.step;
    }
    pub fn mid(&self) -> f32 {
        self.y + self.k.s.grid.control_h / 2.0
    }
    pub fn label(&mut self, text: &str) {
        let (x, y, ink) = (self.x, self.mid(), self.k.s.ink);
        self.k.label(x, y, text, ink);
    }

    /// A section's bar, with keys at its right end.
    pub fn section(&mut self, title: &str, open: bool, keys: &[(Icon, &str)]) -> Response {
        let g = self.k.s.grid;
        if self.carded {
            self.y -= g.step;
        }
        let id = format!("section:{title}");
        let resp = self.k.header(self.x, self.y, g.panel_w(), &id, title, open, PLAIN);
        if !keys.is_empty() {
            self.k.header_keys(self.x, self.y, &format!("{id}:keys"), keys);
        }
        self.y += g.header_h + if open { g.pad } else { 0.0 };
        self.carded = false;
        resp
    }

    /// Below a row of keys that stands on the panel itself.
    pub fn bare(&mut self) {
        self.y += self.k.s.grid.control_h + self.k.s.grid.pad;
        self.carded = false;
    }

    /// Starts a card. Its name, when it has one, starts at `name_x`, in line with what it names.
    pub fn card(&mut self, name: Option<(&str, f32)>) -> Card {
        let g = self.k.s.grid;
        let card = Card { place: self.k.under(), top: self.y - g.step, tabs: false };
        if let Some((text, from)) = name {
            let room = Rect::from_min_max(pos2(from, card.top), pos2(self.right(), card.top + g.caption_first - g.step));
            let t = self.k.strong();
            self.k.text(room, Align::Min, room.center().y, t, text);
            self.y = card.top + g.caption_first - g.step;
        }
        card
    }
    /// Starts a card under tabs.
    pub fn tabbed(&mut self, id: &str, tabs: &[&str], chosen: usize) -> Card {
        let g = self.k.s.grid;
        self.y += g.control_h;
        let top = self.y - g.step;
        let place = self.k.under();
        self.k.tabs(self.x, top, id, tabs, chosen);
        Card { place, top, tabs: true }
    }
    /// Ends a card below the current y.
    pub fn end(&mut self, card: &Card) {
        let g = self.k.s.grid;
        if card.tabs {
            self.k.tray_under_tabs(card.place, self.x, card.top, self.y + g.step);
        } else {
            self.k.tray(card.place, self.x, card.top, self.y + g.step, None);
        }
        self.y += g.divide;
        self.carded = true;
    }
    /// Takes back the gap after the last row of controls in a card.
    pub fn last(&mut self) {
        self.y -= self.k.s.grid.step;
    }

    pub fn sliders(&mut self, sets: &[&[Slider]]) {
        let off = self.off.clone();
        self.y = self.k.sliders(self.x, self.y, sets, &mut self.values, &off);
    }
    /// A named card of sliders.
    pub fn group(&mut self, name: &str, sets: &[&[Slider]]) {
        let card = self.card(Some((name, self.x + self.k.s.grid.control_x())));
        self.sliders(sets);
        self.end(&card);
    }

    pub fn row(&mut self, id: &str, row: &Row<'_>, is: Is) -> Response {
        let h = self.k.s.grid.list_row;
        self.row_of(h, id, row, is)
    }
    pub fn row_of(&mut self, h: f32, id: &str, row: &Row<'_>, is: Is) -> Response {
        let resp = self.k.row([self.x, self.y], [self.width(), h], id, row, is);
        self.y += h;
        resp
    }

    /// The bar at the foot of a column, with two keys as wide as the column. Returns the y below it.
    pub fn foot(&mut self, keys: [(&str, &str, Is); 2]) -> f32 {
        let g = self.k.s.grid;
        if self.carded {
            self.y -= g.step;
        }
        let bar = Rect::from_min_size(pos2(self.x, self.y), vec2(self.width(), g.footer_h));
        let p = self.k.p();
        p.add(paint::face(p, bar, egui::CornerRadius::ZERO, &self.k.s.header.normal));
        p.add(paint::block(p, bar.with_max_y(bar.top() + g.line), self.k.s.seam));
        let w = (self.width() - 2.0 * g.margin - g.step) / 2.0;
        let y = bar.top() + (g.footer_h - g.footer_key) / 2.0;
        for (i, (id, name, is)) in keys.into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(self.left() + (w + g.step) * i as f32, y), vec2(w, g.footer_key));
            self.k.key(r, id, Mark::Text(name), is);
        }
        bar.bottom()
    }
}
