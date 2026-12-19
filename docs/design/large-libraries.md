# Design: Large sample libraries (§24)

Index: [design.md](../design.md) · Decisions: [decisions/large-libraries.md](../decisions/large-libraries.md) · Checklist: [roadmap/large-libraries.md](../roadmap/large-libraries.md)

Status: **planned** (D-195 to D-198).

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

A cold cache (the first scan after a reboot) wasn't measured and will be slower. Real
file names are less regular than the synthetic ones, so a real index will be somewhat
larger than the one measured here (§24.4 sets the budget).

## 24.2 What the mapper sees

### Everything is listed (D-195)

- **No file limit.** Every audio file (WAV, OGG, MP3, FLAC) under a library folder is
  listed. The *Showing the first N files* line is gone.
- **Scanning never blocks the app.** The library is scanned on its own thread, not
  the job worker. While a library folder's first scan runs, its row reads
  *Scanning… 12,340 files* with a **Stop** button, and its files appear once that
  folder has been read. The app stays fully usable the whole time.
- **Opening is instant after the first scan.** The Browser shows the listing saved
  last time (§24.4) and checks it in the background. If anything changed, the new
  listing replaces it, and expanded folders, the selection and the scroll position
  stay where they were. While the check runs, the folder row shows a dim *Checking…*.
