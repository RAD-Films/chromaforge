//! The window shell of the new look: a header bar with the title and a close key, a body inset by one gutter,
//! and (in `panels::dialogs`) keys of one size at the foot, the default one blue. Everything reads its sizes
//! from [`crate::look::style`]; the shell is on when the Compact - Dense layout is.

use egui::{Align, CornerRadius, Margin, Rect, Sense, Ui, pos2, vec2};

use crate::icons::Icon;
use crate::look::{self, Draw, Face};

/// Paints the header bar in `bar`: the title (15 pt) at the left, a close key at the right when `close` is
/// given (its widget id), and the seam under it. Returns whether the close key was pressed.
fn paint_bar(ui: &mut Ui, bar: Rect, title: &str, close: Option<&str>) -> bool {
    let s = look::style_of(ui);
    let g = &s.grid;
    // the close key: out of the Tab order (Esc closes), reachable by the pointer and by screen readers
    let side = g.header_h - 2.0 * g.step;
    let key = Rect::from_center_size(pos2(bar.right() - g.gutter - side / 2.0 + g.step, bar.center().y), vec2(side, side));
    let resp = close.map(|id| {
        let r = ui.interact(key, ui.id().with(("look-close", id)), Sense::CLICK);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, crate::i18n::tr("Close").to_string()));
        crate::widgets::register(ui.ctx(), id, key);
        r
    });
    let d = Draw::of(ui);
    let face = Face { under: egui::Color32::TRANSPARENT, ..s.header.normal };
    d.face(bar, CornerRadius { nw: g.radius.saturating_sub(1), ne: g.radius.saturating_sub(1), sw: 0, se: 0 }, &face);
    d.block(Rect::from_min_size(bar.left_bottom(), vec2(bar.width(), g.line)), s.seam);
    let text = look::parts::Text { size: s.text.window, ..d.body() };
    let shown = crate::i18n::tr(title).to_string();
    let room_right = if resp.is_some() { key.left() - g.step } else { bar.right() - g.gutter };
    let room = Rect::from_min_max(pos2(bar.left() + g.gutter, bar.top()), pos2(room_right, bar.bottom()));
    let placed = d.text(room, Align::Min, bar.center().y, text, &shown);
    crate::widgets::register(ui.ctx(), "dialog:title", placed.rect.expand2(vec2(0.0, 3.0)));
    let Some(resp) = resp else { return false };
    if resp.hovered() || resp.is_pointer_button_down_on() {
        d.face(key, d.round(), if resp.is_pointer_button_down_on() { &s.key.pressed } else { &s.key.hover });
    }
    d.icon(key.center(), g.icon, Icon::Close, if resp.hovered() { s.ink } else { s.icon });
    resp.clicked()
}

/// The header across a dialog window's width (the window has no margin of its own). Returns whether the close
/// key was pressed. Ids: `dialog:title`, `dialog:close`.
pub fn title_bar(ui: &mut Ui, title: &str) -> bool {
    let s = look::style_of(ui);
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width().max(1.0), s.grid.header_h), Sense::hover());
    paint_bar(ui, bar, title, Some("dialog:close"))
}

/// The header of a tool window whose frame ([`crate::dialog_frame::card_frame`]) has a margin on the sides and
/// none on top: the bar reaches out over the margin to the window's edges, then one gutter of space follows.
pub fn card_bar(ui: &mut Ui, title: &str, close: Option<&str>) -> bool {
    let s = look::style_of(ui);
    let g = &s.grid;
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width().max(1.0), g.header_h), Sense::hover());
    let bar = Rect::from_min_max(pos2(row.left() - g.gutter, row.top()), pos2(row.right() + g.gutter, row.bottom()));
    let pressed = paint_bar(ui, bar, title, close);
    ui.add_space(g.gutter - ui.spacing().item_spacing.y.min(g.gutter));
    pressed
}

/// The body of a dialog window: inset by one gutter on every side.
pub fn body_frame(ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)) {
    let gutter = look::style_of(ui).grid.gutter;
    egui::Frame::new().inner_margin(Margin { left: gutter as i8 + 6, right: gutter as i8 + 6, top: gutter as i8, bottom: gutter as i8 }).show(ui, |ui| add(ui));
}

/// The frame of a tool window in the new look: the window's own, with a gutter on the sides and below.
pub fn card_look_frame(ctx: &egui::Context) -> egui::Frame {
    let s = look::style_ctx(ctx);
    let gutter = s.grid.gutter as i8;
    look::rows::window_frame(s).inner_margin(Margin { left: gutter, right: gutter, top: 0, bottom: gutter })
}

