#!/usr/bin/env python3
"""Writes THIRD_PARTY_LICENSES.txt: the licences of everything compiled into a release (D-208).

    python tools/third-party-licenses.py            write the file
    python tools/third-party-licenses.py --check    fail if the file is out of date (CI)

It lists every Rust crate linked into the Windows, macOS and Linux builds, with the
licence files the crate itself ships, word for word, so the authors' copyright lines
are kept. Crates that publish without a licence file get it from tools/licenses/, copied
from their repository at the commit they were published from. The same folder holds the
texts for the Rust standard library and the AppImage runtime.

Run it after any change to Cargo.lock. It needs only Python 3 and cargo. A crate with no
licence text stops it: add the upstream file to tools/licenses/ and name it in UPSTREAM.
"""

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "THIRD_PARTY_LICENSES.txt"
TEXTS = ROOT / "tools" / "licenses"
TARGETS = ["x86_64-pc-windows-msvc", "aarch64-apple-darwin", "x86_64-unknown-linux-gnu"]

# Crates published without their licence file: name pattern -> folder in tools/licenses/.
UPSTREAM = [
    (r"accesskit(_.*)?", "accesskit"),
    (r"atspi-proxies", "atspi"),
    (r"audio-core", "audio-core"),
    (r"clipboard-win", "clipboard-win"),
    (r"dasp_sample", "dasp"),
    (r"ecolor|eframe|egui|egui-winit|egui_glow|emath|epaint|epaint_default_fonts", "egui"),
    (r"fluent-langneg", "fluent-langneg"),
    (r"intl_pluralrules", "intl_pluralrules"),
    (r"midly", "midly"),
    # rust-dispatch has no licence file at all. objc2 grew out of its author's other
    # crates and carries his MIT notice.
    (r"block2|dispatch|dispatch2|objc-sys|objc2(-.*)?", "objc2"),
    (r"profiling", "profiling"),
    (r"rustysynth", "rustysynth"),
    (r"aotuv_lancer_vorbis_sys|ogg_next_sys|vorbis_rs", "vorbis-rs"),
]

# Shipped, but not a crate: (title, where it comes from, folder in tools/licenses/).
OTHER = [
    (
        "Rust standard library",
        "https://github.com/rust-lang/rust, part of every build",
        "rust-std",
    ),
    (
        "AppImage type 2 runtime (Linux AppImage only)",
        "https://github.com/AppImage/type2-runtime, release 20251108, with libfuse,\n"
        "    squashfuse, zstd, zlib, musl and mimalloc linked into it",
        "appimage-runtime",
    ),
]

LICENSE_FILE = re.compile(r"licen[sc]e|copying|copyright|notice|^(OFL|UFL)\b", re.I)
NOT_A_TEXT = re.compile(r"\.(rs|py|c|h|sh|html|json|toml|yml|yaml|xml)$", re.I)
# Fonts in epaint_default_fonts whose licence file is named after the font.
EXTRA_FILES = {"epaint_default_fonts": ["fonts/Hack-Regular.txt"]}
SKIPPED_FOLDERS = {"tests", "test", "examples", "benches", "target"}
# Files for the options not taken, in a crate offered under MIT or something else.
OTHER_OPTION = re.compile(r"apache|gpl|zlib|unlicense|cc0|bsd|boost|bsl|mit-?0", re.I)
PLACEHOLDER = re.compile(r"<year>|\[year\]|<copyright holders?>|<owner>|\[fullname\]", re.I)
MIT_GRANT = "permission is hereby granted, free of charge"


def cargo(*args):
    run = subprocess.run(
        ["cargo", *args], cwd=ROOT, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE
    )
    if run.returncode:
        sys.exit(f"cargo {args[0]} failed")
    return run.stdout.decode("utf-8")


def linked_crates():
    """The packages of every crates.io crate linked into a release, by name and version."""
    linked = set()
    for target in TARGETS:
        # `cargo tree` resolves features as the build does; `cargo metadata` adds crates
        # that no target links. Macros and build scripts are not in the program.
        tree = cargo(
            "tree", "--locked", "-p", "hitsounds-rs", "--target", target,
            "-e", "normal,no-proc-macro", "--prefix", "none", "-f", "{p}",
        )  # fmt: skip
        for line in tree.splitlines():
            if line.strip():
                name, version = line.split()[:2]
                linked.add((name, version.removeprefix("v")))
    metadata = json.loads(cargo("metadata", "--locked", "--format-version", "1"))
    packages = [
        p
        for p in metadata["packages"]
        if p["source"] and (p["name"], p["version"]) in linked
    ]
    return sorted(packages, key=lambda p: (p["name"].lower(), p["name"], p["version"]))


def read(path):
    data = path.read_bytes()
    try:
        text = data.decode("utf-8-sig")
    except UnicodeDecodeError:
        text = data.decode("cp1252")
    lines = text.replace("\r\n", "\n").replace("\f", "\n").split("\n")
    return "\n".join(line.rstrip() for line in lines).strip("\n")


def license_files(folder):
    found = []
    for path in sorted(folder.rglob("*"), key=lambda p: p.relative_to(folder).as_posix()):
        parts = path.relative_to(folder).parts
        if (
            path.is_file()
            and not SKIPPED_FOLDERS.intersection(parts[:-1])
            and LICENSE_FILE.search(path.name)
            and not NOT_A_TEXT.search(path.name)
        ):
            found.append(path)
    return found


