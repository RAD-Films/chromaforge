//! Every size, gap and colour of the kit. A, B and C are three values of one [`Style`]; nothing
//! outside this file types in a number that can be seen.

use egui::Color32;

use crate::icons::Icon;

const fn grey(v: u8) -> Color32 {
    Color32::from_gray(v)
}
const NONE: Color32 = Color32::TRANSPARENT;

/// One lit surface. Light always falls from above, so a raised face is light on its top line with a
/// shadow under it, and a sunken face is dark on its top line with a light lip under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    /// The fill, top to bottom.
    pub top: Color32,
    pub bottom: Color32,
    /// The 1 px outline.
    pub edge: Color32,
    /// The 1 px line just inside the top edge, and the one just inside the bottom edge.
    pub lit: Color32,
    pub shade: Color32,
    /// The 1 px line just below the face: a shadow (raised) or a lip (sunken).
    pub under: Color32,
}

impl Face {
    const fn flat(fill: Color32, edge: Color32) -> Face {
        Face { top: fill, bottom: fill, edge, lit: NONE, shade: NONE, under: NONE }
    }
    const fn raised(top: u8, bottom: u8, edge: u8, lit: u8, under: u8) -> Face {
        Face { top: grey(top), bottom: grey(bottom), edge: grey(edge), lit: grey(lit), shade: NONE, under: grey(under) }
    }
    const fn sunken(top: u8, bottom: u8, edge: u8, lip: u8) -> Face {
        Face { top: grey(top), bottom: grey(bottom), edge: grey(edge), lit: NONE, shade: NONE, under: grey(lip) }
    }
    const fn edged(self, edge: Color32) -> Face {
        Face { edge, ..self }
    }
}

/// What the pointer, the keyboard or the photo is doing to a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    Normal,
    Hover,
    Pressed,
    Focused,
    Selected,
    Disabled,
}

impl State {
    pub const ALL: [State; 6] = [State::Normal, State::Hover, State::Pressed, State::Focused, State::Selected, State::Disabled];

    pub fn name(self) -> &'static str {
        match self {
            State::Normal => "Normal",
            State::Hover => "Hover",
            State::Pressed => "Pressed",
            State::Focused => "Focused",
            State::Selected => "Selected",
            State::Disabled => "Disabled",
        }
    }
}

/// One part's face in each [`State`].
#[derive(Clone, Copy, Debug)]
pub struct Faces {
    pub normal: Face,
    pub hover: Face,
    pub pressed: Face,
    pub focused: Face,
    pub selected: Face,
    pub disabled: Face,
}

impl Faces {
    pub fn at(&self, state: State) -> &Face {
        match state {
            State::Normal => &self.normal,
            State::Hover => &self.hover,
            State::Pressed => &self.pressed,
            State::Focused => &self.focused,
            State::Selected => &self.selected,
            State::Disabled => &self.disabled,
        }
    }
}

/// What the number a person drags looks like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Thumb {
    Round {
        size: f32,
    },
    /// A fader cap with a 1 px index line, so the position reads to the pixel.
    Cap {
        w: f32,
        h: f32,
    },
    /// A frame round a pane that shows the track's colour at the value. Two notches mark the value.
    Window {
        w: f32,
        h: f32,
    },
    /// One tall, narrow bar: the bar is the value. It grows to `wide` under the pointer.
    Blade {
        w: f32,
        wide: f32,
        h: f32,
    },
    /// Two wedges that point at the value from above and below. The track between them stays open.
    Wedges {
        w: f32,
        h: f32,
    },
    /// A low ribbed wheel, as on a camera, with one light rib at the value.
    Wheel {
        w: f32,
        h: f32,
    },
    /// One of the variations.
    More {
        kind: Kind,
        w: f32,
        h: f32,
    },
    /// A four-sided pyramid seen from above. Its upper and lower points mark the value.
    Pyramid {
        w: f32,
        h: f32,
    },
}

/// The variations of the fader cap, the camera wheel and the colour window, drawn in `grips.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A dark cap whose centre line turns white once the value has moved.
    DarkCap,
    /// Light on the left, dark on the right: the ridge between them is the value.
    RidgeCap,
    /// Light ends joined by a thin stem, so the track shows through the waist.
    BeamCap,
    /// A light cap with a broad stripe, in the track's colour on coloured tracks.
    StripeCap,
    /// Three broad ribs, the middle one light.
    BoldWheel,
    /// A narrow wheel standing upright, ribs across, with a line at the value.
    UprightWheel,
    /// No ribs: a smooth drum, lightest at the value.
    Drum,
    /// The wheel sits under the track and a pointer rises from it.
    HalfWheel,
    /// A narrow, tall pane in a thin frame.
    SlimWindow,
    /// The whole cap takes the track's colour.
    ColourCap,
    /// A chip of colour above the track on a thin stem.
    ColourFlag,
    /// A dark frame, closed at the default, open on the colour once the value has moved.
    Shutter,
}

