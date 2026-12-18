//! Library's and Develop's Classic left columns (fork-owned). Library draws Navigator, Catalog,
//! Folders, Collections and Publish Services; Develop draws Classic's Develop column — Navigator,
//! Presets, Versions (Classic's Snapshots), History and Collections — with upstream's My Photos
//! sidebar offered there as a panel of its own (hidden by default, so a pull from upstream stays
//! mechanical), and it pins the Navigator above the scroll area, where Lightroom Classic keeps it.
//! Kept out of the shared `left.rs` (U.5): `left::show` hands the module's side to
//! [`show`], and the sidebar layout calls [`catalog_section`]. A child module of `left`, so it
//! uses that file's private helpers without widening them.

use egui::{Rect, pos2, vec2};
use lcc_catalog::AlbumId;
use lcc_engine::LibrarySource;
use serde_json::json;

use crate::LccApp;
use crate::icons::Icon;
use crate::module::PanelId;
use crate::widgets::icon_button;

/// A module's Classic left column: the panels of `side` in the user's order, each under its
/// collapsible header, in a scroll area as wide as its widest row.
pub(super) fn show(app: &mut LccApp, ui: &mut egui::Ui, side: &[PanelId]) {
    // Photo ▸ Show in Folders: the Folders panel opens, and so do the folders above the one shown
    // (`reveal_chosen` unfolds them again once its memory of the last reveal is cleared)
    // …and the column scrolls to its row (cleared once the panels are drawn)
    if side.contains(&PanelId::Folders)
        && let Some(path) = app.ui.reveal_folder.take()
    {
        crate::panels::classic::set_open(app, PanelId::Folders, true);
        ui.data_mut(|d| {
            d.remove::<Option<String>>(egui::Id::new(super::LIBFOLDER_REVEALED));
            d.insert_temp(egui::Id::new(super::SCROLL_TO_ROW), format!("libfolder:{path}").to_lowercase());
        });
    }
    let counts = app.caches.counts(&app.session.catalog);
    let (total, picks, deleted) = (counts.total, counts.picks, counts.deleted);
    // The Navigator stays at the top of the column and the panels below it scroll under it, as in
    // Lightroom Classic (issue #76): the loupe's level and the way back to it are always in reach,
    // wherever the column was left scrolled. It is not a panel of the scroll: `columns` skips it.
    if !app.ui.hidden_panels.contains(&PanelId::Navigator) {
        pinned_navigator(app, ui);
    }
    // Lightroom Classic's two buttons under the column (issue #118): Import… / Export… in
    // Library, Copy… / Paste in Develop. Outside the scroll area, so they never scroll away.
    let full = ui.available_rect_before_wrap();
    let bar_h = crate::look::dense(ui).map_or(BOTTOM_BAR_H, |s| s.grid.footer_h);
    let bar = Rect::from_min_max(pos2(full.left(), full.bottom() - bar_h), full.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| bottom_bar(app, ui, bar));
    let body = Rect::from_min_max(full.min, pos2(full.right(), bar.top()));
    ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| scrolled_columns(app, ui, side, total, picks, deleted));
}

/// Height of the Import… / Export… (Copy… / Paste) bar at the foot of the left column.
const BOTTOM_BAR_H: f32 = 46.0;

