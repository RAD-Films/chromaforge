//! The Compact bottom bar's own controls (ported from OneSlips): the Auto Sync switch at its right
//! end. Classic keeps its bar as it was.

use serde_json::json;

use crate::headless::Headless;
use crate::tests_classic::{T, run};
use crate::{LccApp, Services};

fn library(view: &str, compact: bool, size: [f32; 2]) -> Headless {
    let app = LccApp::new(lcc_engine::Session::with_demo(), Services { png: None, ..Default::default() });
    let mut h = Headless::new(app, size, 1.0);
    h.settle(std::time::Duration::from_secs(120));
    run(&mut h, "view.compactLayout", json!({"on": compact}));
    // (the sliders panel carries its own Auto Sync switch, so the bar's waits for it to close)
    let r = h.request("ui.set", json!({"view": view, "right": "none"}), T);
    assert_eq!(r["ok"], true, "{r}");
    h.step();
    h.step();
    h
}

fn has(h: &Headless, id: &str) -> bool {
    h.app.widgets.iter().any(|(w, _)| w == id)
}

fn click(h: &mut Headless, id: &str) {
    let r = h.request("ui.clickWidget", json!({"id": id}), T);
    assert_eq!(r["ok"], true, "{id}: {r}");
    h.step();
    h.step();
}

/// Compact: the bottom bar carries an Auto Sync switch in the grid and in Detail; a click turns
/// Auto Sync on and off, the same switch as Edit ▸ Auto Sync.
#[test]
fn the_compact_bottom_bar_auto_sync_switch_turns_it_on_and_off() {
    for view in ["photoGrid", "detail"] {
        let mut h = library(view, true, [1400.0, 900.0]);
        assert!(!h.app.session.auto_sync);
        assert!(has(&h, "toggle:autoSync"), "{view}: the switch is on the bar");
        click(&mut h, "toggle:autoSync");
        assert!(h.app.session.auto_sync, "{view}: on");
        click(&mut h, "toggle:autoSync");
        assert!(!h.app.session.auto_sync, "{view}: off again");
    }
}

/// The new look's switch always carries its name beside the switch itself.
#[test]
fn the_auto_sync_switch_shows_its_name_beside_the_switch() {
    let bare = 28.0;
    for view in ["photoGrid", "detail"] {
        let h = library(view, true, [1600.0, 1000.0]);
        let r = h.app.widgets.iter().find(|(w, _)| w == "toggle:autoSync").map(|(_, r)| *r).expect("the switch");
        assert!(r.width() > bare + 30.0, "{view}: the switch has its name ({r:?})");
        assert!(h.painted_text().iter().any(|s| s == "Auto Sync"), "{view}: its name is painted");
    }
}

/// Classic keeps its bottom bar: Auto Sync stays under the Edit panel only.
#[test]
fn the_classic_bottom_bar_has_no_auto_sync_switch() {
    let h = library("photoGrid", false, [1400.0, 900.0]);
    assert!(!has(&h, "toggle:autoSync"));
}

/// In Develop the toolbar's Auto Sync switch is hidden while the sliders panel is open.
#[test]
fn the_toolbar_switch_goes_while_the_develop_sliders_are_open() {
    let mut h = library("detail", true, [1600.0, 1000.0]);
    assert!(has(&h, "toggle:autoSync"), "no sliders panel: the bar carries it");
    let r = h.request("ui.set", json!({"view": "detail", "right": "edit"}), T);
    assert_eq!(r["ok"], true, "{r}");
    h.step();
    h.step();
    assert!(!has(&h, "toggle:autoSync"), "sliders open: the panel's own switch is the one");
}