/// One handle and its variations.
pub struct Family {
    pub file: &'static str,
    pub original: (&'static str, Thumb),
    pub variations: [(&'static str, Thumb); 4],
    /// The best of the four.
    pub pick: usize,
}

const fn more(kind: Kind, w: f32, h: f32) -> Thumb {
    Thumb::More { kind, w, h }
}

pub const FAMILIES: [Family; 3] = [
    Family {
        file: "fader",
        original: ("Fader cap", C.thumb),
        variations: [
            ("F1  Dark cap", more(Kind::DarkCap, 9.0, 16.0)),
            ("F2  Ridge cap", more(Kind::RidgeCap, 9.0, 16.0)),
            ("F3  Beam cap", more(Kind::BeamCap, 11.0, 16.0)),
            ("F4  Stripe cap", more(Kind::StripeCap, 11.0, 14.0)),
        ],
        pick: 0,
    },
    Family {
        file: "wheel",
        original: ("Camera wheel", HANDLES[3].1),
        variations: [
            ("W1  Bold wheel", more(Kind::BoldWheel, 13.0, 12.0)),
            ("W2  Upright wheel", more(Kind::UprightWheel, 9.0, 16.0)),
            ("W3  Smooth drum", more(Kind::Drum, 11.0, 12.0)),
            ("W4  Half wheel", more(Kind::HalfWheel, 13.0, 16.0)),
        ],
        pick: 2,
    },
    Family {
        file: "window",
        original: ("Colour window", HANDLES[0].1),
        variations: [
            ("C1  Slim window", more(Kind::SlimWindow, 9.0, 16.0)),
            ("C2  Colour cap", more(Kind::ColourCap, 9.0, 14.0)),
            ("C3  Colour flag", more(Kind::ColourFlag, 11.0, 16.0)),
            ("C4  Shutter", more(Kind::Shutter, 11.0, 14.0)),
        ],
        pick: 1,
    },
];

impl Thumb {
    /// The room it takes at rest.
    pub fn size(self) -> [f32; 2] {
        match self {
            Thumb::Round { size } => [size, size],
            Thumb::Cap { w, h } | Thumb::Window { w, h } | Thumb::Blade { w, h, .. } => [w, h],
            Thumb::Wedges { w, h } | Thumb::Wheel { w, h } | Thumb::Pyramid { w, h } | Thumb::More { w, h, .. } => [w, h],
        }
    }
    /// The new handles rest darker at their default and turn light once the value has moved.
    pub fn rests(self) -> bool {
        !matches!(self, Thumb::Round { .. } | Thumb::Cap { .. })
    }
}

/// The new handles: name and shape. Any of them can be a [`Style`]'s `thumb`.
pub const HANDLES: [(&str, Thumb); 5] = [
    ("Colour window", Thumb::Window { w: 13.0, h: 14.0 }),
    ("Slim blade", Thumb::Blade { w: 5.0, wide: 7.0, h: 16.0 }),
    ("Twin pointers", Thumb::Wedges { w: 11.0, h: 16.0 }),
    ("Camera wheel", Thumb::Wheel { w: 13.0, h: 10.0 }),
    ("Pyramid", Thumb::Pyramid { w: 13.0, h: 14.0 }),
];

/// What holds a group of sliders together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backing {
    /// Space and a line.
    Open,
    /// A sunken tray around the caption and its rows.
    Tray,
    /// A recess for tracks and numbers; labels are printed on the panel beside it.
    Bay,
}

/// Where a group's name lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caption {
    /// In the corner, with a line to the right margin. Lines also part the sets inside a group.
    Rule,
    /// In a title strip across the top of the group's tray.
    Strip,
    /// At the head of the control column, right above the tracks it names.
    Column,
    /// On a tab that rises from the tray, in one piece with it.
    Tab,
}

/// Sizes, in points. `step` is the one spacing unit: every gap below is a multiple of it.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub step: f32,
    /// The three columns every row shares, and the space round them.
    pub margin: f32,
    pub label_w: f32,
    pub gutter: f32,
    pub control_w: f32,
    pub number_w: f32,
    /// How far a track keeps from its column's sides.
    pub track_inset: f32,
    /// Row heights.
    pub slider_row: f32,
    pub control_h: f32,
    pub header_h: f32,
    pub footer_h: f32,
    pub list_row: f32,
    pub form_row: f32,
    /// A row of tick boxes, and the line of readings under the histogram.
    pub tick_row: f32,
    pub reading_row: f32,
    /// The bottom row's buttons, when they leave the column grid ([`Style::wide_footer`]).
    pub footer_key: f32,
    /// Extra space between two groups of sliders: without a caption, with one, and for a section's first caption.
    pub divide: f32,
    pub caption: f32,
    pub caption_first: f32,
    pub histogram_h: f32,
    /// Space between a border and the text inside it.
    pub pad: f32,
    pub number_h: f32,
    pub track_h: f32,
    pub tick: f32,
    pub icon: f32,
    pub tool_icon: f32,
    pub switch_w: f32,
    pub switch_h: f32,
    pub radius: u8,
    /// The dark seam above a section header.
    pub seam: f32,
    pub line: f32,
    /// From one line of a paragraph to the next.
    pub leading: f32,
    /// Photos: a mask's thumbnail in a list row, and a thumbnail cell.
    pub thumb_w: f32,
    pub cell_w: f32,
    pub cell_h: f32,
    pub badge_h: f32,
    pub scroll_w: f32,
    /// A thumbnail in the Library grid.
    pub grid_w: f32,
    pub grid_h: f32,
    /// The filmstrip: the line that says where the photos come from, the room under the cells for the bar that moves
    /// them, the name's line over a photo, the marks' line under it, the room between the photo and that line, the
    /// cell beside the photo, the gap between two cells, and a mark.
    pub film_head: f32,
    pub film_foot: f32,
    pub film_name: f32,
    pub film_marks: f32,
    pub film_lip: f32,
    pub film_pad: f32,
    pub film_gap: f32,
    pub mark: f32,
    /// The border round the active photo, and the marks' line in the Library grid.
    pub border: f32,
    pub grid_marks: f32,
    /// A photo lower than this gives its name's line to the picture.
    pub film_named: f32,
    /// A drive or a card in the Import list, a tick box in the Import settings, and a row of step keys.
    pub drive_row: f32,
    pub choice_row: f32,
    pub step_row: f32,
    /// The window's own bars: its name, its menus, and its modules.
    pub name_bar: f32,
    pub menu_bar: f32,
    pub module_bar: f32,
    pub module_w: f32,
    /// On the photo: a pin, and a handle.
    pub pin: f32,
    pub handle: f32,
}

