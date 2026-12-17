//! The few icons this mockup needs, copied unchanged from the app's `crates/ui-egui/src/icons.rs`:
//! vector drawings on a 20 by 20 grid. Most are the project's own work; the arms that call
//! `lucide!` stroke path data adapted from Lucide (https://lucide.dev, ISC,
//! `assets/licenses/ISC-Lucide.txt`), each commented with its Lucide name. See
//! `assets/ATTRIBUTION.md`.

use egui::epaint::{CubicBezierShape, QuadraticBezierShape};
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

/// Stroke Lucide path data (24×24 grid), parsed once per call site and kept for the life of the app.
macro_rules! lucide {
    ($pen:expr, [$($d:expr),* $(,)?]) => {{
        static PARSED: std::sync::OnceLock<Vec<Sub>> = std::sync::OnceLock::new();
        $pen.subpaths(PARSED.get_or_init(|| lucide_subpaths(&[$($d),*])))
    }};
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    ChevronDown,
    ChevronRight,
    RedEye,
    Sliders,
    Crop,
    Eraser,
    Mask,
    Reset,
    Picker,
    /// The app's present on-photo icon: an eyedropper beside an up and down arrow.
    PickDrag,
    /// A rectangular target with a crosshair: every tool that works on a spot of the photo.
    Target,
    ProfileGrid,
    Check,
    Close,
    Folder,
    StarFilled,
    Star,
    FlagPickFilled,
    FlagReject,
    Brush,
    Linear,
    Radial,
    Luminance,
    Subject,
    Sky,
    Background,
    Object,
    Describe,
    People,
    Tag,
    MaskAdd,
    MaskSubtract,
    MaskIntersect,
    MaskInvert,
    Eye,
    EyeOff,
    Trash,
    Plus,
    Minus,
    More,
    Search,
    Link,
    Clock,
    Photos,
    Album,
    SmartAlbum,
    Bandage,
    Stamp,
    Sparkle,
    Cloud,
    FlagPick,
    Stack,
    RotateRight,
    Info,
    Drive,
    Card,
    Warning,
    ChevronLeft,
    ChevronDoubleLeft,
    ChevronDoubleRight,
    ChevronUp,
    Sidebar,
    SidebarTop,
    SidebarRight,
    Moon,
    Share,
    Help,
    Filter,
    Filmstrip,
    BeforeAfter,
    FaceBox,
    Pencil,
    Circle,
    GridPhoto,
    GridSquare,
    Single,
    Compare,
    Survey,
    Sort,
    Columns,
    Maximize,
    Gear,
}

struct Pen<'a> {
    p: &'a Painter,
    r: Rect,
    s: Stroke,
    k: f32,
    /// (cos, sin) of a turn about the grid's centre, clockwise on screen ([`paint_turned`]).
    turn: Option<(f32, f32)>,
}

