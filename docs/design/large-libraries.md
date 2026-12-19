# Design: Large sample libraries (§24)

Index: [design.md](../design.md) · Decisions: [decisions/large-libraries.md](../decisions/large-libraries.md) · Checklist: [roadmap/large-libraries.md](../roadmap/large-libraries.md)

Status: **planned** (D-195 to D-198). Reviewed 2026-12-19 by a second model; its
findings are folded in.

## 24.1 Why

A tester's sample library holds more than 20,000 files, and they want the Browser to
show all of them. Today it can't:

- **The listing stops at 20,000 files per library folder** (`MAX_FILES`,
  `hs-session/src/library.rs`). The walk goes through the folders in alphabetical
  order, so the files past that point aren't a random sample. Whole packs later in the
  alphabet are missing, with only a *Showing the first 20000 files* line to say so.
- **The scan runs on the job worker**, which does one job at a time. While it walks
  the library, saving, auditioning and edits wait behind it. It runs again on every
  launch, and dropping or pasting files into the library (D-124) rescans every
  library folder before the drop finishes.
- **Search stops at 500 results** and doesn't say how many there were. In a big
  library, a search like *kick* always hits that limit.

Some things are fine already and stay as they are. Nothing in the library is copied
until a sample is used (D-45), and then only that sample, trimmed (D-180). Nothing is
decoded until it is auditioned. The list draws only its visible rows (`show_rows`), so
the number of rows doesn't slow down scrolling. **Memory and disk use don't grow with
the size of the library. Scan time and finding things do.**

### Measured (synthetic library, this project's dev machine, SSD, warm file cache)

| Files | Folders | Full walk | Stat every folder | Search one term (lowercasing every path) | Paths as plain text | Compact index (§24.4) |
|---|---|---|---|---|---|---|
| 20,000 | 441 | 65 ms | 12 ms | 1.3 ms | 1.16 MB | 174 KB |
| 100,000 | 2,201 | 357 ms | 63 ms | 7.9 ms | 5.8 MB | 873 KB |

The synthetic library has about 45 files per folder. A real one may have 5 to 15, and
also folders with no audio in them (MIDI, presets, artwork). The check then has more
folders to stat and takes longer, which §24.3's targets allow for. A cold cache (the
first scan after a reboot) wasn't measured and will be slower. Real file names are less
regular than the synthetic ones, so a real index will be somewhat larger than the one
measured here (§24.4 sets the budget).

## 24.2 What the mapper sees

### Everything is listed (D-195)

- **No file limit.** Every audio file (WAV, OGG, MP3, FLAC) under a library folder is
  listed. The *Showing the first N files* line is gone.
- **Scanning never blocks the app.** The library is scanned off the job worker. While a
  library folder's first scan runs, its row reads *Scanning… 12,340 files* with a
  **Stop** button, and its files appear once that folder has been read. The app stays
  fully usable the whole time. Stop keeps what was found, marked *Stopped at N files*,
  with a **Resume** link.
- **Opening is instant after the first scan.** Each library folder's saved listing
  (§24.4) is loaded when the app starts, not only when the Browser opens, so kit menus
  and Home setup see the kits at once. Each listing is then checked in the background.
  If anything changed, the new listing replaces it, and expanded folders, the selection
  and the scroll position stay where they were. While the check runs, the folder row
  shows a dim *Checking…*.
- **Rescan.** The Rescan button already in the Browser's header reads every library
  folder again from the start. It's always enabled now: it no longer needs the job
  worker to be free. A library folder's right-click menu has *Rescan this folder*, and
  the command palette has *Rescan library*. Rescan is for drives where a folder's
  modified time doesn't change when files are added (§24.4).
- **A whole drive or the home folder asks first.** *Add library folder* on a drive root
  asks *This is a whole drive. Scanning it lists every audio file on it, system sounds
  included, and can take minutes. Add it anyway?* On the home folder it asks *This is
  your whole home folder…* with the same choice. A drive root is a path with no parent,
  or on macOS a folder directly under `/Volumes`. This replaces the old limit's job of
  keeping such a folder from stalling the app.
- **What the scan skips:**
  - folders whose names start with `.`;
  - on Windows, folders that are both Hidden and System (`$Recycle.Bin`, `System
    Volume Information`), which never hold a mapper's samples and are where a
    whole-drive scan spends most of its time;
  - files and folders whose names aren't valid UTF-8 (possible on Linux, from archives
    made with other encodings). Today such a name is listed with replacement
    characters and can't be opened anyway.
