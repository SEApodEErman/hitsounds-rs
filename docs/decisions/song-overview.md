# Decisions: Song overview seek bar (D-172)

Index: [decisions.md](../decisions.md) · Spec: [design/song-overview.md](../design/song-overview.md) · Checklist: [roadmap/song-overview.md](../roadmap/song-overview.md)

## Issue #3 and the user's own finding (2026-12-12)

The bar under the lanes was a view-only scrollbar: dragging it moved the view but not
the playhead, so pressing play jumped the view back to where the playhead had stayed.
It was also 10 pt tall and showed no cues. The full spec is design.md §18.

| ID | Decision |
|---|---|
| D-172 | **The bar under the lanes is an osu!-style song overview that seeks** (user, 2026-12-12; issue #3). (1) **Click or drag seeks**: the bar spans the whole song (0 to its length), and pressing or dragging on it moves the playhead there, with the ruler scrub's rules: playback pauses while the button is held and resumes on release, and a still pointer sends no seeks. A press within 4 pt of a bookmark tick seeks to the bookmark's exact time, as on the ruler (D-159). (2) **The view always follows the seek**: each seek centres the playhead at the follow anchor, **even with Follow off** (user), so the lanes show where you dropped it. The view-only drag is gone; the wheel and Follow still move the view. (3) **It shows the Kiai and bookmark cues** the ruler shows (D-159, from `Timeline::cues`, so the Guide difficulty's on Base): Kiai as a warm band, bookmarks as full-height blue ticks, the playhead over them. (4) **A faint outline marks the part of the song on screen** (user: keep it), for orientation only; it can't be grabbed. (5) **20 pt tall** (`theme::OVERVIEW_HEIGHT`, was 10 pt), in points, so it scales with the UI scale setting like the rest of the workspace (D-68). (6) **No red or green lines** (user): the ruler already shows each red line's BPM, and green lines belong to the map and the Volume lane. Breaks and the preview point are left out too. |
