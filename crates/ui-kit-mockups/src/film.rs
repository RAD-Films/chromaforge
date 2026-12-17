//! The filmstrip: its cell at every height, and the strip itself with the line over it and the bar under it.
//!
//! Each thing a cell says has a place of its own. The grey of the cell is the selection, the white border round
//! the picture is the active photo, the foot of the frame is the flag, and colour is always a label. The line over
//! the photo says what the file is, the line under it what was decided about it.

use egui::{Align, Color32, CornerRadius, Rect, Response, Sense, Stroke, UiBuilder, Vec2, pos2, vec2};

use crate::icons::Icon;
use crate::kit::{CHOSEN, Is, Kit, Log, PLAIN, Text};
use crate::library::Shot;
use crate::paint;
use crate::photo::{self, Frame};
use crate::style::{Flagging, State, Style};

pub use crate::film_sheets::{CELLS_W, DEVELOP_W, FLAGS_W, SIZES_W, conditions, develop, flags, sizes};

/// The strip's height: the smallest, the one it starts with, one in between, and the largest.
pub const HEIGHTS: [f32; 4] = [96.0, 142.0, 220.0, 360.0];
pub const DEFAULT: f32 = HEIGHTS[1];

/// Where the picture of a photo is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum File {
    #[default]
    Here,
    /// Its small preview shows while a better one is made.
    Loading,
    /// Its drive or folder is away; the preview stays.
    Away,
    /// The file is there and has no picture in it.
    Unreadable,
}

/// One photo of the strip and everything its cell can say.
#[derive(Clone, Copy, Debug)]
pub struct Film<'a> {
    pub frame: Frame,
    pub portrait: bool,
    pub name: &'a str,
    pub kind: &'a str,
    pub stars: usize,
    pub flag: Option<Icon>,
    pub label: Option<usize>,
    pub edited: bool,
    pub cropped: bool,
    pub exported: bool,
    /// A stack's count, or this photo's place in an open one.
    pub stack: &'a str,
    pub copy: &'a str,
    /// How long a video runs.
    pub video: &'a str,
    pub file: File,
    pub is: Is,
    pub active: bool,
}

/// A landscape photo, and a portrait one.
pub const fn wide(scene: usize, name: &'static str) -> Film<'static> {
    Film {
        frame: Frame { scene, zoom: 1.0, x: 0.0, light: 1.0 },
        portrait: false,
        name,
        kind: "CR3",
        stars: 0,
        flag: None,
        label: None,
        edited: false,
        cropped: false,
        exported: false,
        stack: "",
        copy: "",
        video: "",
        file: File::Here,
        is: PLAIN,
        active: false,
    }
}
pub const fn tall(scene: usize, name: &'static str) -> Film<'static> {
    Film { portrait: true, ..wide(scene, name) }
}

impl Film<'_> {
    /// The next frame of a burst: a little closer, or pointed a little to the side, in more or less light.
    pub(crate) const fn shot(self, zoom: f32, x: f32, light: f32) -> Self {
        Self { frame: Frame { scene: self.frame.scene, zoom, x, light }, ..self }
    }
    pub(crate) const fn pick(self, stars: usize) -> Self {
        Self { flag: Some(Icon::FlagPickFilled), stars, ..self }
    }
    pub(crate) const fn reject(self) -> Self {
        Self { flag: Some(Icon::FlagReject), ..self }
    }
    pub(crate) const fn stars(self, stars: usize) -> Self {
        Self { stars, ..self }
    }
    pub(crate) const fn label(self, label: usize) -> Self {
        Self { label: Some(label), ..self }
    }
    pub(crate) const fn edited(self) -> Self {
        Self { edited: true, ..self }
    }
    pub(crate) const fn chosen(self) -> Self {
        Self { is: CHOSEN, ..self }
    }
    pub(crate) const fn active(self) -> Self {
        Self { is: CHOSEN, active: true, ..self }
    }
}

impl From<&Shot> for Film<'static> {
    /// A photo of the Library grid, in the strip.
    fn from(s: &Shot) -> Self {
        let c = &s.cell;
        Self {
            kind: c.kind,
            stars: c.stars,
            flag: c.flag,
            label: c.label,
            edited: c.edited,
            file: if s.is.enabled { File::Here } else { File::Away },
            is: Is { enabled: true, ..s.is },
            active: s.active,
            ..wide(c.scene, c.name)
        }
    }
}

