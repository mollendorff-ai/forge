# ADR-085: Every Number Has a Receipt: a Write-up Links Each Number to the Result It Is

**Status:** Accepted (2026-12-02) by the maintainer, as proposed. Steps 1 to 3 built (2026-12-02, features lane): `forge calculate memo.md` and `forge validate memo.md`; `--studio-link`, each link kept up to date by calculate and checked by validate, and `studio/tests/receipts.mjs` opens one Forge wrote; and `forge_calculate` and `forge_validate` take a write-up (`markdown`, or a `.md` `file_path`; with `--root`, each model a link names must be inside it; scenario, plan, content and includes are refused beside a write-up). Step 4 built (2026-12-02): REST's `/api/v1/calculate` and `/api/v1/validate`, which are handlers of their own (ADR-081's `OWN`), take `markdown` or a `.md` `file_path` and call the same code as the MCP tools (`src/mcp/server/write_ups.rs`), so question 6's "with no work of its own" held for them only after a small routing step. An addendum of 2026-12-05: a refused write-up is `422 {success: false, error}` over REST, as it is an error over MCP (roadmap F-WRITE-UP-REFUSAL-ALIKE)
**Date:** 2026-12-01
**For:** roadmap F-RECEIPTS. It builds on ADR-074 (`expect:`, what a stated result may name), ADR-076 (a model at plan), ADR-080 (a Studio link carries its model after the #) and ADR-081 (every tool over REST), and changes none of their decisions

---

## Context

The weak link in an AI's financial answer is the prose after the engine. Forge calculates a model exactly, and the agent then types the numbers into its answer by hand. The session that proposed this item wrote two wrong numbers into its own README about a model Forge had calculated: 28,704 written as 23,920, and a recovery that the table did not show. Round W of the agent trials (F-MCP-WHEN) found the other half: the agents used Forge for every figure, then wrote each one into a sentence themselves.

This repository already refuses a number in its guide that no command prints (`validation/repo`). A user's memo, an agent's answer or a pull request's description has no such check, and a reader cannot tell a number Forge gave from one the writer typed.

Most of what is needed exists:

- **`expect:` (ADR-074)** finds a result by name, in the file as written or under a scenario: inputs, formulas, a game's results (`price_war.equilibrium_1.lune.payoff`) and a network's, short names and `@include.name` among them (`expected_name` in `src/cli/commands/names.rs`). It calculates in memory and writes nothing.
- **A spreadsheet's rounding** (`rounded_digits`, which `forge report` uses): 15 significant digits, then half away from zero.
- **A Studio link (ADR-080)**: `#name=bagel.yaml&gzip=…&name=costs.yaml&gzip=…`. ADR-080 left `forge` writing one for later, and gzip and base64 are already in the build (flate2 through zip, and base64).

What is missing is a way for a write-up to say which result each of its numbers is.

## The questions, and what is recommended

### 1. How a write-up names a result

**Recommended: a Markdown link whose text is the number and whose destination is the model, with the result's name after the `#`.**

```markdown
The shop makes [786.32](bagel.yaml#year.profit) in its first year, and
[-71,197](bagel.yaml?scenario=rainy_year#year.profit) in a rainy one.
Its margin is [0.2%][margin].

[margin]: bagel.yaml#year.margin
```

- **It is what an agent already writes.** A link is the Markdown every model writes without being taught, and the reference form (`[0.2%][margin]`, defined once at the end) keeps a sentence short when the same result comes back.
- **It reads as a receipt.** Rendered, the number is the text a reader sees, and it links to the model it came from; on GitHub the link opens the file.
- **The scenario is the link's query**, `?scenario=rainy_year`, so a link names one result in one run of one model.
- **A link is a receipt when its destination is a path to a file ending `.yaml` or `.yml` and it has a `#`.** A link to a model with no `#` stays a link. A URL with a scheme (`https://…`) is not a receipt: Forge reads no network. The path is read from the Markdown file's folder.
- **Markdown's own rules decide what is a link.** A link inside a code span or a fenced block is text, so a page can show the syntax, as this one does. The file is read with pulldown-cmark (rustdoc's parser, a stable library before code of our own), which gives each link's place in the text.

