//! The sheet of parts: each one in every state it has, then the surfaces that hold them.

use egui::{Align, Color32, CornerRadius, Rect, Sense, Ui, pos2, vec2};

use crate::icons::Icon;
use crate::kit::{CHOSEN, Is, Kit, Log, Mark, OFF, PLAIN, Slider, Text};
use crate::paint;
use crate::style::{State, Style, Track};

pub const SIZE: [f32; 2] = [1088.0, 904.0];

const NAMES: f32 = 112.0;
const CELL: f32 = 156.0;

struct Sheet<'a> {
    k: Kit<'a>,
    y: f32,
}

pub fn show(ui: &mut Ui, s: &Style, log: &mut Log) {
    let area = ui.max_rect();
    ui.painter().add(paint::block(ui.painter(), area, s.panel));
    let mut sheet = Sheet { k: Kit { s, ui, log, shown: &[] }, y: s.grid.margin };
    sheet.states();
    sheet.surfaces();
}

fn is(state: State) -> Is {
    match state {
        State::Disabled => OFF,
        State::Selected => CHOSEN,
        _ => PLAIN,
    }
}

impl Sheet<'_> {
    fn x(&self, col: usize) -> f32 {
        self.k.s.grid.margin + NAMES + self.k.s.grid.gutter + CELL * col as f32
    }

    /// One part: its name in the first column, then a cell for each of its states.
    fn row(&mut self, name: &str, h: f32, states: &[State], mut draw: impl FnMut(&mut Kit<'_>, Rect, &str, State)) {
        let g = self.k.s.grid;
        let y = self.y + h / 2.0;
        let names = Rect::from_min_size(pos2(g.margin, self.y), vec2(NAMES, h));
        let t = self.k.body();
        self.k.text(names, Align::Max, y, t, name);
        for (col, state) in State::ALL.iter().enumerate() {
            if !states.contains(state) {
                continue;
            }
            let id = format!("{name}:{col}");
            let cell = Rect::from_min_size(pos2(self.x(col), self.y), vec2(CELL - 3.0 * g.step, h));
            let shown = [(id.as_str(), *state)];
            let mut k = Kit { s: self.k.s, ui: &mut *self.k.ui, log: &mut *self.k.log, shown: &shown };
            draw(&mut k, cell, &id, *state);
        }
        self.y += h + g.pad;
    }

    fn states(&mut self) {
        let g = self.k.s.grid;
        let most = [State::Normal, State::Hover, State::Pressed, State::Focused, State::Disabled];
        let head = self.y + g.control_h / 2.0;
        for (col, state) in State::ALL.iter().enumerate() {
            let t = self.k.strong();
            let cell = Rect::from_min_size(pos2(self.x(col), self.y), vec2(CELL - 3.0 * g.step, g.control_h));
            self.k.text(cell, Align::Min, head, t, state.name());
        }
        self.y += g.control_h;
        paint::rule(self.k.p(), self.k.s, g.margin, SIZE[0] - g.margin, self.y);
        self.y += g.gutter;

        self.row("Button", g.control_h, &State::ALL, |k, r, id, st| {
            k.key(r, id, Mark::Text("Auto Sync"), is(st));
        });
        self.row("Tool", g.form_row, &State::ALL, |k, r, id, st| {
            let w = r.width() / 3.0;
            for (i, (icon, name)) in [(Icon::Sliders, "Edit"), (Icon::Crop, "Crop"), (Icon::Mask, "Masking")].into_iter().enumerate() {
                let key = Rect::from_min_size(pos2(r.left() + w * i as f32, r.top()), vec2(w - g.step, r.height()));
                let id = if i == 0 { id.to_owned() } else { format!("{id}:{i}") };
                k.key(key, &id, Mark::Icon(icon, name), if i == 0 || st == State::Disabled { is(st) } else { PLAIN });
            }
        });
        self.row("Switch of two", g.control_h, &State::ALL, |k, r, id, st| {
            // the first key shows the state; in Selected it is the chosen one
            let first = format!("{id}:0");
            let shown = [(first.as_str(), st)];
            let mut k = Kit { s: k.s, ui: &mut *k.ui, log: &mut *k.log, shown: &shown };
            let chosen = if st == State::Selected { Some(0) } else { Some(1) };
            k.segments(r, id, &[Mark::Text("Mixer"), Mark::Text("Point Color")], chosen, st != State::Disabled);
        });
        self.row("Section header", g.header_h, &State::ALL, |k, r, id, st| {
            k.header(r.left(), r.top(), r.width(), id, "Color Mixer", st == State::Selected, is(st));
        });
        self.row("Drop-down", g.control_h, &most, |k, r, id, st| {
            k.dropdown(r, id, "Craft Colour", is(st));
        });
        self.row("Text field", g.control_h, &most, |k, r, id, st| {
            let (text, hint) = if st == State::Focused { ("Smith wed", false) } else { ("Search presets", true) };
            k.field(r, id, text, hint, is(st));
        });
        self.row("Number field", g.control_h, &most, |k, r, _, st| {
            let cell = Rect::from_min_size(r.min, vec2(g.number_w, r.height()));
            if k.s.lane.a() > 0 {
                k.p().add(paint::face(k.p(), cell.expand(g.line), k.round(), &k.s.tray));
                k.p().add(paint::block(k.p(), cell, k.s.lane));
            }
            k.number(cell, "+12", st);
        });
        self.row("Tick box", g.control_h, &State::ALL, |k, r, id, st| {
            let mut on = st == State::Selected;
            k.tick(r.left(), r.center().y, id, "Original Photo", false, &mut on, is(st));
        });
        self.row("Radio", g.control_h, &State::ALL, radio);
        self.row("On and off", g.control_h, &State::ALL, |k, r, id, st| {
            let mut on = st == State::Selected;
            let slot = Rect::from_min_size(pos2(r.left(), r.center().y - g.switch_h / 2.0), vec2(g.switch_w, g.switch_h));
            k.switch(slot, id, "Auto Sync", &mut on, is(st));
        });
        self.row("List row", g.list_row, &State::ALL, |k, r, id, st| {
            list_row(k, r, id, st, None, "Sunset Portraits", "128");
        });
        self.row("Tree row", g.list_row, &State::ALL, |k, r, id, st| {
            list_row(k, r, id, st, Some((0, true)), "Weddings", "4,210");
        });
        self.row("Stars", g.control_h, &[State::Normal, State::Hover, State::Selected, State::Disabled], |k, r, _, st| {
            let lit = if st == State::Selected { 4 } else { 0 };
            for i in 0..5 {
                let c = pos2(r.left() + g.icon / 2.0 + i as f32 * (g.icon + g.step), r.center().y);
                let (icon, color) = match st {
                    State::Disabled => (Icon::Star, k.s.ink_off),
                    State::Hover if i < 3 => (Icon::Star, k.s.ink),
                    _ if i < lit => (Icon::StarFilled, k.s.ink),
                    _ => (Icon::Star, k.s.icon),
                };
                k.icon(c, g.icon, icon, color);
            }
        });
        self.row("Flags, labels", g.control_h, &[State::Normal, State::Hover, State::Selected, State::Disabled], chips);

        // the slider needs the panel's width: one state a row, in the panel's own columns
        let wide = [
            (State::Normal, "Normal"),
            (State::Hover, "Hover"),
            (State::Pressed, "Dragged"),
            (State::Focused, "Typing"),
            (State::Disabled, "Disabled"),
        ];
        self.y += g.step;
        paint::rule(self.k.p(), self.k.s, g.margin, SIZE[0] - g.margin, self.y);
        self.y += g.gutter;
        let top = self.y;
        let titles = [("Slider, default in the middle", -100.0, 24.0), ("Slider, default at the left", 0.0, 40.0)];
        for (side, (title, min, value)) in titles.into_iter().enumerate() {
            let x = side as f32 * (SIZE[0] / 2.0);
            let t = self.k.strong();
            let room = Rect::from_min_size(pos2(x + g.margin, top), vec2(g.panel_w() - 2.0 * g.margin, g.control_h));
            self.k.text(room, Align::Min, room.center().y, t, title);
            let specs = wide.map(|(_, name)| Slider {
                id: name,
                label: name,
                min,
                max: 100.0,
                reset: 0.0,
                rest: Some(0.0),
                decimals: 0,
                signed: min < 0.0,
                log: false,
                track: Track::Rise,
            });
            let shown: Vec<(&str, State)> = wide.iter().filter(|(s, _)| *s != State::Normal).map(|(s, n)| (*n, *s)).collect();
            let mut values = wide.iter().map(|(_, n)| (*n, value)).collect();
            let mut child = self.k.ui.new_child(egui::UiBuilder::new().id_salt(title).max_rect(self.k.ui.max_rect()));
            let mut k = Kit { s: self.k.s, ui: &mut child, log: &mut *self.k.log, shown: &shown };
            k.sliders(x, top + g.caption_first, &[&specs], &mut values, &["Disabled"]);
        }
        self.y = top + g.caption_first + g.slider_row * wide.len() as f32 + g.gutter;
        paint::rule(self.k.p(), self.k.s, g.margin, SIZE[0] - g.margin, self.y);
        self.y += g.gutter;
    }

    fn surfaces(&mut self) {
        let g = self.k.s.grid;
        let top = self.y;
        let col = (SIZE[0] - 2.0 * g.margin - 3.0 * g.gutter) / 4.0;
        let x = |i: f32| g.margin + i * (col + g.gutter);
        let h = SIZE[1] - top - g.margin - g.step;
        let body = self.k.body();
        let strong = self.k.strong();

        // list: a sunken well of 20 px rows, one chosen
        let list = Rect::from_min_size(pos2(x(0.0), top), vec2(col, h));
        self.title(list, "List and tree");
        let list = list.with_min_y(top + g.caption_first);
        let p = self.k.p();
        p.add(paint::face(p, list, self.k.round(), &self.k.s.tray));
        let rows: [(u8, Option<bool>, &str, &str, State); 12] = [
            (0, Some(true), "2026 Weddings", "4,210", State::Normal),
            (1, Some(false), "Alice and Tom", "1,182", State::Normal),
            (1, Some(true), "Maya and Ravi", "1,640", State::Normal),
            (2, None, "Ceremony", "512", State::Selected),
            (2, None, "Drone", "64", State::Hover),
            (2, None, "Reception", "1,064", State::Normal),
            (1, Some(false), "Nora and Finn, the long weekend by the lake", "1,388", State::Normal),
            (0, Some(false), "2025 Weddings", "9,377", State::Normal),
            (0, Some(false), "Portraits", "2,045", State::Normal),
            (0, Some(false), "Family", "1,320", State::Normal),
            (0, Some(false), "Events", "3,118", State::Normal),
            (0, Some(false), "Travel", "816", State::Disabled),
        ];
        for (i, (depth, open, name, count, st)) in rows.into_iter().enumerate() {
            let r =
                Rect::from_min_size(pos2(list.left() + g.line, list.top() + g.step + g.list_row * i as f32), vec2(col - 2.0 * g.line, g.list_row));
            let id = format!("tree:{i}");
            let shown = [(id.as_str(), st)];
            let mut k = Kit { s: self.k.s, ui: &mut *self.k.ui, log: &mut *self.k.log, shown: &shown };
            list_row(&mut k, r, &id, st, Some(open.map_or((depth + 100, false), |fold| (depth, fold))), name, count);
        }

        // group, photo well, progress
        let group = Rect::from_min_size(pos2(x(1.0), top), vec2(col, h));
        self.title(group, "Photo well and progress");
        let well = Rect::from_min_size(pos2(group.left(), top + g.caption_first), vec2(col, 2.0 * g.histogram_h - 4.0 * g.form_row));
        let p = self.k.p();
        p.add(paint::face(p, well, self.k.round(), &self.k.s.well));
        photo(&self.k, well.shrink(g.step));
        let mut y = well.bottom() + g.gutter;
        for (name, share) in [("Exporting 18 of 42", 0.43), ("Building previews", 0.82)] {
            let line = Rect::from_min_size(pos2(group.left(), y), vec2(col, g.control_h));
            self.k.text(line, Align::Min, line.center().y, body, name);
            y += g.control_h;
            let bar = Rect::from_min_size(pos2(group.left(), y), vec2(col, g.pad));
            let p = self.k.p();
            p.add(paint::face(p, bar, CornerRadius::same(2), &self.k.s.field.normal));
            let full = bar.shrink(g.line);
            p.add(paint::plate(
                p,
                full.with_max_x((full.left() + full.width() * share).round()),
                CornerRadius::same(1),
                self.k.s.accent,
                self.k.s.accent,
            ));
            y += g.pad + g.step;
        }

        // a window: title, form rows, and its buttons in one grid
        let win = Rect::from_min_size(pos2(x(2.0), top), vec2(col, h));
        self.title(win, "Window");
        let win = Rect::from_min_size(pos2(win.left(), top + g.caption_first), vec2(col, h - g.caption_first));
        self.float(win);
        let bar = win.with_max_y(win.top() + g.header_h).shrink(g.line);
        let p = self.k.p();
        p.add(paint::face(p, bar, CornerRadius { nw: 1, ne: 1, sw: 0, se: 0 }, &self.k.s.header.normal));
        p.add(paint::block(p, Rect::from_min_max(pos2(bar.left(), bar.bottom()), pos2(bar.right(), bar.bottom() + g.line)), self.k.s.seam));
        let t = Text { size: self.k.s.text.window, ..body };
        self.k.text(bar.shrink2(vec2(g.gutter - g.line, 0.0)), Align::Min, bar.center().y, t, "Export");
        self.k.icon(pos2(bar.right() - g.gutter - g.line, bar.center().y), g.icon, Icon::Close, self.k.s.icon);
        let mut y = win.top() + g.header_h + g.gutter;
        let label_w = g.label_w - g.gutter;
        let from = win.left() + g.gutter + label_w + g.pad;
        for (i, (name, value, unit)) in
            [("Format", "JPEG", false), ("Quality", "92", true), ("Long edge", "3600 px", true), ("Name", "Maya and Ravi", true)]
                .into_iter()
                .enumerate()
        {
            let row = y + g.control_h / 2.0;
            let label = Rect::from_min_size(pos2(win.left() + g.gutter, y), vec2(label_w, g.control_h));
            self.k.text(label, Align::Max, row, body, name);
            let control = Rect::from_min_max(pos2(from, y), pos2(win.right() - g.gutter, y + g.control_h));
            if unit {
                self.k.field(control, &format!("export:{i}"), value, false, PLAIN);
            } else {
                self.k.dropdown(control, &format!("export:{i}"), value, PLAIN);
            }
            y += g.form_row;
        }
        let mut sharpen = true;
        self.k.tick(from, y + g.control_h / 2.0, "export:sharpen", "Sharpen for screen", false, &mut sharpen, PLAIN);
        let w = (win.right() - g.gutter - from - g.step) / 2.0;
        let low = win.bottom() - g.gutter - g.control_h;
        self.k.key(Rect::from_min_size(pos2(from, low), vec2(w, g.control_h)), "export:cancel", Mark::Text("Cancel"), PLAIN);
        self.k.key(Rect::from_min_size(pos2(from + w + g.step, low), vec2(w, g.control_h)), "export:go", Mark::Text("Export"), CHOSEN);

        // menu and tooltip
        let menu = Rect::from_min_size(pos2(x(3.0), top), vec2(col, h));
        self.title(menu, "Menu and tooltip");
        let items = [
            ("Copy Settings…", "Ctrl+Shift+C", State::Normal),
            ("Paste Settings", "Ctrl+Shift+V", State::Selected),
            ("Sync Settings…", "Ctrl+Shift+S", State::Normal),
            ("Reset", "Ctrl+Shift+R", State::Normal),
            ("Match Exposures", "", State::Disabled),
        ];
        let menu = Rect::from_min_size(pos2(menu.left(), top + g.caption_first), vec2(col, g.form_row * items.len() as f32 + 2.0 * g.step));
        self.float(menu);
        for (i, (name, keys, st)) in items.into_iter().enumerate() {
            let r =
                Rect::from_min_size(pos2(menu.left() + g.step, menu.top() + g.step + g.form_row * i as f32), vec2(col - 2.0 * g.step, g.form_row));
            if st == State::Selected {
                let p = self.k.p();
                p.add(paint::plate(p, r, CornerRadius::same(2), self.k.s.key.selected.top, self.k.s.key.selected.bottom));
            }
            let room = r.shrink2(vec2(g.pad, 0.0));
            let ink = self.k.ink(st);
            self.k.text(room, Align::Min, r.center().y, Text { color: ink, ..body }, name);
            let t = if st == State::Selected { body } else { self.k.dim() };
            self.k.text(room, Align::Max, r.center().y, t, keys);
        }
        let tip = Rect::from_min_size(pos2(menu.left(), menu.bottom() + 2.0 * g.pad), vec2(g.histogram_h + g.form_row + g.step, g.form_row));
        self.float(tip);
        self.k.text(tip.shrink2(vec2(g.pad, 0.0)), Align::Min, tip.center().y, body, "Crop the photo (R)");
        let panel = Rect::from_min_max(pos2(menu.left(), tip.bottom() + 2.0 * g.pad), pos2(menu.right(), SIZE[1] - g.margin - g.step));
        let p = self.k.p();
        p.add(paint::face(p, panel, self.k.round(), &self.k.s.tray));
        let room = panel.shrink2(vec2(g.pad, 0.0));
        self.k.text(room, Align::Min, panel.top() + g.form_row / 2.0 + g.line, strong, "Group");
        self.k.text(room, Align::Min, panel.top() + g.form_row + g.control_h / 2.0, body, "Holds what belongs together");
    }

    fn title(&mut self, at: Rect, text: &str) {
        let g = self.k.s.grid;
        let t = self.k.strong();
        let r = at.with_max_y(at.top() + g.control_h);
        self.k.text(r, Align::Min, r.center().y, t, text);
    }

    /// A surface that floats over the app: window, menu, tooltip.
    fn float(&self, r: Rect) {
        let p = self.k.p();
        paint::shadow(p, r, self.k.s.grid.radius, self.k.s.shadow);
        p.add(paint::face(p, r, self.k.round(), &self.k.s.window));
    }
}