impl Pen<'_> {
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        let (x, y) = match self.turn {
            Some((c, s)) => (10.0 + (x - 10.0) * c - (y - 10.0) * s, 10.0 + (x - 10.0) * s + (y - 10.0) * c),
            None => (x, y),
        };
        pos2(self.r.min.x + x * self.k, self.r.min.y + y * self.k)
    }
    /// An open polyline. egui ends strokes square; where a stroke is wide enough on screen for that to
    /// show (2 px), its ends are rounded with a dot — opaque colours only, as a translucent dot would
    /// darken where it overlaps the line.
    fn line(&self, pts: &[(f32, f32)]) {
        let v: Vec<Pos2> = pts.iter().map(|(x, y)| self.pt(*x, *y)).collect();
        if self.s.color.is_opaque() && self.s.width * self.p.pixels_per_point() >= 2.0 {
            for end in [v.first(), v.last()].into_iter().flatten() {
                self.p.circle_filled(*end, self.s.width / 2.0, self.s.color);
            }
        }
        self.p.add(Shape::line(v, self.s));
    }
    fn closed(&self, pts: &[(f32, f32)]) {
        let v: Vec<Pos2> = pts.iter().map(|(x, y)| self.pt(*x, *y)).collect();
        self.p.add(Shape::closed_line(v, self.s));
    }
    /// Fill a convex polygon (a non-convex one needs [`Self::fill_star_shaped`]).
    fn fill(&self, pts: &[(f32, f32)]) {
        let v: Vec<Pos2> = pts.iter().map(|(x, y)| self.pt(*x, *y)).collect();
        self.p.add(Shape::convex_polygon(v, self.s.color, Stroke::NONE));
    }
    fn circle(&self, x: f32, y: f32, r: f32) {
        self.p.circle_stroke(self.pt(x, y), r * self.k, self.s);
    }
    fn dot(&self, x: f32, y: f32, r: f32) {
        self.p.circle_filled(self.pt(x, y), r * self.k, self.s.color);
    }
    fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, round: f32) {
        self.p.rect_stroke(Rect::from_min_max(self.pt(x0, y0), self.pt(x1, y1)), round * self.k, self.s, egui::StrokeKind::Middle);
    }
    fn half_disc(&self, cx: f32, cy: f32, r: f32, from_deg: f32) {
        let half: Vec<(f32, f32)> = (0..=16)
            .map(|i| {
                let a = (from_deg + 180.0 * i as f32 / 16.0).to_radians();
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        self.fill(&half);
    }
    fn rect_fill(&self, x0: f32, y0: f32, x1: f32, y1: f32, round: f32) {
        self.p.rect_filled(Rect::from_min_max(self.pt(x0, y0), self.pt(x1, y1)), round * self.k, self.s.color);
    }
    /// Stroke subpaths from [`lucide_subpaths`] (see [`lucide!`]).
    fn subpaths(&self, subs: &[Sub]) {
        for sub in subs {
            match sub {
                // a dot reads at the stroke's weight, a touch rounder than a bare cap
                Sub::Dot(x, y) => self.dot(*x, *y, self.s.width / 2.0 / self.k * 1.15),
                Sub::Open(pts) => self.line(pts),
                Sub::Closed(pts) => self.closed(pts),
            }
        }
    }
    /// Fill a polygon that is star-shaped about `centre` (every vertex visible from it) as one fan mesh, so no
    /// anti-aliasing seams show between its triangles, then stroke the outline for a smooth edge.
    fn fill_star_shaped(&self, centre: (f32, f32), pts: &[(f32, f32)]) {
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(self.pt(centre.0, centre.1), self.s.color);
        for (x, y) in pts {
            mesh.colored_vertex(self.pt(*x, *y), self.s.color);
        }
        let n = pts.len() as u32;
        for i in 0..n {
            mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
        }
        self.p.add(Shape::mesh(mesh));
        self.closed(pts);
    }
    /// A circle drawn as `dashes` equal dashes with equal gaps.
    fn dashed_circle(&self, cx: f32, cy: f32, r: f32, dashes: u32) {
        let step = 360.0 / dashes.max(1) as f32;
        for i in 0..dashes {
            let a = i as f32 * step - 90.0 + step / 4.0;
            self.arc(cx, cy, r, a, a + step / 2.0);
        }
    }
    fn arc(&self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) {
        let n = 24;
        let v: Vec<(f32, f32)> = (0..=n)
            .map(|i| {
                let a = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians();
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        self.line(&v);
    }
}

fn star_pts(cx: f32, cy: f32, r: f32) -> Vec<(f32, f32)> {
    (0..10)
        .map(|i| {
            let a = (-90.0 + i as f32 * 36.0f32).to_radians();
            let rr = if i % 2 == 0 { r } else { r * 0.45 };
            (cx + rr * a.cos(), cy + rr * a.sin())
        })
        .collect()
}

/// The room the target takes, its lines one point thick.
pub const TARGET: [f32; 2] = [15.0, 13.0];

/// A rectangle, a crosshair arm through the middle of each side, and the point it picks. All of it sits on
/// whole pixels, so it looks the same on every key.
fn target(p: &Painter, centre: Pos2, color: Color32) {
    let [w, h] = TARGET;
    let px = p.pixels_per_point();
    let at = |v: f32| (v * px + 0.01).floor() / px;
    let (x0, y0) = (at(centre.x - w / 2.0), at(centre.y - h / 2.0));
    let block = |x: f32, y: f32, w: f32, h: f32| p.add(crate::paint::block(p, Rect::from_min_size(pos2(x0 + x, y0 + y), vec2(w, h)), color));
    let (mx, my) = ((w - 1.0) / 2.0, (h - 1.0) / 2.0);
    let (left, right, top, bottom) = (2.0, w - 3.0, 2.0, h - 3.0);
    // the frame, open where an arm crosses it so no pixel is drawn twice
    for y in [top, bottom] {
        block(left, y, mx - left, 1.0);
        block(mx + 1.0, y, right - mx, 1.0);
    }
    for x in [left, right] {
        block(x, top + 1.0, 1.0, my - top - 1.0);
        block(x, my + 1.0, 1.0, bottom - my - 1.0);
    }
    for y in [0.0, h - 5.0] {
        block(mx, y, 1.0, 5.0);
    }
    for x in [0.0, w - 5.0] {
        block(x, my, 5.0, 1.0);
    }
    block(mx, my, 1.0, 1.0);
}

/// Paint `icon` centred in `rect` with `color`.
pub fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let side = rect.width().min(rect.height());
    let r = Rect::from_center_size(rect.center(), vec2(side, side));
    let k = side / 20.0;
    let pen = Pen { p, r, s: Stroke::new((1.5 * k).max(1.0), color), k, turn: None };
    use Icon::*;
    match icon {
        ChevronDown => pen.line(&[(5.0, 7.5), (10.0, 12.5), (15.0, 7.5)]),
        ChevronRight => pen.line(&[(7.5, 5.0), (12.5, 10.0), (7.5, 15.0)]),
        RedEye => {
            // Lucide `eye`, with the pupil filled
            lucide!(pen, ["M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"]);
            pen.dot(10.0, 10.0, 3.0);
        }
        Sliders => {
            // Lucide `sliders-horizontal`: short ticks rather than round handles, so it weighs as the other line
            // icons do (issue #208)
            lucide!(pen, ["M21 4h-7", "M10 4H3", "M21 12h-9", "M8 12H3", "M21 20h-5", "M12 20H3", "M14 2v4", "M8 10v4", "M16 18v4"]);
        }
        Crop => {
            // Lucide `crop`
            lucide!(pen, ["M6 2v14a2 2 0 0 0 2 2h14", "M18 22V8a2 2 0 0 0-2-2H2"]);
        }
        Eraser => {
            // Lucide `eraser`
            lucide!(pen, ["m7 21-4.3-4.3c-1-1-1-2.5 0-3.4l9.6-9.6c1-1 2.5-1 3.4 0l5.6 5.6c1 1 1 2.5 0 3.4L13 21", "M22 21H7", "m5 11 9 9"]);
        }
        Mask => {
            // a solid region inside a dashed selection ring
            pen.dashed_circle(10.0, 10.0, 7.5, 10);
            pen.dot(10.0, 10.0, 3.6);
        }
        Reset => {
            // Lucide `undo-2`
            lucide!(pen, ["M9 14 4 9l5-5", "M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5a5.5 5.5 0 0 1-5.5 5.5H11"]);
        }
        Picker => {
            // an eyedropper (Lucide `pipette`)
            lucide!(
                pen,
                ["m2 22 1-1h3l9-9", "M3 21v-3l9-9", "m15 6 3.4-3.4a2.1 2.1 0 1 1 3 3L18 9l.4.4a2.1 2.1 0 1 1-3 3l-3.8-3.8a2.1 2.1 0 1 1 3-3l.4.4Z",]
            );
        }
        PickDrag => {
            // the picker (pick a colour or tone on the photo) with an up/down arrow beside it (drag up or down there)
            pen.line(&[(2.5, 15.5), (8.5, 9.5)]);
            pen.closed(&[(8.0, 6.0), (12.0, 10.0), (14.0, 8.0), (10.0, 4.0)]);
            pen.line(&[(16.5, 10.5), (16.5, 18.0)]);
            pen.line(&[(14.8, 12.2), (16.5, 10.5), (18.2, 12.2)]);
            pen.line(&[(14.8, 16.3), (16.5, 18.0), (18.2, 16.3)]);
        }
        ProfileGrid => {
            pen.rect_fill(3.5, 3.5, 9.0, 9.0, 0.5);
            pen.rect_fill(11.0, 3.5, 16.5, 9.0, 0.5);
            pen.rect_fill(3.5, 11.0, 9.0, 16.5, 0.5);
            pen.circle(14.0, 14.0, 2.5);
            pen.line(&[(15.8, 15.8), (17.5, 17.5)]);
        }
        Check => pen.line(&[(4.0, 10.5), (8.5, 15.0), (16.0, 5.5)]),
        Close => {
            pen.line(&[(5.0, 5.0), (15.0, 15.0)]);
            pen.line(&[(15.0, 5.0), (5.0, 15.0)]);
        }
        Folder => pen.closed(&[(2.5, 5.0), (8.0, 5.0), (9.5, 7.0), (17.5, 7.0), (17.5, 15.5), (2.5, 15.5)]),
        StarFilled => pen.fill_star_shaped((10.0, 10.5), &star_pts(10.0, 10.5, 7.5)),
        Star => pen.closed(&star_pts(10.0, 10.5, 7.5)),
        FlagPickFilled => {
            pen.line(&[(5.0, 17.0), (5.0, 3.5)]);
            // the notched pennant is concave: two convex halves meet at the notch, overlapping
            // along the pole side so their anti-aliased edges leave no seam
            pen.fill(&[(5.0, 3.5), (15.0, 3.5), (12.5, 7.0), (5.0, 7.5)]);
            pen.fill(&[(5.0, 6.5), (12.5, 7.0), (15.0, 10.5), (5.0, 10.5)]);
            pen.closed(&[(5.0, 3.5), (15.0, 3.5), (12.5, 7.0), (15.0, 10.5), (5.0, 10.5)]);
        }
        FlagReject => {
            // the flag struck through (Lucide `flag-off`)
            lucide!(pen, ["M8 2c3 0 5 2 8 2s4-1 4-1v11", "M4 22V4", "M4 15s1-1 4-1 5 2 8 2", "m2 2 20 20"]);
        }
        Brush => {
            // Lucide `brush`
            lucide!(
                pen,
                [
                    "m9.06 11.9 8.07-8.06a2.85 2.85 0 1 1 4.03 4.03l-8.06 8.08",
                    "M7.07 14.94c-1.66 0-3 1.35-3 3.02 0 1.33-2.5 1.52-2 2.02 1.08 1.1 2.49 2.02 4 2.02 2.2 0 4-1.8 4-4.04a3.01 3.01 0 0 0-3-3.02z",
                ]
            );
        }
        Linear => {
            // the gradient's guides as drawn on the photo: start and end lines, a dashed centre line and its pin
            pen.line(&[(2.5, 4.0), (17.5, 4.0)]);
            pen.line(&[(2.5, 16.0), (17.5, 16.0)]);
            for (x0, x1) in [(2.5, 4.5), (6.0, 7.2), (12.8, 14.0), (15.5, 17.5)] {
                pen.line(&[(x0, 10.0), (x1, 10.0)]);
            }
            pen.circle(10.0, 10.0, 1.6);
        }
        Radial => {
            // the outer edge solid, the feathered inner edge dashed, and the centre pin
            pen.circle(10.0, 10.0, 7.5);
            pen.dashed_circle(10.0, 10.0, 4.3, 6);
            pen.dot(10.0, 10.0, 1.1);
        }
        Luminance => {
            // a disc, its right half solid (as Lucide `contrast`, filled)
            pen.circle(10.0, 10.0, 7.5);
            pen.half_disc(10.0, 10.0, 5.0, -90.0);
        }
        Subject => {
            pen.circle(10.0, 7.0, 3.0);
            pen.arc(10.0, 18.0, 6.5, 200.0, 340.0);
            pen.rect(2.5, 2.5, 17.5, 17.5, 2.0);
        }
        Sky => {
            // a cloud in front of the sun (Lucide `cloud-sun`)
            lucide!(
                pen,
                [
                    "M12 2v2",
                    "m4.93 4.93 1.41 1.41",
                    "M20 12h2",
                    "m19.07 4.93-1.41 1.41",
                    "M15.947 12.65a4 4 0 0 0-5.925-4.128",
                    "M13 22H7a5 5 0 1 1 4.9-6H13a3 3 0 0 1 0 6Z",
                ]
            );
        }
        Background => {
            // our own: the Subject frame with a ridge behind the person
            pen.rect(2.5, 2.5, 17.5, 17.5, 2.0);
            pen.line(&[(2.5, 11.5), (5.5, 8.0), (7.3, 10.0)]);
            pen.line(&[(12.7, 10.0), (14.5, 8.0), (17.5, 11.5)]);
            pen.circle(10.0, 9.0, 2.3);
            pen.arc(10.0, 17.5, 4.8, 200.0, 340.0);
        }
        Object => {
            // Lucide `square-dashed-mouse-pointer`
            lucide!(
                pen,
                [
                    "M12.034 12.681a.498.498 0 0 1 .647-.647l9 3.5a.5.5 0 0 1-.033.943l-3.444 1.068a1 1 0 0 0-.66.66l-1.067 3.443a.5.5 0 0 1-.943.033z",
                    "M5 3a2 2 0 0 0-2 2",
                    "M19 3a2 2 0 0 1 2 2",
                    "M5 21a2 2 0 0 1-2-2",
                    "M9 3h1",
                    "M9 21h2",
                    "M14 3h1",
                    "M3 9v1",
                    "M21 9v2",
                    "M3 14v1",
                ]
            );
        }
        Describe => {
            // Lucide `message-square-text`
            lucide!(pen, ["M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z", "M13 8H7", "M17 12H7"]);
        }
        People => {
            // Lucide `users`
            lucide!(
                pen,
                [
                    "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2",
                    "M5 7a4 4 0 1 0 8 0a4 4 0 1 0 -8 0Z",
                    "M22 21v-2a4 4 0 0 0-3-3.87",
                    "M16 3.13a4 4 0 0 1 0 7.75",
                ]
            );
        }
        Tag => {
            pen.closed(&[(3.0, 3.5), (10.0, 3.5), (17.0, 10.5), (10.5, 17.0), (3.0, 10.0)]);
            pen.dot(7.0, 7.5, 1.2);
        }
        MaskAdd => {
            // Lucide `squares-unite`
            lucide!(
                pen,
                [
                    "M4 16a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v3a1 1 0 0 0 1 1h3a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H10a2 2 0 0 1-2-2v-3a1 1 0 0 0-1-1z"
                ]
            );
        }
        MaskSubtract => {
            // Lucide `squares-subtract`
            lucide!(
                pen,
                [
                    "M10 22a2 2 0 0 1-2-2",
                    "M16 22h-2",
                    "M16 4a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h3a1 1 0 0 0 1-1v-5a2 2 0 0 1 2-2h5a1 1 0 0 0 1-1z",
                    "M20 8a2 2 0 0 1 2 2",
                    "M22 14v2",
                    "M22 20a2 2 0 0 1-2 2",
                ]
            );
        }
        MaskIntersect => {
            // Lucide `squares-intersect`
            lucide!(
                pen,
                [
                    "M10 22a2 2 0 0 1-2-2",
                    "M14 2a2 2 0 0 1 2 2",
                    "M16 22h-2",
                    "M2 10V8",
                    "M2 4a2 2 0 0 1 2-2",
                    "M20 8a2 2 0 0 1 2 2",
                    "M22 14v2",
                    "M22 20a2 2 0 0 1-2 2",
                    "M4 16a2 2 0 0 1-2-2",
                    "M8 10a2 2 0 0 1 2-2h5a1 1 0 0 1 1 1v5a2 2 0 0 1-2 2H9a1 1 0 0 1-1-1z",
                    "M8 2h2",
                ]
            );
        }
        MaskInvert => {
            pen.rect(3.0, 3.0, 17.0, 17.0, 2.0);
            pen.fill(&[(10.0, 3.0), (17.0, 3.0), (17.0, 17.0), (10.0, 17.0)]);
        }
        Eye => {
            // Lucide `eye`; Red Eye fills the pupil
            lucide!(pen, ["M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"]);
            pen.circle(10.0, 10.0, 2.5);
        }
        EyeOff => {
            // Lucide `eye-off`
            lucide!(
                pen,
                [
                    "M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49",
                    "M14.084 14.158a3 3 0 0 1-4.242-4.242",
                    "M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143",
                    "m2 2 20 20",
                ]
            );
        }
        Trash => {
            pen.line(&[(3.0, 5.5), (17.0, 5.5)]);
            pen.line(&[(8.0, 5.5), (8.0, 3.0), (12.0, 3.0), (12.0, 5.5)]);
            pen.closed(&[(5.0, 5.5), (15.0, 5.5), (14.0, 17.0), (6.0, 17.0)]);
        }
        Plus => {
            pen.line(&[(10.0, 4.0), (10.0, 16.0)]);
            pen.line(&[(4.0, 10.0), (16.0, 10.0)]);
        }
        Minus => {
            pen.line(&[(4.0, 10.0), (16.0, 10.0)]);
        }
        More => {
            for x in [5.0, 10.0, 15.0] {
                pen.dot(x, 10.0, 1.3);
            }
        }
        Search => {
            pen.circle(8.5, 8.5, 5.0);
            pen.line(&[(12.2, 12.2), (16.5, 16.5)]);
        }
        Link => {
            // Lucide `link-2`
            lucide!(pen, ["M9 17H7A5 5 0 0 1 7 7h2", "M15 7h2a5 5 0 1 1 0 10h-2", "M8 12h8"]);
        }
        Clock => {
            pen.circle(10.0, 10.0, 7.0);
            pen.line(&[(10.0, 5.5), (10.0, 10.0), (13.5, 11.5)]);
        }
        Photos => {
            pen.rect(2.5, 4.0, 17.5, 16.0, 1.5);
            pen.line(&[(2.5, 13.5), (7.0, 9.5), (11.0, 13.0), (13.5, 11.0), (17.5, 14.5)]);
            pen.dot(13.5, 7.5, 1.3);
        }
        Album => {
            pen.rect(3.0, 5.0, 15.0, 17.0, 1.0);
            pen.line(&[(6.0, 2.5), (17.5, 2.5), (17.5, 14.0)]);
        }
        SmartAlbum => {
            pen.rect(3.0, 5.0, 15.0, 17.0, 1.0);
            pen.line(&[(6.0, 2.5), (17.5, 2.5), (17.5, 14.0)]);
            // a small funnel: the album is a saved filter
            pen.closed(&[(5.5, 8.5), (12.5, 8.5), (10.0, 11.5), (10.0, 14.5), (8.0, 13.5), (8.0, 11.5)]);
        }
        Bandage => {
            // A band-aid tilted at 45°
            pen.line(&[(4.0, 12.0), (12.0, 4.0)]);
            pen.arc(14.0, 6.0, 2.83, 225.0, 405.0);
            pen.line(&[(16.0, 8.0), (8.0, 16.0)]);
            pen.arc(6.0, 14.0, 2.83, 45.0, 225.0);
            // Center pad lines
            pen.line(&[(7.0, 9.0), (11.0, 13.0)]);
            pen.line(&[(9.0, 7.0), (13.0, 11.0)]);
            // Center pad dots
            pen.dot(10.0, 10.0, 0.7);
        }
        Stamp => {
            // Top knob
            pen.circle(10.0, 4.5, 2.2);
            // Shaft / neck
            pen.line(&[(9.2, 6.7), (9.2, 9.5), (5.5, 13.5)]);
            pen.line(&[(10.8, 6.7), (10.8, 9.5), (14.5, 13.5)]);
            // Base plate
            pen.closed(&[(4.5, 13.5), (15.5, 13.5), (15.5, 15.5), (4.5, 15.5)]);
            // Ink cushion line
            pen.line(&[(3.0, 17.5), (17.0, 17.5)]);
        }
        Sparkle => {
            pen.closed(&[(10.0, 2.5), (11.5, 8.5), (17.5, 10.0), (11.5, 11.5), (10.0, 17.5), (8.5, 11.5), (2.5, 10.0), (8.5, 8.5)]);
            pen.closed(&[(15.5, 3.0), (16.0, 4.5), (17.5, 5.0), (16.0, 5.5), (15.5, 7.0), (15.0, 5.5), (13.5, 5.0), (15.0, 4.5)]);
        }
        Cloud => {
            // Lucide `cloud`
            lucide!(pen, ["M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z"]);
        }
        FlagPick => {
            // Lucide `flag`
            lucide!(pen, ["M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1z", "M4 22v-7"]);
        }
        Stack => {
            pen.rect(2.5, 7.0, 13.5, 17.5, 1.0);
            pen.line(&[(5.0, 4.5), (16.0, 4.5), (16.0, 14.5)]);
            pen.line(&[(7.5, 2.0), (18.5, 2.0), (18.5, 11.5)]);
        }
        RotateRight => {
            // Lucide `rotate-cw`
            lucide!(pen, ["M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8", "M21 3v5h-5"]);
        }
        Info => {
            pen.circle(10.0, 10.0, 7.5);
            pen.line(&[(10.0, 9.0), (10.0, 14.0)]);
            pen.dot(10.0, 6.3, 0.9);
        }
        Target => target(p, rect.center(), color),
        Drive => {
            pen.rect(2.5, 6.0, 17.5, 14.5, 1.5);
            pen.dot(14.2, 11.8, 1.2);
            pen.line(&[(5.5, 11.8), (9.5, 11.8)]);
        }
        Card => {
            pen.closed(&[(4.5, 2.5), (12.0, 2.5), (15.5, 6.0), (15.5, 17.5), (4.5, 17.5)]);
            pen.line(&[(7.3, 5.5), (7.3, 8.0)]);
            pen.line(&[(10.2, 5.5), (10.2, 8.0)]);
        }
        Warning => {
            pen.closed(&[(10.0, 3.0), (18.0, 17.0), (2.0, 17.0)]);
            pen.line(&[(10.0, 8.0), (10.0, 12.0)]);
            pen.dot(10.0, 14.3, 1.0);
        }
        ChevronLeft => pen.line(&[(12.5, 5.0), (7.5, 10.0), (12.5, 15.0)]),
        ChevronDoubleLeft => {
            pen.line(&[(9.0, 5.0), (4.0, 10.0), (9.0, 15.0)]);
            pen.line(&[(16.0, 5.0), (11.0, 10.0), (16.0, 15.0)]);
        }
        ChevronDoubleRight => {
            pen.line(&[(4.0, 5.0), (9.0, 10.0), (4.0, 15.0)]);
            pen.line(&[(11.0, 5.0), (16.0, 10.0), (11.0, 15.0)]);
        }
        ChevronUp => pen.line(&[(5.0, 12.5), (10.0, 7.5), (15.0, 12.5)]),
        Sidebar => {
            pen.rect(3.0, 4.0, 17.0, 16.0, 1.5);
            pen.line(&[(8.0, 4.0), (8.0, 16.0)]);
        }
        SidebarTop => {
            pen.rect(3.0, 4.0, 17.0, 16.0, 1.5);
            pen.line(&[(3.0, 8.5), (17.0, 8.5)]);
        }
        SidebarRight => {
            pen.rect(3.0, 4.0, 17.0, 16.0, 1.5);
            pen.line(&[(12.0, 4.0), (12.0, 16.0)]);
        }
        Moon => {
            // outer arc of the disc, then the inner arc of the bite, meeting at the horns
            pen.arc(10.0, 10.0, 6.5, 2.9, 263.8);
            pen.arc(13.4, 6.4, 5.0, 214.9, 51.8);
        }
        Share => {
            pen.line(&[(6.0, 8.0), (4.0, 8.0), (4.0, 17.0), (16.0, 17.0), (16.0, 8.0), (14.0, 8.0)]);
            pen.line(&[(10.0, 12.0), (10.0, 2.5)]);
            pen.line(&[(6.5, 6.0), (10.0, 2.5), (13.5, 6.0)]);
        }
        Help => {
            pen.circle(10.0, 10.0, 7.5);
            pen.arc(10.0, 8.0, 2.5, 180.0, 400.0);
            pen.line(&[(10.0, 10.5), (10.0, 11.8)]);
            pen.dot(10.0, 14.2, 0.9);
        }
        Filter => pen.closed(&[(3.0, 4.0), (17.0, 4.0), (11.5, 10.5), (11.5, 16.0), (8.5, 14.5), (8.5, 10.5)]),
        Filmstrip => {
            // Lucide `film`
            lucide!(
                pen,
                [
                    "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z",
                    "M7 3v18",
                    "M3 7.5h4",
                    "M3 12h18",
                    "M3 16.5h4",
                    "M17 3v18",
                    "M17 7.5h4",
                    "M17 16.5h4",
                ]
            );
        }
        BeforeAfter => {
            pen.rect(3.0, 4.0, 17.0, 16.0, 1.0);
            pen.line(&[(10.0, 2.5), (10.0, 17.5)]);
            pen.rect_fill(10.0, 4.0, 17.0, 16.0, 0.5);
        }
        FaceBox => {
            pen.line(&[(2.5, 7.0), (2.5, 2.5), (7.0, 2.5)]);
            pen.line(&[(13.0, 2.5), (17.5, 2.5), (17.5, 7.0)]);
            pen.line(&[(2.5, 13.0), (2.5, 17.5), (7.0, 17.5)]);
            pen.line(&[(13.0, 17.5), (17.5, 17.5), (17.5, 13.0)]);
            pen.circle(10.0, 8.5, 2.4);
            pen.arc(10.0, 16.0, 4.5, 215.0, 325.0);
        }
        Pencil => {
            pen.closed(&[(4.0, 16.0), (4.5, 12.5), (13.5, 3.5), (16.5, 6.5), (7.5, 15.5)]);
            pen.line(&[(11.5, 5.5), (14.5, 8.5)]);
        }
        Circle => pen.circle(10.0, 10.0, 6.0),
        GridPhoto => {
            pen.rect_fill(3.0, 4.0, 10.0, 9.5, 0.5);
            pen.rect_fill(11.0, 4.0, 17.0, 9.5, 0.5);
            pen.rect_fill(3.0, 10.5, 8.0, 16.0, 0.5);
            pen.rect_fill(9.0, 10.5, 17.0, 16.0, 0.5);
        }
        GridSquare => {
            pen.rect_fill(3.5, 4.0, 9.5, 9.5, 0.5);
            pen.rect_fill(10.5, 4.0, 16.5, 9.5, 0.5);
            pen.rect_fill(3.5, 10.5, 9.5, 16.0, 0.5);
            pen.rect_fill(10.5, 10.5, 16.5, 16.0, 0.5);
        }
        Single => pen.rect_fill(3.0, 5.0, 17.0, 15.0, 0.5),
        Compare => {
            pen.rect_fill(2.0, 5.0, 8.8, 15.0, 0.5);
            pen.rect_fill(11.2, 5.0, 18.0, 15.0, 0.5);
        }
        Survey => {
            pen.rect(2.5, 3.5, 9.0, 9.0, 1.0);
            pen.rect(11.0, 3.5, 17.5, 9.0, 1.0);
            pen.rect(2.5, 11.0, 9.0, 16.5, 1.0);
            pen.rect(11.0, 11.0, 17.5, 16.5, 1.0);
        }
        Sort => {
            pen.line(&[(3.0, 5.0), (17.0, 5.0)]);
            pen.line(&[(3.0, 10.0), (13.0, 10.0)]);
            pen.line(&[(3.0, 15.0), (9.0, 15.0)]);
        }
        Columns => {
            pen.rect(3.0, 4.0, 17.0, 16.0, 1.0);
            pen.line(&[(7.7, 4.0), (7.7, 16.0)]);
            pen.line(&[(12.3, 4.0), (12.3, 16.0)]);
        }
        Maximize => pen.rect(4.5, 4.5, 15.5, 15.5, 0.5),
        Gear => {
            // a toothed cog (Lucide `settings`), so it no longer reads as a sun
            lucide!(
                pen,
                [
                    "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z",
                ]
            );
            pen.circle(10.0, 10.0, 2.5);
        }
    }
}

/// One subpath of an icon, on our 20-unit grid.
enum Sub {
    /// A zero-length subpath (`M9 9h.01`): a round dot.
    Dot(f32, f32),
    Open(Vec<(f32, f32)>),
    Closed(Vec<(f32, f32)>),
}

/// Lucide path data, scaled from its 24-unit grid onto ours, closed subpaths without a repeated end point.
fn lucide_subpaths(paths: &[&str]) -> Vec<Sub> {
    const K: f32 = 20.0 / 24.0;
    let mut out = Vec::new();
    for (pts, closed) in paths.iter().flat_map(|d| svg_subpaths(d)) {
        let mut pts: Vec<(f32, f32)> = pts.into_iter().map(|(x, y)| (x * K, y * K)).collect();
        let Some(&(x0, y0)) = pts.first() else { continue };
        if pts.iter().all(|&(x, y)| (x - x0).abs() < 0.2 && (y - y0).abs() < 0.2) {
            out.push(Sub::Dot(x0, y0));
        } else if closed {
            if pts.len() > 2 && pts.last().is_some_and(|&(x, y)| (x - x0).hypot(y - y0) < 1e-3) {
                pts.pop();
            }
            out.push(Sub::Closed(pts));
        } else {
            out.push(Sub::Open(pts));
        }
    }
    out
}

/// A tiny SVG path-data reader: `M L H V C S Q T A Z` (absolute and relative), curves flattened to polylines.
/// Returns each subpath's points and whether it was closed. Never panics; stops at the first malformed token.
fn svg_subpaths(d: &str) -> Vec<(Vec<(f32, f32)>, bool)> {
    let mut r =
        PathReader { lex: Lex { b: d.as_bytes(), i: 0 }, out: Vec::new(), cur: Vec::new(), at: (0.0, 0.0), start: (0.0, 0.0), last_ctrl: None };
    let mut cmd = 0u8;
    loop {
        if let Some(c) = r.lex.cmd() {
            cmd = c;
        } else if cmd == 0 || cmd.eq_ignore_ascii_case(&b'z') || !r.lex.at_number() {
            break;
        }
        let fresh = r.cur.is_empty();
        match r.step(cmd) {
            Some(next) => cmd = next,
            None => {
                // drop the start point a failed command after `Z` opened, rather than leave a stray dot
                if fresh {
                    r.cur.clear();
                }
                break;
            }
        }
    }
    if !r.cur.is_empty() {
        r.out.push((r.cur, false));
    }
    r.out
}

/// [`svg_subpaths`]' state between commands.
struct PathReader<'a> {
    lex: Lex<'a>,
    out: Vec<(Vec<(f32, f32)>, bool)>,
    cur: Vec<(f32, f32)>,
    /// The pen position, and where the current subpath started.
    at: (f32, f32),
    start: (f32, f32),
    /// The previous curve's kind (`C` or `Q`) and last control point, which `S` / `T` reflect.
    last_ctrl: Option<(u8, (f32, f32))>,
}

impl PathReader<'_> {
    /// Read a point; relative commands offset it from the pen.
    fn point(&mut self, rel: bool) -> Option<(f32, f32)> {
        let (ox, oy) = if rel { self.at } else { (0.0, 0.0) };
        Some((self.lex.num()? + ox, self.lex.num()? + oy))
    }
    /// `S` / `T`'s first control point: the previous `kind` curve's last one mirrored through the pen.
    fn reflected(&self, kind: u8) -> (f32, f32) {
        match self.last_ctrl {
            Some((k, (cx, cy))) if k == kind => (2.0 * self.at.0 - cx, 2.0 * self.at.1 - cy),
            _ => self.at,
        }
    }
    fn to(&mut self, p: (f32, f32)) {
        self.cur.push(p);
        self.at = p;
    }
    /// A Bézier from the pen through `ctrl` to `end`, flattened by epaint.
    fn curve(&mut self, ctrl: &[(f32, f32)], end: (f32, f32)) {
        let p = |(x, y): (f32, f32)| pos2(x, y);
        // in grid units: 0.05 of 24 is invisible at any icon size
        let flat = match *ctrl {
            [c1, c2] => CubicBezierShape::from_points_stroke([p(self.at), p(c1), p(c2), p(end)], false, Color32::TRANSPARENT, Stroke::NONE)
                .flatten(Some(0.05)),
            [c] => {
                QuadraticBezierShape::from_points_stroke([p(self.at), p(c), p(end)], false, Color32::TRANSPARENT, Stroke::NONE).flatten(Some(0.05))
            }
            _ => Vec::new(),
        };
        self.cur.extend(flat.iter().skip(1).map(|q| (q.x, q.y)));
        self.to(end);
    }
    /// Read one command's arguments and draw it. Returns the command an implicit repeat runs (a moveto's
    /// extra pairs are linetos), or `None` on malformed data.
    fn step(&mut self, cmd: u8) -> Option<u8> {
        let rel = cmd.is_ascii_lowercase();
        let upper = cmd.to_ascii_uppercase();
        // a drawing command right after `Z` starts a new subpath at the closed one's start
        if self.cur.is_empty() && upper != b'M' && upper != b'Z' {
            self.cur.push(self.at);
        }
        let mut ctrl = None;
        match upper {
            b'M' => {
                let p = self.point(rel)?;
                if !self.cur.is_empty() {
                    self.out.push((std::mem::take(&mut self.cur), false));
                }
                self.to(p);
                self.start = p;
                self.last_ctrl = None;
                return Some(if rel { b'l' } else { b'L' });
            }
            b'L' => {
                let p = self.point(rel)?;
                self.to(p);
            }
            b'H' => {
                let x = self.lex.num()? + if rel { self.at.0 } else { 0.0 };
                self.to((x, self.at.1));
            }
            b'V' => {
                let y = self.lex.num()? + if rel { self.at.1 } else { 0.0 };
                self.to((self.at.0, y));
            }
            b'C' | b'S' => {
                let c1 = if upper == b'C' { self.point(rel)? } else { self.reflected(b'C') };
                let (c2, end) = (self.point(rel)?, self.point(rel)?);
                self.curve(&[c1, c2], end);
                ctrl = Some((b'C', c2));
            }
            b'Q' | b'T' => {
                let c = if upper == b'Q' { self.point(rel)? } else { self.reflected(b'Q') };
                let end = self.point(rel)?;
                self.curve(&[c], end);
                ctrl = Some((b'Q', c));
            }
            b'A' => {
                let (rx, ry, rot) = (self.lex.num()?, self.lex.num()?, self.lex.num()?);
                let (large, sweep) = (self.lex.flag()?, self.lex.flag()?);
                let end = self.point(rel)?;
                arc_to(&mut self.cur, self.at, (rx, ry), rot, large, sweep, end);
                self.at = end;
            }
            b'Z' => {
                if !self.cur.is_empty() {
                    self.out.push((std::mem::take(&mut self.cur), true));
                }
                self.at = self.start;
            }
            _ => return None,
        }
        self.last_ctrl = ctrl;
        Some(cmd)
    }
}

