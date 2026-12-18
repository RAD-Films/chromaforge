//! Develop's tool strip as Lightroom Classic has it (fork-owned): a row of the editing tools under
//! the histogram (Crop, Remove, Red Eye, Masking, in the user's order), each opening its drawer
//! in the Develop panels' place: while a tool is in use the panel holds only its own controls, so
//! the photo's global sliders don't crowd it (#618). A click on the tool in use closes its drawer,
//! and the panels come back, as Return and the drawer's Close do. A child module of `right`, so it
//! uses that file's helpers. The row starts with an Edit button that shows the Develop panels
//! (closing any drawer), and a dot under a tool tells that it has been applied to the photo (a crop,
//! spots, masks, red-eye fixes; #617).

use egui::vec2;
use serde_json::json;

use crate::LccApp;
use crate::icons::Icon;
use crate::module::{ModuleId, PanelId};
use crate::state::RightPanel;
use crate::theme::Tokens;
use crate::widgets::{DENSE_ROW_H, divider, icon_button_named};

/// Height of the row.
const ROW_H: f32 = 34.0;
/// Width of one tool's button.
const BUTTON_W: f32 = 40.0;

/// Whether `right` shows Develop's histogram, tool row and panels (the Edit panel, a tool's drawer
/// over it, or the profile browser in its place).
pub(super) fn develop_tools(app: &LccApp) -> bool {
    app.ui.module == ModuleId::Develop && app.ui.right.is_edit_tool()
}

/// The row of tools under the histogram, centred, with a rule under it.
pub(super) fn row(app: &mut LccApp, ui: &mut egui::Ui) {
    let has_photo = app.session.active().is_some();
    let tools: Vec<PanelId> = crate::panels::strip::strip_panels(app).into_iter().filter(|p| *p != PanelId::Edit).collect();
    let develop = app.session.active().and_then(|id| app.session.develop_of(id));
    // the new look: one joined strip across the panel, Reset in its last cell
    if let Some(style) = crate::look::dense(ui) {
        dense_row(app, ui, style, has_photo, &tools, develop.as_deref());
        return;
    }
    let width = ui.available_width();
    // Compact: every tool and Reset share the row's width evenly, one row (LAYOUT-DENSE)
    let dense = crate::theme::compact(ui.ctx());
    let count = tools.len() + 1 + usize::from(dense);
    let (row_h, button_w, gap) = if dense {
        let gap = 2.0;
        let room = width - crate::widgets::PAD_L - crate::widgets::PAD_R + 8.0;
        (DENSE_ROW_H + 6.0, ((room - gap * (count as f32 - 1.0)) / count as f32).clamp(16.0, BUTTON_W), gap)
    } else {
        (ROW_H, BUTTON_W, 4.0)
    };
    ui.allocate_ui_with_layout(vec2(width, row_h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.add_space(((width - count as f32 * (button_w + gap) + gap) / 2.0).max(0.0));
        // Edit: the Develop panels, with no tool's drawer over them
        let edit_on = app.ui.right == RightPanel::Edit;
        let sc = crate::shortcuts::shortcut_of(&app.ui.settings.keymap, "panel.edit");
        let tip = crate::widgets::command_tooltip(ui, "Edit", sc);
        let resp = icon_button_named(ui, "toolsEdit", Icon::Sliders, vec2(button_w, row_h - 4.0), edit_on, has_photo, crate::i18n::tr("Edit"), &tip);
        if resp.clicked() && !edit_on {
            let _ = app.run("panel.edit", json!({}));
        }
        for p in &tools {
            let Some((id, icon, panel, tip, needs_photo)) = crate::panels::strip::entry(*p) else { continue };
            let on = app.ui.right == panel;
            let video = crate::video_ui::blocked(app, &format!("panel.{id}"));
            let sc = crate::shortcuts::shortcut_of(&app.ui.settings.keymap, &format!("panel.{id}"));
            let tip = if video { crate::i18n::tr(crate::video_ui::NOT_FOR_VIDEO).to_string() } else { crate::widgets::command_tooltip(ui, tip, sc) };
            let name = crate::i18n::tr(entry_name(*p));
            let resp = icon_button_named(ui, id, icon, vec2(button_w, row_h - 4.0), on, (has_photo || !needs_photo) && !video, name, &tip);
            if develop.as_ref().is_some_and(|d| applied(d, panel)) {
                // the tool has been applied to this photo: a dot under its icon
                let t = Tokens::get(ui.ctx());
                ui.painter().circle_filled(egui::pos2(resp.rect.center().x, resp.rect.bottom() - 1.0), 2.0, t.pick);
            }
            if resp.clicked() {
                // the tool in use: its drawer closes, back to the panels
                let cmd = if on { "panel.edit".to_string() } else { format!("panel.{id}") };
                let _ = app.run(&cmd, json!({}));
            }
            // the strip's header menu: show/hide, solo, hiding mode
            crate::panels::classic::side_menu(app, &resp, crate::panels::strip::strip_declared(ModuleId::Develop));
        }
        if dense {
            // Reset, last in the row (the bar under the panels keeps its own)
            let tip = super::super::edit::reset_tip(&app.ui.settings.keymap, ui.ctx().os() == egui::os::OperatingSystem::Mac);
            let resp =
                icon_button_named(ui, "toolsReset", Icon::Reset, vec2(button_w, row_h - 4.0), false, has_photo, crate::i18n::tr("Reset"), &tip);
            if resp.clicked() {
                let _ = app.run("develop.reset", json!({}));
            }
        }
    });
    divider(ui);
}

