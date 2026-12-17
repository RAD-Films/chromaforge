//! The Library grid's cell in the new look: name and type above the photo, the photo, and a foot with
//! flag, stars, edit marks and label. Three solid greys (plain, selected, active), a white border round
//! the active photo only, flag style A (a white foot and a black foot). The kit's picture is
//! `mockups/out/full/9-library-grid.png`; every size and colour comes from `look::style`.
//!
//! Classic keeps its own cell (`grid::cell_classic`). Both share the code that reads the photo, requests
//! its thumbnail and answers clicks (`grid::cell`).

use egui::{Align, Color32, CornerRadius, Rect, Response, Sense, pos2, vec2};
use lcc_catalog::{Flag, Photo};
use lcc_engine::SelectionState;

use super::grid::{
    CellGeo, Overlays, exposure_line, import_strip, label_color, note_cell, paint_loading_cue, photo_overlays, request_thumb, synced_hold, thumb_px,
};
use crate::LccApp;
use crate::icons::Icon;
use crate::look::parts::Text;
use crate::look::{Draw, State, Style, paint};
use crate::widgets::register;

/// Height of the foot under a photo for thumbnails of about `target` points: the kit's 20 from a medium
/// size up, shrinking with the thumbnail slider so the marks never swamp a small cell.
pub fn foot_height(s: &Style, target: f32) -> f32 {
    let top = s.grid.grid_marks;
    if target.is_finite() { (target / 8.0).clamp((top * 0.6).round(), top).round() } else { top }
}

/// The cell's marks for one photo, from `x0` to `x1` in `foot`, in `ink`. Marks shrink with the foot
/// (`k` is its height over the kit's) and drop out from the least important when the cell is narrow:
/// first the export mark, then the edit mark, then the stars fold into one star and a number.
pub(super) fn foot_marks(d: &Draw, foot: Rect, x0: f32, x1: f32, photo: &Photo, flag: Option<Icon>, ink: Color32, k: f32) {
    let g = &d.s.grid;
    let tick = (g.tick * k).round().max(8.0);
    let step = (g.step * k).round().max(2.0);
    let y = foot.center().y;
    let stars = usize::from(photo.rating.min(5));
    let mut right_items = vec![];
    if photo.label.is_some() {
        right_items.push(0u8);
    }
    if photo.is_edited() {
        right_items.push(1);
    }
    if photo.exported.is_some() {
        right_items.push(2);
    }
    let left_w = |folded: bool| {
        let flag_w = if flag.is_some() { tick + step } else { 0.0 };
        let star_w = if folded { tick + 2.0 * tick } else { stars as f32 * tick };
        flag_w + if stars > 0 { star_w } else { 0.0 }
    };
    let right_w = |items: &[u8]| items.iter().map(|_| tick + step).sum::<f32>();
    let room = (x1 - x0).max(0.0);
    let mut folded = false;
    while !right_items.is_empty() && left_w(false) + right_w(&right_items) > room && right_items.last() != Some(&0) {
        right_items.pop();
    }
    if left_w(false) + right_w(&right_items) > room && stars > 1 {
        folded = true;
    }
    let mut from = x0;
    if let Some(icon) = flag {
        d.icon(pos2(from + tick / 2.0, y), tick, icon, ink);
        from += tick + step;
    }
    if stars > 0 {
        if folded {
            d.icon(pos2(from + tick / 2.0, y), tick, Icon::StarFilled, ink);
            let t = Text { size: (d.s.text.body * k).max(8.0), strong: true, color: ink };
            d.text(Rect::from_min_max(pos2(from + tick + 2.0, foot.top()), pos2(x1, foot.bottom())), Align::Min, y, t, &stars.to_string());
        } else {
            for i in 0..stars {
                d.icon(pos2(from + tick / 2.0 + i as f32 * tick, y), tick, Icon::StarFilled, ink);
            }
        }
    }
    let mut x = x1;
    for item in right_items {
        let at = pos2(x - tick / 2.0, y);
        match item {
            0 => {
                if let Some(l) = photo.label {
                    let chip = Rect::from_center_size(at, vec2(tick, tick));
                    d.p.add(paint::plate(d.p, chip, CornerRadius::same(2), d.s.badge, d.s.badge));
                    let inner = label_color(l);
                    d.p.add(paint::plate(d.p, chip.shrink(g.line), CornerRadius::same(1), inner, inner));
                }
            }
            1 => d.icon(at, tick, Icon::Sliders, ink),
            _ => d.icon(at, tick, Icon::Share, ink),
        }
        x -= tick + step;
    }
}

