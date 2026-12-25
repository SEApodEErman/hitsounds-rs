# Design: the hitsounds-rs app

Design specs live in [`design/`](design/), one file per major area. Open only the spec
for the area you are working on. Code comments citing `design.md §12.4` or `design.md §14.6`
map directly to the section numbers below. New features add a new file in `docs/design/`
and one row here.

| Sections | Topic | Status | Decisions | File |
|---|---|---|---|---|
| §§1–10 | Core workflow, FL Studio workspace layout, interactions, egui architecture, palette & polish | Built | D-48 to D-65 | [design/workspace.md](design/workspace.md) |
| §11 | Where we left off (workspace build handoff & status notes) | Reference | D-48 to D-68 | [design/handoff.md](design/handoff.md) |
| §12 | Keysounds, instrument channels, piano roll, kits, SoundFonts and MIDI import (§12.18: settled Q&A) | Built | D-96 to D-118 | [design/keysounds.md](design/keysounds.md) |
| §13 | Importing hitsounds from played/mania difficulties, with NNLS unmixing & per-diff overrides | Built | D-135 to D-141 | [design/hitsound-import.md](design/hitsound-import.md) |
| §14 | Custom slider ticks, slides and whistles, plus osu!-style Objects timeline (§14.12: settled Q&A) | Built | D-142 to D-148 | [design/custom-sliders.md](design/custom-sliders.md) |
| §15 | Localization: 6 languages, embedded Fluent `.ftl`, bundled CJK font, dual-language palette (§15.8: settled Q&A; §15.9: as built) | Built | D-150 to D-153 | [design/localization.md](design/localization.md) |
| §16 | UX & onboarding pass: Base guide lane, starter kit, smart slots, occupied matrix, direct cross-links, ruler cues, timecode jump, export & settings polish | Built | D-154 to D-162 | [design/ux-and-onboarding.md](design/ux-and-onboarding.md) |
| §17 | macOS and Linux: platform layer, paths and file names, osu! under Wine, audio, shortcuts, packaging (§17.15: settled Q&A) | Built and on `main`; hand checks on a Mac and a Linux desktop to come | D-163 to D-170 | [design/cross-platform.md](design/cross-platform.md) |
| §18 | Song overview seek bar under the lanes: click or drag seeks, the view follows, Kiai and bookmark cues, a setting to lock the playhead (§18.4: settled Q&A) | Built | D-172, D-194 | [design/song-overview.md](design/song-overview.md) |
| §19 | Channel rows: the whole row in the channel's colour, resizable rows, channel groups (§19.4: settled Q&A) | Built | D-175 to D-177 | [design/channel-rows.md](design/channel-rows.md) |
| §20 | On shared hits (was *When stacked*): a channel keeps, drops or mixes into the highest channel's sample where a higher channel plays (§20.4: settled Q&A) | Built | D-178 | [design/stacked-rule.md](design/stacked-rule.md) |
| §21 | A channel's volume curve: a mix-ratio curve behind a Channel settings button, edited on the Hit volume lane, with its custom index cost (§21.3: settled Q&A) | Built | D-179 | [design/channel-level.md](design/channel-level.md) |
| §22 | Loaded samples and kit keys lose their leading and trailing silence (-60 dB under their peak) when copied into the project (§22.2: settled Q&A) | Built | D-180 | [design/sample-trim.md](design/sample-trim.md) |
| §23 | Linked pattern clips: step patterns laid over the song by clips, FL-style Pattern Picker, multi-row Clips area with mini previews, Pattern Loop, locked Edit-in-Place, project formats 4–5 (§23.5: settled Q&A) | Built | D-181, D-206 | [design/pattern-clips.md](design/pattern-clips.md) |
| §24 | Large sample libraries: no file limit, a scan that never blocks, a compact saved index per library folder, Recent, Favourites and search in a folder (§24.6: settled Q&A; §24.7: as built) | Built; hand checks to come | D-195 to D-199 | [design/large-libraries.md](design/large-libraries.md) |
| §25 | Default hitnormal: custom file in Project settings, unified `FallbackTarget`, smart index filling, opt-in merge under explicit hitnormals (§25.5: settled Q&A) | Built | D-202 | [design/default-hitnormal.md](design/default-hitnormal.md) |
| §26 | Sample shaping (`SampleFx`): gain past 100 %, hard/soft clip, float clipping waveform, source-ms trim & fade-out, varispeed + attack-preserving keep-pitch (§26.5: settled Q&A) | Built | D-203 | [design/sample-shaping.md](design/sample-shaping.md) |
| §27 | Timeline QoL: edge auto-scrolling across all timeline/clip/piano-roll drags; precise 1 % volume entry everywhere (§27.3: settled Q&A) | Built | D-204 to D-205 | [design/timeline-qol.md](design/timeline-qol.md) |
| §28 | Hitsound templates in the Browser (`Samples \| Patterns \| Templates`), unifying the starter drum kit, self-contained template folders, 1-click save + inline rename, and shaped audition (§28.6: settled Q&A) | In progress | D-216 | [design/templates.md](design/templates.md) |
