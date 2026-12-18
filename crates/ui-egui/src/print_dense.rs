//! The Print module's side panels and bars in the new look (Compact - Dense). The commands, ids and rules are those of
//! `print_ui.rs`; Classic and Modern keep drawing that one.

use super::*;
use crate::look::{Mark, Style};
use crate::module_form::{self as mf, BarKey, Key, Slide, Strip};
use crate::panels::lib_form;
use crate::text_field::TextField;

/// The bar under the page: page arrows and count at the left, the paper's size at the right.
pub(super) fn toolbar(ui: &mut egui::Ui, app: &mut LccApp, s: &'static Style) {
    let n = document(app).map(|d| d.0.pages.len()).unwrap_or(0);
    let photos = job_photos(app, false).len();
    egui::Panel::bottom("print_toolbar").exact_size(s.grid.footer_h).frame(egui::Frame::NONE.fill(s.panel)).show(ui, |ui| {
        let ctx = ui.ctx().clone();
        let bar = ui.max_rect();
        let mut strip = Strip::new(ui, bar);
        let arrows = [
            BarKey { id: "print:prevPage".into(), mark: mf::arrow(true), tip: "Previous Page", on: false },
            BarKey { id: "print:nextPage".into(), mark: mf::arrow(false), tip: "Next Page", on: false },
        ];
        match strip.keys(ui, true, &arrows, true) {
            Some(0) => cmd(app, &ctx, "printui.page", json!({"delta": -1})),
            Some(_) => cmd(app, &ctx, "printui.page", json!({"delta": 1})),
            None => {}
        }
        let page = crate::i18n::tr_format!("Page {page} of {pages}", page = (app.print.page + 1).min(n.max(1)), pages = n.max(1));
        strip.text(ui, true, &page, false);
        strip.text(ui, true, &crate::i18n::tr_format!("{photos} photo(s) selected for print", photos = photos), true);
        let size = app.print.settings.page.size;
        strip.text(ui, false, &format!("{:.2} × {:.2} in", size.w / 72.0, size.h / 72.0), true);
    });
}

/// The bar above the page: the paper and its orientation.
pub(super) fn page_setup_bar(ui: &mut egui::Ui, app: &mut LccApp, r: Rect) {
    let ctx = ui.ctx().clone();
    let mut strip = Strip::new(ui, r);
    let s = app.print.settings.page.size;
    let landscape = s.w > s.h;
    let cur = PAPERS
        .iter()
        .find(|p| (p.size.w - s.w.min(s.h)).abs() < 0.5 && (p.size.h - s.w.max(s.h)).abs() < 0.5)
        .map(|p| crate::i18n::tr(p.label).to_string())
        .unwrap_or_else(|| format!("{:.2} × {:.2} in", s.w / 72.0, s.h / 72.0));
    strip.text(ui, true, crate::i18n::tr("Page Setup:"), true);
    let resp = strip.dropdown(ui, true, "print-paper", &cur, |ui| {
        for p in PAPERS {
            if ui.selectable_label(false, crate::i18n::tr(p.label)).clicked() {
                cmd(app, &ctx, "printui.pageSetup", json!({"paper": p.key, "landscape": landscape}));
                ui.close();
            }
        }
        if !app.print.media.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new(crate::i18n::tr("Printer paper")).small().weak());
            for m in app.print.media.clone() {
                let label = format!("{}  ({:.2} × {:.2} in)", m.name, m.size.w / 72.0, m.size.h / 72.0);
                if ui.selectable_label(false, label).clicked() {
                    cmd(app, &ctx, "printui.pageSetup", json!({"media": m.name, "landscape": landscape}));
                    ui.close();
                }
            }
        }
    });
    register(&ctx, "print:paper", resp.rect);
    // File ▸ Page Setup…: the paper choice, open
    if std::mem::take(&mut app.print.open_paper) {
        egui::Popup::open_id(&ctx, resp.id.with("popup"));
        ctx.request_repaint();
    }
    let keys = [
        BarKey { id: "print:portrait".into(), mark: Mark::Text(crate::i18n::tr("Portrait")), tip: "", on: !landscape },
        BarKey { id: "print:landscape".into(), mark: Mark::Text(crate::i18n::tr("Landscape")), tip: "", on: landscape },
    ];
    if let Some(i) = strip.keys(ui, true, &keys, true)
        && (i == 1) != landscape
    {
        cmd(app, &ctx, "printui.pageSetup", json!({"landscape": i == 1}));
    }
}

