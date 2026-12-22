# Design: A channel's volume over time (§21)

Status: built. Decisions: [D-179](../decisions/tester-feedback-1-2.md).
Checklist: [roadmap/tester-feedback-1-2.md](../roadmap/tester-feedback-1-2.md).

## 21.1 What it is

A tester wanted a channel's volume to change over the song: hats that fade in under a
build, a snare that drops back in the verse. D-44 rejected per-channel automation for
v1 because it bakes gain into the mixes and multiplies sample files. The user chose to
offer it anyway, as a **mix-ratio curve hidden behind a button in Channel settings**,
with its cost in custom indices in plain view (2026-12-12).

- **The curve** (`Channel::level`) is a `VolumeEnvelope` like Hit volume's: points of
  time, 5–100 % and a ramp or step to the next point. Empty means 100 % throughout. At
  a hit the channel's gain is `volume × level(t)`, with the curve read at `hit + 5 ms`
  as a hit's greenline is (D-171).
- **What it changes**: the channel's share inside a mix. The loudest sample of a
  moment still sets the greenline volume and the rest bake in at their share (D-14,
  findings §5 *BalanceVolumes*), so:
  - where the channel plays **alone**, or is the loudest, its level sets the greenline
    volume (as its fader does) and costs no file;
  - where it is **mixed under a louder channel**, each new share is a new mix, so it
    can cost a custom index. Shares are kept to a whole percent (D-207), so a
    ramp costs at most one index per 1 % it passes through.
- **The greenline volume stays Hit volume (D-44)**: the master curve still scales the
  greenline of every hit on top. The channel curve is shared by every difficulty: it is
  part of the channel, as its fader is.
- Everything that packs hits reads it (`packing::package`), so preview, Base, export
  and the index count agree. Instrument notes take it too: `volume × level × velocity`.

## 21.2 In the editor

- **Channel settings → Level**: under the Volume fader, a **Volume curve** button (D-186)
  (a chart icon). It puts this channel's curve on the Hit volume lane in place of the
  Hit volume; pressed again (*Done*) it puts Hit volume back. Once the channel has a
  curve the button reads *Edit volume curve*, a trash button removes the curve,
  and a line shows the cost as a change: *+3 custom indices (4 → 7)* (D-188). The
  two counts pack every enabled difficulty as a first export would
  (`hs_export::custom_index_count`), with and without this channel's curve
  (`Session::level_costs`), worked out only for channels that have a curve.
- **The lane** keeps every Hit volume gesture (Ctrl+click adds, drag moves, double-click
  types a value, right-click deletes or switches ramp and step, D-89, D-93, D-123),
  drawn in the **channel's colour**. The rack's lane label reads *Kick level* with a
  note (*Its share inside mixes. New levels can cost custom indices*) and a **Done**
  button. Mixer and status bar keep showing Hit volume.
- A curve edit is one undo step (`Edit::SetLevel`). Deleting the channel closes it.

## 21.3 Settled in planning

| Question | Answer |
|---|---|
| Per-channel volume over time? | **Yes, as a mix-ratio curve** (user, 2026-12-12): it changes the channel's level inside mixes, and every new level may need another custom index. |
| Where? | **Hidden behind a button in Channel settings** (user). |
| Must the cost show? | **Yes** (user): the custom index count shows it. *Claude's call:* with and without the curve, next to the button. |
| Does the greenline volume change? | It stays the D-44 envelope (user). *Claude's call:* a lone channel's level still sets its hit's greenline, as its fader already does; no file is added for that. |
| Where is the curve edited? | *Claude's call:* on the Hit volume lane, switched to the channel, so every curve gesture works the same; drawn in the channel's colour. |
| One curve per difficulty? | *Claude's call:* **no**, one per channel for all difficulties, like its fader. |
| Range | *Claude's call:* 5–100 % of the channel's volume, as any envelope point. |
