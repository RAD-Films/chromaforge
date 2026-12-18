//! Rows and parts for the side panels and bars of Map, Book, Slideshow, Print and Web in the new look (the
//! Compact - Dense layout): section bars across the whole panel, cards that hold the rows, every label right
//! aligned in one column with its control in the next, and the bars above and below the page.
//!
//! Each function draws the kit's part when `look::dense(ui)` says so and the egui widget the module used before
//! otherwise, so Classic and Modern keep drawing as they did. Ids, commands and tooltips stay the caller's.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use egui::emath::Numeric;
use egui::{Align, Color32, Layout, Rect, Response, Sense, Ui, UiBuilder, pos2, vec2};

use crate::i18n::tr;
use crate::icons::Icon;
use crate::look::{self, Draw, Is, Mark, PLAIN, State, Style, parts};
use crate::panels::lib_form::{self, Form};
use crate::text_field::TextField;
use crate::widgets::register;

/// `Some` while the new look is on.
pub fn dense(ui: &Ui) -> Option<&'static Style> {
    look::dense(ui)
}

// ------------------------------------------------------------------------------------------------ the column

/// The body of a side panel: a scroll area over the whole of `rect`, with no margin of its own (the section
/// bars run from edge to edge and the rows keep the grid's margin).
pub fn column(ui: &mut Ui, rect: Rect, salt: &str, add: impl FnOnce(&mut Ui)) {
    if let Some(s) = dense(ui) {
        ui.painter().rect_filled(rect, 0.0, s.panel);
    }
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
    egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).show(&mut child, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ui.set_width(rect.width());
        add(ui);
    });
}

/// `add` in a column inset by the grid's margin on both sides, for what has no row of its own (a list, a preview).
pub fn inset<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let Some(s) = dense(ui) else { return add(ui) };
    let m = s.grid.margin;
    let width = ui.available_width();
    let rect = Rect::from_min_size(ui.cursor().min + vec2(m, 0.0), vec2((width - 2.0 * m).max(1.0), 4000.0));
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
    let out = add(&mut child);
    let used = child.min_rect().height();
    ui.allocate_exact_size(vec2(width, used), Sense::hover());
    out
}

// ------------------------------------------------------------------------------------------------ sections

/// The fold map the app saves with its settings (`widgets::sync_section_folds`).
type Folds = (bool, BTreeMap<String, bool>);

fn folds_id() -> egui::Id {
    egui::Id::new("persisted-section-folds")
}

/// Whether the section remembered under `key` is open.
pub fn is_open(ui: &Ui, key: &str, default_open: bool) -> bool {
    ui.ctx().data(|d| d.get_temp::<Folds>(folds_id())).and_then(|(_, m)| m.get(key).copied()).unwrap_or(default_open)
}

fn flip(ui: &Ui, key: &str, open: bool) {
    ui.ctx().data_mut(|d| {
        let (dirty, folds) = d.get_temp_mut_or_default::<Folds>(folds_id());
        *dirty = true;
        folds.insert(key.to_string(), !open);
    });
}

/// A section bar across the panel, 32 points high, that folds the section remembered under `key`
/// (`section:{key}` for the control channel). Returns whether it is open and the bar's rectangle.
pub fn heading(ui: &mut Ui, key: &str, title: &str, default_open: bool) -> (bool, Rect) {
    let s = look::style_of(ui);
    let open = is_open(ui, key, default_open);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), s.grid.header_h), Sense::hover());
    let resp = parts::header(ui, rect, ("mf-section", key), tr(title), open, PLAIN);
    register(ui.ctx(), format!("section:{key}"), rect);
    if resp.clicked() {
        flip(ui, key, open);
    }
    (open, rect)
}

/// A folding section: its bar, then `body` under it while it is open. Returns the bar's rectangle.
pub fn section(ui: &mut Ui, key: &str, title: &str, default_open: bool, body: impl FnOnce(&mut Ui)) -> Rect {
    let step = look::style_of(ui).grid.step;
    let (open, bar) = heading(ui, key, title, default_open);
    if open {
        ui.add_space(step);
        body(ui);
    }
    bar
}

/// A sunken card with a bold group name over the control column.
pub fn card<R>(ui: &mut Ui, name: Option<&str>, add: impl FnOnce(&mut Ui) -> R) -> R {
    lib_form::card(ui, name, add)
}

/// The row of the form: `label` at the left, the control in `add`'s rectangle at the right.
pub fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui, Rect) -> R) -> R {
    let h = look::style_of(ui).grid.control_h;
    lib_form::row(ui, label, h, add)
}

// ------------------------------------------------------------------------------------------------ text

