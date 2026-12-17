//! Every part of the design in every condition it can have, at real size: controls, sliders, and lists
//! with everything that floats.

use egui::{Align, CornerRadius, Rect, Ui, pos2, vec2};

use crate::icons::Icon;
use crate::kit::{CHOSEN, Is, Kit, Log, Mark, OFF, PLAIN, Slider};
use crate::masks;
use crate::paint;
use crate::panel::Panel;
use crate::photo::{self, Area};
use crate::pieces::{Cell, Item, Row, Tail};
use crate::style::{self, State, Style, Track};

/// The first sheet: a column for the names and one for each condition.
const NAMES: f32 = 112.0;
const CELL: f32 = 156.0;
const CONDITIONS: [&str; 7] = ["Normal", "Hover", "Pressed", "Focused, typing", "Selected", "Disabled", "Error"];
pub const CONTROLS_W: f32 = 12.0 + NAMES + 12.0 + 7.0 * CELL;
pub const SLIDERS_W: f32 = 3.0 * 450.0;
pub const LISTS_W: f32 = 12.0 + 2.0 * (268.0 + 12.0) + 504.0 + 12.0 + 320.0 + 12.0;

fn is(state: State) -> Is {
    match state {
        State::Disabled => OFF,
        State::Selected => CHOSEN,
        _ => PLAIN,
    }
}

struct Sheet<'a> {
    k: Kit<'a>,
    y: f32,
}

/// What one cell of the first sheet shows.
#[derive(Clone, Copy)]
struct Show {
    state: State,
    error: bool,
}

const N: &[usize] = &[0];
const LIVE: &[usize] = &[0, 1, 2, 3, 5];
const EACH: &[usize] = &[0, 1, 2, 3, 4, 5];
const TYPED: &[usize] = &[0, 1, 3, 5, 6];

impl Sheet<'_> {
    fn line(&mut self, name: &str, h: f32, cells: &[usize], mut draw: impl FnMut(&mut Kit<'_>, Rect, &str, Show)) {
        let g = self.k.s.grid;
        let t = self.k.body();
        // level with the part, or with the first line of a tall one
        let y = self.y + (if h > g.header_h { g.control_h } else { h } / 2.0).round();
        self.k.text(Rect::from_min_size(pos2(g.margin, self.y), vec2(NAMES, h)), Align::Max, y, t, name);
        for col in cells {
            let show = Show { state: State::ALL.get(*col).copied().unwrap_or(State::Normal), error: *col == 6 };
            let id = format!("{name}:{col}");
            let left = g.margin + NAMES + g.gutter + CELL * *col as f32;
            let cell = Rect::from_min_size(pos2(left, self.y), vec2(CELL - g.gutter, h));
            // a forced state also reaches the first key of a joined row
            let first = format!("{id}:0");
            let shown = [(id.as_str(), show.state), (first.as_str(), show.state)];
            let mut k = Kit { s: self.k.s, ui: &mut *self.k.ui, log: &mut *self.k.log, shown: &shown };
            draw(&mut k, cell, &id, show);
        }
        self.y += h + g.pad;
    }

    /// A line between two families of parts.
    fn part(&mut self) {
        let g = self.k.s.grid;
        self.k.divider(g.margin, CONTROLS_W - g.margin, self.y - g.line);
        self.y += g.pad;
    }
}