/// The path-data tokenizer behind [`svg_subpaths`].
struct Lex<'a> {
    b: &'a [u8],
    i: usize,
}

impl Lex<'_> {
    fn skip(&mut self) {
        while self.b.get(self.i).is_some_and(|c| c.is_ascii_whitespace() || *c == b',') {
            self.i += 1;
        }
    }
    fn cmd(&mut self) -> Option<u8> {
        self.skip();
        let c = *self.b.get(self.i)?;
        // `e` / `E` only ever appear inside numbers, which `num` consumes whole
        c.is_ascii_alphabetic().then(|| {
            self.i += 1;
            c
        })
    }
    fn at_number(&mut self) -> bool {
        self.skip();
        self.b.get(self.i).is_some_and(|c| c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.'))
    }
    fn num(&mut self) -> Option<f32> {
        self.skip();
        let start = self.i;
        if matches!(self.b.get(self.i), Some(b'-' | b'+')) {
            self.i += 1;
        }
        let (mut dot, mut exp) = (false, false);
        while let Some(c) = self.b.get(self.i) {
            match c {
                b'0'..=b'9' => {}
                // a second `.`, or one in the exponent, starts the next number (`.4.4`, `1e2.5`)
                b'.' if !dot && !exp => dot = true,
                b'e' | b'E' if self.i > start && !exp => {
                    exp = true;
                    self.i += 1;
                    if matches!(self.b.get(self.i), Some(b'-' | b'+')) {
                        self.i += 1;
                    }
                    continue;
                }
                _ => break,
            }
            self.i += 1;
        }
        std::str::from_utf8(self.b.get(start..self.i)?).ok()?.parse::<f32>().ok().filter(|v| v.is_finite())
    }
    /// An arc flag: a single `0` or `1`, which may run straight into the next number (`a1 1 0 011 1`).
    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let c = *self.b.get(self.i)?;
        self.i += 1;
        match c {
            b'0' => Some(false),
            b'1' => Some(true),
            _ => None,
        }
    }
}

