//! Settings and the managers in the new look (the Compact - Dense layout): pages are rows of tabs
//! over cards, drawn small. `SETTINGS_LOOK_DIR=<folder> cargo test -p lcc-ui-egui --lib
//! settings_look_pictures` writes one picture per page, wide and narrow.

use std::time::Duration;

use serde_json::json;

use crate::headless::Headless;
use crate::{LccApp, Services};

const SETTLE: Duration = Duration::from_secs(120);

fn dense(size: [f32; 2]) -> Headless {
    let app = LccApp::new(lcc_engine::Session::with_demo(), Services { png: None, ..Default::default() });
    let mut h = Headless::new(app, size, 1.0);
    // pictures show the real pages: folders to keep things in (on the scratch drive)
    if let Ok(dir) = std::env::var("SETTINGS_LOOK_DIR") {
        let base = std::path::PathBuf::from(dir).join("data");
        let make = |n: &str| {
            let d = base.join(n);
            let _ = std::fs::create_dir_all(&d);
            Some(d)
        };
        h.app.session.slide_templates_dir = make("slide-templates");
        h.app.session.face_models_dir = make("face-models");
        h.app.session.ml_models_dir = make("ml-models");
        h.app.session.smart_previews_dir = make("smart-previews");
    }
    h.settle(SETTLE);
    let r = h.request("engine.execute", json!({"command": "view.compactLayout", "params": {"on": true}}), SETTLE);
    assert_eq!(r["ok"], true, "{r}");
    h.settle(SETTLE);
    h
}

fn save(dir: &std::path::Path, name: &str, image: &egui::ColorImage) {
    let [w, h] = image.size;
    let rgb: Vec<u8> = image.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
    if let Some(img) = image::RgbImage::from_raw(w as u32, h as u32, rgb) {
        let _ = std::fs::create_dir_all(dir);
        let _ = img.save(dir.join(name));
    }
}

#[test]
fn settings_look_pictures() {
    let Ok(dir) = std::env::var("SETTINGS_LOOK_DIR") else { return };
    let dir = std::path::PathBuf::from(dir);
    for (width, tag) in [(1128.0, "wide"), (700.0, "narrow")] {
        let mut h = dense([width, 682.0]);
        for (tab, _) in crate::panels::settings::TABS {
            let r = h.request("engine.execute", json!({"command": "app.settings", "params": {"tab": tab}}), SETTLE);
            assert_eq!(r["ok"], true, "{r}");
            let image = h.snapshot(SETTLE);
            save(&dir, &format!("settings-{tab}-{tag}.png"), &image);
        }
    }
}

#[test]
fn presets_manager_pictures() {
    let Ok(dir) = std::env::var("SETTINGS_LOOK_DIR") else { return };
    let dir = std::path::PathBuf::from(dir);
    let mut h = dense([1128.0, 682.0]);
    let r = h.request("engine.execute", json!({"command": "dialog.presetsManager", "params": {}}), SETTLE);
    assert_eq!(r["ok"], true, "{r}");
    h.settle(SETTLE);
    save(&dir, "presets-manager.png", &h.snapshot(SETTLE));
    let r = h.request("engine.execute", json!({"command": "dialog.profileManager", "params": {}}), SETTLE);
    assert_eq!(r["ok"], true, "{r}");
    h.settle(SETTLE);
    save(&dir, "profile-manager.png", &h.snapshot(SETTLE));
    let r = h.request("engine.execute", json!({"command": "dialog.presetsManager", "params": {}}), SETTLE);
    assert_eq!(r["ok"], true, "{r}");
    h.settle(SETTLE);
    // a group held mid-drag
    let groups: Vec<(String, egui::Rect)> = h.app.widgets.iter().filter(|(w, _)| w.contains("Group:")).map(|(w, r)| (w.clone(), *r)).collect();
    if let (Some((_, a)), Some((_, b))) = (groups.first(), groups.get(2)) {
        let (from, to) = (a.center(), b.center());
        let m = egui::Modifiers::NONE;
        let btn = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: m };
        h.app.synthetic.push(egui::Event::PointerMoved(from));
        h.app.synthetic.push(btn(from, true));
        h.step();
        h.app.synthetic.push(egui::Event::PointerMoved(from + egui::vec2(0.0, 6.0)));
        h.step();
        h.app.synthetic.push(egui::Event::PointerMoved(to));
        h.step();
        h.step();
        save(&dir, "presets-manager-drag.png", &h.snapshot(SETTLE));
        h.app.synthetic.push(btn(to, false));
        h.step();
    }
}

/// No control of a Settings card passes the card's inner right edge, on any page, wide or narrow.
#[test]
fn settings_controls_stay_inside_their_cards() {
    let mut bad: Vec<String> = Vec::new();
    for (width, tag) in [(1128.0, "wide"), (700.0, "narrow")] {
        let mut h = dense([width, 682.0]);
        // (what the app beneath registers is not the page's)
        let behind: std::collections::HashSet<String> = h.app.widgets.iter().map(|(w, _)| w.clone()).collect();
        for (tab, _) in crate::panels::settings::TABS {
            let r = h.request("engine.execute", json!({"command": "app.settings", "params": {"tab": tab}}), SETTLE);
            assert_eq!(r["ok"], true, "{r}");
            h.settle(SETTLE);
            let cards: Vec<(String, egui::Rect)> =
                h.app.widgets.iter().filter(|(w, _)| w.starts_with("settingsCard:")).map(|(w, r)| (w.clone(), *r)).collect();
            for (id, r) in h.app.widgets.iter().filter(|(w, _)| !w.starts_with("settingsCard:") && !behind.contains(w) && w != "settings:back") {
                for (cid, c) in &cards {
                    let inside = r.left() >= c.left() - 1.0 && r.left() < c.right() && r.center().y > c.top() && r.center().y < c.bottom();
                    if inside && r.right() > c.right() + 1.0 {
                        bad.push(format!("{tab}/{tag}: {id} ends {:.0} past {cid} edge {:.0}", r.right(), c.right()));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} controls pass their card:\n{}", bad.len(), bad.join("\n"));
}