/// Keys, fields, choices and marks.
pub fn controls(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    ui.painter().add(paint::block(ui.painter(), ui.max_rect(), s.panel));
    let mut sheet = Sheet { k: Kit { s, ui, log, shown: &[] }, y: g.pad };
    for (col, name) in CONDITIONS.iter().enumerate() {
        let room = Rect::from_min_size(pos2(g.margin + NAMES + g.gutter + CELL * col as f32, sheet.y), vec2(CELL - g.gutter, g.control_h));
        let t = sheet.k.strong();
        sheet.k.text(room, Align::Min, room.center().y, t, name);
    }
    sheet.y += g.control_h + g.pad;
    sheet.part();

    let h = g.control_h;
    sheet.line("Button", h, EACH, |k, r, id, c| {
        k.key(r.with_max_x(r.center().x), id, Mark::Text("Auto"), is(c.state));
    });
    sheet.line("Default button", h, LIVE, |k, r, id, c| {
        k.go(r.with_max_x(r.center().x), id, "Export", is(c.state));
    });
    sheet.line("Joined buttons", h, EACH, |k, r, id, c| {
        let chosen = if c.state == State::Selected { 0 } else { 2 };
        k.segments(r, id, &[Mark::Text("Hue"), Mark::Text("Sat"), Mark::Text("Lum")], Some(chosen), c.state != State::Disabled);
    });
    sheet.line("Modules", g.form_row, EACH, |k, r, id, c| {
        let mut k = Kit { s: &style::MODULES, ui: &mut *k.ui, log: &mut *k.log, shown: k.shown };
        let chosen = usize::from(c.state != State::Selected);
        k.segments(r, id, &[Mark::Text("Map"), Mark::Text("Library")], Some(chosen), c.state != State::Disabled);
    });
    sheet.line("Buttons with icons", g.form_row, EACH, |k, r, id, c| {
        let chosen = (c.state == State::Selected).then_some(0);
        k.segments(r, id, &[Mark::Both(Icon::Brush, "Brush"), Mark::Both(Icon::Linear, "Linear")], chosen, c.state != State::Disabled);
    });
    sheet.line("Tool strip", g.form_row, EACH, |k, r, id, c| {
        let tools = [Icon::Sliders, Icon::Crop, Icon::Eraser, Icon::RedEye, Icon::Mask, Icon::Reset].map(|i| Mark::Icon(i, "Tool"));
        k.segments(r, id, &tools, Some(if c.state == State::Selected { 0 } else { 4 }), c.state != State::Disabled);
    });
    let square = |r: Rect| r.with_max_x(r.left() + h);
    sheet.line("Icon button", h, EACH, |k, r, id, c| {
        k.key(square(r), id, Mark::Icon(Icon::Plus, "Add"), is(c.state));
    });
    sheet.line("Pick on photo", h, EACH, |k, r, id, c| {
        k.key(square(r), id, Mark::Icon(k.s.on_photo, "Drag on the photo to adjust the tone under the pointer"), is(c.state));
    });
    sheet.line("Pick white balance", h, EACH, |k, r, id, c| {
        k.key(square(r), id, Mark::Icon(Icon::Picker, "Pick a neutral colour on the photo"), is(c.state));
    });
    sheet.line("Tabs on a card", h + g.tick_row, &[0, 1, 2, 3, 4], |k, r, id, c| {
        let top = r.top() + g.control_h;
        let p = k.p();
        p.add(paint::face(p, r.with_min_y(top), CornerRadius { nw: 0, ne: 0, ..k.round() }, &k.s.tray));
        k.tabs_at([r.left(), r.right()], top, id, &["Mixer", "Points"], usize::from(c.state != State::Selected));
    });
    sheet.line("Section, closed", g.header_h, LIVE, |k, r, id, c| {
        k.header(r.left(), r.top(), r.width(), id, "Tone Curve", false, is(c.state));
    });
    sheet.line("Section, open", g.header_h, LIVE, |k, r, id, c| {
        k.header(r.left(), r.top(), r.width(), id, "Basic", true, is(c.state));
    });
    sheet.part();

    let tall = h + g.leading;
    sheet.line("Number", tall, TYPED, |k, r, _, c| {
        let cell = Rect::from_min_size(r.min, vec2(g.number_w, h));
        k.number(cell, if c.error { "250" } else { "+12" }, c.state);
        if c.error {
            let box_ = Rect::from_center_size(cell.center(), vec2(cell.width(), g.number_h));
            k.alarm(box_, "");
            let room = Rect::from_min_size(pos2(r.left(), cell.bottom()), vec2(r.width(), g.leading));
            let t = crate::kit::Text { color: k.s.alarm_ink, ..k.body() };
            k.text(room, Align::Min, room.center().y, t, "Type 0 to 100");
        }
    });
    sheet.line("Text", tall, TYPED, |k, r, id, c| {
        let r = r.with_max_y(r.top() + h);
        let text = if c.error { "Album/June" } else { "Harbour Wedding" };
        k.field(r, id, text, false, is(c.state));
        if c.error {
            k.alarm(r, "Use a name without /");
        }
    });
    sheet.line("Text, empty", h, &[0, 1, 3, 5], |k, r, id, c| {
        k.field(r, id, if c.state == State::Focused { "" } else { "Album name" }, true, is(c.state));
    });
    sheet.line("Search", h, &[0, 1, 3, 5], |k, r, id, c| {
        let text = if c.state == State::Focused { "wedd" } else { "" };
        k.search(r, id, text, "Search photos", is(c.state));
    });
    let two = sheet.k.prompt_h(2.0);
    sheet.line("Prompt", two, &[0, 1, 3, 5], |k, r, id, c| {
        let text = if c.state == State::Focused { "A calm sea with soft evening light" } else { "" };
        k.prompt(r, id, text, "What should be there", is(c.state));
    });
    sheet.line("Drop-down", h, EACH, |k, r, id, c| {
        k.dropdown(r, id, "Craft Colour", is(c.state));
    });
    sheet.part();

    let marks = [("Tick box, off", None), ("Tick box, on", Some(Icon::Check)), ("Tick box, mixed", Some(Icon::Minus))];
    for (name, mark) in marks {
        sheet.line(name, g.tick_row, LIVE, |k, r, id, c| {
            k.tick_as(r.left(), r.center().y, id, "Original Photo", false, mark, is(c.state));
        });
    }
    for (name, on) in [("Radio, off", false), ("Radio, on", true)] {
        sheet.line(name, g.tick_row, LIVE, |k, r, id, c| {
            k.radio(r.left(), r.center().y, id, "Selected photos", on, is(c.state));
        });
    }
    for (name, on) in [("Switch, off", false), ("Switch, on", true)] {
        sheet.line(name, g.tick_row, LIVE, |k, r, id, c| {
            let mut on = on;
            k.switch(
                Rect::from_min_size(pos2(r.left(), r.center().y - g.switch_h / 2.0), vec2(g.switch_w, g.switch_h)),
                id,
                "Auto Sync",
                &mut on,
                is(c.state),
            );
        });
    }
    sheet.part();

    sheet.line("Stars", h, &[0, 1, 3, 4, 5], |k, r, id, c| {
        let (lit, under) = match c.state {
            State::Hover => (2, 4),
            State::Selected | State::Focused => (4, 0),
            _ => (0, 0),
        };
        k.stars(Rect::from_min_size(r.min, vec2(k.stars_w(), h)), id, lit, under, is(c.state));
    });
    sheet.line("Flags", h, EACH, |k, r, id, c| {
        let r = Rect::from_min_size(r.min, vec2(3.0 * g.form_row, h));
        let flags = [Mark::Icon(Icon::FlagPickFilled, "Pick"), Mark::Icon(Icon::FlagPick, "Unflagged"), Mark::Icon(Icon::FlagReject, "Reject")];
        k.segments(r, id, &flags, Some(if c.state == State::Selected { 0 } else { 1 }), c.state != State::Disabled);
    });
    sheet.line("Colour labels", h, EACH, |k, r, id, c| {
        let names = ["Red", "Yellow", "Green", "Blue", "Purple"];
        let chips: Vec<Mark<'_>> = k.s.labels.iter().zip(names).map(|(c, n)| Mark::Chip(*c, n)).collect();
        let r = Rect::from_min_size(r.min, vec2(5.0 * g.form_row, h));
        k.segments(r, id, &chips, (c.state == State::Selected).then_some(0), c.state != State::Disabled);
    });
    sheet.line("Type and count", h, N, |k, r, _, _| {
        let mut x = r.left();
        for text in ["RAW", "JPG", "DNG", "MOV", "3"] {
            x += k.badge_w(text);
            k.badge(x, r.center().y, text);
            x += g.step;
        }
    });
    sheet.y + g.step
}