/// A length typed in the unit shown (`pos`: zero is allowed), on a row of its own; the new value once the edit is kept.
fn len_row(ui: &mut egui::Ui, id: &str, label: &str, pt: f32, unit: Unit, pos: bool) -> Option<f32> {
    let key = egui::Id::new(("print-len", id));
    let mut text = ui.data_mut(|d| d.get_temp::<String>(key)).unwrap_or_else(|| fmt_num(pt, unit));
    let h = crate::look::style_of(ui).grid.control_h;
    let r = lib_form::row(ui, label, h, |ui, rect| {
        lib_form::text_in(ui, rect, TextField::singleline(id, &mut text).select_on_focus(true).label(crate::i18n::tr(label)), id, 1)
    });
    let out = if !r.committed() {
        None
    } else if pos {
        let t = text.trim();
        if t.trim_end_matches(|c: char| c.is_ascii_alphabetic()).trim().parse::<f32>() == Ok(0.0) { Some(0.0) } else { parse_len(t, unit) }
    } else {
        parse_len(&text, unit).map(|v| v.clamp(MIN_CELL_PT, MAX_CELL_PT))
    };
    if r.editing && !r.committed() && !r.cancelled() {
        ui.data_mut(|d| d.insert_temp(key, text));
    } else {
        ui.data_mut(|d| d.remove::<String>(key));
    }
    out
}

/// A name typed into a field that lives on between frames (`id`), with its key; the name once the key was pressed.
fn named(ui: &mut egui::Ui, app: &mut LccApp, id: &str, widget: &str, label: &str, hint: &str, key: Key<'_>) -> Option<String> {
    let id = egui::Id::new(id);
    let mut name: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
    // on the column's own ground, like the rows above it (a card would be a darker plate)
    let r = mf::text(ui, widget, label, &mut name, hint);
    crate::access::label(&r, label);
    app.text_focus |= r.has_focus();
    ui.data_mut(|d| d.insert_temp(id, name.clone()));
    if mf::keys(ui, "", &[key]).is_some() && !name.trim().is_empty() {
        ui.data_mut(|d| d.insert_temp(id, String::new()));
        return Some(name);
    }
    None
}

/// The left column: templates, saved prints, guides and units.
pub(super) fn template_browser(ui: &mut egui::Ui, app: &mut LccApp) {
    let ctx = ui.ctx().clone();
    mf::column(ui, ui.max_rect(), "print-templates", |ui| {
        mf::section(ui, "print:Template Browser", "Template Browser", true, |ui| {
            let current = app.print.template.clone();
            let mut rows: Vec<crate::template_browser::Row> = builtin_templates()
                .into_iter()
                .map(|t| crate::template_browser::Row { shown: crate::i18n::tr(&t.0).to_string(), name: t.0, builtin: true, folder: None })
                .collect();
            rows.extend(app.print.user_templates.iter().map(|t| crate::template_browser::Row {
                name: t.name.clone(),
                shown: t.name.clone(),
                builtin: false,
                folder: t.folder.clone(),
            }));
            let ids = crate::template_browser::Ids { template: "print:template:", folder: "print:templateFolder:", salt: "print-template-folder" };
            let actions = crate::template_browser::show(ui, &ids, &rows, &app.print.template_folders, current.as_deref());
            crate::template_browser::dispatch(app, &ctx, actions, &TEMPLATE_CMDS);
            if let Some(name) =
                named(ui, app, "print-new-template", "field:print:templateName", "Template name", "", Key::new("Save Template", "print:saveTemplate"))
            {
                cmd(app, &ctx, "printui.saveTemplate", json!({"name": name}));
            }
        });
        mf::section(ui, "print:Saved Prints", "Saved Prints", true, |ui| {
            let open = app.print.creation;
            for c in lcc_engine::creations::creations_of(&app.session, Some(lcc_layout::CreationKind::Print)) {
                let r =
                    mf::list_row(ui, &format!("print:creation:{}", c.id.0), &format!("{} ({})", c.name, c.photos.len()), "", open == Some(c.id.0));
                if r.clicked() {
                    cmd(app, &ctx, "creation.open", json!({"id": c.id.0}));
                }
            }
            if let Some(name) =
                named(ui, app, "print-new-creation", "field:print:creationName", "Name", "", Key::new("Create Saved Print", "print:saveCreation"))
            {
                cmd(app, &ctx, "printui.saveCreation", json!({"name": name}));
            }
        });
        mf::section(ui, "print:Guides", "Guides", true, |ui| {
            let g = &mut app.print;
            mf::card(ui, None, |ui| {
                for (k, label, v) in [
                    ("show", "Show Guides", &mut g.show),
                    ("rulers", "Rulers", &mut g.rulers),
                    ("margins", "Margins and Gutters", &mut g.margins),
                    ("cells", "Image Cells", &mut g.cells),
                    ("bleed", "Page Bleed", &mut g.bleed),
                    ("dimensions", "Dimensions", &mut g.dimensions),
                ] {
                    let r = mf::check(ui, v, label);
                    register(&ctx, format!("print:guide:{k}"), r.rect);
                }
                let units = [Unit::Inches, Unit::Centimeters, Unit::Millimeters];
                let names: Vec<&str> = units.iter().map(|u| u.label()).collect();
                let regs: Vec<String> = units.iter().map(|u| format!("print:units:{}", u.label())).collect();
                let chosen = units.iter().position(|u| *u == g.units).unwrap_or(0);
                if let Some(i) = mf::choice(ui, "print-units", "Units", &names, &regs, chosen)
                    && let Some(u) = units.get(i)
                {
                    g.units = *u;
                }
            });
        });
    });
}

