# Develop right panel, three styles

**Recommendation: C.** It is the only one where the panel shows the edit. A track lights up from its default to its cap,
so one look down the panel says what changed, which way and how far, and untouched sliders stay quiet. Labels are printed
on the panel, right beside one recess that holds the tracks and a single lane of numbers, so the eye has one straight line
to follow. It costs no height: rows, gaps and text are the same as in A and B.

| Picture | What it is |
|---|---|
| `A.png` | Today's Charcoal look on a strict grid. Flat. |
| `B.png` | The same structure with light on it: raised bars and keys, sunken trays, number wells and grooves. |
| `C.png` | Studio pro: fader caps, one recess per group, lit edits, a line through the shared zero. |
| `A-2x.png`, `B-2x.png`, `C-2x.png` | The same three drawn at 2 pixels per point. |
| `B-21px.png` | B with 21 px slider rows. |
| `parts.png` | Every part of C in each state it has. |

In every picture Exposure is hovered, Highlights is being dragged, the Clarity value is being typed and Dehaze is disabled.

## Density

| | Lightroom Classic | Chromaforge today | A | B | C | B-21px |
|---|---|---|---|---|---|---|
| Slider row to slider row | 20 px | 19 px | 20 | 20 | 20 | 21 |
| Slider rows in 1000 px | 50 | 52 | 50 | 50 | 50 | 47 |
| Contrast to Highlights | 33 px | 19 px | 32 | 32 | 32 | 33 |
| Tint to Exposure | 52 to 53 px | 39 px | 48 | 48 | 48 | 49 |
| Blacks to Texture | 52 to 53 px | 45 px | 48 | 48 | 48 | 49 |
| Track, share of panel width | 59 % | 73 % | 64 % | 64 % | 63 % | 64 % |
| Section title row | 32 px | 26 to 34 px | 32 | 32 | 32 | 32 |
| Last row in view | | Retouch header | Retouch header | Retouch header | Retouch header | Hot pixel tick boxes |

Today's gaps are measured on `today-right-panel.png`, its track on `owner-right-panel.png`, which is the same 450 px width as
these pictures (the track is 61 % when the panel is 317 px wide). **The tracks here are shorter than today's:** 288 px, 280 in C,
against about 330. That width went to the number cells and to room at both ends of the track. All 32 slider rows are in view in all four pictures.

## Style numbers

The same in A, B and C: spacing step 4. Margin 12, label column 70, gutter 12, control column 344, of which the number takes
44. Every label, drop-down, switch, track, tick box and bottom button starts or ends on those lines. Text 10.5, 12, 13, 15.
Controls 20 high, text at least 7 from any side border. Histogram 112, bottom row 36. Text `#FFFFFF`, second `#C8C8C8`, unavailable
`#787878`. Blue `#0165DD` only where something is switched on, `#4A93F0` for keyboard focus.

| | A | B | C |
|---|---|---|---|
| Corner radius | 3 | 3 | 2 |
| Panel, seam | `2D`, `1C` | `32`, `14` | `29`, `0C` |
| Section bar, top to bottom | `3B` flat | `49` to `3A`, lit line `5E` | `3C` to `30`, lit line `50` |
| Button, top to bottom | `3D`, outline `56` | `50` to `3E`, lit line `68` | `44` to `36`, lit line `58` |
| Selected | `62` flat | `78` to `66` | `74` to `64` |
| Field | `22`, outline `46` | `17` to `20`, lip `48` | `12` to `18`, lip `40` |
| Group | space and a line | sunken tray `24` to `29` | recess `18` to `1C`, number lane `10` |
| Thumb | round 10 | round 12, domed | fader cap 9 x 14 with index line |
| Track | 2 px | 2 px in a groove | 2 px in a groove, 4 px where lit |
| Number cell height | 16 | 16 | 18 |

Greys are one byte (`2D` is `#2D2D2D`). Everything is in `crates/ui-kit-mockups/src/style.rs`.

## Where rows were joined to make room

Each control keeps its place in the order. Five things moved onto a shared line:

- Original Photo, the RGB reading and the RGB drop-down: left, centre and right of one line under the histogram.
- `on 074 R5 C` sits beside the profile instead of under it.
- The on-photo picker sits on the Hue, Saturation, Luminance, All line.
- The AI Denoise tick box is the name of its own group, so the words appear once.
- The two hot pixel tick boxes share a line.

The price: the histogram is 112 px high, about 121 today. Stacking the hot pixel boxes again would take 20 px more from it, or
scroll Retouch out of view. The line `342 fixed: 342 known for camera` from the owner's screen is not in the mockups, as it
is not in the list of contents.

## What egui could not draw

- **Gradients, bevels and inner shadows** on rounded shapes: drawn as small meshes on whole pixels (`paint.rs`).
- **Equal-width digits:** egui gives no access to Inter's table figures. Numbers are right aligned instead, so the last digit
  lines up and a `1` takes less room than a `0`.
- **Several states at once:** there is one pointer, so the pictures set the four states by name. In the running code hover,
  press, drag, double-click reset, switches and folding sections answer the real pointer. Typing into a number is only drawn.
- **Sharper letters:** placing letters on whole pixels made stems crisper and left uneven gaps inside words, so the app's
  own even spacing stays.

The pictures come from a copy of the app's own CPU painter, so no graphics card or window was involved. To draw them again:
`cargo run -p ui-kit-mockups`.

For later: before this crate reaches `main`, `cargo xtask layers` needs a line for it in `xtask/src/layers.rs`.
