# Roadmap: Song overview seek bar

Index: [roadmap.md](../roadmap.md) · Decisions: [decisions/song-overview.md](../decisions/song-overview.md) · Spec: [design/song-overview.md](../design/song-overview.md)

Fixes issue #3 (D-172) and issue #4 (D-194).

- [x] `theme::OVERVIEW_HEIGHT` (20 pt) gives the bar its own height; the vertical
  channel scrollbar keeps `TIMELINE_SCROLLBAR`.
- [x] Click or drag on the bar seeks through `Gesture::Seek { overview: true }`, with
  the ruler scrub's pause and resume, and centres the view on each seek. The view-only
  `Gesture::Scroll` is gone.
- [x] Kiai band, bookmark ticks, view outline, playhead and hover line; bookmark ticks
  are seek targets.
- [x] Hint bar text and hover readout; the unused `canvas-do-scroll` string is removed
  from every locale.
- [x] Tests in `editor/tests.rs`: seek and view follow, pause and resume while playing,
  the ends of the song, bookmark targets, Follow off, and the bar's height.
- [x] Close issue #3 once v1.2.0 is published (closed 2026-12-12).

## Playhead lock (D-194, issue #4)

- [x] `AppSettings::overview_lock_playhead` (None = off) with `locks_overview_playhead`
  and `set_overview_lock_playhead`, saved by `Job::OverviewLockPlayhead`.
- [x] *Song overview* section on the *Editor & Audio* tab with the checkbox; the app
  copies it into `Timeline::lock_playhead` every frame.
- [x] `Gesture::Browse`: a press or drag centres the view on the pointer's time (or the
  pressed bookmark) without touching the transport.
- [x] Hint bar reads *Move the view* while locked; strings in all six locales.
- [x] Tests in `editor/tests.rs`: view only, playback left running, bookmark centred.
- [ ] Check by hand in the app, then close issue #4 once a release has it.
