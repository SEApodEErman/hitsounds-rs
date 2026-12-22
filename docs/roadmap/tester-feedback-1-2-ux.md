# Roadmap: UX review of the tester-feedback round (D-173 to D-181)

Parent: [roadmap/tester-feedback-1-2.md](tester-feedback-1-2.md) · Decisions:
[decisions/tester-feedback-1-2.md](../decisions/tester-feedback-1-2.md) · Specs:
`docs/design/` §19 to §23

A UX review of everything in `git log 72264c4..a6cad56` (2026-12-12), from the code,
specs and strings, not from the running app. File and line references below are from
the review at `a6cad56` and may have moved.

Decisions: [decisions/tester-feedback-1-2-ux.md](../decisions/tester-feedback-1-2-ux.md)
(D-182 to D-191). **The user took all of part B and the smaller suggestions**
(2026-12-12), and kept the implementer's three open calls as built (D-182).

## Resume here (2026-12-12)
**Everything below is built** on `main` (not pushed), one commit per item, each with
tests, in all six languages: part A in `94ae80d` to `fabd74a`, part B and D-191 in
`08344e1` to `7fd24ca`. One change from the review's wording: *Reload without
trimming* became *Choose again without trimming…*, since a channel keeps only its
project copy (D-189, design §22.1a).

Nothing here has been seen in the running app yet. Before the release that ships it,
add to the hand checks in [tester-feedback-1-2.md](tester-feedback-1-2.md) *Before
release*: the pattern editor (ruler, pinned names, drag painting, resize), clip colours
and overlap bars, the Drop veil and Mix in cap at several zooms, tall rows, state icons
on the rack and mixer, the mixer tint with a light custom colour, the group drop hint,
and the trim toast.

## A. Bugs: fix without asking (after confirming)
- [x] **Pattern Length field deletes steps while you type** (blocker). `clips.rs` about
  600 to 613: the `DragValue` keeps the default `update_while_editing` and commits
  `PutPattern` on every change, and `Pattern::normalized` drops steps past the length.
  Typing `16` over a 4-beat pattern goes through `1` and wipes beats 2 to 4 in every
  clip; a drag adds one undo step per value. Fix: `.update_while_editing(false)` and
  commit on release or Enter (as `export_view.rs` does).
- [x] **Ctrl+A selects hits in folded groups**, so Delete or a drag changes hits that
  can't be seen. `timeline.rs` `select_all`, about line 1036. Skip folded members, as box
  select does. Also: selecting a folded channel from the mixer or the command palette
  (`Intent::SelectChannel`) should unfold its group and scroll to it, as the issue jump
  does.
- [x] **Folding a group or resizing a row marks the project unsaved**, and Ctrl+Z can't
  clear it (it undoes real work instead). `session.rs` `projects_same_saved`: normalise
  `row_height` and `group.folded` as `muted` and `solo` already are.
- [x] **The volume curve lane stays on the old channel** after selecting another one,
  and Escape doesn't leave it (`editor/mod.rs` about 457, `timeline.rs` `level`). Leave
  curve mode on a channel switch and on Escape.
- [x] **The Drop mark is a fixed 7 pt stripe** (blocker). `paint_timeline.rs` `stacked_mark`,
  about 1239: wrong when zoomed in, spills onto neighbours when zoomed out, and covers
  the wrong place on instrument notes. Dim the whole pad or note instead.
- [x] **The Mix in mark looks like the merge warning**: the same 7 × 2 bar under the pad
  (`paint_timeline.rs` about 1246 vs `merge_mark`), and `CHANNEL_COLORS[1]` is close to
  `t::WARNING`. Give Mix in its own shape or place (for example a cap on top).
- [x] **The volume curve's index count ignores *Base hitsounds only***
  (`hs-export/src/diff_plan.rs` about 342, `custom_index_count`): include the base plan when
  `export.base_hitsound_diff` is on.

## B. UX changes: the user picks
- [x] **B1. Patterns are nearly impossible to find** (blocker). The only way in is a
  right-click on empty lane space with hits selected on Base. Add *Make pattern from
  selection* and *New pattern…* (an empty 4-beat pattern at the playhead, opening the
  editor) to the Edit menu, the command palette and the `?` sheet. Pattern editor: a
  beat-number ruler, channel names pinned outside the horizontal scroll, a resizable
  and wider window (about 680 pt), drag to paint, right-click to erase, audition on
  step on, and a note when steps sit on a finer snap than shown. Clips: a colour per
  pattern and a highlight on the selected clip's siblings, a stretch handle no more
  than 30 % of a narrow clip, Delete removes the selected clip, Escape closes the
  editor and then deselects, and overlapping clips are marked. *Make unique* is hidden
  when a pattern has one clip; unused patterns can be edited or deleted from the empty
  strip; `pattern-used-by` gets a `[0]` branch.