/// A line of small, quiet text in the control column (what a control does).
pub fn note(ui: &mut Ui, text: &str) {
    let text = tr(text);
    if dense(ui).is_none() {
        ui.label(egui::RichText::new(text).small().weak());
        return;
    }
    let d = Draw::of(ui);
    let dim = d.dim();
    let rich = egui::RichText::new(text).size(dim.size).color(dim.color);
    lib_form::flow(ui, "", |ui| {
        ui.add(egui::Label::new(rich).wrap());
    });
}

/// A named value that is not edited (the colour profile a book uses): `label` and `value` in the second ink.
pub fn reading(ui: &mut Ui, label: &str, value: &str) {
    if dense(ui).is_none() {
        ui.horizontal(|ui| {
            ui.label(tr(label));
            ui.label(egui::RichText::new(value).weak());
        });
        return;
    }
    row(ui, label, |ui, rect| {
        let d = Draw::of(ui);
        d.text(rect, Align::Min, rect.center().y, d.dim(), value);
    });
}

/// A one-line text field. Dense: a sunken field in the control column; before: the egui box beside its label.
pub fn text(ui: &mut Ui, widget: &str, label: &str, value: &mut String, hint: &str) -> Response {
    if dense(ui).is_none() {
        return ui
            .horizontal(|ui| {
                if !label.is_empty() {
                    ui.label(tr(label));
                }
                ui.add(egui::TextEdit::singleline(value).hint_text(hint.to_owned()))
            })
            .inner;
    }
    let h = look::style_of(ui).grid.control_h;
    lib_form::row(ui, label, h, |ui, rect| {
        let mut field = TextField::singleline(widget, value).hint(hint.to_owned());
        if !label.is_empty() {
            field = field.label(tr(label));
        }
        lib_form::text_in(ui, rect, field, widget, 1).response
    })
}

/// A password field: [`text`] with its characters hidden.
pub fn secret(ui: &mut Ui, widget: &str, label: &str, value: &mut String) -> Response {
    if dense(ui).is_none() {
        return ui
            .horizontal(|ui| {
                ui.label(tr(label));
                ui.add(egui::TextEdit::singleline(value).password(true))
            })
            .inner;
    }
    let h = look::style_of(ui).grid.control_h;
    lib_form::row(ui, label, h, |ui, rect| {
        lib_form::text_in(ui, rect, TextField::singleline(widget, value).password(true).label(tr(label)), widget, 1).response
    })
}

/// A field of several lines.
pub fn text_area(ui: &mut Ui, widget: &str, label: &str, value: &mut String, rows: usize) -> Response {
    if dense(ui).is_none() {
        return ui.add(egui::TextEdit::multiline(value).desired_rows(rows).desired_width(f32::INFINITY));
    }
    let h = Draw::of(ui).prompt_h(rows as f32);
    lib_form::row(ui, label, h, |ui, rect| {
        let mut field = TextField::multiline(widget, value);
        if !label.is_empty() {
            field = field.label(tr(label));
        }
        lib_form::text_in(ui, rect, field, widget, rows).response
    })
}

/// The character the text cursor of the field `resp` is before, for the book's pair kerning.
pub fn caret(ctx: &egui::Context, resp: &Response) -> Option<usize> {
    egui::text_edit::TextEditState::load(ctx, resp.id).and_then(|st| st.cursor.char_range()).map(|r| r.primary.index.0)
}

/// A number typed into a sunken field (a length, a radius): the new value once the edit is kept.
pub fn number_field(ui: &mut Ui, widget: &str, label: &str, value: &mut f64, range: RangeInclusive<f64>, suffix: &str) -> Response {
    if dense(ui).is_none() {
        return ui
            .horizontal(|ui| {
                if !label.is_empty() {
                    ui.label(tr(label));
                }
                ui.add(egui::DragValue::new(value).range(range).speed(1.0).suffix(suffix.to_owned()))
            })
            .inner;
    }
    let h = look::style_of(ui).grid.control_h;
    lib_form::row(ui, label, h, |ui, rect| {
        let key = egui::Id::new(("mf-number-draft", widget));
        let shown = format!("{}{suffix}", trim_number(*value));
        let mut text: String = ui.data(|d| d.get_temp(key)).unwrap_or_else(|| shown.clone());
        let half = Rect::from_min_size(rect.min, vec2((rect.width() * 0.5).floor().max(1.0), rect.height()));
        let out = lib_form::text_in(ui, half, TextField::singleline(widget, &mut text).select_on_focus(true).label(tr(label)), widget, 1);
        let mut response = out.response.clone();
        if out.committed() {
            let digits = text.trim().trim_end_matches(|c: char| !c.is_ascii_digit() && c != '.').trim();
            if let Ok(v) = digits.parse::<f64>()
                && v.is_finite()
            {
                let v = v.clamp(*range.start(), *range.end());
                if (v - *value).abs() > f64::EPSILON {
                    *value = v;
                    response.mark_changed();
                }
            }
        }
        if out.editing && !out.committed() && !out.cancelled() {
            ui.data_mut(|d| d.insert_temp(key, text));
        } else {
            ui.data_mut(|d| d.remove::<String>(key));
        }
        response
    })
}

