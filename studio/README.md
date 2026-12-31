# Forge Studio

Forge in your browser, phone first (ADR-056): **<https://forge.mollendorff.ai/>**

The first visit opens with a short welcome card: what the page is, and for an example of several models, the questions they answer (a tap opens one), each marked with its kind (a calculation, a simulation, a game, a decision tree…); a strip at the top of the Model view opens any of them later. Open one of the examples, a YAML file from your device, or an Excel workbook, and the model shows as cards: inputs to change, results with their formulas, tables, scenarios. Change a number and Forge calculates the model again. It is the same engine as the command line, running in the page as WebAssembly.

## What it does

- **Model:** the answer first, the results the model is about (what its decision chooses by and its simulation asks about, or else its last group of results other than its checks), each tapping through to its card; then inputs as sliders and fields, results with their formulas, tables, scenarios to apply, and a model's games (ADR-068): a payoff table with its equilibria marked, a tournament's ranking and matches, all worked out again when an input or a scenario changes, and under each game the results a formula can read, by name (`stag_hunt.even_mix.me.stag`), which the formula suggestions offer too. A formula can be changed on its card, with suggestions for names and functions; it is kept only when Forge accepts it, and otherwise Forge's message says why. A group's Add button adds an input, a formula or a table column, and a card's Delete removes it, after asking, with Undo offered until the next change; each change is kept only when Forge reads back exactly that change.
- **An uncertain model** (ADR-076): every card shows the plan, each uncertain input at its plan figure (Forge's `calculate` with `plan: true`); each result the simulation asks about has its range under it, P5 to P95 with the mean, a mark at the plan and the chance of each threshold, from `forge simulate` with the model's own runs and seed, worked out again a moment after each change; an input that is a distribution is a card with Forge's kinds and a field for each parameter, named as Forge's function list names them. The pill says how many inputs are ranges.
- **The other analyses:** a file that is a decision tree, real options, a bootstrap or a Bayesian network opens on a card drawn from its tool (ADR-077): the best choice and the plan, and where each choice changes as a chance tapped goes from 0 to 1 (ADR-084); the value of each option, the estimate and its intervals, and each node's chances, with what you have seen set by a tap.
- **Grid:** the model as a spreadsheet reads it, read-only. A tap shows a cell's formula and leads to its card. In a narrow window the list of scalars fits the screen and formula headings are cut short; a wide table scrolls inside its own card.
- **YAML:** the model's text, with Forge's formula colours, and suggestions for the keys of the model format and for names and functions inside a formula. On a phone the edit is applied with a button; above 900 px the editor sits beside the cards and a number typed in one changes the other.
- **Analyze:** goal seek, break-even, scenarios, a tornado, a simulation and budget against actual. **Tools:** the MCP server's tools, run on the open model.
- **Help:** a "?" on each heading opens a few sentences, the terms the section uses, an example to open and the manual on GitHub at the release that is running; while a formula or a key is typed, the line under the suggestions gives Forge's syntax and description for it (ADR-077).
- **Files:** the examples, opening and saving, and a link to the open model (below). A link can open one model of an example set (it asks first when it would replace files of your own): `?example=bagel` opens the bagel's plan, and `?example=bagel&model=price_war.yaml` its price war, as Files' Open button would (a file the set does not have opens the set's own model). Save opens the share sheet on an iPhone or iPad (Save to Files, iCloud Drive) for the model's YAML or its Excel workbook.

## Your model stays on your device

There is no server doing the work: the page runs `forge-wasm` (ADR-055) in a background worker, and nothing you type is sent anywhere. There are no accounts, no cookies and no analytics. Your files are kept in the browser's storage on your device until you save them. GitHub Pages serves the page, so GitHub sees that it was downloaded, as with any website.

The page's Content Security Policy (`index.html`, ADR-080) holds it to that: it runs only its own scripts and can make requests only to its own address, so nothing on the page could send a model elsewhere.

## A link that carries a model

A lesson, an AI's answer or a person can hand a model over with a link (ADR-080). The model goes after the `#`, which a browser never sends to a server, so it reaches the tab that opens the link and nothing else:

```text
https://forge.mollendorff.ai/#name=bagel.yaml&gzip=H4sI…&name=costs.yaml&yaml=…
```

- `yaml=` is a file's text, percent-encoded (`encodeURIComponent`), for a link written by hand or by an AI.
- `gzip=` is the text gzipped, in base64url, about a third as long: `gzip -9c model.yaml | base64 | tr '+/' '-_' | tr -d '=\n'`. Files' Copy writes this form, for the main model and the files it includes.
- `name=` names the next file; without it, a file is `model.yaml`. The first file is the main model.

Studio removes the link from the address bar once it has read it, and keeps the model in the browser's storage, as a file opened from the device. When the open files are your own, or an example you have edited, it asks before the link replaces them. A link that cannot be read is named, with what is wrong, and what was open stays open. Anyone who has a link has its model, and a link opened stays in the browser's history like any address.

It also works offline. Once Forge is running, the page keeps its own files on the device (`sw.js`), so Studio opens and calculates without a connection, and on an iPhone it can be added to the Home Screen (Share, Add to Home Screen) to open like an app. A new release replaces the files the next time Studio is opened after being closed, never half of each, so close it fully and open it again to get one.

## How it is built

Every number is Forge's. The page reads no YAML itself: a change on a card is written into that line of the YAML, comments and all, and Forge calculates the files again.

| File | What it holds |
| --- | --- |
| `index.html`, `studio.css` | The page |
| `app.js` | The six views and their events, storage, routing and the layout; the parts below are its modules |
| `state.js` | The page's state and what every view reads of it: a name's group and leaf, a value as Forge answered it and formatted, a formula's place, the function list and the game templates |
| `answer.js` | The answer card above the groups: the scalar `decision:` chooses by and the simulation's outputs, as Forge's `model` names them, or else the main file's last group of results that is not a group named `check` or `checks`; each row is the number on its card and taps through to it |
| `chance.js` | How likely a result is to pass a figure, on Analyze's simulation and under a range on its card: Forge's `edit` asks the threshold (`add_threshold`) of the files in memory and `simulate` answers it; Keep it writes the same change |
| `cards.js` | The Model view's cards: a group's inputs and results, a table's columns, `report`'s side-by-side tables and the game cards, and what is drawn again with each answer |
| `edit.js` | A formula edited on its card, and an element added or deleted, each written by Forge's `edit` (ADR-075) |
| `newmodel.js` | New model, on the welcome card and on Files: a group and its first input make a model of one line (Forge's `edit` cannot add to an empty model), with Add open on the group |
| `grid.js` | The grid view: the model as a spreadsheet reads it, and the sheet a cell opens |
| `analyze.js` | The Analyze view: surprises, goal seek and break-even, scenarios, the tornado, the simulation and budget against actual |
| `forge.js`, `worker.js` | The only way to a number: `call(tool, request)` to forge-wasm, in a worker |
| `text.js` | The editor's colours (and `esc`): colouring the YAML with the VS Code grammar's rules (`formula-rules.json`, written by `build.mjs` from `editors/vscode/syntaxes/`) |
| `help.js`, `help.json` | The "?" on each heading and its sheet (the text is `help.json`; the manual is linked on GitHub at the running release's tag), and the line under the suggestions with Forge's own syntax and description of a function or a key (ADR-077) |
| `link.js` | A link that carries a model after the # (ADR-080): reading one, making one, and asking before one replaces your files |
| `tools.js` | The Tools view: the MCP server's tools, the request each is shown with, and an answer shown whole |
| `games.js` | The game cards: payoff tables, equilibria, tournaments and dynamics, drawn from `game`'s answer (ADR-068, ADR-073) |
| `decision.js` | A model's decision on the simulate card (ADR-083): each option's mean and share, the best choice, the EVPI and each input's value largest first, in "about" figures, from `simulate`'s `decision`; the ranges send `decision: false` |
| `analyses.js` | A decision tree, real options, a bootstrap and a Bayesian network drawn on the Model view from their tools' answers, each number with the place in the answer it comes from (ADR-077); a tree's chance tapped is varied (ADR-084) |
| `uncertain.js` | An uncertain model (ADR-076): the ranges under the outputs from `simulate`, each number with the place in the answer it comes from, when they are worked out again, the distribution card from Forge's function list, and Analyze's scenarios reason |
| `sets.js` | A set's models: its questions on the welcome card, the strip, and each model's kind from Forge's `model` answer (ADR-077) |
| `suggest.js` | What to offer while a formula or a key is typed: names from the model and the games' results from Forge's `calculate`, functions from Forge's own list, keys from Forge's schema (the page keeps no list of its own) |
| `format.js` | How numbers look on screen: one rule (`isPercent`) for when a number is a percentage, by the model's unit first |
| `build.mjs` | Puts the page, forge-wasm and the example sets in one folder |
| `sw.js`, `manifest.webmanifest` | Offline and Add to Home Screen: the page keeps its own files on the device |
| `screenshots.mjs` | Makes the screenshots in the main README from the page itself, and with a third argument those of [the Studio guide](../docs/guide/studio.md) (`docs/guide/img`) |

## Building it

```bash
cargo build -p forge-wasm --profile wasm --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir forge-wasm/pkg-web target/wasm32-unknown-unknown/wasm/forge_wasm.wasm
node studio/build.mjs forge-wasm/pkg-web studio-site
```

`studio-site` is a static site. Serve it over HTTP (a worker and `fetch` do not run from `file://`), for example `python3 -m http.server -d studio-site`.

## Where it is published

At <https://forge.mollendorff.ai/>, on GitHub Pages (the old `mollendorff-ai.github.io/forge/` address redirects there), after each release: the Release workflow starts `.github/workflows/pages.yml` with its tag. The page's status pill shows the Forge version it runs. The workflow builds at the release's tag, deploys, and then opens the published address in a headless browser (`tests/live.mjs`): the version must be the release's and the bagel example's `year.profit` must be 786.32.

Pages is switched on once, by an administrator: Settings, Pages, Source: GitHub Actions. To publish by hand, run the workflow from the Actions tab with a tag or a branch; it defaults to `main`. Releases up to v10.0.0-rc.13 predate Studio and cannot be published. The page uses relative paths only, so a custom domain needs no change to the files.

## How it is checked

All of these but `live.mjs` (run by `pages.yml` after a release) run in CI, in the `forge-wasm` job, which keeps the built site as the `forge-studio` artifact. Most of them compare what the page shows with what Forge returns for every example, so they check the page against the engine, not against a number someone typed.

| Test | What it checks |
| --- | --- |
| `no-engine.mjs` | No file of the page loads a YAML library or implements what Forge calculates |
| `screen.mjs` | Every scalar on screen equals `forge calculate` run natively for that model, and the same with a scenario applied (`expected.json` comes from `cargo run -p forge-wasm --release --example expected`) |
| `games.mjs` | The bagel's price war: every payoff cell, the equilibria marked, the tournament's ranking, scores, stable players and matches are what `forge game` answers, in the plan and both scenarios; an input typed on a card moves them; Tools runs `forge_game` and shows its whole answer, the tool's JSON, with Copy and Download. The Games set: every game of its ten files is Forge's, each equilibrium with its chances and stability, and the stag hunt's scenario and a typed cost move its mixed equilibrium. A game of five players alike is drawn by count, each number every player's payoff in Forge's cells there, its pure equilibria by split (6 at r = 5 for the public goods game's 32); the dynamics end at Forge's shares (hawks at 2/3, the stag hunt all stag, or all hare in `few_stags`), and the chart's pointer shows a generation of Forge's path. The acquisition's sealed bids (`deal_game.yaml`): both pure equilibria marked, and only both at 30% in its scenario. A link with `model=` opens the price war on its games, and a file the set does not have opens the set's own model |
| `scenarios.mjs` | The acquisition's Analyze table has the weighted scenarios Forge returns and names the ones without a probability; a model whose only scenario has none gets Forge's reason (ADR-067, ADR-076) |
| `expect.mjs` | On the stag hunt, each result with an `expect:` shows it as Forge's `calculate` reports it, in the plan and under a scenario, marked when they differ; an input typed that moves a result away from it is kept (ADR-074) |
| `grid.mjs` | Every cell of every table and every scalar in the Grid tab is what Forge returns, with its formula; a tap leads to the card; at 320 and 390 px the list of scalars fits |
| `formats.mjs` | A `format:` on screen: the bagel's price, margin, season and dozens, and the rolling forecast's date, percentages and counts, are the text Forge gives on the cards and in the grid, with the values underneath unchanged |
| `formulas.mjs` | A formula changed on its card is Forge's `edit`: it changes its one line and nothing else, in every example; an invalid formula is refused with Forge's message, a typo's suggestion in its first line, and the file stays as it was (the bytes for each way YAML writes a value are held by the tests of `src/edit/text.rs`) |
| `elements.mjs` | An input, a formula and a column added to every group and table of every example, then deleted: only the new lines, and the file back byte for byte; a delete is undone or its offer dismissed, refusals leave it as it was, and a refused delete says first which formula uses the name, with a link to its card |
| `suggest.mjs`, `yamlformula.mjs`, `keys.mjs` | The first letters of every name, function and key in every example are offered at their place (a few more for a name a game's results crowd out of the 16 offered) (on a card, in the Add form and in the YAML editor), only Forge's functions and the schema's keys are offered, and nothing inside a text, a number, a comment or after a colon |
| `excel.mjs`, `save.mjs` | The workbook Studio downloads is the one `forge export` writes, part by part; a workbook `forge export` wrote opens in Studio and calculates to the same numbers; Save shares the model's files and the workbook within the tap Safari requires |
| `offline.mjs` | Every file is kept on the device, the page opens and calculates with the connection cut, and a later release replaces the cache once Studio has been closed |
| `layout.mjs` | No view scrolls sideways at 320 px; at 1440 x 900 the editor and the cards are side by side and follow each other, the divider moves, either side hides |
| `highlight.mjs`, `format.mjs`, `refusal.mjs` | The formula colours are the VS Code extension's rules, unchanged; the percent rule and how typed numbers are read; a refused change shown in Forge's words without the command line's wrapping, the failed formula first and the names not calculated folded, a refused delete saying which formulas use the name |
| `newmodel.mjs` | New model from a first visit: a bad name and a bad value are refused, one input makes the model, Add is open on its group, a formula calculates (`=price * 2` is 80), a reload keeps it, and Files offers New model |
| `welcome.mjs` | A first visit shows the welcome card (a set's questions, or a single model's three tips), the model still recalculates under it, Got it keeps it away after a reload, and the Files tab brings it back |
| `analyses.mjs` | Every example file that is a decision tree, real options, a bootstrap or a Bayesian network opens on a card whose every number is its tool's, at the place in the answer the card names; on a network a state tapped is evidence, as the tool answers it, and tapped again is not; no card is wider than 390 px. In a scenario chosen on the Model view, a network's card is the tool's in that scenario, with and without evidence, and the recession of the lender's loan gives the file's own 865/1254 by hand. On a tree a chance tapped gives the tool's switches with `vary`, and tapped again none; settlement.yaml, opened from a link, changes at the root at 85/130 (65.38%); a chance with no other branch to give way says why and keeps the tree, and a chance renamed in the editor once tapped is asked no more |
| `insights.mjs` | The Analyze card's findings on the bagel's simulated shop, its price war and its first month are the `insights` tool's, in its order, each with its sentence and its command; every count of what was checked and every name not checked is the tool's; the first month gives no finding and says so; a price typed on the Model view is in the answer; the Tools tab's `forge_insights` answers the same |
| `help.mjs` | Every entry of `help.json` links a document of this repository and a heading in it, by GitHub's rule for anchors, and is opened by a "?" on some heading; a sheet links the manual at the running release's tag and opens its example; under a function or a key being typed, Forge's syntax and description |
| `decision.mjs` | The summer stall (`decision/stall.yaml`, opened by a link after the #) on Analyze: after the simulation, each option's mean and share, the best choice, the EVPI and each input's value largest first are `simulate`'s `decision` for the same runs and seed (the stall by hand: open best, EVPI 1,500, the weather worth all of it, the common cost nothing), with the note below 5,000 runs; the same model with no decision has none of it |
| `uncertain.mjs` | Every uncertain model of the example sets (until the first ranges arrive the note says they are being worked out): every scalar on screen is `forge calculate --plan`'s natively and the pill says how many inputs are ranges; every number of every range, and each distribution's mean, is `forge simulate`'s natively with the model's own settings; each distribution card has Forge's kinds and parameter names. On the bagel, a typed input dims the range and the new one is simulate's, only the last of two quick changes is kept, a distribution's parameter and kind are written, and Analyze lists the outputs in the model's order (`expected.json` gives the native answers) |
| `link.mjs` | A link that carries a model after the # (ADR-080): the mortgage, the bagel shop with its costs and the starter model open from links in both forms with every scalar `forge calculate`'s natively; the link leaves the address bar and a reload keeps the model; a link, or `?example=`, over your own files asks first; nine broken links each say what is wrong and keep what was open; Files' Copy makes a link that opens the same model in another browser; a link's HTML is drawn as text, the Content Security Policy stops an inline handler and a request to another server and blocks nothing else; and no request the server sees carries any part of a model |
| `templates.mjs` | "Add a game" on the bagel: the templates offered are Forge's, each added under a name gives the games `game` answers for the files `edit` wrote and puts the model in a format with games, and a name in use is refused with Forge's message |
| `gameedit.mjs` | A game edited on its card (inspection game, price war): the names "change this game" offers are Forge's; a strategy added, a player renamed, a strategy deleted and a tournament's player added give the cards of `game` for the files `edit` wrote; a change Forge refuses shows Forge's own first failure, as `refusal.js` reads it, the others folded |
| `sets.mjs` | A set of several models lists them as questions on the welcome card, each with the kind of model Forge's `model` says its file is; a question, a chip of the strip at the top of the Model view and Files open each model of every such set (ADR-077) |
| `live.mjs` | After each release, the published page runs the release's Forge and the bagel example's `year.profit` is 786.32 |

Run one with `node studio/tests/<name>.mjs studio-site` (after `npm ci` here, which installs what `package-lock.json` names, as CI does); `no-engine.mjs`, `format.mjs`, `refusal.mjs` and `highlight.mjs` need no built site. `screen.mjs`, `uncertain.mjs` and `link.mjs` also take `forge-wasm/expected.json`, `excel.mjs` and `save.mjs` the folder of workbooks `forge export` wrote (`forge-wasm/xlsx`), and `layout.mjs` a folder for its screenshots, as in `.github/workflows/ci.yml`.