fn radio(k: &mut Kit<'_>, r: Rect, id: &str, st: State) {
    let g = k.s.grid;
    let ring = Rect::from_min_size(pos2(r.left(), r.center().y - g.tick / 2.0), vec2(g.tick, g.tick));
    k.touch(ring, id, Sense::click());
    let round = CornerRadius::same((g.tick / 2.0) as u8);
    let f = *k.s.field.at(st);
    let p = k.p();
    p.add(paint::plate(p, ring, round, f.edge, f.edge));
    p.add(paint::plate(p, ring.shrink(g.line), round, f.top, f.bottom));
    if st == State::Selected {
        p.add(paint::plate(p, ring.shrink(g.step - g.line), round, k.s.ink, k.s.ink));
    }
    let color = k.ink(st);
    let room = r.with_min_x(ring.right() + g.pad);
    let t = Text { color, ..k.body() };
    k.text(room, Align::Min, r.center().y, t, "All photos");
}

/// A row of a list or tree: fold arrow, folder, name, count. `fold` holds the depth and whether it is
/// open; a depth of 100 or more has nothing to open.
fn list_row(k: &mut Kit<'_>, r: Rect, id: &str, st: State, fold: Option<(u8, bool)>, name: &str, count: &str) {
    let g = k.s.grid;
    k.touch(r, id, Sense::click());
    let fill = match st {
        State::Selected => Some(k.s.key.selected),
        State::Hover => Some(k.s.key.normal),
        State::Pressed => Some(k.s.key.pressed),
        _ => None,
    };
    let p = k.p();
    if let Some(f) = fill {
        p.add(paint::plate(p, r, CornerRadius::ZERO, f.top, f.bottom));
    }
    if st == State::Focused {
        let f = crate::style::Face { top: k.s.tray.top, bottom: k.s.tray.bottom, edge: k.s.focus, under: Color32::TRANSPARENT, ..k.s.tray };
        p.add(paint::face(p, r, CornerRadius::ZERO, &f));
    }
    let ink = k.ink(st);
    let y = r.center().y;
    let mut x = r.left() + g.pad;
    if let Some((depth, open)) = fold {
        let leaf = depth >= 100;
        x += f32::from(depth % 100) * g.gutter;
        if !leaf {
            k.icon(pos2(x + g.tick / 2.0, y), g.tick, if open { Icon::ChevronDown } else { Icon::ChevronRight }, ink);
        }
        x += g.tick + g.step;
        k.icon(pos2(x + g.tick / 2.0, y), g.tick, Icon::Folder, if st == State::Disabled { k.s.ink_off } else { k.s.icon });
        x += g.tick + g.step + 2.0 * g.line;
    }
    let count_w = 2.0 * g.gutter + g.pad;
    let t = Text { color: ink, ..k.body() };
    k.text(Rect::from_min_max(pos2(x, r.top()), pos2(r.right() - g.pad - count_w - g.step, r.bottom())), Align::Min, y, t, name);
    let quiet = if st == State::Disabled {
        k.s.ink_off
    } else if st == State::Selected {
        k.s.ink
    } else {
        k.s.ink_dim
    };
    k.text(
        Rect::from_min_max(pos2(r.right() - g.pad - count_w, r.top()), pos2(r.right() - g.pad, r.bottom())),
        Align::Max,
        y,
        Text { color: quiet, ..t },
        count,
    );
}