fn trim_number(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

// ------------------------------------------------------------------------------------------------ choices

/// A drop-down: `shown` on its face, `items` in the list that opens from it (`dropdown:{id}`). Before: an egui combo
/// box with the same salt.
pub fn dropdown(ui: &mut Ui, id: &str, label: &str, shown: &str, items: impl FnOnce(&mut Ui)) -> Response {
    if dense(ui).is_none() {
        return ui
            .horizontal(|ui| {
                if !label.is_empty() {
                    ui.label(tr(label));
                }
                egui::ComboBox::from_id_salt(id.to_owned()).selected_text(shown.to_owned()).show_ui(ui, items).response
            })
            .inner;
    }
    let h = look::style_of(ui).grid.control_h;
    lib_form::row(ui, label, h, |ui, rect| {
        let r = parts::dropdown(ui, rect, ("mf-dropdown", id), shown, PLAIN);
        register(ui.ctx(), format!("dropdown:{id}"), rect);
        let width = rect.width();
        egui::Popup::menu(&r).show(|ui| {
            ui.set_min_width(width);
            items(ui);
        });
        r
    })
}

/// A choice of a few that sit side by side as joined keys across the control column; of many, as rows with a radio
/// ring. `regs` are the ids each key is registered under. Returns the index that was clicked.
pub fn choice(ui: &mut Ui, id: &str, label: &str, names: &[&str], regs: &[String], chosen: usize) -> Option<usize> {
    let mut clicked = None;
    let Some(s) = dense(ui) else {
        ui.horizontal(|ui| {
            if !label.is_empty() {
                ui.label(tr(label));
            }
            for (i, name) in names.iter().enumerate() {
                let r = ui.selectable_label(chosen == i, tr(name));
                if let Some(reg) = regs.get(i) {
                    register(ui.ctx(), reg.clone(), r.rect);
                }
                if r.clicked() {
                    clicked = Some(i);
                }
            }
        });
        return clicked;
    };
    let g = &s.grid;
    let f = Form::of(ui);
    let d = Draw::of(ui);
    let need: f32 = names.iter().map(|n| d.key_w(tr(n))).sum();
    if need <= f.cols.control_w {
        lib_form::row(ui, label, g.control_h, |ui, rect| {
            let marks: Vec<Mark<'_>> = names.iter().map(|n| Mark::Text(tr(n))).collect();
            for (cell, reg) in Draw::of(ui).joined(rect, &[names.len()]).iter().zip(regs) {
                register(ui.ctx(), reg.clone(), cell.content);
            }
            clicked = parts::segments(ui, rect, ("mf-choice", id), &marks, Some(chosen), true);
        });
    } else {
        clicked = radios(ui, id, label, names, regs, chosen);
    }
    clicked
}

/// Rows with a radio ring, one holding. `label` stands at the first row.
pub fn radios(ui: &mut Ui, id: &str, label: &str, names: &[&str], regs: &[String], chosen: usize) -> Option<usize> {
    let mut clicked = None;
    let Some(s) = dense(ui) else {
        for (i, name) in names.iter().enumerate() {
            let r = ui.radio(chosen == i, tr(name));
            if let Some(reg) = regs.get(i) {
                register(ui.ctx(), reg.clone(), r.rect);
            }
            if r.clicked() {
                clicked = Some(i);
            }
        }
        return clicked;
    };
    let g = &s.grid;
    for (i, name) in names.iter().enumerate() {
        let shown = if i == 0 { label } else { "" };
        lib_form::row_gap(ui, shown, g.tick_row, 0.0, |ui, rect| {
            let r = parts::radio(ui, rect.left(), rect.center().y, ("mf-radio", id, i), tr(name), chosen == i, PLAIN);
            if let Some(reg) = regs.get(i) {
                register(ui.ctx(), reg.clone(), r.rect);
            }
            if r.clicked() {
                clicked = Some(i);
            }
        });
    }
    ui.add_space(g.step);
    clicked
}

/// A tick box with its name in the control column.
pub fn check(ui: &mut Ui, value: &mut bool, text: &str) -> Response {
    let Some(s) = dense(ui) else { return ui.checkbox(value, tr(text)) };
    let g = &s.grid;
    lib_form::row_gap(ui, "", g.tick_row, 0.0, |ui, rect| {
        let id = ui.auto_id_with(("mf-check", text));
        let mut r = parts::tick(ui, rect.left(), rect.center().y, id, tr(text), false, value, PLAIN);
        if r.clicked() {
            r.mark_changed();
        }
        r
    })
}

// ------------------------------------------------------------------------------------------------ colours

/// A key that holds a colour, with the picker under it. Returns the key's response, marked changed when the colour was.
fn chip_key(ui: &mut Ui, rect: Rect, id: &str, rgb: &mut [u8; 3], name: &str) -> Response {
    let [r, g, b] = *rgb;
    let resp = parts::key(ui, rect, ("mf-chip", id), Mark::Chip(Color32::from_rgb(r, g, b), ""), PLAIN);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ColorButton, true, tr(name)));
    let mut resp = crate::color_readout::on_picker(resp, *rgb);
    let mut colour = Color32::from_rgb(r, g, b);
    let mut changed = false;
    egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        changed = egui::color_picker::color_picker_color32(ui, &mut colour, egui::color_picker::Alpha::Opaque);
    });
    if changed {
        *rgb = [colour.r(), colour.g(), colour.b()];
        resp.mark_changed();
    }
    resp
}