/// The buttons of the bar at the foot of the left column, by module: (widget id, label, command).
pub(crate) fn bottom_bar_buttons(module: crate::module::ModuleId) -> [(&'static str, &'static str, &'static str); 2] {
    match module {
        crate::module::ModuleId::Develop => [("leftBar-copy", "Copy…", "dialog.copySettings"), ("leftBar-paste", "Paste", "develop.paste")],
        _ => [("leftBar-import", "Import…", "dialog.import"), ("leftBar-export", "Export…", "file.export")],
    }
}

/// Lightroom Classic's bar under the left column: two buttons sharing its width.
fn bottom_bar(app: &mut LccApp, ui: &mut egui::Ui, r: Rect) {
    if let Some(s) = crate::look::dense(ui) {
        return dense_bottom_bar(app, ui, s, r);
    }
    let t = crate::theme::Tokens::get(ui.ctx());
    ui.painter().rect_filled(r, 0.0, t.chrome);
    ui.painter().hline(r.x_range(), r.top() + 0.5, egui::Stroke::new(1.0, t.divider));
    let inner = r.shrink2(vec2(10.0, 11.0));
    let gap = 8.0;
    let w = ((inner.width() - gap) / 2.0).max(0.0);
    for (i, (id, label, cmd)) in bottom_bar_buttons(app.ui.module).into_iter().enumerate() {
        let x = inner.left() + i as f32 * (w + gap);
        let br = Rect::from_min_size(pos2(x, inner.top()), vec2(w, inner.height()));
        let enabled = match cmd {
            "develop.paste" => app.session.active().is_some() && app.session.clipboard.is_some(),
            c => crate::menus::ui_enabled(app, c),
        };
        let label = crate::i18n::tr(label);
        let resp = ui.interact(br, egui::Id::new(("left-bottom-bar", id)), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
        crate::widgets::register(ui.ctx(), format!("button:{id}"), br);
        let fill = if !enabled {
            t.button
        } else if resp.is_pointer_button_down_on() {
            t.pressed
        } else if resp.hovered() {
            t.hover
        } else {
            t.button
        };
        let p = ui.painter();
        p.rect(br, egui::CornerRadius::same(3), fill, egui::Stroke::new(1.0, t.button_border), egui::StrokeKind::Inside);
        let color = if enabled { t.text } else { t.text_dim };
        p.with_clip_rect(br).text(br.center(), egui::Align2::CENTER_CENTER, label, t.font(12.5), color);
        if resp.clicked() {
            let _ = app.run(cmd, json!({}));
        }
    }
}

/// [`bottom_bar`] in the new look: the kit's raised foot bar with its two keys sharing the width.
fn dense_bottom_bar(app: &mut LccApp, ui: &mut egui::Ui, s: &'static crate::look::Style, r: Rect) {
    use crate::look::{Draw, Is, Mark, parts};
    let g = &s.grid;
    Draw::of(ui).bar(r);
    let gap = g.step * 2.0;
    let w = ((r.width() - 2.0 * g.margin + 2.0 * g.step - gap) / 2.0).max(0.0);
    let y = r.top() + g.line + (r.height() - g.line - g.footer_key) / 2.0;
    for (i, (id, label, cmd)) in bottom_bar_buttons(app.ui.module).into_iter().enumerate() {
        let x = r.left() + g.margin - g.step + i as f32 * (w + gap);
        let br = Rect::from_min_size(pos2(x, y), vec2(w, g.footer_key));
        let enabled = match cmd {
            "develop.paste" => app.session.active().is_some() && app.session.clipboard.is_some(),
            c => crate::menus::ui_enabled(app, c),
        };
        let label = crate::i18n::tr(label);
        crate::widgets::register(ui.ctx(), format!("button:{id}"), br);
        if parts::key(ui, br, ("left-bottom-bar", id), Mark::Text(label), Is::when(enabled)).clicked() {
            let _ = app.run(cmd, json!({}));
        }
    }
}

/// A group of rows on the kit's sunken tray in the new look; Classic draws the rows as they are.
fn tray(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    if crate::look::dense(ui).is_some() {
        crate::look::rows::card(ui, None, add);
    } else {
        add(ui);
    }
}

/// The step between two trays (the gap between Catalog's rows and By Date in Classic).
fn tray_gap(ui: &mut egui::Ui) {
    let gap = crate::look::dense(ui).map_or(6.0, |s| s.grid.step);
    ui.add_space(gap);
}

/// The column's panels under the pinned Navigator, in their scroll area.
fn scrolled_columns(app: &mut LccApp, ui: &mut egui::Ui, side: &[PanelId], total: usize, picks: usize, deleted: usize) {
    egui::ScrollArea::both().id_salt("left-scroll").auto_shrink([false, false]).show_viewport(ui, |ui, viewport| {
        super::drag_auto_scroll(app, ui);
        // rows are as wide as the widest one needs (last frame), at least the panel
        // (the new look keeps everything inside the margins: long names are cut instead)
        let wide = if crate::look::dense(ui).is_some() { viewport.width() } else { viewport.width().max(super::content_width(ui.ctx())) };
        ui.set_min_width(wide);
        ui.set_max_width(wide);
        ui.data_mut(|d| {
            d.insert_temp(egui::Id::new("left-content-width-next"), 0.0f32);
            d.insert_temp(egui::Id::new("left-deepest-indent-next"), 0.0f32);
            // where the visible part of the content ends (screen x), for what stays at the edge
            d.insert_temp(egui::Id::new("left-visible-right"), ui.cursor().left() + viewport.max.x);
            // where it starts (screen y): what a section pinned at the top is measured against
            d.insert_temp(egui::Id::new("left-view-top"), ui.cursor().top() + viewport.min.y);
        });
        columns(app, ui, viewport, side, total, picks, deleted);
        ui.data_mut(|d| d.remove::<String>(egui::Id::new(super::SCROLL_TO_ROW)));
        crate::widgets::follow_focus(ui);
        // what the rows asked for becomes next frame's width
        let next = ui.data(|d| d.get_temp::<f32>(egui::Id::new("left-content-width-next"))).unwrap_or(0.0);
        if (next - super::content_width(ui.ctx())).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(egui::Id::new("left-content-width"), next));
            ui.ctx().request_repaint();
        }
        // …and the deepest row drawn (or passed over out of sight) sets next frame's indent step,
        // so a deep library path narrows the nesting before it cuts the names
        let deepest = ui.data(|d| d.get_temp::<f32>(egui::Id::new("left-deepest-indent-next"))).unwrap_or(0.0);
        let step = narrowed_step(viewport.width(), deepest, next, super::indent_step(ui.ctx()), super::dense_scale(ui.ctx()));
        if step != super::indent_step(ui.ctx()) {
            ui.data_mut(|d| d.insert_temp(egui::Id::new("left-indent-step"), step));
            ui.ctx().request_repaint();
        }
    });
}

