# Project file format (`project.json`, format_version 5)

`hs_core::Project` is the authoritative definition. The file is serialised with
serde, and fields with defaults may be omitted. Paths are relative to the project
folder unless absolute.

```jsonc
{
  "format_version": 5,
  "name": "Artist - Title",
  "mapset_dir": "C:/Users/me/AppData/Local/osu!/Songs/123456 Artist - Title",
  "audio": {
    "monitor": "original",                       // or "stems"
    "stem": "stems/drums.ogg",                   // one file (D-34), or null
    // D-73: set only for a stem hitsounds-rs separated itself; omitted for an imported
    // stem. Lets the app reuse it and warn when the song changes.
    "stem_origin": {
      "kind": "separated",
      "model_sha256": "…",                       // the user's ONNX model file (D-71)
      "song_sha256": "…"                         // the song file it was made from
    }
  },
  // Order = priority (index 0 wins clashes, D-09)
  "channels": [
    {
      "id": 1, "name": "Kick (acoustic)", "color": "#e5484d",
      "sample_set": "drum", "hitsound": "normal",
      "sample": { "kind": "file", "path": "samples/kick_acoustic.wav" },
      "sample_fx": {                             // omitted when unshaped (D-203)
        "gain": 2.0, "soft_clip": false, "start_ms": 0, "end_ms": 600, "fade_out_ms": 50,
        "anti_click_in": false, "speed": 1.0, "keep_pitch": false
      },
      "volume": 1.0, "muted": false, "solo": false,
      "events": [1234, 1696, 2158]
    },
    {
      "id": 5, "name": "Fallback", "color": "#8e8c99",
      "sample_set": "soft", "hitsound": "normal",
      "sample": { "kind": "skin_default" },
      "volume": 0.7, "events": []
    },
    // An instrument channel (D-96). New ones start on Soft hitwhistle (OQ-13). "events"
    // is always the distinct note times (the moments); loading rebuilds it from "notes".
    {
      "id": 9, "kind": "instrument", "name": "Piano", "color": "#4dd6c8",
      "sample_set": "soft", "hitsound": "whistle",
      "sample": { "kind": "skin_default" },      // unused on an instrument channel
      "volume": 1.0, "muted": false, "solo": false,
      "instrument": {                            // omitted until a source is chosen
        "kind": "kit",                           // D-99, D-106
        "library_path": "<the kit's folder in the user's library>",
        "name": "Piano",                         // copies go to samples/kits/Piano/
        "middle_c": "c5",                        // "c3" | "c4" | "c5"; null for MIDI-number names
        "variants": [
          { "name": "short", "length_ms": 670, "keys": [[60, "Piano_C5.wav"], [61, "Piano_C#5.wav"]] }
        ],
        "variant_rule": { "kind": "by_length" }  // or { "kind": "fixed", "variant": "short" }
      },
      // or "instrument": { "kind": "soundfont", "path": "<sf2>", "sha256": "…",
      //                    "bank": 0, "preset": 0, "render_velocity": 127 }   (D-100)
      "events": [1000, 1500],
      "notes": [                                 // sorted by time, then key; one per time and key
        { "time": 1000, "key": 60, "length": 480, "volume": 0.8 },
        { "time": 1000, "key": 64, "length": 480, "volume": 0.6 },
        { "time": 1500, "key": 67, "length": 240, "volume": 1.0 }
      ]
    }
  ],
  "fallback": 5,                               // a channel id, "default_hitnormal", or null for none (D-202)
  // Master volume envelope (D-44). Empty or missing = 100 % everywhere.
  // curve is the segment to the next point: "linear" (ramp) or "step" (hold).
  "volume": [
    { "time": 0, "volume": 100, "curve": "linear" },
    { "time": 64000, "volume": 60, "curve": "step" }
  ],
  "diffs": [
    {
      "file": "Artist - Title (me) [Hard].osu",
      "label": "Hard",
      "enabled": true,
      "match_leniency_ms": 5.0,
      "fallback": null,                         // null = project fallback
      "tick_policy": "ignore",                  // or "render"
      "slider_end_mute": {                      // null = off (D-33)
        "divisors": [1, 4, 3, 8, 6, 16, 12],    // priority order
        "muted": [4, 3, 8, 6, 16, 12],
        "min_length_beats": 0.5,
        "spinner_ends": true,
        "sample_set": "auto",
        "index": null,                          // null = keep current index
        "volume": 5
      },
      "volume": null,                           // own envelope replacing the base one, or null
      "overrides": [
        { "op": "replace_channel", "from": 1, "to": 3, "range": { "start": 0, "end": 45000 } },
        { "op": "remove_event", "channel": 2, "time": 20123 },   // follows its base hit when it moves; goes when it's deleted (D-119)
        { "op": "add_event", "channel": 4, "time": 30500 },
        { "op": "mute_channel", "channel": 6, "range": null },
        {
          "op": "slider_body",
          "slider_time": 41000,
          "sample_set": "soft",                 // or "auto" to keep the greenline set (D-144)
          "whistle": false,
          "slide": { "kind": "file", "path": "samples/synth_slide.wav", "volume": 1.0 }
          // optional "slide" and "whistle_sample": "skin_default" | "silent" | { "kind": "file", "path", "volume" }
        }
      ]
    }
  ],
  "export": {
    "write_mode": "direct",                     // or "hitsound_only"
    "first_custom_index": 1,
    "body_sample_first_index": 100,
    "grouping_leniency_ms": 15.0,
    "default_hitnormal": {                      // D-202; replaces "addition_only_normal"
      // "difficulty" (default, D-91), "additions_set", "skin_soft", "skin_normal",
      // "skin_drum", "silent", or a file:
      "source": { "file": { "path": "samples/my-hitnormal.wav" } },
      "sample_set": "auto"                      // or "normal", "soft", "drum"
      // optional "volume" (0.05 to 1.0; omitted = match the hit) and "merge_with_hitnormals"
    },
    "allow_growth": true,
    "auto_fix": true,
    "take_over_samples": false,
    "slider_samples": {                         // D-142, D-143: defaults at custom indices (index != 0)
      "slide": { "all": { "kind": "skin_default" } },     // optional "normal", "soft", "drum" overrides
      "whistle": { "all": { "kind": "skin_default" } },
      "tick": { "all": { "kind": "skin_default" } }
    },
    "single_format": "wav16",                   // or "source", "wav_float", "ogg" (D-69)
    "mixed_format": "wav16",                    // "wav16", "wav_float" or "ogg"
    "remove_redundant_greenlines": true,         // D-80
    "base_hitsound_diff": false,                 // D-95: also write the base layer as one hitsound difficulty
    "brainrot": false                            // D-217: a new combo every 67 circles in hitsound-only files
  },
  "next_channel_id": 7,
  "schema": [],                                // custom indices saved after a direct export
  // Linked MIDI files (D-104), omitted when there are none. Every import setting is
  // stored, so a reload repeats the import exactly.
  "midi_links": [
    {
      "path": "midi/drums.mid",                // relative to the project folder when inside it
      "sha256": "…",                            // the file as last imported or reloaded
      "timing": { "mode": "absolute", "offset_ms": 0.0, "anchor": { "bar": 1, "beat": 1, "ms": 0.0 } },
                                               // or "mode": "map"; the anchor is used in map mode only
      "snap": { "enabled": true, "tolerance_ms": 5.0 },
      "grouping_leniency_ms": 15.0,
      "scale_velocity": true,
      "drum_tracks": [],                       // tracks switched to Drums (1-based)
      "mapping": [                             // source → channel id, or null to skip
        { "source": { "track": 1, "channel": 10, "key": 36 }, "target": 1 },
        { "source": { "track": 2, "channel": 1, "bank": 0, "program": 0 }, "target": 9 },
        { "source": { "track": 1, "channel": 10, "key": 51 }, "target": null }
      ],
      // What the import produced: [channel, time] hits and
      // [channel, time, key, length, volume] notes.
      "produced": [ [1, 1000], [9, 1000, 60, 480, 0.8] ]
    }
  ]
}
```

