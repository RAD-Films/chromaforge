//! The new look's Masks, mask brush and Remove panels: the same controls as Classic's, on the look's cards. These
//! check that what a click does has not moved: the kinds arm a mask, the brush keeps separate values for painting and
//! erasing, the Remove tools arm their tool, and New stays latched.

use serde_json::json;

use crate::headless::Headless;
use crate::tests_classic::{T, run};
use crate::{LccApp, Services};

fn compact(right: &str) -> Headless {
    let app = LccApp::new(lcc_engine::Session::with_demo(), Services { png: None, ..Default::default() });
    let mut h = Headless::new(app, [1500.0, 1000.0], 1.0);
    h.settle(std::time::Duration::from_secs(120));
    assert_eq!(h.request("ui.set", json!({"view": "detail", "right": right, "rightWidth": 450.0}), T)["ok"], true);
    run(&mut h, "view.compactLayout", json!({"on": true}));
    redraw(&mut h);
    h
}

fn redraw(h: &mut Headless) {
    for _ in 0..3 {
        h.step();
    }
}

fn rect(h: &Headless, id: &str) -> egui::Rect {
    h.app.widgets.iter().find(|(w, _)| w == id).map(|(_, r)| *r).unwrap_or_else(|| panic!("no widget {id}"))
}

fn has(h: &Headless, id: &str) -> bool {
    h.app.widgets.iter().any(|(w, _)| w == id)
}

fn click(h: &mut Headless, id: &str) {
    let r = h.request("ui.clickWidget", json!({"id": id}), T);
    assert_eq!(r["ok"], true, "{id}: {r}");
    redraw(h);
}

#[test]
fn the_mask_kinds_stand_in_three_columns_and_arm_a_mask() {
    let mut h = compact("masking");
    let (object, describe, subject, sky) =
        (rect(&h, "maskNew:object"), rect(&h, "maskNew:prompt"), rect(&h, "maskNew:subject"), rect(&h, "maskNew:sky"));
    // three to a row, the next kind on the row below
    assert!((object.top() - describe.top()).abs() < 0.5 && (describe.top() - subject.top()).abs() < 0.5);
    assert!(sky.top() > object.top() + 10.0 && (sky.left() - object.left()).abs() < 1.5);
    // the label stays inside its key
    assert!(object.contains_rect(rect(&h, "maskNewLabel:object")));
    // a click arms the tool; nothing is made until the photo is clicked
    let masks = |h: &Headless| h.app.session.develop_of(h.app.session.active().unwrap()).unwrap().masks.len();
    let before = masks(&h);
    click(&mut h, "maskNew:linear");
    assert_eq!(h.app.ui.tool, "linear");
    assert_eq!(masks(&h), before);
    // a second click puts it away
    click(&mut h, "maskNew:linear");
    assert_eq!(h.app.ui.tool, "");
}

#[test]
fn the_masks_card_lists_the_mask_with_its_eye_and_the_action_row() {
    let mut h = compact("masking");
    run(&mut h, "mask.add", json!({"kind": "linear"}));
    run(&mut h, "mask.addComponent", json!({"kind": "brush", "op": "subtract"}));
    redraw(&mut h);
    let id = h.app.session.active_mask.expect("the new mask is chosen");
    assert!(has(&h, &format!("mask:{id}")) && has(&h, &format!("maskVisible:{id}")) && has(&h, "component:1"));
    for key in ["button:maskNew", "button:maskAddComp", "button:maskSubComp", "button:maskIntComp", "button:maskInvert", "maskOverlay"] {
        assert!(has(&h, key), "{key}");
    }
    // the eye turns the effect off and on
    click(&mut h, &format!("maskVisible:{id}"));
    let develop = h.app.session.develop_of(h.app.session.active().unwrap()).unwrap();
    assert!(!develop.masks.iter().find(|m| m.id == id).unwrap().visible);
    click(&mut h, &format!("maskVisible:{id}"));
    // Invert turns the mask over
    let was = h.app.session.develop_of(h.app.session.active().unwrap()).unwrap().masks.iter().find(|m| m.id == id).unwrap().invert;
    click(&mut h, "button:maskInvert");
    let now = h.app.session.develop_of(h.app.session.active().unwrap()).unwrap().masks.iter().find(|m| m.id == id).unwrap().invert;
    assert_ne!(was, now);
}

#[test]
fn the_brush_shows_paint_and_erase_side_by_side_with_values_of_their_own() {
    let mut h = compact("masking");
    click(&mut h, "maskNew:brush");
    assert_eq!(h.app.ui.tool, "brush");
    let (paint, erase) = (rect(&h, "button:brushAdd"), rect(&h, "button:brushErase"));
    assert!((paint.top() - erase.top()).abs() < 0.5 && paint.right() < erase.left());
    assert!(has(&h, "button:brushA") && has(&h, "button:brushDone"));
    // each side keeps its own value; choosing the other side changes which one the shared Density edits
    let mut p = h.app.ui.brush_set(false);
    p.size = 61.0;
    h.app.ui.set_brush_set(false, p);
    let mut e = h.app.ui.brush_set(true);
    e.size = 23.0;
    h.app.ui.set_brush_set(true, e);
    click(&mut h, "button:brushErase");
    assert!(h.app.ui.brush_erase);
    assert_eq!((h.app.ui.brush_set(false).size, h.app.ui.brush_set(true).size), (61.0, 23.0));
    click(&mut h, "button:brushAdd");
    assert!(!h.app.ui.brush_erase);
    assert_eq!((h.app.ui.brush_set(false).size, h.app.ui.brush_set(true).size), (61.0, 23.0));
    // Done puts the brush away
    click(&mut h, "button:brushDone");
    assert_eq!(h.app.ui.tool, "");
}

#[test]
fn remove_has_heal_and_clone_beside_remove_and_each_key_arms_its_tool() {
    let mut h = compact("remove");
    let keys = ["remove", "heal", "clone", "fill", "generate"];
    let rects: Vec<egui::Rect> = keys.iter().map(|k| rect(&h, &format!("button:removeMode-{k}"))).collect();
    // Remove, Heal and Clone on the first row, Content-Aware and Generative under them
    assert!((rects[0].top() - rects[2].top()).abs() < 0.5 && rects[3].top() > rects[0].top() + 10.0 && (rects[3].top() - rects[4].top()).abs() < 0.5);
    for key in keys {
        click(&mut h, &format!("button:removeMode-{key}"));
        assert_eq!(h.app.ui.tool, key, "{key}");
    }
    // New is latched while no selection is being refined, and Add or Subtract take over
    click(&mut h, "button:removeMode-remove");
    assert!(!h.app.ui.remove_sel_refine);
    click(&mut h, "button:removeSelAdd");
    assert!(h.app.ui.remove_sel_refine && !h.app.ui.remove_sel_subtract);
    click(&mut h, "button:removeSelSubtract");
    assert!(h.app.ui.remove_sel_refine && h.app.ui.remove_sel_subtract);
    click(&mut h, "button:removeNew");
    assert!(!h.app.ui.remove_sel_refine && !h.app.ui.remove_sel_subtract);
}

#[test]
fn classic_masks_keep_their_tiles() {
    let app = LccApp::new(lcc_engine::Session::with_demo(), Services { png: None, ..Default::default() });
    let mut h = Headless::new(app, [1500.0, 1000.0], 1.0);
    h.settle(std::time::Duration::from_secs(120));
    h.request("ui.set", json!({"view": "detail", "right": "masking", "rightWidth": 450.0}), T);
    redraw(&mut h);
    assert!(has(&h, "maskNew:object") && !has(&h, "button:maskNew"));
}
