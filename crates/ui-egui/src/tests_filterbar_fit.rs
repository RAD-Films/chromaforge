//! The Library filter bar in the new look: at 1920 and 1440 wide its controls take as many rows as they need, so no
//! field is cut, narrower than its text, or drawn over its neighbour.

use std::time::Duration;

use crate::headless::Headless;
use crate::{LccApp, Services};

const T: Duration = Duration::from_secs(60);

#[test]
fn filter_bar_fields_never_overlap_or_leave_the_bar() {
    for size in [[1920.0, 1080.0], [1440.0, 900.0], [2560.0, 1552.0]] {
        let mut app = LccApp::new(lcc_engine::Session::with_demo(), Services { png: None, ..Default::default() });
        app.ui.view = crate::state::ViewMode::PhotoGrid;
        app.ui.settings.compact_layout = true;
        let mut h = Headless::new(app, size, 1.0);
        h.settle(T);
        let widget = |h: &Headless, id: &str| h.app.widgets.iter().find(|(w, _)| w == id).map(|(_, r)| *r);
        let bar = widget(&h, "filterbar").expect("the filter bar is drawn");
        let ids = [
            "dropdown:filter-camera",
            "dropdown:filter-lens",
            "dropdown:filter-keyword",
            "dropdown:filter-faces",
            "button:filterColumns",
            "button:filterSave",
            "button:filterClear",
            "button:filterPresets",
        ];
        let rects: Vec<(&str, egui::Rect)> = ids.iter().map(|id| (*id, widget(&h, id).unwrap_or_else(|| panic!("{id} at {size:?}")))).collect();
        for (id, r) in &rects {
            assert!(r.left() >= bar.left() - 0.5 && r.right() <= bar.right() + 0.5, "{id} leaves the bar at {size:?}: {r:?} in {bar:?}");
            let min = if id.starts_with("dropdown") || id.contains("Save") || id.contains("Clear") || id.contains("Presets") { 100.0 } else { 20.0 };
            assert!(r.width() >= min, "{id} is {} wide at {size:?}", r.width());
        }
        for (i, (a, ra)) in rects.iter().enumerate() {
            for (b, rb) in &rects[i + 1..] {
                assert!(!ra.shrink(1.0).intersects(rb.shrink(1.0)), "{a} and {b} overlap at {size:?}: {ra:?} {rb:?}");
            }
        }
    }
}
