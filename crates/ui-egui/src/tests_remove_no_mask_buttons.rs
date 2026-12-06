//! The Remove panel acts only on what the user paints there: it offers no button that fills or generates
//! into a mask, since masks are shown and managed in the Masking panel.

use std::time::Duration;

use serde_json::json;

use crate::headless::Headless;
use crate::{LccApp, Services};

const T: Duration = Duration::from_secs(20);

fn exec(h: &mut Headless, command: &str, params: serde_json::Value) {
    let r = h.request("engine.execute", json!({"command": command, "params": params}), T);
    assert_eq!(r["ok"], true, "{command}: {r}");
}

#[test]
fn the_remove_panel_shows_no_mask_buttons_while_a_mask_is_selected() {
    let app = LccApp::new(lcc_engine::Session::with_demo(), Services { png: None, ..Default::default() });
    let mut h = Headless::new(app, [1200.0, 1000.0], 1.0);
    let r = h.request("ui.set", json!({"view": "detail", "moduleBar": false}), T);
    assert_eq!(r["ok"], true, "{r}");
    exec(&mut h, "mask.add", json!({"kind": "radial", "center": [0.5, 0.5]}));
    exec(&mut h, "panel.remove", json!({}));
    h.step();
    h.step();
    assert!(h.app.session.active_mask.is_some(), "a mask is selected");
    let ids: Vec<&String> = h.app.widgets.iter().map(|(id, _)| id).collect();
    assert!(ids.iter().all(|id| !id.contains("spotFromMask")), "{ids:?}");
}
