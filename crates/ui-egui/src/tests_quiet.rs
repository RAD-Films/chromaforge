//! A screen nobody touches asks for no more frames: once the work is done, Develop and the grid, in Classic and
//! Compact, request no repaint (a photographer edits for hours; an idle window must not redraw).

use serde_json::json;

use crate::headless::Headless;
use crate::tests_classic::{T, run};
use crate::{LccApp, Services};

/// Frames a settled screen draws over ten simulated seconds, after one pass that lets one-shot timers (the
/// idle memory trim, the face pump) finish.
fn idle_frames(h: &mut Headless) -> u64 {
    let _ = h.idle(10.0);
    h.idle(10.0)["result"]["frames"].as_u64().unwrap_or(u64::MAX)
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
            let frames = idle_frames(&mut h);
            assert_eq!(frames, 0, "{name} (compact {compact}) still drew {frames} frames in ten idle seconds");
        }
    }
}
