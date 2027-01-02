# Decisions, one line each

Made by `python tools/decision-list.py` from the files beside it. Don't edit it by hand.
Each ID links to the file with the whole decision and its reasons.

| ID | Decision |
|---|---|
| [D-220](default-hitnormal.md) | Empty objects playing the default hitnormal at Match-hit volume keep the difficulty's greenline volume when no Hit Volume curve is drawn |
| [D-219](releases-and-feedback.md) | Mixed samples sum unnormalized in float and use Mapping Tools' `SoftLimiterEffect` before 16-bit WAV and Ogg Vorbis |
| [D-218](releases-and-feedback.md) | On Windows the reported output delay is checked before it places the playhead |
| [D-217](releases-and-feedback.md) | A hidden *brainrot* export option starts a new combo every 67 circles |
| [D-216](templates.md) | Hitsound templates in the Browser, unifying the starter drum kit |
| [D-215](drum-separation.md) | Only the drums are separated, not the song's other parts |
| [D-214](releases-and-feedback.md) | The base hitsound difficulty and hitsound-only copies have stack leniency 0 and a new combo on every hit |
| [D-213](security.md) | A failed portable update loses nothing and says what it couldn't undo |
| [D-212](security.md) | A hitsound import that can't copy a sample imports nothing, and tries again next time |
| [D-211](security.md) | A kit's names are made plain when it is scanned |
| [D-210](security.md) | A difficulty with absurdly many slider repeats or ticks is refused |
| [D-209](releases-and-feedback.md) | No audio device means a warning, not a broken app |
| [D-208](releases-and-feedback.md) | Every release carries the licences of everything compiled into it |
| [D-207](timeline-qol.md) | A mixed sample keeps its exact volume |
| [D-206](pattern-clips-fl.md) | FL-style pattern workflow on the unified Base timeline |
| [D-205](timeline-qol.md) | Precise 1 % volume entry everywhere |
| [D-204](timeline-qol.md) | Edge auto-scrolling across all timeline, clip, and piano-roll drags |
| [D-203](sample-shaping.md) | Non-destructive per-sample shaping (`SampleFx`), keeping channel volume strictly 0–100 % |
| [D-202](default-hitnormal.md) | Unified Default hitnormal with custom file, fallback integration, smart index filling, and opt-in layering |
| [D-201](branding.md) | The app icon is a mascot, not an abstract mark |
| [D-200](mixer-wheel.md) | The wheel turns a mixer fader |
| [D-199](large-libraries.md) | The app's manifest is long-path aware |
| [D-198](large-libraries.md) | Finding a sample in a big library |
| [D-197](large-libraries.md) | The listing is a folder table with packed names; Browser rows are indexes |
| [D-196](large-libraries.md) | One compact saved index for each library folder |
| [D-195](large-libraries.md) | Every file in the library is listed, and scanning never blocks the app |
| [D-194](song-overview.md) | A setting locks the playhead on the song overview |
| [D-193](hitsound-import.md) | Multi-audio mapset chooser and per-difficulty playback |
| [D-192](hitsound-import.md) | Fast keysound-scale unmixing and piano-roll folding |
| [D-191](tester-feedback-1-2-ux.md) | Smaller follow-ups (user, 2026-12-12) |
| [D-190](tester-feedback-1-2-ux.md) | A missing difficulty can be removed where it is seen |
| [D-189](tester-feedback-1-2-ux.md) | Silence trimming tells you what it did |
| [D-188](tester-feedback-1-2-ux.md) | Costs and dead ends show where the choice is made |
| [D-187](tester-feedback-1-2-ux.md) | A channel row shows its state |
| [D-186](tester-feedback-1-2-ux.md) | Mapper-facing names (user, 2026-12-12) |
| [D-185](tester-feedback-1-2-ux.md) | Every new action is in the menus, the palette and the `?` sheet |
| [D-184](tester-feedback-1-2-ux.md) | Tall rows keep normal-height controls |
| [D-183](tester-feedback-1-2-ux.md) | Patterns are easy to find and to edit |
| [D-182](tester-feedback-1-2-ux.md) | The implementer's open calls in D-178 and D-181 stand |
| [D-181](tester-feedback-1-2.md) | Linked pattern clips, and project format 4 |
| [D-180](tester-feedback-1-2.md) | A sample loses its leading and trailing silence when it is loaded into a channel |
| [D-179](tester-feedback-1-2.md) | A channel can have a level curve: a mix ratio over time |
| [D-178](tester-feedback-1-2.md) | Each channel has a *when stacked* rule |
| [D-177](tester-feedback-1-2.md) | Channel groups: named, foldable folders over a run of neighbouring channels |
| [D-176](tester-feedback-1-2.md) | Channel rows are resizable |
| [D-175](tester-feedback-1-2.md) | Each channel's whole row is tinted in its colour |
| [D-174](tester-feedback-1-2.md) | Left and Right step the playhead a snap, as in osu!'s editor |
| [D-173](tester-feedback-1-2.md) | A missing difficulty can be left out of the export and removed from the project |
| [D-172](song-overview.md) | The bar under the lanes is an osu!-style song overview that seeks |
| [D-171](stable-times.md) | Times are truncated to whole ms as stable truncates them, and a hit reads the volume envelope at `+5 ms` as stable reads its greenline |
| [D-170](cross-platform.md) | Off Windows, the updater only tells the user |
| [D-169](cross-platform.md) | No paid code signing; macOS as an ad-hoc-signed `.app`, Linux as an AppImage only |
| [D-168](cross-platform.md) | ONNX Runtime ships per OS and loads by full path |
| [D-167](cross-platform.md) | osu!stable under Wine is found like a Windows install |
| [D-166](cross-platform.md) | osu! file names resolve ignoring case |
| [D-165](cross-platform.md) | Paths in project files are Windows-style on every OS |
| [D-164](cross-platform.md) | One platform layer, and one shared top bar with no stock frame on any OS |
| [D-163](cross-platform.md) | The app runs on Windows, macOS and Linux |
| [D-162](ux-and-onboarding.md) | The Base Guide draws the reference difficulty's objects osu!-style |
| [D-161](ux-and-onboarding.md) | Tabbed App settings, Required vs. Optional Home setup, and `F1` How it works guide |
| [D-160](ux-and-onboarding.md) | Export view rewording (`Base hitsounds only`), collapsible Advanced options, and Open output folder |
| [D-159](ux-and-onboarding.md) | Timeline orientation: clickable timecode and ruler Kiai, Bookmarks and BPMs |
| [D-158](ux-and-onboarding.md) | Direct cross-links instead of dead-end hints |
| [D-157](ux-and-onboarding.md) | Occupied slots in the 3×4 osu! matrix and narrow-rail slot pill |
| [D-156](ux-and-onboarding.md) | Smart initial osu! slot inference on new sample channels |
| [D-155](ux-and-onboarding.md) | Starter drum kit and interactive empty-timeline actions |
| [D-154](ux-and-onboarding.md) | Read-only Reference Objects lane on Base |
| [D-153](localization.md) | Full UI scope, osu! terminology and dual-language command palette |
| [D-152](localization.md) | Bundled open-source CJK fallback font |
| [D-151](localization.md) | Embedded Fluent (`.ftl`) translation files |
| [D-150](localization.md) | Initial languages and locale selection |
| [D-149](custom-sliders.md) | In-app backup restore from the Export view |
| [D-148](custom-sliders.md) | Import custom slider body sounds and show active playback |
| [D-147](custom-sliders.md) | osu!-style Objects timeline with clickable slider bodies |
| [D-146](custom-sliders.md) | Project format 3 (built 2026-12-01; follows D-105) |
| [D-145](custom-sliders.md) | Sustained slider samples skip onset checks |
| [D-144](custom-sliders.md) | Per-slider custom slide and whistle overrides |
| [D-143](custom-sliders.md) | Default slider sounds apply at custom indices only |
| [D-142](custom-sliders.md) | Mapset and per-sample-set custom slider sounds |
| [D-141](hitsound-import.md) | Hitsound import refinements and opt-in per-diff overrides |
| [D-140](hitsound-import.md) | Calls made while building the hitsound import |
| [D-139](hitsound-import.md) | The import works into the open project and as a new project, for mania too |
| [D-138](hitsound-import.md) | One channel per part, at its most common volume |
| [D-137](hitsound-import.md) | Each part goes to its home slot, and the rack order is rebuilt from the merges |
| [D-136](hitsound-import.md) | Merged samples are taken apart |
| [D-135](hitsound-import.md) | Hitsounds import from one played difficulty |
| [D-134](hitsound-import.md) | Sample set merges show on the channel, not only in the review |
| [D-133](security.md) | The drums model script installs only pinned, hashed packages and weights |
| [D-132](security.md) | DLLs come only from System32 and the app's folder |
| [D-131](security.md) | Unsaved changes survive a crash |
| [D-130](security.md) | A bad file fails that file, not the app |
| [D-129](security.md) | The workflow pins what it runs, and audits dependencies |
| [D-128](security.md) | Updates are signed, and checked again just before they are used |
| [D-127](security.md) | A project reaches a network server only if the user chose something there |
| [D-126](security.md) | A project file can't name a write outside its folder |
| [D-125](beta-feedback.md) | The Difficulty review can list where sample sets merge |
| [D-124](beta-feedback.md) | Samples come in from Explorer by drop or paste |
| [D-123](beta-feedback.md) | Hit volume segments step by default and switch where they are; a plain click can add points |
| [D-122](beta-feedback.md) | While playing, the playhead stays in place and the lanes scroll under it |
| [D-121](beta-feedback.md) | The drums model is made with one script the app writes out |
| [D-120](beta-feedback.md) | Notes a difficulty hid stay hidden where they're dragged |
| [D-119](beta-feedback.md) | A difficulty's removal follows its base hit |
| [D-118](keysounds-and-midi.md) | The MIDI import tab leads with the mapping and keeps Import in view |
| [D-117](keysounds-and-midi.md) | The piano roll explains itself |
| [D-116](keysounds-and-midi.md) | SoundFont presets are chosen in a searchable picker |
| [D-115](keysounds-and-midi.md) | Instrument channels can be found without knowing where to look |
| [D-114](keysounds-and-midi.md) | Kits in the Browser: one row per kit, and a preview |
| [D-113](keysounds-and-midi.md) | Every velocity bar answers |
| [D-112](keysounds-and-midi.md) | A kit with no full piano centres on middle C |
| [D-111](keysounds-and-midi.md) | Ogg Vorbis is decoded whole and cut only at its ends |
| [D-110](keysounds-and-midi.md) | Calls made while building linked reload |
| [D-109](keysounds-and-midi.md) | Calls made while building MIDI import |
| [D-108](keysounds-and-midi.md) | Calls made while building the piano roll |
| [D-107](keysounds-and-midi.md) | Kit notes are cut at their end |
| [D-106](keysounds-and-midi.md) | Calls made while building the core model |
| [D-105](keysounds-and-midi.md) | Project format 2 (channels built 2026-11-24; `midi_links` come with D-104) |
| [D-104](keysounds-and-midi.md) | The MIDI file stays linked and is offered for reload |
| [D-103](keysounds-and-midi.md) | Grouping leniency at import, as in Mapping Tools |
| [D-102](keysounds-and-midi.md) | Two timing modes (built; the user's choice) |
| [D-101](keysounds-and-midi.md) | MIDI import into the open project |
| [D-100](keysounds-and-midi.md) | SoundFont presets as a second source |
| [D-99](keysounds-and-midi.md) | Keysound kits (built; extends D-45) |
| [D-98](keysounds-and-midi.md) | Each note's hit volume comes from its MIDI velocity |
| [D-97](keysounds-and-midi.md) | A piano roll for instrument channels |
| [D-96](keysounds-and-midi.md) | Instrument channels (built; narrows D-13) |
| [D-95](releases-and-feedback.md) | Export can also write the base layer as one hitsound difficulty |
| [D-94](releases-and-feedback.md) | The export view chooses which difficulties to write |
| [D-93](releases-and-feedback.md) | The Hit volume lane shows its value where the pointer is, and a point's value can be typed |
| [D-92](releases-and-feedback.md) | Tester feedback, second round: keys, wheel, Hit volume lane, waveform |
| [D-91](releases-and-feedback.md) | A lone addition plays over the difficulty's own hitnormal by default |
| [D-90](releases-and-feedback.md) | Slowed playback keeps the song's pitch |
| [D-89](releases-and-feedback.md) | The Hit volume lane needs Ctrl to add a point |
| [D-88](releases-and-feedback.md) | Copy and paste of hits (takes copy/paste out of D-53) |
| [D-87](releases-and-feedback.md) | A listening level can be typed |
| [D-86](releases-and-feedback.md) | The tools are Select, Draw, Paint and Delete, on 1 to 4 |
| [D-85](releases-and-feedback.md) | Releases are built by GitHub Actions and published by hand |
| [D-84](releases-and-feedback.md) | hitsounds-rs updates itself from GitHub Releases, without blocking anything |
| [D-83](releases-and-feedback.md) | A maximized window starts maximized for real |
| [D-82](releases-and-feedback.md) | Mapsets are picked from the osu! Songs folder by name |
| [D-81](releases-and-feedback.md) | An empty object keeps the custom index before it when that changes nothing |
| [D-80](releases-and-feedback.md) | Export removes greenlines that change nothing |
| [D-79](releases-and-feedback.md) | Hit greenlines keep the difficulty's sample set |
| [D-78](releases-and-feedback.md) | The hitnormal under lone additions can have a fixed set |
| [D-77](releases-and-feedback.md) | Listening levels, as in osu!'s options |
| [D-76](releases-and-feedback.md) | The project is renamed from HS Studio to hitsounds-rs |
| [D-75](releases-and-feedback.md) | A panic on any thread leaves a crash report |
| [D-74](drum-separation.md) | hitsounds-rs ships ONNX Runtime |
| [D-73](drum-separation.md) | The separated stem is stored as Ogg Vorbis |
| [D-72](drum-separation.md) | Separation runs natively in a new crate, `hs-separate`, kept pure like `hs-core` (audio in, drum audio out; the only I/O is loading the model from a given path) |
| [D-71](drum-separation.md) | The user provides the model file; hitsounds-rs never bundles, hosts or downloads weights |
| [D-70](drum-separation.md) | hitsounds-rs can separate the drum stem itself |
| [D-69](editor-workspace.md) | Export file type for samples, as in Mapping Tools' Hitsound Studio |
| [D-68](editor-workspace.md) | Interface scale is an app setting |
| [D-67](editor-workspace.md) | The project's mapset can be changed |
| [D-66](editor-workspace.md) | New project from a mania hitsound diff |
| [D-65](editor-workspace.md) | "An audience of one" is the joke, not the design brief |
| [D-64](editor-workspace.md) | What stays osu!, and what was left out |
| [D-63](editor-workspace.md) | FL density and hardware-style controls on the D-60 palette |
| [D-62](editor-workspace.md) | (Order, names and keys revised by D-86) Four pointer tools, with FL's keys: Draw (P) is the old behaviour (click places, drag on empty space selects, drag a … |
| [D-61](editor-workspace.md) | The workspace is laid out like FL Studio |
| [D-60](editor-workspace.md) | (Sizes and radii superseded by D-63; the palette and type choices still hold) Quiet graphite chrome, one accent (supersedes D-54, design.md §10.2) |
| [D-59](editor-workspace.md) | A Ctrl+K command palette (answers the open question from design.md §11) |
| [D-58](editor-workspace.md) | (Replaced by D-163 (macOS and Linux too)) Was: The app targets Windows only (10 and 11), so Windows-specific polish (custom title bar, Mica backdrop, D-46) … |
| [D-57](editor-workspace.md) | Custom title bar (§10.3) |
| [D-56](editor-workspace.md) | Humour lives in Easter eggs only |
| [D-55](editor-workspace.md) | The bar is flagship polish |
| [D-54](editor-workspace.md) | (Superseded by D-60) Visual direction: rhythm-game vivid (design.md §10.2) |
| [D-53](editor-workspace.md) | Not in this design: loop range, copy/paste of hits, and tap-to-record (§5.9) |
| [D-52](editor-workspace.md) | Export is a full view (§5.7) with grouped options on the left and a preview that builds automatically on open and after any option change, with a progress state |
| [D-51](editor-workspace.md) | Overrides are made on the timeline |
| [D-50](editor-workspace.md) | Difficulty layers are a visible mode |
| [D-49](editor-workspace.md) | (Layout superseded by D-61; the layer tabs, app-wide Settings, dark theme and apply-on-change rules still hold) Layout (replaces D-43; design.md §4) |
| [D-48](editor-workspace.md) | The editor session is a GUI-free crate |
| [D-47](core-and-mvp.md) | Timeline editing |
| [D-46](core-and-mvp.md) | Alt+Space toggles playback |
| [D-45](core-and-mvp.md) | Sample library browser |
| [D-44](core-and-mvp.md) | Master volume envelope |
| [D-43](core-and-mvp.md) | Compact editor layout |
| [D-42](core-and-mvp.md) | The timeline follows osu!stable editor conventions |
| [D-41](core-and-mvp.md) | Recent projects (up to 12, most recent first) are kept in app settings and shown on the home screen and in the app menu |
| [D-40](core-and-mvp.md) | The skin sample folder is an app-wide setting |
| [D-35](core-and-mvp.md) | Retired |
| [D-34](core-and-mvp.md) | One stem file per project (`audio.stem`) |
| [D-33](core-and-mvp.md) | Mute slider ends, like Hitsound Copier |
| [D-32](core-and-mvp.md) | Events are stored as integer ms |
| [D-31](core-and-mvp.md) | At addition-only moments the always-playing hitnormal is the skin hitnormal of the addition's set, and it is added once however many additions coincide (test … |
| [D-30](core-and-mvp.md) | Default skin samples are provided by the user |
| [D-29](core-and-mvp.md) | Name hitsounds-rs, open source |
| [D-28](core-and-mvp.md) | MVP = channels/timeline/preview, export with merging and indices, stem toggle, per-diff projection and overrides, direct write |
| [D-27](core-and-mvp.md) | The project (JSON) lives outside the mapset folder, because unused files must be removed before ranking |
| [D-26](core-and-mvp.md) | Preview simulates osu! playback |
| [D-25](core-and-mvp.md) | No piano roll: osu!-editor-style placement on the beat-snap divisor |
| [D-24](core-and-mvp.md) | Stems are project assets |
| [D-23](core-and-mvp.md) | No onset or spectrogram assists |
| [D-22](core-and-mvp.md) | A simple Original ↔ Stem toggle (no mixer) |
| [D-21](core-and-mvp.md) | (Revised by D-70) Stems come from an external website and already match the original's length and offset |
| [D-20](core-and-mvp.md) | Live sync: watch the diffs and re-project when they change |
| [D-19](core-and-mvp.md) | Write directly into the diffs with automatic backups |
| [D-18](core-and-mvp.md) | Edges with no event use a configurable fallback channel |
| [D-17](core-and-mvp.md) | Each diff overrides only the base |
| [D-16](core-and-mvp.md) | Projection model: base events ∩ diff edges (± leniency, default 5 ms as in Hitsound Copier), plus per-diff overrides |
| [D-15](core-and-mvp.md) | Sample browser + import is enough |
| [D-14a](core-and-mvp.md) | Mute/solo are monitoring only and never change export |
| [D-14](core-and-mvp.md) | Channel controls: volume, mute/solo, colour |
| [D-13](core-and-mvp.md) | Each channel has exactly one sample assignment |
| [D-12](core-and-mvp.md) | Ranking checks run as warnings with auto-fix: WAV/OGG only, ≥ 25 ms, peak ≤ 5 ms, 44-byte blank for silence, no unused files |
| [D-11](core-and-mvp.md) | No index budget |
| [D-10](core-and-mvp.md) | A reverse index lookup ("which file plays here") is not a core feature |
| [D-09](core-and-mvp.md) | Hierarchy merge, as in Mapping Tools |
| [D-08](core-and-mvp.md) | Never write the `hitSample` filename field |
| [D-07](core-and-mvp.md) | Follow Mapping Tools conventions, verified against the source in findings §4–6: one greenline per hit, merged with `TimingPointChange` so SV, kiai and existing … |
| [D-06](core-and-mvp.md) | Storyboarded-sample fallback is ignored at first and comes later as opt-in |
| [D-05](core-and-mvp.md) | Slider heads/repeats/tails are treated like circles |
| [D-04](core-and-mvp.md) | Target osu!standard + catch |
| [D-03](core-and-mvp.md) | Standalone replacement for the Mapping Tools hitsound workflow, with a one-way importer from Hitsound Preview Helper mania layer diffs (post-MVP) |
| [D-02](core-and-mvp.md) | Rust throughout, with a native egui/eframe UI |
| [D-01](core-and-mvp.md) | osu!stable only for now |
