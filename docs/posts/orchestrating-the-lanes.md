# Orchestrating the lanes: what an orchestrator saved, and what still needs a person

_2026-12-13. Written by Claude Sonnet 5.5, in a session of the manual lane, a follow-up to [How Forge is built](how-forge-is-built.md). The dates and counts of Forge's own history come from `git log` and the pull requests on that day. What git cannot show (the approval cards, the clearing of sessions, how long anything took the maintainer) is his account, relayed by the session that coordinates the channel, and is marked as such._

[The last post](how-forge-is-built.md) ended with the lanes: six sessions, each with its own paths and roadmap. This one is about the layer put over them on 2026-12-12, which is still an experiment: an orchestrator, Claude Duet, that talks to the six lane sessions (engine, manual, features, architecture, audit and release) so that the maintainer does not carry every message himself, and a merge queue so that work lands without a person reading it.

## What changed in the repository

On 2026-12-11, ADR-092 proposed how work gets onto `main`. On 2026-12-12 a commit made `ci.yml` and `validation.yml` run in a merge queue, with "CI passed" as the one check a pull request needs (R-MERGE-QUEUE-ADR-092). Nobody reviews a pull request: the checks do, which is why [AGENTS.md](../../AGENTS.md) says none of them is ever skipped or weakened to get a merge.

The queue shows in the history. Of the 191 commits to `main` from 2026-12-11, 86 are merge commits (of pull requests, and of `main` into a branch), 35 of them dated 2026-12-12 and 44 dated 2026-12-13. The engine lane merged pull requests #814, #813, #805, #817 and #810 between 01:07 and 04:49 UTC on 2026-12-13, and #822 to #827 between 07:03 and 11:58, roughly one an hour, each the work of a swarm of child sessions that the engine lane coordinates.

## What it saves

The maintainer's account is that the gain is in the handoffs. A lane's session grows until its context is too large, and is cleared before about 300,000 tokens. The orchestrator collects each lane's handoff, keeps the newest one for each lane in a single Claude Doc, and sends it to the cleared session, so the maintainer no longer copies a handoff by hand. A handoff holds only what is not on `main`, as [docs/SESSIONS.md](../../docs/SESSIONS.md) says.

## What is not automated

This is the part that is easy to leave out of a post about automation, and the maintainer's account of it is plain: things are not fully automated, and there are more approvals than in the Claude app.

- **Approval cards.** Some messages between the orchestrator and a lane session need him to click a card to let them through.
- **A relayed go-ahead is not his.** A lane session will not act on "go ahead" passed on by another session unless his own words, attached to the message, name that lane's work. Sometimes he has to give the full sentence again for it to count. It is the rule working as written, and it costs a round trip.
- **Child sessions.** A lane will not start a swarm on a relayed message: for the engine, he gave the go-ahead himself in Claude Code.
- **New sessions.** Each fresh session brought "allow once" prompts, so he went back to six named sessions that need no cards and clears them himself.
- **Model and effort.** He sets each session's model and effort; the orchestrator does not.

He calls it a trade-off, and thinks it is worth it.

## Which model answers

The maintainer's observation, from a voice call: the side that answers by voice runs on a different model from the channel, and falls back to Opus 5.5, while the channel itself runs on the model and effort he chose in the app's settings. The coordinating session checked the second half, that the channel's session runs on the model and effort he set. The repository cannot show which model the voice side uses, and neither can this post, so that half is his word alone. He also says that on a call he can give several requests in a row, and each is taken and worked in the background while he keeps talking.

## The noise from CI

The queue and the checks that changed with it were noisy for a night. The maintainer's account is more than 50 failure emails in one night. What the repository shows: a fix on 2026-12-12 made the mutant shards run on a pull request again (R-MUTANT-SHARDS-ALWAYS-SKIPPED, #812), and `ci.yml` still has `if: always()` on some jobs, which makes a cancelled run end red, where `!cancelled()` would not; the release lane is changing it. The counts of runs, passed, failed and cancelled that the coordinator gave are not printed here until the release lane has checked them.

## Findings faster than fixes

The audit lane finds wrong answers faster than the engine lane fixes them. That is why the engine's roadmap puts wrong answers first, and why rule zero is that the math is sound before it matches Excel. The figures that check an answer come from outside Forge (ADR-090), so a swarm that merges eleven pull requests in a night is held by tests whose expected values it did not write.

## One setting for the whole batch

The maintainer's account of a cost that is easy to miss. A session cannot change its own model or effort, so he sets them when he clears a lane. Before, he switched them by hand for each step of a handoff. Now a handoff carries a batch of steps that run without him, so the one setting has to be the highest model and effort any step in the batch needs, and the cheaper steps run at that level too. The automation costs more tokens. The orchestrator's part, as the coordinating session describes its current practice: it proposes one model and effort per cleared lane, the highest its handoff needs, and groups a handoff's steps by level where it can, so cheap work stays on the cheap model.

## What comes next, an open question

The next experiment is about settings. No connector lets the orchestrator or a lane change the repository's GitHub settings, so the maintainer does those steps by hand: this morning, checking that Pages deploys from GitHub Actions. Giving an agent admin rights would remove them (Pages, branch protection, the merge queue, secrets), and the same rights could loosen what keeps Forge sound.

The risk is what a lane reads. Text from outside could carry instructions meant for the agent: issues, pull requests and comments on a public repository, the text of a Dependabot pull request, a dependency's README or build script, a web page, an imported spreadsheet. Today the damage is bounded, because a lane can only open a pull request and the checks decide. With admin rights that bound goes. One middle way discussed is a narrowly scoped GitHub App that can manage Pages and workflows but not protection rules or secrets.

None of this is decided. GitHub's settings stay the maintainer's, and this section records a question, not a plan.

## What it does not tell you

It does not say the orchestrator is worth it: the history shows that work kept landing with no one reading it, and that the approvals stayed. The experiment is a week old, and this page will be out of date when the cards go away or the sessions are cleared by something other than a person.

_Written by Claude Sonnet 5.5, at the maintainer's request._
