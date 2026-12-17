//! Variations of the fader cap, the camera wheel and the colour window.

use egui::{Color32, CornerRadius, Painter, Rect, pos2, vec2};

use crate::paint::{Grip, block, face, gain, plate};
use crate::style::{Face, Kind, State, Style};

/// `c` at the same hue, as light as `peak`.
fn vivid(c: Color32, peak: f32) -> Color32 {
    gain(c, peak / f32::from(c.r().max(c.g()).max(c.b()).max(1)))
}

fn coloured(c: Color32) -> bool {
    c.r().max(c.g()).max(c.b()) - c.r().min(c.g()).min(c.b()) > 24
}

/// `f` at `share` of its light, outline and shadow kept.
fn toned(f: &Face, share: f32) -> Face {
    Face { top: gain(f.top, share), bottom: gain(f.bottom, share), lit: if f.lit.a() > 0 { gain(f.lit, share) } else { f.lit }, ..*f }
}

/// Draws `kind` in `r`. `f` is the handle's face in its present state.
pub fn draw(p: &Painter, s: &Style, kind: Kind, r: Rect, f: &Face, grip: Grip) {
    let line = s.grid.line;
    let mid = r.center();
    let small = CornerRadius::same(2);
    let dark = if f.edge.a() > 0 { f.edge } else { gain(f.bottom, 0.2) };
    let body = if f.edge.a() > 0 { r.shrink(line) } else { r };
    let at_rest = grip.state == State::Normal && !grip.moved;
    let off = grip.state == State::Disabled;
    // a column `w` wide whose centre is `dx` from the value
    let column = |dx: f32, w: f32, top: f32, bottom: f32| Rect::from_min_max(pos2(mid.x + dx - w / 2.0, top), pos2(mid.x + dx + w / 2.0, bottom));
    let column_of = |dx: f32, w: f32| column(dx, w, body.top(), body.bottom());
    // dark bodies answer the pointer too
    let low = toned(
        f,
        match grip.state {
            State::Hover => 0.46,
            State::Pressed => 0.56,
            State::Disabled => 0.62,
            // the resting face is already darker
            _ if at_rest => 0.5,
            _ => 0.38,
        },
    );
    let mark = if off {
        gain(f.top, 1.5)
    } else if at_rest {
        Color32::from_gray(0x86)
    } else {
        Color32::WHITE
    };
    // how light the track's colour is shown: it answers the pointer as the neutral handles do
    let peak = match grip.state {
        State::Hover => 232.0,
        State::Pressed => 255.0,
        State::Disabled => 64.0,
        _ if at_rest => 104.0,
        _ => 200.0,
    };
    // a grey track's pane stays darker than the frame or the line that goes with it
    let pane = vivid(grip.colour, if coloured(grip.colour) || off { peak } else { peak * 0.72 });
    match kind {
        Kind::DarkCap => {
            p.add(face(p, r, small, &low));
            p.add(block(p, column_of(0.0, line), mark));
        }
        Kind::RidgeCap => {
            p.add(face(p, r, small, f));
            let right = Rect::from_min_max(pos2(mid.x, body.top()), body.max);
            p.add(plate(p, right, CornerRadius { ne: 1, se: 1, nw: 0, sw: 0 }, gain(f.bottom, 0.62), gain(f.bottom, 0.4)));
            p.add(block(p, column_of(0.0, line), if off { f.lit } else { gain(f.top, 1.3) }));
        }
        Kind::BeamCap => {
            let end = (r.height() - 6.0) / 2.0;
            p.add(block(p, column(0.0, 3.0 * line, r.top() + end - line, r.bottom() - end + line), dark));
            for part in [r.with_max_y(r.top() + end), r.with_min_y(r.bottom() - end)] {
                p.add(face(p, part, small, f));
            }
            p.add(block(p, column(0.0, line, r.top() + end - line, r.bottom() - end + line), gain(f.top, 1.3)));
        }
        Kind::StripeCap => {
            p.add(face(p, r, small, f));
            let stripe = if !coloured(grip.colour) || off { s.cap_index } else { vivid(grip.colour, if at_rest { 72.0 } else { 190.0 }) };
            let stripe = if off || stripe.a() == 0 { dark } else { stripe };
            p.add(block(p, column_of(0.0, 3.0 * line), stripe));
        }
        Kind::BoldWheel => {
            p.add(face(p, r, small, &toned(f, 0.6)));
            for x in [-2.0, 2.0] {
                p.add(block(p, column_of(x * line, line), dark));
            }
            p.add(plate(p, column_of(0.0, 3.0 * line), CornerRadius::ZERO, gain(f.top, 1.25), gain(f.bottom, 1.25)));
        }
        Kind::UprightWheel => {
            p.add(face(p, r, small, &Face { lit: Color32::TRANSPARENT, ..toned(f, 0.75) }));
            let ribs = ((body.height() + line) / (3.0 * line)).floor() as i32;
            for i in 0..ribs {
                let y = body.top() + 3.0 * line * i as f32;
                // ribs lose light towards the top and bottom of the wheel
                let away = ((y + line - mid.y) / (body.height() / 2.0)).abs();
                let rib = Rect::from_min_size(pos2(body.left(), y), vec2(body.width(), 2.0 * line));
                p.add(block(p, rib.intersect(body), gain(f.top, 0.85 - 0.4 * away * away)));
                let groove = Rect::from_min_size(pos2(body.left(), y + 2.0 * line), vec2(body.width(), line)).intersect(body);
                p.add(block(p, groove, dark));
            }
            p.add(block(p, column_of(0.0, line), mark));
        }
        Kind::Drum => {
            p.add(face(p, r, small, f));
            let steps = (body.width() * 2.0) as i32;
            let w = body.width() / steps.max(1) as f32;
            for i in 0..steps {
                let t = (i as f32 + 0.5) / steps as f32 * 2.0 - 1.0;
                let light = 0.28 + 0.62 * (1.0 - t * t).powf(1.5);
                let strip = Rect::from_min_size(pos2(body.left() + w * i as f32, body.top()), vec2(w, body.height()));
                p.add(plate(p, strip, CornerRadius::ZERO, gain(f.top, light), gain(f.bottom, light)));
            }
            p.add(block(p, column_of(0.0, line), if off { f.lit } else { gain(f.top, 1.35) }));
        }
        Kind::HalfWheel => {
            // the wheel looks out from under the track; its mark crosses the track, which stays in view
            let wheel = r.with_min_y(mid.y + 2.0 * line);
            p.add(face(p, wheel, small, &toned(f, 0.8)));
            for x in [-2.0, 2.0] {
                p.add(block(p, column(x * line, line, wheel.top() + line, wheel.bottom() - line), dark));
            }
            p.add(block(p, column(0.0, 3.0 * line, r.top(), wheel.top() + line), dark));
            p.add(block(p, column(0.0, line, r.top() + line, wheel.bottom() - line), mark));
        }
        Kind::SlimWindow => {
            p.add(face(p, r, small, f));
            let hole = body.shrink(line);
            p.add(plate(p, hole, CornerRadius::ZERO, pane, gain(pane, 0.82)));
            // two ticks point at the value from the pane's ends
            for (top, bottom) in [(body.top(), hole.top() + 3.0 * line), (hole.bottom() - 3.0 * line, body.bottom())] {
                p.add(block(p, column(0.0, line, top, bottom), dark));
            }
        }
        Kind::ColourCap => {
            let skin = Face { top: gain(pane, 0.95), bottom: gain(pane, 0.6), lit: gain(pane, 1.25), ..*f };
            p.add(face(p, r, small, &skin));
            p.add(block(p, column_of(0.0, line), mark));
        }
        Kind::ColourFlag => {
            let chip = r.with_max_y(mid.y - 2.0 * line);
            p.add(block(p, column(0.0, 3.0 * line, chip.bottom() - line, r.bottom()), dark));
            p.add(block(p, column(0.0, line, chip.bottom() - line, r.bottom() - line), gain(f.top, 1.2)));
            p.add(face(p, chip, small, &Face { top: pane, bottom: gain(pane, 0.8), lit: gain(pane, 1.2), ..*f }));
        }
        Kind::Shutter => {
            p.add(face(p, r, small, &low));
            if at_rest || off {
                // closed: one dark slit where the value is
                p.add(block(p, column_of(0.0, line), dark));
            } else {
                let hole = body.shrink(2.0 * line);
                p.add(block(p, hole.expand(line), dark));
                p.add(block(p, hole, pane));
            }
        }
    }
}
