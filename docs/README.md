# hitsounds-rs documentation

**New to the code?** Start with the [code tour](code-tour.md): what happens when you click
something, and which file to open to change what.

**For coding agents:** read the compact index files first (`decisions.md`, `design.md`,
`roadmap.md`), then open **only** the topic file(s) relevant to your task instead of
loading unrelated specs. When adding a new feature, give it its own file under
`decisions/`, `design/` and `roadmap/`, and add one row to each index.

| Doc | What's in it |
|---|---|
| [decisions.md](decisions.md) | Index of every planning decision (`D-*`) and open questions (`OQ-*`), grouped by topic in [`decisions/`](decisions/) |
| [design.md](design.md) | Index of UI and feature specs (`§*`), one topic file per area in [`design/`](design/) |
| [roadmap.md](roadmap.md) | Active release status, planned milestones in [`roadmap/`](roadmap/), post-v1 backlog, and link to completed history ([`roadmap/archive.md`](roadmap/archive.md)) |
| [findings.md](findings.md) | How osu!stable hitsounds work, and how Mapping Tools does merging and copying (verified against its source; see top Contents table to read only the relevant §) |
| [code-tour.md](code-tour.md) | The way in for people: the path of one edit, which file to open for what, and the words in the code |
| [architecture.md](architecture.md) | Crates, data flow, export pipeline, audio engine, storage, testing |
| [methodology.md](methodology.md) | The hitsounds-rs workflow: channels, base layer, projection, overrides, hierarchy, export |
| [project-format.md](project-format.md) | The `project.json` schema with an example |
| [references.md](references.md) | osu! wiki, Ranking Criteria, Mapping Tools files, crates |
