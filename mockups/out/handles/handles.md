# Five slider handles

**My pick: 2, Slim blade.** The bar is the value, so there is no centre to look for. It covers the least track, so even a
small move such as Blacks -6 shows its lit span. Handles at their default line up with the zero line and almost
disappear into it, which makes the changed ones stand out. It grows from 5 to 7 px under the pointer.

**What it gives up:** it looks the least raised of the five. If depth matters most, take 5, Pyramid.

| | Handle | Idea | Size | Weak point |
|---|---|---|---|---|
| | Today | Flat dot | 8 x 8 | Its centre has to be guessed; no depth |
| | C, fader cap | Light cap, dark centre line | 9 x 14 | As light at its default as after a change |
| 1 | Colour window | A frame round the track's colour at the value; two notches mark the spot | 13 x 14 | The busiest in a tall stack; small moves hide behind it |
| 2 | Slim blade | One tall, narrow bar | 5 x 16, 7 x 16 when hovered or dragged | The least raised |
| 3 | Twin pointers | Two wedges point at the value from above and below; the track stays in view | 11 x 16 | Two small pieces, so the least to take hold of by eye |
| 4 | Camera wheel | A low ribbed wheel, like a camera's dial, with one light rib at the value | 13 x 10 | Fine ribs; small moves hide behind it |
| 5 | Pyramid | Four lit sides; its upper and lower points mark the value | 13 x 14 | Small moves partly hide behind it |

Sizes are in pixels at 100 %, outline included. A 1 px shadow falls below each new handle.

**The same for all five**

- They rest darker while the value is the default and turn light once it has moved. Today's dot and the C cap keep one shade.
- The full row height between the label and the number takes the pointer, so every handle is equally easy to grab with a mouse.
- In 20 px rows, stacked handles keep at least 3 px between them.
- The handle is one field, `thumb`, in `Style`. All five are drawn and tested in A, B and C; the pictures show C.

**Pictures:** `handles.png` (real size), `handles-2x.png`, `handles-closeup.png` (8 times, with an extra column for a value at its
default) and `panel-1.png` to `panel-5.png`. Today's dot is shown on C's tracks, so only the handle differs.

A sixth idea, two pads with a gap at the value, was drawn and dropped: at real size it broke up into specks.