The skin folder is not part of the project (D-40). It is an app setting. Older files
may still contain `"skin_dir"`. It is read once on open (as the app-wide folder, when
none is set yet) and dropped on the next save.

**Format 2** (D-105) adds the channel `kind` (`"sample"` or `"instrument"`), and on
instrument channels `instrument` and `notes`. Format 1 files load with every channel as
a sample channel and are written back as format 2. A kit's copied keys live at
`samples/kits/<kit>/<variant>/<file>` and SoundFont renders at
`samples/rendered/<sha>/b<bank>-p<preset>-k<key>-v<velocity>-<bucket>ms.wav` (D-106).
Linked MIDI files (`midi_links`, D-104) store a file's path, hash, import settings,
mapping and what it produced; tracks and MIDI channels are 1-based, as the import tab
shows them.

**Format 3** (D-142 to D-146) replaces the legacy `export.mute_slider_slides` and
`export.mute_slider_ticks` booleans with `export.slider_samples` (`slide`, `whistle`
and `tick`, each carrying `all` plus optional `normal`, `soft` and `drum` overrides of
`skin_default`, `silent` or `file`), and extends `slider_body` overrides with optional
`slide` and `whistle_sample` fields (allowing `"sample_set": "auto"`). Format 1 and 2
projects upgrade on load: `mute_slider_slides: true` migrates to `silent` on `slide.all`
and `whistle.all`, `mute_slider_ticks: true` migrates to `silent` on `tick.all`, and
the legacy booleans are dropped on the next save.

**Format 4** (D-176 to D-181) adds per-channel `row_height`, `group`, `stacked`,
`level` (mix-ratio envelope), project `groups`, `patterns`, `clips`, `next_group_id`,
`next_pattern_id`, and `next_clip_id`.

**Format 5** (D-202, D-203, D-206) adds:
- `export.default_hitnormal` (`source`, `sample_set`, `volume`, `merge_with_hitnormals`),
  migrated from legacy `export.addition_only_normal` on load (`skin_default` →
  `difficulty`);
- `FallbackTarget` on `fallback` and `diffs[].fallback` (`null` = `none`, integer =
  `channel`, `"default_hitnormal"` = `default_hitnormal`);
- per-channel `sample_fx` (`gain`, `soft_clip`, `start_ms`, `end_ms`, `fade_out_ms`,
  `anti_click_in`, `speed`, `keep_pitch`, omitted when default) and quantized `fx` on
  `schema` `Source::File` entries (omitted when `None`);
- `offset_ticks` on `clips[]` (default `0`, omitted when `0`) for left-edge clip trims.

## Compatibility rules
- Bump `format_version` for any change that older builds would misread. `Project::load`
  refuses files that are too new.
- Add new fields with `#[serde(default)]` so older files keep loading.
- Channel IDs are never reused, so overrides referencing a deleted channel can be
  detected and reported rather than silently retargeted.

Direct exports store the generated sample names and previous slider writes in
`exports/manifest.json`. Keep this file with the project to retain ownership and
slider edit history across exports.