impl Grid {
    pub fn control_x(&self) -> f32 {
        self.margin + self.label_w + self.gutter
    }
    pub fn panel_w(&self) -> f32 {
        self.control_x() + self.control_w + self.margin
    }
    pub fn track_w(&self) -> f32 {
        self.control_w - self.number_w - if self.track_inset > 0.0 { 2.0 * self.track_inset } else { self.gutter }
    }
}

/// The kit's four text sizes.
#[derive(Clone, Copy, Debug)]
pub struct Type {
    pub body: f32,
    pub list: f32,
    pub title: f32,
    pub window: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub name: &'static str,
    pub grid: Grid,
    pub text: Type,
    pub thumb: Thumb,
    pub backing: Backing,
    pub caption: Caption,
    /// The title strip of [`Caption::Strip`]: level with the panel, so it looks neither raised nor sunken.
    pub strip: Face,
    /// The bottom row runs from margin to margin.
    pub wide_footer: bool,
    /// Mixer and Point Color are tabs on top of the slider card, and the switches in the card are as
    /// wide as a track.
    pub card_tabs: bool,

    pub ink: Color32,
    pub ink_dim: Color32,
    pub ink_off: Color32,
    pub icon: Color32,

    /// The panel, the photo area beside it, and the seam between sections.
    pub panel: Color32,
    pub canvas: Color32,
    pub seam: Color32,
    /// A drawn line, and the light line under it that makes it look cut in (transparent: a plain line).
    pub rule: Color32,
    pub rule_lip: Color32,
    /// Behind the row under the pointer.
    pub row_hover: Color32,
    pub accent: Color32,
    pub accent_ink: Color32,
    pub focus: Color32,

    /// Raised: you can press it.
    pub header: Faces,
    pub key: Faces,
    /// A tab on a card: the chosen one has the card's own surface, the others lie behind it.
    pub tab: Faces,
    pub cap: Faces,
    pub cap_index: Color32,
    /// How bright a resting handle is while its value is the default ([`Thumb::rests`]).
    pub cap_rest: f32,
    /// Sunken: you can type in it, or it holds content.
    pub field: Faces,
    pub number: Faces,
    pub well: Face,
    pub tray: Face,
    pub lane: Color32,
    pub groove: Face,

    /// A grey track's dark end, middle and light end.
    pub track: [Color32; 3],
    /// How bright a track is along its whole length, and between its default and the thumb, where it
    /// shows what changed. Colours light up less than greys, so they stay quieter than the photo.
    pub track_rest: f32,
    pub track_lit: f32,
    pub track_lit_colour: f32,
    /// How much the lit span is taller than its track, above and below.
    pub lit_grow: f32,
    /// Trails also on sliders whose default depends on the photo (Temp, Tint).
    pub lit_all: bool,
    /// The line through a group's shared zero.
    pub axis: Color32,
    /// The empty ring round a round thumb.
    pub thumb_gap: f32,

    /// The icon of every tool that works on a spot of the photo.
    pub on_photo: Icon,
    /// The one key a window starts with Enter.
    pub go: Faces,
    /// A row of a list: under the pointer, pressed, and chosen.
    pub row: [Color32; 3],
    /// A thumbnail's cell: plain, under the pointer, selected, active.
    pub cell: [Color32; 4],
    /// A selected thumbnail under the pointer.
    pub cell_over: Color32,
    /// How a thumbnail shows its flag: which part of the frame changes, what a pick and a reject turn it to, the ink
    /// on a pick, and the shade over a rejected photo.
    pub flagging: Flagging,
    pub picked: Color32,
    pub rejected: Color32,
    pub picked_ink: Color32,
    pub reject_shade: Color32,
    /// The border round the active photo.
    pub active: Color32,
    /// Behind a type badge or a count.
    pub badge: Color32,
    /// What went wrong: the outline of its field, and its words.
    pub alarm: Color32,
    pub alarm_ink: Color32,
    /// The scroll bar's lane and its thumb at rest, under the pointer and dragged.
    pub scroll: [Color32; 4],
    /// On the photo: a mask's lines, the dark line round them, and the overlay.
    pub guide: Color32,
    pub guide_shade: Color32,
    pub overlay: Color32,

    /// Histogram: red, green, blue, yellow, magenta, cyan, and all three.
    pub histogram: [Color32; 7],
    pub zone: Color32,