/// A colour: its name at the left, a colour key at the right of the control column. `access` names it for screen readers.
pub fn color(ui: &mut Ui, id: &str, label: &str, access: &str, rgb: &mut [u8; 3]) -> Response {
    let Some(s) = dense(ui) else {
        return ui
            .horizontal(|ui| {
                if !label.is_empty() {
                    ui.label(tr(label));
                }
                let r = crate::color_readout::on_picker(ui.color_edit_button_srgb(rgb), *rgb);
                crate::access::label(&r, access);
                r
            })
            .inner;
    };
    let g = &s.grid;
    lib_form::row(ui, label, g.control_h, |ui, rect| {
        let key = Rect::from_min_size(rect.min, vec2(2.0 * g.control_h, g.control_h));
        chip_key(ui, key, id, rgb, access)
    })
}

/// A tick box with a colour key at the right end of the same row; returns the tick's and the colour's responses.
pub fn check_color(ui: &mut Ui, id: &str, value: &mut bool, text: &str, access: &str, rgb: &mut [u8; 3]) -> (Response, Response) {
    let Some(s) = dense(ui) else {
        return ui
            .horizontal(|ui| {
                let a = ui.checkbox(value, tr(text));
                let b = crate::color_readout::on_picker(ui.color_edit_button_srgb(rgb), *rgb);
                crate::access::label(&b, access);
                (a, b)
            })
            .inner;
    };
    let g = &s.grid;
    lib_form::row_gap(ui, "", g.control_h, 0.0, |ui, rect| {
        let key = Rect::from_min_size(pos2(rect.right() - 2.0 * g.control_h, rect.top()), vec2(2.0 * g.control_h, g.control_h));
        let tid = ui.auto_id_with(("mf-check", id));
        let mut a = parts::tick(ui, rect.left(), rect.center().y, tid, tr(text), false, value, PLAIN);
        if a.clicked() {
            a.mark_changed();
        }
        let b = chip_key(ui, key, id, rgb, access);
        (a, b)
    })
}

// ------------------------------------------------------------------------------------------------ keys

/// A key of an action row.
pub struct Key<'a> {
    pub text: &'a str,
    /// The id it is registered under for the control channel.
    pub id: String,
    pub enabled: bool,
    pub tip: &'a str,
}

impl<'a> Key<'a> {
    pub fn new(text: &'a str, id: impl Into<String>) -> Key<'a> {
        Key { text, id: id.into(), enabled: true, tip: "" }
    }

    pub fn when(mut self, enabled: bool) -> Key<'a> {
        self.enabled = enabled;
        self
    }

