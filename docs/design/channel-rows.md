# Design: Channel rows — tint, height and groups (§19)

Status: built. Decisions: [D-175 onward](../decisions/tester-feedback-1-2.md).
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

- **Mixer strips** are tinted too (D-191): 9 % toward the colour, 15 % when selected,
  half as much when muted, and a very light custom colour is softened until muted text
  on the strip keeps 4.5:1 (`theme::strip_tint`, tested for every palette colour and
  for white and yellow).

## 19.2 Resizable rows (D-176)

A row's height is the channel's, stored in the project (`Channel::row_height`, points,
`None` for the default row). Taller rows give an instrument lane more room for its
notes by pitch and make a busy channel easier to hit; they never change export.

- **The handle** is a 7 pt band centred on the seam under the channel's rack row
  (D-184; it was the bottom 4 pt), taking the pointer after every row so the next row
  never covers its lower half. Hovering it shows the
  vertical-resize cursor, a firmer bottom line and a hint (*Row height*: drag to
  resize, double-click to reset). The lanes' own bottom edges don't resize: a drag
  there selects hits, as it always has.
- **Dragging** shows the new height live in the rack and the lanes, then sends one
  `Edit::SetRowHeight` on release. A height equal to the default row is stored as
  `None`. **Double-click** resets the row to the default. While dragging, the hint bar
  reads *Row height: 64 pt*. *Reset row height* in the channel menu and *Reset all row
  heights* (View, palette) do the same (D-184).
- **A tall row keeps its controls at the default height** at its top: the grip, the
  mute and solo lights, the knob, the name plate with its merge badge and the slot chip
  never stretch (D-184). The lane's pads still sit in the row's middle.
- **Range**: 30 to 120 pt (`hs_core::channel::ROW_HEIGHTS`). The low end is the
  default row: the rack's controls (grip, mute light, solo, knob, name, slot) need
  it. The high end is four default rows.
- **Layout only, like monitoring (D-14a)**: the edit is not undoable, and undo and
  redo keep the rows' current heights, as they keep mute and solo.
- Everything that lays rows out reads one `editor::timeline_rows::Rows` per frame, so the rack,
  the lanes, the pads, hit-testing, scrolling and dragging hits to another channel
  (now the channel under the pointer, not a count of fixed-height rows) agree. Pads
  and lit hits fill the row's height less the usual inset.

## 19.3 Channel groups (D-177)

A group is a named, foldable folder over a **run of neighbouring channels**: main
drums, other instruments, a song section. It is an editor tool for finding your way in
a big rack. Export never sees it.

**Groups and priority (D-09).** Priority stays the flat channel order, top to bottom,
exactly as without groups. A group only names a contiguous stretch of that order, so
its members are always neighbours, and its header sits above its first member:

- A group never reorders anything by itself. Folding, unfolding, renaming and
  ungrouping leave the order, and so every merge, as it was.
- **Moving a group** (drag its header's grip onto a channel row or another header)
  moves its whole run as one block, which changes priority the same way moving each of
  its channels would. A spot inside another group's run moves to that run's end, so
  groups never split or nest.
- **Moving a channel** (drag its grip, or *Move up* / *Move down*) follows its new
  neighbours: it **joins** a group it lands strictly inside, **stays** in its group
  while a member is still next to it, and otherwise **leaves** it.
- **Putting a channel in a group** (drop it on the header, or *Move to group*) moves it
  to the end of the group's run; **Remove from group** moves it to just below the run.
  Both change its priority, and both say so by where the row goes.
- `Project::tidy_groups` restores the invariants after every edit and on load: a
  channel's group exists, members are contiguous (gathered under the first of them),
  and an empty group is gone. Ids are never reused.

**The header row** is 24 pt (`GROUP_ROW_HEIGHT`) in the rack and across the lanes, in
the chrome colour so it reads as a label, not a channel. In the rack, left to right: a
grip that drags the group, the fold caret, a folder icon, the name, and the member
count. A click anywhere on it collapses or expands; right-click offers Collapse / Expand (D-186),
Rename (an inline field, as for a channel) and Ungroup. A channel dragged over it lights
it as a drop target.

**Folding** hides the members' rack rows and lanes (`Rows` leaves them out) and
nothing else: they still play, export and count in every merge. A folded group's lane
band keeps a quiet summary of its members' hits, one thin tick each in the member's
colour, so the song's shape stays visible; the ticks can't be edited. Jumping to an
issue on a folded channel unfolds its group. Folding is layout, like a row's height
(D-176): not undoable, and undo keeps the current folds.

**Making groups**: a channel's menu has *New group from this channel* (named
*Group N*), *Move to group* (any other group) and *Remove from group*. More channels go
in by dropping them on the header.

## 19.2a A row shows its state (D-187)

A channel on *Drop* or *Mix in* (D-178), or with a volume curve (D-179), shows a small
icon for each at the end of its name plate, before the merge badge, where the plate
still leaves room for some of the name; the same icons sit at the top of its mixer
strip, and the plate's hover line names them (*On shared hits: Mix in*, *Has a volume
curve*). A collapsed group's header shows a solo tag when a member is soloed and a
mute icon when one is muted (brighter when all are), and its summary lane fades the
ticks of members that aren't heard.

## 19.3b Groups by hand (D-191)

- *Put in new group* opens the new group's name for typing at once, the whole name
  selected so typing replaces it; Escape keeps *Group 1*.
- A double-click on a collapsed group's lane band expands it, and its hover line says
  so.
- Dragging a channel over a row draws an accent insertion line where it will land
  (above the row when moving up, below it when moving down), and the hint bar says
  *Drop to join Hats* or *Drop to leave Hats* when the drop changes its group, worked
  out by `Project::group_after_move`, which is checked against the move itself.

## 19.3a In the menus (D-185)

View has *Collapse all groups*, *Expand all groups* and *Reset all row heights*, each
one non-undoable edit; the palette offers each while there is something to change, and
the `?` sheet lists row resize and the group gestures.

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
| Channel groups? | **Yes** (user, 2026-12-12, from tester feedback): collapsible folders such as main drums, other instruments, song sections. |
| How do groups relate to priority (D-09)? | *Claude's call:* **they don't change it.** Priority is still the flat row order; a group is a contiguous run of it, moving a group moves the run, and a moved channel joins or leaves by where it lands. No group-level priority, no nesting. |
| Does folding change export or what you hear? | *Claude's call:* **no**, it only hides rows. Mute and solo stay per channel. |
| Click on the header | *Claude's call:* folds or unfolds; rename is in its menu, so a double-click never folds twice. |
| Undoable? | Making, renaming, ungrouping and moving: **yes**. *Claude's call:* folding **no**, as row heights. |
| A colour of its own? | *Claude's call:* **no**: the header stays neutral so channel colours carry the meaning. |
