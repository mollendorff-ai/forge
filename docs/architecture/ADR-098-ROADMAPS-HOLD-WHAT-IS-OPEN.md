# ADR-098: A Roadmap Holds What Is Open, and a Session's State Lives in the Repository

**Status:** Accepted (2026-12-18) by the architecture lane, on the maintainer's call that the cost of reading roadmaps is a cost in his limits; the maintainer may revise it. Not built: roadmap A-ROADMAP-DONE-LOG-MOVE and R-ROADMAP-DONE-LOG
**Date:** 2026-12-18
**For:** roadmap A-ROADMAP-DONE-LOG. It extends ADR-092 (a file for each roadmap item, which waits for asimov) and changes none of its decisions
**Written by:** Claude Sonnet 5.5 (architecture lane), from the sizes of the roadmaps on `main` (2026-12-18), `validation/repo/src/lanes.rs` and `risks.rs`, and `docs/SESSIONS.md`

---

## Context

The six roadmaps are 1.23 MB, and about 1.0 MB of it is `done:`: engine 445 KB (done 337 KB), manual 230 KB (206 KB), features 212 KB (180 KB), architecture 135 KB (133 KB), audit 128 KB (106 KB), release 79 KB (53 KB). A session is told to read an item by its id, never a whole roadmap, but a session that reads one whole pays about 96,000 tokens for `engine.yaml` and every later step pays for them again. `CLAUDE.md` also loads `AGENTS.md` and `docs/SESSIONS.md` (32 KB) into every session before its first word, whether it audits, releases or writes a guide.

The second cost is context lost at a clear. A handoff is written by the session that is leaving, at the moment it is longest and most tired, and read once. What it forgets is gone: a decision made aloud, a finding not yet filed, a branch not yet pushed.

## Decision

1. **A roadmap holds what is open.** `backlog:` and `current:` stay in `.asimov/roadmap/<lane>.yaml`, the file asimov reads. `done:` there holds only the items finished since the last release.
2. **A done item moves to the lane's log, `.asimov/done/<lane>.yaml`, at each release, by the release lane, for every lane in the one release pull request.** The item moves word for word, its `built:` line included: nothing is rewritten and nothing is lost, and one writer means no two pull requests conflict in a log. A script, `scripts/roadmap-archive.py`, does the move; a lane's first move (its whole `done:` list, once) is its own item.
3. **The log is not read.** A session never opens `.asimov/done/` or a roadmap's `done:` whole: it finds an item by id (`git grep -n 'id: <ID>' .asimov`), which looks in every file. The checks read the logs: `lanes.rs` counts an id once across roadmaps and logs, and `risks.rs` finds a done item in a log. Asimov reads `current`, `previous` and `backlog` and does not read `done:`, so it needs no change.
4. **The log is not the changelog.** `CHANGELOG.md` is for users and is built from `changelog.d/` by scriv; a log is the lane's own record (what was measured, what was rejected). A release does not roll the logs into `CHANGELOG.md`, which would put a lane's working notes in front of users.
5. **A session reads at its start**, in this order: the handoff if it has one, the lane's open pull requests (the state, below), `AGENTS.md`, and the items it takes, by id. **It never reads**: a roadmap whole, a `done:` list or a log, `CHANGELOG.md`, `docs/SESSIONS-CI.md` before a check fails. `scripts/roadmap-ids.sh <lane>` prints the ids, titles and models of the open items (a few KB) so that no session needs to read a roadmap to choose.
6. **An open item's `progress:` keeps its last step.** Older steps are in git (`git log -S`), and the lane trims them when it adds a step.
7. **A session's state lives in its pull request, not only in a handoff.** A session opens its draft pull request before its first edit (SESSIONS.md already asks for it early), and keeps its description to four headings, updated at each push: _State_ (branch, CI, what is done), _Next_ (the item ids, in order), _Not on main_ (work half done, by file), _Decided_ (what the maintainer said in this session, with the date). A session with no handoff finds its lane's state in the open pull requests and `git log`. A finding is filed in the backlog of the lane that owns it the turn it is made, and a decision of the maintainer goes into the file it governs (`AGENTS.md`, `SESSIONS.md` or the item) the same turn, dated, never only in the conversation. The `handoff` skill says so, and a handoff becomes a pointer: the pull request to continue, and the one model and effort.

## Consequences

### Positive

- A roadmap read whole is about 30% of today's size at once and falls to what is open; the `done:` lists leave the reading path without leaving the repository.
- A session that is cleared with a thin handoff, or none, loses nothing that was written down as above.
- No format changes for asimov, and ADR-092's file for each item still has its place when asimov reads a folder.

### Negative

- An item finished since the last release is in the roadmap and one finished before it is in a log: `git grep` finds either, a person must know there are two places.
- `lanes.rs` and `risks.rs` change, with their tests, to read the logs.
- Two pull requests that each move an item to `done:` still conflict between releases (`SESSIONS.md` has the resolution); only a file for each item ends that.

## Alternatives

- **A changelog for each lane, rolled up into `CHANGELOG.md` at a release.** It mixes a lane's working record with what users read, and `CHANGELOG.md` is already 607 KB. The logs stay beside the roadmaps and the changelog stays the user's.
- **Delete done items, git being the history.** Cheapest, but a `built:` line holds measures (the speed-ups of E-MONTE-CARLO-SPEED) that an ADR cites by id, and `git log -S` over a roadmap is a search no session would think of.
- **Move an item the day it is done, by its lane.** Each move would conflict with the other lanes' backlog appends in the same file, the conflict ADR-092 set out to end.
- **A cursor in `current:` of the roadmap.** Several sessions of one lane write it at once, which is the conflict again; a pull request's description has one writer.
- **Trust the handoff alone.** It is the state of one session at its worst moment.
