# Decisions: Core model & MVP (D-01 to D-47)

Index: [decisions.md](../decisions.md)

## Platform & ecosystem

| ID | Decision |
|---|---|
| D-01 | **osu!stable only** for now. Lazer is out of scope. |
| D-02 | **Rust throughout**, with a native **egui/eframe** UI. |
| D-03 | **Standalone replacement** for the Mapping Tools hitsound workflow, with a **one-way importer** from Hitsound Preview Helper mania layer diffs (post-MVP). |

## osu! semantics

| ID | Decision |
|---|---|
| D-04 | Target **osu!standard + catch**. Catch uses standard hitsounding. |
| D-05 | Slider heads/repeats/tails are treated like circles. A diff's hit objects are shown on the timeline and can be selected and given hitsounds (an `AddEvent` override). Events on a slider tick can be rendered as custom `slidertick` samples (`TickPolicy::Render`). `sliderslide` is supported as a per-slider override (`SliderBody`), usually constant or unused. |
| D-06 | Storyboarded-sample fallback is **ignored at first** and comes later as opt-in. RC forbids it as a replacement for active hitsounds. |
| D-07 | Follow **Mapping Tools conventions**, verified against the source in findings §4–6: one greenline per hit, merged with `TimingPointChange` so SV, kiai and existing greenlines are preserved. Greenlines keep the difficulty's own sample set (D-79). |
| D-08 | **Never write the `hitSample` filename field.** |

## Merging & indices

| ID | Decision |
|---|---|
| D-09 | **Hierarchy merge, as in Mapping Tools.** Channel order is priority. A lower channel's sound is mixed into the sample set of the higher one for the same sound type (normal, or additions). *Refined by D-178:* a channel can instead be dropped, or mixed into the highest channel's sample, where a higher channel plays. |
| D-10 | A reverse index lookup ("which file plays here") is **not a core feature**. Missing or wrong hitsounds are fixed in the editor view. |
| D-11 | No index budget. Indices may be overridden, set back to default (skin) on lines, or a new index may hold only a custom sample with the other slots left to the skin. |
| D-12 | Ranking checks run as **warnings with auto-fix**: WAV/OGG only, ≥ 25 ms, peak ≤ 5 ms, 44-byte blank for silence, no unused files. |

## Channels