- **Folders with no audio under them are hidden**, as they are today. An empty library
  folder still shows, with *0*.
- **Dropping or pasting files** into a library folder (D-124) updates only that
  folder. It doesn't rescan the whole library.

### Finding a sample (D-198)

- **Recent** is a section at the top of the Browser. It lists library samples and kits
  recently loaded onto a channel, in any project, newest first. It shows up to 8;
  *Show all* lists up to 30. It works like a folder: click to audition, double-click or
  drag to load. Only files under a current library folder are recorded, so samples
  chosen with *Choose file…* don't push library samples out. An entry that is no
  longer in the listing, or a kit folder that's no longer a kit, isn't shown; this is
  checked against the listing in memory, never the disk. Right-click: *Remove from
  Recent*, *Clear Recent*.
- **Favourites** is a section below Recent. Right-click any folder or sample and choose
  *Add to Favourites* (or *Remove from Favourites*). A favourite folder expands in place
  to its whole subtree, so a mapper's go-to pack is always one click away, however deep
  it is in the library. Its expanded folders are kept apart from the same folders in
  the tree below. Favourite rows show a star.
- **Recent and Favourites can be collapsed** by their headers, and the app remembers
  which are open. Both are hidden while a search is typed. Rows in different sections
  never share an egui ID, so focus, drags and the keyboard always act on the row the
  mapper is on.
- **Search in this folder.** Right-click a folder and choose *Search in this folder*,
  or select a folder and press Ctrl+F (Cmd+F on macOS). The search box then shows a
  chip, *in Kicks ✕*, and matches only files and kits under that folder. Clicking ✕,
  or pressing Backspace in an empty box, clears the chip. Ctrl+F with no folder
  selected just focuses the search box.
- **Every result is listed.** There is no 500 cap. The first row says how many matched
  (*1,240 matches*; the count includes kits). Kits are listed first, as now. Each
  result shows its name, then its folder path dimmed. When the dock is narrow, the
  middle of the path is cut (*Pack 012/…/Kicks*), never the name, and hovering shows
  the full path. A word with a `/` in it matches across the folder path and the name
  (*kicks/hard*), as it does today.
- **Show in folder.** On a search result, a Recent entry or a favourite, the
  right-click menu's *Show in folder* clears the search and selects the file in the
  tree, so the rest of its pack is right there (`Library::show_file`). *Show in
  Explorer* (*Finder*, *file manager*) opens its folder in the OS.
- **Counts on every folder.** Every folder row shows, dimmed and right-aligned, how
  many audio files are under it (subfolders included), not just the library folder.
- **Collapse all** is in the Browser's header. **Alt+click** (Option+click on macOS)
  on a folder row expands or collapses its whole subtree. The hint bar names both.
- **A library folder's right-click menu** adds *Rescan this folder* and *Remove from
  library* (the same as in Settings).

### Keyboard

The Browser's keyboard is extended. Today only Up and Down work, and they move between
samples only.

- **Folders can be selected.** Up and Down move through every row: folders, kits and
  samples. Selecting a sample auditions it, as now; selecting a folder doesn't.
- **Left and Right** collapse and expand the selected folder. On a sample, Left selects
  its folder. These keys are taken only while a Browser row or its search box has the
  focus, so everywhere else Left and Right still step the playhead (D-174).
- **Enter** loads the selected sample or kit into the selected channel, as
  double-click does, and toggles a selected folder.
- **The action bar follows the selection:** for a sample or kit it shows what it does
  now. For a folder it shows the file count and *Search in this folder*.

Unchanged: the tree and its natural order (*kick 2* before *kick 10*, with files and
subfolders sorted together by name, as now), auditions, kits (D-99, D-114) and how
they are found, drags onto channels, and drop and paste into folders (D-124).

## 24.3 Keeping the app fast (D-195, D-197)

**Targets.** With a library of **200,000 files**:

