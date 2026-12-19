# ADR-099: Lanes Run with Less of the Maintainer's Hand

**Status:** Accepted (2026-12-19) by the maintainer, as proposed, on a voice call relayed by the coordinator. Nothing built: the steps are roadmap R-LANE-RESTART-BY-COORDINATOR, R-APPROVAL-CARDS-MEASURED, R-AUDIT-FIRED-BY-RELEASE and AU-AUDIT-FIRED-BY-RELEASE
**Date:** 2026-12-19
**For:** roadmap A-LANES-AUTOMATION-ADR. It builds on ADR-098 (a session's state lives in its pull request) and ADR-092 (the merge queue), and changes neither
**Written by:** Claude Opus 5.5 (architecture lane), from the Claude Code documentation read on 2026-12-19 (pages below), the descriptions of the session tools this session holds, the pull requests merged on `main` from 2026-12-10 to 2026-12-18, the roadmaps on `main`, and `docs/SESSIONS.md`

---

## Context

Forge is worked on by six lane sessions in Claude Code on the web, one engine coordinator that starts swarms of child sessions, and a coordinator the maintainer talks to by voice, which passes his words to the lanes by message. The method holds on quality: a test for every wrong answer, blind cases, checks that are never weakened. It is too manual. The maintainer asked on 2026-12-18 that less of it go through his hand: every clear, every change of model and effort, every approval card reaches his phone, and he is the bottleneck.

What the lanes did, measured from the pull requests merged from 2026-12-10 to 2026-12-18 (nine days):

| Lane | Merged | Days with a merge | Open items on `main` (2026-12-19) |
| --- | --- | --- | --- |
| engine | 48 | 8 of 9 | 80 |
| release | 29 | 7 of 9 | 19 |
| audit | 21 | 7 of 9 | 4 |
| features | 20 | 8 of 9 | 24 |
| manual | 19 | 7 of 9 | 18 |
| architecture | 19 | 7 of 9 | 8 |

The engine's swarms have run eleven child sessions; the measured ones cost $6 (Sonnet 5.5, medium effort) to $84 (Opus, high) each, at 247,000 to 722,000 tokens of context (`docs/SESSIONS.md`). A fresh session starts at 90,000 to 100,000 tokens for its tools and rules.

### Fixed by the maintainer, not open here

Decided 2026-12-18, and every automation below is bound by it: FP&A-grade quality; a test for every wrong answer; no check weakened. These stay his: releases and publishing; loosening a rule of Forge; Excel's answers, from his phone; GitHub's settings; spending beyond his weekly credit. He has not decided to give any agent GitHub admin rights.

### What the documentation says (read 2026-12-19)

The `claude-code-guide` agent read the pages and gave each fact its page; what this ADR rests on:

- **Agent teams** ([agent-teams](https://code.claude.com/docs/en/agent-teams)): experimental, off unless `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1`. A lead and teammates share a task list and mailboxes kept under `~/.claude/` on one machine; spawning needs an interactive session (not `-p`); teammates take the lead's permission mode, and their prompts come to the lead. Cloud sessions are not mentioned. The [costs](https://code.claude.com/docs/en/costs) page says a team uses about seven times the tokens of a session when teammates plan, and advises Sonnet for teammates and small teams.
- **Worktrees** ([worktrees](https://code.claude.com/docs/en/worktrees)): `claude --worktree`, `EnterWorktree` and a subagent's `isolation: worktree` give a session its own checkout on one machine. A cloud session already has its own container.
- **Scheduled tasks in the cloud** ([routines](https://code.claude.com/docs/en/routines), [scheduled-tasks](https://code.claude.com/docs/en/scheduled-tasks)): each firing starts a fresh cloud session; at most once an hour, 100 runs an hour for the account; a model and an effort chosen for each task; a run starts in auto mode, and a prompt it cannot pass waits on the task's page for a person. Runs count against the subscription's limits. `fire_trigger` fires one at once, with a note for that run.
- **Context** ([context-window](https://code.claude.com/docs/en/context-window)): compaction is automatic near the window's end; `/clear` and `/compact` are typed by a person. That a session clears or restarts itself, or sets its own model or effort, is not documented.
- **Model and effort of another session**: a subagent's definition sets `model:` and `effort:` ([sub-agents](https://code.claude.com/docs/en/sub-agents)). The `create_session` tool takes a `model` and an `effort` for the session it starts; by its own description, `effort` is refused where `create_session` is pre-approved, so setting it puts a card in front of the maintainer.
- **Permissions** ([permission-modes](https://code.claude.com/docs/en/permission-modes)): auto mode blocks force pushes, sending data out and destroying files; a cloud session has no bypass mode. A message from another session cannot approve anything ([cross-session-messaging](https://code.claude.com/docs/en/cross-session-messaging)), which `docs/SESSIONS.md` also found: a child's auto mode refuses an approval its coordinator relays.
- **Cost** ([costs](https://code.claude.com/docs/en/costs)): start with Opus for complex, multi-step work and use Sonnet for well-scoped tasks; keep `CLAUDE.md` short and move what is read now and then into skills.

## Decision

1. **The maintainer's list stays his, and no automation is given a way round it.** No step below holds GitHub admin rights, publishes, releases, answers for Excel, or answers an approval card. A message from the coordinator is never his approval (the documentation and auto mode agree). An automation that meets one of these stops and asks him, as a session does today.

2. **A lane session that reaches its limit hands on through its pull request, and the coordinator starts the next one.** Today the maintainer types `/clear` and pastes a handoff. Instead: the session finishes its item, writes its pull request's description (ADR-098, decision 7), and ends. The coordinator, at its next check (`list_sessions`, `get_session`: `context_usage`), starts a fresh session with `create_session`, titled as the lane's (`Forge 4: Architecture`), whose prompt is the lane, the pull request to continue, and the next item ids; and archives the old one once the new one has read the pull request. The documentation gives a session no way to clear itself, so a fresh session is the one route that needs no one typing. Roadmap R-LANE-RESTART-BY-COORDINATOR.

3. **Model and effort follow the batch, not the lane.** The rule of 2026-12-17 (one model and effort for a whole session, the highest of its batch) stays for a session, which cannot change its own. But a session started by the coordinator carries its batch's level in `create_session`: a batch of Sonnet 5.5 items runs at Sonnet, and the next batch of an Opus item starts a session at Opus. The coordinator groups a lane's items by their `model:` line. Setting `effort` asks the maintainer for a card, so the step is first measured (decision 6): if that card costs him more than it saves, the coordinator sets the model and leaves effort at the default for the model.

4. **Lanes stay six; manual and audit are fired after a release rather than idling.** The measure does not support merging lanes: every lane merged on seven or eight of the nine days. But much of the manual and audit lanes' work waits on a release (a page names only what the newest release has; the audit audits the released binary). After a release has merged, the release lane fires two scheduled tasks with `fire_trigger`: the audit of the new release (`validation/sweep/`, its findings filed in the owners' backlogs) and the manual's items held for that release. Each runs as a fresh session at the model and effort set on its task, ends after its batch, and changes only its lane's paths. A weekly firing of the audit, from its schedule, catches a week with no release. Roadmap R-AUDIT-FIRED-BY-RELEASE and AU-AUDIT-FIRED-BY-RELEASE.

5. **The approval cards are counted before any is removed.** Which cards reach the maintainer and why is not written down anywhere. For one week the coordinator counts them by cause from the lane sessions' transcripts (`list_events`): a refusal of auto mode, a tool that asks each time, a card that only he may answer. A cause that is routine and safe (a read-only `gh api`, a `cargo` command) goes into the allow list in `.claude/settings.json`, the release lane's; a cause on the list of decision 1 stays a card. Roadmap R-APPROVAL-CARDS-MEASURED.

6. **Each step is measured for a week before the next.** The measures, from `get_session` and the merged pull requests: the maintainer's messages and cards a day, the cost of the lanes in dollars a day (`usage.cost_usd`) and for each pull request merged, and the wrong answers the audit finds that reached a release. A step stays if his messages and cards fall and the cost for each merged pull request does not rise by more than a tenth; it is undone if a wrong answer reaches a release by its doing. The order is 5, 2, 3, 4: counting costs least and tells where the cards come from.

7. **What it costs in tokens.** A fresh session started by the coordinator costs what a cleared one does (90,000 to 100,000 tokens to start), so decision 2 saves the maintainer's hand and costs nothing more. The coordinator's checks cost a few thousand tokens each. Decision 3 should lower the cost, since the Sonnet batches stop running at Opus: swarm 4's Sonnet items cost $6, its Opus items $23 to $84. Decision 4 replaces idle sessions with fired ones of the same size. None of the rejected options below would cost less.

## Rejected, for now

- **Agent teams.** Experimental, kept on one machine's disk, started from an interactive session, with no word on cloud sessions, and about seven times the tokens. The engine's swarms already do what a team would (a lead, workers, messages) with `create_session` and `send_message` in the cloud, at a measured cost. Weighed again when the documentation says teams run in the cloud.
- **A worktree for each session.** Each cloud session has its own container and checkout; a worktree solves a problem of one machine. `docs/SESSIONS.md` keeps its use for reading another pull request's branch.
- **Merging lanes.** No lane is idle by the measure; a merged lane would read both roadmaps and own both sets of paths, which is more context for each session, not less.
- **A hook that writes the handoff** (`Stop`, `PreCompact`). That hooks run in cloud sessions is not documented, and a script can only copy the state; the pull request's description is the session's own account of it (ADR-098).
- **A session that runs every lane on a schedule.** The hourly minimum and the 100-runs cap allow it, but a session fired with nothing to do still pays its 90,000 tokens to start. Firing follows an event (a release), and the one schedule is the audit's weekly run.

## What is built, in order

1. R-APPROVAL-CARDS-MEASURED (release): the week's count of cards by cause, and the allow list it supports.
2. R-LANE-RESTART-BY-COORDINATOR (release): `docs/SESSIONS.md`'s Handing off and Working as a swarm say how the coordinator starts a lane's next session and at which model; the handoff skill says the session ends with its pull request written.
3. Decision 3 in `AGENTS.md`'s Proposing the next step (release, with step 2).
4. R-AUDIT-FIRED-BY-RELEASE (release) and AU-AUDIT-FIRED-BY-RELEASE (audit): the two scheduled tasks, their prompts written in the items, and `docs/MAINTAINING.md`'s After a release names the firing.

The maintainer accepted the ADR on 2026-12-19; each step waits for a week's measure of the one before it.

## Consequences

### Positive

- A clear and a change of model stop needing the maintainer's phone, and a card that only asks for something routine stops reaching it.
- Items written for Sonnet run at Sonnet, which the measured swarm costs put at about a quarter of Opus at high effort or less.
- The audit of a release starts when the release lands, not when a session is free.

### Negative

- The coordinator becomes a single point: if it stops checking, no lane restarts. Its own clear is still the maintainer's, by a handoff.
- Sessions started by `create_session` appear beside the lane sessions he opened on his phone; titles keep them apart, and archiving the old one keeps the list short.
- Setting effort through `create_session` may itself be a card (decision 3); the measure decides whether to keep setting it.
- A scheduled task's prompt is stored outside the repository: the items hold its text word for word, so it is not lost.
