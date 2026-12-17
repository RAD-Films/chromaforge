//! The slider handles side by side: the same rows with each handle, and every handle drawn large.

use std::collections::BTreeMap;

use egui::{Align, Color32, CornerRadius, Pos2, Rect, Ui, UiBuilder, pos2, vec2};

use crate::kit::{Kit, Log, Slider, Text};
use crate::paint::{self, Grip};
use crate::style::{C, Family, GREEN, HANDLES, ORANGE, State, Style, TEMP, TINT, TODAY_ON_C, Track, trial, with_handle};

/// Every handle on style C, with its name: today's, C's own, then the new ones.
pub fn looks() -> Vec<(String, Style)> {
    let new = HANDLES.iter().enumerate().map(|(i, (name, thumb))| (format!("{}  {name}", i + 1), with_handle(C, *thumb)));
    [("Today".to_owned(), TODAY_ON_C), ("C, fader cap".to_owned(), C)].into_iter().chain(new).collect()
}

const fn row(id: &'static str, label: &'static str, track: Track) -> Slider {
    Slider { id, label, min: -100.0, max: 100.0, reset: 0.0, rest: Some(0.0), decimals: 0, signed: true, log: false, track }
}
const fn from_left(id: &'static str, label: &'static str, max: f32, reset: f32, track: Track) -> Slider {
    Slider { min: 0.0, max, reset, rest: Some(reset), signed: false, ..row(id, label, track) }
}

/// The rows every block shows, in the panel's own groups.
const ROWS: [&[Slider]; 5] = [
    &[
        Slider { min: 2000.0, max: 50000.0, reset: 5458.0, rest: None, signed: false, log: true, ..row("temp", "Temp", TEMP) },
        Slider { min: -150.0, max: 150.0, rest: None, ..row("tint", "Tint", TINT) },
    ],
    &[Slider { min: -5.0, max: 5.0, decimals: 2, ..row("exposure", "Exposure", Track::Rise) }, row("contrast", "Contrast", Track::Fall)],
    &[row("highlights", "Highlights", Track::Rise), row("shadows", "Shadows", Track::Rise), row("dehaze", "Dehaze", Track::Plain)],
    &[row("orange", "Orange", ORANGE), row("green", "Green", GREEN)],
    &[from_left("sharpen", "Amount", 150.0, 40.0, Track::Rise), from_left("masking", "Masking", 100.0, 0.0, Track::Fall)],
];
const VALUES: [(&str, f32); 8] = [
    ("temp", 5458.0),
    ("tint", 15.0),
    ("exposure", 0.35),
    ("highlights", -42.0),
    ("shadows", 18.0),
    ("blacks", -6.0),
    ("orange", -8.0),
    ("green", -20.0),
];
const SHOWN: &[(&str, State)] = &[("exposure", State::Hover), ("highlights", State::Pressed)];

/// The same rows with Blacks, whose small move is the hardest to see.
const ROWS_2: [&[Slider]; 5] = [
    ROWS[0],
    ROWS[1],
    &[
        row("highlights", "Highlights", Track::Rise),
        row("shadows", "Shadows", Track::Rise),
        row("blacks", "Blacks", Track::Rise),
        row("dehaze", "Dehaze", Track::Plain),
    ],
    ROWS[3],
    ROWS[4],
];

/// What a sheet shows: its handles, the rows in each block, and how many blocks stand side by side.
pub struct Sheet {
    pub looks: Vec<(String, Style)>,
    rows: &'static [&'static [Slider]],
    across: usize,
    base: Style,
}

/// Today's handle, C's and the first five, on style C.
pub fn first() -> Sheet {
    Sheet { looks: looks(), rows: &ROWS, across: 4, base: C }
}

/// A handle and its variations, on B at 21 px rows with the trail.
pub fn family(f: &Family) -> Sheet {
    let base = trial();
    let looks = std::iter::once(&f.original)
        .chain(&f.variations)
        .map(|(name, thumb)| ((*name).to_owned(), Style { cap_index: C.cap_index, ..with_handle(base, *thumb) }));
    Sheet { looks: looks.collect(), rows: &ROWS_2, across: 3, base }
}

const KEY: [&str; 6] = [
    "In every block",
    "Exposure is hovered",
    "Highlights is being dragged",
    "Dehaze is disabled",
    "Temp, Contrast, Amount and Masking are at their default",
    "All other values have moved",
];

impl Sheet {
    fn block_h(&self) -> f32 {
        let g = self.base.grid;
        let rows: usize = self.rows.iter().map(|set| set.len()).sum();
        g.tick_row + g.step + g.slider_row * rows as f32 + g.divide * (self.rows.len() - 1) as f32 + 2.0 * g.gutter
    }

    pub fn size(&self) -> [f32; 2] {
        let down = self.looks.len().div_ceil(self.across) as f32;
        [self.base.grid.panel_w() * self.across as f32, self.block_h() * down + self.base.grid.gutter]
    }