/// How a strip of one height shares its room out.
#[derive(Clone, Copy, Debug)]
pub struct Size {
    /// The room for a photo, three wide by two high.
    pub photo: Vec2,
    pub cell: Vec2,
    /// From the cell's top to the photo, and whether a name fits there.
    pub top: f32,
    pub named: bool,
}

impl Size {
    pub fn of(s: &Style, height: f32) -> Self {
        let named = Self::with(s, height, true);
        if named.photo.y >= s.grid.film_named { named } else { Self::with(s, height, false) }
    }
    /// With the names shown, or with their line given to the picture.
    pub fn with(s: &Style, height: f32, named: bool) -> Self {
        let g = s.grid;
        let cell = height - g.film_head - g.film_foot;
        let top = if named { g.film_name } else { g.film_pad };
        let h = cell - g.film_lip - g.film_marks - top;
        let w = (h * 1.5).floor();
        Self { photo: vec2(w, h), cell: vec2(w + 2.0 * g.film_pad, cell), top, named }
    }
    /// From one cell to the next.
    pub fn pitch(&self, s: &Style) -> f32 {
        self.cell.x + s.grid.film_gap
    }
}

/// A mark in the line over or under a photo.
#[derive(Clone, Copy)]
enum Mark<'a> {
    Icon(Icon),
    Stars(usize),
    Label(usize),
    /// One star and how many there are.
    Rating(usize),
    /// On a dark plate: a count, a name or a length.
    Plate(Option<Icon>, &'a str),
    Alarm,
}

const COUNT: [&str; 6] = ["0", "1", "2", "3", "4", "5"];
/// A camera's small preview holds one pixel for this many on the screen.
const PREVIEW: usize = 3;

