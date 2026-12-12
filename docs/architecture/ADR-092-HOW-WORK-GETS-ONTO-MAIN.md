# ADR-092: How Work Gets onto Main: a Merge Queue, a File for Each Roadmap Item, and the Heavy Checks Left Where They Are

**Status:** Accepted (2026-12-11) by the maintainer, as proposed, with the bypass of decision 1, item e granted; nothing built. Step 1 is roadmap R-MERGE-QUEUE (release lane), widened by R-MERGE-QUEUE-ADR-092; step 2 is R-ROADMAP-FILE-PER-ITEM, which waits for a change to asimov, outside Forge. An addendum of 2026-12-12 replaces item e: the page is no longer pushed, and the formula goes through the queue as a pull request of a GitHub App that is not on the bypass list
**Date:** 2026-12-11
**Decided by:** the maintainer, who accepted the recommendation (2026-12-11) and said yes to a bypass for the GitHub Actions app limited to the two jobs of item e; the analysis and the recommendation are Claude's, in a session configured for Sonnet 5.5, from a request to weigh three steps that another session proposed
**For:** roadmap A-ADR-MERGE-QUEUE (architecture) and R-MERGE-QUEUE (release). It changes none of ADR-004's 100% coverage, ADR-057's validation in this repository or ADR-090's outside figures, blind cases and mutants; it says where they run. It has the queue apply the rule of ADR-090's addendum (decision 1, item d)

---

## Context

Six lanes work on `main` at once, and it moves every few minutes. Measured from the repository's history of 2026-12-03 to 2026-12-11 (`git log origin/main --merges`, each merge of `main` into a branch replayed with `git merge-tree`):

- **218 pull requests merged** (22 to 41 a day on the full days), **270 merges of `main` into a branch**, each a push that cancels the pull request's run and starts every job again.
- **108 of those 270 conflicted.** 101 touched a roadmap file (`engine.yaml` 34, `manual.yaml` 29, `architecture.yaml` 25, `release.yaml` 17, `features.yaml` 16), and 88 touched nothing else but roadmaps and changelog fragments. The other 20 touched `docs/architecture/16-RISKS.md` (15), `README.md`, `VALIDATION.md` and `validation/gnumeric/README.md` (3 each).
- **A full run lasts as long as its longest job** (measured on the last 45 merged pull requests: Gnumeric's median is 13 minutes and its longest 36; Studio's 10; coverage 7; the tests 6), and more when the Mutants on the diff job has a large diff (a shard took 76 minutes). `docs/SESSIONS.md` says about 35. R-MERGE-QUEUE records the cost: #775 was green three times and `main` had moved each time, twice by changes no check of it reads.
- **82 of the 218 were pages alone** (roadmaps, changelog fragments, Markdown), which `ci.yml`'s What the change holds job already runs without the heavy jobs.
- `ci.yml` has no `merge_group` trigger, and the repository's files hold no rule that a pull request be up to date: that is a line of `docs/SESSIONS.md` each session keeps by hand (the maintainer's settings are not visible from here). Two jobs push commits to `main` (Update Generated Docs in `ci.yml`, `docs/FUNCTIONS.md`; Update Homebrew formula in `release.yml`, `Formula/forge.rb`) and a third pushes tags. Every push to `main` runs every job again (`changes` says "code" for any event but a pull request), on a tree the pull request's run has just checked.
- The outside oracles live in `validation.yml` (Gnumeric, R, the games) and run only for the paths it lists, so a required check from a workflow that did not start stays pending on the pull request.

The two costs differ. A rerun costs minutes of waiting. A conflict costs a session's attention, and nearly all are the same one: two pull requests add to the end of one roadmap's `done:` or `backlog:`.

## Decision

Three steps, in this order, each with what changes from the proposal.