/// The ink for marks on a foot of colour `foot`: `ink` where it reads there, white or black where it doesn't
/// (a light theme's dark ink on the black foot of a rejected photo).
pub fn on_foot(foot: Color32, ink: Color32) -> Color32 {
    let luma = |c: Color32| 0.299 * f32::from(c.r()) + 0.587 * f32::from(c.g()) + 0.114 * f32::from(c.b());
    if (luma(foot) - luma(ink)).abs() >= 100.0 {
        ink
    } else if luma(foot) < 128.0 {
        Color32::WHITE
    } else {
        Color32::BLACK
    }
}

/// The left edge of the header's badges for the stack badge to sit beside, saved by the cell that drew them.
fn head_slot(id: u64) -> egui::Id {
    egui::Id::new(("cell-head-left", id))
}

/// Where the stack badge of photo `id` goes in this frame: left of the badges in the cell's header,
/// as `(right edge, row centre)`. `None` when the cell has no header (the badge then sits on the picture).
pub fn head_left(ctx: &egui::Context, id: u64) -> Option<(f32, f32)> {
    let (frame, x, y) = ctx.data(|d| d.get_temp::<(u64, f32, f32)>(head_slot(id)))?;
    (frame == ctx.cumulative_frame_nr()).then_some((x, y))
}

/// A stack's badge in a cell's header: the stack mark and the count, or the position in an open stack.
/// Returns its rectangle.
pub fn stack_chip(d: &Draw, right: f32, y: f32, text: &str, open_first: bool, hover: bool) -> Rect {
    let g = &d.s.grid;
    let w = d.badge_w(text) + g.mark + g.step;
    let r = Rect::from_min_size(pos2(right - w, y - g.badge_h / 2.0), vec2(w, g.badge_h));
    let fill = if hover { d.s.cell_over } else { d.s.badge };
    d.p.add(paint::plate(d.p, r, CornerRadius::same(2), fill, fill));
    if open_first {
        d.p.rect_stroke(r, CornerRadius::same(2), egui::Stroke::new(g.line, d.s.focus), egui::StrokeKind::Inside);
    }
    d.icon(pos2(r.left() + g.step + g.mark / 2.0 + g.line, y), g.mark, Icon::Stack, d.s.ink);
    let room = Rect::from_min_max(pos2(r.left() + g.step + g.mark + g.step, r.top()), pos2(r.right() - g.step, r.bottom()));
    d.text(room, Align::Min, y, d.body(), text);
    r
}

fn shown_slot(id: u64) -> egui::Id {
    egui::Id::new(("cell-shown", id))
}

/// The picture of photo `id` as the new look drew it this frame, and whether its virtual-copy tag is on
/// the picture (not in the header). `None` when its cell was drawn another way.
pub fn shown(ctx: &egui::Context, id: u64) -> Option<(Rect, bool)> {
    let (frame, rect, copy) = ctx.data(|d| d.get_temp::<(u64, Rect, bool)>(shown_slot(id)))?;
    (frame == ctx.cumulative_frame_nr()).then_some((rect, copy))
}