    pub fn tip(mut self, tip: &'a str) -> Key<'a> {
        self.tip = tip;
        self
    }
}

/// Keys in the control column, each as wide as the others (in more rows when they do not fit one). Returns the one clicked.
/// Before: buttons in a row.
pub fn keys(ui: &mut Ui, label: &str, keys: &[Key<'_>]) -> Option<usize> {
    let mut clicked = None;
    let Some(s) = dense(ui) else {
        ui.horizontal(|ui| {
            for (i, k) in keys.iter().enumerate() {
                let r = ui.add_enabled(k.enabled, egui::Button::new(tr(k.text)));
                register(ui.ctx(), k.id.clone(), r.rect);
                let r = if k.tip.is_empty() { r } else { r.on_hover_text(tr(k.tip)) };
                if r.clicked() {
                    clicked = Some(i);
                }
            }
        });
        return clicked;
    };
    if keys.is_empty() {
        return None;
    }
    let g = &s.grid;
    let f = Form::of(ui);
    let d = Draw::of(ui);
    let widest = keys.iter().map(|k| d.key_w(tr(k.text))).fold(0.0, f32::max);
    let per_row = (((f.cols.control_w + g.step) / (widest + g.step)).floor() as usize).clamp(1, keys.len());
    let rows = keys.len().div_ceil(per_row);
    let h = rows as f32 * g.control_h + (rows - 1) as f32 * g.step;
    lib_form::row(ui, label, h, |ui, rect| {
        for (r, chunk) in keys.chunks(per_row).enumerate() {
            let w = ((rect.width() - (chunk.len() - 1) as f32 * g.step) / chunk.len() as f32).floor();
            for (c, k) in chunk.iter().enumerate() {
                let at = Rect::from_min_size(
                    pos2(rect.left() + c as f32 * (w + g.step), rect.top() + r as f32 * (g.control_h + g.step)),
                    vec2(w, g.control_h),
                );
                register(ui.ctx(), k.id.clone(), at);
                let resp = parts::key(ui, at, ("mf-key", &k.id), Mark::Text(tr(k.text)), Is::when(k.enabled));
                let resp = if k.tip.is_empty() { resp } else { resp.on_hover_text(tr(k.tip)) };
                if resp.clicked() {
                    clicked = Some(r * per_row + c);
                }
            }
        }
    });
    clicked
}

/// One key as wide as its name, standing in a row of its own flow (`ui.horizontal`): the kit's key in the new look.
pub fn key(ui: &mut Ui, id: &str, text: &str, enabled: bool) -> Response {
    let Some(s) = dense(ui) else { return ui.add_enabled(enabled, egui::Button::new(tr(text))) };
    let w = Draw::of(ui).key_w(tr(text)).max(s.grid.control_h);
    let (rect, _) = ui.allocate_exact_size(vec2(w, s.grid.control_h), Sense::hover());
    register(ui.ctx(), id.to_owned(), rect);
    parts::key(ui, rect, ("mf-key", id), Mark::Text(tr(text)), Is::when(enabled))
}

// ------------------------------------------------------------------------------------------------ sliders

/// What a slider row needs besides its value.
#[derive(Clone, Copy, Default)]
pub struct Slide<'a> {
    pub suffix: &'a str,
    pub log: bool,
    pub step: Option<f64>,
    /// Where the lit trail starts (the control's default); the range's start when none.
    pub rest: Option<f64>,
    pub decimals: Option<usize>,
}

impl<'a> Slide<'a> {
    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }
    pub fn log(mut self) -> Self {
        self.log = true;
        self
    }
    pub fn step(mut self, step: f64) -> Self {
        self.step = Some(step);
        self
    }
    pub fn rest(mut self, rest: f64) -> Self {
        self.rest = Some(rest);
        self
    }
}

fn to_share(v: f64, lo: f64, hi: f64, log: bool) -> f64 {
    if hi.partial_cmp(&lo) != Some(std::cmp::Ordering::Greater) || !v.is_finite() {
        return 0.0;
    }
    let share = if log && lo > 0.0 && v > 0.0 { (v.ln() - lo.ln()) / (hi.ln() - lo.ln()) } else { (v - lo) / (hi - lo) };
    share.clamp(0.0, 1.0)
}

fn from_share(t: f64, lo: f64, hi: f64, log: bool) -> f64 {
    if log && lo > 0.0 { (lo.ln() + t * (hi.ln() - lo.ln())).exp() } else { lo + t * (hi - lo) }
}

/// The number at the end of a slider row: with its unit when that fits the box.
fn number_text(d: &Draw<'_>, v: f64, integral: bool, span: f64, o: &Slide<'_>) -> (String, String) {
    let decimals = if integral {
        0
    } else {
        o.decimals.unwrap_or(if span <= 2.0 {
            2
        } else if span <= 20.0 {
            1
        } else {
            0
        })
    };
    let plain = format!("{v:.decimals$}");
    let g = &d.s.grid;
    let room = g.number_w - g.step - g.pad;
    let with = format!("{plain}{}", o.suffix);
    if !o.suffix.is_empty() && d.wide(&with) <= room { (with, plain) } else { (plain.clone(), plain) }
}

