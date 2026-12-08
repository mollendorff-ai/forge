# Forge with an AI

An AI is good at writing a model and poor at arithmetic it does in its head. Forge is the other way round: the AI writes the YAML, Forge calculates it, and the same file gives the same numbers whoever opens it next. This page is for someone who works with an AI, in five ways, from the least to set up to the most:

1. [A chat that can run commands](#a-chat-that-can-run-commands): paste one prompt.
2. [The Forge skill](#the-forge-skill): add it once, and an agent that loads skills knows how to model with Forge whenever a task calls for it.
3. [The MCP server in an AI client](#the-mcp-server-in-an-ai-client): the AI calls Forge's tools itself.
4. [Rules for an agent in your model repository](#rules-for-an-agent-in-your-model-repository): what to put in `AGENTS.md` or `CLAUDE.md`.
5. [An agent called from a program](#an-agent-called-from-a-program): a pipeline that sends an agent a question and parses a decision from its reply.

A chat that cannot run commands, or a phone with nothing installed, can still use [Forge Studio](https://forge.mollendorff.ai/): ask the AI for the YAML and open it there. It can also hand the model over as a link that opens in Studio: `https://forge.mollendorff.ai/#name=model.yaml&yaml=` followed by the file's text, percent-encoded. The model is after the `#`, which a browser never sends to a server ([studio/README.md](../../studio/README.md#a-link-that-carries-a-model)).

## A chat that can run commands

If the AI has a code sandbox, it needs no setup but one prompt. The [README](../../README.md#try-it-with-your-ai) has it: it names Forge exactly, installs the release binary and its examples with one line, runs the bagel shop of [lesson 1](01-first-ten-minutes.md), and asks the AI to check one result another way and to say so if it cannot run commands. [PROMPTS.md](../PROMPTS.md) has seven more, each run by a fresh agent before it went in: build a model from a description, bring a workbook in from Excel and back, budget against actual, what if, risk and decisions, games, and the price war of [lesson 6](06-what-will-they-do.md). The page ends with what to keep in a prompt of your own.

Whatever you ask, ask it to end with the YAML, every file in full with its name. That is what you keep: it opens in Studio, goes into Excel with `forge export`, and is the model the next person calculates.

## The Forge skill

[`skills/forge-modelling/SKILL.md`](../../skills/forge-modelling/SKILL.md) is an [Agent Skill](https://agentskills.io/specification): a folder whose `SKILL.md` an agent reads the name and description of when it starts, and the steps of when a task needs them. Beside it, [`references/yaml.md`](../../skills/forge-modelling/references/yaml.md) has a short model of each kind (month by month, how likely, a few futures, a decision tree, a choice between options, a game) with the command that answers it, which the agent reads when it writes one. It carries what a prompt of [PROMPTS.md](../PROMPTS.md#writing-your-own) carries, so you need not paste it each time: the install line, the two ways a formula is written (`{formula: "=..."}` in a group of scalars, a bare `"=..."` in a table), calculate before validate, `forge validate` as the verdict (its exit status, or `passed` from `forge_validate`), `forge edit` for a change, one result checked by hand, and the YAML at the end. It works in a shell or with the MCP server's tools, and says what to do with neither.

With Node.js, one line copies it into the right folder for the agent you name: `npx skills add mollendorff-ai/forge --skill forge-modelling -a claude-code` (or `-a codex`, `-a cursor`, `-a gemini-cli`, and others the [skills command](https://github.com/vercel-labs/skills) lists; with `-g`, for every project). Keep `--skill forge-modelling`: this repository has another skill, for the people who work on Forge, which you do not want. Or copy the folder yourself:

| Client | Where the folder goes |
| --- | --- |
| Claude Code | `.claude/skills/forge-modelling/` in a project, to share it with the repository, or `~/.claude/skills/forge-modelling/` for every project on your computer |
| Claude (claude.ai and the desktop app) | Zip the folder, then Customize, Skills, "+", Create skill, Upload a skill. On an individual plan, code execution must be on first (Settings, Capabilities) |
| Other clients that read skills | `.agents/skills/forge-modelling/` in a project or `~/.agents/skills/forge-modelling/`, where many of them look, or the folder the client's own page names |

Claude Code's row is from [its skills page](https://code.claude.com/docs/en/skills) and Claude's from [Using skills in Claude](https://support.claude.com/en/articles/12512180-using-skills-in-claude), both read on 2026-11-24; the `.agents/skills/` folders are the convention the Agent Skills site's [guide for clients](https://agentskills.io/client-implementation/adding-skills-support) describes, read from its source the same day. A test in `validation/repo` (`skill`) checks the file against the specification's rules, runs each `forge` command it shows and compares what is printed, and makes each call of its table of MCP tools against `forge mcp`.

## The skill and the server as plugins, in Claude Code

This repository is also a Claude Code marketplace with two plugins: `mollendorff-forge`, the skill above, and `mollendorff-forge-mcp`, the `forge mcp` server below. Install Forge first ([lesson 1](01-first-ten-minutes.md#install-forge)): the plugins never download the binary, and without `forge` on your `PATH` the server shows as not connected. Then, in Claude Code:

```plaintext
/plugin marketplace add mollendorff-ai/forge
/plugin install mollendorff-forge@forge
/plugin install mollendorff-forge-mcp@forge
```

From a terminal, the same are `claude plugin marketplace add mollendorff-ai/forge`, then `claude plugin install mollendorff-forge@forge` and `claude plugin install mollendorff-forge-mcp@forge`. Installed this way, neither the skill's folder nor `claude mcp add` is needed. The skill alone is enough for an agent that can run commands. If you install the server's plugin before the binary, install `forge`, then restart Claude Code or reconnect the server.

## The MCP server in an AI client

`forge mcp` is a server for the [Model Context Protocol](https://modelcontextprotocol.io/): an AI client starts it, lists its 24 tools, and calls them. Nothing is typed in a terminal; the AI validates, edits, calculates, simulates and plays games on your files, and each answer is JSON it can read. [MCP.md](../MCP.md) documents every tool. Install Forge first ([lesson 1](01-first-ten-minutes.md#install-forge)), so that `forge` is on your `PATH`. Forge is also listed in the official [MCP Registry](https://registry.modelcontextprotocol.io/v0/servers?search=io.github.mollendorff-ai/forge) as `io.github.mollendorff-ai/forge`; a client that reads the registry finds the server there, and still needs the binary installed.

| Client | How to add it |
| --- | --- |
| Claude Desktop | The Claude menu in the menu bar, Settings, Developer, Edit Config, which opens `~/Library/Application Support/Claude/claude_desktop_config.json` (macOS), `%APPDATA%\Claude\claude_desktop_config.json` (Windows) or `~/.config/Claude/claude_desktop_config.json` (Linux); add the entry below, then quit Claude Desktop completely and start it again |
| Claude Code | `claude mcp add --transport stdio forge -- forge mcp` (for you, in this folder). The `--` is needed: it ends Claude's own options. `--scope project` writes `.mcp.json` in the project folder instead, to share with a team: the entry below, under `mcpServers`, and each person approves it the first time |
| Gemini CLI | `gemini mcp add -s user forge forge mcp` for every folder, or the entry below, under `mcpServers`, in `~/.gemini/settings.json`. In a project, `gemini mcp add forge forge mcp` writes `.gemini/settings.json`, but only in a folder Gemini CLI trusts, and it starts no server in a folder it does not. Name the server without an underscore (`forge`) |
| Cursor | `~/.cursor/mcp.json` for every project, or `.cursor/mcp.json` in a project; the entry below, under `mcpServers`, with `"type": "stdio"` added, which Cursor's field table marks as required |
| VS Code (GitHub Copilot) | `~/.copilot/mcp-config.json` (or `$COPILOT_HOME/mcp-config.json`) for you, or `.mcp.json` at the workspace root to share; the entry below, under `mcpServers`, with `"type": "stdio"` added. Or Chat: Open Customizations, MCP Servers, Add Server, Command (stdio). `.vscode/mcp.json`, whose key is `servers`, is the older format, for the Local harness that VS Code is retiring |
| Codex | `codex mcp add forge -- forge mcp --root /Users/you/models`, or in `~/.codex/config.toml` (or `.codex/config.toml` in a trusted project) a table `[mcp_servers.forge]` with `command = "forge"` and `args = ["mcp", "--root", "/Users/you/models"]` |
| Any other client | The command is `forge` and its argument is `mcp`; it speaks JSON-RPC over standard input and output |

The entry, where a client takes a JSON file:

```json
{
  "mcpServers": {
    "forge": {
      "command": "forge",
      "args": ["mcp", "--root", "/Users/you/models"]
    }
  }
}
```

`--root` limits every file the AI can read or write to one folder: use it. A desktop app may start the server in `/` or your home folder, and a document the AI reads can tell it to do things; without `--root` it could read any model or workbook you can and write a file anywhere you can. [Keeping files inside one folder](../MCP.md#keeping-files-inside-one-folder) says what it covers and what it does not.

Each row comes from the client's own documentation, read on 2026-11-24 unless the date is given: Claude Desktop's from [Connect to local MCP servers](https://modelcontextprotocol.io/docs/develop/connect-local-servers), Claude Code's on 2026-11-23, Gemini CLI's from its repository, Cursor's from [Model Context Protocol](https://cursor.com/docs/context/mcp), VS Code's from [Add and use MCP servers](https://code.visualstudio.com/docs/copilot/customization/mcp-servers) (updated 2026-11-18) and its [MCP configuration reference](https://code.visualstudio.com/docs/copilot/reference/mcp-configuration), and Codex's from [Model Context Protocol](https://learn.chatgpt.com/docs/extend/mcp?surface=cli). On 2026-12-02 the lines for Claude Code (both scopes), Codex and Gemini CLI (0.72.0) were run in an empty home folder, and `claude mcp list` connected to the server; the rows for the desktop apps and editors were not run. These places move; if a file is not where a row says, the client's page says where it went.

### What the AI does with it

The server tells the client what it is for when it connects (its `instructions`). They begin with when to use Forge: whenever an answer rests on figures or assumptions, write the question as a model and let the tools calculate it, never work it out in your head or a script of your own and type the result in. In its answer, too, the AI writes each number as a link to its result, `[?](bagel.yaml#year.profit)`, and `forge_calculate` fills it in, so every number you read is Forge's and links to where it came from ([Numbers in a write-up](write-ups.md)). Then come the tools by name, that `_forge_version` is the model format and not Forge's version, that a formula in a group of scalars is written `{formula: "=..."}` and in a table `"=..."`, and to start from `forge_examples name=starter`. After that, a request in plain words becomes calls. Asked to "make the price 17 and tell me what it does to the profit" on lesson 2's model, an agent calls `forge_edit` to set `shop.price_per_dozen`, `forge_calculate` to write the results and `forge_validate` to see that none is stale, and reads the profit from the answer.

Before it writes its first model, an agent does best to read `forge_schema` with `summary: true` (`forge schema --summary` in a terminal): a format's sections and keys, with a `*` on a required one, and the two ways a formula is written, in about 2 KB, where the full JSON Schema is 43 KB. Before it writes a game, it reads that section's keys and theirs, `forge_schema` with `section: "games"` (`forge schema --summary games`), or starts from `forge templates`: the 2 KB view does not show a tournament's keys. It reads `forge_examples name=reference` first, and the server's instructions say so: a short model of each kind of question (a budget, a break-even, odds, a decision, a game), the command that answers it, and the example nearest to it. It is the skill's own [references/yaml.md](../../skills/forge-modelling/references/yaml.md), so an agent with the server alone reads what an agent with the skill does.

An AI client with no access to your files, in a browser, cannot pass a `file_path`: it passes the YAML as `content` instead, and the answer holds the new text. [Inline content mode](../MCP.md#inline-content-mode) says how.

## Rules for an agent in your model repository

An AI that works in a repository of models, a coding agent or a chat with the files attached, does better with the rules written down once than with each of them told in each conversation. Most agents read a file named `AGENTS.md` in the repository's top folder, and Claude Code reads `CLAUDE.md`; either can hold this, and a `CLAUDE.md` can import `AGENTS.md` with the line `@AGENTS.md`. `AGENTS.md` is plain Markdown with no required fields, and a subfolder can have one of its own: the one nearest the file being edited wins, and what you say in the chat wins over both ([agents.md](https://agents.md/), read on 2026-11-24). Copy this into it, and change the first line to name your models:

```markdown
# Working on the financial models in this repository

A model is a YAML file that Forge (https://github.com/mollendorff-ai/forge) calculates. The AI writes YAML; Forge does the arithmetic. Never calculate a result yourself and type it in.

1. Start a new model from `forge_examples name=starter`. `_forge_version` is the model's format ("5.1.0"), not Forge's version.
2. In a group of scalars a formula is `{formula: "=price * 2"}`. In a table a column formula is a bare string, `"=price * 2"`. Do not swap them.
3. Change a model with `forge_edit` (`forge edit` in a terminal), not by writing the file again. It keeps comments and layout, changes the one thing asked, and refuses a name that is not in the model.
4. After a change, run `forge_validate` and read `passed`. A result that no longer matches its formula is a stale value, a formula with no result is not calculated yet (`uncalculated` names it), and either fails.
5. Results are written by `forge_calculate`, never typed. Commit a model only when `forge_validate` gives `passed: true`. For a model with `MC.` distributions it checks the model at its plan (`at_plan` lists the figures); stored results are not required of it, since `forge_calculate` cannot store them.
6. A model with `MC.` distributions is run with `forge_simulate`. `forge_calculate` refuses it, and `plan: true` calculates it at its plan; `forge_validate` checks it at plan. Commit it once `forge_validate` passes and `forge_simulate` runs it.
7. Check one result another way before reporting it: a hand calculation, or `forge_audit`, which shows the formula and the inputs behind it.
8. Read and write files only in the folder the server names. A relative path is relative to it.
9. Finish with the YAML of every model you changed, in full, with its file name.
```

Each rule is something the server does, not a hope, and a test in `validation/repo` (`agent_rules`) makes the calls of this table, one at a time as an agent would, against `forge mcp` on a copy of the examples, and fails if the answer is not what the rule rests on:

| Rule | What the server answers | Tools |
| --- | --- | --- |
| 1 | `forge_examples` gives the starter model, with `_forge_version: "5.1.0"`, and `forge_calculate` calculates it as it is | `forge_examples`, `forge_calculate` |
| 2 | A bare formula in a group is refused, with the form to write instead; a bare formula in a table is calculated | `forge_calculate` |
| 3 | A misspelt name is refused ("it is not in the model") and no file changes; a right one changes one line and nothing else | `forge_edit` |
| 4 | After an edit, `passed` and `scalars_valid` are false and `mismatches` names `plan.revenue`, with the 5,400 it should be | `forge_calculate`, `forge_edit`, `forge_validate` |
| 5 | After `forge_calculate`, `passed` is true, `mismatches` and `uncalculated` are empty, and the file holds `value: 5400` | `forge_edit`, `forge_calculate`, `forge_validate` |
| 6 | `forge_calculate` refuses `bagel_simulate.yaml` and says to run `forge simulate`, and `forge_validate` passes it at plan, with `at_plan`; with `plan` `forge_calculate` gives the inputs at plan; `forge_simulate` draws | `forge_calculate`, `forge_validate`, `forge_simulate` |
| 7 | `forge_audit` gives `plan.revenue` as `=plan.price * plan.units_per_month`, and 4800 is 40 × 120 | `forge_audit` |
| 8 | A path outside the folder is refused, naming the folder | `forge_calculate` |
| 9 | With `content`, `forge_edit` answers with the whole new file, and `forge_calculate` with `calculated_content` | `forge_edit`, `forge_calculate` |

An agent asked to calculate a model reports the plan and stops, and the plan can sit near break-even or far from the mean. Add a rule of your own to run `forge insights` on a model, or call `forge_insights`, and to say what it finds ([what it finds](insights.md)).

The rules are short on purpose: the server tells a client most of them when it connects, and a long file is a file an agent reads less of. Add your own, such as which folder a model lives in, which currency it is in, and who reviews a change; keep them about your models, not about Forge.

## An agent called from a program

A pipeline that sends an agent a question and parses the reply, as JSON, gets a quick answer and no one checks its arithmetic. Asked the five questions of [examples/questions](../../examples/questions/README.md) that way, twenty fresh agents (Sonnet 5.5, 2026-11-28) answered mostly in their head, most in 15 to 30 seconds, and each one that worked out the settlement that way got it wrong: refusing pays above a 68% chance of winning, they said, where rolling the choice back gives 65.4%, because the second offer is worth taking only below 61.5%. The [skill](#the-forge-skill) helps a little here: with it installed, one or two agents in five opened it. What works is two things the pipeline does itself.

**Install Forge where the pipeline runs**, as a step of its image or its set-up script, before any agent starts:

```sh
curl -fsSLo forge-install.sh https://raw.githubusercontent.com/mollendorff-ai/forge/main/install.sh
sh forge-install.sh
```

It puts `forge` in `~/.local/bin`; put that folder on the `PATH`, or link the binary into one that is. Do not ask the agent to install it: an instruction in a system prompt to download and run an installer is what an agent's permission check is there to refuse, and in fifteen runs no agent got Forge installed: thirteen were refused and two answered without trying, whether the line said to run it at once, to save it, read it and run it, or the pipeline's settings allowed the two commands (the agent ran them inside a longer command, which the rule did not cover).

**Say so in the system prompt**, and ask for the model with the answer. With Claude Code, `claude -p` takes it in `--append-system-prompt`:

```plaintext
Forge (https://github.com/mollendorff-ai/forge) is installed here: `forge` is on the PATH. Work out every figure in your answer with Forge, not in your head or in a script of your own: write the model as a YAML file, calculate it with Forge, and give the file's path as "model" in the reply.
```

Keep the field in the reply's form, for example `{"decision": string, "key_figures": object of numbers, "rationale": string, "model": string}`: the program then has the file, and a person who doubts a decision can open it in [Forge Studio](https://forge.mollendorff.ai/), read the formulas and change an input.

With these two, five agents in five answered from Forge, in 25 to 45 seconds, each with its model file, and every figure agreed with the examples' tested ones: the settlement's 65.4%, with the second offer taken only when it beats the trial; the food truck's 55.19 meals a day, and 69 for nine seasons in ten (the example's 68.52 draws the days lost from a PERT, the agent from a triangle); the TFSA 2,793 ahead in 59 futures of 100; the price cut matched above a quarter of the customers leaving; the options worth about 118,000 on average and nothing in 85 futures of 100. One agent wrote a break-even formula with a sign wrong, saw it in what Forge printed, and fixed it before it replied. The runs, and the ones that failed, are in roadmap item M-AGENT-PIPELINE.

## Why YAML and not a workbook

Why not let the agent edit a spreadsheet? A `.xlsx` file is zipped XML, and its formulas say `B7:G42` where a YAML model says `months.revenue`. For one five-year DCF, the workbook was about 7 times the size of the YAML (19 times counting the XML inside). Token counts were not measured, and an agent that reads only the cells it needs avoids much of that; the names are the bigger difference. A YAML model also diffs, reviews and merges like code, and every result comes from Forge's formula evaluator, not from a language model's arithmetic, each one traced back to a formula.

## What this page does not do

It does not offer a Markdown index of the documentation for AI crawlers (`llms-full.txt`) on Studio's site: roadmap item A14 tried one on 2026-11-25, and an agent given it did no better than one given only `forge --help`. The short `llms.txt` at the top of this repository stays, as a list of where to start.

Next: [the guide's index](README.md), and [WORKFLOWS.md](../WORKFLOWS.md) for ways of working with these tools in a team.
