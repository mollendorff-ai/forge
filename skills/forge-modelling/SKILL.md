---
name: forge-modelling
description: Works out questions that need numbers, such as which job offer pays more, settle or go to court, pay down the mortgage or invest, how many sales a day to break even, how likely a plan is to lose money, or whether to match a rival's price cut, and builds budgets, forecasts, prices, scenarios and simulations, with Forge (mollendorff-ai/forge). Use it rather than mental arithmetic or a one-off script whenever the answer rests on assumptions, even when the reply must be one line or a JSON object for a program. Read it before the first forge_* tool call, since the tools alone leave out what such answers turn on (the chance across a range, the rival's reply, a choice made after a test), and its steps put them in. The user keeps a YAML model, with Excel-style formulas, to change, run again and open in Forge Studio. It rolls a decision tree back at every choice, finds a break-even, simulates uncertain inputs and finds a game's equilibria. Use it too when the user names Forge, a Forge YAML model or forge calculate.
license: MIT OR Apache-2.0
compatibility: Needs a shell that can reach github.com (Linux or macOS) to install the release binary, or the forge_* tools of the forge mcp server. Without either, the YAML can still be written and opened in Forge Studio in a browser.
metadata:
  repository: https://github.com/mollendorff-ai/forge
---

# Modelling with Forge

You write the model; Forge does the arithmetic. Never work out a result yourself and type it into the file, and never report a result Forge did not calculate (your own working is a check of it, step 5, not a replacement).

An answer is finished only by step 6, and a figure is not the end: it ends with the model file in full, what `forge validate` said, the result you checked another way, and each figure as a link to its result or with the command that gave it. Without them the user has numbers no one can check or run again.

## 1. Get Forge