/// A slider row of the kit: its name at the left, the thin track with the Bold wheel, and the sunken number (a click on it
/// types a value). Before: egui's slider with its name beside it. Returns the track's response, marked changed when the value was.
pub fn slider<N: Numeric>(ui: &mut Ui, id: &str, label: &str, value: &mut N, range: RangeInclusive<N>, o: Slide<'_>) -> Response {
    let Some(s) = dense(ui) else {
        let mut sl = egui::Slider::new(value, range).text(tr(label));
        if !o.suffix.is_empty() {
            sl = sl.suffix(o.suffix.to_owned());
        }
        if o.log {
            sl = sl.logarithmic(true);
        }
        if let Some(step) = o.step {
            sl = sl.step_by(step);
        }
        return ui.add(sl);
    };
    let g = &s.grid;
    let f = Form::of(ui);
    let (alloc, _) = ui.allocate_exact_size(vec2(f.cols.width, g.slider_row), Sense::hover());
    let row = Rect::from_min_size(pos2(f.left, alloc.top()), alloc.size());
    let d = Draw::of(ui);
    let geo = d.slider_geometry(&f.cols, row);
    let ring = s.wheel[0] / 2.0;
    let (lo, hi) = (range.start().to_f64(), range.end().to_f64());
    let cur = value.to_f64();
    let integral = N::INTEGRAL;
    let mut hit = ui.interact(geo.hit.expand2(vec2(ring, 0.0)), ui.id().with((id, "mf-track")), Sense::click_and_drag());
    hit.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Slider, true, tr(label).to_string()));
    let mut new = cur;
    if hit.is_pointer_button_down_on()
        && let Some(p) = hit.interact_pointer_pos()
    {
        let t = f64::from(((p.x - geo.track.left()) / geo.track.width().max(1.0)).clamp(0.0, 1.0));
        new = from_share(t, lo, hi, o.log);
    }
    let snap = |v: f64| -> f64 {
        let v = match o.step {
            Some(step) if step > 0.0 => (v / step).round() * step,
            _ if integral => v.round(),
            _ => v,
        };
        v.clamp(lo.min(hi), hi.max(lo))
    };
    let number_id = ui.id().with((id, "mf-number"));
    let number = ui.interact(geo.number, number_id, Sense::click());
    let draft_id = number_id.with("draft");
    let mut draft: Option<(String, u8)> = ui.data(|dt| dt.get_temp(draft_id));
    let (shown, plain) = number_text(&d, cur, integral, (hi - lo).abs(), &o);
    if number.clicked() && draft.is_none() {
        draft = Some((plain.clone(), 0));
    }
    let mut changed = false;
    let mut new_value = snap(new);
    let state = if hit.dragged() || hit.is_pointer_button_down_on() {
        State::Pressed
    } else if hit.hovered() || number.hovered() {
        State::Hover
    } else {
        State::Normal
    };
    let [_, middle, _] = s.track;
    let rest = o.rest.unwrap_or(lo);
    let moved = (cur - rest).abs() > 1e-9;
    let at = to_share(if (new_value - cur).abs() > 0.0 { new_value } else { cur }, lo, hi, o.log) as f32;
    d.slider(
        &f.cols,
        row,
        tr(label),
        &[middle, middle],
        Some(to_share(rest, lo, hi, o.log) as f32),
        at,
        moved,
        state,
        if draft.is_some() { "" } else { &shown },
    );
    if let Some((mut text, frames)) = draft {
        let mut child = ui.new_child(UiBuilder::new().max_rect(geo.number).layout(Layout::right_to_left(Align::Center)));
        let field = TextField::singleline(&format!("{id}:field"), &mut text)
            .horizontal_align(Align::RIGHT)
            .width(geo.number.width())
            .margin(egui::Margin::ZERO)
            .select_on_focus(true)
            .begin_edit(frames == 0)
            .show(&mut child);
        if frames < 2 {
            field.response.request_focus();
            ui.data_mut(|dt| dt.insert_temp(draft_id, (text, frames + 1)));
        } else if field.ending.is_some() || !field.editing {
            if !field.cancelled() {
                let digits = text.trim().trim_end_matches(|c: char| !c.is_ascii_digit() && c != '.').trim();
                if let Ok(v) = digits.parse::<f64>()
                    && v.is_finite()
                {
                    new_value = snap(v);
                }
            }
            ui.data_mut(|dt| dt.remove::<(String, u8)>(draft_id));
        } else {
            ui.data_mut(|dt| dt.insert_temp(draft_id, (text, frames)));
        }
    }
    if (new_value - cur).abs() > 1e-12 {
        *value = N::from_f64(new_value);
        changed = true;
    }
    register(ui.ctx(), id.to_owned(), geo.track);
    if changed {
        hit.mark_changed();
    }
    hit
}

// ------------------------------------------------------------------------------------------------ lists

/// A row of a list, `grid.list_row` high and as wide as the panel (a template, a saved location, a track).
pub fn list_row(ui: &mut Ui, id: &str, name: &str, end: &str, selected: bool) -> Response {
    list_row_full(ui, id, name, end, selected, 0, None)
}

/// [`list_row`] that sits `depth` steps in and may fold (`fold`: its state).
pub fn list_row_full(ui: &mut Ui, id: &str, name: &str, end: &str, selected: bool, depth: u8, fold: Option<bool>) -> Response {
    let s = look::style_of(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), s.grid.list_row), Sense::hover());
    let row = look::Row { name, end, depth, fold, ..look::Row::default() };
    let is = if selected { look::CHOSEN } else { PLAIN };
    let resp = look::rows::row(ui, rect, ("mf-list", id), &row, is);
    register(ui.ctx(), id.to_owned(), rect);
    resp
}