_Instead:_ an HTML comment around each number (`<!-- forge: bagel.yaml year.profit -->786.32<!-- /forge -->`). It is invisible when rendered, so a reader cannot follow it, and long for an agent to write. _Or:_ a template (`{{ year.profit }}`) filled into a second file. The file a person edits is then not the one anyone reads, and the check would compare two files. _Or:_ a footnote after each number. Which number a footnote is for is then a matter of position, which an edit breaks.

### 2. What a receipt may name

**Recommended: what an `expect:` may name (ADR-074, question 2), found by the same function, in the file as written or under `?scenario=`. An uncertain model is named at its plan figures only when the link says so, with `?plan`.**

- **One lookup for both.** A short name, a game's result and `@costs.flour_per_kg` mean the same in a receipt and in an `expect:`. A name the model does not give fails, with the reason `expect:` gives.
- **An uncertain model (`MC.*` inputs) needs `?plan`** (`bagel_simulate.yaml?plan#year.profit`). `forge validate` checks such a model at plan without being asked (ADR-076), because it is checking the file. A write-up is read by someone who does not know the model is uncertain, and a result at plan is not the model's mean or its most likely figure. The link saying `plan` makes the writer choose it.
- **Left out, for later:** a column of a table (`months.profit` is twelve numbers), and what other commands work out: a simulation's mean or percentile, a break-even, a decision tree's value or its `--vary` point. Each could be a later `?run=` (`settlement.yaml?run=decision-tree&vary=trial.win#…`) in the same form. This ADR does not choose their names, and the first version refuses a link that has `run=`.

### 3. How the number is written, and when it is right

**Recommended: the number's own text is its format. Forge writes the result in that format, and a receipt is right when its text is exactly what Forge would write.**

- **What a receipt's text may be:** a minus sign, digits with or without `,` between thousands, a `.` and decimals or none, and `%` or none: `786.32`, `786`, `-71,197`, `0.2%`, `0.0479`. A `%` means the result times 100. Anything else (a currency sign, `k`, words) is refused, with the reason, and goes outside the link: `$[786](bagel.yaml#year.profit)`.
- **`?` is a number not yet written** (`[?](bagel.yaml#year.profit)`). Forge writes it in the result's own `format:` when it has one (ADR-061; `year.margin` is `0.0%`, so `0.2%`), and otherwise as `forge report` shows a number: two decimals and thousands separators, four significant digits under 1. The writer may then change the format (`786.32` to `786`), and Forge keeps it.
- **Right is equal text, so there is no tolerance to choose.** The written text has a number of decimals, a separator or none, and a `%` or none. Forge rounds its result to that many decimals as a spreadsheet does (`rounded_digits`), and writes it the same way. If the two texts are the same, the receipt is right: `786` is right for 786.32, and `790` is wrong. What the reader is told is checked to the digits the reader sees.
- **A sign is part of the number.** "It loses [71,197]" is wrong for -71,197: Forge cannot tell from the words that a loss was meant, so the writer writes `-71,197`, or names a result that is the loss (`=-year.profit` in the model).

_Instead:_ a tolerance, as `value:` and `expect:` have. It answers a different question (are two numbers close), and would need a rule for how close a rounded figure in prose must be.

### 4. The commands

**Recommended: `forge calculate memo.md` fills in a write-up's numbers, and `forge validate memo.md` checks them. A file ending `.md` is a write-up; every other file is a model, as now.**

