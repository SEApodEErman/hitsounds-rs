# Design: Channel rows — tint, height and groups (§19)

Status: in progress. Decisions: [D-175 onward](../decisions/tester-feedback-1-2.md).
Checklist: [roadmap/tester-feedback-1-2.md](../roadmap/tester-feedback-1-2.md).

Testers after v1.2.0 found the channel rack hard to read once a project has many
channels: every row is the same grey 30 pt strip, only the name button and the lit pads
carry the channel's colour, and there is no way to fold away channels you aren't
working on. This spec covers the three requests about rows. They change only the
editor: export output is untouched.

## 19.1 The whole row in the channel's colour (D-175)

Each channel's row leans toward its colour, in the rack and across its lane:

- **Lane**: the row's background is the timeline base (`BASE`, or `SURFACE` for the
  selected channel) moved 7 % of the way to the channel's colour, per sRGB channel
  (`theme::tint`). The selected channel's row moves 12 %.
- **Unlit pads** take the same tint over `PAD` / `PAD_ALT`, or the pads, which cover
  most of a zoomed-in lane, would hide it. The beat shading stays visible because both
  pad shades move by the same share.
- **Rack row**: the rack's `SURFACE` (`RAISED` when selected) gets the same tint, so a
  row reads as one band from the name button to the end of the lane.
- **A muted channel's tint is half as strong**, so a muted row reads quieter, as its
  lit pads already do.
- A row lit as a drop target keeps the accent surface, which says "drop here" more
  loudly than any channel colour.

The amounts are the quiet palette's rule (§10.2, "no colour wash"): a tint you notice
when rows sit side by side, never a fill. `theme::tests::row_tints_keep_text_and_lit_pads_readable`
checks every palette colour: primary text keeps 7:1 on a tinted row, muted text 4.5:1
(4:1 for the brightest custom colours, white and pure yellow), and a lit pad 3:1 against
its tinted row.

## 19.2 Resizable rows (D-176)

A row's height is the channel's, stored in the project (`Channel::row_height`, points,
`None` for the default row). Taller rows give an instrument lane more room for its
notes by pitch and make a busy channel easier to hit; they never change export.

- **The handle** is the bottom 4 pt of the channel's rack row. Hovering it shows the
  vertical-resize cursor, a firmer bottom line and a hint (*Row height*: drag to
  resize, double-click to reset). The lanes' own bottom edges don't resize: a drag
  there selects hits, as it always has.
- **Dragging** shows the new height live in the rack and the lanes, then sends one
  `Edit::SetRowHeight` on release. A height equal to the default row is stored as
  `None`. **Double-click** resets the row to the default.
- **Range**: 30 to 120 pt (`hs_core::channel::ROW_HEIGHTS`). The low end is the
  default row: the rack's controls (grip, mute light, solo, knob, name, slot) need
  it. The high end is four default rows.
- **Layout only, like monitoring (D-14a)**: the edit is not undoable, and undo and
  redo keep the rows' current heights, as they keep mute and solo.
- Everything that lays rows out reads one `editor::rows::Rows` per frame, so the rack,
  the lanes, the pads, hit-testing, scrolling and dragging hits to another channel
  (now the channel under the pointer, not a count of fixed-height rows) agree. Pads
  and lit hits fill the row's height less the usual inset.

## 19.4 Settled in planning

| Question | Answer |
|---|---|
| Tint the whole row, not just the name button and pads? | **Yes** (user, 2026-12-12, from tester feedback). |
| How strong? | *Claude's call:* 7 %, 12 % for the selected row, half for a muted one, so the quiet palette (D-60) holds and text keeps AA contrast. |
| Tint the unlit pads as well as the lane? | *Claude's call:* **yes**, otherwise zoomed-in lanes stay grey. |
| Resizable rows? | **Yes** (user, 2026-12-12, from tester feedback): drag a row's bottom edge. |
| One height for all rows, or one per channel? | *Claude's call:* **per channel, saved in the project**, as a DAW keeps track heights: you make the busy or melodic rows tall and leave the rest. |
| Undoable? | *Claude's call:* **no**, it is layout, like mute and solo. |
| Range | *Claude's call:* 30–120 pt; rows don't shrink below the size the rack's controls need. |
| Resize from the lane's edge too? | *Claude's call:* **no**, only the rack row's: a drag in the lanes selects hits. |
