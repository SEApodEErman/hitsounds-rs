# Code tour

Start here if you want to read or change the code by hand. It shows how the pieces fit
and which file to open. For what the app does, read [methodology.md](methodology.md)
first; for the crates and their rules, [architecture.md](architecture.md).

## The idea in four sentences

The open project is plain data: [`Project`](../crates/hs-core/src/project.rs). The
interface never changes it. It sends a request to a worker thread, which changes the
project and sends back a read-only picture of it. The interface draws that picture
every frame.

## What happens when you turn a volume knob

| Step | Where | What it does |
|---|---|---|
| 1 | [`editor/channel_rack/row.rs`](../crates/hitsounds-rs/src/editor/channel_rack/row.rs) `ChannelRack::row` | Draws the knob, sees the drag, and calls `edit(emit, Edit::SetChannel { .. })` |
| 2 | [`editor/timeline.rs`](../crates/hitsounds-rs/src/editor/timeline.rs) `edit` | Wraps it as `Intent::Job(Job::Edit(..))` |
| 3 | [`app/dispatch.rs`](../crates/hitsounds-rs/src/app/dispatch.rs) `Studio::dispatch` | Runs every `Intent` at the end of the frame. A `Job` goes to the worker thread through `Studio::start` |
| 4 | [`worker/run.rs`](../crates/hitsounds-rs/src/worker/run.rs) `State::run` | One `match` arm for each `Job`. This one calls `Session::edit` |
| 5 | [`session.rs`](../crates/hs-session/src/session.rs) `Session::edit` | Applies the edit, records an undo step, and rebuilds what the preview plays |
| 6 | [`edit/apply_edit.rs`](../crates/hs-core/src/edit/apply_edit.rs) `Project::apply_in_place` | Changes the data. If the edit is refused, nothing changes |
| 7 | [`worker/state.rs`](../crates/hitsounds-rs/src/worker/state.rs) `State::reply` | Builds a new `ProjectView` and sends it back in a `Snapshot` |
| 8 | [`app/replies.rs`](../crates/hitsounds-rs/src/app/replies.rs) `Studio::poll` | Picks up the reply. The next frame draws it |

Almost every change to a project takes this path. Play, pause, seek and a fader being
dragged don't: they go straight to the audio engine (`Studio::transport`,
`Worker::preview_levels`), because a job could be in the way.

## Names that look alike

| Name | In one line | Defined in |
|---|---|---|
| `Edit` | A change to the project. Almost all can be undone | [`hs-core/src/edit.rs`](../crates/hs-core/src/edit.rs) |
| `Job` | Work for the worker thread. `Job::Edit` carries an `Edit`; the others open, import, export and so on | [`worker/job.rs`](../crates/hitsounds-rs/src/worker/job.rs) |
| `Intent` | Anything the interface can ask for. `Intent::Job` carries a `Job`; the others open dialogs, show toasts and so on | [`app.rs`](../crates/hitsounds-rs/src/app.rs) |
| `EditorAction` | A command that changes only the editor's view or selection, such as zoom, or that builds an edit from the selection | [`editor/mod.rs`](../crates/hitsounds-rs/src/editor/mod.rs) |
| `Shortcut` | The name of a keyboard shortcut, so its key can be changed | [`shortcuts.rs`](../crates/hitsounds-rs/src/shortcuts.rs) |
| `MixerCommand` | A message to the audio thread | [`hs-audio/src/realtime_mixer.rs`](../crates/hs-audio/src/realtime_mixer.rs) |
| `Outcome` | What a finished `Job` tells the interface, such as a toast to show | [`worker.rs`](../crates/hitsounds-rs/src/worker.rs) |

`emit` is the function views use to send an `Intent`.

## To change this, open that

Paths in the first table are inside `crates/hitsounds-rs/src/`.

| On screen | Open |
|---|---|
| Menus, home page, status bar, dialogs, toasts | `views/`, one file each |
| App settings, Project settings, Help | `views/app_settings.rs`, `views/project_settings.rs`, `views/help.rs` |
| Toolbar | `editor/toolbar.rs` |
| Base and difficulty tabs | `editor/difficulty_tabs.rs` |
| Timeline: what a click or drag does | `editor/timeline/timeline_input.rs`, then `editor/timeline/timeline_gestures.rs` |
| Timeline: zoom, scroll, jumps | `editor/timeline/navigate.rs` |
| Timeline: what the View menu shows, hides and follows | `editor/timeline/view_options.rs` |
| Timeline: how it looks | `editor/timeline/paint_timeline.rs` |
| Volume lane | `editor/timeline/volume_lane.rs` |
| Channel rack (the rows on the left) | `editor/channel_rack/` |
| Browser | `editor/browser/`: `dock.rs` for its heading and tabs, then a file for each list |
| The *From template* menus | `editor/template_menu.rs` |
| Channel settings, Difficulty review | `editor/inspector/` |
| Mixer | `editor/mixer.rs` |
| Piano roll | `editor/piano_roll/` |
| Pattern clips and the pattern editor | `editor/clips/` |
| MIDI import tab, hitsound import tab | `editor/midi_import_tab.rs`, `editor/hitsound_import_tab.rs` |
| Export page | `export_view.rs` |
| Shortcuts and their default keys | `shortcuts.rs` |
| What an app-wide shortcut does | `app/pressed_shortcut.rs` |
| Closing the app, and asking about unsaved changes | `app/quit.rs` |
| Command palette (Ctrl+K) | `palette.rs` |
| Colours, sizes and fonts; shared controls | `theme.rs`, `widgets.rs` and `widgets/` |
| Any text | `../locales/en.ftl` and the five other languages beside it |
| Anything that differs between Windows, macOS and Linux | `platform/` |