const fn state_slider(id: &'static str, min: f32, max: f32, reset: f32, signed: bool, track: Track) -> Slider {
    Slider { id, label: id, min, max, reset, rest: Some(reset), decimals: 0, signed, log: false, track }
}

const SLIDERS: &[(&str, State)] = &[("Hover", State::Hover), ("Dragged", State::Pressed), ("Typing", State::Focused)];
const CASES: [&str; 6] = ["At default", "Changed", "Hover", "Dragged", "Typing", "Disabled"];

/// The slider in each condition, grey and coloured, for each place a default can have; and the cards
/// sliders live in.
pub fn sliders(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    ui.painter().add(paint::block(ui.painter(), ui.max_rect(), s.panel));
    let mut bottom = 0.0f32;
    let columns = [
        ("Default in the middle", -100.0, 100.0, 0.0, 36.0, [Track::Rise, style::TEMP]),
        ("Default at the left", 0.0, 100.0, 0.0, 40.0, [Track::Plain, style::SATURATION]),
        ("Default at a set value", 0.0, 150.0, 40.0, 95.0, [Track::Plain, style::VIBRANCE]),
    ];
    for (i, (title, min, max, reset, moved, tracks)) in columns.into_iter().enumerate() {
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(title).max_rect(ui.max_rect()));
        let mut p = Panel::at(&mut child, s, log, SLIDERS, pos2(i as f32 * g.panel_w(), 0.0));
        p.section(title, true, &[]);
        for (name, track) in [("Grey track", tracks[0]), ("Coloured track", tracks[1])] {
            let set = CASES.map(|c| state_slider(c, min, max, reset, min < 0.0, track));
            let mut child = p.k.ui.new_child(egui::UiBuilder::new().id_salt(name).max_rect(p.k.ui.max_rect()));
            let mut half = Panel::at(&mut child, s, &mut *p.k.log, SLIDERS, pos2(p.x, p.y));
            half.off.push("Disabled");
            half.values = CASES.map(|c| (c, if c == "At default" { reset } else { moved })).into_iter().collect();
            half.group(name, &[&set]);
            p.y = half.y;
        }
        bottom = bottom.max(p.y);
    }

    // the cards, as the panels use them
    let top = bottom - g.step;
    let mut p = Panel::at(ui, s, log, &[("channel:2", State::Hover)], pos2(0.0, top));
    p.section("Card with a group name", true, &[]);
    p.values.insert("a", 18.0);
    p.group(
        "Presence",
        &[&[
            Slider { label: "Texture", ..state_slider("a", -100.0, 100.0, 0.0, true, Track::Plain) },
            Slider { label: "Clarity", ..state_slider("b", -100.0, 100.0, 0.0, true, Track::Plain) },
        ]],
    );
    let low = p.y;

    let mut p = Panel::at(ui, s, log, &[("adjust:1", State::Hover)], pos2(g.panel_w(), top));
    p.section("Card with tabs", true, &[]);
    let card = p.tabbed("cardTabs", &["Mixer", "Point Color"], 0);
    p.label("Adjust");
    let r = p.control(0.0, g.track_w());
    p.k.segments(r, "adjust", &[Mark::Text("HSL"), Mark::Text("Color")], Some(0), true);
    p.next();
    p.values.insert("c", -15.0);
    p.sliders(&[&[Slider { label: "Orange", ..state_slider("c", -100.0, 100.0, 0.0, true, style::ORANGE) }]]);
    p.end(&card);
    let low = low.max(p.y);

    let mut p = Panel::at(ui, s, log, &[], pos2(2.0 * g.panel_w(), top));
    p.section("Card whose name turns it on", true, &[]);
    let card = p.card(None);
    let mut on = true;
    let y = p.y - g.step + (g.caption_first - g.step) / 2.0;
    p.k.tick(p.x + g.control_x(), y, "cardTick", "AI Denoise", true, &mut on, PLAIN);
    p.y += g.caption_first - 2.0 * g.step;
    p.sliders(&[&[Slider { label: "Amount", ..state_slider("d", 0.0, 100.0, 50.0, false, Track::Plain) }]]);
    p.end(&card);
    let low = low.max(p.y);

    // the settings of a tool that is not in use: ready to change, a step behind the ones in use
    let at = pos2(p.x, p.y);
    let mut p = Panel::at(ui, &style::WAITS, log, &[], at);
    let card = p.card(None);
    p.values.insert("e", 22.0);
    p.sliders(&[&[Slider { label: "Tool waits", ..state_slider("e", 0.0, 100.0, 50.0, false, Track::Plain) }]]);
    p.end(&card);
    low.max(p.y)
}

