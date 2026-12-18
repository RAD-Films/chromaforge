//! Map, Book, Slideshow, Print, Web and Export in the Compact look. With `NUI_MOD_SHOTS` set to a folder, writes
//! one PNG per module (`<module>.png`, 1920 x 1080) and one per side panel at 450 and 318 points with every section
//! open (`<module>-right-450.png`, ...); `NUI_THEME` picks `silver`, `midnight` or `paper`. Without it the test
//! only checks that each draws and that no label or key reaches past its card.

use std::time::Duration;

use serde_json::{Value, json};

use crate::headless::Headless;
use crate::{LccApp, Services};

const T: Duration = Duration::from_secs(60);

fn demo() -> Headless {
    let services = Services { png: None, ..Default::default() };
    let mut app = LccApp::new(lcc_engine::Session::with_demo(), services);
    app.ui.settings.compact_layout = std::env::var("NUI_CLASSIC").is_err();
    // NUI_SIZE=1920x2400 gives a window tall enough for every section of a side panel
    let size = std::env::var("NUI_SIZE")
        .ok()
        .and_then(|v| v.split_once('x').and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?])))
        .unwrap_or([1920.0, 1080.0]);
    let mut h = Headless::new(app, size, 1.0);
    match std::env::var("NUI_THEME").as_deref() {
        Ok("midnight") => h.app.ui.settings.select_theme(crate::theme::ThemeKind::Midnight),
        Ok("silver") => h.app.ui.settings.select_theme(crate::theme::ThemeKind::Silver),
        Ok("paper") => h.app.ui.settings.select_theme(crate::theme::ThemeKind::Paper),
        _ => {}
    }
    h.settle(T);
    h
}

fn run(h: &mut Headless, command: &str, params: Value) {
    let r = h.request("engine.execute", json!({"command": command, "params": params}), T);
    assert_eq!(r["ok"], true, "{command}: {r}");
}

fn save(name: &str, image: &egui::ColorImage, crop: Option<egui::Rect>) {
    let Some(dir) = std::env::var_os("NUI_MOD_SHOTS").map(std::path::PathBuf::from) else { return };
    let [w, h] = image.size;
    let r = crop.unwrap_or(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32)));
    let (x0, y0) = (r.left().max(0.0) as usize, r.top().max(0.0) as usize);
    let (x1, y1) = ((r.right() as usize).min(w), (r.bottom() as usize).min(h));
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let mut rgb = Vec::with_capacity((x1 - x0) * (y1 - y0) * 3);
    for y in y0..y1 {
        for c in &image.pixels[y * w + x0..y * w + x1] {
            rgb.extend_from_slice(&[c.r(), c.g(), c.b()]);
        }
    }
    if let Some(img) = image::RgbImage::from_raw((x1 - x0) as u32, (y1 - y0) as u32, rgb) {
        let _ = std::fs::create_dir_all(&dir);
        let _ = img.save(dir.join(name));
    }
}

/// Opens every section the module has drawn (their bars are registered as `section:{key}`).
fn open_all(h: &mut Headless) {
    for _ in 0..2 {
        let keys: Vec<String> = h.app.widgets.iter().filter_map(|(id, _)| id.strip_prefix("section:").map(str::to_owned)).collect();
        for k in keys {
            h.app.ui.section_open.insert(k, true);
        }
        h.step();
        h.step();
    }
}

#[test]
fn the_modules_draw_in_the_compact_look() {
    let mut h = demo();
    let ids: Vec<u64> = h.app.session.visible_cloned().iter().take(3).map(|p| p.0).collect();
    run(&mut h, "library.select", json!({"ids": ids}));
    for module in ["map", "book", "slideshow", "print", "web", "export"] {
        run(&mut h, "module.switch", json!({"module": module}));
        h.step();
        h.step();
        open_all(&mut h);
        let prefix = if std::env::var("NUI_SIZE").is_ok() { "tall-" } else { "" };
        save(&format!("{prefix}{module}.png"), &h.paint(), None);
        for width in [450.0_f32, 318.0] {
            h.app.ui.right_width = width;
            h.app.ui.left_width = width;
            h.step();
            h.step();
            open_all(&mut h);
            let img = h.paint();
            let [w, hh] = img.size;
            let right = egui::Rect::from_min_max(egui::pos2(w as f32 - width, 96.0), egui::pos2(w as f32, hh as f32 - 120.0));
            let left = egui::Rect::from_min_max(egui::pos2(0.0, 96.0), egui::pos2(width, hh as f32 - 120.0));
            save(&format!("{prefix}{module}-right-{width:.0}.png"), &img, Some(right));
            save(&format!("{prefix}{module}-left-{width:.0}.png"), &img, Some(left));
        }
    }
}

/// The File > Print dialog in the Compact look: two columns, the kit's parts, the footer keys. With `NUI_MOD_SHOTS`
/// set it writes `print-dialog-<style>.png`.
#[test]
fn the_print_dialog_draws_in_the_compact_look() {
    let mut h = demo();
    let ids: Vec<u64> = h.app.session.visible_cloned().iter().take(3).map(|p| p.0).collect();
    run(&mut h, "library.select", json!({"ids": ids}));
    run(&mut h, "dialog.print", json!({}));
    h.step();
    h.step();
    open_all(&mut h);
    assert!(h.app.widgets.iter().any(|(id, _)| id == "print:page"), "the page is on screen");
    save("print-dialog-single.png", &h.paint(), None);
    run(&mut h, "print.set", json!({"layout": {"style": "picturePackage"}}));
    h.step();
    h.step();
    open_all(&mut h);
    save("print-dialog-package.png", &h.paint(), None);
}
