---
name: handoff
description: Decide whether to continue in this session or start a fresh one (/clear), and when a fresh one is better, write the handoff prompt for it, for the same lane when the project works in lanes. Use when the user asks "new session or continue?", "what's best, /clear or keep going?", or asks for a handoff prompt.
---

# Handoff: continue here, or start fresh?

Some projects are worked on by several sessions at once, each in its own
lane (`lanes:` in `.asimov/project.yaml`; the project's `AGENTS.md` says what
each owns). Then a handoff passes one lane's work to that lane's next session
and never carries another lane's work: what is next is the lane's roadmap
(`.asimov/roadmap/<lane>.yaml`), and how to work in the project is its rules
file and sessions page, which the next session reads anyway. A project with no
lanes has one roadmap, `.asimov/roadmap.yaml`, and one list of lessons: read
"the lane" below as "the project".

## 1. Decide, and say which in the first line

Recommend a **fresh session** when any of these holds:

- The next step is a different kind of work from what this session did (another
  crate or language, a new CI suite, a different roadmap item), so almost none
  of the conversation's code is needed.
- The conversation is long: several features, merges, CI rounds or compactions.
  A short brief reasons better than a long history, and each turn costs less.
- The next step wants a different model or effort than this session runs on
  (give each step its model and effort, and say why).

Recommend **continuing here** when the next step edits the files just written,
needs details that would be lost in a summary (an open debugging thread, a
half-done refactor), or is a small follow-up (a CI fix, a review comment).

Give the reason in one or two sentences. Do not hedge between the two.

## 2. Before writing it: put what lasts where it lasts

A handoff is read once, by one session, and is written when the session
leaving it is longest and most tired: never trust it alone. The repository is
read by every session. Before writing the prompt, on this session's branch:

- **The state of the work** is in the pull request's description (its state,
  next items, what is not on `main`, what the maintainer decided, dated),
  updated now. A fresh session with no handoff must be able to carry on from
  the open pull requests and `git log` alone.
- **A decision the maintainer made in this session** goes into the file it
  governs (the rules file, the sessions page, the item, an ADR) now, dated, if
  it is not there yet. Said aloud and not written down, it is lost at the clear.

- **Findings for this lane** go in its roadmap as backlog items with an
  acceptance, or on the item they belong to.
- **Findings for another lane** go at the end of that lane's backlog. Never
  only in the handoff: the other lane's session will not read it.
- **A finished item** moves to the lane's `done:` list with a dated `built:`.
- **A lesson that holds for every session** (a command, a trap and its fix)
  goes in the project's sessions page (`docs/SESSIONS.md` in Forge) or its
  rules file, whichever the rules file names.

## 3. If fresh: write the handoff prompt (a pointer, not the memory)

Facts only, checked against the repository now (run `git status`, `git log`,
the CI check for the head commit), never from memory. Put it in one code block
the user can paste after `/clear`, with these parts in this order:

1. **Lane:** the first line, `Lane: <id>`, then: read the rules file
   (`AGENTS.md`), then the lane's roadmap on `main`. Without lanes: read the
   rules file and the roadmap.
2. **Where:** the branch (pushed? merged?), the open PR, whether it is clean
   and what CI said on its head commit, and the first thing to do.
3. **In flight:** only what is not on `main` yet: work half done, by file; a
   decision the maintainer has not made yet; a check still running.
4. **Next:** the roadmap item ids to take, in order, each with the model and
   effort it needs and why (information only: step 5 gives the one setting).
   The acceptance is in the roadmap: do not copy it.
5. **New lessons:** only those not yet in the sessions page and not for it
   (true of this work alone). Usually none.

Keep it under about 30 lines. A longer one is carrying what belongs in the
roadmap or the sessions page: move it there first.

## 4. Optionally write it to a file

If the user wants the prompt kept, write it to the scratchpad directory and
give the full path. Do not commit it unless asked.

## 5. Recommend the model and effort to run the handoff

End your reply with one line: **the model and effort to run the handoff prompt with, and why**, in a few words. Choose for what the new session does first, not for the session you are leaving. Where the project has a way of naming them (Forge's `AGENTS.md` asks for a model and an effort for each proposed step), use it; otherwise:

- **Sonnet, low**: it reads the lane's roadmap, checks whether a blocker has lifted and, if not, says so; or the next item is a contained, mechanical change.
- **Sonnet, medium**: a contained change with tests to write.
- **Opus, medium or high**: judging results against reference figures, designing prompts or experiments, or work where a wrong answer is costly (an engine answer, a large gate).

The line gives **one** model and effort for the whole session, the highest any step in the batch needs, because the maintainer sets one per lane when he clears it and a session cannot change its own: a light first step then runs at that level too. Do not repeat the per-item models of "Next": this line is for the session as a whole.