/// The joined tool strip of the new look: Edit, the tools in the user's order, then Reset, in cells that
/// share the panel's width from margin to margin, with the room of one pad under it.
fn dense_row(
    app: &mut LccApp,
    ui: &mut egui::Ui,
    s: &'static crate::look::Style,
    has_photo: bool,
    tools: &[PanelId],
    develop: Option<&lcc_develop::DevelopSettings>,
) {
    use crate::look::{Draw, Is, Mark, parts::state_of};
    let g = &s.grid;
    let width = ui.available_width();
    let (row, _) = ui.allocate_exact_size(vec2(width, g.form_row + g.pad), egui::Sense::hover());
    let strip = egui::Rect::from_min_size(row.min + vec2(g.margin, 0.0), vec2((width - 2.0 * g.margin).max(1.0), g.form_row));
    let d = Draw::of(ui);
    let count = tools.len() + 2;
    let joints = d.joined(strip, &[count]);
    let mac = ui.ctx().os() == egui::os::OperatingSystem::Mac;
    let mut cells: Vec<(String, Icon, bool, bool, String, String, Option<RightPanel>)> = Vec::new();
    // Edit: the Develop panels, with no tool's drawer over them
    let sc = crate::shortcuts::shortcut_of(&app.ui.settings.keymap, "panel.edit");
    cells.push((
        "toolsEdit".into(),
        Icon::Sliders,
        app.ui.right == RightPanel::Edit,
        has_photo,
        crate::i18n::tr("Edit").to_string(),
        crate::widgets::command_tooltip(ui, "Edit", sc),
        None,
    ));
    for p in tools {
        let Some((id, icon, panel, tip, needs_photo)) = crate::panels::strip::entry(*p) else { continue };
        let video = crate::video_ui::blocked(app, &format!("panel.{id}"));
        let sc = crate::shortcuts::shortcut_of(&app.ui.settings.keymap, &format!("panel.{id}"));
        let tip = if video { crate::i18n::tr(crate::video_ui::NOT_FOR_VIDEO).to_string() } else { crate::widgets::command_tooltip(ui, tip, sc) };
        cells.push((
            id.to_string(),
            icon,
            app.ui.right == panel,
            (has_photo || !needs_photo) && !video,
            crate::i18n::tr(entry_name(*p)).to_string(),
            tip,
            Some(panel),
        ));
    }
    cells.push((
        "toolsReset".into(),
        Icon::Reset,
        false,
        has_photo,
        crate::i18n::tr("Reset").to_string(),
        super::super::edit::reset_tip(&app.ui.settings.keymap, mac),
        None,
    ));
    let last = cells.len().saturating_sub(1);
    let mut action: Option<String> = None;
    // the chosen cell is drawn last: it lies in front of its neighbours
    let order =
        (0..cells.len()).filter(|i| !cells.get(*i).is_some_and(|c| c.2)).chain((0..cells.len()).filter(|i| cells.get(*i).is_some_and(|c| c.2)));
    for i in order.collect::<Vec<_>>() {
        let (Some(j), Some((id, icon, on, enabled, name, tip, panel))) = (joints.get(i), cells.get(i)) else { continue };
        let resp = ui.interact(j.content, ui.id().with(("tool-strip", id)), if *enabled { egui::Sense::click() } else { egui::Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, *enabled, *on, name.as_str()));
        crate::widgets::register(ui.ctx(), format!("icon:{id}"), j.content);
        d.joint(j, Mark::Icon(*icon, name.as_str()), state_of(&resp, Is { selected: *on, enabled: *enabled }));
        if let Some(panel) = panel
            && develop.is_some_and(|dv| applied(dv, *panel))
        {
            // the tool has been applied to this photo: a dot under its icon
            ui.painter().circle_filled(egui::pos2(j.content.center().x, j.content.bottom() - 3.0), 1.5, Tokens::get(ui.ctx()).pick);
        }
        let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip.as_str()) };
        if resp.clicked() {
            action = Some(match (i, panel) {
                (0, _) => {
                    if *on {
                        String::new()
                    } else {
                        "panel.edit".into()
                    }
                }
                (n, _) if n == last => "develop.reset".into(),
                // the tool in use: its drawer closes, back to the panels
                (_, _) => {
                    if *on {
                        "panel.edit".into()
                    } else {
                        format!("panel.{id}")
                    }
                }
            });
        }
        if panel.is_some() {
            crate::panels::classic::side_menu(app, &resp, crate::panels::strip::strip_declared(ModuleId::Develop));
        }
    }
    if let Some(cmd) = action.filter(|c| !c.is_empty()) {
        let _ = app.run(&cmd, json!({}));
    }
}

/// Whether a tool has left something on the photo's settings.
fn applied(d: &lcc_develop::DevelopSettings, tool: RightPanel) -> bool {
    match tool {
        RightPanel::Crop => d.crop != lcc_develop::Crop::default(),
        RightPanel::Remove => !d.spots.is_empty(),
        RightPanel::Masking => !d.masks.is_empty(),
        RightPanel::RedEye => !d.red_eye.is_empty(),
        _ => false,
    }
}

/// A tool's name for screen readers (its tooltip carries the shortcut).
fn entry_name(p: PanelId) -> &'static str {
    crate::panels::strip::entry(p).map_or("", |e| e.3)
}