| What | Target |
|---|---|
| Browser open with a saved index | Under 100 ms before the listing shows |
| Background check of a saved index | Under 150 ms at about 50 files per folder, warm SSD; longer with more folders, but never blocking the app |
| A keystroke in search | Under 8 ms to filter and rebuild the rows |
| Expanding or collapsing a folder, Alt+click on a library folder | Under 8 ms |
| Memory for the listing | Under 40 bytes a file, plus names |
| Saved index on disk | Under 16 bytes a file on average (§24.4) |

### Who owns the listing

Today the job worker builds the listing and hands it out in its snapshot as
`state.library`. That's read by the Browser, the rail's channel menu, the inspector,
the piano roll, MIDI import and Home setup (`has_kits`). In the new design:

- **The app owns a scanner** and keeps the current listings
  (`Arc<Vec<LibraryFolder>>`). It passes them to every place that reads
  `state.library` today. `state.library` and `Job::ScanLibrary` are removed, and so is
  `Busy::ScanningLibrary` and its string.
- **The scanner is one coordinating thread**, the only one that changes a listing.
  Each root's walk or check runs on a short-lived thread of its own, so a slow or
  unplugged network share can't hold up a local SSD. When the app needs to repaint,
  the scanner asks for it.

| Message | What it does |
|---|---|
| `Load(roots)` | At startup: reads **every** root's saved index and sends them all to the app, then checks each root on its own thread |
| `Scan(root)` | A full walk. Sends a progress count about four times a second, and the listing when the root is done |
| `Refresh(folder)` | Re-reads one folder after a drop or paste (D-124). Updates **every** root the folder is under, since library folders can be nested, and runs kit detection again on them. Saves an index only for a root that is `Ready` |
| `Stop(root)` | Cancels a walk. Cancellation is checked between folders and every 256 entries within one, so a huge flat folder stops too |
| `Forget(root)` | The root was removed from the library: deletes its listing and its index |

**How the jobs connect.** *Add library folder* still opens the folder picker on the
worker. It no longer saves the folder straight away; it returns the picked path to the
app. The app asks first if the path is a drive root or the home folder, then runs a job
that saves the setting, then sends `Scan(root)`. Removing a library folder (from
Settings or the Browser) sends `Forget(root)`. A drop or paste still copies the files
on the worker. Its `Outcome::LibraryAdded` carries the folder, and the app sends
`Refresh(folder)`. The folder is matched to library folders with the same plain,
non-verbatim path form that `settings.rs` stores, because the worker canonicalizes it
(`\\?\C:\…` on Windows).

**Root states:** `Scanning(n)`, `Checking`, `Ready`, `Stopped(n)`, `Error`. Kit
detection runs on whatever is listed, a stopped listing included.

### The listing in memory (D-197)

The listing is a table of folders and files, with names packed into one string, not
one `String` path per file.

```text
LibraryFolder
  root, state, kits (by folder index)
  folders: Vec<Folder>   in depth-first order, the root first
    parent, first_child, next_sibling: u32
    subtree_end: u32      folders[i+1 .. subtree_end] are its descendants
    name, lower: Span
    files: Range<u32>     its own files
    total: u32            audio files beneath it
    modified: u64
  files:   Vec<File>     grouped by folder, in that same depth-first order
    folder: u32, name: Span, lower: Span
  names:   String        every folder and file name, back to back
  lower:   String        the names lowercased and NFC-normalized, with their own spans
```

- **A `Span` is a `u32` offset and a `u16` length.** `names` and `lower` need separate
  spans, because lowercasing can change a name's length in bytes (`İ` is 2 bytes and
  becomes 3; `ẞ` is 3 and becomes 2). `lower` is NFC-normalized with the
  `unicode-normalization` crate (as D-166 does), so a macOS name stored decomposed
  (NFD) still matches what the mapper types. The query is normalized the same way.
- **A subtree is a slice.** Files are grouped by folder in depth-first order, so the
  files under a folder run from its first file to the last file of
  `folders[subtree_end - 1]`. Scoped search, Alt+click, favourite folders and `total`
  are range work, with no tree walk.
- **Children are linked** (`first_child`, `next_sibling`), so expanding a folder
  touches only its children. Its direct subfolders and files are merged into one
  natural order as rows are built, with an allocation-free `natural_cmp(&str, &str)`.
  Today's `natural_key`, which allocates, is used only while sorting during the walk.
- A file costs about 16 bytes (folder, two spans, with alignment) plus its name twice.
  Today it costs a full relative path plus a 24-byte `String` header.

