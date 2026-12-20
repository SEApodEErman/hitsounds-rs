# Decisions: App icon and mascot (D-201)

Index: [decisions.md](../decisions.md)

| ID | Decision |
|---|---|
| D-201 | **The app icon is a mascot, not an abstract mark** (user, 2026-12-20: the three-bar icon was a placeholder; "something a bit more anime-esque" like the osu!ReqTrac mascot). A mint-haired chibi in graphite headphones with a teal eighth-note hair clip leans in from the lower left over a tilted row of step pads, two lit, on the graphite tile. It is drawn like the ReqTrac bot icon so the two read as siblings: flat fills, two solid capsule eyes, blush, no mouth, nose or outlines. It keeps the app's colours (D-60): base `#141415`, raised `#232325`, accent `#4DD6C8`, pale mint `#A0ECE4`, with a deeper teal `#22C3B4` for the clip alone, and no pink. It keeps the rule against osu!'s branding (§10.2): a rounded-square tile and badge, never a ring or hit circle, and short hair, not twin-tails, so it does not read as a known vocaloid. `assets/icon.svg` is the source, drawn by hand as about 30 shapes rather than auto-traced (an auto-trace left blotches where colours met); `icon.png` (256 px) and `icon.ico` (16 to 256 px) are rendered from it, and the macOS `.icns` comes from `icon.png` as before (D-168). The full emblem with the wordmark and the generated sources, with their prompts, live in `design/concepts/`. |
