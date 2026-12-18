//! The File > Print dialog's settings column in the new look: the same controls as the classic column in
//! `print_view.rs`, laid out with the kit's rows, sections and keys (`module_form`).
use lcc_engine::print::compose;
use lcc_engine::print::layout::{self, Snap, Style, Unit};
use lcc_engine::print_color::{ManagedSpace, PrintColorSettings, PrintIntent, PrintMedia, PrintProfile, PrintSharpen};
use serde_json::json;

use super::{PrintUi, current_paper, paper_label, patch, run, to_value, trim};
use crate::LccApp;
use crate::module_form::{self as mf, Key};
use crate::widgets::register;
use lcc_engine::print::template::PrintSettings;

/// A tick box that registers as `check:{id}`; the new value when it was clicked.
fn chk(ui: &mut egui::Ui, id: &str, label: &str, on: bool) -> Option<bool> {
    let mut v = on;
    let r = mf::check(ui, &mut v, label);
    register(ui.ctx(), format!("check:{id}"), r.rect);
    r.changed().then_some(v)
}

/// A length in the ruler's unit on a row of its own; the new value in inches when it changed.
fn len(ui: &mut egui::Ui, id: &str, label: &str, inches: f64, unit: Unit, min_in: f64, max_in: f64) -> Option<f64> {
    let mut v = unit.from_inches(inches);
    let suffix = format!(" {}", unit.label());
    let r = mf::number_field(ui, &format!("drag:{id}"), label, &mut v, unit.from_inches(min_in)..=unit.from_inches(max_in), &suffix);
    r.changed().then(|| unit.to_inches(v))
}

/// A choice among a few, as joined keys registered as `button:{id}-{i}`; the one picked when it is a new one.
fn pick<V: PartialEq + Copy>(ui: &mut egui::Ui, id: &str, label: &str, options: &[(V, &str)], current: V) -> Option<V> {
    let names: Vec<&str> = options.iter().map(|(_, n)| *n).collect();
    let regs: Vec<String> = (0..options.len()).map(|i| format!("button:{id}-{i}")).collect();
    let chosen = options.iter().position(|(v, _)| *v == current).unwrap_or(usize::MAX);
    let i = mf::choice(ui, id, label, &names, &regs, chosen)?;
    options.get(i).map(|(v, _)| *v).filter(|v| *v != current)
}

fn key_hit(ui: &mut egui::Ui, label: &str, key: Key<'_>) -> bool {
    mf::keys(ui, label, &[key]).is_some()
}