/// Pick, reject, and the five colour labels.
fn chips(k: &mut Kit<'_>, r: Rect, id: &str, st: State) {
    let g = k.s.grid;
    let y = r.center().y;
    let quiet = match st {
        State::Disabled => k.s.ink_off,
        State::Hover => k.s.ink,
        _ => k.s.icon,
    };
    let pick = if st == State::Selected { k.s.ink } else { quiet };
    k.icon(pos2(r.left() + g.icon / 2.0, y), g.icon, Icon::FlagPickFilled, pick);
    k.icon(pos2(r.left() + g.icon * 1.5 + g.step, y), g.icon, Icon::FlagReject, quiet);
    let mut x = r.left() + 2.0 * g.icon + 4.0 * g.step;
    for (i, color) in k.s.labels.into_iter().enumerate() {
        let chip = Rect::from_min_size(pos2(x, y - g.tick / 2.0), vec2(g.tick, g.tick));
        k.touch(chip, &format!("{id}:{i}"), Sense::click());
        let c = match st {
            State::Disabled => color.lerp_to_gamma(k.s.panel, 0.65),
            State::Hover if i == 1 => paint::gain(color, 1.25),
            _ => color,
        };
        let p = k.p();
        p.add(paint::plate(p, chip, CornerRadius::same(2), c, c));
        if st == State::Selected && i == 2 {
            k.icon(chip.center(), g.tick - 2.0 * g.line, Icon::Check, k.s.ink);
        }
        x += g.tick + g.step;
    }
}

