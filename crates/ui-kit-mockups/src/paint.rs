//! Lit surfaces, tracks, thumbs and the histogram, drawn as egui meshes on whole pixels.

use egui::{Color32, ColorImage, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Vec2, pos2, vec2};

use crate::style::{Backing, Face, State, Style, Thumb};

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

/// `c` brighter or darker by `gain`, clipped at white.
pub fn gain(c: Color32, gain: f32) -> Color32 {
    let f = |v: u8| (f32::from(v) * gain).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

/// A rounded rectangle filled top to bottom. Its edge fades over one pixel, so a rectangle on whole
/// pixels stays crisp and its corners stay smooth.
pub fn plate(p: &Painter, rect: Rect, radius: CornerRadius, top: Color32, bottom: Color32) -> Shape {
    if (top.a() == 0 && bottom.a() == 0) || !rect.is_positive() {
        return Shape::Noop;
    }
    let fade = 0.5 / p.pixels_per_point();
    let limit = rect.width().min(rect.height()) / 2.0;
    let corners = [
        (rect.left_top(), vec2(1.0, 1.0), radius.nw, 180.0f32),
        (rect.right_top(), vec2(-1.0, 1.0), radius.ne, 270.0),
        (rect.right_bottom(), vec2(-1.0, -1.0), radius.se, 0.0),
        (rect.left_bottom(), vec2(1.0, -1.0), radius.sw, 90.0),
    ];
    let at = |y: f32| mix(top, bottom, (y - rect.top()) / rect.height());
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.center(), at(rect.center().y));
    let mut ring = 0u32;
    let mut point = |at_edge: Pos2, normal: Vec2| {
        mesh.colored_vertex(at_edge - normal * fade, at(at_edge.y));
        mesh.colored_vertex(at_edge + normal * fade, Color32::TRANSPARENT);
        ring += 1;
    };
    for (corner, inward, r, start) in corners {
        let r = f32::from(r).min(limit);
        if r <= 0.0 {
            // a square corner, pushed out along both of its sides
            point(corner, -inward);
            continue;
        }
        let centre = corner + inward * r;
        let parts = (r * 1.5).ceil() as u32 + 2;
        for i in 0..=parts {
            let a = (start + 90.0 * i as f32 / parts as f32).to_radians();
            let n = vec2(a.cos(), a.sin());
            point(centre + n * r, n);
        }
    }
    for i in 0..ring {
        let (a, b) = (1 + 2 * i, 1 + 2 * ((i + 1) % ring));
        mesh.add_triangle(0, a, b);
        mesh.add_triangle(a, a + 1, b);
        mesh.add_triangle(b, a + 1, b + 1);
    }
    Shape::mesh(mesh)
}

/// A filled rectangle on whole pixels.
pub fn block(p: &Painter, rect: Rect, c: Color32) -> Shape {
    plate(p, rect, CornerRadius::ZERO, c, c)
}

fn inner(r: CornerRadius) -> CornerRadius {
    let f = |v: u8| v.saturating_sub(1);
    CornerRadius { nw: f(r.nw), ne: f(r.ne), sw: f(r.sw), se: f(r.se) }
}

/// A [`Face`]: outline, fill, the lit and shaded lines inside it and the shadow or lip under it.
pub fn face(p: &Painter, rect: Rect, radius: CornerRadius, f: &Face) -> Shape {
    let line = 1.0;
    let mut out = Vec::with_capacity(5);
    if f.under.a() > 0 {
        let r = Rect::from_min_max(
            pos2(rect.left() + f32::from(radius.sw), rect.bottom()),
            pos2(rect.right() - f32::from(radius.se), rect.bottom() + line),
        );
        out.push(block(p, r, f.under));
    }
    let (body, r) = if f.edge.a() > 0 {
        out.push(plate(p, rect, radius, f.edge, f.edge));
        (rect.shrink(line), inner(radius))
    } else {
        (rect, radius)
    };
    out.push(plate(p, body, r, f.top, f.bottom));
    if f.lit.a() > 0 {
        let top = Rect::from_min_max(pos2(body.left() + f32::from(r.nw), body.top()), pos2(body.right() - f32::from(r.ne), body.top() + line));
        out.push(block(p, top, f.lit));
    }
    if f.shade.a() > 0 {
        let low = Rect::from_min_max(pos2(body.left() + f32::from(r.sw), body.bottom() - line), pos2(body.right() - f32::from(r.se), body.bottom()));
        out.push(block(p, low, f.shade));
    }
    Shape::Vec(out)
}