- **The two verbs a user knows, for the same two jobs.** `calculate` writes each formula's result into a model, and here writes each receipt's result into the write-up. `validate` checks that a model's stored values are what its formulas give, and here that a write-up's numbers are what its models give.
- **`forge calculate memo.md` writes only the write-up.** Each model is calculated in memory, as `expect:` is, and never written; a model's stale `value:`s are `forge validate model.yaml`'s concern. It changes nothing but the receipts' text (and the Studio links, question 5), and prints each number it changed, old and new, with its line. `--dry-run` prints the same and writes nothing. `--scenario` and `--plan` are refused for a write-up: each link says its own.
- **Forge fills in numbers, not words.** When a number changes, the sentence around it may now be wrong ("the shop makes a profit"). That is why calculate lists each number it changed: the writer reads those sentences again.
- **`forge validate memo.md` fails when a number differs**, and names each one:

  ```text
  ✅ Validating write-up
     File: memo.md

  ❌ 2 of 9 numbers are not what their models give
     line 2  bagel.yaml?scenario=rainy_year#year.profit
        Written: -71,197
        Forge:   -64,880
     line 3  bagel.yaml#year.margin
        Written: 0.2%
        Forge:   1.4%

  💡 forge calculate memo.md writes Forge's numbers; then read the sentences around them again
  ```

  A receipt whose model does not open, whose name the model does not give, or whose text is not a number fails too, with its line and the reason. When they all match: `✅ 9 numbers are what their models give (2 models)`. `forge validate *.yaml memo.md` checks models and write-ups together, as several models are checked today.

_Instead:_ a new command, `forge fill`. It is one more name to learn and one more tool for an agent to find, for what `calculate` and `validate` already mean.

### 5. The Studio link

**Recommended: `forge calculate memo.md --studio-link` adds, at the end of the write-up, a link that opens each model in Forge Studio, in ADR-080's form. Forge keeps every such link up to date when it fills in the numbers, and `forge validate` fails on one that is stale.**

```markdown
[Open bagel.yaml in Forge Studio](<Studio>#name=bagel.yaml&gzip=…&name=costs.yaml&gzip=…)
```

`<Studio>` stands for Studio's address, `https://forge.mollendorff.ai/`, here and below: a whole link in this repository is decoded by `validation/repo` and must carry its example as it is.

- **A reader can see the figures without Forge.** The link carries the model and the files it includes after the `#`, so it opens in a browser with nothing installed, and no server sees the model (ADR-080).
- **Asked for, not added by default.** A link carries the whole model, which the write-up's reader may not have had before. The writer decides. Once a write-up has one, `forge calculate` rewrites it whenever the model changes, so a link is never older than the numbers beside it.
- **Which links are Forge's:** a link whose destination is Studio's address (`https://forge.mollendorff.ai/`) and whose first `name=` is a model the receipts name. `forge validate` decodes it and fails when its text is not the model's.
- **The link opens the file as written**, at its base case. A receipt of a scenario is a number Studio shows once the reader picks that scenario. Opening Studio at a scenario is a Studio change, left out.

### 6. The MCP server and REST

**Recommended: `forge_calculate` and `forge_validate` take a write-up as they take a model: `file_path` ending `.md`, or `markdown` (the text) with the models' paths read from the server's root. `forge_calculate` returns the filled-in text and each Studio link.**

- **An agent writes prose without typing a number.** It writes `[?](bagel.yaml#year.profit)` where a number goes, sends its answer to `forge_calculate`, and gives the user the text that comes back. Every number in it is Forge's, and each is a link to where it came from.
- **No new tool.** `the_tool_list_stays_short` holds the tool list under 28,000 bytes. A field on two tools costs less than a tool, and an agent already calls `forge_calculate` for numbers. The added text is paid for by shortening other descriptions.
- **The instructions say it** in one sentence after "never calculate a result yourself and type it in": write each number as a link to its result, and let `forge_calculate` fill it in.
- **REST has it by routing**: `/api/v1/calculate` and `/api/v1/validate` are handlers of their own (ADR-081's `OWN`), so each takes `markdown` and calls the write-up code the MCP tools call; with `--root` the same checks hold, and the answer is the MCP tool's JSON in `data`, a refusal in `data.error`.
- **Forge Studio and forge-wasm are left out.** Studio has no write-up to fill. The code is under the `cli` feature, so the WebAssembly module does not grow.

### 7. Where the code lives, and what it costs

**Recommended: a module `src/receipts/` under the `cli` feature: reading a write-up's receipts (pulldown-cmark, with each link's place in the text), resolving each to a result with ADR-074's function, writing a number in a given format, and the Studio link. One core function, `receipts_core`, under the command line, the MCP server and REST (ADR-047).**