    /// Where block `i` starts.
    fn corner(&self, area: Rect, i: usize) -> Pos2 {
        let (col, line) = ((i % self.across) as f32, (i / self.across) as f32);
        area.min + vec2(col * self.base.grid.panel_w(), self.base.grid.gutter + line * self.block_h())
    }

    /// One block per handle, each as wide as the panel, so every track has its real length.
    pub fn show(&self, ui: &mut Ui, log: &mut Log) {
        let area = ui.max_rect();
        let g = self.base.grid;
        ui.painter().add(paint::block(ui.painter(), area, self.base.panel));
        for (i, (name, s)) in self.looks.iter().enumerate() {
            let Pos2 { x, y } = self.corner(area, i);
            let mut cell = ui.new_child(UiBuilder::new().max_rect(area).id_salt(("block", i)));
            let mut k = Kit { s, ui: &mut cell, log, shown: SHOWN };
            let room = Rect::from_min_size(pos2(x + g.control_x(), y), vec2(g.control_w, g.tick_row));
            let strong = k.strong();
            k.text(room, Align::Min, room.center().y, strong, name);
            let mut values = BTreeMap::from(VALUES);
            let mut top = y + g.tick_row + g.step;
            for set in self.rows {
                let place = k.under();
                let end = k.sliders(x, top, &[set], &mut values, &["dehaze"]);
                k.tray(place, x, top - g.step, end + g.step, None);
                top = end + g.divide;
            }
        }
        // the free place after the last block says what the rows show
        let n = self.looks.len();
        if !n.is_multiple_of(self.across) {
            let Pos2 { x, y } = self.corner(area, n);
            let mut k = Kit { s: &self.base, ui, log, shown: &[] };
            for (i, text) in KEY.iter().enumerate() {
                let room = Rect::from_min_size(pos2(x + g.control_x(), y + 6.0 * g.step * i as f32), vec2(g.control_w, g.tick_row));
                let look = if i == 0 { k.strong() } else { k.body() };
                k.text(room, Align::Min, room.center().y, look, text);
            }
        }
    }
}

/// How large [`closeup`] is drawn.
pub const CLOSE: f32 = 8.0;
const CELL: [f32; 2] = [27.0, 22.0];
const NAME_W: f32 = 30.0;
const EDGE: f32 = 3.0;
const HEAD: f32 = 7.0;

/// The grey of a plain track.
pub const PLAIN_TRACK: Color32 = Color32::from_rgb(0x8a, 0x8a, 0x8a);

/// The size of [`closeup`].
pub fn closeup_size(sheet: &Sheet) -> [f32; 2] {
    [NAME_W + CELL[0] * 5.0 + 2.0 * EDGE, HEAD + CELL[1] * sheet.looks.len() as f32 + EDGE]
}

/// Every handle alone on a short piece of track of one `colour`, in each state.
pub fn closeup(ui: &mut Ui, sheet: &Sheet, colour: Color32, log: &mut Log) {
    let area = ui.max_rect();
    ui.painter().add(paint::block(ui.painter(), area, sheet.base.panel));
    // labels at the kit's reading size on the finished picture, not eight times larger
    let small = Text { size: 2.0 * C.text.title / CLOSE, strong: false, color: C.ink };
    let states = [
        ("At default", State::Normal, false),
        ("Normal", State::Normal, true),
        ("Hover", State::Hover, true),
        ("Dragged", State::Pressed, true),
        ("Disabled", State::Disabled, true),
    ];
    let left = area.left() + EDGE + NAME_W;
    for (i, (name, s)) in sheet.looks.iter().enumerate() {
        let top = area.top() + HEAD + CELL[1] * i as f32;
        let mut k = Kit { s, ui, log, shown: &[] };
        let y = top + CELL[1] / 2.0;
        k.text(Rect::from_min_max(pos2(area.left() + EDGE, top), pos2(left, top + CELL[1])), Align::Min, y, small, name);
        for (j, (title, state, moved)) in states.into_iter().enumerate() {
            let cell = Rect::from_min_size(pos2(left + CELL[0] * j as f32, top), vec2(CELL[0], CELL[1]));
            if i == 0 {
                let head = Rect::from_min_max(pos2(cell.left(), area.top()), pos2(cell.right(), top));
                k.text(head, Align::Center, head.center().y, small, title);
            }
            let p = k.p();
            let bay = cell.shrink(0.5);
            p.add(paint::face(p, bay, CornerRadius::same(1), &s.tray));
            let track = Rect::from_center_size(cell.center(), vec2(CELL[0] - 4.0, s.grid.track_h));
            let stops = [colour; 2];
            let rest = if moved { 0.0 } else { 0.5 };
            paint::track(p, s, track, &stops, Some(rest), 0.5, state != State::Disabled);
            paint::thumb(p, s, cell.center().x, y, Grip { state, moved, colour: stops[0] });
        }
    }
}