/// A slider row of a dialog form in the kit's drawing: the name right-aligned in the label column, the thin track with
/// the Bold wheel, and the sunken number (a click on it types a value). `at` is the position on the track, 0 to 1;
/// `shown` is the number as text; `typed` turns a typed text into a position. The track is registered as `id`.
/// Returns whether the position changed.
pub fn slider_row(ui: &mut Ui, id: &str, label: &str, at: &mut f32, shown: &str, typed: &dyn Fn(&str) -> Option<f32>) -> bool {
    let s = look::style_of(ui);
    let g = &s.grid;
    let label_w = crate::dialog_frame::label_width(ui);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width().max(1.0), g.slider_row), Sense::hover());
    let ring = s.wheel[0] / 2.0;
    let label_rect = Rect::from_min_size(row.left_top(), vec2(label_w.min(row.width()), row.height()));
    let value = Rect::from_min_max(pos2((row.right() - g.number_w).max(label_rect.right()), row.top()), pos2(row.right(), row.bottom()));
    let track_l = label_rect.right() + g.gutter + ring;
    let track = Rect::from_min_max(pos2(track_l, row.top()), pos2((value.left() - g.gutter - ring).max(track_l + 1.0), row.bottom()));
    let mut changed = false;
    let resp = ui.interact(track.expand2(vec2(ring, 0.0)), ui.id().with((id, "track")), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Slider, true, crate::i18n::tr(label).to_string()));
    if resp.is_pointer_button_down_on()
        && let Some(p) = resp.interact_pointer_pos()
    {
        let to = ((p.x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0);
        if (to - *at).abs() > 1e-6 {
            *at = to;
            changed = true;
        }
    }
    let number_id = ui.id().with((id, "number"));
    let number = ui.interact(value, number_id, Sense::click());
    let draft_id = number_id.with("draft");
    let mut draft: Option<(String, u8)> = ui.data(|d| d.get_temp(draft_id));
    if number.clicked() && draft.is_none() {
        draft = Some((shown.to_string(), 0));
    }
    crate::widgets::register(ui.ctx(), id, track);
    let state = if resp.dragged() || resp.is_pointer_button_down_on() {
        look::State::Pressed
    } else if resp.hovered() || number.hovered() {
        look::State::Hover
    } else {
        look::State::Normal
    };
    let d = Draw::of(ui);
    let mid = row.center().y;
    d.text(label_rect, Align::Max, mid, d.body(), crate::i18n::tr(label));
    let y = track.top() + (track.height() / 2.0).floor();
    let line = Rect::from_min_size(pos2(track.left(), y - g.track_h / 2.0), vec2(track.width(), g.track_h));
    let [_, middle, _] = s.track;
    look::paint::track(ui.painter(), s, line, &[middle, middle], None, *at, true);
    look::paint::thumb(ui.painter(), s, track.left() + track.width() * *at, y, look::paint::Grip { state, moved: false });
    match draft {
        None => d.number(value, shown, if number.hovered() { look::State::Hover } else { look::State::Normal }),
        Some((mut text, frames)) => {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(value).layout(egui::Layout::right_to_left(Align::Center)));
            let field = crate::text_field::TextField::singleline(&format!("{id}:field"), &mut text)
                .horizontal_align(Align::RIGHT)
                .width(value.width())
                .margin(Margin::ZERO)
                .select_on_focus(true)
                .begin_edit(frames == 0)
                .show(&mut child);
            if frames < 2 {
                field.response.request_focus();
                ui.data_mut(|d| d.insert_temp(draft_id, (text, frames + 1)));
            } else if field.ending.is_some() || !field.editing {
                if !field.cancelled()
                    && let Some(p) = typed(&text)
                {
                    *at = p.clamp(0.0, 1.0);
                    changed = true;
                }
                ui.data_mut(|d| d.remove::<(String, u8)>(draft_id));
            } else {
                ui.data_mut(|d| d.insert_temp(draft_id, (text, frames)));
            }
        }
    }
    changed
}

/// A side panel's group name in the new look: the kit's section bar, open, across the panel (`section:{title}`).
/// False when the new look is off (the caller draws its own).
pub fn section_head(ui: &mut Ui, title: &str) -> bool {
    let Some(s) = look::dense(ui) else { return false };
    let name = crate::i18n::tr(title).to_string();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), s.grid.header_h), Sense::hover());
    look::parts::header(ui, rect, ("panel-head", title), &name, true, look::PLAIN);
    crate::widgets::register(ui.ctx(), format!("section:{title}"), rect);
    ui.add_space(s.grid.step);
    true
}
