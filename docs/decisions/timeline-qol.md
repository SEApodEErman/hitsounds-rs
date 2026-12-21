# Decisions: Timeline QoL — edge auto-scroll & precise volume (D-204 to D-205)

Index: [decisions.md](../decisions.md) · Spec: [design/timeline-qol.md](../design/timeline-qol.md) · Checklist: [roadmap/v1-5-0.md](../roadmap/v1-5-0.md)

## Edge auto-scrolling & exact 1 % volume entry (2026-12-21)

Mappers dragging marquee selections or hits past the left/right edge of the timeline
expected the view to auto-scroll (as it already did while scrubbing the playhead), and
wanted a quick way to enter exact 1 % volumes such as `42`, `52`, and `62`.

| ID | Decision |
|---|---|
| D-204 | **Edge auto-scrolling across all timeline, clip, and piano-roll drags** (user, 2026-12-21; extends D-47, D-97, D-181). (1) **Song-time & content-Y anchors:** `Gesture::Box`, `Gesture::ObjectBox`, `Gesture::Move`, `Gesture::Erase` (`last`), `clips::Drag`, and `piano_roll::Gesture` (marquee, move, resize) store origins in song time (`f64` ms) and lane content-Y rather than screen pixels, so scrolling mid-drag keeps the anchor locked to its beat and channel. (2) **Horizontal & vertical scrolling:** reuse `EDGE_ZONE` (`32.0 pt`) for horizontal auto-scroll across every drag gesture (`Box`, `ObjectBox`, `Move`, `Paint`, `Erase`, `Volume`, `Seek { overview: false }`, Clips drag/stretch, Piano Roll drags), plus vertical auto-scroll on `Box` and `Move` when the channel rack scrolls. (3) **Arming & Follow:** arm edge scroll only after `DRAG_THRESHOLD` while moving toward the edge, pause *Follow* during active edit drags, request continuous repaints while scrolling, and re-run `drag()` on the same frame so selection and hits never lag. |
| D-205 | **Precise 1 % volume entry everywhere** (user, 2026-12-21; extends D-87, D-89, D-93, D-200). (1) **Mixer channel strips:** replace the static `{:.0}%` readout under every channel fader with clickable `widgets::percent_entry` (identical to Listening levels, D-87; one `Edit::SetChannel` undo step). (2) **Hit volume & Channel volume curve lane:** keep right-click = delete (D-89); add `Shift+drag` (`0.25×` vertical sensitivity) for 1 % precision on the ~50 pt lane, and add `"Double-click: type"` to the hover bubble (D-93) and hint bar. (3) **Channel rack knob:** show a live `%` bubble while hovering or dragging, and add right-click → *Set volume…* (opening an inline `percent_entry`; double-click still resets to 100 %). (4) **Help sheet:** list both Shift meanings clearly (`Shift+drag: fine · Shift+wheel: bigger steps`). |
