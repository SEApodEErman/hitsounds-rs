# Design: Linked pattern clips (§23)

Status: built. Decisions: [D-181](../decisions/tester-feedback-1-2.md).
Checklist: [roadmap/tester-feedback-1-2.md](../roadmap/tester-feedback-1-2.md).

## 23.1 What they are

A tester hitsounds a song with the same drum groove in many places: hats on 1/4 and
3/4, a kick on the beat, a snare on 2 and 4. Copy and paste (D-88) repeats it, but a
change afterwards must be made in every copy. A DAW solves this with **linked pattern
clips**, and the user chose that over a one-time stamp (2026-12-12):

- A **pattern** is a named step rhythm across sample channels, a whole number of beats
  long. Steps are counted in 1/48 of a beat (`TICKS_PER_BEAT`), which every snap
  divisor the editor offers divides.
- A **clip** lays a pattern over a stretch of the song, `start..end`, repeating it from
  its start. A clip longer than its pattern repeats it; a shorter one plays part of it.
- **Editing the pattern changes every clip of it at once.**

## 23.2 How a clip becomes hits

A clip's hits are **ordinary base-layer events**. Projection, difficulty overrides,
the *when stacked* rules, preview and export see nothing new: they read channel events
as always (D-16, D-26). Each clip keeps the list of hits it laid (`Clip::hits`):

- **Laying** a clip (placing, moving, stretching it, or editing its pattern) first takes
  its old hits back out, then lays the pattern again from the clip's start and adds
  the new hits. A hit another clip also lays stays.
- A step's time comes from the **beat grid** of the layer's red lines, crossing red
  lines the way the snap does, and is **truncated to whole ms** as stable keeps an
  object (D-171). Laying needs the grid, which comes from a difficulty, so the editor
  works the hits out (`Pattern::lay`) and sends them in the edit
  (`Edit::PutPattern`); applying an edit needs no grid and `hs-core` stays pure.
- Like every hit, a clip's hits stay at their times when red lines change later (D-32);
  the next layout of the clip uses the new grid.
- **A hit edited in a lane** (deleted, moved) is the user's own from then on: the clip
  forgets it. The pattern lays it again on its next edit, so an exception that should
  last belongs in its own pattern (*Make unique*) or outside a clip (*Convert to hits*).
- A clip owns every hit it lays, including one that was already there; deleting the
  clip removes it. Steps on a channel that is gone, or on an instrument channel (a
  moment needs a pitch, D-96), are skipped. Patterns live on the **Base layer** only.

## 23.3 In the editor

- **Make a pattern**: select hits on Base, right-click empty lane space, *Make pattern
  from selection*. The pattern starts on the beat at or before the first hit and is as
  many whole beats long as the hits need; a clip lays it where the hits were, so
  nothing moves (one undo step). It is also in the Edit menu and the command palette
  (D-183).
- **New pattern…** (Edit menu, palette) makes an empty 4-beat pattern with a clip from
  the beat at or before the playhead, and opens the pattern editor on it once the
  project has it (D-183).
- **The Clips strip** (26 pt, labelled *Clips* in the rack) sits between the Objects
  strip and the lanes on Base once the project has a pattern. *Show the Clips strip*
  in View (and the palette) hides it to give the lanes its height; the choice is kept
  between runs, and making a pattern shows the strip again (D-191). Each clip is a block
  with the pattern's name and a faint line at each repeat, tinted in its pattern's
  colour (from the channel palette by pattern id) with a stripe of it down its left
  edge; the selected clip's other clips are tinted stronger and outlined in it. Where
  clips overlap, an amber bar runs along the strip's foot and the hover line says
  their hits mix (D-183). A click selects a clip; Delete removes it with its hits, and
  Escape closes the pattern editor first, then lets go of the clip. A press on the
  lanes lets go of it too.
  - Drag a clip to move it, by whole snaps of the current divisor; drag its right end
    to stretch it (at least one step long). The stretch handle is 6 pt, but never more
    than 30 % of a narrow clip, so a short clip can still be moved. Both lay it again on release.
  - Double-click opens the pattern editor. Right-click: *Edit pattern…*, *Duplicate
    right after*, *Make unique* (its own copy of the pattern), *Convert to hits* (D-186; remove the clip,
    keep its hits as ordinary hits), *Delete clip* (with its hits).
  - Right-click empty strip: *Place pattern* lists the patterns; the clip starts at the
    snapped time and is one pattern long. A pattern no clip uses is listed first, under
    *Not placed yet*, to edit or delete (D-183). *Make unique* is left out on a pattern
    with one clip.
- **The pattern editor** is a resizable window, 680 pt wide at first (D-183): the name,
  the length in beats (1–64, applied when typing ends or a drag lets go, so a shorter
  value on the way never drops steps), the snap of its grid (1/1 to 1/16, opened at the
  finest the steps need, at least 1/4), a beat-number ruler, and a row of step cells
  per sample channel, shaded by beat as the rack's pads are and lit in the channel's
  colour. The channel names stay put while the ruler and cells scroll sideways. A
  click toggles a cell and a right-click clears it; a drag paints every cell it passes
  as the first became, or clears them with the right button. A step turning on plays
  its channel. Steps on a finer snap than shown are kept and named in a note. Each
  change lays every clip of the pattern again and is one undo step. It says how many
  clips use the pattern (none: how to place it) and can delete the pattern with its
  clips.

## 23.4 The project file: format 4

Format 4 (`FORMAT_VERSION`) adds `patterns`, `clips`, `next_pattern_id` and
`next_clip_id`, each left out of the file while empty. A format-3 file loads unchanged
and saves as format 4; a format-4 file is refused by an older app (*newer than
supported*), which also protects the channel fields of the same release a format-3 app
would drop on save (row heights, groups, *when stacked* and level curves, D-176 to
D-179). Loading tidies a hand-edited file: a clip of a missing pattern goes, and a clip
lists only hits that are on the base layer. Tests: `hs-core`
`format_3_upgrades_to_format_4_and_pattern_clips_round_trip`.

## 23.5 Settled in planning

| Question | Answer |
|---|---|
| A one-time stamp, or linked clips? | **Linked clips** (user, 2026-12-12): editing the pattern changes every copy. |
| Project format | **A format bump** (user): format 4, with a migration test. |
| How are clip hits stored? | *Claude's call:* **as ordinary base events**, with each clip listing the hits it laid, so nothing downstream changes and a pattern edit can take exactly those back out. |
| Pattern resolution | *Claude's call:* 1/48 beat, so every editor snap divisor fits; a pattern is whole beats long (1–64). |
| Where can patterns be used? | *Claude's call:* **Base only, sample channels only** (instrument moments need notes). |
| A hit edited in a lane | *Claude's call:* it leaves the clip; the pattern lays it again on its next edit. *Make unique* and *Convert to hits* keep exceptions. |
| Moving and stretching | *Claude's call:* by the current snap; a moved clip keeps its length in beats. |
| Timing changes | *Claude's call:* clip hits stay put like any hit (D-32); the next layout uses the new grid. |
