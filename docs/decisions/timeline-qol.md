# Decisions: Timeline QoL — edge auto-scroll & precise volume (D-204, D-205, D-207)

Index: [decisions.md](../decisions.md) · Spec: [design/timeline-qol.md](../design/timeline-qol.md) · Checklist: [roadmap/v1-5-0.md](../roadmap/v1-5-0.md)

## Edge auto-scrolling & exact 1 % volume entry (2026-12-21)

Mappers dragging marquee selections or hits past the left/right edge of the timeline
expected the view to auto-scroll (as it already did while scrubbing the playhead), and
wanted a quick way to enter exact 1 % volumes such as `42`, `52`, and `62`.

| ID | Decision |
|---|---|
| D-204 | **Edge auto-scrolling across all timeline, clip, and piano-roll drags** (user, 2026-12-21; extends D-47, D-97, D-181). (1) **Song-time & content-Y anchors:** `Gesture::Box`, `Gesture::ObjectBox`, `Gesture::Move`, `Gesture::Erase` (`last`), `clips::Drag`, and `piano_roll::Gesture` (marquee, move, resize) store origins in song time (`f64` ms) and lane content-Y rather than screen pixels, so scrolling mid-drag keeps the anchor locked to its beat and channel. (2) **Horizontal & vertical scrolling:** reuse `EDGE_ZONE` (`32.0 pt`) for horizontal auto-scroll across every drag gesture (`Box`, `ObjectBox`, `Move`, `Paint`, `Erase`, `Volume`, `Seek { overview: false }`, Clips drag/stretch, Piano Roll drags), plus vertical auto-scroll on `Box` and `Move` when the channel rack scrolls. (3) **Arming & Follow:** arm edge scroll only after `DRAG_THRESHOLD` while moving toward the edge, pause *Follow* during active edit drags, request continuous repaints while scrolling, and re-run `drag()` on the same frame so selection and hits never lag. |
| D-205 | **Precise 1 % volume entry everywhere** (user, 2026-12-21; extends D-87, D-89, D-93, D-200). (1) **Mixer channel strips:** replace the static `{:.0}%` readout under every channel fader with clickable `widgets::percent_entry` (identical to Listening levels, D-87; one `Edit::SetChannel` undo step). (2) **Hit volume & Channel volume curve lane:** keep right-click = delete (D-89); add `Shift+drag` (`0.25×` vertical sensitivity) for 1 % precision on the ~50 pt lane, and add `"Double-click: type"` to the hover bubble (D-93) and hint bar. (3) **Channel rack knob:** show a live `%` bubble while hovering or dragging, and add right-click → *Set volume…* (opening an inline `percent_entry`; double-click still resets to 100 %). (4) **Help sheet:** list both Shift meanings clearly (`Shift+drag: fine · Shift+wheel: bigger steps`). |

## After the v1.5.0 blind test (2026-12-22)

A tester who saw only the app set channels to 43, 47 and 73 % and found 45, 45 and 75 %
in the exported samples.

| ID | Decision |
|---|---|
| D-207 | **A mixed sample keeps its exact volume** (user, 2026-12-22; revises the 5 % steps of D-98 and D-179). A quieter sample's share of the loudest one in its moment is baked in to a whole percent, not the nearest 5 % (`GAIN_STEP_PCT` is gone), so an export plays the volume the channel shows. The cost: close but different shares no longer fall together, so volume curves under a louder channel and chords with many velocities can need more custom indices. A project's saved indices take the exact mixes in place of the rounded ones, so its next export keeps its numbers. Hitsound import still rounds a part's most common gain to 5 % (D-138), because it is measured from audio. *Claude's calls, from the same test:* Shift+drag is fine on mixer faders too, and stays relative if Shift is let go first (D-205); *Go to the start* scrolls to 0 even when the playhead is there already or Follow is off; Escape closes the wider waveform window first (D-203); a drag over pattern cells skips none and is one undo step (D-183); a new pattern made before the first beat starts on that beat (D-183). |