/// Append an SVG elliptical arc (endpoint parameterisation, SVG 1.1 §F.6.5) as a polyline.
fn arc_to(out: &mut Vec<(f32, f32)>, p0: (f32, f32), r: (f32, f32), rot_deg: f32, large: bool, sweep: bool, p1: (f32, f32)) {
    let (mut rx, mut ry) = (r.0.abs(), r.1.abs());
    if rx < 1e-6 || ry < 1e-6 || (p0.0 - p1.0).hypot(p0.1 - p1.1) < 1e-6 {
        out.push(p1);
        return;
    }
    let (s, c) = rot_deg.to_radians().sin_cos();
    let (dx, dy) = ((p0.0 - p1.0) / 2.0, (p0.1 - p1.1) / 2.0);
    let (x1, y1) = (c * dx + s * dy, -s * dx + c * dy);
    let lambda = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if lambda > 1.0 {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let sign = if large == sweep { -1.0 } else { 1.0 };
    let coef = if den > 0.0 { (num / den).max(0.0).sqrt() * sign } else { 0.0 };
    let (cxp, cyp) = (coef * rx * y1 / ry, -coef * ry * x1 / rx);
    let (cx, cy) = (c * cxp - s * cyp + (p0.0 + p1.0) / 2.0, s * cxp + c * cyp + (p0.1 + p1.1) / 2.0);
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let (ux, uy) = ((x1 - cxp) / rx, (y1 - cyp) / ry);
    let (vx, vy) = ((-x1 - cxp) / rx, (-y1 - cyp) / ry);
    let t0 = angle(1.0, 0.0, ux, uy);
    let mut dt = angle(ux, uy, vx, vy);
    let tau = std::f32::consts::TAU;
    if !sweep && dt > 0.0 {
        dt -= tau;
    } else if sweep && dt < 0.0 {
        dt += tau;
    }
    let n = ((dt.abs() / (tau / 32.0)).ceil() as usize).clamp(2, 64);
    for i in 1..=n {
        let t = t0 + dt * i as f32 / n as f32;
        let (st, ct) = t.sin_cos();
        out.push((c * rx * ct - s * ry * st + cx, s * rx * ct + c * ry * st + cy));
    }
}