/// The settings column: one section per group, the open ones remembered by the section's key.
pub(super) fn settings(app: &mut LccApp, ui: &mut egui::Ui, pu: &mut PrintUi, st: &PrintSettings, photos: usize) {
    let ctx = ui.ctx().clone();
    let l = &st.layout;
    let unit = st.guides.units;
    mf::inset(ui, |ui| {
        ui.add_space(4.0);
        mf::note(ui, &crate::i18n::tr_format!("{n} photo{}", if photos == 1 { "" } else { "s" }, n = photos));
    });

    mf::section(ui, "print-view:templates", "Templates", true, |ui| templates(app, ui, pu));

    mf::section(ui, "print-view:style", "Layout Style", true, |ui| {
        let styles =
            [(Style::SingleImage, "Single"), (Style::ContactSheet, "Contact"), (Style::PicturePackage, "Package"), (Style::CustomPackage, "Custom")];
        if let Some(s) = pick(ui, "printStyle", "", &styles, l.style) {
            patch(app, &ctx, json!({"layout": {"style": s}}));
            pu.page = 0;
        }
    });

    mf::section(ui, "print-view:image", "Image Settings", true, |ui| {
        let im = &st.image;
        if let Some(v) = chk(ui, "printZoomFill", "Zoom to Fill Frame", im.zoom_to_fill) {
            patch(app, &ctx, json!({"image": {"zoomToFill": v}}));
        }
        if let Some(v) = chk(ui, "printRotateFit", "Rotate to Fit", im.rotate_to_fit) {
            patch(app, &ctx, json!({"image": {"rotateToFit": v}}));
        }
        if l.style.is_package() {
            let mut on = im.border_enabled;
            let mut rgb = im.border_color;
            let (a, b) = mf::check_color(ui, "printBorderColor", &mut on, "Photo Border", "Photo border colour", &mut rgb);
            register(ui.ctx(), "check:printBorder", a.rect);
            register(ui.ctx(), "color:printBorderColor", b.rect);
            if a.changed() {
                patch(app, &ctx, json!({"image": {"borderEnabled": on}}));
            }
            if b.changed() {
                patch(app, &ctx, json!({"image": {"borderColor": rgb}}));
            }
            if let Some(w) = len(ui, "printBorderWidth", "Border width", im.border_width, unit, 0.0, 2.0) {
                patch(app, &ctx, json!({"image": {"borderWidth": w}}));
            }
        }
        let mut on = im.stroke_enabled;
        let mut rgb = im.stroke_color;
        let (a, b) = mf::check_color(ui, "printStrokeColor", &mut on, "Inner Stroke", "Inner stroke colour", &mut rgb);
        register(ui.ctx(), "check:printStroke", a.rect);
        register(ui.ctx(), "color:printStrokeColor", b.rect);
        if a.changed() {
            patch(app, &ctx, json!({"image": {"strokeEnabled": on}}));
        }
        if b.changed() {
            patch(app, &ctx, json!({"image": {"strokeColor": rgb}}));
        }
        let mut pt = im.stroke_width_pt;
        if mf::number_field(ui, "drag:printStrokeWidth", "Stroke width", &mut pt, 0.0..=36.0, " pt").changed() {
            patch(app, &ctx, json!({"image": {"strokeWidthPt": pt}}));
        }
    });

    mf::section(ui, "print-view:layout", "Layout", true, |ui| layout_section(app, ui, pu, st));

    mf::section(ui, "print-view:guides", "Rulers, Grid & Guides", true, |ui| {
        let g = &st.guides;
        if let Some(v) = chk(ui, "printRulers", "Show Rulers", g.show_rulers) {
            patch(app, &ctx, json!({"guides": {"showRulers": v}}));
        }
        let units = [
            (Unit::Inches, "in"),
            (Unit::Centimeters, "cm"),
            (Unit::Millimeters, "mm"),
            (Unit::Points, "pt"),
        ];
        if let Some(u) = pick(ui, "printUnits", "Units", &units, g.units) {
            patch(app, &ctx, json!({"guides": {"units": u}}));
        }
        if let Some(s) = pick(ui, "printSnap", "Snap", &[(Snap::Off, "Off"), (Snap::Cells, "Cells"), (Snap::Grid, "Grid")], g.snap) {
            patch(app, &ctx, json!({"guides": {"snap": s}}));
        }
        if let Some(v) = len(ui, "printGridSize", "Grid size", g.grid_size, unit, 0.05, 10.0) {
            patch(app, &ctx, json!({"guides": {"gridSize": v}}));
        }
        for (id, label, on, key) in [
            ("printShowMargins", "Page Margins", g.show_margins, "showMargins"),
            ("printShowBleed", "Page Bleed", g.show_bleed, "showBleed"),
            ("printShowGrid", "Page Grid", g.show_page_grid, "showPageGrid"),
            ("printShowCells", "Image Cells", g.show_cells, "showCells"),
            ("printShowDims", "Dimensions", g.show_dimensions, "showDimensions"),
        ] {
            if let Some(v) = chk(ui, id, label, on) {
                patch(app, &ctx, json!({"guides": {(key): v}}));
            }
        }
    });

    mf::section(ui, "print-view:setup", "Page Setup", true, |ui| {
        let current = current_paper(&l.page.paper);
        let shown = paper_label(current);
        mf::dropdown(ui, "printPaper", "Paper", &shown, |ui| {
            for name in layout::paper_names().chain(std::iter::once("custom")) {
                if ui.selectable_label(current == name, paper_label(name)).clicked() {
                    patch(app, &ctx, json!({"layout": {"page": {"paper": name}}}));
                }
            }
        });
        if l.page.paper.eq_ignore_ascii_case("custom") {
            if let Some(v) = len(ui, "printCustomW", "Width", l.page.custom_width, unit, layout::MIN_PAGE_IN, layout::MAX_PAGE_IN) {
                patch(app, &ctx, json!({"layout": {"page": {"customWidth": v}}}));
            }
            if let Some(v) = len(ui, "printCustomH", "Height", l.page.custom_height, unit, layout::MIN_PAGE_IN, layout::MAX_PAGE_IN) {
                patch(app, &ctx, json!({"layout": {"page": {"customHeight": v}}}));
            }
        }
        let o = [(layout::Orientation::Portrait, "Portrait"), (layout::Orientation::Landscape, "Landscape")];
        if let Some(v) = pick(ui, "printOrientation", "Orientation", &o, l.page.orientation) {
            patch(app, &ctx, json!({"layout": {"page": {"orientation": v}}}));
        }
        let m = &l.page.margins;
        for (label, id, key, v) in [
            ("Left", "printMarginLeft", "left", m.left),
            ("Right", "printMarginRight", "right", m.right),
            ("Top", "printMarginTop", "top", m.top),
            ("Bottom", "printMarginBottom", "bottom", m.bottom),
        ] {
            if let Some(v) = len(ui, id, label, v, unit, 0.0, layout::MAX_MARGIN_IN) {
                patch(app, &ctx, json!({"layout": {"page": {"margins": {(key): v}}}}));
            }
        }
    });

    mf::section(ui, "print-view:page", "Page", true, |ui| {
        let mut rgb = st.page.background;
        let r = mf::color(ui, "printBackground", "Background", "Page background colour", &mut rgb);
        register(ui.ctx(), "color:printBackground", r.rect);
        if r.changed() {
            patch(app, &ctx, json!({"page": {"background": rgb}}));
        }
        if compose::has_page_options(l.style) {
            let p = &st.page;
            for (id, label, on, key) in [
                ("printPageNumbers", "Page Numbers", p.page_numbers, "pageNumbers"),
                ("printPageInfo", "Page Info", p.page_info, "pageInfo"),
                ("printCropMarks", "Crop Marks", p.crop_marks, "cropMarks"),
            ] {
                if let Some(v) = chk(ui, id, label, on) {
                    patch(app, &ctx, json!({"page": {(key): v}}));
                }
            }
        } else if let Some(v) = chk(ui, "printCropMarks", "Cut Guides", st.page.crop_marks) {
            patch(app, &ctx, json!({"page": {"cropMarks": v}}));
        }
    });

    mf::section(ui, "print-view:job", "Print Job", true, |ui| {
        let mut ppi = st.job.ppi as f64;
        if mf::number_field(ui, "drag:printPpi", "Resolution", &mut ppi, 72.0..=720.0, " ppi").changed() {
            patch(app, &ctx, json!({"job": {"ppi": ppi}}));
        }
        job_color(app, ui, &st.job.color);
    });
    ui.add_space(8.0);
}

