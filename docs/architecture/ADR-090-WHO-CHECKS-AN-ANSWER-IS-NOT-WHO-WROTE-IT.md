# ADR-090: Who Checks an Answer Is Not Who Wrote It

**Status:** Accepted (2026-12-08) by the maintainer; built: the release and audit lanes, blind cases before a merge (R-BLIND-TESTS, a step under Pull requests in `docs/SESSIONS.md`), and mutants on the diff (R-MUTANTS-ON-DIFF, the Mutants on the diff job of `ci.yml`)
**Date:** 2026-12-08
**For:** the lanes in `.asimov/project.yaml` and `AGENTS.md`; roadmap items R-BLIND-TESTS, R-MUTANTS-ON-DIFF, AU-AUDIT-MAP, AU-SINCE-LAST-RELEASE and AU-MUTANTS-FIRST-MODULE

---

## Context

On 2026-12-07 investigator sessions checked Forge's answers against Excel's documentation, LibreOffice, Gnumeric, R, scipy, QuantLib and exact solutions, and filed about thirty items of wrong or silent answers (page [16](16-RISKS.md)). Every one was in code at 100% coverage. They passed for three reasons:

- **The failing input was never given.** No test put a boolean in a range, so `SUM` of `true, false, true` was 2 where Excel gives 0.
- **The code was missing.** `INDEX` takes a column argument and never read it. A line that does not exist cannot be missed by coverage.
- **The test asserted Forge's own figure.** The parser's test held `2^3^2` at 512, Gnumeric 1.12 agreed, and Excel gives 64.

All three have one cause. The session that writes the code also writes its tests, and both carry its reading of the problem. Writing the test first does not change that, because the same reading writes it. The review step of `docs/SESSIONS.md` had a fresh agent read the diff, which judges what is there and not what is missing.

Before this ADR, Forge had four lanes. The engine lane held both the engine's answers and the releases, CI and the repository's hygiene, with 50 open items, the longest queue. The investigator sessions had no lane: they were a single pass, with no record of what they covered.

## Decision

The expected figure of a test comes from somewhere other than the session that wrote the code. Four parts carry it.

1. **The rule for a fix** (already in `AGENTS.md` as "A wrong answer is held by a test whose figure comes from outside Forge"). A fix carries a test of the case reported, written first and seen to fail, its figure from outside Forge.
2. **An audit lane** checks Forge's answers from outside and fixes nothing. Each finding goes to the backlog of the lane that owns the code, with the input, Forge's answer, the right answer and where it came from, never from Forge. It keeps a map of what has been audited and when (AU-AUDIT-MAP), audits each release's changes from their item and `--help` without reading the code first (AU-SINCE-LAST-RELEASE), and runs the trials of fresh agents, which the manual lane had run on its own guide and skill.
3. **Blind cases before a merge** (R-BLIND-TESTS). For a change in what Forge answers, a fresh agent given the item, its ADR and the `--help` text or Excel's documentation, but not the diff, writes cases with figures from outside Forge. The author may not change those figures; a disagreement is a bug or a question in the pull request.
4. **Mutants on the diff** (R-MUTANTS-ON-DIFF). `cargo-mutants` changes the lines a pull request touches (a `<` to `<=`, a `+` to `-`, a function returning its default) and fails the job when no test notices. A surviving mutant is a test that holds nothing. The audit lane measures its cost on the lookup functions first (AU-MUTANTS-FIRST-MODULE).

The engine lane is split in two:

- **`engine`** keeps the answers, their speed and `validation/`.
- **`release`** takes releases, CI, the supply chain, the repository's hygiene, `AGENTS.md` and `docs/SESSIONS.md`.

The lane that fixes an answer is then not the lane that decides it is ready to ship. The rules that every session works by sit with the lane that does not write the engine.

A silent wrong answer found by the audit lane counts as a reported one for `docs/STABILITY.md`: it is fixed, released as a new candidate, and the two weeks before a stable release start again (the maintainer, 2026-12-08).

## Why not the others

- **Test-driven development alone.** It orders the work, but the same session writes the test and the code, so the test holds the same reading. It catches the code that does not do what the session meant, not a meaning that is wrong.
- **A lane for blind testing.** A lane is a queue of its own, and a blind test must happen before each merge. With `main` moving several times an hour, a queue in another lane would hold every pull request. The blind cases are a step of each lane's pull request instead, and the audit lane checks what merged.
- **A higher coverage floor, or branch coverage.** Coverage is already at 100%, and the cases above were all covered. Coverage counts lines that ran, not answers that are right.
- **Fuzzing.** Decided against in E-SC-FUZZING: Forge's input is written by agents and skilled people, not attackers, and a fuzzer finds crashes, not plausible wrong numbers. A wrong answer is caught by comparing with another engine.
- **A different model for every review.** Different models make less correlated mistakes, so the blind cases use one where one is at hand. It is not required, because a fresh agent without the diff already reads the problem anew.

## What it costs

- Two more sessions to run and watch, and their pull requests in CI, about 35 minutes each.
- The audit lane finds faster than the engine lane fixes, so each finding names its kind (a wrong answer given in silence, a refusal of a valid input, a message) for the fixing lane to order its backlog.
- A blind agent per change in behaviour: one more agent run, about the size of the review already done.
- Mutants on the diff: minutes per pull request, measured by AU-MUTANTS-FIRST-MODULE before the job is added.

## Limits

- An outside source can be wrong too. Gnumeric 1.12 groups `^` as Forge did, and LibreOffice treats booleans in a range differently from Excel. Where engines disagree, Excel's documentation decides, and the source is named in the test.
- A blind agent can share the author's misreading when the item itself is wrong. The audit lane, which reads the definition and not the item, is the check on that.
- A mutant that no input can tell apart from the original (an equivalent mutant) cannot be killed. It is listed with its reason and counted, in the manner of `validation/repo/src/no_skipping.rs`, so the list can only fall.
