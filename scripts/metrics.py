#!/usr/bin/env python3
"""Numbers about how Forge is built, measured from the repository alone.

    python3 scripts/metrics.py [REPO] [REF]

Prints Markdown: the commit measured (REF, default HEAD) and its date, then
each figure. It reads git history, .asimov/roadmap/*.yaml and the validation
folders of REF's checkout, and nothing else: no network, no clock. The same
commit gives the same text. docs/METRICS.md says how each figure is counted
and what is not measured.
"""
import collections
import datetime
import pathlib
import re
import subprocess
import sys

LANES = ["engine", "release", "manual", "features", "architecture", "audit"]


def git(repo, *args):
    out = subprocess.run(
        ["git", "-C", str(repo), *args],
        check=True, capture_output=True, text=True,
    )
    return out.stdout


def lane_of(branch):
    """`claude/engine-foo-123` is the engine lane; any other branch is `other`."""
    first = branch.split("/")[-1].split("-")[0]
    return first if first in LANES else "other"


def merged_pull_requests(repo, ref):
    """(iso week, lane) of each pull request merged into ref's first parent line.

    A merge commit `Merge pull request #N from owner/branch` gets its lane
    from the branch; a squash commit `lane: title (#N)` from its title.
    """
    rows = []
    log = git(repo, "log", "--first-parent", "--format=%cI%x09%s", ref)
    for line in log.splitlines():
        date, _, subject = line.partition("\t")
        m = re.match(r"Merge pull request #\d+ from [^/\s]+/(\S+)", subject)
        if m:
            lane = lane_of(m.group(1))
        else:
            m = re.match(r"(\w+): .*\(#\d+\)$", subject)
            if not m:
                continue
            lane = m.group(1) if m.group(1) in LANES else "other"
        day = datetime.date.fromisoformat(date[:10])
        year, week, _ = day.isocalendar()
        rows.append((f"{year}-W{week:02d}", lane))
    return rows


def roadmap_items(text):
    """Each item of a roadmap: its section (`backlog` or `done`), kind and why."""
    items, section = [], None
    for line in text.splitlines():
        m = re.match(r"([a-z_]+):", line)
        if m:
            section = m.group(1)
            continue
        if re.match(r"  - id: ", line):
            items.append({"section": section, "kind": "", "why": ""})
        elif items and (m := re.match(r"    (kind|why): (.*)", line)):
            items[-1][m.group(1)] = m.group(2)
    return items


def roadmaps(repo, ref):
    names = git(repo, "ls-tree", "--name-only", ref, ".asimov/roadmap/").split()
    result = {}
    for name in sorted(names):
        lane = pathlib.PurePosixPath(name).stem
        result[lane] = roadmap_items(git(repo, "show", f"{ref}:{name}"))
    return result


def files_under(repo, ref, folder, suffix):
    names = git(repo, "ls-tree", "-r", "--name-only", ref, folder).split()
    return [n for n in names if n.endswith(suffix)]


def releases(repo):
    out = git(repo, "for-each-ref", "--sort=creatordate",
              "--format=%(refname:short)\t%(creatordate:short)", "refs/tags")
    return [tuple(line.split("\t")) for line in out.splitlines()]


def table(head, rows):
    lines = ["| " + " | ".join(head) + " |", "|" + "---|" * len(head)]
    lines += ["| " + " | ".join(str(c) for c in row) + " |" for row in rows]
    return "\n".join(lines)


def report(repo, ref="HEAD"):
    sha = git(repo, "rev-parse", ref).strip()
    day = git(repo, "log", "-1", "--format=%cs", ref).strip()
    out = [f"Measured at commit `{sha[:10]}` of {day}.", ""]

    prs = merged_pull_requests(repo, ref)
    lanes = LANES + ["other"]
    per = collections.Counter(prs)
    weeks = sorted({w for w, _ in prs})
    out += ["### Merged pull requests per week and lane", ""]
    out.append(table(["Week"] + lanes + ["All"],
                     [[w] + [per[(w, lane)] for lane in lanes]
                      + [sum(per[(w, lane)] for lane in lanes)] for w in weeks]))
    out += ["", f"{len(prs)} merged pull requests in all.", ""]

    maps = roadmaps(repo, ref)
    count = lambda lane, sec: sum(1 for i in maps[lane] if i["section"] == sec)
    out += ["### Roadmap items per lane", ""]
    out.append(table(["Lane", "Done", "In backlog"],
                     [[lane, count(lane, "done"), count(lane, "backlog")]
                      for lane in maps]))
    out.append("")

    every = [i for items in maps.values() for i in items]
    wrong = [i for i in every if "wrong answer" in i["kind"]]
    audit = [i for i in wrong if "audit lane" in i["why"]]
    fixed = lambda items: sum(1 for i in items if i["section"] == "done")
    out += ["### Wrong answers", "",
            table(["Items of the kind a wrong answer", "Filed", "Fixed (done)"],
                  [["found by the audit lane", len(audit), fixed(audit)],
                   ["all, whoever found them", len(wrong), fixed(wrong)]]), ""]

    gnumeric = files_under(repo, ref, "validation/gnumeric/tests", ".yaml")
    rtests = files_under(repo, ref, "validation/r", ".R")
    sweeps = files_under(repo, ref, "validation/sweep", ".py")
    out += ["### Checks against outside oracles", "",
            table(["Oracle", "Files"],
                  [["Gnumeric and LibreOffice specs (validation/gnumeric/tests)",
                    len(gnumeric)],
                   ["R scripts (validation/r)", len(rtests)],
                   ["Sweep scripts (validation/sweep)", len(sweeps)]]), ""]

    tags = releases(repo)
    out += ["### Releases", "", f"{len(tags)} tagged releases"
            + (f", from {tags[0][0]} ({tags[0][1]}) to {tags[-1][0]} "
               f"({tags[-1][1]})." if tags else "."), ""]
    out.append(table(["Release", "Date"], tags[-10:][::-1]))
    out += ["", "The last ten are shown.", ""]

    out += ["### Not measured yet", "",
            "- Weekly cost and token use: the repository does not hold them.",
            "- CI run counts: they need GitHub's API, and stay out until the "
            "release lane has checked them.", ""]
    return "\n".join(out)


if __name__ == "__main__":
    args = sys.argv[1:]
    print(report(pathlib.Path(args[0] if args else "."),
                 args[1] if len(args) > 1 else "HEAD"))