| ID | Decision |
|---|---|
| D-13 | **Each channel has exactly one sample assignment**, DAW-style. No time regions. Two kicks for two song sections are two channels. *Planned narrowing (D-96):* an instrument channel has one source that yields one sample per key. |
| D-14 | Channel controls: **volume, mute/solo, colour**. |
| D-14a | *(Not discussed; Claude's call, open to change.)* Mute/solo are **monitoring only** and never change export. Exporting with a channel accidentally muted would silently drop hitsounds. |
| D-15 | Sample browser + import is enough. SoundFonts and VSTs are out of scope. |

## Multi-difficulty

| ID | Decision |
|---|---|
| D-16 | **Projection model**: base events ∩ diff edges (± leniency, default 5 ms as in Hitsound Copier), plus per-diff overrides. |
| D-17 | **Each diff overrides only the base.** No diff-to-diff inheritance. |
| D-18 | Edges with no event use a **configurable fallback** channel. It's set per project and can be overridden per diff. |
| D-19 | **Write directly into the diffs with automatic backups.** Hitsound-only `.osu` export is an option. |
| D-20 | **Live sync**: watch the diffs and re-project when they change. |

## Audio

| ID | Decision |
|---|---|
| D-21 | **Revised by D-70.** Stems come from an external website and already match the original's length and offset. No offset nudging needed. |
| D-22 | A simple **Original ↔ Stem toggle** (no mixer). The project holds **one stem file**, normally the drum stem (D-32). |
| D-23 | No onset or spectrogram assists. |
| D-24 | Stems are project assets. The mapset's `AudioFilename` is never touched. |

## Editing & storage

| ID | Decision |
|---|---|
| D-25 | **No piano roll**: osu!-editor-style placement on the beat-snap divisor. *Planned narrowing (D-97):* this stays true for sample channels; instrument channels get a piano roll. |
| D-26 | Preview **simulates osu! playback**. |
| D-27 | The project (JSON) lives **outside the mapset folder**, because unused files must be removed before ranking. |

## Scope & licence

| ID | Decision |
|---|---|
| D-28 | MVP = channels/timeline/preview, export with merging and indices, stem toggle, per-diff projection and overrides, direct write. **Not in MVP**: the mania importer and the onset/spectrogram assists. |
| D-29 | Name **hitsounds-rs**, open source. Mapping Tools turned out to be **MIT**, so hitsounds-rs is **MIT** as well. Ported code keeps the MIT notice and attribution (see `THIRD_PARTY_NOTICES.md`). |
| D-30 | **Default skin samples are provided by the user** (a skin folder). osu!'s default resources aren't freely distributable, and Mapping Tools doesn't bundle them either. |

## Follow-up decisions (2026-11-10, second round)

| ID | Decision |
|---|---|
| D-31 | At **addition-only moments** the always-playing hitnormal is the **skin hitnormal of the addition's set**, and it is added **once** however many additions coincide (test `addition_only_with_several_additions_adds_one_skin_hitnormal`). `export.addition_only_normal = "silent"` remains as an option. **Extended by D-78**: the project can fix the hitnormal's set instead. **Default revised by D-91**: the difficulty's greenline set. |
| D-32 | Events are stored as **integer ms**. Re-timing red lines doesn't move them, the same as osu! objects. *Refined by D-171:* a snapped time is truncated to whole ms, as stable stores an object. |
| D-33 | **Mute slider ends, like Hitsound Copier.** This is a per-diff `slider_end_mute` filter. The user picks which ends are muted: the divisors to consider (priority order), which divisors mute, minimum length in beats, whether spinner ends are included, and the muted sample set/index/volume. Only ends **without an event** qualify, so a deliberate hitsound always wins. Repeating sliders are never muted. A muted end is no longer a fallback candidate. Edges that are neither matched nor muted get the fallback. |
| D-34 | **One stem file** per project (`audio.stem`). The user only works with drum stems. |
| D-35 | *Retired.* |

## Follow-up decisions (2026-11-10, MVP feedback)

IDs D-36 to D-39 are cited in code but were never recorded here, so this round starts at D-40.

| ID | Decision |
|---|---|
| D-40 | **The skin sample folder is an app-wide setting**, not a project field (revises where D-30's folder is stored). It lives in the app's `settings.json` with the recent list. Format-1 projects that still carry `skin_dir` keep loading: when no app-wide folder is set yet, opening such a project adopts its folder. The field is never written back. Exports now depend on the machine's skin setting, which is the trade-off the user chose to remove per-project friction. |
| D-41 | **Recent projects** (up to 12, most recent first) are kept in app settings and shown on the home screen and in the app menu. Missing projects stay listed, marked as missing, until removed. |
| D-42 | **The timeline follows osu!stable editor conventions** (findings §9): the wheel seeks by the snap divisor (Shift = 4 ticks, one beat while playing), Alt+wheel zooms, and Ctrl+wheel halves or doubles the divisor. Over the channel rail the plain wheel scrolls channels. Grid and ruler ticks use stable's beat-snap colours. Wheel steps while playing chain from the last step (D-92). |
| D-43 | **Compact editor layout.** One top bar (app menu, difficulty picker, transport, snap, monitor, undo/redo, Export). The timeline is the main area; channels are added, muted and soloed from its rail. The right panel shows only the selection (channel, or difficulty in a difficulty view), and every field applies on change with no Apply buttons. Mapset, stem, default fallback and the skin folder live in Settings. Zoom, Follow, the legend and warnings sit in the status bar. |

## Follow-up decisions (2026-11-10, MVP feedback, second round)

| ID | Decision |
|---|---|
| D-44 | **Master volume envelope.** One curve of points (time, 5–100 %, and a segment that is a linear ramp or a step) scales the **greenline volume** of every hit: `round(loudest channel × envelope(t))`, clamped to 5–100. Mixes and custom indices are untouched, so volume automation never adds sample files. Rendered slider ticks follow it too. Mute-slider-end volumes (D-33) and reset edges don't. All difficulties share the base curve; editing the Volume lane in a difficulty view gives that difficulty its own curve, which replaces the base one (as with D-17). "Use shared" drops it. Per-channel and per-event volume automation were considered and rejected for now: both bake gain into the mixes and multiply indices. *Revised by D-179:* a per-channel mix-ratio curve exists, behind a button, with its index cost shown. *Refined by D-171:* a hit reads the envelope at `hit + 5 ms` (ticks at `+2 ms`), where stable reads its greenline. |
| D-45 | **Sample library browser.** Library folders are an app setting. The Samples tab lists their audio files (folder tree, or flat search results); clicking auditions, double-click/Use/drag loads a sample into a channel. Only a used sample is copied into the project's `samples/`; re-importing an identical file reuses the existing copy. *Extended by D-180:* the copy loses its leading and trailing silence. *Planned extension (D-99):* folders named by note show as keysound kits. |
| D-46 | **Alt+Space toggles playback** instead of opening the Windows window menu. The main window is subclassed to swallow that one `SC_KEYMENU` and forward it to the UI. Other system keys are untouched. |
| D-47 | **Timeline editing.** A drag on empty lane space draws a selection box (a click still places an event). Dragging events moves them in time and, vertically, to other channels (`MoveEvents.rows`); in a difficulty view the move becomes remove/add overrides. Double-clicking a channel name renames it. |
