//! Export is not a module. File > Export (and Ctrl+Alt+8, `module.export`, `dialog.export`) opens the
//! Export popup over whatever module is showing; the module never changes. The `ExportModule`
//! entry stays so a saved session that mentions it still loads: it opens in the module the person
//! came from, with the popup over it.

use serde_json::json;

use crate::LccApp;
use crate::module::{Module, ModuleId, ModuleKey, PanelId};

pub struct ExportModule;

pub static EXPORT: ExportModule = ExportModule;

/// The photos the export writes, in the order it writes them (as `app.export` picks them): the
/// selection in grid order, else the active photo.
pub(crate) fn targets(app: &mut LccApp) -> Vec<lcc_catalog::PhotoId> {
    if app.session.selection.ids.is_empty() {
        return app.session.active().into_iter().collect();
    }
    let sel: std::collections::HashSet<_> = app.session.selection.ids.iter().copied().collect();
    let mut v: Vec<_> = app.session.visible().iter().copied().filter(|id| sel.contains(id)).collect();
    let shown: std::collections::HashSet<_> = v.iter().copied().collect();
    v.extend(app.session.selection.ids.iter().filter(|id| !shown.contains(id)));
    v
}

impl Module for ExportModule {
    fn id(&self) -> ModuleId {
        ModuleId::Export
    }
    fn left_panels(&self) -> &'static [PanelId] {
        &[]
    }
    fn right_panels(&self) -> &'static [PanelId] {
        &[]
    }
    fn toolbar(&self, _ui: &mut egui::Ui, _app: &mut LccApp) {}
    fn center(&self, _ui: &mut egui::Ui, app: &mut LccApp) {
        // a session saved on the Export tab: back to the module it came from, popup over it
        let back = app.ui.previous_module.filter(|m| *m != ModuleId::Export).unwrap_or(ModuleId::Library);
        app.ui.module = back;
        if let Err(e) = app.run("dialog.export", json!({})) {
            app.ui.status = e;
        }
    }
    fn keymap(&self) -> &'static [ModuleKey] {
        &[crate::help_overlay::KEY]
    }
    fn command_prefixes(&self) -> &'static [&'static str] {
        &["export."]
    }
    fn own_sides(&self) -> bool {
        true
    }
}