/// The indent step for next frame: [`super::step_for`]'s, narrowed by a band at a time while the
/// widest row (`content`, drawn at step `current`) would still not fit the panel `panel_w` wide —
/// the Classic column's rows carry longer names than `step_for` leaves room for. A wider step is
/// taken only when the content would fit at it (as if every level of the deepest row widened), so
/// the step settles instead of flipping between two bands.
fn narrowed_step(panel_w: f32, deepest: f32, content: f32, current: f32, scale: f32) -> f32 {
    let levels = deepest / super::INDENT_STEP;
    let scale = scale.max(0.0);
    let mut step = super::step_for(panel_w, deepest);
    if levels < 1.0 || !(panel_w.is_finite() && content.is_finite()) {
        return step;
    }
    while step > super::MIN_INDENT_STEP && content + levels * (step - current) * scale > panel_w + 0.5 {
        step -= 2.0;
    }
    step.max(super::MIN_INDENT_STEP)
}

/// The Navigator, pinned at the top of the column above the scroll area; the panels below scroll
/// under it, so the loupe's level (and the way back to the photo) never leaves the panel. Drawn at
/// the panel's width — it does not travel sideways with the rows below — and its own header folds
/// it, so a folded Navigator is just its header row.
fn pinned_navigator(app: &mut LccApp, ui: &mut egui::Ui) {
    let (w, avail) = (ui.available_width(), ui.available_height());
    ui.data_mut(|d| d.insert_temp(egui::Id::new("left-visible-right"), ui.cursor().left() + w));
    // the navigator's own height is what comes back, so the scroll area starts under it
    ui.allocate_ui_with_layout(vec2(w, avail), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        crate::panels::navigator::show(app, ui);
    });
}

/// The panels of one side, in the user's order: Library's Classic column (Catalog, Folders,
/// Collections, Publish Services) or Develop's (Presets, Versions, History, Collections, and My
/// Photos when it is shown). The Navigator is not among them: [`pinned_navigator`] draws it above
/// the scroll area, where it stays.
fn columns(app: &mut LccApp, ui: &mut egui::Ui, viewport: Rect, side: &[PanelId], total: usize, picks: usize, deleted: usize) {
    for p in crate::panels::classic::ordered(app, side) {
        match p {
            PanelId::Navigator => {}
            PanelId::Catalog => {
                if crate::panels::classic::header(app, ui, p, side).1 {
                    tray(ui, |ui| catalog_section(app, ui, total, picks, deleted, true));
                    tray_gap(ui);
                    tray(ui, |ui| dates_section(app, ui));
                }
            }
            PanelId::Folders => {
                let (r, open) = crate::panels::classic::header(app, ui, p, side);
                crate::panels::folders::header_buttons(app, ui, r, viewport);
                if open {
                    tray(ui, |ui| folders_body(app, ui));
                }
            }
            // the fork's own: folders on disk shown in place, not in the catalog (Lightroom Classic has no such panel,
            // so it comes last, under its own header)
            PanelId::Local => {
                if crate::panels::classic::header(app, ui, p, side).1 {
                    super::local_body(app, ui);
                }
            }
            PanelId::Collections => {
                let (r, open) = crate::panels::classic::header(app, ui, p, side);
                // left of the header's disclosure triangle
                let reserve = if crate::look::dense(ui).is_some() { 0.0 } else { 26.0 };
                let mut vp = viewport;
                vp.max.x -= reserve;
                collections_plus(app, ui, Rect::from_min_max(r.min, pos2(r.right() - reserve, r.bottom())), vp);
                super::top_level_drop_target(app, ui, r);
                if open {
                    tray(ui, |ui| {
                        albums_body(app, ui);
                        crate::panels::collections::footer(app, ui);
                    });
                }
            }
            // Develop's own panels: the presets, the photo's versions and its history.
            // The presets are given a share of the column, as Lightroom's Presets panel has: left
            // to itself it takes all of it, and the panels below would be pushed out of sight. Its
            // own Classic header folds it (issue #75): folded it takes only that header, and the
            // panels below get the room back. This is the one place the presets are drawn.
            PanelId::Presets => {
                let avail = ui.available_height();
                let open = crate::panels::classic::is_open_with_key(app, crate::panels::presets::IN_COLUMN_KEY);
                // (its usual share; the grip under it makes it taller or shorter, remembered)
                let usual = if avail.is_finite() { (avail * 0.5).clamp(200.0, 420.0) } else { 320.0 };
                let (min, max) = (120.0, 4000.0);
                let h = if open { crate::panels::pane_size::height(app, "presets", usual, min, max) } else { crate::panels::presets::HEADER_H };
                ui.add_space(6.0);
                ui.allocate_ui(vec2(ui.available_width(), h), |ui| crate::panels::presets::show(app, ui, side, true));
                if open {
                    crate::panels::pane_size::grip(app, ui, "presets", h, min, max);
                } else {
                    ui.add_space(6.0);
                }
            }
            PanelId::Versions => {
                if crate::panels::classic::header(app, ui, p, side).1 {
                    versions_or_history(app, ui, crate::panels::right::versions_body);
                    tray_gap(ui);
                }
            }
            PanelId::History => {
                if crate::panels::classic::header(app, ui, p, side).1 {
                    tray(ui, |ui| versions_or_history(app, ui, crate::panels::right::history_body));
                    tray_gap(ui);
                }
            }
            // upstream's My Photos sidebar (hidden until it is asked for): the whole column as
            // upstream draws it — its title row (the open library's name, the sections' menu) and
            // its own pinned headers — as one panel of this column. Self-headered, like the
            // Navigator: it is folded and moved by its own list rather than by a Classic header,
            // and another panel's menu (or `panel.show`) hides it.
            PanelId::Sources => {
                super::my_photos_title(app, ui);
                super::my_photos(app, ui, ui.clip_rect().top());
            }
            #[cfg(not(target_arch = "wasm32"))]
            PanelId::Publish => crate::panels::publish::show(app, ui, side),
            _ => {}
        }
    }
    ui.add_space(10.0);
}