**Browser rows** are small enums of indexes: a folder, a file or a kit, by root and
index, with its section (tree, Recent or Favourites) for its egui ID. Notes (errors,
the count line) live in a side list, so a row stays at 12 bytes or less even when
200,000 results are listed. A path is built only for a row being drawn and for the
selection.

- **Expanded folders** are kept per listing as a bit set by folder index, plus a
  separate set for each favourite folder's subtree. When a listing is replaced, they
  are carried over by relative path once. `fill_rows` never builds a `PathBuf` per
  folder.
- **Kits** are keyed by folder index on the `LibraryFolder`, so the Browser no longer
  rebuilds its `kits` and `inner` maps on every rebuild.

### Search

Search keeps today's rule: every word typed must appear, ignoring case.

- A word without `/` can match the folder path or the file name. Each folder's
  lowercased path is checked once per keystroke, then only the words it doesn't
  already contain are checked against each name in `lower`, with no allocation.
- A word with `/` in it is checked against the folder path and the name joined, as
  today.
- **Narrowing:** the previous matches alone are filtered again only when every old word
  is contained in some new word and the scope hasn't changed. Anything else (a
  Backspace, an edit in the middle of a word, a new chip) searches from scratch.
- A scoped search walks only that folder's slice of files and kits.
- Kit detection (D-99, D-114) reads each folder's own names from the table. As today,
  a parent folder is a variant kit only if every subfolder **with audio** in it is a
  kit, so folders with `total == 0` are ignored.

## 24.4 The library index (D-196)

One small binary file for each library folder, so the Browser opens straight away and
the background check only re-reads what changed. It holds only what's needed to show
the listing and to tell when it's out of date. It stores no file sizes, no per-file
times, no audio data, and nothing that can be worked out from the rest (kits, counts,
lowercased names, sibling links).