const TREE: &[(&str, State)] = &[
    ("list:Hover", State::Hover),
    ("list:Pressed", State::Pressed),
    ("list:Focused", State::Focused),
    ("tree:Reception", State::Hover),
    ("preset:Hover: star and hide", State::Hover),
    ("history:Crop", State::Hover),
    ("cell:1", State::Hover),
    ("chip:Hover", State::Hover),
    ("stepKeys:1", State::Hover),
    ("stepKeys:2", State::Pressed),
    ("tipKey", State::Hover),
    ("pin:Hover", State::Hover),
    ("cell:4", State::Focused),
    ("scrollHover", State::Hover),
    ("scrollDragged", State::Pressed),
    ("open", State::Pressed),
    ("collection", State::Focused),
];

/// Lists, thumbnails, and everything that floats over the photo.
pub fn lists(ui: &mut Ui, s: &Style, log: &mut Log) -> f32 {
    let g = s.grid;
    ui.painter().add(paint::block(ui.painter(), ui.max_rect(), s.panel));
    let side = &style::SIDE;
    let width = side.grid.panel_w();
    let names = g.margin + g.tick + g.step;

    // the two list columns, in the left column's own width
    let mut p = Panel::at(ui, side, log, TREE, pos2(g.margin - g.step, g.gutter));
    let card = p.card(Some(("List row", p.x + names)));
    for (name, is) in [("Normal", PLAIN), ("Hover", PLAIN), ("Pressed", PLAIN), ("Focused", PLAIN), ("Selected", CHOSEN), ("Disabled", OFF)] {
        p.row(&format!("list:{name}"), &Row { icon: Some(Icon::Album), name, end: "128", ..Row::default() }, is);
    }
    p.end(&card);
    let card = p.card(Some(("Tree, three levels", p.x + names)));
    for (depth, fold, name, end) in [
        (0, Some(true), "2026", "6,412"),
        (1, Some(true), "Weddings", "4,210"),
        (2, None, "Ceremony", "512"),
        (2, None, "Reception", "1,064"),
        (1, Some(false), "Portraits", "1,386"),
        (0, Some(false), "2025", "9,377"),
    ] {
        p.row(
            &format!("tree:{name}"),
            &Row { depth, fold, icon: Some(Icon::Folder), name, end, ..Row::default() },
            if name == "Ceremony" { CHOSEN } else { PLAIN },
        );
    }
    p.end(&card);
    let card = p.card(Some(("Drive row", p.x + names)));
    for (name, end, is) in [("Photos (E:)", "", PLAIN), ("Studio (N:)", "Offline", OFF)] {
        p.row_of(
            g.drive_row,
            &format!("drive:{name}"),
            &Row { fold: Some(false), icon: Some(Icon::Drive), name, strong: true, end, ..Row::default() },
            is,
        );
    }
    p.end(&card);
    let card = p.card(Some(("Keyword row", p.x + names)));
    for (name, tick, is) in [
        ("On every photo", Some(Icon::Check), PLAIN),
        ("On some photos", Some(Icon::Minus), PLAIN),
        ("On none", None, PLAIN),
        ("Selected word", Some(Icon::Check), CHOSEN),
    ] {
        p.row(&format!("tickRow:{name}"), &Row { fold: Some(false), tick: Some(tick), name, end: "512", ..Row::default() }, is);
    }
    p.end(&card);
    let mut bottom = p.y;

    let mut p = Panel::at(ui, side, log, TREE, pos2(g.margin - g.step + width + g.gutter, g.gutter));
    let star = Tail { icon: Icon::StarFilled, name: "Favorite", on_hover: false };
    let star_off = Tail { icon: Icon::Star, name: "Add to Favorites", on_hover: true };
    let hide = Tail { icon: Icon::EyeOff, name: "Hide", on_hover: true };
    let card = p.card(Some(("Preset row", p.x + names)));
    for (name, tail, is) in [
        ("Normal", [star_off, hide], PLAIN),
        ("Hover: star and hide", [star_off, hide], PLAIN),
        ("Favorite", [star, hide], PLAIN),
        ("Selected", [star, hide], CHOSEN),
        ("Disabled", [star_off, hide], OFF),
    ] {
        p.row(&format!("preset:{name}"), &Row { name, tail: &tail, ..Row::default() }, is);
    }
    p.end(&card);
    let card = p.card(Some(("History row", p.x + names)));
    for (name, quiet, is) in
        [("Clarity +12, undone", true, PLAIN), ("Exposure +0.35", false, CHOSEN), ("Crop", false, PLAIN), ("Import", false, PLAIN)]
    {
        p.row(&format!("history:{name}"), &Row { icon: Some(Icon::Clock), name, quiet, ..Row::default() }, is);
    }
    p.end(&card);
    let card = p.card(Some(("Mask row", p.x + names)));
    let linear = |size| photo::mask(Area::Linear, size);
    let link = Tail { icon: Icon::Link, name: "Several photos share this mask", on_hover: false };
    let eye = Tail { icon: Icon::Eye, name: "The mask's effect is on", on_hover: false };
    let shut = Tail { icon: Icon::EyeOff, name: "The mask's effect is off", on_hover: false };
    p.row(
        "mask:shared",
        &Row { fold: Some(false), picture: Some(&linear), name: "Shared", end: "3 photos", tail: &[eye, link], ..Row::default() },
        PLAIN,
    );
    p.row("mask:off", &Row { fold: Some(false), picture: Some(&linear), name: "Effect off", quiet: true, tail: &[shut], ..Row::default() }, PLAIN);
    p.end(&card);

    // a list longer than its room
    let card = p.card(Some(("Scroll bar", p.x + names)));
    let h = 3.0 * g.list_row;
    for (i, (id, name)) in [("scroll", "Normal"), ("scrollHover", "Hover"), ("scrollDragged", "Dragged")].into_iter().enumerate() {
        let x = p.x + names + i as f32 * (g.label_w + g.step);
        let lane = Rect::from_min_size(pos2(x, p.y), vec2(g.scroll_w, h));
        p.k.scroll(lane, id, [0.1 + 0.2 * i as f32, 0.5 + 0.2 * i as f32]);
        let room = Rect::from_min_size(pos2(lane.right() + g.pad, p.y), vec2(g.label_w - g.gutter, g.control_h));
        let t = p.k.body();
        p.k.text(room, Align::Min, room.center().y, t, name);
    }
    p.y += h;
    p.end(&card);
    let card = p.card(Some(("Keyword on a photo", p.x + names)));
    let mut x = p.x + names;
    for (name, is) in [("Harbour", PLAIN), ("Hover", PLAIN), ("Off", OFF)] {
        p.k.chip(pos2(x, p.y), &format!("chip:{name}"), name, is);
        x += p.k.chip_w(name) + g.step;
    }
    p.y += g.list_row;
    p.end(&card);
    let card = p.card(Some(("Step keys", p.x + names)));
    let r = p.control(0.0, side.grid.control_w);
    p.label("Exposure");
    p.k.steps(r, "stepKeys");
    p.next();
    p.last();
    p.end(&card);
    bottom = bottom.max(p.y);

    // thumbnails: three across
    let mut k = Kit { s, ui, log, shown: TREE };
    let x = g.margin + 2.0 * (width + g.gutter);
    let title = |k: &mut Kit<'_>, x: f32, y: f32, text: &str| {
        let t = k.strong();
        k.text(Rect::from_min_size(pos2(x, y), vec2(g.control_w, g.control_h)), Align::Min, y + g.control_h / 2.0, t, text);
    };
    title(&mut k, x, g.pad, "Thumbnail");
    let top = g.pad + g.control_h;
    let cells = [
        ("Plain", 0, "", 0, None, None, false, PLAIN),
        ("Hover", 2, "", 3, None, None, false, PLAIN),
        ("Selected", 5, "", 4, Some(Icon::FlagPickFilled), Some(2), true, CHOSEN),
        ("Active", 4, "3", 5, Some(Icon::FlagPickFilled), Some(1), true, CHOSEN),
        ("Focused", 8, "", 0, Some(Icon::FlagReject), None, false, PLAIN),
        ("File is away", 7, "", 2, None, Some(0), false, OFF),
    ];
    for (i, (name, scene, stack, stars, flag, label, edited, is)) in cells.into_iter().enumerate() {
        let at = pos2(x + (i % 3) as f32 * (g.cell_w + g.gutter), top + (i / 3) as f32 * (g.cell_h + g.gutter));
        let cell = Cell { scene, name, kind: if i == 1 { "JPG" } else { "RAW" }, stars, flag, label, edited, stack };
        k.cell(Rect::from_min_size(at, vec2(g.cell_w, g.cell_h)), &format!("cell:{i}"), &cell, name == "Active", is);
    }

    // menus
    let mut y = top + 2.0 * (g.cell_h + g.gutter);
    title(&mut k, x, y, "Menu with a submenu");
    y += g.control_h;
    let pick = |name: &'static str, keys: &'static str, ticked: bool, more: bool, is: State| Item::Pick { name, keys, ticked, more, is };
    let items = [
        pick("Copy Settings…", "Ctrl+Shift+C", false, false, State::Normal),
        pick("Paste Settings", "Ctrl+Shift+V", false, false, State::Disabled),
        Item::Line,
        pick("Show Edit Marks", "", true, false, State::Normal),
        pick("Set Rating", "", false, true, State::Hover),
        pick("Set Flag", "", false, true, State::Normal),
        Item::Line,
        pick("Show in Explorer", "Ctrl+R", false, false, State::Normal),
    ];
    let w = 220.0;
    let open = k.menu(pos2(x, y), w, &items);
    let ratings = [
        pick("5 Stars", "5", false, false, State::Normal),
        pick("4 Stars", "4", true, false, State::Hover),
        pick("3 Stars", "3", false, false, State::Normal),
    ];
    k.menu(pos2(x + w - g.line, open - g.step), 130.0, &ratings);
    let mut low = y + k.menu_h(&items);

    // a drop-down with its list open
    let at = x + w + 130.0 + g.gutter;
    title(&mut k, at, y - g.control_h, "Drop-down, open");
    let field = Rect::from_min_size(pos2(at, y), vec2(LISTS_W - 320.0 - 2.0 * g.gutter - at, g.control_h));
    k.dropdown(field, "open", "Craft Colour", PLAIN);
    let choices = [
        pick("Craft Neutral", "", false, false, State::Normal),
        pick("Craft Colour", "", true, false, State::Normal),
        pick("Craft Vivid", "", false, false, State::Hover),
        pick("Browse…", "", false, false, State::Normal),
    ];
    k.menu(pos2(at, field.bottom() + g.line), field.width(), &choices);

    // tooltip
    y = low + g.gutter;
    title(&mut k, x, y, "Tooltip");
    y += g.control_h;
    k.key(Rect::from_min_size(pos2(x, y), vec2(g.control_h, g.control_h)), "tipKey", Mark::Icon(s.on_photo, "Pick on photo"), PLAIN);
    k.tip(pos2(x + g.control_h + g.pad, y), "Drag on the photo to adjust the tone under the pointer", "T");
    low = y + g.control_h + g.gutter;
    bottom = bottom.max(low);

    // messages, progress, a window
    let x = x + 504.0 + g.gutter;
    let w = 320.0;
    title(&mut k, x, g.pad, "Notice");
    let mut y = top;
    y = k.notice(pos2(x, y), w, false, ["3 photos moved to Album", ""], "Undo") + g.pad;
    title(&mut k, x, y, "Error");
    y += g.control_h;
    y = k.notice(
        pos2(x, y),
        w,
        true,
        ["Export stopped at photo 18", "Drive E: is full. Free 2.1 GB or choose another folder, then try again."],
        "Try Again",
    ) + g.pad;
    title(&mut k, x, y, "Progress");
    y += g.control_h;
    for (name, share, end) in [("Exporting 18 of 42", 0.43, "43 %"), ("Building previews", 1.0, "Done")] {
        let line = Rect::from_min_size(pos2(x, y), vec2(w, g.control_h));
        let (t, dim) = (k.body(), k.dim());
        k.text(line, Align::Min, line.center().y, t, name);
        k.text(line, Align::Max, line.center().y, dim, end);
        k.progress(Rect::from_min_size(pos2(x, line.bottom()), vec2(w, g.pad)), share);
        y = line.bottom() + g.pad + g.step;
    }
    y += g.step;
    title(&mut k, x, y, "Divider");
    y += g.control_h;
    k.divider(x, x + w, y);
    y += g.pad;
    title(&mut k, x, y, "Window");
    y += g.control_h;
    let body = k.window(Rect::from_min_size(pos2(x, y), vec2(w, 180.0)), "window", "New Collection", &[("Cancel", PLAIN)], ("Create", PLAIN));
    let from = body.left() + g.label_w;
    let mut row = body.top();
    for (i, name) in ["Name", "Inside"].into_iter().enumerate() {
        let mid = row + g.control_h / 2.0;
        let t = k.body();
        k.text(Rect::from_min_max(pos2(body.left(), row), pos2(from - g.pad, row + g.control_h)), Align::Max, mid, t, name);
        let r = Rect::from_min_max(pos2(from, row), pos2(body.right(), row + g.control_h));
        if i == 0 {
            k.field(r, "collection", "Lake House", false, PLAIN);
        } else {
            k.dropdown(r, "inside", "Clients", PLAIN);
        }
        row += g.form_row;
    }
    let mut on = true;
    k.tick(from, row + g.control_h / 2.0, "include", "Add the 4 selected photos", false, &mut on, PLAIN);
    y += 180.0 + g.pad;

    // what a mask shows on the photo: its pin in three states, a handle, and its two lines
    title(&mut k, x, y, "On the photo");
    y += g.control_h;
    let photo = Rect::from_min_size(pos2(x, y), vec2(w, 2.0 * g.form_row));
    k.photo(photo, photo::LAKE);
    let part = w / 5.0;
    for (i, name) in ["Pin", "Hover", "Selected", "Handle", "Lines"].into_iter().enumerate() {
        let cell = Rect::from_min_size(pos2(x + part * i as f32, y), vec2(part, photo.height()));
        let c = cell.center().floor() + vec2(0.5, 0.5);
        match i {
            0..=2 => masks::pin(&mut k, c, &format!("pin:{name}"), Icon::Linear, if i == 2 { CHOSEN } else { PLAIN }),
            3 => masks::handle(&k, c),
            _ => {
                for (dy, dashed) in [(-g.pad, false), (g.pad, true)] {
                    masks::guide(&k, &[c + vec2(-g.form_row, dy), c + vec2(g.form_row, dy)], dashed);
                }
            }
        }
        let t = k.body();
        let room = Rect::from_min_size(pos2(cell.left(), photo.bottom()), vec2(part, g.control_h));
        k.text(room, Align::Center, room.center().y, t, name);
    }
    bottom.max(photo.bottom() + g.control_h + g.pad)
}