impl Kit<'_> {
    /// The frame of a thumbnail: the cell's grey, and what its flag changes. Returns the ink for the marks in `foot`.
    pub fn thumb_frame(&mut self, rect: Rect, foot: Rect, flag: Option<Icon>, state: State, is: Is, active: bool) -> Color32 {
        let g = self.s.grid;
        let [plain, hover, selected, top] = self.s.cell;
        let over = matches!(state, State::Hover | State::Pressed);
        let fill = match (is.selected, over) {
            (true, _) if active => top,
            (true, true) => self.s.cell_over,
            (true, false) => selected,
            (false, true) => hover,
            (false, false) => plain,
        };
        let ink = self.s.ink;
        let p = self.p();
        p.add(paint::block(p, rect, fill));
        let (pick, color) = match flag {
            Some(Icon::FlagReject) => (false, self.s.rejected),
            Some(_) => (true, self.s.picked),
            None => return ink,
        };
        match self.s.flagging {
            Flagging::Foot => {
                p.add(paint::block(p, foot, color));
                if pick { self.s.picked_ink } else { ink }
            }
            Flagging::Relief => {
                // light falls from above: it catches the top and left of what is raised
                let dark = if pick { paint::gain(color, 0.55) } else { color };
                let line = g.film_gap;
                for (side, c) in [
                    (rect.with_min_x(rect.right() - line), dark),
                    (rect.with_min_y(rect.bottom() - line), dark),
                    (rect.with_max_y(rect.top() + line), color),
                    (rect.with_max_x(rect.left() + line), color),
                ] {
                    p.add(paint::block(p, side, c));
                }
                ink
            }
            Flagging::Spine => {
                p.add(paint::block(p, rect.with_max_x(rect.left() + g.film_lip), color));
                ink
            }
        }
    }

    /// What goes over the picture: the shade on a rejected one, and the border round the active one.
    pub fn thumb_over(&mut self, photo: Rect, flag: Option<Icon>, active: bool) {
        let p = self.p();
        if flag == Some(Icon::FlagReject) {
            p.add(paint::block(p, photo, self.s.reject_shade));
        }
        if active {
            let round = photo.expand(self.s.grid.border);
            for side in [
                round.with_max_y(photo.top()),
                round.with_min_y(photo.bottom()),
                Rect::from_min_max(pos2(round.left(), photo.top()), photo.left_bottom()),
                Rect::from_min_max(photo.right_top(), pos2(round.right(), photo.bottom())),
            ] {
                p.add(paint::block(p, side, self.s.active));
            }
        }
    }

    /// One photo of the strip. The cell round the photo is part of it: a click there selects this photo alone.
    pub fn film(&mut self, rect: Rect, id: &str, f: &Film<'_>, size: &Size) -> Response {
        let g = self.s.grid;
        let resp = self.touch(rect, id, Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, f.is.selected, f.name));
        let state = self.state(id, &resp, f.is);
        let foot = rect.with_min_y(rect.bottom() - g.film_marks);
        let mark_ink = self.thumb_frame(rect, foot, f.flag, state, f.is, f.active);

        let room = Rect::from_min_size(rect.min + vec2(g.film_pad, size.top), size.photo);
        let photo = if f.portrait {
            let w = (size.photo.y / 1.5).round();
            Rect::from_min_size(pos2((room.center().x - w / 2.0).floor(), room.top()), vec2(w, room.height()))
        } else {
            room
        };
        let key = format!("{:?}", f.frame);
        match f.file {
            File::Unreadable => {
                self.p().add(paint::block(self.p(), photo, self.s.badge));
                self.icon(photo.center(), g.icon, Icon::Warning, self.s.alarm_ink);
            }
            File::Loading => self.image(photo, &format!("preview {key}"), |px| photo::preview(f.frame, px, PREVIEW)),
            File::Here | File::Away => self.image(photo, &key, |px| photo::framed(f.frame, px)),
        }
        self.thumb_over(photo, f.flag, f.active);

        // what the file is
        let mut about = Vec::new();
        if matches!(f.file, File::Away | File::Unreadable) {
            about.push(Mark::Alarm);
        }
        if f.file == File::Loading {
            about.push(Mark::Icon(Icon::More));
        }
        let stack = size.named.then_some(Icon::Stack);
        for (icon, text) in [(stack, f.stack), (Some(Icon::Filmstrip), f.video), (None, f.copy)] {
            if !text.is_empty() {
                about.push(Mark::Plate(icon, text));
            }
        }
        // what was decided about it
        let mut right: Vec<Mark<'_>> = f.label.map(Mark::Label).into_iter().collect();
        if size.named {
            self.film_name(rect, room, f, &about, id);
        } else {
            right.append(&mut about);
        }
        for (on, icon) in [(f.edited, Icon::Sliders), (f.cropped, Icon::Crop), (f.exported, Icon::Share)] {
            right.extend(on.then_some(Mark::Icon(icon)));
        }
        self.film_marks(foot, room, f, right, mark_ink, id);
        if state == State::Focused {
            self.p().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(g.line, self.s.focus), egui::StrokeKind::Inside);
        }
        resp
    }

    /// The line over the photo: its name, then its type where there is room, and what else the file is.
    fn film_name(&mut self, rect: Rect, room: Rect, f: &Film<'_>, about: &[Mark<'_>], id: &str) {
        let g = self.s.grid;
        let gap = g.film_lip;
        let line = rect.with_max_y(rect.top() + g.film_name);
        let y = line.center().y;
        let ink = if f.file == File::Away && !f.is.selected { self.s.ink_dim } else { self.s.ink };
        let mut to = room.right();
        for mark in about {
            to -= self.mark_w(*mark);
            self.mark(to, y, *mark, ink, id);
            to -= gap;
        }
        let kind = self.wide(f.kind);
        if to - kind - gap - self.wide(f.name) >= room.left() {
            let r = Rect::from_min_max(pos2(to - kind, line.top()), pos2(to, line.bottom()));
            let quiet = if f.is.selected { ink } else { self.s.ink_dim };
            self.text(r, Align::Max, y, Text { color: quiet, ..self.body() }, f.kind);
            to = r.left() - gap;
        }
        let r = Rect::from_min_max(pos2(room.left(), line.top()), pos2(to, line.bottom()));
        self.text(r, Align::Min, y, Text { color: ink, ..self.body() }, f.name);
    }

    /// The line under the photo: the flag and the stars from the left, `right` from the right. In a small cell the
    /// stars become a number, and the last ones of `right` go first.
    fn film_marks(&mut self, foot: Rect, room: Rect, f: &Film<'_>, mut right: Vec<Mark<'_>>, ink: Color32, id: &str) {
        let gap = self.s.grid.film_gap;
        let y = foot.center().y;
        let flag = f.flag.map_or(0.0, |i| self.mark_w(Mark::Icon(i)) + gap);
        let few = if f.stars > 0 { self.mark_w(Mark::Rating(f.stars)) + gap } else { 0.0 };
        // the marks keep their own edges clear, so the last pixel may be shared
        let width = room.width() + self.s.grid.line;
        let mut used = flag + few;
        right.retain(|m| {
            let w = self.mark_w(*m);
            let fits = used + w <= width;
            used += if fits { w + gap } else { 0.0 };
            fits
        });
        let mut x = room.left();
        if let Some(icon) = f.flag {
            self.mark(x, y, Mark::Icon(icon), ink, id);
            x += flag;
        }
        if f.stars > 0 {
            let all = Mark::Stars(f.stars);
            let stars = if used - few + self.mark_w(all) <= width { all } else { Mark::Rating(f.stars) };
            self.mark(x, y, stars, ink, id);
        }
        let mut x = room.right();
        for m in right {
            x -= self.mark_w(m);
            self.mark(x, y, m, ink, id);
            x -= gap;
        }
    }

    /// The room a mark takes.
    fn mark_w(&self, mark: Mark<'_>) -> f32 {
        let g = self.s.grid;
        match mark {
            // the stars' own points keep them apart
            Mark::Stars(n) => n as f32 * (g.mark - g.line) + g.line,
            Mark::Rating(n) => g.mark + self.wide(COUNT.get(n).copied().unwrap_or_default()),
            Mark::Plate(icon, text) => self.wide(text) + g.film_lip + icon.map_or(0.0, |_| g.mark + g.film_gap),
            Mark::Icon(_) | Mark::Label(_) | Mark::Alarm => g.mark,
        }
    }

    fn mark(&mut self, x: f32, y: f32, mark: Mark<'_>, ink: Color32, id: &str) {
        let g = self.s.grid;
        let side = g.mark;
        let square = |x: f32| Rect::from_min_size(pos2(x, y - side / 2.0), vec2(side, side));
        let corner = CornerRadius::same(2);
        match mark {
            Mark::Icon(icon) => self.icon(square(x).center(), side, icon, ink),
            Mark::Stars(n) => {
                for i in 0..n {
                    self.icon(square(x + i as f32 * (side - g.line)).center(), side, Icon::StarFilled, ink);
                }
            }
            Mark::Rating(n) => {
                let text = COUNT.get(n).copied().unwrap_or_default();
                self.icon(square(x).center(), side, Icon::StarFilled, ink);
                let room = Rect::from_min_size(pos2(x + side, y - side / 2.0), vec2(self.wide(text), side));
                self.text(room, Align::Min, y, Text { color: ink, ..self.body() }, text);
            }
            Mark::Label(i) => {
                if let Some(color) = self.s.labels.get(i) {
                    // a dark edge keeps the colour clear of every grey and of a light foot
                    let p = self.p();
                    p.add(paint::plate(p, square(x), corner, self.s.badge, self.s.badge));
                    p.add(paint::plate(p, square(x).shrink(g.line), CornerRadius::same(1), *color, *color));
                }
            }
            Mark::Alarm => {
                let p = self.p();
                p.add(paint::plate(p, square(x).expand(g.line), corner, self.s.alarm, self.s.alarm));
                self.icon(square(x).center(), side, Icon::Warning, self.s.ink);
            }
            Mark::Plate(icon, text) => {
                let r = Rect::from_min_size(pos2(x, y - side / 2.0 - g.line), vec2(self.mark_w(mark), side + 2.0 * g.line));
                let over = self.shown.iter().any(|(n, s)| *s == State::Hover && n.strip_suffix(":stack") == Some(id));
                let [_, lit, ..] = self.s.scroll;
                let plate = if over { lit } else { self.s.badge };
                self.p().add(paint::plate(self.p(), r, corner, plate, plate));
                let mut from = r.left() + g.film_gap;
                if let Some(icon) = icon {
                    self.icon(pos2(from + side / 2.0, y), side, icon, self.s.ink);
                    from += side + g.film_gap;
                }
                let room = Rect::from_min_max(pos2(from, r.top()), r.max);
                let t = self.body();
                self.text(room, Align::Min, y, t, text);
            }
        }
    }
}

