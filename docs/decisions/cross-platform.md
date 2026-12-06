# Decisions: macOS and Linux (D-163 to D-168)

Index: [decisions.md](../decisions.md) · Spec: [design/cross-platform.md](../design/cross-platform.md) · Checklist: [roadmap/cross-platform.md](../roadmap/cross-platform.md)

## Planning the macOS and Linux port (2026-12-06)

The full spec is design.md §17. These are planned and not built yet. OQ-14 to OQ-17
in [decisions.md](../decisions.md) are still open and decide the parts left out here:
the Linux window frame, signing and packaging, and how updates work.

| ID | Decision |
|---|---|
| D-163 | **The app runs on Windows, macOS and Linux** (user, 2026-12-06). This replaces D-58. Windows stays the reference platform: its behaviour and its polish (D-46, D-57) do not change, and the other two get native behaviour where it differs. The bar is still flagship polish (D-55) on each OS. |
| D-164 | **One platform layer in `hitsounds-rs`** (planned, 2026-12-06). `chrome.rs` becomes `platform/` with `windows.rs`, `macos.rs` and `linux.rs` behind one set of functions (window frame, file paste, dialog owner, cursor point, reduce motion, reveal in the file manager, open URL, process lookup, local time, UI locale). The Win32 code moves unchanged. On macOS the top bar sits in a full-size content view and keeps the native traffic lights. The Linux frame waits on OQ-14. Platform code stays out of the pure crates (D-48). |
| D-165 | **Paths in project files are Windows-style on every OS** (planned, 2026-12-06). A path a project stores treats both `\` and `/` as separators, and the name rules of D-126 and D-127 (`hs-core::paths`) are Windows rules on every OS, so a project made on any OS opens on any other, Windows included. Keys for paths on the host disk fold case only on Windows. Keys for paths that `osu!.db` stores stay lowercase with `\`, because osu! writes them that way even under Wine. |
| D-166 | **osu! file names resolve ignoring case** (planned, 2026-12-06). `AudioFilename`, mapset samples and skin samples (any case, any of `.wav`/`.ogg`/`.mp3`) are matched ignoring case on every OS, as osu! does on Windows and under Wine. An exact match wins when two files differ only in case. Hitsound import already works this way (`hs-core::import::source`). |
| D-167 | **osu!stable under Wine is found like a Windows install** (planned, 2026-12-06). On macOS and Linux, Songs and Skins detection looks in the usual Wine prefixes, and converts the Windows paths in `osu!.<user>.cfg` (`Z:\…`, `C:\…`) to host paths through the prefix's `dosdevices/`. Choosing the folder by hand stays the fallback (D-82). The prefix locations are **unverified** until checked on real installs. |
| D-168 | **ONNX Runtime ships per OS and loads by full path** (planned, 2026-12-06). `onnxruntime.dll`, `libonnxruntime.so` or `libonnxruntime.dylib` sits next to the app (in `Contents/Frameworks/` of the macOS bundle) and is always loaded by full path, which carries D-132 to the other OSes. The drums-model script of D-121 and D-133 gets a POSIX version, with hash-locked requirements for each platform. |
