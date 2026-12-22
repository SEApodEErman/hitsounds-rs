# Design: Timeline QoL — edge auto-scroll & precise volume (§27)

Index: [design.md](../design.md) · Decisions: [decisions/timeline-qol.md](../decisions/timeline-qol.md) · Checklist: [roadmap/v1-5-0.md](../roadmap/v1-5-0.md)

Status: built (v1.5.0).

## 27.1 Edge auto-scrolling (D-204)

Previously `Timeline::edge_scroll` ran only during `Gesture::Seek`, and marquee/move/
erase/clip drags stored anchors in screen pixels (`Pos2`), which would drift if the
viewport scrolled mid-drag.

- **Song-time & content-Y anchors:**
  - `Gesture::Box`: stores `start_time: f64`, `start_content_y: f32`, and initial
    `start_screen: Pos2` (for `DRAG_THRESHOLD`). Recomputes the screen rectangle every
    frame from the live viewport and scroll offset.
  - `Gesture::ObjectBox`: stores `start_time: f64` + `start_y: f32`.
  - `Gesture::Move`: stores `grab_offset_ms: f64` so dragged hits glide with the
    scrolling viewport.
  - `Gesture::Erase`: stores `last_time: f64` instead of screen `last: Pos2`.
  - `clips::Drag` and `piano_roll::Gesture` (marquee, note move, note resize): store
    song-time anchors on the shared `Timeline::viewport`.
- **Scrolling rules:**
  - Reuse `EDGE_ZONE` (`32.0 pt`) for horizontal auto-scroll across `Box`, `ObjectBox`,
    `Move`, `Paint`, `Erase`, `Volume`, `Seek { overview: false }`, Clips drag/stretch,
    and Piano Roll drags.
  - Vertical edge auto-scroll on `Box` and `Move` when dragging near or past
    `g.lanes.top()` / `g.lanes.bottom()` while the channel rack is scrollable.
  - **Arming:** edge scroll arms only after `DRAG_THRESHOLD` while the pointer moves
    toward an edge (so starting a box inside the edge zone doesn't immediately jump).
  - **Follow pause:** *Follow* pauses while an edit drag is held during playback so
    playback doesn't fight the drag.
  - Requests continuous repaints while scrolling and re-runs `drag()` on the same frame
    so the marquee/hits never lag behind the cursor.

## 27.2 Precise 1 % volume entry (D-205)

osu! greenlines preserve exact 1 % values such as `42`, `52`, and `62`. Making them
easy to hit everywhere:

- **Mixer channel strips (`mixer.rs`):** replace static `{:.0}%` painted text under
  each channel fader with clickable `widgets::percent_entry` (identical to Listening
  levels, D-87). Commits one `Edit::SetChannel` undo step; updates the hint bar to
  mention clicking `%` to type.
- **Hit volume & Channel volume curve lane (`timeline.rs`):**
  - Keep **right-click = delete** (D-89).
  - Add **`Shift+drag`** (`0.25×` vertical sensitivity relative to the point's starting
    volume) for 1 % accuracy on the ~50 pt lane.
  - Show `"Double-click: type"` in the hover bubble (D-93) and hint bar.
- **Channel rack knob (`channel_rack.rs`):**
  - Show a compact live `%` readout bubble beside the knob while hovering or dragging.
  - Add **Right-click → Set volume…** opening an inline `percent_entry` (double-click
    keeps resetting to 100 %).
- **Mixer faders:** `Shift+drag` moves a fader finely (`0.25×`) from where it stands.
- **Export (D-207):** a sample mixed under a louder one is baked in at its exact share, to
  a whole percent.
- **`?` gesture sheet:** clearly distinguishes `Shift+drag: fine` from
  `Shift+wheel: bigger steps` (D-200).

## 27.3 Settled in planning

| Question | Answer |
|---|---|
| Keep right-click = delete on Volume lane? | **Yes** (D-89); surface double-click typing in the bubble and hint bar, plus `Shift+drag` fine-tune. |
| Click-to-type on Mixer channel strips? | **Yes**, reusing `widgets::percent_entry` (D-87). |