/// What the strip's own line says.
pub struct Source<'a> {
    pub from: &'a str,
    pub photos: &'a str,
    pub selected: &'a str,
    pub open: &'a str,
}

/// The whole strip in `rect`: where the photos come from, the cells, and the bar that moves them. `edge` is the top
/// edge, which resizes it.
pub fn strip(k: &mut Kit<'_>, rect: Rect, source: &Source<'_>, shots: &[Film<'_>], at: [f32; 2], edge: State) {
    let g = k.s.grid;
    let size = Size::of(k.s, rect.height());
    let head = rect.with_max_y(rect.top() + g.film_head);
    k.p().add(paint::block(k.p(), rect, k.s.canvas));
    k.p().add(paint::block(k.p(), head, k.s.panel));
    let color = match edge {
        State::Pressed => k.s.focus,
        State::Hover => k.s.icon,
        _ => k.s.seam,
    };
    k.p().add(paint::block(k.p(), rect.with_max_y(rect.top() + g.film_gap), color));
    let mut line = k.line(head.translate(vec2(0.0, g.line)), g.number_h);
    let (strong, dim, body) = (k.strong(), k.dim(), k.body());
    let r = line.take(k.wide(source.from) + g.margin);
    k.text(r, Align::Min, r.center().y, strong, source.from);
    for (t, text) in [(dim, source.photos), (dim, source.selected), (body, source.open)] {
        k.word(&mut line, t, text);
        line.left += g.gutter;
    }
    cells(k, Rect::from_min_max(head.left_bottom(), rect.max), &size, shots);
    let low = rect.bottom() - g.film_lip;
    let lane = Rect::from_min_max(pos2(rect.left() + g.film_lip, low - g.scroll_w), pos2(rect.right() - g.film_lip, low));
    k.scroll(lane, "filmScroll", at);
}

/// The photos side by side from the left of `room`, the last one cut by its edge.
pub(crate) fn cells(k: &mut Kit<'_>, room: Rect, size: &Size, shots: &[Film<'_>]) {
    let mut child = k.ui.new_child(UiBuilder::new().id_salt("film").max_rect(room));
    child.set_clip_rect(room);
    let mut cut = Log::default();
    for (i, f) in shots.iter().enumerate() {
        let r = Rect::from_min_size(pos2(room.left() + i as f32 * size.pitch(k.s), room.top()), size.cell);
        if r.left() >= room.right() {
            break;
        }
        let whole = r.right() <= room.right();
        let mut film = Kit { s: k.s, ui: &mut child, log: if whole { &mut *k.log } else { &mut cut }, shown: k.shown };
        film.film(r, &format!("film:{}", f.name), f, size);
    }
}