    /// Over the app while a window waits for an answer.
    pub behind: Color32,
    /// Floating surfaces.
    pub window: Face,
    pub shadow: Color32,
    pub labels: [Color32; 5],
}

const GRID: Grid = Grid {
    step: 4.0,
    margin: 12.0,
    label_w: 70.0,
    gutter: 12.0,
    control_w: 344.0,
    number_w: 44.0,
    track_inset: 0.0,
    slider_row: 20.0,
    control_h: 20.0,
    header_h: 32.0,
    footer_h: 36.0,
    list_row: 20.0,
    form_row: 24.0,
    tick_row: 20.0,
    reading_row: 28.0,
    footer_key: 20.0,
    divide: 12.0,
    caption: 28.0,
    caption_first: 24.0,
    histogram_h: 112.0,
    pad: 8.0,
    number_h: 16.0,
    track_h: 2.0,
    tick: 12.0,
    icon: 14.0,
    tool_icon: 16.0,
    switch_w: 32.0,
    switch_h: 16.0,
    radius: 3,
    seam: 2.0,
    line: 1.0,
    leading: 15.0,
    thumb_w: 24.0,
    cell_w: 160.0,
    cell_h: 148.0,
    badge_h: 14.0,
    scroll_w: 10.0,
    grid_w: 262.0,
    grid_h: 216.0,
    film_head: 20.0,
    film_foot: 18.0,
    film_name: 16.0,
    film_marks: 14.0,
    film_lip: 4.0,
    film_pad: 6.0,
    film_gap: 2.0,
    mark: 10.0,
    border: 2.0,
    grid_marks: 20.0,
    film_named: 48.0,
    drive_row: 30.0,
    choice_row: 33.0,
    step_row: 25.0,
    name_bar: 24.0,
    menu_bar: 34.0,
    module_bar: 42.0,
    module_w: 92.0,
    pin: 18.0,
    handle: 7.0,
};

const TYPE: Type = Type { body: 10.5, list: 12.0, title: 13.0, window: 15.0 };
const ACCENT: Color32 = Color32::from_rgb(0x01, 0x65, 0xdd);
const FOCUS: Color32 = Color32::from_rgb(0x4a, 0x93, 0xf0);
const LABELS: [Color32; 5] = [
    Color32::from_rgb(0xc0, 0x45, 0x45),
    Color32::from_rgb(0xc8, 0xa0, 0x38),
    Color32::from_rgb(0x4e, 0x9a, 0x50),
    Color32::from_rgb(0x46, 0x78, 0xc4),
    Color32::from_rgb(0x8c, 0x5c, 0xb8),
];

const fn blue(top: u32, bottom: u32, lit: u32) -> Face {
    Face { top: rgb(top), bottom: rgb(bottom), edge: grey(0x14), lit: rgb(lit), shade: NONE, under: grey(0x22) }
}
const GO: Faces = Faces {
    normal: blue(0x2070de, 0x0455bb, 0x5596ec),
    hover: blue(0x2e7eec, 0x1264cc, 0x6ca6f4),
    pressed: Face { lit: NONE, ..blue(0x03408e, 0x0450ac, 0) },
    focused: Face { edge: Color32::WHITE, ..blue(0x2070de, 0x0455bb, 0x5596ec) },
    selected: blue(0x2070de, 0x0455bb, 0x5596ec),
    disabled: Face { top: rgb(0x343c48), bottom: rgb(0x303742), edge: grey(0x22), lit: rgb(0x3c4450), shade: NONE, under: grey(0x2c) },
};

