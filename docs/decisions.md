# Decisions

To look up a `D-xx` from a comment, open [one-line.md](decisions/one-line.md): every
decision in one line, newest first, with a link to the whole of it.

Planning and design decisions are grouped by topic in [`decisions/`](decisions/) so
agents and contributors can read only the area they are working on. New features add a new
file in `docs/decisions/` and one row below. After adding a decision, run
`python tools/decision-list.py`.

## Decision files

| IDs | Topic | File |
|---|---|---|
| D-01 to D-47 | Core model, osu! semantics, merging, multi-diff, audio, storage, MVP feedback | [decisions/core-and-mvp.md](decisions/core-and-mvp.md) |
| D-48 to D-69 | `hs-session`, quiet graphite palette, FL-style workspace, mania import, mapset change, scale, WAV/OGG export | [decisions/editor-workspace.md](decisions/editor-workspace.md) |
| D-70 to D-74, D-215 | Built-in HT-Demucs FT drum separation and ONNX Runtime; drums only | [decisions/drum-separation.md](decisions/drum-separation.md) |
| D-75 to D-95 | Crash reports, rename, listening levels, lone additions, empty-object indices, mapset picker, auto-updater, tester feedback (keys, copy/paste, WSOLA, Hit volume, base diff) | [decisions/releases-and-feedback.md](decisions/releases-and-feedback.md) |
| D-96 to D-118 | Keysounds, instrument channels, piano roll, kits, SoundFonts, MIDI import, linked reload, format 2, Ogg decode fix, new-user pass | [decisions/keysounds-and-midi.md](decisions/keysounds-and-midi.md) |
| D-119 to D-125 | Difficulty removals following moves/deletes, drums model script, kept playhead, step volume curve, Explorer drop/paste, set-merge review | [decisions/beta-feedback.md](decisions/beta-feedback.md) |
| D-126 to D-133, D-210 to D-213 | Security hardening: safe names, network trust, signed updates, pinned CI, unwind+catch, crash recovery, DLL search, hash-locked model script, slider limits, kit names, import and update retries | [decisions/security.md](decisions/security.md) |
| D-134 to D-141, D-192 to D-193 | Editor merge marks, hitsound import with NNLS unmixing, keysound piano-roll folding & multi-audio mapset chooser | [decisions/hitsound-import.md](decisions/hitsound-import.md) |
| D-142 to D-149 | Custom slider ticks/slides/whistles, format 3, osu!-style Objects lane, slider import, in-app backup restore | [decisions/custom-sliders.md](decisions/custom-sliders.md) |
| D-150 to D-153 | Localization: 6 languages, embedded Fluent `.ftl`, bundled CJK font, dual-language palette | [decisions/localization.md](decisions/localization.md) |
| D-154 to D-162 | UX & onboarding pass: Base reference objects (drawn osu!-style), starter kit, smart slots, occupied matrix, direct cross-links, ruler cues & timecode jump, `Base hitsounds only` export polish, tabbed settings & `F1` guide | [decisions/ux-and-onboarding.md](decisions/ux-and-onboarding.md) |
| D-163 to D-170 | macOS and Linux (on `main` since 2026-12-12; hand checks on a Mac and a Linux desktop to come): replaces D-58, platform layer, Windows-style stored paths, case-insensitive osu! names, osu! under Wine, per-OS ONNX Runtime, no paid signing (ad-hoc `.app`, AppImage), notify-only updates | [decisions/cross-platform.md](decisions/cross-platform.md) |
| D-171 | Integer times as stable keeps them: truncated snaps and slider edges, hits read the volume envelope at `+5 ms` | [decisions/stable-times.md](decisions/stable-times.md) |
| D-172, D-194 | Song overview seek bar: click or drag seeks and the view follows, Kiai and bookmark cues, 20 pt (issue #3); a setting locks the playhead so the bar moves only the view (issue #4) | [decisions/song-overview.md](decisions/song-overview.md) |
| D-173 to D-181 | Tester feedback after v1.2.0: missing difficulties can be left out and removed, Left and Right step a snap, channel rows tinted in their colour and resizable, channel groups, a *when stacked* rule per channel, a channel's volume over time, samples trimmed of silence when loaded, linked pattern clips (project format 4) | [decisions/tester-feedback-1-2.md](decisions/tester-feedback-1-2.md) |
| D-182 to D-191 | UX pass on that round: open calls confirmed, patterns easy to find and edit, tall rows, menus and `?` sheet coverage, mapper-facing names (*On shared hits*, *Volume curve*), state badges, costs where chosen, trim feedback, missing-difficulty removal, smaller follow-ups | [decisions/tester-feedback-1-2-ux.md](decisions/tester-feedback-1-2-ux.md) |
| D-195 to D-199 | Large sample libraries (built): no file limit and a scanner off the job worker, a compact front-coded index per library folder, a folder-table listing with index rows, Recent, Favourites, search in a folder, a terse Browser, a long-path-aware manifest | [decisions/large-libraries.md](decisions/large-libraries.md) |
| D-200 | Mixer faders turn with the wheel: 1 % a notch, 5 % with Shift, one undo step per turn | [decisions/mixer-wheel.md](decisions/mixer-wheel.md) |
| D-201 | App icon is a mascot: a mint-haired chibi over step pads in the app's teal, drawn as a hand-made SVG, ReqTrac's sibling, no osu! circle | [decisions/branding.md](decisions/branding.md) |
| D-202 | Default hitnormal: custom file in Project settings, unified `FallbackTarget`, smart index filling, opt-in merge under explicit hitnormals (format 5) | [decisions/default-hitnormal.md](decisions/default-hitnormal.md) |
| D-203 | Sample shaping (`SampleFx`): gain 10–400 %, hard/soft clip, source-ms trim & fade-out, varispeed + attack-preserving WSOLA keep-pitch, float clipping waveform (format 5) | [decisions/sample-shaping.md](decisions/sample-shaping.md) |
| D-204 to D-205 | Timeline QoL: edge auto-scrolling across all drags with song-time/content-Y anchors; precise 1 % volume entry across Mixer, Hit volume lane and rack knob | [decisions/timeline-qol.md](decisions/timeline-qol.md) |
| D-206 | FL-style pattern clips: Pattern Picker + rail selector, auto-packed multi-row Clips with mini previews, left-edge trim (`offset_ticks`), Playlist gestures, true-to-osu! Pattern Loop, locked Edit-in-Place (format 5) | [decisions/pattern-clips-fl.md](decisions/pattern-clips-fl.md) |
| D-207 | A mixed sample keeps its exact 1 % volume in the export instead of 5 % steps; fixes from the v1.5.0 blind test | [decisions/timeline-qol.md](decisions/timeline-qol.md) |
| D-208 | Every release ships the licences of everything compiled into it: generated `THIRD_PARTY_LICENSES.txt`, checked in CI; font licences in the macOS and Linux packages | [decisions/releases-and-feedback.md](decisions/releases-and-feedback.md) |
| D-209 | No audio device, or one that doesn't answer: the project opens with a *No sound* warning and only playing fails | [decisions/releases-and-feedback.md](decisions/releases-and-feedback.md) |
| D-214 | The base hitsound difficulty and hitsound-only copies have stack leniency 0 and a new combo on every hit, as Mapping Tools writes it | [decisions/releases-and-feedback.md](decisions/releases-and-feedback.md) |
| D-217 | Hidden *brainrot* export option: a new combo every 67 circles in the base hitsound difficulty and hitsound-only copies | [decisions/releases-and-feedback.md](decisions/releases-and-feedback.md) |
| D-216 | Hitsound templates in the Browser (`Samples \| Patterns \| Templates`), unifying the starter drum kit (D-155), self-contained template folders, 1-click save + inline rename, shaped audition, and atomic project defaults | [decisions/templates.md](decisions/templates.md) |

## Answered questions

| ID | Question | Answer |
|---|---|---|
| OQ-1 | Hitnormal at addition-only moments | D-31 |
| OQ-2 | Integer ms vs beat positions | D-32 |
| OQ-3 | Fallback on slider ends | D-33 |
| OQ-4 | One stem file or several | D-34 |
| OQ-5 | Slider tick sample set | **Verified in stable:** the tick uses the slider's object `normalSet` unless it is Auto, in which case it uses the greenline at `tick + 2 ms`. Index and volume always come from that greenline. So forcing the slider's set to Auto (as MT does) is required for custom ticks. |
| OQ-6 | Does the `filename` field work in standard? | **Verified in stable: no.** Only catch and mania gameplay load it (the editor plays it too, which is why it seems to work). So you were right for standard. D-08 stands. |
| OQ-8 | Should drum hits from MIDI keep their velocity (a per-hit volume on sample channels)? | **No, not for now** (user, 2026-11-24). Drum hits ignore velocity; notes on instrument channels still take it (D-98) |
| OQ-9 | Should linked MIDI imports into a difficulty layer be possible? | **No: base layer only** (user, 2026-11-24). Difficulty-layer imports are one-off (D-101, D-104) |
| OQ-10 | Should the piano roll have a *Group selection* command applying the import's grouping rule (D-103) to selected notes? | **Yes, in v1** (user, 2026-11-24). Ctrl+G, right-click menu, Edit menu, palette; design.md §12.5 |
| OQ-11 | Does stable cut a sample short when the same file plays again while it's still ringing? | **Verified in stable: no.** Up to 8 playbacks of one file ring at once (5 for the game's built-in defaults); one more takes over the playback that has run longest. Preview gets the same limit (design.md §12.8, findings §13) |
| OQ-12 | What should *Same as source* (D-69) do with 32-bit float or integer kit files, which the user had been re-encoding to 16-bit by hand? | **Write what people expect**, 16-bit PCM WAV (user, 2026-11-24). Applies to kit keys and SoundFont renders (D-100) |
| OQ-13 | Which slot does a new instrument channel get? | **Soft hitwhistle** (user, 2026-11-24: "for piano make them soft-hitwhistle"), for every new instrument channel. Mapping Tools uses Normal hitnormal for MIDI layers |
| OQ-14 | Window frame on macOS and Linux | **One shared egui top bar, no stock frame on any OS** (user, 2026-12-06). Windows keeps chrome.rs; macOS uses a full-size content view with native traffic lights; Linux is frameless with egui drag and resize, on X11 and Wayland (D-164) |
| OQ-15 | Is there a paid Apple Developer account for signing and notarizing? | **No, and none wanted** (user, 2026-12-06), as with SmartScreen on Windows. Ad-hoc-signed `.app` (D-169) |
| OQ-16 | Linux packages: AppImage only, or also `.deb`, Flatpak, AUR? | **AppImage only** (user, 2026-12-06), no per-distro packages. It doesn't affect Wine: the AppImage is not sandboxed and only reads and writes files in the prefix (D-169) |
| OQ-17 | Updates on macOS and Linux: notify only, or in place? | **Notify only** (user, 2026-12-06): check, verify, open the release page (D-170) |

## Open questions

| ID | Question | Current default |
|---|---|---|
| OQ-7 | 5 % greenline volume is floored to **8 %** by stable (×0.8 for hitnormal), so "muted" ends are very quiet, not silent. Is that acceptable, or should muted ends point at an index with a 44-byte blank `hitnormal`? | 5 %, as in Hitsound Copier. A blank-index option is possible later |