/// A line cut into the surface: the rule, and its lip below when the style has one.
pub fn rule(p: &Painter, s: &Style, x0: f32, x1: f32, y: f32) {
    let y = y.round();
    p.add(block(p, Rect::from_min_max(pos2(x0, y), pos2(x1, y + s.grid.line)), s.rule));
    if s.rule_lip.a() > 0 {
        p.add(block(p, Rect::from_min_max(pos2(x0, y + s.grid.line), pos2(x1, y + 2.0 * s.grid.line)), s.rule_lip));
    }
}

/// The colour `t` (0 to 1) of the way through evenly spaced `stops`.
pub fn stop_at(stops: &[Color32], t: f32) -> Color32 {
    let Some(last) = stops.len().checked_sub(1) else { return Color32::TRANSPARENT };
    let at = t.clamp(0.0, 1.0) * last as f32;
    let i = (at.floor() as usize).min(last);
    let a = stops.get(i).copied().unwrap_or_default();
    let b = stops.get(i + 1).copied().unwrap_or(a);
    mix(a, b, at - i as f32)
}

/// The part of a track between `from` and `to` (shares of its width), at `bright`.
fn ribbon(rect: Rect, stops: &[Color32], from: f32, to: f32, bright: f32) -> Shape {
    const STEPS: u32 = 48;
    let mut mesh = Mesh::default();
    for i in 0..=STEPS {
        let t = from + (to - from) * i as f32 / STEPS as f32;
        let x = rect.left() + rect.width() * t;
        let c = gain(stop_at(stops, t), bright);
        mesh.colored_vertex(pos2(x, rect.top()), c);
        mesh.colored_vertex(pos2(x, rect.bottom()), c);
        if i > 0 {
            let k = 2 * i;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k, k + 1);
        }
    }
    Shape::mesh(mesh)
}

/// A slider's track: its groove, its colour, and the lit span from `rest` to `at`.
pub fn track(p: &Painter, s: &Style, rect: Rect, stops: &[Color32], rest: Option<f32>, at: f32, enabled: bool) {
    if s.groove.top.a() > 0 {
        p.add(face(p, rect.expand(1.0), CornerRadius::same(2), &s.groove));
    }
    let dim = if enabled { s.track_rest } else { s.track_rest * 0.6 };
    p.add(ribbon(rect, stops, 0.0, 1.0, if rest.is_none() && enabled { 1.0 } else { dim }));
    let strong = |c: Color32| c.r().max(c.g()).max(c.b()) - c.r().min(c.g()).min(c.b()) > 24;
    // where a coloured track is still nearly grey (Tint near its middle), its trail is lit as a grey one
    let lit = if strong(stop_at(stops, at)) || (!s.lit_all && stops.iter().copied().any(strong)) { s.track_lit_colour } else { s.track_lit };
    if let Some(rest) = rest
        && enabled
        && lit > s.track_rest
        && (rest - at).abs() > f32::EPSILON
    {
        // the lit span fills its groove, so it is wider as well as brighter
        p.add(ribbon(rect.expand2(vec2(0.0, s.lit_grow)), stops, rest.min(at), rest.max(at), lit));
    }
}