/// The Versions or History rows of the photo being edited; with no photo, what to do about it.
fn versions_or_history(app: &mut LccApp, ui: &mut egui::Ui, rows: fn(&mut LccApp, &mut egui::Ui, lcc_catalog::PhotoId)) {
    match app.session.active() {
        Some(id) => rows(app, ui, id),
        None => {
            let t = crate::theme::Tokens::get(ui.ctx());
            ui.add_space(4.0);
            ui.label(egui::RichText::new(crate::i18n::tr("No photo selected")).color(t.text_dim));
            ui.add_space(4.0);
        }
    }
}

/// All Photographs (Lightroom Classic's name), Quick Collection, Previous Import, Recently Added,
/// Picks, Missing (and, in the Classic Catalog panel, Recently Deleted).
pub(super) fn catalog_section(app: &mut LccApp, ui: &mut egui::Ui, total: usize, picks: usize, deleted: usize, with_deleted: bool) {
    let src = app.session.source;
    let quick = app.session.catalog.quick_collection().map(|q| app.session.catalog.album_count(q)).unwrap_or(0);
    for (id, icon, label, count, s) in [
        ("all", Icon::Photos, "All Photographs", Some(total), LibrarySource::All),
        ("quickCollection", Icon::Album, "Quick Collection", Some(quick), LibrarySource::QuickCollection),
        ("previousImport", Icon::Clock, "Previous Import", None, LibrarySource::PreviousImport),
        ("recentlyAdded", Icon::Clock, "Recently Added", None, LibrarySource::RecentlyAdded),
        ("picks", Icon::FlagPick, "Picks", Some(picks), LibrarySource::Picks),
    ] {
        if super::row(app, ui, id, icon, label, count, src == s, 0.0).clicked() {
            let _ = app.run("library.source", json!({"kind": id}));
        }
    }
    // photos whose files can't be found (checked every few seconds, not every frame)
    // the last export's photos (once something was exported, like Lightroom's set)
    if (!app.session.previous_export.is_empty() || src == LibrarySource::PreviousExport)
        && super::row(app, ui, "previousExport", Icon::Clock, "Previous Export", None, src == LibrarySource::PreviousExport, 0.0).clicked()
    {
        let _ = app.run("library.source", json!({"kind": "previousExport"}));
    }
    let missing = super::missing_count(app, ui);
    if (missing > 0 || src == LibrarySource::Missing)
        && super::row(app, ui, "missing", Icon::Folder, "Missing Photos", Some(missing), src == LibrarySource::Missing, 0.0).clicked()
    {
        let _ = app.run("library.source", json!({"kind": "missing"}));
    }
    if with_deleted {
        recently_deleted_row(app, ui, deleted);
    }
}

