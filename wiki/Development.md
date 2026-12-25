## Build and run

Rust 1.88 or newer on Windows 10 or 11, macOS or Linux. Linux also needs
`pkg-config libasound2-dev libxkbcommon-dev libwayland-dev` (Debian and Ubuntu names),
and a C compiler.

```sh
powershell -ExecutionPolicy Bypass -File tools/fetch-onnxruntime.ps1   # Windows, once per checkout
bash tools/fetch-onnxruntime.sh                                        # macOS and Linux, once per checkout
cargo run -p hitsounds-rs              # debug build
cargo run -p hitsounds-rs --release    # smooth timeline and audio
```

The fetch script downloads ONNX Runtime (Microsoft's CPU build from the NuGet package
`Microsoft.ML.OnnxRuntime`, pinned and checked against its SHA-256) for drum
separation; the build copies it next to the binary. Without
it, everything except separation works.

## Test and lint

```sh
cargo fmt --all                         # CI checks the formatting
cargo test --workspace                  # all crates, including egui_kittest UI tests
cargo clippy --workspace --all-targets  # CI treats warnings as errors
```

Tests that need the real Demucs model are ignored by default; see the top of
`crates/hs-separate/tests/parity.rs` and `crates/hs-session/tests/separation.rs`.

CI checks formatting, runs clippy and the tests on Windows, macOS and Linux, and `cargo audit`, for every push to `main` and
every pull request.

## Layout