/// A shape with straight sides, one flat colour per side (its part of the shape, seen from the
/// centre). Points go clockwise; the outside fades over one pixel.
fn facets(p: &Painter, points: &[Pos2], colour: impl Fn(usize) -> Color32) -> Shape {
    let n = points.len();
    let fade = 0.5 / p.pixels_per_point();
    let centre = points.iter().fold(Vec2::ZERO, |sum, q| sum + q.to_vec2()) / n.max(1) as f32;
    let at = |i: usize| points.get(i % n.max(1)).copied().unwrap_or_default();
    let out = |i: usize| {
        let d = at(i + 1) - at(i);
        vec2(d.y, -d.x).normalized()
    };
    // a corner moves along both of its sides at once
    let corner = |i: usize| {
        let (a, b) = (out(i + n - 1), out(i));
        (a + b) / (1.0 + a.dot(b)).max(0.4)
    };
    let mut mesh = Mesh::default();
    for i in 0..n {
        let c = colour(i);
        let k = mesh.vertices.len() as u32;
        mesh.colored_vertex(centre.to_pos2(), c);
        for j in [i, i + 1] {
            mesh.colored_vertex(at(j) - corner(j % n) * fade, c);
            mesh.colored_vertex(at(j) + corner(j % n) * fade, Color32::TRANSPARENT);
        }
        mesh.add_triangle(k, k + 1, k + 3);
        mesh.add_triangle(k + 1, k + 2, k + 3);
        mesh.add_triangle(k + 3, k + 2, k + 4);
    }
    Shape::mesh(mesh)
}

/// What a handle is told about its slider.
#[derive(Clone, Copy, Debug)]
pub struct Grip {
    pub state: State,
    /// The value is no longer the default.
    pub moved: bool,
    /// The track's colour at the value.
    pub colour: Color32,
}