/// A: today's Charcoal look on a strict grid. Flat faces, the app's own colours.
pub const A: Style = Style {
    name: "A",
    grid: GRID,
    text: TYPE,
    thumb: Thumb::Round { size: 10.0 },
    backing: Backing::Open,
    caption: Caption::Rule,
    strip: Face::flat(NONE, NONE),
    wide_footer: false,
    card_tabs: false,
    ink: Color32::WHITE,
    ink_dim: grey(0xc8),
    ink_off: grey(0x78),
    icon: grey(0xb4),
    panel: grey(0x2d),
    canvas: grey(0x1c),
    seam: grey(0x1c),
    rule: grey(0x4a),
    rule_lip: NONE,
    row_hover: NONE,
    accent: ACCENT,
    accent_ink: Color32::WHITE,
    focus: FOCUS,
    header: Faces {
        normal: Face::flat(grey(0x3b), NONE),
        hover: Face::flat(grey(0x42), NONE),
        pressed: Face::flat(grey(0x34), NONE),
        focused: Face::flat(grey(0x3b), FOCUS),
        selected: Face::flat(grey(0x5e), NONE),
        disabled: Face::flat(grey(0x33), NONE),
    },
    key: Faces {
        normal: Face::flat(grey(0x3d), grey(0x56)),
        hover: Face::flat(grey(0x4a), grey(0x62)),
        pressed: Face::flat(grey(0x34), grey(0x56)),
        focused: Face::flat(grey(0x3d), FOCUS),
        selected: Face::flat(grey(0x62), grey(0x62)),
        disabled: Face::flat(grey(0x33), grey(0x40)),
    },
    tab: Faces {
        normal: Face::flat(grey(0x3d), grey(0x56)),
        hover: Face::flat(grey(0x4a), grey(0x62)),
        pressed: Face::flat(grey(0x34), grey(0x56)),
        focused: Face::flat(grey(0x3d), FOCUS),
        selected: Face::flat(grey(0x62), grey(0x62)),
        disabled: Face::flat(grey(0x33), grey(0x40)),
    },
    cap: Faces {
        normal: Face::flat(grey(0xa0), NONE),
        hover: Face::flat(grey(0xe0), NONE),
        pressed: Face::flat(grey(0xff), NONE),
        focused: Face::flat(grey(0xe0), FOCUS),
        selected: Face::flat(grey(0xa0), NONE),
        disabled: Face::flat(grey(0x5a), NONE),
    },
    cap_index: NONE,
    cap_rest: 0.66,
    field: Faces {
        normal: Face::flat(grey(0x22), grey(0x46)),
        hover: Face::flat(grey(0x22), grey(0x62)),
        pressed: Face::flat(grey(0x1c), grey(0x62)),
        focused: Face::flat(grey(0x18), FOCUS),
        selected: Face::flat(grey(0x22), grey(0x62)),
        disabled: Face::flat(grey(0x2a), grey(0x3a)),
    },
    number: Faces {
        normal: Face::flat(grey(0x25), NONE),
        hover: Face::flat(grey(0x1e), grey(0x50)),
        pressed: Face::flat(grey(0x4a), NONE),
        focused: Face::flat(grey(0x18), FOCUS),
        selected: Face::flat(grey(0x25), NONE),
        disabled: Face::flat(grey(0x2b), NONE),
    },
    well: Face::flat(grey(0x0a), NONE),
    tray: Face::flat(grey(0x2d), NONE),
    lane: NONE,
    groove: Face::flat(NONE, NONE),
    track: [grey(0x48), grey(0x5a), grey(0x8c)],
    track_rest: 1.0,
    track_lit: 1.0,
    track_lit_colour: 1.0,
    lit_grow: 0.0,
    lit_all: false,
    axis: NONE,
    thumb_gap: 2.0,
    on_photo: Icon::PickDrag,
    go: GO,
    row: [grey(0x36), grey(0x1c), grey(0x5c)],
    cell: [grey(0x28), grey(0x3a), grey(0x50), grey(0x76)],
    cell_over: grey(0x5c),
    flagging: Flagging::Foot,
    picked: grey(0xc4),
    rejected: grey(0x0c),
    picked_ink: grey(0x14),
    reject_shade: Color32::from_black_alpha(110),
    behind: Color32::from_black_alpha(110),
    active: Color32::WHITE,
    badge: grey(0x18),
    alarm: Color32::from_rgb(0xd2, 0x4c, 0x4c),
    alarm_ink: Color32::from_rgb(0xff, 0xa0, 0x98),
    scroll: [grey(0x1a), grey(0x56), grey(0x6c), grey(0x88)],
    guide: Color32::WHITE,
    guide_shade: Color32::from_black_alpha(0x90),
    overlay: Color32::from_rgb(0xe0, 0x30, 0x30),
    histogram: [
        Color32::from_rgb(0xa4, 0x24, 0x24),
        Color32::from_rgb(0x26, 0x96, 0x26),
        Color32::from_rgb(0x28, 0x32, 0xac),
        Color32::from_rgb(0xc8, 0xb8, 0x46),
        Color32::from_rgb(0xc0, 0x50, 0xc8),
        Color32::from_rgb(0x46, 0xbe, 0xcc),
        Color32::from_rgb(0xda, 0xdc, 0xe6),
    ],
    zone: NONE,
    window: Face::flat(grey(0x2d), grey(0x56)),
    shadow: Color32::from_black_alpha(0x60),
    labels: LABELS,
};

/// A tab that lies behind the chosen one.
const TAB: Face = Face { top: grey(0x42), bottom: grey(0x34), edge: grey(0x18), lit: grey(0x52), shade: NONE, under: NONE };