/// One key of the target picture, and the strip of four.
const KEY: f32 = 30.0;
pub const TARGET_SIZE: [f32; 2] = [4.0 * KEY, KEY];

/// The target on its key in four states: bare, for the close-up, or at real size above where each one's
/// close-up goes, with its name.
pub fn target(ui: &mut Ui, s: &Style, log: &mut Log, words: bool) {
    let g = s.grid;
    let area = ui.max_rect();
    ui.painter().add(paint::block(ui.painter(), area, s.panel));
    let states = [("Normal", State::Normal), ("Hover", State::Hover), ("Active", State::Selected), ("Disabled", State::Disabled)];
    let shown = states.map(|(n, st)| (n, st));
    let mut k = Kit { s, ui, log, shown: &shown };
    let w = area.width() / 4.0;
    for (i, (name, state)) in states.into_iter().enumerate() {
        let cell = Rect::from_min_size(pos2(area.left() + w * i as f32, area.top()), vec2(w, area.height()));
        let side = vec2(g.control_h, g.control_h);
        let at = if words { pos2(cell.center().x - g.number_w, cell.center().y - side.y / 2.0) } else { cell.center() - side / 2.0 };
        k.key(Rect::from_min_size(at, side), name, Mark::Icon(s.on_photo, name), is(state));
        if words {
            let t = k.body();
            let room = Rect::from_min_max(pos2(at.x + side.x + g.pad, cell.top()), cell.max);
            k.text(room, Align::Min, cell.center().y, t, name);
        }
    }
}