fn templates(app: &mut LccApp, ui: &mut egui::Ui, pu: &mut PrintUi) {
    let ctx = ui.ctx().clone();
    let mut name = std::mem::take(&mut pu.template_name);
    mf::card(ui, None, |ui| {
        let r = mf::text(ui, "field:printTemplateName", "Name", &mut name, crate::i18n::tr("Template name"));
        app.text_focus |= r.has_focus();
    });
    pu.template_name = name;
    let mut keys = vec![Key::new("Save", "button:printSaveTemplate")];
    let can_import = app.services.pick_print_templates.is_some();
    if can_import {
        keys.push(Key::new("Import…", "button:printTemplateImport"));
    }
    match mf::keys(ui, "", &keys) {
        Some(0) if !pu.template_name.trim().is_empty() => {
            let mut params = json!({"name": pu.template_name});
            if let Some(f) = &pu.folder {
                params["folder"] = json!(f);
            }
            run(app, &ctx, "print.template.save", params);
        }
        Some(1) => {
            let paths = app.services.pick_print_templates.as_mut().map(|pick| pick()).unwrap_or_default();
            for path in paths {
                let mut params = json!({"path": path});
                if let Some(f) = &pu.folder {
                    params["folder"] = json!(f);
                }
                if let Some(r) = run(app, &ctx, "print.template.import", params) {
                    app.toast(&ctx, crate::i18n::tr_format!("Imported {name}", name = r["name"].as_str().unwrap_or_default()));
                }
            }
        }
        _ => {}
    }
    let folders: Vec<String> = app.session.print_template_folders.clone();
    let default_folder = lcc_engine::template_folders::DEFAULT_FOLDER;
    let shown = pu.folder.clone().unwrap_or_else(|| crate::i18n::tr(default_folder).to_string());
    mf::dropdown(ui, "printTemplateFolder", "Folder", &shown, |ui| {
        let picked = pu.folder.clone();
        if ui.selectable_label(picked.as_deref() == Some(default_folder), crate::i18n::tr(default_folder)).clicked() {
            pu.folder = Some(default_folder.to_string());
        }
        for f in &folders {
            if ui.selectable_label(picked.as_deref() == Some(f.as_str()), f.as_str()).clicked() {
                pu.folder = Some(f.clone());
            }
        }
    });
    if key_hit(ui, "", Key::new("New Template Folder", "button:printNewTemplateFolder")) {
        crate::template_browser::prompt_new_folder(app, "print.template.folder.create");
    }
    let templates: Vec<(String, Option<String>)> = app.session.print_templates.iter().map(|t| (t.name.clone(), t.folder.clone())).collect();
    let groups: Vec<Option<String>> = std::iter::once(None).chain(folders.iter().cloned().map(Some)).collect();
    for (g, group) in groups.iter().enumerate() {
        if !folders.is_empty() {
            mf::caption(ui, group.as_deref().unwrap_or_else(|| crate::i18n::tr(default_folder)));
            if let Some(f) = group {
                let ks = [
                    Key::new("Rename Folder…", format!("button:printFolderRename-{g}")),
                    Key::new("Delete Folder", format!("button:printFolderDelete-{g}")),
                ];
                match mf::keys(ui, "", &ks) {
                    Some(0) => crate::template_browser::prompt_rename_folder(app, "print.template.folder.rename", f),
                    Some(1) => {
                        run(app, &ctx, "print.template.folder.delete", json!({"name": f}));
                    }
                    _ => {}
                }
            }
        }
        for (i, (tname, folder)) in templates.iter().enumerate().filter(|(_, (_, f))| f == group) {
            mf::caption(ui, tname);
            let mut ks = vec![Key::new("Apply", format!("button:printTemplateApply-{i}"))];
            let can_export = app.services.save_print_template.is_some();
            if can_export {
                ks.push(Key::new("Export…", format!("button:printTemplateExport-{i}")));
            }
            ks.push(Key::new("Delete", format!("button:printTemplateDelete-{i}")));
            let hit = mf::keys(ui, "", &ks);
            let kind = hit.and_then(|h| ks.get(h)).map(|k| k.text);
            match kind {
                Some("Apply") => {
                    run(app, &ctx, "print.template.apply", json!({"name": tname}));
                    pu.page = 0;
                    pu.selected = None;
                }
                Some("Export…") => {
                    let stem = lcc_engine::slide_template::file_stem(tname).unwrap_or_else(|| "Print Template".into());
                    let file = format!("{stem}.{}", lcc_engine::print::template::FILE_EXT);
                    if let Some(path) = app.services.save_print_template.as_mut().and_then(|save| save(&file))
                        && let Some(r) = run(app, &ctx, "print.template.export", json!({"name": tname, "path": path}))
                    {
                        app.toast(&ctx, crate::i18n::tr_format!("Exported to {path}", path = r["path"].as_str().unwrap_or_default()));
                    }
                }
                Some("Delete") => {
                    run(app, &ctx, "print.template.delete", json!({"name": tname}));
                }
                _ => {}
            }
            let here = folder.clone().unwrap_or_else(|| crate::i18n::tr(default_folder).to_string());
            mf::dropdown(ui, &format!("printTemplateMove-{i}"), "Moves to", &here, |ui| {
                let targets =
                    std::iter::once((None, crate::i18n::tr(default_folder).to_string())).chain(folders.iter().map(|f| (Some(f.clone()), f.clone())));
                for (target, label) in targets {
                    if ui.selectable_label(*folder == target, label.as_str()).clicked() && *folder != target {
                        let to = target.unwrap_or_else(|| default_folder.to_string());
                        if run(app, &ctx, "print.template.move", json!({"name": tname, "folder": to})).is_some() {
                            app.toast(&ctx, crate::i18n::tr_format!("Moved {name} to {folder}", name = tname, folder = to));
                        }
                    }
                }
            });
        }
    }
}