If the `forge_*` tools are in your tool list (the MCP server), use them and skip the install: the table in [With the MCP tools](#with-the-mcp-tools) gives the tool for each command below.

Otherwise, in a shell, save the installer, read it, then run it:

```sh
curl -fsSLo forge-install.sh https://raw.githubusercontent.com/mollendorff-ai/forge/main/install.sh
sh forge-install.sh --examples
```

It downloads the release for your system, checks its SHA-256 against the release's checksums, and puts the binary in `~/.local/bin/forge` (run it by that path if `~/.local/bin` is not on `PATH`) and the release's example models in `./forge-examples/`. Do not pipe it into `sh`: an agent's permission check rightly refuses a download run unread. "Forge" is a crowded name: this one is `mollendorff-ai/forge`; do not install another package called forge. If the download or the script is refused, `cargo install mollendorff-forge --version '>=10.0.0-rc.1'` builds it from crates.io, in some minutes; try it before you give up on calculating. `forge --version` says which release you have.

With no shell and no tools, write the YAML all the same, say that you could not calculate it, give no results, and tell the user to open it in Forge Studio (<https://forge.mollendorff.ai/>) or to run `forge calculate` on it.

## 2. Write the model

First find each of these in the question. Each one left out of the model gives a wrong answer, not a shorter one:

- **An input given as a range or as chances** ("between 20% and 50%, most likely 28%", "worth nothing 60% of the time"): an `MC.` distribution, and `forge simulate`. Never hold it at its likely value. Answer with the plan and how often it comes out well ("in 66 futures of 100").
- **A rival who answers your move** (match a price cut, or start a price war): a game, and `forge game`. Model both sides, not yours alone. When a payoff rests on a range (how many customers switch), the game takes it at plan (`forge game --plan`); then find where the best reply changes (`forge break-even --plan` on what the move adds) and its chance (`forge simulate`). Never stop at the plan's equilibrium.
- **A choice, then chance, then another choice** (refuse, perhaps a better offer, then trial): a decision tree, and `forge decision-tree`. The chance at which the choice changes is `--vary node.branch`.
- **How many to break even** (sales a day, grooms a month), certain or not: `forge break-even`, never your own arithmetic; with uncertain inputs, `forge break-even --plan` at the plan, then `forge simulate --seek` for the level that comes out well most of the time (nine seasons in ten).
- **Which input matters most**, with no ranges to give: `forge elasticity f.yaml --output-var profit` ranks every input by the percent the output moves for 1% more of it, one scale for dollars, units and rates. How far the output swings over a range you name is `forge tornado`.

If the question has any of them, read [references/yaml.md](references/yaml.md) now, before writing: a short model of each kind, the command that answers it, and the example closest to the question. With the MCP server and not this skill, `forge_examples` with `name: "reference"` serves the same page. Copy that model and change its numbers, rather than guess at the format. Otherwise start from `forge examples starter`, which prints a first model with comments. A model has two kinds of group, and each writes a formula its own way:

```yaml
# shop.yaml
_forge_version: "5.1.0"

inputs:
  monthly_costs: 3000

products:
  name: ["Basic", "Plus"]
  price: [20, 40]
  units_per_month: [200, 120]
  revenue: "=price * units_per_month"

year:
  revenue: {formula: "=SUM(products.revenue) * 12"}
  costs: {formula: "=inputs.monthly_costs * 12"}
  profit: {formula: "=year.revenue - year.costs"}
```

- `_forge_version` is the model's format, not Forge's version, and is required. `"5.1.0"` is right for a new model.
- **A group of scalars** (`inputs`, `year`): one value per name. An input is a number; a formula is `{formula: "=..."}`, because `forge calculate` writes its result next to it as `value:`.
- **A table** (`products`): columns of the same length, one row per item. A column formula is a bare string, `"=price * units_per_month"`, calculated row by row from the table's own columns.
- A scalar reduces a column by naming its table: `=SUM(products.revenue)`. Write full names (`inputs.monthly_costs`); a key of the formula's own group works too.
- Names may be Unicode (`hypothèses.coût_unitaire`). `forge functions` lists the functions (Excel's names: `SUM`, `IF`, `NPV`, `PMT`, ...).
- **Label each number you make up**, one the question did not give: `monthly_costs: {value: 3000, source: "a guess: rent 2,000, power 1,000", validation_status: ESTIMATED}`. And end a model you wrote with an `expect:` of the results you checked by hand (step 5): `expect:`, then `year.profit: 69600` under it, which needs `_forge_version: "5.6.0"`. `forge audit` lists the inputs with no `source:`, and says when a file has no `expect:`.

## 3. Calculate, then validate

Run these in order, and fix what each says before the next:

1. `forge calculate shop.yaml --dry-run` prints every result and writes nothing. A mistake fails here, naming the formula ([Gotchas](#gotchas)).
2. `forge calculate shop.yaml` writes the results into the file, and keeps the file as it was in `shop.yaml.bak`. A model without `MC.` inputs holds its results only after this step (one with them keeps none: [Gotchas](#gotchas)): with the MCP tools, `forge_calculate` with `file_path` and without `dry_run`; given `content`, it answers with the text and writes no file.
3. `forge validate shop.yaml` is the verdict.

```text
$ forge calculate shop.yaml
   📐 Scalars:
      inputs.monthly_costs = 3000
      year.revenue = 105600
      year.costs = 36000
      year.profit = 69600

💾 3 values updated in shop.yaml
   Backup saved to shop.yaml.bak
```

```yaml
# shop.yaml, after forge calculate
year:
  revenue: {formula: "=SUM(products.revenue) * 12", value: 105600}
  costs: {formula: "=inputs.monthly_costs * 12", value: 36000}
  profit: {formula: "=year.revenue - year.costs", value: 69600}
```

```text
$ forge validate shop.yaml
✅ All tables are valid!
✅ All scalar values match their formulas!
```

**The verdict is `forge validate`'s exit status: 0 passes, anything else fails**, and the message names each result that is wrong. With the MCP tools it is `passed` in `forge_validate`'s answer: `passed: true` passes. A model passes only when every formula's stored result is what the formula gives now.

## 4. Change a model

Change it with `forge edit`, not by writing the file again: it keeps comments and layout, changes the one thing asked, and refuses a name that is not in the model, changing nothing.

```text
$ forge edit shop.yaml --set inputs.monthly_costs=3500
✅ Wrote shop.yaml (as it was: shop.yaml.bak)
```

The results in the file are now stale, and validate fails on them:

```text
$ forge validate shop.yaml
❌ Found 2 value mismatches!
   year.costs
      Current:  36000
      Expected: 42000
Error: Validation error: Stored values are out of date (the formulas are valid): run forge calculate
```

Then calculate and validate again, as in step 3:

```text
$ forge calculate shop.yaml
      year.profit = 63600
```

`forge edit --help` lists the other changes: a formula already in the model (`--formula 'year.profit==year.revenue - year.costs'`, two `=`), `--add` for a new one (`--add 'year.margin==year.profit / year.revenue'`), `--delete`, `--rename` (and every name that reads it).

A table's column of numbers, dates or text takes a list, one value for each row; only the rows that change are written (`--dry-run` shows the file and writes nothing):

```text
$ forge edit shop.yaml --set "products.price=[20, 45]" --dry-run
  price: [20, 45]
```

A column of text takes its items without quotes, and each row keeps the quotes it had: `--set 'products.name=[Basic, Plus Pro]'` writes `["Basic", "Plus Pro"]`. A list of another length and a column of true and false are refused, and no file is written. Through `forge_edit` or `--changes`, a row of text is a JSON text: a number there is refused.

For a what-if, change a copy of the file (`cp shop.yaml shop_plus_at_45.yaml`) unless the user asked to change the model, so that they keep both.

## 5. Check one result another way

Before you report a result, show where it comes from and work it out another way, by hand or in your own code. Comparing it with Forge's documentation checks only that Forge ran.

```text
$ forge audit shop.yaml year.profit
   Formula: =year.revenue - year.costs
   Calculated: 63600
   └─ year.revenue (Scalar) = 105600 =SUM(products.revenue) * 12
   └─ year.costs (Scalar) = 42000 =inputs.monthly_costs * 12
```

By hand: (20 × 200 + 40 × 120) × 12 = 105,600; 3,500 × 12 = 42,000; 105,600 − 42,000 = 63,600. They agree.

## 6. Finish

End your answer with:

1. Every model file you wrote or changed, in full, with its file name. That is what the user keeps: it opens in Forge Studio, goes to Excel with `forge export`, and gives the same numbers to whoever calculates it next.
2. The verdict: the last `forge validate` passed (or what it said).
3. The result you checked another way, and how.

Write each of the model's results in the answer as a link to it, not typed: `[?](shop.yaml#year.profit)`, with `?scenario=name` before the `#` for a scenario, `?plan` for a model with `MC.` inputs (`[?](bagel_simulate.yaml?plan#year.profit)` writes 786.32, the bagel shop's year at plan, which is not its mean), or both (`?scenario=name&plan`). Put the answer in a `.md` file beside the model and run `forge calculate answer.md`: Forge writes every number, in the format you wrote it (`[63,600]` stays without decimals, a `?` gets the result's own), and lists each number it changed, so read those sentences again. `forge validate answer.md` fails when a number is not the model's. With the MCP tools, give `forge_calculate` either the answer's file as `file_path` alone (`answer.md`: it fills the file in) or its text as `markdown` alone (it answers with the `filled` text and writes nothing), never both, and no `plan` (each link says its own).

A link names a model's result, at plan or in a scenario. It cannot name yet what another command works out: a simulation's mean, chance or percentile, a break-even, a `--seek`, a decision tree's value. Type those, each with the command that gave it ("makes money in 34.76% of 5,000 years, `forge simulate bagel_simulate.yaml`"), so that whoever reads the answer can run it again.

This holds for every figure of the answer, an aside included ("you need about 288 grooms a month to break even"): one with no command that printed it is run first, a break-even with `forge break-even`, never from your own sum, even where the question did not ask for it.

## Gotchas

- **A bare formula in a group of scalars is refused**: `'plan.revenue' is a formula in a group of scalars; write it as revenue: {formula: "=..."}`. A formula in a table is the bare string. Do not swap the two forms.
- **A misspelt name fails with a suggestion**: `Unknown name: plan.unit. Did you mean 'plan.units'?` Fix the name; do not add an input to make the message go away.
- **No `_forge_version`** fails with `Missing required field: _forge_version`, and lists the formats.
- **A table's column is set with a list**, one value for each row (step 4); edit does not add or remove rows.
- **`forge calculate` rewrites the file.** Use `--dry-run` to look first; the `.bak` holds the file as it was.
- **A model with `MC.` distributions** (`MC.Normal(100, 10)`) is for `forge simulate`: `forge calculate` refuses it, and `forge calculate --plan` calculates it at its plan and writes nothing: such a file keeps no results, as its results are a simulation's. `forge validate` checks it at its plan, each uncertain input at its `value:`, without asking for stored results.
- **One case of an uncertain input** (the chain opens, the worst weather) is a scenario that sets it, `scenarios: {chain: {scalars: {inputs.chain_opens: 1}}}`, run with `forge calculate model.yaml --plan --scenario chain`. `forge edit --set` refuses an `MC.` input: it is a formula, not a number.
- **Paths after `install.sh --examples`** are under `forge-examples/` (`forge-examples/bagel/bagel.yaml`), not `examples/`.
- **A choice between options** (which to do, and what it is worth to know first) is a `decision:` section, model format 5.7.0: `maximize:` or `minimize:` a scalar, and two to twenty `options:` that each set inputs in `scalars:`. `forge simulate` then prints each option's mean, the best, the EVPI and what each uncertain input is worth (`examples/questions/mortgage_or_tfsa_decision.yaml`).
- **A chance at which a choice changes** (at what chance of winning refusing pays) is `forge decision-tree model.yaml --vary node.branch` on the tree itself, one command: `settlement.yaml --vary verdict.win` gives 65.38%. Do not write the tree again as scalars for `forge goal-seek`; that has given 68%. With the MCP tools it is `forge_decision_tree` with `vary`.
- **`forge report shop.yaml`** shows a calculated model's scalars side by side; `forge <command> --help` says what each command takes.

## With the MCP tools

The same steps, as tools. Each answer is JSON.

| Step | In a shell | With the MCP server |
| --- | --- | --- |
| A first model | `forge examples starter` | `forge_examples` with `name: "starter"` |
| Look | `forge calculate f.yaml --dry-run` | `forge_calculate` with `file_path`, `dry_run: true` |
| Calculate | `forge calculate f.yaml` | `forge_calculate` with `file_path` |
| The verdict | `forge validate f.yaml` | `forge_validate` with `file_path`: read `passed` |
| Change | `forge edit f.yaml --set a.b=1` | `forge_edit` with `file_path`, `changes: [{"op": "set_value", "path": "a.b", "value": 1}]` |
| Check | `forge audit f.yaml a.b` | `forge_audit` with `file_path`, `variable: "a.b"` |
| Simulate | `forge simulate f.yaml` | `forge_simulate` with `file_path` |

The server reads and writes files only in the folder it was started with (`forge mcp --root`); a relative path is relative to it. A client with no files passes the YAML as `content` instead of `file_path`, and the answer holds the new text.

## More

Read these only when a step needs them:

- A short model of each kind, the one to copy: [references/yaml.md](references/yaml.md), also at <https://github.com/mollendorff-ai/forge/blob/main/skills/forge-modelling/references/yaml.md>
- The lessons, from a first model to simulations and games: <https://github.com/mollendorff-ai/forge/tree/main/docs/guide>
- The model file and every command: <https://github.com/mollendorff-ai/forge/blob/main/docs/FEATURES.md>
- Every MCP tool and its arguments: <https://github.com/mollendorff-ai/forge/blob/main/docs/MCP.md>
