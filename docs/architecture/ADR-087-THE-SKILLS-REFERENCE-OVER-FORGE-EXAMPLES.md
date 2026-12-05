# ADR-087: The Skill's Reference and the Questions' Models Are Served by `forge_examples`

**Status:** Accepted (2026-12-05) and built, by the features lane; the maintainer may revise it
**Date:** 2026-12-05
**For:** roadmap F-MCP-REFERENCE. It builds on ADR-081 (every tool over REST) and the skill `skills/forge-modelling`, and changes none of their decisions

---

## Context

The skill has `references/yaml.md`: a short model for each kind of question, with the command that answers it, run by `validation/repo`. An agent that reaches Forge through the MCP Registry has the server and not the skill. It has `forge_schema` (43 KB for 5.7.0) and `forge_examples`, whose list has no model of the questions in `examples/questions/`. An agent of another company (Grok) wrote its YAML by trial and error.

The tool list is near its ceiling (`the_tool_list_stays_short`, 28,000 bytes). MCP resources and prompts are not counted in it.

## Decision

1. **`forge_examples` serves it.** `name: "reference"` answers the skill's `references/yaml.md` as it is (`content`, Markdown), and the list starts with it. The seven models of `examples/questions/` are examples of the catalog (`job-offer`, `mortgage-or-tfsa`, `food-truck`, `price-cut`, `settlement` and the two `-decision` ones), each with the command that runs it, over the command line (`forge examples job-offer`), MCP, REST and the browser module alike.
2. **The text is the skill's file, not a copy.** It is embedded with `include_str!` from `skills/forge-modelling/references/yaml.md`, so what `validation/repo` runs is what is served, and a test holds the two byte for byte. The file is let into the crates.io package (`Cargo.toml`'s `exclude` drops `*.md` otherwise, and the build of the package would not find it). A model added to `examples/questions/` and left out of the catalog fails a test.
3. **The server's instructions say to read it** before a first model, with `forge_schema` `summary: true` (F-SCHEMA-SUMMARY).

## Why not MCP resources and a prompt

Resources are the protocol's own way to offer a document, and they cost nothing in the tool list. But a client has to list and read them itself: many clients call tools and never touch resources, and a prompt is a command a person picks. An agent that reads the tool list reads `forge_examples`, and its description says what `reference` is. The tool is the one route every client has, REST and the browser module get it with no work, and an agent that does read resources loses nothing. A resource is a small addition later (`list_resources` and `read_resource` over the same text) if a client asks for it.

## Limits

- The reference is 9.6 KB of Markdown in one answer. It is read once, before a first model.
- Over REST and the browser module the reference is in `examples` as well, which `forge examples` on the command line does not print: the command line has the skill's file in the repository.
- Each question model is the file as written, with its comments (which name the commands that run it, from the examples folder).