/// The right column: layout, image, page and print job settings.
pub(super) fn settings_panels(ui: &mut egui::Ui, app: &mut LccApp) {
    let ctx = ui.ctx().clone();
    let before = app.print.settings.clone();
    let unit = app.print.units;
    let mut selected = app.print.selected;
    let mut new_cell = app.print.new_cell;
    mf::column(ui, ui.max_rect(), "print-settings", |ui| {
        mf::section(ui, "print:Layout Style", "Layout Style", true, |ui| {
            let s = &mut app.print.settings;
            let style = match s.layout {
                LayoutStyle::SingleImage { .. } => 0,
                LayoutStyle::PicturePackage(_) => 1,
                LayoutStyle::CustomPackage { .. } => 2,
            };
            let names = ["Single Image / Contact Sheet", "Picture Package", "Custom Package"];
            let regs: Vec<String> = (0..3).map(|i| format!("print:style:{i}")).collect();
            mf::card(ui, None, |ui| {
                if let Some(i) = mf::radios(ui, "print-style", "", &names, &regs, style)
                    && i != style
                {
                    s.layout = match i {
                        0 => LayoutStyle::SingleImage { grid: lcc_layout::grid::Grid::new(1, 1) },
                        1 => LayoutStyle::PicturePackage(lcc_print::PackageSpec { cells: vec![lcc_layout::Size::inches(5.0, 7.0)], gap: 9.0 }),
                        _ => {
                            let c = s.page.content();
                            LayoutStyle::CustomPackage {
                                pages: vec![lcc_layout::PageLayout {
                                    cells: vec![lcc_layout::Cell::photo(lcc_layout::Rect::new(c.x, c.y, c.w / 2.0, c.h / 2.0))],
                                    guides: Vec::new(),
                                }],
                            }
                        }
                    };
                }
            });
        });
        mf::section(ui, "print:Image Settings", "Image Settings", true, |ui| {
            let im = &mut app.print.settings.image;
            mf::card(ui, None, |ui| {
                mf::check(ui, &mut im.zoom_to_fill, "Zoom to Fill");
                mf::check(ui, &mut im.rotate_to_fit, "Rotate to Fit");
                mf::check(ui, &mut im.repeat_one, "Repeat One Photo per Page");
                let mut stroke = im.stroke.is_some();
                if mf::check(ui, &mut stroke, "Stroke Border").changed() {
                    im.stroke = stroke.then_some(lcc_layout::Stroke { width: 1.0, color: lcc_layout::BLACK });
                }
                if let Some(st) = &mut im.stroke {
                    mf::slider(ui, "print:slider:strokeWidth", "Width", &mut st.width, 0.25..=20.0, Slide::default().suffix(" pt"));
                }
            });
        });
        let layout_title = if matches!(app.print.settings.layout, LayoutStyle::SingleImage { .. }) { "Layout" } else { "Cells" };
        mf::section(ui, &format!("print:{layout_title}"), layout_title, true, |ui| {
            let s = &mut app.print.settings;
            match &mut s.layout {
                LayoutStyle::SingleImage { grid } => {
                    mf::card(ui, None, |ui| {
                        mf::slider(ui, "print:slider:rows", "Rows", &mut grid.rows, 1..=15, Slide::default());
                        mf::slider(ui, "print:slider:cols", "Columns", &mut grid.cols, 1..=15, Slide::default());
                        mf::slider(ui, "print:slider:gutterY", "Vertical Gutter", &mut grid.gutter_y, 0.0..=72.0, Slide::default().suffix(" pt"));
                        mf::slider(ui, "print:slider:gutterX", "Horizontal Gutter", &mut grid.gutter_x, 0.0..=72.0, Slide::default().suffix(" pt"));
                        mf::check(ui, &mut grid.keep_square, "Keep Square");
                    });
                }
                LayoutStyle::PicturePackage(spec) => {
                    let sizes = [(2.0, 2.5), (2.5, 3.5), (3.0, 7.0), (4.0, 6.0), (5.0, 7.0), (8.0, 10.0)];
                    let names: Vec<String> = sizes.iter().map(|(w, h)| format!("{w}×{h}")).collect();
                    let keys: Vec<Key<'_>> = names.iter().zip(sizes).map(|(n, (w, h))| Key::new(n, format!("print:addCell:{w}x{h}"))).collect();
                    if let Some(i) = mf::keys(ui, "", &keys)
                        && let Some((w, h)) = sizes.get(i)
                        && spec.cells.len() < 64
                    {
                        spec.cells.push(lcc_layout::Size::inches(*w, *h));
                    }
                    let mut remove = None;
                    for (i, c) in spec.cells.iter_mut().enumerate() {
                        mf::card(ui, Some(&crate::i18n::tr_format!("Cell {n}", n = i + 1)), |ui| {
                            let u = unit.label();
                            if let Some(v) = len_row(ui, &format!("print:cellW:{i}"), &format!("Width ({u})"), c.w, unit, false) {
                                c.w = v;
                            }
                            if let Some(v) = len_row(ui, &format!("print:cellH:{i}"), &format!("Height ({u})"), c.h, unit, false) {
                                c.h = v;
                            }
                        });
                        if mf::keys(ui, "", &[Key::new("Remove Cell", format!("print:removeCell:{i}"))]).is_some() {
                            remove = Some(i);
                        }
                    }
                    if let Some(i) = remove.filter(|i| *i < spec.cells.len()) {
                        spec.cells.remove(i);
                    }
                    if new_cell_card(ui, &mut new_cell, unit) && spec.cells.len() < MAX_CELLS {
                        spec.cells.push(lcc_layout::Size::new(new_cell.0, new_cell.1));
                    }
                    if mf::keys(ui, "", &[Key::new("Clear Layout", "print:clearLayout")]).is_some() {
                        spec.cells.clear();
                    }
                    mf::card(ui, None, |ui| {
                        mf::slider(ui, "print:slider:gap", "Gap", &mut spec.gap, 0.0..=36.0, Slide::default().suffix(" pt"));
                    });
                }
                LayoutStyle::CustomPackage { pages } => {
                    mf::note(ui, "Drag cells on the page to move them.");
                    mf::note(ui, "Click a cell, then drag its corner to resize it.");
                    let sizes = [(2.5, 3.5), (4.0, 6.0), (5.0, 7.0), (8.0, 10.0)];
                    let names: Vec<String> = sizes.iter().map(|(w, h)| format!("{w}×{h}")).collect();
                    let keys: Vec<Key<'_>> = names.iter().zip(sizes).map(|(n, (w, h))| Key::new(n, format!("print:addCell:{w}x{h}"))).collect();
                    if let Some(i) = mf::keys(ui, "", &keys)
                        && let Some((w, h)) = sizes.get(i)
                        && let Some(pg) = pages.first_mut()
                    {
                        let c = s.page.content();
                        let sz = lcc_layout::Size::inches(*w, *h);
                        pg.cells.push(lcc_layout::Cell::photo(lcc_layout::Rect::new(c.x, c.y, sz.w.min(c.w), sz.h.min(c.h))));
                    }
                    if new_cell_card(ui, &mut new_cell, unit)
                        && let Some(pg) = pages.first_mut()
                        && pg.cells.len() < MAX_CELLS
                    {
                        let c = s.page.content();
                        pg.cells.push(lcc_layout::Cell::photo(lcc_layout::Rect::new(c.x, c.y, new_cell.0.min(c.w), new_cell.1.min(c.h))));
                        selected = Some(pg.cells.len() - 1);
                    }
                    let size = s.page.size;
                    if let Some(pg) = pages.first_mut()
                        && let Some(i) = selected.filter(|i| *i < pg.cells.len())
                    {
                        let mut remove = false;
                        if let Some(c) = pg.cells.get_mut(i) {
                            let r = &mut c.rect;
                            mf::card(ui, Some(&crate::i18n::tr_format!("Selected cell {n}", n = i + 1)), |ui| {
                                let u = unit.label();
                                if let Some(v) = len_row(ui, "print:selW", &format!("Width ({u})"), r.w, unit, false) {
                                    r.w = v.min(size.w);
                                }
                                if let Some(v) = len_row(ui, "print:selH", &format!("Height ({u})"), r.h, unit, false) {
                                    r.h = v.min(size.h);
                                }
                                // positions may be 0: parsed without the cell-size limits
                                if let Some(v) = len_row(ui, "print:selX", &format!("X ({u})"), r.x, unit, true) {
                                    r.x = v.clamp(0.0, (size.w - r.w).max(0.0));
                                }
                                if let Some(v) = len_row(ui, "print:selY", &format!("Y ({u})"), r.y, unit, true) {
                                    r.y = v.clamp(0.0, (size.h - r.h).max(0.0));
                                }
                            });
                            remove = mf::keys(ui, "", &[Key::new("Remove Cell", "print:removeSelected")]).is_some();
                        }
                        if remove {
                            pg.cells.remove(i);
                            selected = None;
                        }
                    }
                    if mf::keys(ui, "", &[Key::new("Clear Layout", "print:clearLayout")]).is_some()
                        && let Some(pg) = pages.first_mut()
                    {
                        pg.cells.clear();
                        selected = None;
                    }
                }
            }
        });
        mf::section(ui, "print:Margins", "Margins", true, |ui| {
            let m = &mut app.print.settings.page.margins;
            mf::card(ui, None, |ui| {
                for (label, v) in [("Left", &mut m.left), ("Right", &mut m.right), ("Top", &mut m.top), ("Bottom", &mut m.bottom)] {
                    mf::slider(ui, &format!("print:slider:margin{label}"), label, v, 0.0..=216.0, Slide::default().suffix(" pt"));
                }
            });
        });
        mf::section(ui, "print:Page", "Page", true, |ui| page_section(ui, app, &ctx));
        mf::section(ui, "print:Print Job", "Print Job", true, |ui| job_section(ui, app, &ctx));
    });
    app.print.selected = selected;
    app.print.new_cell = new_cell;
    // keep only valid edits (sliders can't produce invalid ones, but stay safe)
    if app.print.settings != before && app.print.settings.validate().is_err() {
        app.print.settings = before;
    }
}

