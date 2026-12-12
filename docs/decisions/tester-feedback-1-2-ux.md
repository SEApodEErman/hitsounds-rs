# Decisions: UX pass on the tester-feedback round (D-182 to D-191)

Index: [decisions.md](../decisions.md) · Checklist:
[roadmap/tester-feedback-1-2-ux.md](../roadmap/tester-feedback-1-2-ux.md) · Parent:
[decisions/tester-feedback-1-2.md](tester-feedback-1-2.md)

A UX review of D-173 to D-181 (2026-12-12) found bugs (fixed without asking) and
proposed changes. The user took every proposed change, the smaller suggestions included
(2026-12-12).

## Settled questions (2026-12-12)

| ID | Decision |
|---|---|
| D-182 | **The implementer's open calls in D-178 and D-181 stand** (user, 2026-12-12). (1) *Mix in* goes into the moment's **highest** sounding channel, not the nearest higher one. (2) Pattern clips stay **Base-only and sample-channel-only**. (3) A hit a clip laid and then deleted in a lane **comes back** the next time its pattern is edited; *Make unique* and *Convert to hits* keep a change. |

## UX changes (2026-12-12)

| ID | Decision |
|---|---|
| D-183 | **Patterns are easy to find and to edit** (user, 2026-12-12; extends D-181). *Make pattern from selection* and *New pattern…* (an empty 4-beat pattern at the playhead, opening the editor) are in the Edit menu, the command palette and the `?` sheet. The pattern editor has a beat-number ruler, channel names pinned outside its horizontal scroll, a resizable, wider window, drag to paint, right-click to erase, a preview when a step turns on, and a note when steps sit on a finer snap than the one shown. Clips are coloured per pattern, the selected clip's siblings are highlighted, the stretch handle takes at most 30 % of a narrow clip, Delete removes the selected clip, Escape closes the editor and then clears the clip selection, and overlapping clips are marked. *Make unique* is hidden on a pattern with one clip, an unused pattern can be edited or deleted from the empty strip, and the "used by" text handles zero clips. |
| D-184 | **Tall rows keep normal-height controls** (user, 2026-12-12; refines D-176). The name button, merge badge and slot chip stay at the default row height at the top of a tall row. The resize edge is wider and centred on the seam, the hint bar shows the height while dragging, and *Reset row height* (channel menu) and *Reset all row heights* (View menu, palette) put rows back to the default. |
| D-185 | **Every new action is in the menus, the palette and the `?` sheet** (user, 2026-12-12; follows workspace.md §4 and §10.1). Row resize, groups and patterns go in the `?` sheet; *Collapse all groups*, *Expand all groups*, *Reset all row heights* and *Edit volume curve* go in the menus and the palette. |
| D-186 | **Mapper-facing names** (user, 2026-12-12). "When stacked" becomes **"On shared hits"** (to a mapper "stacked" means stacked hit circles); Fold and Unfold become **Collapse and Expand**; a clip's *Unlink* becomes **Convert to hits**; "Volume over time" and "level curve" become one name, **Volume curve**. The new help strings take the review's rewrites. All six languages change together. Code names (`StackRule`, `level`) stay. |
| D-187 | **A channel row shows its state** (user, 2026-12-12). A small badge on the rack row and the mixer strip when a channel is on *Drop* or *Mix in*, or has a volume curve; a collapsed group's header shows solo and mute markers, and its summary lane dims the ticks of muted members. |
| D-188 | **Costs and dead ends show where the choice is made** (user, 2026-12-12). The *On shared hits* choice shows *Mix in*'s custom index cost, as the volume curve does; on the top channel the choice is disabled with a note that nothing sits above it; the cost line is a short delta, `+3 custom indices (4 → 7)`. |
| D-189 | **Silence trimming tells you what it did** (user, 2026-12-12; refines D-180). A toast names what was cut (`Loaded kick.wav (trimmed 14 ms start, 120 ms tail)`); the channel's sample menu has *Choose again without trimming…* (a channel keeps only its project copy, so the file is asked for again); a sample is not re-encoded when under 1 ms would be cut at either end; an MP3 or FLAC kit key left untrimmed gets a notice. |
| D-190 | **A missing difficulty can be removed where it is seen** (user, 2026-12-12; extends D-173). The remove button is also beside the missing difficulty on the export page and on that difficulty's own panel, and the missing-difficulty notice says where to remove it. |
| D-191 | **Smaller follow-ups** (user, 2026-12-12). Shift+Left and Shift+Right step four snaps, as Shift+wheel does (amends D-174's "left unbound"); the mixer strips are tinted like the rack (D-175), with the tint softened for very light colours so muted text keeps 4.5:1; a new group opens its rename at once; double-clicking a collapsed group's lane band expands it; dragging a channel near a group shows an insertion line and a *Drop to join* or *Drop to leave* hint; View has a *Show Clips strip* toggle (saved in settings). |