def upstream_files(folder):
    # By name, not by Path: Windows compares paths without case, and CI runs on Linux.
    return sorted((p for p in (TEXTS / folder).iterdir() if p.is_file()), key=lambda p: p.name)


def texts_for(package):
    """The licence texts for one crate, and whether any came from tools/licenses/."""
    name = package["name"]
    folder = Path(package["manifest_path"]).parent
    files = license_files(folder)
    files += [folder / extra for extra in EXTRA_FILES.get(name, [])]
    upstream = [d for pattern, d in UPSTREAM if re.fullmatch(pattern, name)]
    if any(p.parent == folder for p in files):
        upstream = []  # the crate ships its own now
    for d in upstream:
        files += upstream_files(d)
    texts = [(p, read(p)) for p in files]

    license_ = package["license"] or ""
    options = re.split(r"\s+OR\s+|/", license_)
    if "MIT" in options and " AND " not in license_:
        ours = [(p, t) for p, t in texts if not OTHER_OPTION.search(p.name)]
        if any(MIT_GRANT in " ".join(t.split()).lower() for _, t in ours):
            texts = ours
    elif any("GPL" in option for option in options) and len(options) > 1:
        texts = [(p, t) for p, t in texts if not re.search("gpl", p.name, re.I)]
    return [t for _, t in texts], bool(upstream)


def build():
    texts = []  # (text, users) in order of first use
    index = {}

    def refer(text, user):
        if PLACEHOLDER.search(text[:600]):
            sys.exit(f"{user}: the licence text is an unfilled template")
        key = " ".join(text.split())
        if key not in index:
            index[key] = len(texts)
            texts.append((text, []))
        number = index[key]
        if user not in texts[number][1]:
            texts[number][1].append(user)
        return number + 1

    entries, missing, mozilla = [], [], []
    packages = linked_crates()
    for package in packages:
        user = f"{package['name']} {package['version']}"
        found, from_upstream = texts_for(package)
        if not found:
            missing.append(f"{user} ({package['license']}) {package['repository']}")
            continue
        numbers = sorted({refer(text, user) for text in found})
        entry = [user, f"    Licence: {package['license'] or 'see the text'}"]
        if from_upstream and package["authors"]:
            authors = [re.sub(r"\s*<[^>]*>", "", a) for a in package["authors"]]
            entry.append(f"    Authors: {', '.join(authors)}")
        if package["repository"]:
            entry.append(f"    Source:  {package['repository']}")
        entry.append(f"    Texts:   {', '.join(f'[{n}]' for n in numbers)}")
        entries.append("\n".join(entry))
        if "MPL-2.0" in (package["license"] or ""):
            mozilla.append(
                f"    https://crates.io/crates/{package['name']}/{package['version']}"
            )
    if missing:
        sys.exit(
            "No licence text for:\n  "
            + "\n  ".join(missing)
            + "\nAdd the upstream file to tools/licenses/ and name it in UPSTREAM."
        )

    others = []
    for title, source, folder in OTHER:
        files = upstream_files(folder)
        numbers = sorted({refer(read(p), title) for p in files})
        listed = ", ".join(f"[{n}]" for n in numbers)
        others.append(f"{title}\n    Source:  {source}\n    Texts:   {listed}")

    rule = "=" * 80
    out = [
        "THIRD-PARTY LICENCES\n\n"
        "The open-source software compiled into hitsounds-rs for Windows, macOS and Linux,\n"
        "with its licences and copyright notices. Each entry names its texts by number;\n"
        "the texts follow the list. Everything is used unchanged. Where a licence offers\n"
        "a choice that includes MIT, hitsounds-rs uses it under MIT, and it takes nothing\n"
        "under the GPL where another licence is offered.\n\n"
        "THIRD_PARTY_NOTICES.md covers ported code, fonts, icons and ONNX Runtime.\n\n"
        "Generated by tools/third-party-licenses.py. Do not edit.",
        f"{rule}\nRUST CRATES ({len(packages)})\n{rule}",
        *entries,
        f"{rule}\nOTHER SOFTWARE\n{rule}",
        *others,
    ]
    if mozilla:
        out += [
            f"{rule}\nSOURCE CODE UNDER THE MOZILLA PUBLIC LICENSE 2.0\n{rule}",
            "These crates are used unchanged. Their source code is available at:\n\n"
            + "\n".join(mozilla),
        ]
    out.append(f"{rule}\nLICENCE TEXTS\n{rule}")
    for number, (text, users) in enumerate(texts, 1):
        out.append(f"{'-' * 80}\n[{number}] Used by: {', '.join(users)}\n{'-' * 80}\n\n{text}")
    return "\n\n".join(out) + "\n", len(packages), len(texts)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--check", action="store_true", help="only compare, write nothing")
    check = parser.parse_args().check
    text, crates, count = build()
    if check:
        # A Windows checkout may have turned the committed file into CRLF.
        old = OUTPUT.read_bytes().replace(b"\r\n", b"\n") if OUTPUT.exists() else b""
        if old != text.encode("utf-8"):
            sys.exit(
                f"{OUTPUT.name} is out of date. Run python tools/third-party-licenses.py "
                "and commit the result."
            )
    else:
        OUTPUT.write_bytes(text.encode("utf-8"))
    print(f"{OUTPUT.name}: {crates} crates, {count} licence texts")


if __name__ == "__main__":
    main()