- **One new library, pulldown-cmark, with its default features off.** It brings `unicase` and nothing else new; `bitflags` and `memchr` are in the tree at the versions it takes, so no crate comes in two versions. Matching links with a pattern of our own would get Markdown's rules for code, escapes, nested brackets and reference definitions wrong, and those are what decide whether a link in a code block is a receipt.
- **Each model is calculated once for each scenario its receipts name**, however many receipts name it.
- **Formats: a new model format is not needed.** Nothing changes in a model.

## What a write-up is, in the end

```markdown
# Should the bagel shop open?

It makes [786.32](bagel.yaml#year.profit) in its first year on the plan, and
[-71,197](bagel.yaml?scenario=rainy_year#year.profit) in a rainy year.
If both shops cut their price, each makes
[19,188.94](price_war.yaml#price_war.equilibrium_1.lune.payoff) a month, and
holding the price pays only while the next month is more than
[64.0%](price_war.yaml#war.matching_holds_above) likely.

[Open bagel.yaml in Forge Studio](<Studio>#name=bagel.yaml&gzip=…)
[Open price_war.yaml in Forge Studio](<Studio>#name=price_war.yaml&gzip=…)
```

(The numbers are Forge's for `examples/bagel` today; the built example will be filled in by Forge.)

## The steps, once accepted

1. `src/receipts/`: read the receipts, resolve them, write and check a number in its format; `forge calculate memo.md` and `forge validate memo.md`; `--help` for both, with an example the help test runs.
2. The Studio link: `--studio-link`, kept up to date, checked by validate; a Studio test that opens a link Forge wrote and finds its numbers equal to the write-up's (the roadmap's acceptance).
3. `forge_calculate` and `forge_validate` take a write-up; the instructions' sentence; a test that a filled-in answer's numbers and links are Forge's.
4. A changelog entry, and items filed for the manual lane (a guide page, `docs/guide/ai.md`, the skill) and the architecture lane (the interfaces page).

The acceptance is the roadmap's: a Markdown file that names results of `examples/bagel` (calculate, a scenario and a game) is filled in by Forge with the numbers `forge calculate`, `scenarios` and `game` print; changing an input in the model makes `forge validate` fail on the file and name each stale number; the file's Studio link opens the model and shows the same numbers; and the MCP tool returns the filled-in text and the link.

## Consequences

- An agent's numbers can be Forge's by construction: it writes where a number goes and what it is, and Forge writes the number. A reader can follow each one to the model and the result it is, and open the model in a browser.
- A write-up can be checked in CI like a model: `forge validate` fails the day an input changes and a number in a memo does not.
- What is checked is only what is linked. A number typed without a link is not a receipt and is not checked, and Forge does not look for numbers in prose. A later `--strict` could flag every number in a write-up that is not a receipt; it is left out, as it would flag dates, counts and years.
- This repository's own check of the numbers in its guide (`validation/repo`) could later be written as receipts. That is the engine and manual lanes' to decide; this ADR does not change it.

## Addendum (2026-12-05): a refused write-up is an error on both doors

A write-up the code refuses (a field that is for a model beside it, `markdown` with a `file_path`, a write-up or a linked model outside `--root`, a receipt that names nothing) was an error from the MCP tools, `isError` with the reason, and over REST a `200` with `data: {write_up: true, error}` (roadmap F-WRITE-UP-REFUSAL-ALIKE, found by A-AUDIT-SURFACES). ADR-081 says the two doors answer alike. Decided by the maintainer (2026-12-05): a refusal is an error on both. REST's `/api/v1/calculate` and `/api/v1/validate` answer it `422 {success: false, request_id, error}`, the shape of every served tool's failure, with the same words as the MCP tool's error; MCP is unchanged. A write-up that is read and checked is still `200`, `passed: false` included. The OpenAPI document gives the two endpoints their `422`. A REST client that read `data.error` reads `error`. The same decision drops `verbose` from `forge_validate`'s arguments: no code read it, and it cost bytes in `tools/list`; an agent that still sends it is not refused, as an unknown field is ignored.