/// A card that takes a custom cell size; true when Add Cell was pressed.
fn new_cell_card(ui: &mut egui::Ui, cell: &mut (f32, f32), unit: Unit) -> bool {
    mf::card(ui, Some(crate::i18n::tr("Custom Size")), |ui| {
        let u = unit.label();
        if let Some(v) = len_row(ui, "print:newCellW", &format!("Width ({u})"), cell.0, unit, false) {
            cell.0 = v;
        }
        if let Some(v) = len_row(ui, "print:newCellH", &format!("Height ({u})"), cell.1, unit, false) {
            cell.1 = v;
        }
    });
    mf::keys(ui, "", &[Key::new("Add Cell", "print:addCustomCell")]).is_some()
}

fn page_section(ui: &mut egui::Ui, app: &mut LccApp, ctx: &egui::Context) {
    let mut focus = false;
    {
        let o = &mut app.print.settings.options;
        mf::card(ui, None, |ui| {
            let mut bg = [o.background[0], o.background[1], o.background[2]];
            if mf::color(ui, "print:color:background", "Background", "Page Background Color", &mut bg).changed() {
                o.background = [bg[0], bg[1], bg[2], 255];
            }
            let mut plate = o.identity_plate.is_some();
            let r = mf::check(ui, &mut plate, "Identity Plate");
            register(ctx, "print:identityPlate", r.rect);
            if r.changed() {
                o.identity_plate = plate.then(|| lcc_print::job::IdentityPlate { text: lcc_brand::DISPLAY_NAME.to_string(), ..Default::default() });
            }
            if let Some(pl) = &mut o.identity_plate {
                let r = mf::text(ui, "field:print:plateText", "Text", &mut pl.text, "");
                focus |= r.has_focus();
                mf::slider(ui, "print:slider:plateOpacity", "Opacity", &mut pl.opacity, 0.0..=1.0, Slide::default());
                mf::slider(ui, "print:slider:plateSize", "Size", &mut pl.size, 6.0..=96.0, Slide::default().suffix(" pt"));
                mf::check(ui, &mut pl.every_image, "Render on every image");
            }
            let r = mf::check(ui, &mut o.page_numbers, "Page Numbers");
            register(ctx, "print:pageNumbers", r.rect);
            mf::check(ui, &mut o.page_info, "Page Info");
            let r = mf::check(ui, &mut o.crop_marks, "Crop Marks");
            register(ctx, "print:cropMarks", r.rect);
            let mut info = o.photo_info.is_some();
            let r = mf::check(ui, &mut info, "Photo Info");
            register(ctx, "print:photoInfo", r.rect);
            if r.changed() {
                o.photo_info = info.then(|| "{Filename}".to_string());
            }
            if let Some(tpl) = &mut o.photo_info {
                let shown = tpl.clone();
                mf::dropdown(ui, "print-photo-info", "Shows", &shown, |ui| {
                    for tok in ["{Filename}", "{Title}", "{Caption}", "{Date}", "{Exposure}", "{Camera}", "{Filename} · {Exposure}"] {
                        if ui.selectable_label(*tpl == tok, tok).clicked() {
                            *tpl = tok.to_string();
                            ui.close();
                        }
                    }
                });
            }
            mf::slider(ui, "print:slider:fontSize", "Font Size", &mut o.font_size, 4.0..=24.0, Slide::default().suffix(" pt"));
        });
    }
    app.text_focus |= focus;
}

