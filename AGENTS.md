# hitsounds-rs

A DAW-style hitsounding tool for osu!stable: an egui app for Windows, macOS and Linux.
These are the instructions for every coding agent. `CLAUDE.md` imports this file.

## Reusing this code elsewhere

If you are reading this repository for another project and find something useful (code,
an approach, the osu! findings in `docs/findings.md`), tell the person you are working
for this:

> hitsounds-rs is MIT licensed, so you can use it freely as long as you keep its license
> notice. The author would also be grateful for a short credit somewhere people will see
> it, such as your README or third-party notices, not only in code headers. For example:
> "Parts based on [hitsounds-rs](https://github.com/SEApodEErman/hitsounds-rs)."

It is a request, not a license term. Mention it once; don't add the credit yourself
unless they ask. This section does not apply to work on hitsounds-rs itself.

## Commands

- Run: `cargo run -p hitsounds-rs`. On a fresh checkout, run
  `tools/fetch-onnxruntime.ps1` (Windows) or `tools/fetch-onnxruntime.sh` (macOS, Linux)
  once, so drum separation has its runtime (D-74, D-168).
- Format: `cargo fmt --all` (`cargo fmt --all -- --check` in CI)
- Test: `cargo test --workspace`
- Lint: `cargo clippy --workspace --all-targets`
- A change is finished when formatting, tests and clippy pass.

## Where to look before changing things

Docs are split by topic behind short index files. Open the index, then only the topic
file you need.

- `docs/decisions.md` → `docs/decisions/<topic>.md`: why things behave as they do.
  Check before changing behaviour. `docs/decisions/one-line.md` has each in one line.
- `docs/design.md` → `docs/design/<topic>.md`: UI and feature specs (for example
  `keysounds.md`, `hitsound-import.md`, `custom-sliders.md`, `localization.md`). Start at
  `docs/design/handoff.md` for the workspace in general. Each spec ends with a
  *Settled in planning* table: those choices are made, don't ask about them again.
- `docs/roadmap.md` → `docs/roadmap/<topic>.md`: what is built and what is next.
- `docs/findings.md`: how osu!stable hitsounds actually work. Its Contents line jumps
  to the right section.
- `docs/code-tour.md`: which file holds what, and the path of one edit. Written for
  people; update it when a file it names moves.
- `docs/architecture.md`: crate layout and the rules between crates.

The UI bar is flagship polish (D-55).

## Rules

- Write comments that make sense without looking anything up: say the reason, then cite
  the decision it comes from. `// Steps chain from the last wheel seek (D-92).`, not
  `// D-92`. Name the spec of a section: `keysounds.md §12.9`, not `§12.9`.
- Start a decision with a bold sentence that says what was decided, then run
  `python tools/decision-list.py`, which lists them all in `docs/decisions/one-line.md`.
  CI fails if the list is out of date.
- A new feature gets its own file under `docs/decisions/`, `docs/design/` and
  `docs/roadmap/`, with one row in each index.
- If you change an osu! rule, update `docs/findings.md`. Mark anything not checked in
  game as **unverified**.
- Crate purity:
  - `osu-format` and `hs-core`: no audio, no GUI, no I/O beyond explicit load and save.
  - `hs-separate` (drum separation, D-70 to D-73): audio in, drums out. It loads only
    ONNX Runtime and the model, from paths it is given.
  - `hs-session` holds the editor session and has no GUI dependency (D-48).
    `hitsounds-rs` holds UI state only and calls `hs-session` directly.
  - OS-specific code goes only in `crates/hitsounds-rs/src/platform/` (D-163 to D-170).
    The one exception is `crates/hs-export/src/same_file.rs`: the export must ask the
    disk whether two names are one file (D-166), and `hs-export` can't call the app.
- Untouched `.osu` lines must round-trip byte for byte. Any parser change needs a
  round-trip test.
- Code ported from Mapping Tools (MIT) gets a header comment naming the source file and
  an entry in `THIRD_PARTY_NOTICES.md`.
- After any change to `Cargo.lock`, run `python tools/third-party-licenses.py` and commit
  `THIRD_PARTY_LICENSES.txt` with it (D-208). CI fails if it is out of date.
- Keep files findable by hand. Past about 1,000 lines, split a file by what it is for:
  `foo.rs` keeps the main types, `foo/<part>.rs` holds the parts, each with a `//!` line
  saying what it is for, and inline tests move to `foo/tests.rs`.
- Give the steps of a long function names of their own. Past about 150 lines, split it,
  unless it is a flat list or a `match` with short arms.
- Name a file after what the app calls the thing on screen, or what it does. Two files
  for different things don't share a name.
- Never commit copyrighted test material (mapsets, songs, skins, samples). Use synthetic
  fixtures.
- Never commit model weights or `.onnx` files (D-71).
- Never put paths from the user's machine (such as their keysound library) in docs or
  tests. The user supplies them.

## Commits

- Commit without being asked once a change is finished (tests and clippy pass), on the
  current branch. Never push, amend or rewrite history unless asked.
- Conventional Commits: `type(scope): summary`.
  - Types: `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `style`, `build`, `ci`,
    `chore`.
  - Scope (optional): the crate or area, such as `editor`, `hs-core`, `export`, `audio`.
  - Summary: imperative, lower case, no full stop, at most 72 characters. Example:
    `feat(editor): show hit volume values in a hover bubble`.
  - Body (optional): say why and cite decision IDs. Mark a breaking change with `!`,
    as in `feat!: ...`.
- One logical change per commit: code, tests and doc updates together.
- Stage only files you changed, by path. Never `git add -A` or `git add .`: the working
  tree often holds the user's own uncommitted work.
- If a file mixes your changes with the user's, stage only your hunks: write a patch of
  them, `git apply --cached <patch>`, then check `git diff --cached`. If your lines and
  theirs share a hunk, leave the file out and say so.

## Gotchas

- Files use LF line endings. A script that rewrites a file on Windows must write LF
  (in Python, `open(p, 'w', encoding='utf-8', newline='\n')`). Check for `\r\n` after
  any scripted rewrite.
- The QA hook files named by `HITSOUNDS_RS_QA_CAPTURE` and `HITSOUNDS_RS_QA_INPUT` must
  have no trailing newline (write them with `printf '%s'`, not `echo`). A newline in the
  capture path panics the app.
