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

## 19.4 Settled in planning

| Question | Answer |
|---|---|
| Tint the whole row, not just the name button and pads? | **Yes** (user, 2026-12-12, from tester feedback). |
| How strong? | *Claude's call:* 7 %, 12 % for the selected row, half for a muted one, so the quiet palette (D-60) holds and text keeps AA contrast. |
| Tint the unlit pads as well as the lane? | *Claude's call:* **yes**, otherwise zoomed-in lanes stay grey. |
