# Decisions: Tester feedback after v1.2.0 (D-173 onward)

Index: [decisions.md](../decisions.md) · Checklist: [roadmap/tester-feedback-1-2.md](../roadmap/tester-feedback-1-2.md)

## Deleted difficulties (2026-12-12)

A tester deleted a difficulty's `.osu` and could no longer export. The export page
greyed out the missing difficulty's include switch, so a difficulty that was still
included could not be left out, and the export stopped on it. The project also had no
way to drop the difficulty.

| ID | Decision |
|---|---|
| D-173 | **A missing difficulty can be left out of the export and removed from the project** (user, 2026-12-12, from tester feedback; refines D-94). (1) On the export page, the include switch of a missing difficulty works while it is on, so it can be switched off; once off it can't be switched back on until the file returns. (2) On the base layer's Difficulty tab, a missing difficulty has a trash button that removes it and its rules and changes from the project (`Edit::RemoveDiff`, one undo step). A `.osu` that is still in the mapset can't be removed this way, since the next refresh would add it back. A removed difficulty that was open closes to the base layer. |

## Arrow keys (2026-12-12)

| ID | Decision |
|---|---|
| D-174 | **Left and Right step the playhead a snap, as in osu!'s editor** (user, 2026-12-12, from tester feedback; extends D-42). `Action::SeekBack` and `Action::SeekForward`, rebindable (D-92), in the Playback group, and they repeat while held. A press moves exactly as one wheel notch does: one snap of the current divisor while paused, a beat while playing, chained across quick presses (D-92), and the view follows when Follow is on. They work in the piano roll too, where Up and Down still transpose. Shift+arrows are left unbound. |

## Channel rows (2026-12-12)

Spec: [design/channel-rows.md](../design/channel-rows.md) (§19).

| ID | Decision |
|---|---|
| D-175 | **Each channel's whole row is tinted in its colour** (user, 2026-12-12, from tester feedback; refines D-60). The lane, its unlit pads and the rack row move 7 % toward the channel's colour (12 % when selected, half as much when muted). *Claude's call:* the amounts, and tinting the pads too, so the quiet palette holds and text keeps AA contrast (tested). A drop target keeps the accent surface. |
| D-176 | **Channel rows are resizable** (user, 2026-12-12, from tester feedback; extends D-61). Drag the bottom edge of a channel's rack row; double-click resets it. *Claude's call:* the height is **per channel, saved in the project** (`Channel::row_height`, 30–120 pt, `None` = the default 30 pt), and like monitoring (D-14a) it is never undoable and never affects export. Only the rack row's edge resizes; the lanes keep their drag-to-select. |
