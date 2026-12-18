//! Whole-window pictures of the joined new look (run on demand): `WINDOWS_DIR=<folder> cargo test -p lcc-ui-egui
//! --lib tests_windows`. Each window is drawn at 2560 x 1552 and 1920 x 1080 from the demo library with flags,
//! stars, labels, a stack and a multi-selection. Without the variable the test returns at once.

use std::time::Duration;

use serde_json::{Value, json};

use crate::headless::Headless;
use crate::{LccApp, Services};

const T: Duration = Duration::from_secs(30);

fn exec(h: &mut Headless, command: &str, params: Value) -> Value {
    let r = h.request("engine.execute", json!({"command": command, "params": params}), T);
    h.settle(Duration::from_secs(60));
    r
}

fn save(dir: &std::path::Path, name: &str, image: &egui::ColorImage) {
    let [w, h] = image.size;
    let mut rgb: Vec<u8> = Vec::with_capacity(w * h * 3);
    for c in &image.pixels {
        rgb.extend([c.r(), c.g(), c.b()]);
    }
    if let Some(img) = image::RgbImage::from_raw(w as u32, h as u32, rgb) {
        let _ = std::fs::create_dir_all(dir);
        let _ = img.save(dir.join(name));
    }
}

fn start(size: [f32; 2], theme: &str) -> Headless {
    let mut app = LccApp::new(lcc_engine::Session::with_demo(), Services { png: None, ..Default::default() });
    app.ui.settings.compact_layout = true;
    app.ui.left_panel = true;
    let mut h = Headless::new(app, size, 1.0);
    h.settle(Duration::from_secs(120));
    let _ = h.request("engine.execute", json!({"command": "view.theme", "params": {"theme": theme}}), T);
    // flags, stars, labels, a stack
    let ids: Vec<u64> = h.app.session.visible_cloned().iter().map(|p| p.0).collect();
    let pick = |i: usize| ids.get(i).copied().unwrap_or(0);
    exec(&mut h, "photo.flag", json!({"ids": [pick(0), pick(2)], "flag": "pick"}));
    exec(&mut h, "photo.flag", json!({"ids": [pick(5)], "flag": "reject"}));
    for (i, stars) in [(0, 5), (1, 4), (2, 3), (3, 2), (6, 1)] {
        exec(&mut h, "photo.rate", json!({"ids": [pick(i)], "rating": stars}));
    }
    exec(&mut h, "photo.label", json!({"ids": [pick(1)], "label": "red"}));
    exec(&mut h, "photo.label", json!({"ids": [pick(2)], "label": "green"}));
    exec(&mut h, "photo.label", json!({"ids": [pick(4)], "label": "blue"}));
    exec(&mut h, "stack.group", json!({"ids": [pick(7), pick(8), pick(9)], "top": pick(7), "collapsed": false}));
    exec(&mut h, "library.select", json!({"ids": [pick(1), pick(2), pick(3)]}));
    h
}

fn shoot(h: &mut Headless, dir: &std::path::Path, name: &str) {
    for _ in 0..12 {
        h.step();
    }
    h.settle(Duration::from_secs(60));
    for _ in 0..4 {
        h.step();
    }
    save(dir, name, &h.paint());
}

#[test]
fn windows() {
    let Some(dir) = std::env::var_os("WINDOWS_DIR").map(std::path::PathBuf::from) else { return };
    let only = std::env::var("WINDOWS_ONLY").ok();
    let themes = std::env::var("WINDOWS_THEME").unwrap_or_else(|_| "charcoal".into());
    for size in [[2560.0, 1552.0], [1920.0, 1080.0]] {
        let tag = format!("{}x{}", size[0] as u32, size[1] as u32);
        let mut h = start(size, &themes);
        let one = h.app.session.visible_cloned().get(1).map_or(0, |p| p.0);
        let ids: Vec<u64> = h.app.session.visible_cloned().iter().take(3).map(|p| p.0).collect();
        let ids_sel: Vec<u64> = ids.iter().skip(1).copied().collect();
        let run = |name: &str| only.as_deref().is_none_or(|o| o.split(',').any(|x| x == name));
        let go = |h: &mut Headless, name: &str, steps: &dyn Fn(&mut Headless)| {
            if !run(name) {
                return;
            }
            h.app.ui.tab = crate::import_tab::Tab::Library;
            h.app.ui.dialog = None;
            steps(h);
            shoot(h, &dir, &format!("{name}-{tag}.png"));
        };
        go(&mut h, "01-library-grid", &|h| {
            exec(h, "module.library", json!({}));
            exec(h, "view.photoGrid", json!({}));
        });
        go(&mut h, "02-library-one", &|h| {
            exec(h, "library.select", json!({"ids": [one]}));
            exec(h, "view.detail", json!({}));
        });
        go(&mut h, "03-develop", &|h| {
            exec(h, "module.develop", json!({}));
            exec(h, "develop.set", json!({"values": {"light.exposure": 0.4, "light.shadows": 30}}));
        });
        go(&mut h, "04-develop-masks", &|h| {
            exec(h, "panel.masking", json!({}));
            exec(h, "mask.add", json!({"kind": "linear"}));
            exec(h, "mask.add", json!({"kind": "radial"}));
        });
        go(&mut h, "05-develop-remove", &|h| {
            exec(h, "tool.none", json!({}));
            exec(h, "panel.remove", json!({}));
        });
        go(&mut h, "06-import", &|h| {
            exec(h, "module.library", json!({}));
            exec(h, "dialog.import", json!({}));
            h.app.ui.tab = crate::import_tab::Tab::Import;
        });
        go(&mut h, "07-compare", &|h| {
            exec(h, "library.source", json!({"kind": "all"}));
            exec(h, "library.select", json!({"ids": ids_sel}));
            exec(h, "view.compare", json!({}));
        });
        go(&mut h, "08-survey", &|h| {
            exec(h, "library.select", json!({"ids": ids}));
            exec(h, "view.survey", json!({}));
        });
        go(&mut h, "09-settings-interface", &|h| {
            exec(h, "view.photoGrid", json!({}));
            exec(h, "app.settings", json!({"tab": "interface"}));
        });
        go(&mut h, "10-presets-manager", &|h| {
            h.app.ui.dialog = None;
            exec(h, "dialog.presetsManager", json!({}));
        });
        for (name, module) in [
            ("11-map", "module.map"),
            ("12-book", "module.book"),
            ("13-slideshow", "module.slideshow"),
            ("14-print", "module.print"),
            ("15-web", "module.web"),
        ] {
            go(&mut h, name, &|h| {
                h.app.ui.dialog = None;
                exec(h, module, json!({}));
            });
        }
        go(&mut h, "16-export", &|h| {
            h.app.ui.dialog = None;
            exec(h, "module.library", json!({}));
            exec(h, "library.select", json!({"ids": ids_sel}));
            exec(h, "dialog.export", json!({}));
        });
    }
}