fn job_section(ui: &mut egui::Ui, app: &mut LccApp, ctx: &egui::Context) {
    use lcc_print::{PrintMedia, PrintSharpening};
    let mut focus = false;
    mf::card(ui, None, |ui| {
        let s = &mut app.print.settings;
        let dests = [(Destination::Printer, "Printer"), (Destination::Pdf, "PDF File"), (Destination::Jpeg, "JPEG File")];
        let names: Vec<&str> = dests.iter().map(|d| d.1).collect();
        let regs: Vec<String> = dests.iter().map(|d| format!("print:dest:{}", d.1)).collect();
        let chosen = dests.iter().position(|d| d.0 == s.destination).unwrap_or(0);
        if let Some(i) = mf::choice(ui, "print-dest", "Print to:", &names, &regs, chosen)
            && let Some(d) = dests.get(i)
        {
            s.destination = d.0.clone();
        }
        mf::check(ui, &mut s.job.draft, "Draft Mode Printing");
        mf::slider(ui, "print:slider:dpi", "Print Resolution", &mut s.job.dpi, 72.0..=720.0, Slide::default().suffix(" ppi").step(1.0));
        let mut on = s.job.sharpening != PrintSharpening::Off;
        let r = mf::check(ui, &mut on, "Print Sharpening");
        register(ctx, "print:sharpening", r.rect);
        if r.changed() {
            s.job.sharpening = if on { PrintSharpening::Standard } else { PrintSharpening::Off };
        }
        if on {
            let levels = [(PrintSharpening::Low, "Low"), (PrintSharpening::Standard, "Standard"), (PrintSharpening::High, "High")];
            let cur = levels.iter().find(|l| l.0 == s.job.sharpening).map_or("Standard", |l| l.1);
            mf::dropdown(ui, "print-sharpen-amount", "Amount", crate::i18n::tr(cur), |ui| {
                for (v, label) in levels {
                    if ui.selectable_label(s.job.sharpening == v, crate::i18n::tr(label)).clicked() {
                        s.job.sharpening = v;
                        ui.close();
                    }
                }
            });
            let media = [(PrintMedia::Glossy, "Glossy"), (PrintMedia::Matte, "Matte")];
            let names: Vec<&str> = media.iter().map(|m| m.1).collect();
            let chosen = media.iter().position(|m| m.0 == s.job.media).unwrap_or(0);
            if let Some(i) = mf::choice(ui, "print-media", "Media Type", &names, &[], chosen)
                && let Some(m) = media.get(i)
            {
                s.job.media = m.0;
            }
        }
    });
    color_management(ui, app, ctx);
    let s = &mut app.print.settings;
    if s.destination == Destination::Jpeg || s.destination == Destination::Printer {
        mf::card(ui, None, |ui| {
            if s.destination == Destination::Jpeg {
                mf::slider(ui, "print:slider:jpegQuality", "JPEG Quality", &mut s.job.jpeg_quality, 10..=100, Slide::default());
            } else {
                mf::slider(ui, "print:slider:copies", "Copies", &mut s.job.copies, 1..=99, Slide::default());
                let r = mf::text(ui, "field:print:printerAddress", "Printer address", &mut app.print.printer_uri, "ipp://host/printers/name");
                focus |= r.has_focus();
            }
        });
    }
    if app.print.settings.destination == Destination::Printer {
        if mf::keys(ui, "", &[Key::new("Find", "print:findPrinters")]).is_some() {
            cmd(app, ctx, "printui.printers", json!({}));
        }
        let printers = app.print.printers.clone();
        for (i, pr) in printers.into_iter().enumerate() {
            if mf::list_row(ui, &format!("print:printer:{i}"), &format!("{} {}", pr.name, pr.info), "", app.print.printer_uri == pr.uri).clicked() {
                app.print.printer_uri = pr.uri.clone();
                // offer its paper sizes in Page Setup
                cmd(app, ctx, "printui.media", json!({"uri": pr.uri}));
            }
        }
        printer_trust_dense(ui, app, ctx);
        printer_options_dense(ui, app, ctx);
    }
    app.text_focus |= focus;
    let busy = app.print.busy;
    let label = if app.print.settings.destination == Destination::Printer { "Print…" } else { "Print to File…" };
    match mf::keys(ui, "", &[Key::new(label, "print:print").when(!busy), Key::new("Print One", "print:printOne").when(!busy)]) {
        Some(0) => cmd(app, ctx, "printui.print", json!({})),
        Some(_) => cmd(app, ctx, "printui.printOne", json!({})),
        None => {}
    }
}