/// [`list_row`] with an optional tick box at its front (`tick`: ticked or not) and icons at its end (`tails`). Answers: the
/// row, the index of the icon that was clicked, and whether the tick box was.
pub fn list_row_tail(
    ui: &mut Ui,
    id: &str,
    name: &str,
    selected: bool,
    tick: Option<bool>,
    tails: &[look::Tail<'_>],
) -> (Response, Option<usize>, bool) {
    let s = look::style_of(ui);
    let g = &s.grid;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), g.list_row), Sense::hover());
    let row = look::Row { name, tail: tails, tick: tick.map(|on| on.then_some(Icon::Check)), ..look::Row::default() };
    let is = if selected { look::CHOSEN } else { PLAIN };
    let resp = look::rows::row(ui, rect, ("mf-list", id), &row, is);
    register(ui.ctx(), id.to_owned(), rect);
    let mut hit = None;
    for (i, t) in tails.iter().enumerate() {
        if look::rows::tail(ui, rect, ("mf-tail", id, i), i, t.name).clicked() {
            hit = Some(i);
        }
    }
    let mut ticked = false;
    if tick.is_some() {
        let square = Rect::from_min_size(pos2(rect.left() + g.margin + g.tick + g.step, rect.center().y - g.tick / 2.0), vec2(g.tick, g.tick));
        ticked = ui.interact(square.expand(g.line), ui.id().with(("mf-tick", id)), Sense::click()).clicked();
    }
    (resp, hit, ticked)
}

/// A small caption over a list (a template group's name), in the second ink.
pub fn caption(ui: &mut Ui, text: &str) {
    let s = look::style_of(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), s.grid.list_row), Sense::hover());
    let d = Draw::of(ui);
    d.text(rect.shrink2(vec2(s.grid.margin, 0.0)), Align::Min, rect.center().y, d.strong(), tr(text));
}

// ------------------------------------------------------------------------------------------------ bars

/// A bar across the top or bottom of the page, in the frame's toolbar style: one run of parts from the left and one from the right.
pub struct Strip {
    pub s: &'static Style,
    pub bar: Rect,
    left: f32,
    right: f32,
}

/// What one key or run of joined keys on a [`Strip`] holds.
pub struct BarKey<'a> {
    pub id: String,
    pub mark: Mark<'a>,
    pub tip: &'a str,
    pub on: bool,
}

impl Strip {
    /// Paints the bar over `bar` (`grid.footer_h` high).
    pub fn new(ui: &Ui, bar: Rect) -> Strip {
        let s = look::style_of(ui);
        Draw::of(ui).bar(bar);
        Strip { s, bar, left: bar.left() + s.grid.margin, right: bar.right() - s.grid.margin }
    }

    /// The room that is left between the two runs.
    pub fn room(&self) -> f32 {
        (self.right - self.left).max(0.0)
    }

    fn slot(&self, x: f32, w: f32) -> Rect {
        let h = self.s.grid.footer_key;
        Rect::from_min_size(pos2(x, self.bar.center().y - h / 2.0), vec2(w, h))
    }

    /// Takes `w` from the left (or the right) end: the rectangle it covers.
    pub fn take(&mut self, from_left: bool, w: f32) -> Rect {
        let w = w.min(self.room());
        if from_left {
            let r = self.slot(self.left, w);
            self.left += w + self.s.grid.step;
            r
        } else {
            self.right -= w;
            let r = self.slot(self.right, w);
            self.right -= self.s.grid.step;
            r
        }
    }

    /// Plain text; its rectangle is as wide as the words. `dim` puts it in the second ink.
    pub fn text(&mut self, ui: &Ui, from_left: bool, text: &str, dim: bool) -> Rect {
        let d = Draw::of(ui);
        let w = d.wide(text);
        let r = self.take(from_left, w);
        let t = if dim { d.dim() } else { d.body() };
        d.text(r, Align::Min, r.center().y, t, text);
        r
    }

    /// A key of its own (`id` is registered), as wide as `w` or its name.
    pub fn key(&mut self, ui: &mut Ui, from_left: bool, k: &BarKey<'_>, w: Option<f32>, enabled: bool) -> Response {
        let d = Draw::of(ui);
        let w = w.unwrap_or_else(|| match k.mark {
            Mark::Text(t) => d.key_w(t),
            Mark::Both(_, t) => d.key_w(t) + self.s.grid.icon + self.s.grid.step,
            _ => self.s.grid.footer_key,
        });
        let rect = self.take(from_left, w.max(self.s.grid.footer_key));
        bar_key(ui, rect, k, enabled)
    }