1. **A merge queue for `main`, with every check also run in the queue on the code that lands.** No check is skipped or weakened; each runs on the queue's commit instead of on a head that `main` has already left. The release lane builds it (R-MERGE-QUEUE), and its parts are:
   - a. **`merge_group` on every workflow whose check is required** (`ci.yml`, `validation.yml`, `codeql.yml`, `diagrams.yml`, `expected-values.yml`). The CI change merges before the maintainer turns the setting on.
   - b. **Each workflow decides its skips from the diff, not from `paths:`.** A `merge_group` event has no path filter, so `validation.yml` would run Gnumeric and R for a roadmap change. `changes` reads `git diff base_sha head_sha` for that event (today it reads `HEAD^1 HEAD` for a pull request alone, and any other event is "code"), and `validation.yml` gets the same job. The 38% of pull requests that are pages alone then cost what they cost now.
   - c. **One required check.** A last job of `ci.yml`, `CI passed`, `needs` every other and fails unless each succeeded or was skipped because `changes` said pages. The ruleset names only it, so a job added to a workflow is required without the ruleset being edited, and a skipped job cannot read as a pass unless the workflow gave the reason.
   - d. **Mutants in the queue are ADR-090's addendum, mechanised.** The job runs on the queue's commit against its base, and passes without running the mutants when the pull request's earlier run passed and the folders the pull request changes in `src/` are unchanged between that head and the queue's commit. The addendum already decides that rule; here the job applies it, so a session no longer shows it by hand. A mutant shard longer than the queue's status-check timeout (60 minutes by default, 76 measured) fails the entry: the timeout is set above the longest shard.
   - e. **The post-merge pushes.** Update Generated Docs and the Homebrew formula write generated files straight to `main`, which a ruleset that requires the queue refuses. Recommended: the Actions app bypasses it for these two, which write only `docs/FUNCTIONS.md` and `Formula/forge.rb`, the first checked by `validation/repo` (`functions_page.rs`), the second by install.yml's brew and binstall runs after each release. The other way, a pull request opened by the job, puts a queue entry behind every merge. The maintainer decided yes (2026-12-11): the GitHub Actions app bypasses the ruleset, limited to those two jobs. It is a repository setting, which the maintainer makes.
   - f. **A session enqueues by REST** (`gh api repos/{o}/{r}/pulls/{n}/ccr/auto_merge`; the queue's own mutation is GraphQL, which sessions cannot call). Whether that route enqueues must be shown on two real pull requests before the setting is turned on; the REST merge route may refuse.
   - g. **Entries are built side by side**, three at first, not one: a serial queue at 35 minutes an entry carries about 41 a day, the busiest day's count. They share the runners' limit, so the number is measured, not assumed.
   - h. **The run on `main` after the merge stays** for now: it is the canary for the bypass of e, and `update-docs` needs its binary. It narrows to what only `main` needs once a week of queue runs has shown the queue's commit and `main`'s agree.
2. **A file for each roadmap item**, as `changelog.d/` has one for each entry. This is the step that ends the conflicts: 88 of the 108 are roadmap and changelog alone, and a file that only one pull request changes cannot conflict. Changes from the proposal:
   - It depends on asimov, which reads `.asimov/roadmap/<lane>.yaml` (asimov 3.6, `lanes:` in `.asimov/project.yaml`), and on `validation/repo/src/lanes.rs`. Asimov does not read a folder: at its last commit (2026-11-25) `bin/asimov` reads one `.asimov/roadmap/<lane>.yaml` for each lane (`roadmap_file`, launch, status, the pre-commit hook), and the maintainer says the change is a session of its own in the asimov repository, outside Forge. R-ROADMAP-FILE-PER-ITEM waits for it.
   - Order is a field. A backlog is read in order, a folder is not, so each item carries `priority:`, set by the lane, and moving an item to `done:` is a field and a `built:` line, not a move between lists.
   - The 20 other conflicts are not fixed by it. `16-RISKS.md` (15) is a shared table, and the same fix fits: a row for each risk, read by `risks.rs`. It is a measured second step, not part of this one.
3. **The heavy checks stay where they are.** Not adopted now; revisited after two weeks of the queue.

## Why not the others

- **Fast checks on each push and the heavy ones only in the queue** (the proposed step 3). The rerun it saves is the rerun step 1 already ends: with a queue no one merges `main` in, so a pull request's pushes are its own, and the older run is already cancelled. What it costs is real. The oracles (Gnumeric, R, the games, the mutants) are where ADR-090 finds wrong answers; a session that first learns of a failed one 35 minutes into the queue has an entry ejected and the entries behind it rebuilt. The change that would pay is a split by cost on measured ejections: if the queue ejects an entry in ten or more for a heavy check (a threshold for the maintainer to set), a pull request marked ready for review runs the heavy set once, and later pushes run the cheap one.
- **Merging the pull request when green without a queue, and merging `main` in only on conflict.** It is the rule today, and #775 is the case that shows its limit: green three times and `main` had moved each time.
- **GitHub's "require branches to be up to date" alone.** It is the rule that makes each merge of `main` a push and a full run; with 22 to 41 merges a day it makes the cost larger.
- **A union merge driver on the roadmap files** (`.gitattributes`, `merge=union`) instead of step 2. It keeps both sides' lines of a conflicting hunk, which for a YAML list can leave an item twice or half of a moved one, and the failure shows only in a check after the merge.

## What it costs

- A pull request waits for the queue: the run it has today, behind the entries ahead (up to three side by side), in place of the merges of `main` and the waits it has now.
- A failing entry ejects those behind it, which then rebuild: bounded by the three side by side.
- One more job to keep right (`CI passed`), and a bypass for the Actions app that the maintainer must allow and limit to the two jobs.
- Step 2: a migration of 472 items in six roadmaps (architecture 85, audit 23, engine 155, features 93, manual 88, release 28), a change in asimov and `lanes.rs`, and a page of `docs/SESSIONS.md` and `AGENTS.md` that says where an item is and how to add one.
- Pages that say how work lands change when it is built: the "Which workflow runs what" diagram of [07](07-TESTING-ARCHITECTURE.md), `docs/SESSIONS.md` (the rule on what is new on `main`, "bring `main` in") and `docs/MAINTAINING.md`. Each is filed in its lane when the step is built.

## Limits

- The figures are of eight days, and the 270, 218 and 108 are mine, replayed from the history: another window or another way to count a conflict gives close numbers (275, 211 and 113 were proposed), not the same.
- `merge_group` and the REST route are GitHub's, and behaviour not shown here (the path filter, the status-check timeout, what the REST merge route does under a queue) is to be shown on two real pull requests, as R-MERGE-QUEUE's acceptance says, before the setting is on.
- A queue tests the commit that lands, not what lands after it: a bypass push of e is outside it, which is why h keeps the run on `main`.
- Runner concurrency is the limit on the queue's width. A run is two dozen jobs, so three side by side are about seventy, on a limit the runners' plan sets.

## Addendum (2026-12-12): the two pushes, now that `main` has a ruleset

For roadmap A-ADR-092-PUSHES. The ruleset `main-merge-queue` is active (read 2026-12-12): no bypass actor, and the rules are `deletion`, `non_fast_forward`, the merge queue (three entries built, a 90-minute timeout) and one required check, `CI passed`, from the Actions app. Item e had the Actions app bypass it for Update Generated Docs and the Homebrew formula. The maintainer reports that the Actions app cannot be chosen in the bypass list (searching "actions" finds nothing, and "GitHub" finds only the merge queue). A push by either job is refused as it stands.

The maintainer asked by voice for a custom GitHub App on the bypass list. Which jobs need a credential at all, and whether the App needs the bypass, are Claude's, and stand unless the maintainer says otherwise before the release lane builds them. Item e's text is kept; this replaces it.

1. **Update Generated Docs stops pushing.** `docs/FUNCTIONS.md` is already checked on every pull request and in the queue (`functions_md_is_what_ci_writes` in `validation/repo/src/functions_page.rs`), so the page on `main` is what the job would write. The job committed once in the two weeks before this (54089269, 2026-12-07). Its commit step goes, and the job fails when the page differs; the badge step stays, as it writes a gist, not `main`. No credential.
2. **The Homebrew formula goes through the queue as a pull request.** `release.yml`'s `homebrew` job opens it with the token of a dedicated GitHub App, `forge-release-bot`: Contents and Pull requests read and write, nothing else, installed on this repository alone, and **not on the bypass list**. The job mints the token for the run (`actions/create-github-app-token`) from a secret of an environment that only a release tag may use, and queues the pull request. `CI passed` reports on it as on any other, and the queue's run is the one that lets it in.

Why the App and a pull request, and not the others:

- **`GITHUB_TOKEN` opening the pull request** is no credential held, but a pull request it opens starts no `pull_request` run, so `CI passed` never reports on it and the queue never takes it.
- **The App on the bypass list** is the maintainer's first answer. A bypass is for every rule of the ruleset and any file: with the key, a push of any content, a force-push and a deletion of `main` would all go through. The pull request path leaves the key able to do one thing, ask to merge a change, which the checks and the queue judge.
- **A deploy key on the bypass list** has the same reach, never expires, and cannot be limited to Contents.
- **The formula in a repository of its own** (`homebrew-forge`) takes a token that cannot touch `main`, but every existing `brew tap` of this repository would keep the last formula it has.
- **The formula in the next release's pull request** lags a release: `brew install` gives the previous version, and `install.yml` checks that it gives this one.

What remains: one standing secret, the App's private key. It can open a pull request but cannot merge it past a check; the formula is the one file where a bad merge points users at a binary, so the queue's run on it is the check. The formula's checksums come from the release's `checksums.txt` (`scripts/homebrew-formula.sh`), which a later step may compare in the queue.

Costs: the formula lands after a queue run, not at once, and `install.yml`, which copies `Formula/forge.rb` from the checkout, must run on the pull request's branch or wait for the merge. Until the App exists, a session opens the formula's pull request by hand (`scripts/homebrew-formula.sh <version> checksums.txt`) and queues it. If the queue will not take the App's pull request, the maintainer's bypass, limited to pull requests (the ruleset's "bypass mode: pull requests only"), is the fallback.