/// B: the same structure with light on it. Raised bars and keys, sunken trays, wells and grooves.
pub const B: Style = Style {
    name: "B",
    grid: Grid { track_h: 2.0, ..GRID },
    thumb: Thumb::Round { size: 12.0 },
    backing: Backing::Tray,
    panel: grey(0x32),
    seam: grey(0x14),
    rule: grey(0x1b),
    rule_lip: grey(0x3a),
    header: Faces {
        normal: Face::raised(0x49, 0x3a, 0x14, 0x5e, 0x22).edged(NONE),
        hover: Face::raised(0x52, 0x42, 0x14, 0x6a, 0x22).edged(NONE),
        pressed: Face::sunken(0x32, 0x38, 0x14, 0x3c).edged(NONE),
        focused: Face::raised(0x49, 0x3a, 0x14, 0x5e, 0x22).edged(FOCUS),
        selected: Face::raised(0x6c, 0x60, 0x14, 0x84, 0x22).edged(NONE),
        disabled: Face::raised(0x3a, 0x35, 0x1c, 0x42, 0x2a).edged(NONE),
    },
    key: Faces {
        normal: Face::raised(0x50, 0x3e, 0x17, 0x68, 0x22),
        hover: Face::raised(0x5c, 0x4a, 0x17, 0x78, 0x22),
        pressed: Face::sunken(0x2a, 0x32, 0x12, 0x42),
        focused: Face::raised(0x50, 0x3e, 0x17, 0x68, 0x22).edged(FOCUS),
        selected: Face::raised(0x78, 0x66, 0x17, 0x92, 0x22),
        disabled: Face::raised(0x39, 0x35, 0x22, 0x3f, 0x2c),
    },
    cap: Faces {
        normal: Face::raised(0xc6, 0x7c, 0x10, 0xe2, 0x18),
        hover: Face::raised(0xee, 0xa6, 0x10, 0xff, 0x18),
        pressed: Face::raised(0xff, 0xd0, 0x10, 0xff, 0x18),
        focused: Face::raised(0xee, 0xa6, 0x10, 0xff, 0x18).edged(FOCUS),
        selected: Face::raised(0xc6, 0x7c, 0x10, 0xe2, 0x18),
        disabled: Face::raised(0x58, 0x4a, 0x1c, 0x60, 0x22),
    },
    field: Faces {
        normal: Face::sunken(0x17, 0x20, 0x10, 0x48),
        hover: Face::sunken(0x1c, 0x26, 0x10, 0x5c),
        pressed: Face::sunken(0x12, 0x18, 0x0c, 0x48),
        focused: Face::sunken(0x10, 0x14, 0x10, 0x48).edged(FOCUS),
        selected: Face::sunken(0x17, 0x20, 0x10, 0x48),
        disabled: Face::sunken(0x2a, 0x2c, 0x22, 0x38),
    },
    number: Faces {
        normal: Face::sunken(0x17, 0x1e, 0x10, 0x3c),
        hover: Face::sunken(0x22, 0x2c, 0x10, 0x58),
        pressed: Face::sunken(0x30, 0x3a, 0x10, 0x60),
        focused: Face::sunken(0x0e, 0x12, 0x10, 0x3c).edged(FOCUS),
        selected: Face::sunken(0x17, 0x1e, 0x10, 0x3c),
        disabled: Face::sunken(0x24, 0x26, 0x1e, 0x2e),
    },
    well: Face::sunken(0x06, 0x0d, 0x04, 0x4a),
    tray: Face::sunken(0x24, 0x29, 0x18, 0x40),
    tab: Faces {
        normal: TAB,
        hover: Face { top: grey(0x4c), bottom: grey(0x3c), lit: grey(0x60), ..TAB },
        pressed: Face { top: grey(0x2a), bottom: grey(0x30), lit: NONE, ..TAB },
        focused: TAB.edged(FOCUS),
        selected: Face::flat(grey(0x24), grey(0x18)),
        disabled: Face { top: grey(0x36), bottom: grey(0x32), lit: NONE, ..TAB },
    },
    groove: Face::sunken(0x0c, 0x14, 0x0c, 0x3c),
    thumb_gap: 0.0,
    window: Face::raised(0x36, 0x30, 0x10, 0x50, 0x10),
    shadow: Color32::from_black_alpha(0x78),
    ..A
};

