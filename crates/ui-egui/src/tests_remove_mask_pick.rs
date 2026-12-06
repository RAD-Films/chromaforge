//! The Remove panel's "Area from mask": nothing is picked when a photo opens, a mask selected in Masking is not
//! used until it is picked here, the buttons name the mask, and a removed mask clears the pick.

use std::time::Duration;

use serde_json::json;

use crate::headless::Headless;
use crate::{LccApp, Services};

const T: Duration = Duration::from_secs(20);

fn remove_panel() -> Headless {
    let app = LccApp::new(lcc_engine::Session::with_demo(), Services { png: None, ..Default::default() });
    let mut h = Headless::new(app, [1200.0, 1000.0], 1.0);
    let r = h.request("ui.set", json!({"view": "detail", "moduleBar": false}), T);
    assert_eq!(r["ok"], true, "{r}");
    h
}

fn exec(h: &mut Headless, command: &str, params: serde_json::Value) -> serde_json::Value {
    let r = h.request("engine.execute", json!({"command": command, "params": params}), T);
    assert_eq!(r["ok"], true, "{command}: {r}");
    r["result"].clone()
}

fn buttons(h: &Headless) -> usize {
    h.app.widgets.iter().filter(|(id, _)| id.contains("spotFromMask")).count()
}

#[test]
fn the_picker_starts_empty_and_a_mask_selected_in_masking_is_not_used_until_picked() {
    let mut h = remove_panel();
    exec(&mut h, "mask.add", json!({"kind": "radial", "center": [0.5, 0.5]}));
    assert!(h.app.session.active_mask.is_some(), "a mask is selected in Masking");
    exec(&mut h, "panel.remove", json!({}));
    h.step();
    h.step();
    assert!(h.app.ui.remove_mask_pick.is_none());
    assert_eq!(buttons(&h), 0, "no buttons before a mask is picked here");
}

#[test]
fn the_buttons_name_the_picked_mask_and_a_removed_mask_clears_the_pick() {
    let mut h = remove_panel();
    exec(&mut h, "mask.add", json!({"kind": "radial", "center": [0.5, 0.5]}));
    let photo = h.app.session.active().unwrap();
    let d = h.app.session.develop_of(photo).unwrap();
    let (i, m) = (0, &d.masks[0]);
    let name = crate::panels::right::remove_mask_label(m, i);
    let (fill, generate) = crate::panels::right::remove_mask_buttons(&name);
    assert!(fill.contains(&name) && generate.contains(&name), "{fill} / {generate}");
    exec(&mut h, "panel.remove", json!({}));
    h.app.ui.remove_mask_pick = Some((photo, m.id));
    h.step();
    h.step();
    assert_eq!(buttons(&h), 2, "both buttons show once a mask is picked");
    exec(&mut h, "mask.delete", json!({"id": m.id}));
    h.step();
    h.step();
    assert!(h.app.ui.remove_mask_pick.is_none(), "the pick goes with its mask");
    assert_eq!(buttons(&h), 0);
}