**Where:** `<local app data>/library/<key>.idx`. The folder is passed in by the app
(`worker::local_folder()`, which honours `HITSOUNDS_RS_CONFIG_DIR`, so tests and QA
runs never touch the real one). `<key>` is the first 8 bytes of the SHA-256 of the
root's host key, written as 16 hex digits, the way `recovery.rs` names its files. The
host key has any trailing separator stripped, so `C:\Samples\` and `C:\Samples` are the
same index. The library itself is never written (D-45).

**Layout.** Integers are LEB128 varints unless a size is given. Names are UTF-8.

| Part | Contents |
|---|---|
| Header | `HSLX` (4 bytes), format version (1 byte, `1`), the root path as stored (length, bytes), the time this index was written (ns since 1970) |
| Folders | Count, then one record per folder in depth-first order, **the root first** (record 0: no parent, empty name). Each record holds its parent's index (lower than its own), its name front-coded against the parent's previous child (shared bytes, suffix length, suffix), its modified time (ns since 1970, or `0` when unknown), and its own file count |
| Files | For each folder in order, its files in natural order, each front-coded against the previous name in that folder (shared bytes, suffix length, suffix) |
| Trailer | CRC-32 of everything before it (4 bytes) |

**Front coding.** Sample packs name their files in runs (`PK012 Kick Hard 001.wav`,
`PK012 Kick Hard 002.wav`, …), so each name stores only what differs from the name
before it. That's how the measured index comes to about 9 bytes a file. The decoder
remembers each parent's last child to rebuild folder names.

**Every folder is stored**, including the root and folders with no audio in them.
That's the only way the check can notice a sample added to a folder that was empty
before, or a new pack dropped straight into the library folder. A folder record costs
about 15 to 25 bytes. In the synthetic library that came to under 1 byte a file; with
more folders it's still well inside the budget. A whole drive has far more folders,
which is one more reason §24.2 asks first.

**Budget:** under **16 bytes a file** on average, folders included. At 20,000 files
that's at most about 320 KB; at 200,000, about 3 MB. No compression: front coding
already gets most of what deflate would, and it keeps the index readable in one pass
with nothing extra to decode. If real indexes come in over budget, revisit this
(D-196).

**Walking.** A folder's modified time is read **before** its entries, so a file added
while it's being read leaves a newer time and is caught by the next check. The root is
read with `metadata`, which follows a link, so a library folder that is itself a link
works. Everything under it uses the entry's own type, as today (`symlink_metadata`), so
links and junctions inside are never followed and can't loop.

**Checking a saved index.** For every folder in the index, read its modified time (one
`stat` each; 12 ms for 441 folders, measured). NTFS, APFS and ext4 change a folder's
modified time when an entry is added, removed or renamed directly in it.

- **Unchanged:** nothing to do. **Except** when the stored time is `0`, or within 2
  seconds of the time the index was written: then the folder is read again anyway. A
  file can be added in the same clock tick as the scan read the folder (coarse
  timestamps on ext4 and FAT, 1 second on HFS+), and this catches it.
- **Changed:** read that folder again. New files and subfolders are added, gone ones
  removed. A new subfolder is walked in full. Names are compared **exactly**, so a
  case-only rename (`pack` to `Pack`) shows its new name.
- **Gone, or now a link:** the folder and everything under it drop out.
- **The root itself is gone or unreadable:** the row shows the error, as it does now.
  The index stays on disk, so a drive that's plugged back in opens straight away.

If anything changed, the index is written again, through a `tempfile::NamedTempFile`
in the same folder that is then persisted over the old one, as `recovery.rs` does. A
crash can't leave half an index, and two copies of the app never write the same
temporary file.

**Reading an index safely** (D-126, D-130). The CRC is checked before anything is
decoded, and no count is trusted beyond what the file's length allows. Each folder's
parent must come before it. Names must be non-empty and valid UTF-8, with no
separators, NUL or `..`, and fit their spans. A file that fails any of these, has the
wrong magic or version, or names a different root is thrown away, and the root is
scanned from scratch as on first use. No error is shown; it just takes the time of a
first scan.

**Known limit.** On FAT32 and exFAT drives, and on some network shares, a folder's
modified time doesn't reliably change when files are added. The check can then miss
new files until Rescan. The Browser doesn't try to detect these drives.

**Clean-up.** Removing a library folder deletes its index. At startup, `*.idx` files
that belong to no library folder are deleted (never temporary files, which may be
another copy of the app's write in progress).

## 24.5 Settings

Two new lists in `settings.json`, both of absolute paths:

| Key | Holds | Limit |
|---|---|---|
| `library_recent` | Library samples and kit folders loaded onto a channel, newest first; only paths under a library folder at the time | 30 |
| `library_favourites` | Favourite folders and samples, in the order they were added | None |

They're written when they change, as the other settings are. A path that isn't under a
current library folder is kept, but it isn't shown. Neither list is added to
`AppSettings::network_trust()` (D-127): removing a network library folder must still
take away that server's trust.

## 24.6 Settled in planning

| Question | Answer |
|---|---|
| List the whole library? | **Yes, every file; no limit** (user, 2026-12-19, for a tester whose library holds more than 20,000 samples). |
| A saved index ("a sort of database") on disk? | **Yes, but it must be efficient and must not waste space just to map the files** (user, 2026-12-19). Hence the compact format and the 16-bytes-a-file budget in §24.4. |
| What disk is the tester's library on? | **An SSD** (user, 2026-12-19). A cold scan is not the main problem; blocking the app and the 20,000 limit are. |
| A database engine (SQLite and the like)? | *Claude's call:* **no.** One small file per library folder, read and written whole, does the job. An engine would cost more on disk than the listing itself and add a dependency for nothing a front-coded file can't do. |
| Compress the index? | *Claude's call:* **no** (§24.4); front coding is enough. Revisit only if real indexes go over budget. |
| Show files while the first scan runs? | *Claude's call:* **a live count, and the listing when that library folder finishes.** A listing that keeps growing under the pointer is harder to use than a count that finishes in about a second on an SSD. |
| Keep a safety limit? | *Claude's call:* **no file limit; ask first for a whole drive or the home folder, and Stop is always there.** |
| Favourites: folders only, or samples too? | *Claude's call:* **both.** |
| Recent: how many? | *Claude's call:* **30**, across all projects, 8 shown until *Show all*; library files only. |
| Duplicate hiding? | *Claude's call:* **not now.** It would mean hashing every file, which is the cost this spec avoids. |
| Long paths on Windows? | *Claude's call:* **a separate follow-up.** The app has no `longPathAware` manifest, so a pack nested deeper than 260 characters is skipped by the walk today. Fixing it is app-wide, not specific to the Browser; it's listed in the checklist. |