fn layout_section(app: &mut LccApp, ui: &mut egui::Ui, pu: &mut PrintUi, st: &PrintSettings) {
    let ctx = ui.ctx().clone();
    let l = &st.layout;
    let unit = st.guides.units;
    match l.style {
        Style::SingleImage => mf::note(ui, "One photo fills each page inside the margins."),
        Style::ContactSheet => {
            let g = &l.grid;
            let (mut c, mut r) = (g.columns as f64, g.rows as f64);
            let a = mf::number_field(ui, "drag:printColumns", "Columns", &mut c, 1.0..=layout::MAX_GRID as f64, "");
            let b = mf::number_field(ui, "drag:printRows", "Rows", &mut r, 1.0..=layout::MAX_GRID as f64, "");
            if a.changed() || b.changed() {
                patch(app, &ctx, json!({"layout": {"grid": {"columns": c.round() as u32, "rows": r.round() as u32}}}));
            }
            if let Some(v) = len(ui, "printSpacingX", "Spacing across", g.spacing_x, unit, 0.0, 2.0) {
                patch(app, &ctx, json!({"layout": {"grid": {"spacingX": v}}}));
            }
            if let Some(v) = len(ui, "printSpacingY", "Spacing down", g.spacing_y, unit, 0.0, 2.0) {
                patch(app, &ctx, json!({"layout": {"grid": {"spacingY": v}}}));
            }
            if let Some(v) = chk(ui, "printKeepSquare", "Keep Square", g.keep_square) {
                patch(app, &ctx, json!({"layout": {"grid": {"keepSquare": v}}}));
            }
        }
        Style::PicturePackage | Style::CustomPackage => {
            let sizes = super::CELL_SIZES;
            let labels: Vec<String> = sizes.iter().map(|(w, h)| format!("{} × {}", trim(*w), trim(*h))).collect();
            let ks: Vec<Key<'_>> = labels.iter().enumerate().map(|(i, t)| Key::new(t, format!("button:printAddCell-{i}"))).collect();
            if let Some(i) = mf::keys(ui, "Add a cell", &ks)
                && let Some((w, h)) = sizes.get(i)
            {
                super::add_cell(app, &ctx, pu, *w, *h);
            }
            let (mut w, mut h) = pu.new_cell.unwrap_or((3.0, 2.0));
            if let Some(v) = len(ui, "printNewCellW", "Custom width", w, unit, layout::MIN_CELL_IN, 30.0) {
                w = v;
            }
            if let Some(v) = len(ui, "printNewCellH", "Custom height", h, unit, layout::MIN_CELL_IN, 30.0) {
                h = v;
            }
            pu.new_cell = Some((w, h));
            let mut ks = vec![Key::new("Add Cell", "button:printAddCustom")];
            let auto = l.style == Style::PicturePackage;
            if auto {
                ks.push(Key::new("Auto Layout", "button:printAutoLayout"));
            }
            match mf::keys(ui, "", &ks) {
                Some(0) => super::add_cell(app, &ctx, pu, w, h),
                Some(1) => {
                    run(app, &ctx, "print.layout.autoLayout", json!({}));
                    pu.page = 0;
                }
                _ => {}
            }
            let ks = [Key::new("New Page", "button:printNewPage"), Key::new("Clear Layout", "button:printClear")];
            match mf::keys(ui, "", &ks) {
                Some(0) => {
                    if let Some(r) = run(app, &ctx, "print.layout.newPage", json!({})) {
                        pu.page = r["page"].as_u64().unwrap_or(0) as usize;
                    }
                }
                Some(1) => {
                    run(app, &ctx, "print.layout.clear", json!({}));
                    pu.page = 0;
                    pu.selected = None;
                }
                _ => {}
            }
            if let Some(v) = len(ui, "printGap", "Gap", l.spacing, unit, 0.0, 2.0) {
                patch(app, &ctx, json!({"layout": {"spacing": v}}));
            }
        }
    }
}