fn recently_deleted_row(app: &mut LccApp, ui: &mut egui::Ui, deleted: usize) {
    let src = app.session.source;
    let r = super::row(app, ui, "recentlyDeleted", Icon::Trash, "Recently Deleted", Some(deleted), src == LibrarySource::RecentlyDeleted, 0.0);
    if r.clicked() {
        let _ = app.run("library.source", json!({"kind": "recentlyDeleted"}));
    }
    r.context_menu(|ui| {
        let b = ui.add_enabled(deleted > 0, egui::Button::new(crate::i18n::tr("Empty Recently Deleted")));
        crate::widgets::register(ui.ctx(), "menu:emptyRecentlyDeleted", b.rect);
        if b.clicked() {
            let _ = crate::menubar::run_item(app, "library.emptyRecentlyDeleted", json!({}));
        }
    });
}

/// By Date: year → month → day rows.
fn dates_section(app: &mut LccApp, ui: &mut egui::Ui) {
    // By date
    let (_, dates_open) = super::sidebar_section_header(app, ui, "byDate", "By Date");
    let groups = if dates_open { app.caches.date_groups(&app.session.catalog) } else { Default::default() };
    for g in groups.iter() {
        // year → month → day; a click filters by that prefix, the triangle opens a level
        if super::date_row(app, ui, &g.year, &crate::i18n::date_group_label(&g.year, true), g.count, 0.0) {
            for (m, n) in &g.months {
                let label = crate::i18n::date_group_label(m, true);
                if super::date_row(app, ui, m, &label, *n, 16.0) {
                    for (d, n) in g.days.iter().filter(|(d, _)| d.starts_with(m.as_str())) {
                        let label = crate::i18n::date_group_label(d, true);
                        super::date_row(app, ui, d, &label, *n, 32.0);
                    }
                }
            }
        }
    }
}

/// The + menu at the right end of an albums / collections header.
fn collections_plus(app: &mut LccApp, ui: &mut egui::Ui, ar: Rect, viewport: Rect) {
    // the + stays at the visible edge when the sidebar is scrolled sideways
    let plus_right = (ar.left() + viewport.max.x).min(ar.right());
    let classic = Rect::from_min_max(pos2(plus_right - 50.0, ar.top()), pos2(plus_right, ar.bottom()));
    let (area, side) = crate::panels::classic::key_area(ui, ar, plus_right, 1, classic);
    let mut hdr = crate::panels::classic::key_layout(ui, area);
    let plus = icon_button(&mut hdr, "albumNew", Icon::Plus, side.map_or(vec2(26.0, 26.0), |s| vec2(s, s)), false, true, "Create Collection");
    egui::Popup::menu(&plus).show(|ui| {
        if ui.button(crate::i18n::tr("Create Collection…")).clicked() {
            app.ui.dialog = Some(crate::state::Dialog::NewAlbum { name: String::new(), folder: false, parent: None, include_selected: true });
        }
        if ui.button(crate::i18n::tr("Create Smart Collection…")).clicked() {
            app.ui.dialog = Some(crate::state::Dialog::SmartRules {
                id: None,
                name: String::new(),
                rules: lcc_catalog::RuleSet { rules: vec![crate::panels::rules_editor::new_rule()], ..Default::default() },
                parent: None,
            });
        }
        if ui.button(crate::i18n::tr("Create Smart Collection from Filter…")).clicked() {
            app.ui.dialog = Some(crate::state::Dialog::NewSmartAlbum { name: String::new(), parent: None });
        }
        if ui.button(crate::i18n::tr("Create Collection Set…")).clicked() {
            app.ui.dialog = Some(crate::state::Dialog::NewAlbum { name: String::new(), folder: true, parent: None, include_selected: false });
        }
        crate::panels::collections::import_item(app, ui, None);
        // only once the albums were put in an order by hand
        if app.session.catalog.album_children_are_ordered(None) {
            ui.separator();
            if ui.button(crate::i18n::tr("Sort Collections A–Z")).on_hover_text(crate::i18n::tr("Go back to listing them by name")).clicked() {
                let _ = app.run("album.sort", json!({}));
            }
        }
    });
}

/// The album tree (opening the folders down to an album just made).
fn albums_body(app: &mut LccApp, ui: &mut egui::Ui) {
    // the album just made: the folders down to it open, once (also when the section is shut)
    let reveal = app.ui.reveal_album.take();
    {
        let kids: super::AlbumKids =
            app.session.catalog.album_children_by_parent().into_iter().map(|(k, v)| (k, v.into_iter().cloned().collect())).collect();
        let cat = &app.session.catalog;
        let mut open_to = Vec::new();
        let mut cur = reveal.map(AlbumId).and_then(|id| cat.album(id)).and_then(|a| a.parent);
        while let Some(p) = cur.filter(|p| !open_to.contains(p) && open_to.len() < 64) {
            open_to.push(p);
            cur = cat.album(p).and_then(|a| a.parent);
        }
        super::albums_tree(app, ui, &kids, None, 0.0, &open_to);
    }
}

