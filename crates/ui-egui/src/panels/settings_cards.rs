//! Cards for the Settings pages in the new look (the Compact - Dense layout).
//!
//! A page is a few cards: a sunken tray with its name centred on top and the rows inside, labels
//! beside their fields. Where the page is wide enough the cards stand in two columns (each card goes
//! under the shorter column), else in one. The Classic and Modern layouts keep the old stream of a
//! heading and rows: [`Cards::card`] then just draws the heading and calls the closure.
//!
//! ```ignore
//! let mut cards = Cards::begin(ui);
//! cards.card(ui, "Rendering", |ui| { /* rows */ });
//! cards.card(ui, "Thumbnail cache", |ui| { /* rows */ });
//! cards.end(ui);
//! ```

use egui::{Align, Layout, Pos2, Rect, Ui, UiBuilder, pos2, vec2};

use crate::look;

/// The narrowest a card is drawn beside another.
const COLUMN_MIN_W: f32 = 380.0;
/// The widest label column of a card's rows, and the narrowest.
const LABEL_MAX_W: f32 = 150.0;
const LABEL_MIN_W: f32 = 96.0;

/// The cards of one page, placed as they are added.
pub struct Cards {
    dense: bool,
    origin: Pos2,
    col_w: f32,
    gap: f32,
    tops: [f32; 2],
    count: usize,
    columns: usize,
}

impl Cards {
    /// Starts the cards of a page at the cursor of `ui`, across its available width.
    pub fn begin(ui: &Ui) -> Cards {
        let dense = look::active(ui.ctx());
        let width = ui.available_width().max(1.0);
        let gap = if dense { look::style_of(ui).grid.step * 2.0 } else { 0.0 };
        let columns = if dense && width >= 2.0 * COLUMN_MIN_W + gap { 2 } else { 1 };
        let col_w = ((width - gap * (columns as f32 - 1.0)) / columns as f32).floor();
        let origin = ui.cursor().min;
        Cards { dense, origin, col_w, gap, tops: [origin.y; 2], count: 0, columns }
    }

    /// How many columns the cards stand in.
    pub fn columns(&self) -> usize {
        self.columns
    }

    /// One card named `title` (none when empty) holding what `add` draws.
    pub fn card(&mut self, ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
        if !self.dense {
            if !title.is_empty() {
                super::settings::heading(ui, &crate::theme::Tokens::get(ui.ctx()), title);
            }
            add(ui);
            return;
        }
        let style = look::style_of(ui);
        let pad = style.grid.pad;
        let col = if self.columns == 2 && self.tops[1] < self.tops[0] { 1 } else { 0 };
        let x = self.origin.x + col as f32 * (self.col_w + self.gap);
        let y = self.tops[col];
        let place = look::parts::under(ui);
        let inner = Rect::from_min_size(pos2(x + pad, y + pad), vec2(self.col_w - 2.0 * pad, 10_000.0));
        let mut child = ui.new_child(UiBuilder::new().id_salt(("settings-card", self.count)).max_rect(inner).layout(Layout::top_down(Align::Min)));
        self.count += 1;
        child.spacing_mut().item_spacing = vec2(4.0, 4.0);
        let label_w = (inner.width() * 0.3).clamp(LABEL_MIN_W, LABEL_MAX_W).floor();
        crate::dialog_frame::card_form(&mut child, label_w, |ui| {
            if !title.is_empty() {
                super::settings::heading(ui, &crate::theme::Tokens::get(ui.ctx()), title);
            }
            add(ui)
        });
        let bottom = child.min_rect().bottom().max(inner.top()) + pad;
        let rect = Rect::from_min_max(pos2(x, y), pos2(x + self.col_w, bottom));
        look::parts::fill_under(ui, place, rect);
        self.tops[col] = rect.bottom() + self.gap;
    }

    /// Ends the page: moves the cursor of `ui` past the cards.
    pub fn end(self, ui: &mut Ui) {
        if !self.dense {
            return;
        }
        let bottom = self.tops[0].max(self.tops[1]) - self.gap;
        let width = self.col_w * self.columns as f32 + self.gap * (self.columns as f32 - 1.0);
        let height = (bottom - self.origin.y).max(0.0);
        ui.allocate_space(vec2(width, height));
    }
}

/// A page that is one card across the whole width: the tabs that keep one stream of rows.
pub fn single(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let mut cards = Cards::begin(ui);
    cards.columns = 1;
    cards.col_w = ui.available_width().floor();
    cards.card(ui, "", add);
    cards.end(ui);
}
