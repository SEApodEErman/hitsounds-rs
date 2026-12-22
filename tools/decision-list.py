"""Writes docs/decisions/one-line.md: every decision in one line, newest first.

A decision starts with a sentence in bold that says what was decided. This takes that
sentence (or the first one of an old decision without it), so `D-206` in a comment can be
looked up without reading the whole decision. Run it after adding or changing a decision:

    python tools/decision-list.py            # write the list
    python tools/decision-list.py --check    # fail if the list is out of date
"""

import re
import sys
from pathlib import Path

FOLDER = Path(__file__).resolve().parents[1] / "docs" / "decisions"
OUT = FOLDER / "one-line.md"
LONGEST = 160

HEAD = """# Decisions, one line each

Made by `python tools/decision-list.py` from the files beside it. Don't edit it by hand.
Each ID links to the file with the whole decision and its reasons.

| ID | Decision |
|---|---|
"""


def sentence(text: str) -> tuple[str, str]:
    """The first sentence, not stopping inside brackets or at "e.g.", and what follows."""
    end = re.search(r"(?<!e\.g)(?<!i\.e)[.](?= |$)(?![^(]*\))", text)
    return (text[: end.start()], text[end.end() :].strip()) if end else (text, "")


def headline(text: str) -> str:
    text = re.sub(r"^\*\([^)]*\)\* ", "", text)
    plain = text.replace("**", "").replace("*", "")
    bold = re.match(r"\*\*(.+?)\*\*", text)
    line, rest = sentence(plain)
    if re.search(r"(?i)\b(superseded|replaced|revised) by D-", line) and rest:
        # Which decision took over, then what this one was about.
        line = f"({line}) {sentence(rest)[0]}"
    elif bold and len(bold[1]) >= 25:
        line = bold[1]
    line = line.strip().rstrip(".")
    if len(line) > LONGEST:
        line = line[:LONGEST].rsplit(" ", 1)[0] + " …"
    return line


def main() -> int:
    rows = []
    for path in FOLDER.glob("*.md"):
        if path == OUT:
            continue
        for line in path.read_text(encoding="utf-8").splitlines():
            found = re.match(r"\| (D-(\d+)(\w?)) \| (.*) \|$", line)
            if found:
                order = (int(found[2]), found[3])
                rows.append((order, f"| [{found[1]}]({path.name}) | {headline(found[4])} |"))
    rows.sort(reverse=True)
    text = HEAD + "\n".join(row for _, row in rows) + "\n"
    if "--check" in sys.argv:
        if OUT.exists() and OUT.read_text(encoding="utf-8") == text:
            return 0
        print(f"{OUT.name} is out of date: run python tools/decision-list.py")
        return 1
    OUT.write_text(text, encoding="utf-8", newline="\n")
    print(f"{len(rows)} decisions")
    return 0


if __name__ == "__main__":
    sys.exit(main())
