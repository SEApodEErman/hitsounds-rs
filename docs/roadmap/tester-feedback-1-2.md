# Roadmap: Tester feedback after v1.2.0

Decisions: [decisions/tester-feedback-1-2.md](../decisions/tester-feedback-1-2.md)

## Bugs
- [x] A deleted difficulty blocks the export, and can't be removed from the project
  (D-173).

## Small additions
- [x] Left and Right step the playhead a snap (D-174).

## Feature requests (built 2026-12-12)
Each has a spec in `docs/design/` (§19 to §23) and decisions D-175 to D-181. Nothing
here has been checked by hand in the running app or in osu!stable yet: that, and new
screenshots for the wiki, come before the release that ships them. Their channel
fields and patterns need project format 4 (D-181).

- [x] **Resizable channel rows**: drag a row's bottom edge. Rows were a fixed
  `theme::ROW_HEIGHT` (30 pt); each channel now keeps its own height (D-176, §19.2).
- [x] **Tint the whole row in the channel's colour**, so channels are easy to tell
  apart. Only the name button and the pads used the colour (D-175, design §19.1).
- [x] **Channel groups**: collapsible folders (main drums, other instruments, song
  sections). Priority stays the row order; a group is a run of it (D-177, §19.3).
- [x] **A "when stacked" rule per channel** (refines D-09; D-178, design §20). A tester's hi-hats on Soft
  hitwhistle became whistles on every snare hit; they want the map to sound right with
  beatmap hitsounds off. The user chose a per-channel option over a rule graph: when
  the channel shares a moment with a higher channel, *keep* (today's hierarchy merge),
  *drop*, or *mix its audio into the higher channel's sample*. On its own, it plays
  its own slot (for example Drum hitwhistle).
- [x] **Per-channel volume over time**, hidden behind a button in Channel settings (D-179, design §21). The
  user chose a **mix-ratio curve**: it changes the channel's level inside mixes, every
  new level may need another custom index, and the index count shows that cost. The
  greenline volume stays the D-44 envelope.
- [x] **Trim leading and trailing silence from samples when they are loaded** into a
  channel (a sample or a kit key), not at export (D-180, design §22).
- [x] **Linked pattern clips**, as in a DAW: a step pattern (for example 1/4 and 3/4)
  placed over parts of the song, where editing the pattern changes every copy. The
  user chose linked clips over a one-time stamp; project format 4 (D-181, design §23).

## Resume here (2026-12-12)
- A code review of the seven feature commits found 13 problems, all fixed in
  `e5ed0cd`, `231c2bd` and `a6cad56` (trim on load, pattern clips, groups and id
  counters).
- A UX review came next. Its bugs are fixed and every change the user took is built
  (D-182 to D-191): see
  [roadmap/tester-feedback-1-2-ux.md](tester-feedback-1-2-ux.md).

## Before release
- [ ] Hand checks in the running app on a real mapset copy: row tints and heights,
  groups, the *when stacked* switch and lane marks, a level curve on the Hit volume
  lane, trimmed loads, and making, moving, stretching and editing pattern clips.
- [ ] Hand checks of the UX pass (D-182 to D-191): the pattern editor (ruler, pinned
  names, drag painting, resize), clip colours and overlap bars, the Drop veil and
  Mix in cap at several zooms, tall rows, state icons on the rack and mixer, the
  mixer tint with a light custom colour, the group drop hint, and the trim toast.
- [ ] In osu!stable: an export with a *Mix in* hat (D-178) and a level curve (D-179),
  with beatmap hitsounds on and off.
- [x] Screenshots for the wiki sections these changed (First project, Keysounds), plus
  keysound folding (D-192) and the song audio chooser (D-193), 2026-12-13.
