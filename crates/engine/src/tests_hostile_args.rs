//! Hostile arguments to the develop and mask commands (what MCP, the control channel and the CLI forward
//! unchecked) are errors that change nothing: no panic, no edit, and no other mask or photo acted on in
//! their place (a mask id of 2^32 + k used to alias mask k).

use serde_json::{Value, json};

use crate::Session;

fn state(s: &Session) -> (Value, Option<u32>) {
    let id = s.active().unwrap();
    (serde_json::to_value(&*s.develop_of(id).unwrap()).unwrap(), s.active_mask)
}

#[test]
fn hostile_develop_and_mask_arguments_error_and_change_nothing() {
    let mut s = Session::with_demo();
    s.execute("mask.add", &json!({"kind": "radial"})).unwrap();
    s.execute("mask.add", &json!({"kind": "radial"})).unwrap();
    s.execute("mask.select", &json!({"id": 2})).unwrap();
    let before = state(&s);
    let mut table: Vec<(&str, Value)> = vec![
        ("develop.set", json!({"values": {"light.exposure": "1"}})),
        ("develop.set", json!({"values": {"light.exposure": null}})),
        ("develop.set", json!({"values": {"light.exposure": [1]}})),
        ("develop.set", json!({"values": {"no.such": 1}})),
        ("develop.set", json!({"values": []})),
        ("develop.set", json!({"control": "light.exposure", "value": "high"})),
        ("develop.set", json!({"control": 7, "value": 1})),
        ("develop.set", json!(null)),
    ];
    // Ids that are not a mask: out of u32 range (aliasing mask 1 or 2), negative, fractional, text, list.
    for bad in [json!(4_294_967_297u64), json!(4_294_967_298u64), json!(-1), json!(1.5), json!("1"), json!([1]), json!(true)] {
        table.push(("mask.select", json!({"id": bad})));
        table.push(("mask.delete", json!({"id": bad})));
        table.push(("mask.rename", json!({"id": bad, "name": "x"})));
        table.push(("mask.invert", json!({"id": bad})));
        table.push(("mask.visible", json!({"id": bad, "visible": false})));
        table.push(("mask.move", json!({"id": bad, "to": 0})));
        table.push(("mask.adjust", json!({"id": bad, "values": {"light.exposure": 1.0}})));
        table.push(("mask.brushStroke", json!({"id": bad, "points": [[0.1, 0.1], [0.2, 0.2]]})));
    }
    for (cmd, params) in &table {
        let e = s.execute(cmd, params).err().unwrap_or_else(|| panic!("{cmd} {params} must be refused"));
        assert!(!e.to_string().is_empty(), "{cmd} {params}: empty error");
        assert_eq!(state(&s), before, "{cmd} {params} changed the session");
    }
    // Out-of-range numbers are clamped to the control's range, never stored as given.
    for v in [1e308, -1e308, 1e19] {
        s.execute("develop.set", &json!({"values": {"light.exposure": v}})).unwrap();
        let ev = s.develop_of(s.active().unwrap()).unwrap().light.exposure;
        assert!((-5.0..=5.0).contains(&ev), "{v} stored as {ev}");
    }
}

/// A luminance or depth range made or updated with numbers outside 0..1 keeps its ends and feathers
/// inside the range: the render and the handles never see 5 or -3.
#[test]
fn range_masks_keep_their_ends_and_feathers_inside_zero_to_one() {
    use lcc_develop::MaskShape;
    let mut s = Session::with_demo();
    s.execute("mask.add", &json!({"kind": "luminanceRange", "lo": 5.0, "hi": -3.0, "loFeather": 9.0, "hiFeather": -1.0})).unwrap();
    let shape = |s: &Session| s.develop_of(s.active().unwrap()).unwrap().masks[0].components[0].shape.clone();
    let MaskShape::LuminanceRange { lo, hi, lo_feather, hi_feather } = shape(&s) else { panic!("luminance range") };
    assert!((0.0..=1.0).contains(&lo) && (0.0..=1.0).contains(&hi) && lo <= hi, "{lo} {hi}");
    assert!((0.0..=1.0).contains(&lo_feather) && (0.0..=1.0).contains(&hi_feather));
    let wild = MaskShape::LuminanceRange { lo: -2.0, hi: 9.0, lo_feather: 7.0, hi_feather: -4.0 };
    s.execute("mask.update", &json!({"shape": wild})).unwrap();
    let MaskShape::LuminanceRange { lo, hi, lo_feather, hi_feather } = shape(&s) else { panic!("luminance range") };
    for v in [lo, hi, lo_feather, hi_feather] {
        assert!((0.0..=1.0).contains(&v), "{v}");
    }
}

/// Audit ENG-10: the commands refuse the mask or part past the limits, in plain words, instead of the catalog silently
/// cutting the newest one later.
#[test]
fn masks_and_parts_past_the_limits_are_refused_not_cut() {
    let mut s = Session::with_demo();
    for _ in 0..lcc_develop::MAX_MASKS {
        s.execute("mask.add", &json!({"kind": "radial"})).unwrap();
    }
    let before = state(&s);
    let e = s.execute("mask.add", &json!({"kind": "radial"})).unwrap_err().to_string();
    assert!(e.contains("at most"), "{e}");
    assert_eq!(state(&s), before, "nothing changed");
    s.execute("mask.deleteAll", &json!({})).unwrap();
    s.execute("mask.add", &json!({"kind": "radial"})).unwrap();
    for _ in 1..lcc_develop::MAX_MASK_COMPONENTS {
        s.execute("mask.addComponent", &json!({"op": "add", "kind": "radial"})).unwrap();
    }
    let before = state(&s);
    let e = s.execute("mask.addComponent", &json!({"op": "add", "kind": "radial"})).unwrap_err().to_string();
    assert!(e.contains("at most"), "{e}");
    assert_eq!(state(&s), before);
}

/// Audit ENG-12: a malformed `id` to mask.adjust is refused, not taken for "no mask named" (which would have set the
/// next mask's settings instead).
#[test]
fn mask_adjust_with_a_malformed_id_is_refused_and_sets_nothing() {
    let mut s = Session::with_demo();
    for id in [json!("x"), json!(-1), json!(1.5), json!(1u64 << 33)] {
        let e = s.execute("mask.adjust", &json!({"id": id, "values": {"exposure": 1.0}}));
        assert!(e.is_err(), "{id}: {e:?}");
        assert!(!s.mask_next_set && s.mask_next.exposure == 0.0, "{id}: the next mask's settings changed");
    }
}
