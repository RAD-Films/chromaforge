# Handle variations

**Overall pick: C2, Colour cap.** The white line gives the exact value. In the Color Mixer each handle wears its own colour, so
a moved slider is found by colour; on grey tracks the cap is neutral grey. Blacks -6 shows 4 px of trail.

Everything here is drawn on style B at 21 px rows, as in `B-21px.png`, with the trail added.

The trail is the bright part of the track from the default to the handle. The last column says how much of it shows at
Blacks -6, the smallest move on the sheets. Sizes are in pixels at 100 %.

| | Variation | What changes | Size | Trail at -6 |
|---|---|---|---|---|
| | Fader cap | The original: light body, dark line, the same at its default | 9 x 14 | 4 px |
| **F1** | **Dark cap** | Dark body; its line turns from grey to white once the value has moved | 9 x 16 | 4 px |
| F2 | Ridge cap | Two slopes, one lit and one in shade; the ridge between them is the value | 9 x 16 | 4 px |
| F3 | Beam cap | Two light ends on a thin stem, with the track in view between them | 11 x 16 | 7 px |
| F4 | Stripe cap | A broad stripe: dark on grey tracks, the track's colour on coloured ones | 11 x 14 | 3 px |
| | Camera wheel | The original: five fine ribs | 13 x 10 | 2 px |
| W1 | Bold wheel | Three broad ribs, the middle one light | 13 x 12 | 2 px |
| W2 | Upright wheel | Turned upright and narrow, ribs across, a white line at the value | 9 x 16 | 4 px |
| **W3** | **Smooth drum** | No ribs: polished metal, lightest at the value | 11 x 12 | 3 px |
| W4 | Half wheel | The wheel sits under the track and a white pointer rises across it | 13 x 16 | 7 px |
| | Colour window | The original: a frame round a small pane | 13 x 14 | 2 px |
| C1 | Slim window | Narrow and tall, thin frame, large pane with a tick at each end | 9 x 16 | 4 px |
| **C2** | **Colour cap** | The whole cap takes the track's colour, with a white line at the value | 9 x 14 | 4 px |
| C3 | Colour flag | A chip of colour above the track on a thin white stem | 11 x 16 | 7 px |
| C4 | Shutter | Dark frame: closed at the default, open on the colour once moved | 11 x 14 | 3 px |

## Pick per family

- **Fader: F1.** It fixes the weak point best: at the default the line goes grey, after a change it is the lightest thing on the
  track. Its body is dark, so it asks for a drag less loudly than a light cap. F2 is the one with most depth.
- **Wheel: W3.** The calmest in a stack, with a clear centre. It gives up the ribs, so it reads more as a drum than as a camera
  wheel. W2 keeps the ribs and shows more trail, and is busier.
- **Window: C2.** C3 shows the most trail, but its weight sits above the track. C4 is the quietest at the default, but marks the
  value only by its middle.

All twelve rest darker at the default, turn lighter when hovered and dragged, and keep at least 4 px between stacked rows.
The three originals keep their shape and size and are drawn in B's greys.
W1 fixes the blurred ribs only: at Blacks -6 it shows as little trail as the original.

## Pictures

`fader.png`, `wheel.png`, `window.png` at real size, each with `-2x.png` and `-closeup.png` (8 times; the window close-ups are on
an orange track). `panel-fader.png`, `panel-wheel.png` and `panel-window.png` show F1, W3 and C2 in the
`B-21px.png` panel: only the handle and the trail differ from it.
