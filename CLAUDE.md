# hitsounds-rs: notes for Claude

- **The app is an egui app for Windows, macOS and Linux** (`crates/hitsounds-rs`, D-48
  to D-65; the port is D-163 to D-170, with OS code only in `src/platform/`). Docs are
  split by topic behind compact index files (`docs/design.md`, `docs/decisions.md`,
  `docs/roadmap.md`) so you only read the area you are changing. Before UI work, check
  `docs/design.md` and read the relevant `docs/design/<topic>.md` (start at
  `docs/design/handoff.md` for general workspace context) and `docs/roadmap.md`. The bar
  is flagship polish (D-55).
- **Feature specs live in `docs/design/<topic>.md`** (e.g. `keysounds.md` for issue #2,
  D-96 to D-110; `hitsound-import.md`; `custom-sliders.md`; `localization.md`). Read the
  relevant spec before working on that feature; each ends with a *Settled in planning*
  table of things the user already decided — don't ask again. Never put paths from the
  user's machine (such as their keysound library) in docs or tests; the user supplies them.
- A DAW-style osu!stable hitsounding tool. Check `docs/decisions.md` (and open only the
  relevant `docs/decisions/<topic>.md`, or grep `D-xx` in `docs/decisions/`) before
  changing behaviour, and cite decision IDs (`D-09`) in code comments where a rule comes
  from one. Add new features as separate files under `docs/decisions/`, `docs/design/`
  and `docs/roadmap/` with one row in each index.
- osu! semantics live in `docs/findings.md` (see its top Contents line to jump to the
  relevant §). If you change a rule, update findings and mark anything not verified in
  game as **unverified**.
- Keep `osu-format` and `hs-core` pure (no audio, no GUI, no I/O beyond explicit
  load/save). `hs-separate` (drum separation, D-70 to D-73) is pure the same way: audio
  in, drums out, loading only ONNX Runtime and the model from given paths. Never commit
  model weights or `.onnx` files (D-71). `hs-session` holds the editor session with no GUI dependency (D-48);
  `hitsounds-rs` holds UI state only and calls it directly.
- Untouched `.osu` lines must round-trip byte-for-byte. Add a round-trip test for any
  parser change.
- Code ported from Mapping Tools (MIT) gets a header comment naming the source file,
  plus an entry in `THIRD_PARTY_NOTICES.md`.
- Never add copyrighted test material (mapsets, songs, skins, samples). Use synthetic
  fixtures.
- Commands: `cargo run -p hitsounds-rs` (run `tools/fetch-onnxruntime.ps1` on Windows
  or `tools/fetch-onnxruntime.sh` on macOS and Linux once, so drum separation has its
  runtime, D-74, D-168),
  `cargo test --workspace`, `cargo clippy --workspace --all-targets`.

## Commits

- **Commit without being asked** once a change is finished and verified
  (`cargo test --workspace` and clippy pass). Commit on the current branch. Never push,
  amend, or rewrite history unless asked.
- **Use Conventional Commits:** `type(scope): summary`.
  - **Types:** `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `style`, `build`, `ci`,
    `chore`.
  - **Scope** (optional): the crate or area, such as `editor`, `hs-core`, `export` or
    `audio`.
  - **Summary:** imperative and lower case, no full stop, at most 72 characters.
    Example: `feat(editor): show hit volume values in a hover bubble`.
  - **Body** (optional): say why, and cite decision IDs (`D-93`). Mark a breaking change
    with `!` after the type, as in `feat!: ...`.
- **One logical change per commit.** The code, its tests and its doc updates go
  together.
- **Stage only the files you changed, by path** (`git add <paths>`). Never use
  `git add -A` or `git add .`: the working tree often holds the user's own uncommitted
  work.
- **When a file mixes your changes with the user's,** stage only your hunks. Interactive
  `git add -p` can't be answered here, so write a patch of just your hunks to the
  scratchpad, then run `git apply --cached <patch>` and check `git diff --cached`. If
  your lines and the user's fall in the same hunk, leave that file out and say so.
- **Long commit messages:** write them to a scratchpad file and use `git commit -F`,
  not an inline heredoc (see below).

## Editing files on this machine (Windows)

- **Files are LF.** Python's text mode on Windows writes CRLF, so a Python script that
  rewrites a file must use `open(p, 'w', encoding='utf-8', newline='\n')`. Prefer the
  Edit tool, which keeps line endings. After any scripted rewrite, check that the file
  has no `\r\n`.
- **No inline heredoc scripts in the Bash tool.** `python - <<'EOF' ... EOF` with a long
  body fails with "unexpected EOF while looking for matching `''", and so do one-liners
  that mix `$(...)` with `$'\r'`. Write the script to the scratchpad with the Write tool,
  then run `python <path>`. Use PowerShell for byte-level checks such as counting CRLF.
- **Don't run `cargo fmt` on a whole crate.** The tree is not rustfmt-clean, so it
  reformats files you never touched. Format only the files you changed:
  `rustfmt --edition 2024 <files>`. rustfmt also formats the out-of-line modules a
  `mod.rs` declares, so after formatting `editor/mod.rs` check `git status` and restore
  any submodule you didn't change.
- **QA hook files take no trailing newline.** Write `HITSOUNDS_RS_QA_CAPTURE` and
  `HITSOUNDS_RS_QA_INPUT` with `printf '%s'`, not `echo`; a newline in the capture path
  panics the app.