/// C: the panel as an instrument. Labels are printed on the faceplate, right beside one recess that
/// holds the faders and a lane of numbers. A track lights up from its default to its cap, so a
/// changed slider shows how far it moved and an untouched one stays quiet.
pub const C: Style = Style {
    name: "C",
    grid: Grid { track_inset: 8.0, number_h: 18.0, radius: 2, ..GRID },
    thumb: Thumb::Cap { w: 9.0, h: 14.0 },
    backing: Backing::Bay,
    icon: grey(0xc0),
    panel: grey(0x29),
    seam: grey(0x0c),
    rule: grey(0x14),
    rule_lip: grey(0x38),
    row_hover: Color32::from_rgba_premultiplied(0x10, 0x10, 0x10, 0x10),
    header: Faces {
        normal: Face { top: grey(0x3c), bottom: grey(0x30), edge: NONE, lit: grey(0x50), shade: grey(0x22), under: NONE },
        hover: Face { top: grey(0x46), bottom: grey(0x39), edge: NONE, lit: grey(0x5e), shade: grey(0x22), under: NONE },
        pressed: Face { top: grey(0x26), bottom: grey(0x2c), edge: NONE, lit: grey(0x18), shade: grey(0x32), under: NONE },
        focused: Face { top: grey(0x3c), bottom: grey(0x30), edge: FOCUS, lit: grey(0x50), shade: grey(0x22), under: NONE },
        selected: Face { top: grey(0x66), bottom: grey(0x5a), edge: NONE, lit: grey(0x7e), shade: grey(0x22), under: NONE },
        disabled: Face { top: grey(0x2e), bottom: grey(0x2b), edge: NONE, lit: grey(0x36), shade: grey(0x22), under: NONE },
    },
    key: Faces {
        normal: Face::raised(0x44, 0x36, 0x0e, 0x58, 0x1c),
        hover: Face::raised(0x52, 0x43, 0x0e, 0x6c, 0x1c),
        pressed: Face::sunken(0x1c, 0x24, 0x0a, 0x38),
        focused: Face::raised(0x44, 0x36, 0x0e, 0x58, 0x1c).edged(FOCUS),
        selected: Face::raised(0x74, 0x64, 0x0e, 0x92, 0x1c),
        disabled: Face::raised(0x2f, 0x2c, 0x1a, 0x35, 0x24),
    },
    cap: Faces {
        normal: Face::raised(0xc4, 0x86, 0x08, 0xe4, 0x0c),
        hover: Face::raised(0xec, 0xb4, 0x08, 0xff, 0x0c),
        pressed: Face::raised(0xff, 0xe0, 0x08, 0xff, 0x0c),
        focused: Face::raised(0xec, 0xb4, 0x08, 0xff, 0x0c).edged(FOCUS),
        selected: Face::raised(0xc4, 0x86, 0x08, 0xe4, 0x0c),
        disabled: Face::raised(0x48, 0x3c, 0x12, 0x52, 0x16),
    },
    cap_index: grey(0x18),
    field: Faces {
        normal: Face::sunken(0x12, 0x18, 0x0a, 0x40),
        hover: Face::sunken(0x1a, 0x22, 0x0a, 0x54),
        pressed: Face::sunken(0x0c, 0x12, 0x08, 0x40),
        focused: Face::sunken(0x0a, 0x0e, 0x0a, 0x40).edged(FOCUS),
        selected: Face::sunken(0x12, 0x18, 0x0a, 0x40),
        disabled: Face::sunken(0x22, 0x24, 0x1a, 0x30),
    },
    number: Faces {
        normal: Face::flat(NONE, NONE),
        hover: Face::flat(grey(0x26), NONE),
        pressed: Face::flat(grey(0x3c), NONE),
        focused: Face::flat(grey(0x06), FOCUS),
        selected: Face::flat(NONE, NONE),
        disabled: Face::flat(NONE, NONE),
    },
    well: Face::sunken(0x04, 0x0a, 0x04, 0x42),
    tray: Face::sunken(0x18, 0x1c, 0x0a, 0x3a),
    lane: grey(0x10),
    groove: Face::flat(grey(0x08), NONE),
    track_rest: 0.62,
    track_lit: 1.6,
    track_lit_colour: 1.2,
    lit_grow: 1.0,
    axis: grey(0x46),
    thumb_gap: 0.0,
    histogram: [
        Color32::from_rgb(0x9c, 0x2c, 0x2c),
        Color32::from_rgb(0x2c, 0x84, 0x38),
        Color32::from_rgb(0x2c, 0x40, 0xa4),
        Color32::from_rgb(0xb4, 0xa0, 0x44),
        Color32::from_rgb(0xa4, 0x4c, 0xa8),
        Color32::from_rgb(0x44, 0xa2, 0xac),
        Color32::from_rgb(0xbc, 0xbe, 0xc4),
    ],
    zone: grey(0x1a),
    window: Face::raised(0x30, 0x2a, 0x08, 0x48, 0x08),
    shadow: Color32::from_black_alpha(0x80),
    ..B
};

pub const ALL: [Style; 3] = [A, B, C];

/// Which part of a thumbnail's frame says that the photo is picked or rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flagging {
    /// The foot under the photo, where the marks stand, is one solid bar.
    Foot,
    /// The whole frame: raised and lit for a pick, sunken for a reject.
    Relief,
    /// The left side of the frame, from top to bottom.
    Spine,
}

/// Three ways to show a flag on a thumbnail. The design uses the first one.
pub const FLAGS: [Style; 3] = [
    APPROVED,
    Style { flagging: Flagging::Relief, picked: grey(0xd0), ..APPROVED },
    Style { flagging: Flagging::Spine, picked: grey(0xf0), rejected: Color32::from_rgb(0xd2, 0x4c, 0x4c), ..APPROVED },
];

/// Round 2: B at 21 px rows with taller buttons, trails from the default, the slim blade, and three
/// homes for a group's name.
pub const ROUND_2: [Style; 3] = [round_2("1", Caption::Strip), round_2("2", Caption::Column), round_2("3", Caption::Tab)];

const fn round_2(name: &'static str, caption: Caption) -> Style {
    Style {
        name,
        grid: Grid {
            slider_row: 21.0,
            control_h: 22.0,
            form_row: 26.0,
            footer_key: 26.0,
            footer_h: 38.0,
            caption: 26.0,
            caption_first: 22.0,
            switch_w: 28.0,
            ..B.grid
        },
        thumb: Thumb::Blade { w: 5.0, wide: 7.0, h: 16.0 },
        caption,
        strip: Face { top: grey(0x3b), bottom: grey(0x3b), edge: NONE, lit: NONE, shade: grey(0x1a), under: NONE },
        wide_footer: true,
        track_rest: 0.82,
        track_lit: 1.7,
        track_lit_colour: 1.4,
        lit_grow: 1.0,
        lit_all: true,
        ..B
    }
}

/// Round 3: version 2 of round 2 with tabs on the mixer's card, switches as wide as a track, and the bold wheel.
pub const ROUND_3: Style = Style { thumb: FAMILIES[1].variations[0].1, card_tabs: true, ..ROUND_2[1] };

/// The approved style: round 3 with the new target on every on-photo tool. The whole design is drawn in it.
pub const APPROVED: Style = Style { name: "approved", on_photo: Icon::Target, ..ROUND_3 };

/// The approved style in the left column: the same rows, gaps and parts on narrower columns.
pub const SIDE: Style = Style { grid: Grid { label_w: 56.0, control_w: 176.0, ..APPROVED.grid }, ..APPROVED };

/// The approved style for the right column's forms, whose names are longer: photo information and import settings.
pub const FORM: Style = Style { grid: Grid { label_w: 114.0, control_w: 300.0, ..APPROVED.grid }, ..APPROVED };