    /// Joined keys, one width each; the index clicked.
    pub fn keys(&mut self, ui: &mut Ui, from_left: bool, items: &[BarKey<'_>], enabled: bool) -> Option<usize> {
        let d = Draw::of(ui);
        let each = items
            .iter()
            .map(|k| match k.mark {
                Mark::Text(t) => d.key_w(t),
                _ => self.s.grid.footer_key,
            })
            .fold(self.s.grid.footer_key, f32::max);
        let rect = self.take(from_left, each * items.len() as f32);
        bar_keys(ui, rect, items, enabled)
    }

    /// A drop-down of the bar: `shown` on its face, `items` in the list.
    pub fn dropdown(&mut self, ui: &mut Ui, from_left: bool, id: &str, shown: &str, items: impl FnOnce(&mut Ui)) -> Response {
        let d = Draw::of(ui);
        let g = &self.s.grid;
        let w = d.wide(shown) + 2.0 * g.pad + g.tick + 2.0 * g.pad;
        let rect = self.take(from_left, w.max(g.number_w * 2.0));
        let r = parts::dropdown(ui, rect, ("mf-bar-dropdown", id), shown, PLAIN);
        register(ui.ctx(), format!("dropdown:{id}"), rect);
        let width = rect.width();
        egui::Popup::menu(&r).show(|ui| {
            ui.set_min_width(width);
            items(ui);
        });
        r
    }
}

/// One key of a bar.
pub fn bar_key(ui: &mut Ui, rect: Rect, k: &BarKey<'_>, enabled: bool) -> Response {
    register(ui.ctx(), k.id.clone(), rect);
    let tip = tr(k.tip);
    let resp = ui.interact(rect, egui::Id::new(("bar-key", &k.id)), if enabled { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, enabled, k.on, tip));
    Draw::of(ui).key(rect, k.mark, parts::state_of(&resp, Is { selected: k.on, enabled }));
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

/// Joined keys in `rect` (the chosen one drawn last, as its outline lies over its neighbours'); the index clicked.
pub fn bar_keys(ui: &mut Ui, rect: Rect, items: &[BarKey<'_>], enabled: bool) -> Option<usize> {
    let d = Draw::of(ui);
    let joints = d.joined(rect, &[items.len()]);
    let mut clicked = None;
    let mut states = Vec::new();
    for (i, k) in items.iter().enumerate() {
        let Some(j) = joints.get(i) else { continue };
        register(ui.ctx(), k.id.clone(), j.content);
        let tip = tr(k.tip);
        let resp = ui.interact(j.content, egui::Id::new(("bar-key", &k.id)), if enabled { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, enabled, k.on, tip));
        let state = parts::state_of(&resp, Is { selected: k.on, enabled });
        if resp.clicked() {
            clicked = Some(i);
        }
        if !tip.is_empty() {
            resp.on_hover_text(tip);
        }
        states.push((i, k.on, state));
    }
    for (i, _, st) in states.iter().filter(|s| !s.1).chain(states.iter().filter(|s| s.1)) {
        if let (Some(j), Some(k)) = (joints.get(*i), items.get(*i)) {
            d.joint(j, k.mark, *st);
        }
    }
    clicked
}

/// A thin slider inside a bar, `width` wide at the next free spot of the run (from the left or the right). `id` is registered
/// on the track. Returns the track's response, marked changed when the value was.
pub fn bar_slider(strip: &mut Strip, ui: &mut Ui, from_left: bool, id: &str, value: &mut f32, range: RangeInclusive<f32>, width: f32) -> Response {
    let s = strip.s;
    let rect = strip.take(from_left, width);
    let (lo, hi) = (*range.start(), *range.end());
    let mut changed = false;
    let mut resp = ui.interact(rect, egui::Id::new(("mf-bar-slider", id)), Sense::click_and_drag());
    if (resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on())
        && let Some(p) = resp.interact_pointer_pos()
    {
        let t = ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        let v = lo + (hi - lo) * t;
        if (v - *value).abs() > f32::EPSILON {
            *value = v;
            changed = true;
        }
    }
    let at = if hi > lo { ((*value - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.0 };
    let y = rect.center().y;
    let track = Rect::from_min_size(pos2(rect.left(), y - s.grid.track_h / 2.0), vec2(rect.width(), s.grid.track_h));
    let [_, middle, _] = s.track;
    let state = if resp.dragged() {
        State::Pressed
    } else if resp.hovered() {
        State::Hover
    } else {
        State::Normal
    };
    look::paint::track(ui.painter(), s, track, &[middle, middle], None, at, true);
    look::paint::thumb(ui.painter(), s, track.left() + track.width() * at, y, look::paint::Grip { state, moved: false });
    register(ui.ctx(), id.to_owned(), rect);
    if changed {
        resp.mark_changed();
    }
    resp
}

/// The mark of a plain left or right arrow key.
pub fn arrow(left: bool) -> Mark<'static> {
    Mark::Icon(if left { Icon::ChevronLeft } else { Icon::ChevronRight }, "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_round_trip_along_a_line_and_a_log_scale() {
        for log in [false, true] {
            let t = to_share(5.0, 1.0, 10.0, log);
            assert!((0.0..=1.0).contains(&t));
            assert!((from_share(t, 1.0, 10.0, log) - 5.0).abs() < 1e-9);
        }
        assert_eq!(to_share(3.0, 2.0, 2.0, false), 0.0);
        assert_eq!(to_share(f64::NAN, 0.0, 1.0, false), 0.0);
    }
}