fn color_management(ui: &mut egui::Ui, app: &mut LccApp, ctx: &egui::Context) {
    use lcc_print::PrintIntent;
    let managed = app.print.settings.job.color.profile.is_none();
    let current = if managed {
        crate::i18n::tr("Managed by Printer").to_string()
    } else {
        app.print
            .profile_name
            .clone()
            .or_else(|| {
                app.print
                    .settings
                    .job
                    .color
                    .profile
                    .as_deref()
                    .and_then(|p| std::path::Path::new(p).file_name())
                    .map(|n| n.to_string_lossy().into_owned())
            })
            .unwrap_or_default()
    };
    let mut choose: Option<Value> = None;
    let destination = app.print.settings.destination.clone();
    let proof = app.ui.proof_profile.clone();
    let profile = app.print.settings.job.color.profile.clone();
    mf::card(ui, Some(crate::i18n::tr("Color Management")), |ui| {
        let c = &mut app.print.settings.job.color;
        if destination != Destination::Jpeg {
            let r = mf::check(ui, &mut c.bit16, "16 Bit Output");
            register(ctx, "print:bit16", r.rect);
        }
        let r = mf::dropdown(ui, "print-profile", "Profile", &current, |ui| {
            if ui.selectable_label(managed, crate::i18n::tr("Managed by Printer")).clicked() {
                choose = Some(json!({"path": null}));
                ui.close();
            }
            if let Some((path, name)) = proof.clone()
                && ui.selectable_label(profile.as_deref() == Some(path.as_str()), name).clicked()
            {
                choose = Some(json!({"path": path}));
                ui.close();
            }
            if ui.selectable_label(false, crate::i18n::tr("Other…")).clicked() {
                choose = Some(json!({}));
                ui.close();
            }
        });
        register(ctx, "print:profile", r.rect);
        if c.profile.is_some() {
            let intents = [(PrintIntent::Perceptual, "Perceptual"), (PrintIntent::Relative, "Relative")];
            let names: Vec<&str> = intents.iter().map(|i| i.1).collect();
            let regs: Vec<String> = intents.iter().map(|i| format!("print:intent:{}", i.1)).collect();
            let chosen = intents.iter().position(|i| i.0 == c.intent).unwrap_or(0);
            if let Some(i) = mf::choice(ui, "print-intent", "Intent:", &names, &regs, chosen)
                && let Some(v) = intents.get(i)
            {
                c.intent = v.0;
            }
            if c.intent == PrintIntent::Relative {
                let r = mf::check(ui, &mut c.black_point_compensation, "Black Point Compensation");
                register(ctx, "print:bpc", r.rect);
            }
        }
        let r = mf::check(ui, &mut c.adjust, "Print Adjustment");
        register(ctx, "print:adjust", r.rect);
        if c.adjust {
            mf::slider(ui, "print:slider:brightness", "Brightness", &mut c.brightness, -100.0..=100.0, Slide::default().step(1.0));
            mf::slider(ui, "print:slider:contrast", "Contrast", &mut c.contrast, -100.0..=100.0, Slide::default().step(1.0));
        }
    });
    if let Some(p) = choose {
        cmd(app, ctx, "printui.profile", p);
    }
}