/// Draws one cell and returns the picture's rectangle (where a click means "this photo is the active one").
pub(crate) fn cell_look(app: &mut LccApp, ui: &mut egui::Ui, photo: &Photo, resp: &Response, geo: CellGeo, state: SelectionState) -> Rect {
    let CellGeo { r, square, onscreen, ppp, index } = geo;
    let id = photo.id;
    let d = Draw::of(ui);
    let g = &d.s.grid;
    let selected = state != SelectionState::NotSelected;
    let active = state == SelectionState::Active;
    let hovered = resp.hovered();

    let strip_h = foot_height(d.s, app.ui.thumb_size).min((r.height() * 0.4).floor());
    let foot = Rect::from_min_max(pos2(r.left(), r.bottom() - strip_h), r.max);
    let k = (strip_h / g.grid_marks).clamp(0.5, 1.0);
    let expanded = square && app.ui.lib.cell_style == crate::libtools::CellStyle::Expanded;
    let named = square && (expanded || app.ui.show_filenames) && r.width() >= 84.0;
    let head_h = match (named, expanded) {
        (false, _) => 0.0,
        (true, true) => 40.0,
        (true, false) => 2.0 * g.step + g.number_h,
    };
    let pad = (r.width() * 0.05).clamp(2.0, g.pad).round();
    let pic = if square {
        let top = r.top() + if head_h > 0.0 { head_h } else { pad };
        let bottom = foot.top() - (pad * 0.75).round().max(2.0);
        Rect::from_min_max(pos2(r.left() + pad, top), pos2(r.right() - pad, bottom.max(top)))
    } else {
        let inset = pad.min(3.0);
        Rect::from_min_max(pos2(r.left() + inset, r.top() + inset), pos2(r.right() - inset, (foot.top() - inset).max(r.top() + inset)))
    };

    let show_badges = expanded
        || match app.ui.settings.grid_badges {
            crate::state::GridBadges::Auto => hovered || selected || photo.rating > 0 || photo.flag != Flag::None || photo.label.is_some(),
            crate::state::GridBadges::Always => true,
            crate::state::GridBadges::Never => false,
        };
    let flag = match photo.flag {
        Flag::Pick if show_badges => Some(Icon::FlagPickFilled),
        Flag::Reject if show_badges => Some(Icon::FlagReject),
        _ => None,
    };
    let ink = d.thumb_frame(r, foot, flag, if hovered { State::Hover } else { State::Normal }, selected, active);
    let ink = if flag == Some(Icon::FlagReject) { on_foot(d.s.rejected, ink) } else { ink };

    // the picture
    let size = thumb_px(pic.width().max(pic.height()), ppp);
    app.sync_thumb_px = size;
    // (a cell off screen, in the rows drawn ahead, waits while Auto Sync changes its photo: it renders when it scrolls
    // into view, or once the edits pause)
    if onscreen || !synced_hold(app, id) {
        request_thumb(app, id, size, if onscreen { 10 } else { 5 });
    }
    if onscreen {
        note_cell(app, id);
    }
    let failed = app.renderer.thumb(id).is_none() && app.renderer.thumb_failure(id).is_some();
    let shown = if let Some(tex) = app.renderer.thumb(id) {
        let [tw, th] = tex.size;
        // Preserve the decoded preview's ratio when it differs from the catalog dimensions.
        let fit = super::detail::fit_texture_rect(pic, [tw, th]);
        d.p.image(tex.id(), fit, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        fit
    } else {
        let ph = if square { super::detail::fit_texture_rect(pic, [3, 2]) } else { pic };
        d.p.add(paint::block(d.p, ph, d.s.panel));
        if failed {
            d.icon(ph.center(), (g.icon * 1.3).round(), Icon::Warning, d.s.alarm);
        } else {
            paint_loading_cue(d.p, &crate::theme::Tokens::get(ui.ctx()), pic, ph, "badge:loading:", id.0);
        }
        ph
    };
    d.thumb_over(shown, flag, active);
    crate::video_ui::grid_badge(ui, shown, photo);

    // the header: name and type, with the marks that say something is wrong or special
    let away = crate::auto_locate::badge_lines(app, id);
    let mut header_done = false;
    if named && expanded {
        super::cells::expanded_header(app, ui, photo, r, index);
    } else if named {
        let head_y = r.top() + g.step + g.number_h / 2.0;
        let mut from = d.badge(r.right() - pad, head_y, &photo.format);
        if let Some(copy) = photo.virtual_copy_name() {
            from = d.badge(from - g.step, head_y, copy);
        }
        if away.is_some() || failed {
            let at = Rect::from_min_size(pos2(from - g.step - g.badge_h, head_y - g.badge_h / 2.0), vec2(g.badge_h, g.badge_h));
            d.p.add(paint::plate(d.p, at, CornerRadius::same(2), d.s.alarm, d.s.alarm));
            d.icon(at.center(), g.mark, Icon::Warning, d.s.ink);
            from = at.left();
            if let Some(lines) = &away {
                register(ui.ctx(), format!("badge:missing:{}", id.0), at);
                let tip = ui.interact(at, egui::Id::new(("missing-badge", id.0)), Sense::hover());
                tip.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, lines.join(". ")));
                tip.on_hover_ui(|ui| {
                    ui.label(egui::RichText::new(lines.first().cloned().unwrap_or_default()).strong());
                    for line in lines.iter().skip(1) {
                        ui.label(line);
                    }
                });
            }
        }
        let m = &photo.meta;
        let name = match app.ui.grid_info.as_str() {
            "exposure" => exposure_line(m).unwrap_or_default(),
            "date" => photo.captured.as_deref().map(crate::i18n::display_time).unwrap_or_else(|| crate::i18n::tr("No date").into()),
            _ => photo.file_name.rsplit_once('.').map(|(n, _)| n.to_string()).unwrap_or(photo.file_name.clone()),
        };
        let colour = if away.is_some() || failed { d.s.ink_off } else { d.s.ink };
        let room = Rect::from_min_max(pos2(r.left() + pad, r.top()), pos2(from - g.step, r.top() + head_h));
        d.text(room, Align::Min, head_y, Text { color: colour, ..d.body() }, &name);
        let frame = ui.ctx().cumulative_frame_nr();
        ui.ctx().data_mut(|data| data.insert_temp(head_slot(id.0), (frame, from, head_y)));
        header_done = true;
    }
    if !header_done {
        crate::auto_locate::badge(app, ui, id, shown);
    }
    import_strip(app, ui, photo, shown, square);

    // the foot
    let marks = foot.shrink2(vec2(pad, 0.0));
    register(ui.ctx(), format!("cellmarks:{}", id.0), marks);
    let shown_marks = show_badges || photo.label.is_some();
    if shown_marks {
        foot_marks(&d, foot, marks.left(), marks.right(), photo, flag, ink, k);
    }
    photo_overlays(app, ui, photo, shown, square, Overlays { copy_tag: !header_done, lift: 6.0 });
    let frame = ui.ctx().cumulative_frame_nr();
    ui.ctx().data_mut(|data| data.insert_temp(shown_slot(id.0), (frame, shown, !header_done)));
    shown
}

/// The frame of a face card or tile in the new look (People, a person's page, unnamed faces): the grey of
/// a grid cell, one of the three by what the card is, and the picture's rectangle inside it. `None`
/// when the new look is off.
pub fn face_frame(app: &LccApp, ui: &egui::Ui, r: Rect, inset: f32, selected: bool, hovered: bool) -> Option<Rect> {
    if !app.compact() {
        return None;
    }
    let s = crate::look::style_of(ui);
    let [plain, hover, chosen, _] = s.cell;
    let fill = if selected {
        chosen
    } else if hovered {
        hover
    } else {
        plain
    };
    ui.painter().add(paint::block(ui.painter(), r, fill));
    Some(r.shrink(inset))
}

/// The white border round a face that is the one at work.
pub fn face_border(ui: &egui::Ui, face: Rect) {
    Draw::of(ui).thumb_over(face, None, true);
}