- **Rescan library** (in the Browser's folder menu and the command palette) reads
  every library folder again from the start. It's there for drives where a folder's
  modified time doesn't change when files are added (§24.4).
- **A whole drive or the home folder asks first.** *Add library folder* on a drive
  root or on the user's home folder asks *This is a whole drive. Scanning it lists
  every audio file on it, system sounds included, and can take minutes. Add it
  anyway?* This replaces the old limit's job of keeping such a folder from stalling
  the app.
- **Hidden folders are skipped:** folders whose names start with `.`, and on Windows
  folders that are both Hidden and System (`$Recycle.Bin`, `System Volume
  Information`). They never hold a mapper's samples, and they're where a whole-drive
  scan spends most of its time.
- **Dropping or pasting files** into a library folder (D-124) updates only that
  folder. It doesn't rescan the whole library.

### Finding a sample (D-198)

- **Recent** is a section at the top of the Browser. It lists the last 30 library
  samples and kits loaded onto a channel, in any project, newest first. It works like
  a folder: click to audition, double-click or drag to load. Files that no longer
  exist are left out.
- **Favourites** is a section below Recent. Right-click any folder or sample and
  choose *Add to Favourites* (or *Remove from Favourites*). A favourite folder
  expands in place to its whole subtree, so a mapper's go-to pack is always one click
  away, however deep it is in the library. Favourite rows show a star.
- **Search in this folder.** Right-click a folder and choose *Search in this folder*,
  or type while a folder is selected and press Ctrl+F. The search box then shows a
  chip, *in Kicks ✕*, and matches only files under that folder. Clicking ✕, or
  pressing Backspace in an empty box, clears the chip.
- **Every result is listed.** There is no 500 cap. The first row says how many
  matched (*1,240 matches*). Each result shows its folder path, dimmed, after its
  name, because a big library has a *kick 01.wav* in every pack.
- **Counts on every folder.** Every folder row shows, dimmed and right-aligned, how
  many audio files are under it (subfolders included), not just the library folder.
- **Collapse all** is in the Browser's header. Alt+click on a folder's arrow expands
  or collapses its whole subtree.

Unchanged: the tree and its natural order (*kick 2* before *kick 10*, and files and
subfolders sorted together by name, as now), the keyboard (Up and Down, Left and Right
to collapse and expand), auditions, kits (D-99) and their detection, drags onto
channels, and drop and paste into folders (D-124).

## 24.3 Keeping the app fast (D-195, D-197)

**Targets.** With a library of **200,000 files**:

| What | Target |
|---|---|
| Browser open with a saved index | Under 100 ms before the listing shows |
| Background check of a saved index | Under 150 ms on an SSD, never blocking the app |
| A keystroke in search | Under 8 ms to filter and rebuild the rows |
| Expanding or collapsing a folder | Under 8 ms |
| Memory for the listing | Under 40 bytes a file, plus names |
| Saved index on disk | Under 16 bytes a file on average (§24.4) |

**The scanner** (D-195) is a thread owned by the app. Every change to a listing goes
through it, so there is only one owner and no locking:

| Message | What it does |
|---|---|
| `Load(roots)` | Reads each root's saved index, sends it to the app, then checks it |
| `Scan(root)` | Full walk; sends a progress count about four times a second, and the listing when the root is done |
| `Refresh(folder)` | Re-reads one folder (after a drop or paste, D-124) and saves the index |
| `Stop(root)` | Cancels a walk at the next folder it reads; the files found so far stay listed, marked *Stopped at N files* with a **Resume** link |
| `Forget(root)` | The root was removed: deletes its index |

The walk sorts each folder's entries by the natural key as it reads them, so the
finished listing is already in the right order and needs no global sort. A stopped
walk doesn't save an index; Resume scans again.

The job worker's `Job::ScanLibrary` and `Busy::ScanningLibrary` go away. `AddFiles`
(D-124) copies the files on the worker as before, then sends `Refresh(folder)`.

**The listing in memory** (D-197) is a table of folders and files with names packed
into one string, not one `String` path per file:

```text
LibraryFolder
  root, state (Scanning n | Ready | Stopped n | Error), kits
  folders: Vec<Folder>   parent: u32, name: Span, files: Range<u32>,
                         total: u32 (audio files beneath), modified: u64
  files:   Vec<File>     folder: u32, name: Span
  names:   String        every folder and file name, back to back
  lower:   String        the same names, lowercased once, for search
```

`Span` is a `u32` offset and a `u16` length. A file then costs 10 bytes plus its name
twice (as written and lowercased), not a full relative path plus a 24-byte `String`
header. **Rows** in the Browser hold indexes into the listing (`Folder(root, folder)`,
`Sample(root, file)`), not `PathBuf`s. A path is built only for a row being drawn and
for the selection. That is what makes it safe to list every search result.

**Search** keeps today's rule: all the words typed must appear, ignoring case. A word
can match the folder path or the file name. Each folder's path is checked once per
keystroke, and then only the words its path doesn't already contain are checked
against each name in `lower`, with no allocation. When the new query only adds to the
old one (a longer word, or one more word), only the previous matches are filtered
again. A search inside a folder (§24.2) walks only that folder's subtree.

**Kits** (D-99) are detected from the folder table: a folder's own file names are its
stems, with no grouping of paths by their parent string. Detection runs when a root
finishes scanning or a check changes it, not while a scan is in progress.

## 24.4 The library index (D-196)

One small binary file for each library folder, so the Browser opens straight away and
the background check only re-reads what changed. It holds only what's needed to show
the listing and to tell when it's out of date. It stores no file sizes, no per-file
times, no audio data and nothing that can be worked out from the rest (kits, counts,
lowercased names, natural sort keys).

**Where:** `<local app data>/dev.hitsounds-rs.app/library/<key>.idx`. That's the
folder the app already uses for local data (`%LOCALAPPDATA%` on Windows,
`~/Library/Application Support` on macOS, `$XDG_DATA_HOME` on Linux). `<key>` is the
64-bit FNV-1a hash of the root's stored path key, the same case-folded key
`settings.rs` uses to tell library folders apart, written as 16 hex digits. The
library itself is never written (D-45).

**Layout.** Integers are LEB128 varints unless a size is given. Names are UTF-8.

| Part | Contents |
|---|---|
| Header | `HSLX` (4 bytes), format version (1 byte, `1`), the root path as stored (length, bytes), the time of the last full walk (seconds) |
| Folders | Count, then one record per folder in walk order, parents before their children: parent's index (the root is folder 0 and has no record), its name front-coded against the previous sibling (shared bytes, suffix length, suffix), its modified time (nanoseconds since 1970), its file count |
| Files | For each folder in order, its files in natural order, each front-coded against the previous name in that folder: shared bytes, suffix length, suffix |
| Trailer | CRC-32 of everything before it (4 bytes) |

**Front coding.** Sample packs name their files in runs (`PK012 Kick Hard 001.wav`,
`PK012 Kick Hard 002.wav`, …), so each name stores only what differs from the name
before it. That's how the measured index comes to about 9 bytes a file. The shared
count is in bytes; a name that doesn't decode as UTF-8 when rebuilt makes the index
invalid (see below).

**Every folder is stored**, including folders with no audio in them. That's the only
way the check can notice a sample added to a folder that was empty before. A folder
record costs about 15 to 25 bytes, and sample libraries have about one folder for
every 50 files (measured), so this adds well under 1 byte a file. A whole drive has far
more folders, which is one more reason §24.2 asks first.

**Budget:** under **16 bytes a file** on average, folders included. At 20,000 files
that's at most about 320 KB; at 200,000, about 3 MB. No compression: front coding
already gets most of what deflate would, and it keeps the index readable in one pass
with nothing extra to decode. If real indexes come in over budget, revisit this
(D-196).

**Checking a saved index.** For every folder in the index, read its modified time
(one `stat` each; 12 ms for 441 folders, measured). NTFS, APFS and ext4 change a
folder's modified time when an entry is added, removed or renamed directly in it.

- **Unchanged:** nothing to do.
- **Changed:** read that folder again. New files and subfolders are added, gone ones
  removed. A new subfolder is walked in full.
- **Gone:** the folder and everything under it drop out.
- **The root itself is gone or unreadable:** the row shows the error as it does now.
  The index stays on disk, so a drive that's plugged back in opens straight away.

If anything changed, the index is written again. Every write goes to `<key>.idx.tmp`
and is then renamed over the old file, so a crash can't leave half an index behind.

**When an index is thrown away:** wrong magic, an unknown version, a bad CRC, a root
path that doesn't match, or a name that doesn't decode. The root is then scanned from
scratch, as on first use. No error is shown; it just takes the time of a first scan.

**Known limit.** On FAT32 and exFAT drives, and on some network shares, a folder's
modified time doesn't reliably change when files are added. The check can then miss
new files until **Rescan library** is used. The Browser doesn't try to detect these
drives.

**Clean-up.** Removing a library folder deletes its index. At startup, index files
that belong to no library folder are deleted.

## 24.5 Settings

Two new lists in `settings.json`, both of absolute paths:

| Key | Holds | Limit |
|---|---|---|
| `library_recent` | Library samples and kit folders loaded onto a channel, newest first | 30 |
| `library_favourites` | Favourite folders and samples, in the order they were added | None |

They're written when they change, as the other settings are. A path that isn't under
a current library folder is kept, but it isn't shown.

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
| Recent: how many? | *Claude's call:* **30**, across all projects. |
| Duplicate hiding? | *Claude's call:* **not now.** It would mean hashing every file, which is the cost this spec avoids. |
