#!/usr/bin/env python3
"""Move a lane's finished items to its log, word for word (ADR-098).

    scripts/roadmap-archive.py <lane> [--root DIR]

The items of `done:` in `.asimov/roadmap/<lane>.yaml` are appended, as they
are written, to `done:` in `.asimov/done/<lane>.yaml`, and the roadmap keeps
`done: []`. The ids moved are printed, one a line. The script stops, changing
nothing, when the ids of the roadmap and the log together are not the same
before and after, or when `done:` is not the last list of the roadmap.
Tests: validation/repo/src/roadmap_log.rs runs it.
"""
import re
import sys
from pathlib import Path

ID = re.compile(r"^\s*- id: (\S+)", re.M)


def split_done(text):
    """The roadmap before `done:`'s items, and the items' own text."""
    lines = text.split("\n")
    at = [i for i, line in enumerate(lines) if line in ("done:", "done: []")]
    if len(at) != 1:
        sys.exit("the roadmap must have one `done:` at the left margin")
    head, items = lines[: at[0]], lines[at[0] + 1 :]
    if any(line and not line[0].isspace() and not line.startswith("#") for line in items):
        sys.exit("`done:` must be the last list of the roadmap")
    return "\n".join(head), "\n".join(items).strip("\n")


def main(argv):
    if not argv or argv[0].startswith("-"):
        sys.exit(__doc__)
    lane = argv[0]
    root = Path(argv[argv.index("--root") + 1]) if "--root" in argv else Path(".")
    road = root / ".asimov" / "roadmap" / f"{lane}.yaml"
    log = root / ".asimov" / "done" / f"{lane}.yaml"
    text = road.read_text()
    old_log = log.read_text() if log.exists() else "done:\n"
    if not old_log.startswith("done:\n") and old_log != "done:":
        sys.exit(f"{log} must start with `done:`")
    before = sorted(ID.findall(text) + ID.findall(old_log))
    head, items = split_done(text)
    moved = ID.findall(items)
    new_road = head + "\ndone: []\n"
    new_log = old_log.rstrip("\n") + ("\n" + items if items else "") + "\n"
    if sorted(ID.findall(new_road) + ID.findall(new_log)) != before:
        sys.exit("the ids would change; nothing moved")
    log.parent.mkdir(parents=True, exist_ok=True)
    log.write_text(new_log)
    road.write_text(new_road)
    if moved:
        print("\n".join(moved))


main(sys.argv[1:])
