# Design: Song overview seek bar (§18)

Index: [design.md](../design.md) · Decisions: [decisions/song-overview.md](../decisions/song-overview.md) · Checklist: [roadmap/song-overview.md](../roadmap/song-overview.md)

Status: **built** (D-172, D-194). Fixes issues #3 and #4.

## 18.1 What it replaces

The strip under the lanes used to be a horizontal scrollbar: a handle sized to the view,
dragged to move the view without touching the playhead. Pressing play then followed the
playhead back to where it had been, so the bar felt like decoration. It was 10 pt tall,
too small to aim at with a fast mouse, and showed nothing about the song.

## 18.2 Behaviour (D-172)

It now works like the progress bar at the bottom of the osu!stable editor.

- **The bar is the whole song**, left edge 0 ms, right edge the song's length.
- **Click or drag seeks.** Pressing on the bar seeks to that point. Dragging keeps
  seeking as the pointer moves, at least 1 ms apart. While playing, the press pauses
  playback and the release resumes it, like scrubbing the ruler. Past either end the
  playhead stays at 0 or at the song's end.
- **A bookmark tick is a target.** A press within 4 pt of one seeks to its exact time,
  and keeps it while the pointer stays within the drag threshold (4 pt), so a click
  that jitters still lands on the bookmark.
- **The bar's top edge is the bar's.** It is also the lanes' foot; a click, right-click
  or double-click there never reaches the lane behind it.
- **The lanes follow.** Every seek puts the playhead at the follow anchor (35 % across
  the plot, `PLAYHEAD_ANCHOR`), whether Follow is on or off. Nothing jumps back on play.
- The wheel over the bar does what it does over the rest of the timeline (D-42).
- **Locking the playhead (D-194, issue #4).** With *Lock the playhead on the song
  overview* on (App settings, *Editor & Audio*, off by default), a press or drag moves
  only the view: it centres on the time under the pointer, or on a bookmark whose tick
  was pressed, and the playhead, playback and selection stay as they were. Nothing is
  paused or seeked. Follow still applies, so while the song plays with Follow on, the
  view returns to the playhead after the release. The hint bar reads *Click or drag:
  Move the view*.
- The pointer is the horizontal-resize arrow, and the hover readout shows the time a
  click would seek to. The hint bar reads *Song overview · Click or drag: Seek ·
  Alt+Wheel: Zoom*.

## 18.3 Look

The song runs along a track inset 3 pt from each end of the bar
(`Geometry::overview_track`), so the playhead and a bookmark at 0 ms or at the song's
end draw whole; a press in the inset seeks to that end. From back to front, in a 20 pt
strip (`OVERVIEW_HEIGHT`):

1. The chrome background with the edge line along its top, as before.
2. **Kiai** (D-159 cues): a warm `WARNING` tint over the bar's height with a firmer
   strip along its foot, the same treatment as the ruler. An open Kiai runs to the end.
3. **The view outline**: a faint fill and a 1 pt outline over the part of the song on
   screen, at least 3 pt wide and kept inside the track. Orientation only; it can't be
   grabbed.
4. **Bookmarks**: blue (`BOOKMARK`) ticks over the bar's full height.
5. **The playhead**: a 2 pt accent line.
6. On hover, a dim line under the pointer, only when a click would seek (the timeline
   is ready and no other gesture is under way).

The cues come from `Timeline::cues`, so the bar shows exactly what the ruler shows: the
shown difficulty's, or on Base the Guide difficulty's (D-154).

The height is in points, so the UI scale setting (D-68, egui's zoom factor) scales it
with the rest of the workspace. The vertical channel scrollbar keeps its 10 pt width
(`TIMELINE_SCROLLBAR`).

## 18.4 Settled in planning

| Question | Answer |
|---|---|
| With Follow off, should a seek from the bar move the view? | **Yes** (user): getting somewhere is the bar's purpose. |
| Show red and green lines, as osu! does? | **No** (user): the ruler already shows BPMs, and green lines are the map's and the Volume lane's business. Breaks and the preview point are left out too. |
| Keep an outline of the visible part of the song? | **Yes** (user), for orientation only. |
| Height | **20 pt** (user), scaling with the UI scale setting. |
| Issue #4: look around the song on the bar without moving the playhead? | **Yes, as an App settings toggle** (user, 2026-12-14), off by default (D-194). |