| Behaviour | Open |
|---|---|
| What an edit does to the project | [`hs-core/src/edit/apply_edit.rs`](../crates/hs-core/src/edit/apply_edit.rs) |
| What a job does (open, import, export …) | [`worker/run.rs`](../crates/hitsounds-rs/src/worker/run.rs), and `worker/run/` for the long ones |
| Which hits land on which objects | [`hs-core/src/projection.rs`](../crates/hs-core/src/projection.rs) |
| How channels merge into sample files and custom indices | [`hs-core/src/packing.rs`](../crates/hs-core/src/packing.rs) |
| What osu! would play | [`hs-core/src/resolve.rs`](../crates/hs-core/src/resolve.rs) |
| What the preview plays | [`hs-session/src/session/preview.rs`](../crates/hs-session/src/session/preview.rs) |
| Reading an already hitsounded map | [`hs-core/src/import/`](../crates/hs-core/src/import), [`hs-session/src/hitsound_import.rs`](../crates/hs-session/src/hitsound_import.rs) |
| What a hitsound template holds and adds | [`hs-core/src/template.rs`](../crates/hs-core/src/template.rs), [`hs-session/src/session/apply_template.rs`](../crates/hs-session/src/session/apply_template.rs) |
| Where templates are kept | [`hs-session/src/template_folder.rs`](../crates/hs-session/src/template_folder.rs) |
| Reading a MIDI file | [`hs-core/src/midi/`](../crates/hs-core/src/midi), [`hs-session/src/midi_import.rs`](../crates/hs-session/src/midi_import.rs) |
| Writing files into the mapset | [`hs-export/src/export/`](../crates/hs-export/src/export) |
| Reading and writing `.osu` text | [`osu-format/src/`](../crates/osu-format/src) |
| Sound output, decoding, effects | [`hs-audio/src/`](../crates/hs-audio/src) |

To add a new project change from scratch: add an `Edit` variant in `edit.rs` and handle
it in `edit/apply_edit.rs`, then send it from the view with `edit(emit, ..)`. Undo, saving
and the preview need nothing more.

## From a hit to a sound file

This is the hardest part of the code, and the reason the app exists. Preview and export
both go through it, so what you hear is what gets written.

1. **Project**: [`projection::project`](../crates/hs-core/src/projection.rs) puts the
   channels' hits on one difficulty's objects.
2. **Pack**: [`packing::packages_for`](../crates/hs-core/src/packing.rs) groups
   everything that sounds at one moment into a *package*.
3. **Resolve**: `packing::resolve` turns a package into what osu! can store there: a
   sample set, additions, a volume, and which sounds each sample file has to contain.
4. **Number**: `packing::build_schema` and `packing::assign` share custom indices across
   the whole mapset.
5. **Write**: [`write_hits::apply_hits`](../crates/hs-export/src/write_hits.rs) puts the result in
   the `.osu` text, and [`export/samples.rs`](../crates/hs-export/src/export/samples.rs)
   makes the files.

Export plans and checks all of it in memory
([`export/planning.rs`](../crates/hs-export/src/export/planning.rs), and
[`export/difficulty.rs`](../crates/hs-export/src/export/difficulty.rs) for each difficulty)
before it writes anything ([`export/write.rs`](../crates/hs-export/src/export/write.rs)).

## Words in the code

The mapping words (channel, base layer, projection, package, custom index) are in the
[methodology glossary](methodology.md#glossary). The code adds these:

- **Rack**: the channel rack, the rows on the left of the timeline.
- **Canvas**: what one frame of the timeline is drawn from.
- **Lane**: one channel's row across the timeline.
- **Layer**: what is being edited: *Base*, or one difficulty.
- **Guide**: the difficulty whose objects are shown while editing *Base*.
- **Stem**: a drums-only copy of the song.
- **Snapshot**, **ProjectView**: the read-only picture the interface draws.
- **Shown**: the project as it would be after a pending import (`Session::shown`).
- **Schema**: which sounds each custom index holds, for the whole mapset.
- **Slot**: one of the 12 sounds in a custom index, such as `soft-hitclap`.

## Following `D-206` and `keysounds.md §12.9` in comments

- **`D-206`** is a decision: why something works the way it does.
  [one-line.md](decisions/one-line.md) has each in one line, with a link to the whole.
- **`keysounds.md §12.9`** is a section of a design spec, in [`design/`](design).
- **`findings §5`** is about osu! itself, in [findings.md](findings.md).

The comment should make sense without looking it up. If it doesn't, fix the comment.

## Working on it

- Run it with sample data, away from your own settings: see *A demo mapset* in
  [Development](../wiki/Development.md).
- Run one test: `cargo test -p hs-core packing`. The editor's tests are in
  `editor/tests/`, named like the files they test, and need no window.
- The big files were split on 2026-12-22. To see who wrote a line before that, use
  `git blame -C <file>`, which follows moved code.