/// The Classic Folders panel, as Lightroom Classic lays it out: a bar per disk the library's photos are on, with
/// that disk's folders below it (a click on the bar folds them; it doesn't choose the disk, as in Lightroom). Folders
/// not on a disk of their own are listed as they are. Only the folders the library's photos were
/// imported from are listed, with their subfolders — no empty folders off the disk.
fn folders_body(app: &mut LccApp, ui: &mut egui::Ui) {
    let tree = app.caches.folder_tree(&app.session.catalog);
    if tree.is_empty() && crate::look::dense(ui).is_some() {
        // a short quiet line instead of an empty tray
        super::empty_hint(ui, crate::sidebar::SidebarSection::Folders);
        return;
    }
    super::reveal_chosen(app, ui, &tree);
    for n in tree.iter().take(64) {
        if !n.volume {
            super::folder_rows(app, ui, std::slice::from_ref(n), 0.0);
            continue;
        }
        let folder_k = lcc_catalog::query::folder_key(&n.path);
        let key = format!("libfolder:{folder_k}");
        let open_id = egui::Id::new(("libfolder-open", folder_k));
        let mut open = super::tree_open(app, ui, &key, open_id, true);
        let bar = crate::panels::folders::volume_bar(ui, n, open);
        super::row_menu(app, &bar, n);
        if bar.clicked() {
            open = !open;
            super::set_tree_open(app, ui, &key, open_id, open);
        }
        if !open {
            continue;
        }
        if n.own > 0 && n.selectable {
            // photos right at the disk's top: the disk is a folder of its own too, holding them and the rest
            super::folder_rows(app, ui, std::slice::from_ref(n), 0.0);
        } else {
            super::folder_rows(app, ui, &n.children, 0.0);
        }
    }
}

/// The left columns in the new look (Compact - Dense): row and header sizes from the kit, long names kept apart
/// from what stands at the right, Classic untouched. `LEFT_LOOK_DIR=<folder>` also writes the pictures.
#[cfg(test)]
mod tests_look {
    use std::time::Duration;

    use serde_json::{Value, json};

    use crate::headless::Headless;
    use crate::module::ModuleId;
    use crate::{LccApp, Services};

    const T: Duration = Duration::from_secs(20);
    const LONG: &str = "Harbour Wedding, second shooter, ceremony and first dance selects with a very long name";

    fn app(module: ModuleId, left_w: f32, compact: bool, win_h: f32) -> Headless {
        let mut app = LccApp::new(lcc_engine::Session::with_demo(), Services { png: None, ..Default::default() });
        app.ui.settings.compact_layout = compact;
        app.ui.module = module;
        app.ui.left_panel = true;
        app.ui.view = crate::state::ViewMode::PhotoGrid;
        app.ui.left_width = left_w;
        let mut h = Headless::new(app, [left_w + 700.0, win_h], 1.0);
        h.settle(Duration::from_secs(120));
        h
    }

    fn exec(h: &mut Headless, command: &str, params: Value) -> Value {
        let r = h.request("engine.execute", json!({"command": command, "params": params}), T);
        h.settle(Duration::from_secs(60));
        r
    }

    fn rect(h: &Headless, id: &str) -> Option<egui::Rect> {
        h.app.widgets.iter().find(|(w, _)| w == id).map(|(_, r)| *r)
    }

