## Before you report

- Check that you have the [latest version](https://github.com/SEApodEErman/hitsounds-rs/releases).
  **Help** > **About** shows yours.
- Look through the [[FAQ]] and the
  [open issues](https://github.com/SEApodEErman/hitsounds-rs/issues).

## What to send

[Open a bug report](https://github.com/SEApodEErman/hitsounds-rs/issues/new?template=bug_report.yml) with:

1. What happened, and what you expected.
2. The steps to make it happen again.
3. Your version and system, and on Windows whether you use the installer or the portable build.
4. `crash.log`, if the app crashed.

**Wrong sound in game?** Add the difficulty, the time (such as `01:23:456`), what you
placed and what osu! played. The **Compare .osu** text from Export helps too.

## Finding crash.log

Attach `crash.log`, and `crash.old.log` if there is one, from this folder:

- **Windows**: press **Win+R** and enter `%APPDATA%\dev.hitsounds-rs.app`.
- **macOS**: `~/Library/Application Support/dev.hitsounds-rs.app`
- **Linux**: `~/.config/dev.hitsounds-rs.app`

The log holds no project data, but file paths in it may show your user name. Edit them
out if you like.

## Don't attach songs or samples

Please don't upload maps, songs, skins or samples you don't own. Link the beatmap page
instead, or attach `project.json` from your `.hsproj` folder. It holds no audio, but its
paths may show your user name.

## Ideas

[Request a feature](https://github.com/SEApodEErman/hitsounds-rs/issues/new?template=feature_request.yml),
and say what problem it would solve for you.