/// The handle at `x` on a row centred at `y`.
pub fn thumb(p: &Painter, s: &Style, x: f32, y: f32, grip: Grip) {
    let px = p.pixels_per_point();
    let snap = |v: f32| (v * px).round() / px;
    let place = |w: f32, h: f32| Rect::from_min_size(pos2(snap(x - w / 2.0), snap(y - h / 2.0)), vec2(w, h));
    let mut look = *s.cap.at(grip.state);
    if s.thumb.rests() && grip.state == State::Normal && !grip.moved {
        for c in [&mut look.top, &mut look.bottom, &mut look.lit] {
            *c = if c.a() > 0 { gain(*c, s.cap_rest) } else { *c };
        }
    }
    let f = &look;
    let small = CornerRadius::same(2);
    let line = s.grid.line;
    // a line across the handle's height at the value
    let index = |r: Rect, c: Color32| block(p, Rect::from_center_size(r.center(), vec2(line, r.height())), c);
    match s.thumb {
        Thumb::Round { size } => {
            let r = place(size, size);
            let round = CornerRadius::same((size / 2.0) as u8);
            if s.thumb_gap > 0.0 {
                let gap = Rect::from_center_size(r.center(), vec2(size + 2.0 * s.thumb_gap, s.grid.track_h + 2.0 * line));
                let behind = if s.backing == Backing::Open { s.panel } else { mix(s.tray.top, s.tray.bottom, 0.5) };
                p.add(block(p, gap, behind));
            }
            if f.under.a() > 0 {
                p.add(plate(p, r.translate(vec2(0.0, 1.0)), round, f.under, f.under));
            }
            if f.edge.a() > 0 {
                p.add(plate(p, r, round, f.edge, f.edge));
                p.add(plate(p, r.shrink(1.0), inner(round), f.lit, f.bottom));
                p.add(plate(p, r.shrink(2.0), inner(inner(round)), f.top, f.bottom));
            } else {
                p.add(plate(p, r, round, f.top, f.bottom));
            }
        }
        Thumb::Cap { w, h } => {
            let r = place(w, h);
            p.add(face(p, r, small, f));
            p.add(index(r.shrink2(vec2(0.0, 2.0)), s.cap_index));
        }
        Thumb::Window { w, h } => {
            let r = place(w, h);
            p.add(face(p, r, small, f));
            let hole = r.shrink(3.0 * line);
            let pane = hole.shrink(line);
            let dark = if f.edge.a() > 0 { f.edge } else { gain(f.bottom, 0.2) };
            p.add(block(p, hole, dark));
            // the pane is larger than the track, so the colour reads at a glance
            let glow = match grip.state {
                State::Disabled => 0.45,
                State::Normal if !grip.moved => 0.9,
                _ => 1.5,
            };
            p.add(block(p, pane, gain(grip.colour, glow)));
            for notch in [r.with_max_y(hole.top()), r.with_min_y(hole.bottom())] {
                p.add(index(notch, dark));
            }
        }
        Thumb::Blade { w, wide, h } => {
            let w = if matches!(grip.state, State::Hover | State::Pressed) { wide } else { w };
            p.add(face(p, place(w, h), CornerRadius::same(1), f));
        }
        Thumb::More { kind, w, h } => crate::grips::draw(p, s, kind, place(w, h), f, grip),
        Thumb::Wedges { w, h } => {
            let r = place(w, h);
            let mid = r.center();
            let open = s.grid.track_h / 2.0 + line;
            let (light, left, right, low) = (if f.lit.a() > 0 { f.lit } else { f.top }, f.top, gain(f.bottom, 0.75), gain(f.bottom, 0.6));
            let upper = [pos2(r.left(), r.top()), pos2(r.right(), r.top()), pos2(mid.x, mid.y - open)];
            let lower = [pos2(mid.x, mid.y + open), pos2(r.right(), r.bottom()), pos2(r.left(), r.bottom())];
            // a shadow under each wedge, then its three sides: lit from above and a little from the left
            for (points, sides) in [(upper, [light, right, left]), (lower, [right, low, light])] {
                if f.under.a() > 0 {
                    p.add(facets(p, &points.map(|q| q + vec2(0.0, line)), |_| f.under));
                }
                p.add(facets(p, &points, |i| sides.get(i).copied().unwrap_or(left)));
            }
        }
        Thumb::Wheel { w, h } => {
            let r = place(w, h);
            // the body stays below white, so the light rib shows in every state
            let body = Face { top: gain(f.top, 0.78), bottom: gain(f.bottom, 0.78), lit: gain(f.top, 0.9), ..*f };
            p.add(face(p, r, small, &body));
            let hole = if f.edge.a() > 0 { r.shrink(line) } else { r };
            // grooves at equal turns of a wheel: closer together and darker towards its sides
            for (from, shade) in [(0.5, 0.35), (2.5, 0.45), (4.5, 0.55)] {
                for x in [hole.center().x - from - line, hole.center().x + from] {
                    let groove = Rect::from_min_size(pos2(x, hole.top()), vec2(line, hole.height()));
                    p.add(plate(p, groove, CornerRadius::ZERO, gain(body.top, shade), gain(body.bottom, shade)));
                }
            }
            p.add(index(hole, gain(f.top, 1.35)));
        }
        Thumb::Pyramid { w, h } => {
            let r = place(w, h);
            let points = |r: Rect| [r.center_top(), r.right_center(), r.center_bottom(), r.left_center()];
            if f.under.a() > 0 {
                // the shadow only lengthens the lower half
                let mut low = points(r);
                if let Some(tip) = low.get_mut(2) {
                    tip.y += 1.5 * line;
                }
                p.add(facets(p, &low, |_| f.under));
            }
            if f.edge.a() > 0 {
                p.add(facets(p, &points(r), |_| f.edge));
            }
            let body = if f.edge.a() > 0 { r.shrink(1.4 * line) } else { r };
            let sides = [gain(f.top, 0.9), gain(f.bottom, 0.55), gain(f.bottom, 0.8), if f.lit.a() > 0 { f.lit } else { f.top }];
            p.add(facets(p, &points(body), |i| sides.get(i).copied().unwrap_or(f.top)));
        }
    }
}

