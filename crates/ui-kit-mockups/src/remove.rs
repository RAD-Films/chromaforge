//! The Remove panel. It paints its own selection and shares nothing with the masks.

use egui::{Align, Rect, Ui, pos2, vec2};

use crate::develop::{self, Model};
use crate::icons::Icon;
use crate::kit::{Kit, Log, Mark, OFF, PLAIN, Slider};
use crate::panel::Panel;
use crate::style::{State, Style, Track};

const fn size(id: &'static str, label: &'static str, min: f32, max: f32, reset: f32) -> Slider {
    Slider { id, label, min, max, reset, rest: Some(reset), decimals: 0, signed: false, log: false, track: Track::Plain }
}
const BRUSH: &[Slider] = &[
    size("removeSize", "Size", 1.0, 250.0, 20.0),
    size("removeFeather", "Feather", 0.0, 100.0, 50.0),
    size("removeOpacity", "Opacity", 0.0, 100.0, 100.0),
];
const THRESHOLD: &[Slider] = &[size("threshold", "Threshold", 0.0, 100.0, 50.0)];

pub const SHOWN: &[(&str, State)] = &[("prompt", State::Focused), ("removeFeather", State::Hover), ("selectWith:5", State::Hover)];

/// A model for the parts of the column that every tool shares, with `tool` in use.
pub fn around(tool: usize) -> Model {
    let mut m = Model::default();
    m.chosen.insert("tool", tool);
    m
}

pub fn show(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    let mut p = Panel::new(ui, s, log, SHOWN);
    let mut m = around(2);
    p.y = develop::head(&mut p.k, &mut m, pos2(p.x, p.y)) + g.step;

    // what paints, and what fills the painted area
    let r = p.whole();
    let r = Rect::from_min_size(r.min, vec2(r.width(), 2.0 * g.form_row));
    let tools: [&[Mark<'_>]; 2] = [
        &[Mark::Both(Icon::Eraser, "Remove"), Mark::Both(Icon::Bandage, "Heal"), Mark::Both(Icon::Stamp, "Clone")],
        &[Mark::Both(Icon::Sparkle, "Content-Aware"), Mark::Both(Icon::Cloud, "Generative")],
    ];
    p.k.array(r, "removeTool", &tools, Some(4), true);
    p.y = r.bottom() + g.pad;

    let quarter = g.control_w / 4.0;
    let card = p.card(None);
    p.label("Selection");
    let r = p.control(0.0, 3.0 * quarter);
    p.k.segments(r, "selection", &[Mark::Both(Icon::Plus, "New"), Mark::Text("Add"), Mark::Text("Subtract")], Some(0), true);
    p.next();
    p.label("Select with");
    let r = p.control(0.0, g.control_w);
    let r = Rect::from_min_size(r.min, vec2(r.width(), 2.0 * g.control_h));
    let ways: [&[Mark<'_>]; 2] = [
        &[Mark::Text("Brush"), Mark::Text("Object"), Mark::Text("Color"), Mark::Text("Subject")],
        &[Mark::Text("Sky"), Mark::Text("Clothing"), Mark::Text("People"), Mark::Text("Background")],
    ];
    p.k.array(r, "selectWith", &ways, Some(0), true);
    p.y = r.bottom() + g.step;
    let half = (g.control_w - g.step) / 2.0;
    let r = p.control(0.0, half);
    p.k.key(r, "undoStep", Mark::Text("Undo Step"), PLAIN);
    let r = p.control(half + g.step, half);
    p.k.key(r, "clearSelection", Mark::Text("Clear Selection"), PLAIN);
    p.next();
    p.last();
    p.end(&card);

    let card = p.card(None);
    p.values.insert("removeSize", 64.0);
    p.values.insert("removeFeather", 35.0);
    p.sliders(&[BRUSH]);
    p.end(&card);

    let card = p.card(Some(("Generative Fill", p.x + g.control_x())));
    p.label("Service");
    let r = p.control(0.0, g.control_w);
    let dim = p.k.dim();
    p.k.text(r, Align::Min, r.center().y, dim, "Northlight Images, your account");
    p.next();
    p.label("Prompt");
    let r = p.control(0.0, g.control_w);
    let r = Rect::from_min_size(r.min, vec2(r.width(), p.k.prompt_h(3.0)));
    let words = "A calm stretch of water with a soft reflection of the far shore, in the same low evening light as the rest of the photo";
    p.k.prompt(r, "prompt", words, "What should be there", PLAIN);
    p.y = r.bottom() + g.step;
    let r = p.control(0.0, g.control_w);
    p.k.text(
        Rect::from_min_size(r.min, vec2(r.width(), g.leading)),
        Align::Min,
        r.top() + (g.leading / 2.0).floor(),
        dim,
        "Leave it empty to remove what you painted.",
    );
    p.y += g.leading + g.step;
    p.label("Variations");
    let r = p.control(0.0, g.control_w);
    p.k.segments(r, "variations", &[Mark::Text("1"), Mark::Text("2"), Mark::Text("3"), Mark::Text("4")], Some(1), true);
    p.next();
    let r = p.control(0.0, half);
    p.k.key(r, "genRemove", Mark::Text("Remove"), PLAIN);
    let r = p.control(half + g.step, half);
    p.k.go(r, "generate", "Generate", PLAIN);
    p.next();
    p.last();
    p.end(&card);

    let card = p.card(None);
    p.label("Selected");
    let keys = [
        (Icon::RotateRight, "Refresh Source", OFF),
        (Icon::Reset, "Reset", PLAIN),
        (Icon::Trash, "Delete Spot", PLAIN),
        (Icon::Close, "Deselect", PLAIN),
    ];
    let w = g.control_h + g.step;
    let from = g.control_w - w * keys.len() as f32 + g.step;
    let r = p.control(0.0, from - g.pad);
    let t = p.k.body();
    p.k.text(r, Align::Min, r.center().y, t, "Generative spot 2 of 3");
    for (i, (icon, name, is)) in keys.into_iter().enumerate() {
        let r = p.control(from + w * i as f32, g.control_h);
        p.k.key(r, name, Mark::Icon(icon, name), is);
    }
    p.next();
    p.last();
    p.end(&card);

    let card = p.card(Some(("Special", p.x + g.control_x())));
    // above a slider, keys end where its track ends
    let half = (g.track_w() - g.step) / 2.0;
    p.label("Cables");
    let r = p.control(0.0, half);
    p.k.key(r, "cableRemover", Mark::Text("Detect"), PLAIN);
    let r = p.control(half + g.step, half);
    p.k.key(r, "cableBrush", Mark::Text("Brush"), PLAIN);
    p.next();
    p.label("Dust");
    let r = p.control(0.0, half);
    p.k.key(r, "findDust", Mark::Text("Remove Dust"), PLAIN);
    let r = p.control(half + g.step, half);
    let mut on = false;
    p.k.tick(r.left() + g.pad, r.center().y, "visualizeSpots", "Visualize Spots", false, &mut on, PLAIN);
    p.next();
    p.off.push("threshold");
    p.sliders(&[THRESHOLD]);
    p.end(&card);

    let bar = Rect::from_min_size(pos2(p.x, p.y), vec2(p.width(), g.footer_h));
    let mut k = Kit { s, ui: &mut *p.k.ui, log: &mut *p.k.log, shown: &[] };
    develop::foot(&mut k, &mut m, bar);
    bar.bottom()
}
