# Roadmap: Tester feedback after v1.2.0

Decisions: [decisions/tester-feedback-1-2.md](../decisions/tester-feedback-1-2.md)

## Bugs
- [x] A deleted difficulty blocks the export, and can't be removed from the project
  (D-173).

## Small additions
- [x] Left and Right step the playhead a snap (D-174).

## Planned (not built yet)
Each needs a spec in `docs/design/` and decisions before it is built. The user's answers
so far (2026-12-12) are noted; don't ask them again.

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
- [ ] **Linked pattern clips**, as in a DAW: a step pattern (for example 1/4 and 3/4)
  placed over parts of the song, where editing the pattern changes every copy. The
  user chose linked clips over a one-time stamp, so this needs a project format bump.