/// An invented photo's red, green and blue levels at `x` (0 to 1), each 0 to 1.
fn levels(x: f32) -> [f32; 3] {
    let bump = |c: f32, w: f32, h: f32| h * (-((x - c) / w).powi(2)).exp();
    let grain = |seed: f32| 1.0 + 0.035 * (x * 211.0 + seed).sin() + 0.025 * (x * 377.0 + seed * 2.3).sin() + 0.02 * (x * 97.0 + seed * 5.1).sin();
    let red = bump(0.46, 0.07, 0.66) + bump(0.56, 0.1, 0.3) + bump(0.75, 0.07, 0.1) + bump(0.2, 0.1, 0.04);
    let green = bump(0.43, 0.065, 0.72) + bump(0.52, 0.1, 0.26) + bump(0.74, 0.06, 0.07) + bump(0.2, 0.1, 0.05);
    let blue = bump(0.31, 0.055, 0.78) + bump(0.36, 0.08, 0.3) + bump(0.22, 0.07, 0.2) + bump(0.62, 0.12, 0.05);
    let ends = (x * 24.0).min((1.0 - x) * 24.0).clamp(0.0, 1.0);
    [red * grain(0.3), green * grain(1.7), blue * grain(4.2)].map(|v| v * ends * 0.9)
}

/// The histogram as a picture of exactly `size` pixels, with smooth edges.
pub fn histogram(s: &Style, size: [usize; 2]) -> ColorImage {
    const SUB: usize = 4;
    let [w, h] = size;
    let [red, green, blue, yellow, magenta, cyan, all] = s.histogram;
    let mut pixels = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0.0f32; 4];
            for i in 0..SUB * SUB {
                let fx = (x as f32 + ((i % SUB) as f32 + 0.5) / SUB as f32) / w as f32;
                let fy = 1.0 - (y as f32 + ((i / SUB) as f32 + 0.5) / SUB as f32) / h as f32;
                let c = match levels(fx).map(|v| v >= fy) {
                    [true, true, true] => all,
                    [true, true, false] => yellow,
                    [true, false, true] => magenta,
                    [false, true, true] => cyan,
                    [true, false, false] => red,
                    [false, true, false] => green,
                    [false, false, true] => blue,
                    [false, false, false] => Color32::TRANSPARENT,
                };
                for (sum, v) in sum.iter_mut().zip(c.to_array()) {
                    *sum += f32::from(v);
                }
            }
            let [r, g, b, a] = sum.map(|v| (v / (SUB * SUB) as f32).round() as u8);
            pixels.push(Color32::from_rgba_premultiplied(r, g, b, a));
        }
    }
    ColorImage::new(size, pixels)
}

/// The soft shadow a floating window or menu throws.
pub fn shadow(p: &Painter, rect: Rect, radius: u8, color: Color32) {
    p.add(shadow_shape(rect, radius, color));
}

pub fn shadow_shape(rect: Rect, radius: u8, color: Color32) -> Shape {
    egui::epaint::Shadow { offset: [0, 4], blur: 16, spread: 0, color }.as_shape(rect, CornerRadius::same(radius)).into()
}

/// A clipping triangle pointing at its end of the histogram.
pub fn clip_mark(p: &Painter, centre: Pos2, side: f32, to_left: bool, color: Color32) {
    let d = if to_left { -1.0 } else { 1.0 };
    let half = side / 2.0;
    let mut v = vec![centre + vec2(d * half, 0.0), centre + vec2(-d * half, d * half), centre + vec2(-d * half, -d * half)];
    if to_left {
        v.swap(1, 2);
    }
    p.add(Shape::convex_polygon(v, color, egui::Stroke::NONE));
}
