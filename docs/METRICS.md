# How Forge is built, in numbers

Figures about how Forge is built, kept for the case study of what worked and what did not. Each one is measured from the repository alone by [`scripts/metrics.py`](../scripts/metrics.py): git history, the roadmaps in `.asimov/roadmap/`, `changelog.d/` and the validation folders. Run `python3 scripts/metrics.py . <commit>` and the same commit gives the same text; the figures below were printed that way. A figure the repository cannot show is listed under "Not measured yet" and is not estimated.

The posts in [posts/](posts/README.md) tell the story these figures sit beside.

Measured at commit `12854b815a` of 2026-12-13.

## Merged pull requests per week and lane

| Week | engine | release | manual | features | architecture | audit | other | All |
|---|---|---|---|---|---|---|---|---|
| 2025-W48 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 1 |
| 2026-W45 | 0 | 1 | 0 | 0 | 0 | 0 | 82 | 83 |
| 2026-W46 | 0 | 1 | 0 | 0 | 0 | 1 | 152 | 154 |
| 2026-W47 | 0 | 3 | 0 | 0 | 0 | 0 | 113 | 116 |
| 2026-W48 | 0 | 0 | 0 | 0 | 0 | 0 | 141 | 141 |
| 2026-W49 | 0 | 1 | 8 | 0 | 0 | 0 | 118 | 127 |
| 2026-W50 | 18 | 10 | 13 | 1 | 0 | 18 | 116 | 176 |

798 merged pull requests in all.

## Roadmap items per lane

| Lane | Done | In backlog |
|---|---|---|
| architecture | 88 | 6 |
| audit | 14 | 11 |
| engine | 113 | 71 |
| features | 71 | 25 |
| manual | 84 | 12 |
| release | 24 | 15 |

## Wrong answers

| Items of the kind a wrong answer | Filed | Fixed (done) |
|---|---|---|
| found by the audit lane | 28 | 23 |
| all, whoever found them | 41 | 30 |

## Checks against outside oracles

| Oracle | Files |
|---|---|
| Gnumeric and LibreOffice specs (validation/gnumeric/tests) | 78 |
| R scripts (validation/r) | 15 |
| Sweep scripts (validation/sweep) | 27 |

## Releases

70 tagged releases, from v10.0.0-alpha.1 (2025-12-29) to v10.0.0-rc.50 (2026-12-11).

| Release | Date |
|---|---|
| v10.0.0-rc.50 | 2026-12-11 |
| v10.0.0-rc.49 | 2026-12-10 |
| v10.0.0-rc.48 | 2026-12-10 |
| v10.0.0-rc.47 | 2026-12-09 |
| v10.0.0-rc.46 | 2026-12-09 |
| v10.0.0-rc.45 | 2026-12-08 |
| v10.0.0-rc.44 | 2026-12-08 |
| v10.0.0-rc.43 | 2026-12-07 |
| v10.0.0-rc.42 | 2026-12-05 |
| v10.0.0-rc.41 | 2026-12-05 |

The last ten are shown.

## Not measured yet

- Weekly cost and token use: the repository does not hold them.
- CI run counts: they need GitHub's API, and stay out until the release lane has checked them.


## How each figure is counted

- **Merged pull requests per week and lane.** Each commit on `main`'s first-parent line whose subject is `Merge pull request #N from owner/branch` is one pull request, or `lane: title (#N)` for a squash merge. The week is the ISO week of the commit's date (UTC). The lane is the branch name's first word after `claude/` when it is one of the six lanes (`engine`, `release`, `manual`, `features`, `architecture`, `audit`), and `other` otherwise: the lanes began in week 49, and a branch before then, or one named for its topic, is `other`.
- **Roadmap items per lane.** Items (`- id:`) under `done:` and under `backlog:` of each file in `.asimov/roadmap/`, as the commit has them.
- **Wrong answers.** Roadmap items whose `kind:` contains "wrong answer", in `done:` or in `backlog:`; those "found by the audit lane" have "audit lane" in their `why:`. Fixed is the item being under `done:` in the lane that owns it. An item is counted once, where it is filed: a wrong answer found on a function and filed in two lanes is two.
- **Checks against outside oracles.** Files, not cases: YAML specs under `validation/gnumeric/tests` (judged by Gnumeric or LibreOffice), R scripts under `validation/r`, and the Python scripts of `validation/sweep`. A file holds from one to hundreds of cases.
- **Releases.** Git tags, with the date of the commit each names.

## Limits

- **One maintainer, a hobby project.** There is one person and a set of agent sessions; the figures are those of a small project, not a team's.
- **Parts are still done by hand.** A session queues its own pull request once it is green, and the release lane decides when to release, without asking; the maintainer answers the questions the checks cannot (Excel's own answers come from his phone). The roadmaps are kept by the sessions that work from them.
- **Counts are not effort.** A pull request can be a typo or a rewrite; a roadmap item a line or a week. Compare figures with themselves over time, not with other projects.
- **The history is as written.** A lane's name in a branch is the session's own choice, and the roadmaps' `kind:` and `why:` are free text read by the script's rules above.