    fn save(dir: &std::path::Path, name: &str, image: &egui::ColorImage, width: usize) {
        let [w, h] = image.size;
        let w = width.min(w);
        let mut rgb: Vec<u8> = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                let c = image.pixels[y * image.size[0] + x];
                rgb.extend([c.r(), c.g(), c.b()]);
            }
        }
        if let Some(img) = image::RgbImage::from_raw(w as u32, h as u32, rgb) {
            let _ = std::fs::create_dir_all(dir);
            let _ = img.save(dir.join(name));
        }
    }

    #[test]
    fn library_rows_are_kit_sized_and_classic_keeps_its_own() {
        let mut dense = app(ModuleId::Library, 268.0, true, 1000.0);
        for _ in 0..3 {
            dense.step();
        }
        let all = rect(&dense, "source:all").expect("the All Photographs row");
        let header = rect(&dense, "classicPanel:catalog").expect("the Catalog header");
        let g = crate::look::style_ctx(&dense.view.ctx).grid;
        assert_eq!(all.height(), g.list_row, "kit row");
        assert_eq!(header.height(), g.header_h, "kit header");
        let mut classic = app(ModuleId::Library, 268.0, false, 1000.0);
        for _ in 0..3 {
            classic.step();
        }
        assert_eq!(rect(&classic, "source:all").map(|r| r.height()), Some(super::super::ROW_HEIGHT), "Classic row is as before");
        assert_eq!(rect(&classic, "classicPanel:catalog").map(|r| r.height()), Some(28.0), "Classic header is as before");
    }

    #[test]
    fn a_long_collection_name_stops_before_its_count() {
        let mut h = app(ModuleId::Library, 268.0, true, 1000.0);
        let made = exec(&mut h, "album.create", json!({"name": LONG, "addSelected": true}));
        assert_eq!(made["ok"], true, "{made}");
        for _ in 0..4 {
            h.step();
        }
        let (label, count) = h
            .app
            .widgets
            .iter()
            .filter(|(w, _)| w.starts_with("label:album:"))
            .zip(h.app.widgets.iter().filter(|(w, _)| w.starts_with("count:album:")))
            .map(|((_, l), (_, c))| (*l, *c))
            .next()
            .expect("the collection's label and count");
        assert!(label.right() < count.left(), "name {label:?} ends before its count {count:?}");
    }

    fn wid(h: &Headless, starts: &str) -> Vec<String> {
        h.app.widgets.iter().filter(|(w, _)| w.starts_with(starts)).map(|(w, _)| w.clone()).collect()
    }

    fn click(h: &mut Headless, id: &str, right: bool) {
        let _ = h.request("ui.clickWidget", json!({"id": id, "button": if right { "right" } else { "left" }}), T);
    }

    fn hover(h: &mut Headless, id: &str) {
        let _ = h.request("ui.hoverWidget", json!({"id": id}), T);
    }

    fn folder(name: &str, path: &str, count: usize, volume: bool, kids: Vec<lcc_catalog::FolderNode>) -> lcc_catalog::FolderNode {
        lcc_catalog::FolderNode { name: name.into(), path: path.into(), count, own: 0, volume, selectable: true, label: None, children: kids }
    }

    /// A made-up library: a disk with five levels of folders and a disk that is not there.
    fn feed_tree(h: &mut Headless) -> String {
        let root = std::env::temp_dir().to_string_lossy().replace('\\', "/");
        let p = |rest: &str| format!("{root}/{rest}");
        let harbour = p("2026/Weddings/06-20 Harbour Wedding");
        let tree = vec![
            folder(
                "Photos (E:)",
                &root,
                21604,
                true,
                vec![folder(
                    "2026",
                    &p("2026"),
                    6412,
                    false,
                    vec![
                        folder(
                            "Weddings",
                            &p("2026/Weddings"),
                            4210,
                            false,
                            vec![
                                folder(
                                    "06-20 Harbour Wedding",
                                    &harbour,
                                    1640,
                                    false,
                                    vec![
                                        folder("Ceremony", &format!("{harbour}/Ceremony"), 512, false, vec![]),
                                        folder("Reception, long name for the second shooter", &format!("{harbour}/Reception"), 1064, false, vec![]),
                                    ],
                                ),
                                folder(
                                    "07-11 Garden Wedding",
                                    &p("2026/Weddings/07-11 Garden Wedding"),
                                    1182,
                                    false,
                                    vec![folder("Details", &p("2026/Weddings/07-11 Garden Wedding/Details"), 12, false, vec![])],
                                ),
                            ],
                        ),
                        folder("Portraits", &p("2026/Portraits"), 1386, false, vec![]),
                    ],
                )],
            ),
            folder("Archive (K:)", "Q:/not-there", 9377, true, vec![folder("2025", "Q:/not-there/2025", 9377, false, vec![])]),
        ];
        let rev = h.app.session.catalog.revision;
        h.app.caches.folder_tree = Some((rev, std::sync::Arc::new(tree)));
        h.app.session.source = lcc_engine::LibrarySource::LibraryFolder;
        h.app.session.library_folder = Some(harbour.clone());
        for path in [&root, &p("2026"), &p("2026/Weddings"), &harbour, &p("2026/Weddings/07-11 Garden Wedding"), &"Q:/not-there".to_string()] {
            let k = lcc_catalog::query::folder_key(path);
            h.app.ui.tree_open.insert(format!("libfolder:{k}"), true);
        }
        harbour
    }

    fn crop_of(h: &Headless, left: f32, top: f32, w: f32) -> (egui::ColorImage, usize) {
        let _ = (left, top);
        (h.paint(), w as usize)
    }

    /// Writes the pictures to look at: the three columns at 268 px and at the narrowest and widest, and the parts that
    /// need a made-up tree or a few steps (Folders, presets with a favorite, a chosen and a hovered row, History, a
    /// right-click menu, the Import column), in Charcoal and Silver.
    #[test]
    fn pictures() {
        let Some(dir) = std::env::var_os("LEFT_LOOK_DIR").map(std::path::PathBuf::from) else { return };
        for (module, name) in [(ModuleId::Library, "library"), (ModuleId::Develop, "develop")] {
            for w in [268.0_f32, 200.0, 480.0] {
                let mut h = app(module, w, true, 1000.0);
                let _ = exec(&mut h, "album.create", json!({"name": LONG, "addSelected": true}));
                let _ = exec(&mut h, "album.create", json!({"name": "Northlight Studio", "addSelected": true}));
                if module == ModuleId::Develop {
                    let _ = crate::tests_classic::run(&mut h, "module.switch", json!({"module": "develop"}));
                }
                for _ in 0..8 {
                    h.step();
                }
                let image = h.paint();
                save(&dir, &format!("{name}-{}.png", w as u32), &image, w as usize);
            }
        }
        // Folders: a drive, five levels, a chosen row, a disk that is not there, a long name
        for (theme, tag) in [("charcoal", ""), ("silver", "-silver")] {
            let mut h = app(ModuleId::Library, 268.0, true, 1000.0);
            let _ = crate::tests_classic::run(&mut h, "view.theme", json!({"theme": theme}));
            let _ = feed_tree(&mut h);
            for _ in 0..10 {
                h.step();
            }
            if let Some(w) = wid(&h, "source:libfolder:").into_iter().find(|w| w.contains("Garden")) {
                hover(&mut h, &w);
            }
            for _ in 0..3 {
                h.step();
            }
            save(&dir, &format!("folders-268{tag}.png"), &h.paint(), 268);
        }
        // Presets: a favorite, a chosen and a hovered row with its star and hide keys, Amount; and a right-click menu
        for (menu, tag) in [(false, "presets-268"), (true, "presets-menu-268")] {
            let mut h = app(ModuleId::Develop, 268.0, true, 1500.0);
            let _ = crate::tests_classic::run(&mut h, "module.switch", json!({"module": "develop"}));
            let id = h.app.session.presets.iter().find(|p| p.builtin).map(|p| p.id.clone());
            if let Some(id) = id {
                let _ = exec(&mut h, "preset.favorite", json!({"id": id}));
            }
            for _ in 0..4 {
                h.step();
            }
            for w in wid(&h, "presetGroup:").into_iter().filter(|w| w.contains("Landscape") || w.contains("Portrait")) {
                h.app.ui.group_open.insert(w.replacen("presetGroup:", "preset:", 1), true);
            }
            for _ in 0..4 {
                h.step();
            }
            let rows: Vec<String> = wid(&h, "preset:").into_iter().filter(|w| !w.starts_with("presetGroup")).collect();
            if let Some(w) = rows.get(2) {
                click(&mut h, w, false);
            }
            for _ in 0..4 {
                h.step();
            }
            if menu {
                if let Some(w) = rows.get(4) {
                    click(&mut h, w, true);
                }
            } else if let Some(w) = rows.get(4) {
                hover(&mut h, w);
            }
            for _ in 0..3 {
                h.step();
            }
            save(&dir, &format!("{tag}.png"), &h.paint(), 268 + if menu { 200 } else { 0 });
        }
        // History with undone steps, and Versions with a version made
        {
            let mut h = app(ModuleId::Develop, 268.0, true, 1500.0);
            let _ = crate::tests_classic::run(&mut h, "module.switch", json!({"module": "develop"}));
            for v in [0.3, 0.6, 0.9] {
                let _ = crate::tests_classic::run(&mut h, "develop.set", json!({"control": "light.exposure", "value": v}));
            }
            let _ = crate::tests_classic::run(&mut h, "version.create", json!({"name": "Client choice"}));
            let _ = crate::tests_classic::run(&mut h, "edit.undo", json!({}));
            let _ = crate::tests_classic::run(&mut h, "edit.undo", json!({}));
            if let Some(a) = h.app.session.active() {
                let _ = a;
            }
            crate::panels::classic::set_open_with_key(&mut h.app, crate::module::PanelId::Presets, crate::panels::presets::IN_COLUMN_KEY, false);
            for _ in 0..8 {
                h.step();
            }
            save(&dir, "history-268.png", &h.paint(), 268);
        }
        // the Import column
        {
            let mut h = app(ModuleId::Library, 268.0, true, 1000.0);
            let _ = exec(&mut h, "dialog.import", json!({}));
            for _ in 0..8 {
                h.step();
            }
            let left = rect(&h, "label:importFrom").map_or(0.0, |r| r.left());
            let image = h.paint();
            // from the column's left edge: shift the picture
            let [iw, ih] = image.size;
            let x0 = left as usize;
            let w = 268.min(iw.saturating_sub(x0));
            let mut cut = egui::ColorImage::new([w, ih], vec![egui::Color32::BLACK; w * ih]);
            for y in 0..ih {
                for x in 0..w {
                    cut.pixels[y * w + x] = image.pixels[y * iw + x0 + x];
                }
            }
            save(&dir, "import-268.png", &cut, w);
        }
        let _ = crop_of;
    }
}
