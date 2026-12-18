//! A screen nobody touches asks for no more frames: once the work is done, Develop and the grid, in Classic and
//! Compact, request no repaint (a photographer edits for hours; an idle window must not redraw).

use serde_json::json;

use crate::headless::Headless;
use crate::tests_classic::{T, demo, run};
use crate::{LccApp, Services};

/// What a settled screen draws over ten simulated seconds, after one pass that lets one-shot timers finish: the
/// frames asked for by anything but the idle memory trim, and who asked. The trim (`render.rs`) waits for the
/// graphics card to be free of every job in the process, so while other tests run work on it, it asks again, and
/// that wait is the card's, not the screen's.
fn idle_window(h: &mut Headless) -> (u64, serde_json::Value) {
    let _ = h.idle(10.0);
    let r = h.idle(10.0);
    let causes = r["result"]["causes"].clone();
    let own: u64 = causes
        .as_array()
        .map(|all| all.iter().filter(|c| !c["cause"].as_str().unwrap_or("").contains("render.rs")).map(|c| c["count"].as_u64().unwrap_or(0)).sum())
        .unwrap_or(u64::MAX);
    (own, causes)
}

#[test]
fn a_settled_develop_and_grid_request_no_repaint() {
    let app = LccApp::new(lcc_engine::Session::with_demo(), Services { png: None, ..Default::default() });
    let mut h = Headless::new(app, [1400.0, 1000.0], 1.0);
    h.settle(std::time::Duration::from_secs(120));
    for compact in [false, true] {
        run(&mut h, "view.compactLayout", json!({"on": compact}));
        for (name, set) in [
            ("grid", json!({"module": "library", "view": "photoGrid", "right": "none"})),
            ("develop", json!({"module": "develop", "view": "detail", "right": "edit", "openSections": ["light"]})),
        ] {
            let r = h.request("ui.set", set, T);
            assert_eq!(r["ok"], true, "{r}");
            let (frames, causes) = idle_window(&mut h);
            assert_eq!(frames, 0, "{name} (compact {compact}) still asked for {frames} repaints in ten idle seconds; asked by {causes}");
        }
    }
}

/// The press of `shortcut` ("Cmd+Shift+C", "D") as `ui.key` takes it.
fn press(h: &mut Headless, shortcut: &str) {
    let mut p = serde_json::Map::new();
    let mut parts: Vec<&str> = shortcut.split('+').collect();
    let key = parts.pop().unwrap_or_default();
    p.insert("key".into(), json!(key));
    for m in parts {
        match m {
            "Cmd" | "Ctrl" => p.insert("cmd".into(), json!(true)),
            "Shift" => p.insert("shift".into(), json!(true)),
            "Alt" => p.insert("alt".into(), json!(true)),
            other => panic!("modifier {other}"),
        };
    }
    let r = h.request("ui.key", serde_json::Value::Object(p), T);
    assert_eq!(r["ok"], true, "{shortcut}: {r}");
    h.settle(std::time::Duration::from_secs(60));
}

/// The shortcut the menus list for command `id`.
fn shortcut_of(h: &Headless, id: &str) -> String {
    fn find(nodes: &[crate::menubar::MenuNode], id: &str) -> Option<String> {
        nodes.iter().find_map(|n| match n {
            crate::menubar::MenuNode::Item { id: i, shortcut, .. } if i == id => shortcut.clone(),
            crate::menubar::MenuNode::Submenu { children, .. } => find(children, id),
            _ => None,
        })
    }
    crate::menubar::menu_bar(&h.app).iter().find_map(|(_, items)| find(items, id)).unwrap_or_else(|| panic!("{id} has no shortcut in the menus"))
}

/// The menu items' keys work with every menu closed (the bar builds an item list only while its menu is open),
/// and an opened menu lists the current items.
#[test]
fn menu_shortcuts_work_with_every_menu_closed_and_an_opened_menu_lists_its_items() {
    let mut h = demo();
    let id = h.app.session.catalog.photos().next().map(|p| p.id.0).unwrap_or_default();
    run(&mut h, "library.select", json!({"ids": [id]}));
    h.settle(std::time::Duration::from_secs(60));
    // Develop and back: the module keys
    let key = shortcut_of(&h, "module.develop");
    press(&mut h, &key);
    assert_eq!(h.app.ui.module, crate::module::ModuleId::Develop, "the Develop key");
    let key = shortcut_of(&h, "module.library");
    press(&mut h, &key);
    assert_eq!(h.app.ui.module, crate::module::ModuleId::Library, "the Library key");
    // an edit and its undo key
    let mut d = (*h.app.session.catalog.photo(lcc_catalog::PhotoId(id)).unwrap().develop).clone();
    d.light.exposure = 0.7;
    h.app.session.set_develop(lcc_catalog::PhotoId(id), d, "T").unwrap();
    let undo = h.app.session.undo.len();
    let key = shortcut_of(&h, "edit.undo");
    press(&mut h, &key);
    assert!(h.app.session.undo.len() < undo, "the Undo key undid the edit");
    // the Copy Settings dialog key
    let key = shortcut_of(&h, "dialog.copySettings");
    press(&mut h, &key);
    assert!(h.app.ui.dialog.is_some(), "the Copy Settings key opened its dialog");
    h.request("ui.dialog.cancel", json!({}), T);
    h.settle(std::time::Duration::from_secs(60));
    assert!(h.app.ui.dialog.is_none(), "the dialog is closed");
    // an opened menu lists its items, as the tree has them
    for title in ["Edit", "View", "Help"] {
        let r = h.request("ui.clickWidget", json!({"id": format!("menu:{title}")}), T);
        assert_eq!(r["ok"], true, "{title}: {r}");
        h.settle(std::time::Duration::from_secs(60));
        assert!(h.app.widgets.iter().any(|(w, _)| w == "menu-level:1"), "{title} is open");
        let text = h.painted_text();
        let tree = crate::menubar::menu_bar(&h.app);
        let items = tree.iter().find(|(t, _)| t == title).map(|(_, i)| i.clone()).unwrap_or_default();
        let labels: Vec<String> =
            items.iter().filter_map(|n| if let crate::menubar::MenuNode::Item { label, .. } = n { Some(label.clone()) } else { None }).collect();
        assert!(!labels.is_empty(), "{title} has items");
        for label in labels.iter().take(4) {
            // (an item is painted with room for its tick, and a live label such as "Undo: Exposure" may be shorter)
            let name = crate::i18n::tr(label.split(':').next().unwrap_or(label)).to_string();
            assert!(text.iter().any(|t| t.trim() == name.trim()), "{title} lists {label}: {text:?}");
        }
        press(&mut h, "Escape");
    }
}
