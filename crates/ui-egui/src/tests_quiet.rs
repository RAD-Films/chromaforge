//! A screen nobody touches asks for no more frames: once the work is done, Develop and the grid, in Classic and
//! Compact, request no repaint (a photographer edits for hours; an idle window must not redraw).

use serde_json::json;

use crate::headless::Headless;
use crate::tests_classic::{T, run};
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
