# Decisions: Tester feedback after v1.2.0 (D-173 to D-181)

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
| D-174 | **Left and Right step the playhead a snap, as in osu!'s editor** (user, 2026-12-12, from tester feedback; extends D-42). `Shortcut::SeekBack` and `Shortcut::SeekForward`, rebindable (D-92), in the Playback group, and they repeat while held. A press moves exactly as one wheel notch does: one snap of the current divisor while paused, a beat while playing, chained across quick presses (D-92), and the view follows when Follow is on. They work in the piano roll too, where Up and Down still transpose. Shift+arrows are left unbound (D-191 binds them to four snaps). |

## Channel rows (2026-12-12)

Spec: [design/channel-rows.md](../design/channel-rows.md) (§19).

| ID | Decision |
|---|---|
| D-175 | **Each channel's whole row is tinted in its colour** (user, 2026-12-12, from tester feedback; refines D-60). The lane, its unlit pads and the rack row move 7 % toward the channel's colour (12 % when selected, half as much when muted). *Claude's call:* the amounts, and tinting the pads too, so the quiet palette holds and text keeps AA contrast (tested). A drop target keeps the accent surface. |
| D-176 | **Channel rows are resizable** (user, 2026-12-12, from tester feedback; extends D-61). Drag the bottom edge of a channel's rack row; double-click resets it. *Claude's call:* the height is **per channel, saved in the project** (`Channel::row_height`, 30–120 pt, `None` = the default 30 pt), and like monitoring (D-14a) it is never undoable and never affects export. Only the rack row's edge resizes; the lanes keep their drag-to-select. |
| D-177 | **Channel groups: named, foldable folders over a run of neighbouring channels** (user, 2026-12-12, from tester feedback). *Claude's call:* groups **don't change priority** (D-09 stands): priority is the flat row order, a group's members are always contiguous in it, moving a group moves its run as a block, and a moved channel joins the group it lands inside or leaves one it is no longer next to. A spot inside another group moves to that group's end, so groups never split or nest. Folding hides rows only (still played and exported, a hit summary on the header lane), is not undoable, and a jump to a folded channel unfolds it. Export never sees groups. |

## When stacked (2026-12-12)

Spec: [design/stacked-rule.md](../design/stacked-rule.md) (§20).

| ID | Decision |
|---|---|
| D-178 | **Each channel has a *when stacked* rule** (user, 2026-12-12, from tester feedback; refines D-09). Where it shares a moment with a higher channel that sounds, it **keeps** (the hierarchy merge, the default), is **dropped**, or is **mixed into the highest channel's sample**, in that channel's slot, setting no hitsound of its own. Alone it always plays its own slot. *Claude's calls:* Keep is the default, so existing projects export as before; *Mix in* goes into the moment's highest sounding channel (not the nearest higher one), so the mix is heard by every player and rules never chain; a channel with no sound at the moment doesn't count; a mixed sample keeps its share of the moment's loudest level; the rule applies wherever hits are packed (preview, Base, export, merge warnings); dropped and mixed hits are marked in the lanes. |

## A channel's volume over time (2026-12-12)

Spec: [design/channel-level.md](../design/channel-level.md) (§21).

| ID | Decision |
|---|---|
| D-179 | **A channel can have a level curve: a mix ratio over time** (user, 2026-12-12, from tester feedback; revises D-44's "per-channel automation rejected"). Hidden behind *Volume over time* in Channel settings. At a hit the channel's gain is `volume × level(hit + 5 ms)` (D-171), which changes its share inside mixes, so each new share under a louder channel can cost a custom index; the greenline volume still follows the D-44 envelope. *Claude's calls:* the curve is edited on the Hit volume lane, switched to the channel and drawn in its colour; one curve per channel for all difficulties; 5–100 %; a lone channel's level sets its greenline as its fader does; Channel settings shows the custom index count with and without the curve. |

## Trimmed samples (2026-12-12)

Spec: [design/sample-trim.md](../design/sample-trim.md) (§22).

| ID | Decision |
|---|---|
| D-180 | **A sample loses its leading and trailing silence when it is loaded into a channel** (user, 2026-12-12, from tester feedback): a sample file copied into `samples/`, and a kit key copied or cut for a note. Not at export. *Claude's calls:* silence is anything **-60 dB under the sample's own peak** (the share the export auto-fix uses, D-12); it is **not a setting**, since only inaudible audio goes and the library keeps the original; a 16-bit WAV is written as 16-bit PCM (OQ-12) and a float or 24/32-bit WAV as float WAV, OGG as OGG, an MP3 or FLAC sample as 16-bit WAV, and an MP3 or FLAC kit key is copied unchanged because its copy keeps its name (D-106); stems, slider body samples (they loop, D-145), SoundFont renders and copies already in a project are untouched. |

## Linked pattern clips (2026-12-12)

Spec: [design/pattern-clips.md](../design/pattern-clips.md) (§23).

| ID | Decision |
|---|---|
| D-181 | **Linked pattern clips, and project format 4** (user, 2026-12-12, from tester feedback: linked clips over a one-time stamp, with a format bump). A pattern is a named step rhythm across sample channels in 1/48-beat steps, whole beats long; a clip lays it over `start..end`, repeating it; editing the pattern lays every clip of it again. *Claude's calls:* a clip's hits are **ordinary base events** and the clip lists the ones it laid, so projection, overrides and export are unchanged and an edit takes exactly those back out; steps are timed on the layer's beat grid and truncated to whole ms (D-171), worked out by the editor and sent in `Edit::PutPattern` so `hs-core` needs no grid; Base and sample channels only; a hit edited in a lane leaves its clip until the pattern lays it again (*Make unique* and *Unlink* keep exceptions); clips move and stretch by the current snap. Format 4 adds `patterns` and `clips`, left out while empty; format-3 files load and upgrade, and an older app refuses format 4, which also guards the fields of D-176 to D-179. |