/// An invented photo: a low sun over hills, in bands.
fn photo(k: &Kit<'_>, r: Rect) {
    let p = k.p();
    let sky = [Color32::from_rgb(0x4c, 0x5e, 0x78), Color32::from_rgb(0xd8, 0xa8, 0x88)];
    p.add(paint::plate(p, r, CornerRadius::ZERO, sky[0], sky[1]));
    let sun = Rect::from_center_size(pos2(r.left() + r.width() * 0.68, r.top() + r.height() * 0.52), vec2(22.0, 22.0));
    p.add(paint::plate(p, sun, CornerRadius::same(11), Color32::from_rgb(0xff, 0xec, 0xc8), Color32::from_rgb(0xff, 0xdc, 0xa8)));
    let clip = p.with_clip_rect(r);
    for (i, shade) in
        [Color32::from_rgb(0x70, 0x66, 0x70), Color32::from_rgb(0x44, 0x46, 0x50), Color32::from_rgb(0x20, 0x26, 0x2a)].into_iter().enumerate()
    {
        let i = i as f32;
        let mut mesh = egui::Mesh::default();
        for n in 0..=64u32 {
            let t = n as f32 / 64.0;
            let y = r.top() + r.height() * (0.58 + 0.14 * i + 0.06 * (t * (5.0 + i * 3.0) + i * 2.0).sin() + 0.02 * (t * 23.0 + i).sin());
            let x = r.left() + r.width() * t;
            mesh.colored_vertex(pos2(x, y), shade);
            mesh.colored_vertex(pos2(x, r.bottom()), shade);
            if n > 0 {
                let k = 2 * n;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k - 1, k, k + 1);
            }
        }
        clip.add(egui::Shape::mesh(mesh));
    }
}