- [x] **B2. Tall rows stretch the controls.** `channel_rack.rs` about 1389 and 1618: the name
  button, merge badge and slot chip fill up to 120 pt while the knobs stay 22 pt. Pin
  them to normal height. Widen the resize edge from 4 pt to 6 to 8 pt, centred on the
  seam, and show the height in the hint bar while dragging. Add *Reset row height* to
  the channel menu and *Reset all row heights* to View and the palette.
- [x] **B3. New features are missing from the `?` sheet, menus and palette**, against
  workspace.md §4 and §10.1 (every action in the menus by name, every gesture in the
  sheet). Add row resize, groups and patterns to the sheet, and *Collapse/Expand all
  groups*, *Reset all row heights* and *Edit volume curve* to the menus and
  `palette.rs`.
- [x] **B4. Renames**, with Neon's rewrites for most new help strings (see below):
  "When stacked" → "On shared hits" (to a mapper, "stacked" means hit circles); Fold /
  Unfold → Collapse / Expand; clip *Unlink* → *Convert to hits*; "Volume over time" and
  "level curve" → one name, "Volume curve".
- [x] **B5. Show state on the channel row**: a small badge when a channel is on Drop or
  Mix in, or has a volume curve (on the rack and the mixer strip); solo and mute
  markers on a folded group's header, with muted members' ticks dimmed in its lane.
- [x] **B6. Show costs and dead ends where the choice is made**: Mix in shows its
  custom index cost as the volume curve does; the top channel's rule is disabled with
  a note that nothing sits above it; the volume curve cost line becomes a short delta
  (`+3 custom indices (4 → 7)`).
- [x] **B7. Silence trimming is silent.** A toast naming what was cut
  (`Loaded kick.wav (trimmed 14 ms start, 120 ms tail)`), *Reload without trimming* in
  the channel's sample menu, no OGG re-encode when almost nothing is cut, and a notice
  for MP3 or FLAC kit keys left untrimmed.
- [x] **B8. Missing difficulties**: the remove button only exists on Base's Difficulty
  tab. Add it to the export page beside the missing difficulty and to that
  difficulty's own panel, or keep the missing tab in the layer strip from opening into
  an empty layer. Make `notice-missing-diff` say where to remove it.

### Smaller suggestions in the review (all built, D-191)
- Shift+Left and Shift+Right step 4 snaps, like Shift+wheel (D-174 left them unbound).
- `help-sheet-step-one-snap` → "Step back / forward one snap (a beat while playing)".
- Tint the mixer strips like the rack (D-175), perhaps at 9 % and 15 %, and soften the
  tint for very light custom colours so muted text keeps 4.5:1.
- Groups: rename the new group as soon as it's made, double-click a folded lane band to
  expand, and an insertion line and a "Drop to join / leave Drums" hint while dragging
  a channel near a group.
- A *Show Clips strip* toggle in View, since the strips above the lanes now take a lot
  of height on small windows.

### Copy rewrites proposed
- `review-remove-difficulty` → "Remove from project (deletes its overrides and
  settings; Ctrl+Z undoes)".
- `rail-group-hint` → "Groups hide rows only: audio, priority and export stay the same".
- `rail-new-group` → "Put in new group".
- `channel-stacked-drop-hint` → "Drop: skip this channel when a higher row plays at
  the same time".
- `channel-stacked-mix-hint` → "Mix in: bake into the highest channel's sample (no
  extra whistle or clap)".
- `channel-stacked-mix-help`: say it bakes the sound into the highest channel's custom
  sample with no extra hitsound, so players with beatmap hitsounds off don't hear a
  stray skin whistle or clap, and that it may add custom indices.
- `canvas-stacked-drop` → "skipped under { $channel }".
- `rail-level-note` → "Mix share · may add custom indices" (it truncates today).
- `canvas-make-pattern-hint` → "Turn the selected hits into a reusable pattern clip.
  Editing the pattern updates every copy."
- `clips-strip-hint` → "Pattern clips repeat a drum pattern across the timeline.
  Editing a pattern updates every clip of it."
- `clips-duplicate` → "Duplicate right after"; `pattern-delete` → "Delete pattern and
  all its clips".

All six locales need the same changes (CLAUDE.md), and the every-language layout tests
must still pass.