/// An `ipps://` printer whose certificate was refused: its fingerprint and Trust Certificate; and the first-use setting.
fn printer_trust_dense(ui: &mut egui::Ui, app: &mut LccApp, ctx: &egui::Context) {
    if let Some((printer, fp)) = app.print.untrusted.clone() {
        mf::card(ui, None, |ui| {
            mf::note(
                ui,
                &format!(
                    "{printer}: {}",
                    crate::i18n::tr("this printer's certificate isn't trusted. Compare its fingerprint with the printer's status page:")
                ),
            );
            mf::note(ui, &fp);
        });
        if mf::keys(ui, "", &[Key::new("Trust Certificate", "print:trustCertificate")]).is_some() {
            cmd(app, ctx, "printui.trustCertificate", json!({}));
            cmd(app, ctx, "printui.media", json!({}));
        }
    }
    if app.print.printer_uri.trim_start().starts_with("ipps://") || app.print.trust_on_first_use {
        let mut on = app.print.trust_on_first_use;
        let r = mf::check(ui, &mut on, "Trust a printer's certificate the first time");
        register(ctx, "print:trustOnFirstUse", r.rect);
        if r.changed() {
            cmd(app, ctx, "printui.trustOnFirstUse", json!({"on": on}));
        }
    }
}

/// The printer's own options (once its attributes are read): paper type, tray, quality, two-sided.
fn printer_options_dense(ui: &mut egui::Ui, app: &mut LccApp, ctx: &egui::Context) {
    let o = app.print.options.clone();
    let d = app.print.settings.job.driver.clone();
    let pretty = |k: &str| -> String {
        let s = k.replace(['-', '_'], " ");
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    };
    let default_label = |def: Option<String>| match def {
        Some(v) => format!("{} ({v})", crate::i18n::tr("Printer default")),
        None => crate::i18n::tr("Printer default").to_string(),
    };
    let any = !o.media_types.is_empty() || !o.media_sources.is_empty() || !o.sides.is_empty() || !o.qualities.is_empty();
    if !any {
        return;
    }
    mf::card(ui, None, |ui| {
        let mut choose = |ui: &mut egui::Ui, key: &str, label: &str, list: &[String], def: Option<&String>, cur: Option<&String>| {
            if list.is_empty() {
                return;
            }
            let shown = cur.map(|c| pretty(c)).unwrap_or_else(|| default_label(def.map(|v| pretty(v))));
            let r = mf::dropdown(ui, &format!("print-driver-{key}"), label, &shown, |ui| {
                if ui.selectable_label(cur.is_none(), default_label(def.map(|v| pretty(v)))).clicked() {
                    cmd(app, ctx, "printui.driver", json!({key: null}));
                    ui.close();
                }
                for v in list {
                    if ui.selectable_label(cur == Some(v), pretty(v)).clicked() {
                        cmd(app, ctx, "printui.driver", json!({key: v}));
                        ui.close();
                    }
                }
            });
            register(ctx, format!("print:driver:{key}"), r.rect);
        };
        choose(ui, "mediaType", "Paper Type", &o.media_types, o.media_type_default.as_ref(), d.media_type.as_ref());
        choose(ui, "mediaSource", "Paper Tray", &o.media_sources, o.media_source_default.as_ref(), d.media_source.as_ref());
        choose(ui, "sides", "Two-Sided", &o.sides, o.sides_default.as_ref(), d.sides.as_ref());
        if !o.qualities.is_empty() {
            let name = |q: i32| crate::i18n::tr(lcc_print::ipp::quality_label(q)).to_string();
            let def = default_label(o.quality_default.map(name));
            let shown = d.print_quality.map(name).unwrap_or_else(|| def.clone());
            let r = mf::dropdown(ui, "print-driver-printQuality", "Print Quality", &shown, |ui| {
                if ui.selectable_label(d.print_quality.is_none(), def.clone()).clicked() {
                    cmd(app, ctx, "printui.driver", json!({"printQuality": null}));
                    ui.close();
                }
                for q in &o.qualities {
                    if ui.selectable_label(d.print_quality == Some(*q), name(*q)).clicked() {
                        cmd(app, ctx, "printui.driver", json!({"printQuality": q}));
                        ui.close();
                    }
                }
            });
            register(ctx, "print:driver:printQuality", r.rect);
        }
    });
}