/// A column of a Settings page: long names, and controls that hold a path.
pub const PREFS: Style = Style { grid: Grid { label_w: 132.0, control_w: 376.0, ..APPROVED.grid }, ..APPROVED };

/// The Export form. What a closed section holds stands where the controls of an open one do.
pub const EXPORT: Style = Style { grid: Grid { label_w: 136.0, control_w: 344.0, ..APPROVED.grid }, ..APPROVED };

/// The presets of a group in the Presets Manager: wide enough for four keys of one width under them.
pub const MANAGER: Style = Style { grid: Grid { label_w: 148.0, control_w: 376.0, ..APPROVED.grid }, ..APPROVED };

/// The preset list in Export, in the size for lists.
pub const EXPORT_LIST: Style = Style {
    grid: Grid { label_w: 56.0, control_w: 176.0, list_row: 22.0, ..APPROVED.grid },
    text: Type { body: APPROVED.text.list, ..APPROVED.text },
    ..APPROVED
};

/// The keys that name the modules, in the size of a window's title.
pub const MODULES: Style = Style { text: Type { body: APPROVED.text.window, ..APPROVED.text }, ..APPROVED };

/// The approved style in one of two cards side by side, which together fill the right column.
pub const PAIR: Style = Style { grid: Grid { label_w: 44.0, control_w: 147.0, ..APPROVED.grid }, ..APPROVED };

/// [`PAIR`] for the card that waits: its words step back to the second ink and its wheels rest darker.
pub const PAIR_WAITS: Style = Style {
    ink: PAIR.ink_dim,
    cap: Faces { normal: Face::raised(0x8c, 0x5c, 0x10, 0xa0, 0x18), selected: Face::raised(0x8c, 0x5c, 0x10, 0xa0, 0x18), ..PAIR.cap },
    track_lit: 1.2,
    ..PAIR
};

/// A slider in a card that waits, on the right column's own grid.
pub const WAITS: Style = Style { grid: APPROVED.grid, ..PAIR_WAITS };

/// B at 21 px rows with the trail from the default. Everything else, the resting tracks included, is B's.
pub fn trial() -> Style {
    Style { track_lit: 1.7, track_lit_colour: 1.4, lit_grow: 1.0, lit_all: true, ..with_rows(B, 21.0) }
}

/// `style` with another handle.
pub fn with_handle(style: Style, thumb: Thumb) -> Style {
    Style { thumb, ..style }
}

/// C with the app's present handle: a flat 8 px dot in an empty ring.
pub const TODAY_ON_C: Style = Style { thumb: Thumb::Round { size: 8.0 }, cap: A.cap, thumb_gap: A.thumb_gap, ..C };

/// `style` with slider rows of `row` points; text and everything else keep their size.
pub fn with_rows(style: Style, row: f32) -> Style {
    Style { grid: Grid { slider_row: row, ..style.grid }, ..style }
}

/// What a slider's track says about the photo.
#[derive(Clone, Copy, Debug)]
pub enum Track {
    Plain,
    /// Darker to lighter, and the other way round.
    Rise,
    Fall,
    Colour(&'static [Color32]),
    /// Grey to one colour of the mixer.
    Band(Color32),
}

impl Track {
    pub fn stops(&self, s: &Style) -> Vec<Color32> {
        let [dark, mid, light] = s.track;
        match self {
            Track::Plain => vec![mid, mid],
            Track::Rise => vec![dark, light],
            Track::Fall => vec![light, dark],
            Track::Colour(stops) => stops.to_vec(),
            Track::Band(c) => vec![grey(0x45), grey(0x45).lerp_to_gamma(*c, 0.6), *c],
        }
    }
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

// the app's own track colours
pub const TEMP: Track = Track::Colour(&[rgb(0x193961), rgb(0x47566a), rgb(0x60666d), rgb(0x70705b), rgb(0x737339), rgb(0x75742a)]);
pub const TINT: Track = Track::Colour(&[rgb(0x246123), rgb(0x2c552c), rgb(0x394739), rgb(0x4a3d4c), rgb(0x6b336b), rgb(0x872c87)]);
pub const VIBRANCE: Track = Track::Colour(&[rgb(0x787878), rgb(0xa05a70), rgb(0xd04068)]);
pub const SATURATION: Track = Track::Colour(&[rgb(0x787878), rgb(0xa8604e), rgb(0xdc4632)]);
pub const HUE: Track = Track::Colour(&[rgb(0x8c3a3a), rgb(0x8c8438), rgb(0x3f8a42), rgb(0x3a8688), rgb(0x3f4f96), rgb(0x84408a), rgb(0x8c3a3a)]);
pub const RED: Track = Track::Band(rgb(0xaa0000));
pub const ORANGE: Track = Track::Band(rgb(0xbb6600));
pub const YELLOW: Track = Track::Band(rgb(0xaaaa00));
pub const GREEN: Track = Track::Band(rgb(0x009900));
pub const AQUA: Track = Track::Band(rgb(0x00aaaa));
pub const BLUE: Track = Track::Band(rgb(0x0044cc));
pub const PURPLE: Track = Track::Band(rgb(0x7722aa));
pub const MAGENTA: Track = Track::Band(rgb(0xaa0077));