To find your way in the code, start with the
[code tour](https://github.com/SEApodEErman/hitsounds-rs/blob/main/docs/code-tour.md): the path
of one edit, and which file to open to change what.

```text
crates/
  osu-format/    lossless .osu reader and writer, greenline merge
  hs-core/       project model, projection, hierarchy packing, index schema, osu! resolve
  hs-audio/      decoding, resampling, offline mix, real-time playback
  hs-export/     apply hitsounds to difficulties, WAV/OGG, backups and restore, ranking checks
  hs-separate/   drum stem separation (HT-Demucs FT drums through ONNX Runtime)
  hs-session/    editor session: project, undo, mapset watch, playback, separation, settings
  hitsounds-rs/  the app (egui and eframe)
docs/            design, decisions, osu! findings, methodology, file formats
installer/       Inno Setup script
tools/           ONNX Runtime fetch, Demucs export, packaging, demo mapset, wiki publish
wiki/            the source of these wiki pages
```

`osu-format`, `hs-core` and `hs-separate` stay pure: no audio device, no GUI, no I/O
beyond explicit loading and saving. `hs-session` holds the editor session without a GUI;
the app crate holds UI state only.

## Ground rules

- **Read [`docs/decisions.md`](https://github.com/SEApodEErman/hitsounds-rs/blob/main/docs/decisions.md)
  before changing behaviour**, and cite decision IDs (`D-09`) in code comments where a
  rule comes from one.
- **osu! behaviour lives in [`docs/findings.md`](https://github.com/SEApodEErman/hitsounds-rs/blob/main/docs/findings.md).**
  If you change a rule, update it and mark anything not checked in game as
  **unverified**.
- **Untouched `.osu` lines must round-trip byte for byte.** Add a round-trip test for
  any parser change.
- **No copyrighted test material**: no mapsets, songs, skins or sample packs. Use
  synthetic fixtures. `sandbox/` is git-ignored for local material.
- **Never commit model weights or `.onnx` files.**
- Code ported from Mapping Tools (MIT) gets a header comment naming the source file and
  an entry in `THIRD_PARTY_NOTICES.md`.
- After any change to `Cargo.lock`, run `python tools/third-party-licenses.py` and commit
  the updated `THIRD_PARTY_LICENSES.txt`. CI fails if it is out of date.

## A demo mapset

`tools/demo-mapset/make_demo.py` generates a synthetic mapset (a made-up beat and two
difficulties), a skin, a sample library, a project and an app config folder. Nothing in
it is copyrighted.

```powershell
python tools/demo-mapset/make_demo.py            # writes sandbox/demo
$env:HITSOUNDS_RS_CONFIG_DIR = "sandbox\demo\config"
cargo run -p hitsounds-rs
```

`HITSOUNDS_RS_CONFIG_DIR` points the app at a separate config folder, so your own
settings are never touched.

## QA hooks & capture builds

### Lightweight QA hooks (debug and `capture` builds)

| Variable | Effect |
|---|---|
| `HITSOUNDS_RS_QA_SIZE=1440x860` | Starts with this window size. |
| `HITSOUNDS_RS_QA_CAPTURE=<file>` | When `<file>` contains a PNG path, the app saves a screenshot of its window there and deletes `<file>`. |
| `HITSOUNDS_RS_QA_INPUT=<file>` | Reads one input event per write: `move x y`, `down x y`, `up x y`, `rightdown x y`, `key F8`, `key E ctrl shift`, `wheel x y lines [ctrl\|shift\|alt]`, `hold shift` (modifiers for the events that follow; `hold` alone lets go), `type some text`, `drop <path>`. Coordinates are in UI points (pixels divided by the interface scale). |

These are compiled out of release builds. The README screenshots were taken with them.

### Deterministic 60 fps film-capture build (off-by-default feature)

For video captures that need lockstep 60 fps frames and synchronized audio without
touching real settings or an audio device, build the off-by-default `film-capture`
feature with the slim `capture` profile (no LTO, no PDBs, no incremental cache):

```powershell
powershell -ExecutionPolicy Bypass -File tools/build-capture.ps1
# Or add -TrimTarget once finished to keep only the ~61 MB runnable binary:
powershell -ExecutionPolicy Bypass -File tools/build-capture.ps1 -TrimTarget
```

This outputs a single shared binary at `sandbox/_capture-build/bin/hitsounds-rs.exe`
(reusing one shared `CARGO_TARGET_DIR` instead of cloning the repo or creating a
separate 1–2 GB `target/` per video). It supports both `HITSOUNDS_RS_QA_*` and
`HITSOUNDS_RS_FILM=<tcp_port>`. Always set `HITSOUNDS_RS_CONFIG_DIR` to a disposable
sandbox folder when driving it.

### Storage maintenance

To preview and reclaim stale Cargo artifacts and rebuildable `sandbox/` render
intermediates (protecting master videos and anything modified within the last 2 hours):

```powershell
powershell -ExecutionPolicy Bypass -File tools/cleanup-storage.ps1        # dry run
powershell -ExecutionPolicy Bypass -File tools/cleanup-storage.ps1 -Apply
```

## Releasing

1. Set `version` in the workspace `Cargo.toml` (for example `1.0.0`), run
   `cargo update -w`, and commit.
2. Push `main`, then tag and push the tag: `git tag -a v1.0.0 -m "hitsounds-rs
   1.0.0"` then `git push origin v1.0.0`.
3. The **CI** workflow runs clippy and the tests, then builds and packages, signs
   `SHA256SUMS.txt`, and opens a **draft** release with generated notes, the setup,
   the portable zip, `SHA256SUMS.txt` and `SHA256SUMS.txt.minisig`. Signing needs the
   `UPDATE_SIGNING_KEY` repository secret. The updater refuses a release without a
   valid signature, so never delete the signature from a release.
4. Edit the notes and press **Publish**. Only published releases reach the updater.
   A version with a `-` suffix is marked as a prerelease.

To package locally after a release build, run `tools/package.ps1`. It needs Inno
Setup 6, or pass `-SkipInstaller` for the zip only. Local builds never update
themselves: only the release workflow sets the repository the updater checks.

### The update signing key

Releases are signed with a [minisign](https://jedisct1.github.io/minisign/) key. The
public half is `crates/hitsounds-rs/update-key.pub`, built into the app. The secret
half is the `UPDATE_SIGNING_KEY` repository secret (Settings > Secrets and variables >
Actions), and a backup of it is kept offline by the maintainer. To replace the key, run
`cargo install rsign2 --locked`, then
`rsign generate -W -p crates/hitsounds-rs/update-key.pub -s <a path outside the repo>`.
Store the new secret, and commit the new public key. Installed copies only trust the key
they were built with, so a copy built before the change can't update past it. Its
users need to install the next version by hand.

## Editing this wiki

The pages are Markdown files in `wiki/` in the main repository, so they're reviewed
like code. After a change is merged, publish them with:

```powershell
powershell -ExecutionPolicy Bypass -File tools/publish-wiki.ps1
```
