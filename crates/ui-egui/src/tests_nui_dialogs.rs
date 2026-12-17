//! Renders the small dialogs in the Compact look. With `NUI_SHOTS` set to a folder, writes one PNG per dialog
//! (`<name>.png`) so the windows can be compared with the pictures; without it, only checks that each draws.

use crate::headless::Headless;
use crate::state::Dialog;
use crate::{LccApp, Services};
use serde_json::json;
use std::time::Duration;

const T: Duration = Duration::from_secs(20);

fn save(dir: &std::path::Path, name: &str, image: &egui::ColorImage) {
    let [w, h] = image.size;
    let rgb: Vec<u8> = image.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
    if let Some(img) = image::RgbImage::from_raw(w as u32, h as u32, rgb) {
        let _ = std::fs::create_dir_all(dir);
        let _ = img.save(dir.join(name));
    }
}

fn app(compact: bool, size: [f32; 2]) -> Headless {
    let services = Services { png: None, ..Default::default() };
    let mut app = LccApp::new(lcc_engine::Session::with_demo(), services);
    app.ui.settings.compact_layout = compact;
    let mut h = Headless::new(app, size, 1.0);
    let r = h.request("ui.set", json!({"view": "grid"}), T);
    assert_eq!(r["ok"], true, "{r}");
    h.settle(Duration::from_secs(120));
    h
}

#[test]
fn small_dialogs_draw_in_the_compact_look() {
    let dir = std::env::var_os("NUI_SHOTS").map(std::path::PathBuf::from);
    let size = std::env::var("NUI_SIZE").ok().and_then(|s| s.split_once('x').and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))).unwrap_or([1100.0, 760.0]);
    let compact = std::env::var("NUI_CLASSIC").is_err();
    let mut h = app(compact, size);
    let only = std::env::var("NUI_ONLY").ok();
    let cmds: Vec<(&str, serde_json::Value)> = vec![
        ("copy-settings", json!({"command": "dialog.copySettings", "params": {}})),
        ("create-preset", json!({"command": "dialog.createPreset", "params": {}})),
        ("paste-settings", json!({"command": "dialog.pasteSettings", "params": {}})),
        ("new-album", json!({"command": "dialog.newAlbum", "params": {}})),
        ("auto-stack", json!({"command": "dialog.autoStack", "params": {}})),
        ("about", json!({"command": "app.about", "params": {}})),
        ("shortcuts", json!({"command": "app.shortcuts", "params": {}})),
        ("whats-new", json!({"command": "app.whatsNew", "params": {}})),
        ("system-info", json!({"command": "app.systemInfo", "params": {}})),
        ("view-options", json!({"command": "view.viewOptions", "params": {}})),
        ("cull", json!({"command": "dialog.cull", "params": {}})),
        ("label-names", json!({"command": "dialog.labelNames", "params": {}})),
        ("advanced-search", json!({"command": "dialog.advancedSearch", "params": {}})),
        ("sync-settings", json!({"command": "dialog.syncSettings", "params": {}})),
        ("watermark", json!({"command": "dialog.watermark", "params": {}})),
        ("crop-overlays", json!({"command": "dialog.cropOverlays", "params": {}})),
        ("update", json!({"command": "app.checkForUpdates", "params": {}})),
        ("contact-sheet", json!({"command": "dialog.contactSheet", "params": {}})),
        ("rename-photo", json!({"command": "dialog.rename", "params": {}})),
    ];
    for (name, req) in cmds {
        if only.as_deref().is_some_and(|o| o != name) {
            continue;
        }
        let _ = h.request("engine.execute", req, T);
        h.settle(Duration::from_secs(60));
        let img = h.paint();
        if let Some(d) = &dir {
            save(d, &format!("{name}.png"), &img);
        }
        h.app.ui.dialog = None;
        h.step();
    }
    let others: Vec<(&str, Dialog)> = vec![
        ("confirm-delete", Dialog::ConfirmDelete { count: 1, disk_files: 1 }),
        ("confirm-delete-many", Dialog::ConfirmDelete { count: 7, disk_files: 0 }),
        ("confirm-purge", Dialog::ConfirmPurge { count: 3, all: false }),
    ];
    for (name, d) in others {
        if only.as_deref().is_some_and(|o| o != name) {
            continue;
        }
        h.app.ui.dialog = Some(d);
        h.settle(Duration::from_secs(60));
        let img = h.paint();
        if let Some(dd) = &dir {
            save(dd, &format!("{name}.png"), &img);
        }
        h.app.ui.dialog = None;
        h.step();
    }
}