fn job_color(app: &mut LccApp, ui: &mut egui::Ui, color: &PrintColorSettings) {
    let ctx = ui.ctx().clone();
    let managed = |space| PrintProfile::Managed { space };
    let shown = match &color.profile {
        PrintProfile::Managed { space: ManagedSpace::Srgb } => crate::i18n::tr("Managed by Printer (sRGB)").to_string(),
        PrintProfile::Managed { space: ManagedSpace::AdobeRgb } => crate::i18n::tr("Managed by Printer (Adobe RGB)").to_string(),
        PrintProfile::Icc { path } => path.file_stem().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned()),
    };
    let mut pick_file = false;
    mf::dropdown(ui, "print-profile", "Profile", &shown, |ui| {
        for (space, label) in [(ManagedSpace::Srgb, "Managed by Printer (sRGB)"), (ManagedSpace::AdobeRgb, "Managed by Printer (Adobe RGB)")] {
            let r = ui.selectable_label(color.profile == managed(space), crate::i18n::tr(label));
            register(ui.ctx(), format!("item:printProfile-{}", to_value(space).as_str().unwrap_or_default()), r.rect);
            if r.clicked() && color.profile != managed(space) {
                super::patch_color(app, &ctx, "profile", to_value(managed(space)));
            }
        }
        if let PrintProfile::Icc { .. } = &color.profile {
            let _ = ui.selectable_label(true, shown.as_str());
        }
        if app.services.pick_display_profile.is_some() {
            let r = ui.selectable_label(false, crate::i18n::tr("Other…"));
            register(ui.ctx(), "item:printProfile-other", r.rect);
            pick_file |= r.clicked();
        }
    });
    if pick_file && let Some(path) = app.services.pick_display_profile.as_mut().and_then(|pick| pick().into_iter().next()) {
        super::patch_color(app, &ctx, "profile", json!({"kind": "icc", "path": path}));
    }
    if let Some(v) = pick(ui, "printIntent", "Intent", &[(PrintIntent::Perceptual, "Perceptual"), (PrintIntent::Relative, "Relative")], color.intent) {
        super::patch_color(app, &ctx, "intent", to_value(v));
    }
    ui.add_enabled_ui(color.intent == PrintIntent::Relative, |ui| {
        if let Some(v) = chk(ui, "printBpc", "Black Point Compensation", color.black_point_compensation) {
            super::patch_color(app, &ctx, "blackPointCompensation", json!(v));
        }
    });
    for (key, label, value) in [("brightness", "Brightness", color.brightness), ("contrast", "Contrast", color.contrast)] {
        let mut v = value as f64;
        if mf::number_field(ui, &format!("drag:print{label}"), label, &mut v, -100.0..=100.0, "").changed() {
            super::patch_color(app, &ctx, key, json!(v.round()));
        }
    }
    let options = [(PrintSharpen::Off, "Off"), (PrintSharpen::Low, "Low"), (PrintSharpen::Standard, "Standard"), (PrintSharpen::High, "High")];
    if let Some(v) = pick(ui, "printSharpen", "Sharpening", &options, color.sharpen) {
        super::patch_color(app, &ctx, "sharpen", to_value(v));
    }
    ui.add_enabled_ui(color.sharpen != PrintSharpen::Off, |ui| {
        if let Some(v) = pick(ui, "printMedia", "Media", &[(PrintMedia::Matte, "Matte"), (PrintMedia::Glossy, "Glossy")], color.media) {
            super::patch_color(app, &ctx, "media", to_value(v));
        }
    });
    if let Some(v) = chk(ui, "print16bit", "16 bits per channel", color.sixteen_bit) {
        super::patch_color(app, &ctx, "sixteenBit", json!(v));
    }
    let bits = if color.sixteen_bit { "16-bit" } else { "8-bit" };
    mf::note(ui, &format!("PDF · {shown} · {bits} · {}", crate::i18n::tr("current edits")));
}
