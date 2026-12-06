# ADR-086: The Claude Code Plugin Brings the Skill and the Server, and Never Fetches the Binary

**Status:** Accepted (2026-12-04) and built, by the features lane; the maintainer may revise it
**Date:** 2026-12-04
**For:** roadmap F-CLAUDE-PLUGIN. It builds on ADR-081 (`forge mcp`) and the skill `skills/forge-modelling`, and changes none of their decisions

---

## Context

The agent trials (F-MCP-WHEN) found that an agent uses Forge when it is installed with instructions that say when. Today the skill and the MCP server are two installs. A Claude Code plugin is one: `claude plugin marketplace add` and `claude plugin install`.

A trial plugin in an empty HOME showed that the skill lands and that `forge mcp` connects when `forge` is on the PATH. With no `forge` on the PATH, `claude mcp list` reports the server as failed (`Executable not found`), and nothing else breaks: the skill is still there.

## Decision

1. **`.claude-plugin/marketplace.json`** at the repository's root lists one plugin, `forge`, with `source: "./"` and `strict: false`, so the manifest is the marketplace entry. Its skill is `./skills/forge-modelling` itself, not a copy, and its MCP server is `forge mcp`. The server is declared in the entry and not in an `.mcp.json` at the root, which every Claude Code session working on Forge would load. Superseded by the addenda of 2026-12-06: the skill's plugin is `skills/`, named `mollendorff-forge`, and the server is a second plugin, `mollendorff-forge-mcp`.
2. **The plugin never fetches or installs the binary.** It has no hook, no script and no download. When `forge` is not on the PATH the server shows as not connected, the plugin's description says that the binary comes first, and the skill's first step (read the installer, then run it) installs it. A hook that downloads a program unasked is what a permission check is there to refuse, and a plugin that does it on install would do it without the person having read anything.
3. **The plugin's version is Cargo.toml's.** `validation/repo` holds the entry's `version` to it and checks that the skill path exists, so a release that does not change the entry fails the test. Since the addendum of 2026-12-06 the plugin's manifest carries the version too, held the same way. `docs/MAINTAINING.md` does not list the file yet (roadmap A-MAINTAINING-PLUGIN-VERSION); until it does, the first release after this fails `validation/repo` and the fix is to change the entry's version with the others.

## Why this and not a hook that installs forge

A `SessionStart` hook could run the installer when `forge` is missing, so one install gives a working server. It runs a download from the network at the start of a session, unasked, in every project, and the agent that is then told to use the tools has had no chance to read what ran. The skill already installs the binary after reading the installer, which is the same result with a person's consent in the loop. The cost is a second step for a person who installed the plugin first: the server is not connected until `forge` is installed and Claude Code restarted or the server reconnected.

## Limits

- A plugin served from this repository is a clone of it, so its cache holds the whole repository at the tag or branch the marketplace names. A smaller plugin would need its own repository. Superseded by the addendum below: the plugin's folder is `skills/`, and its cache holds that folder only.
- Anthropic's plugin directory is a submission by the maintainer, not something the build does.

## Addendum (2026-12-06): the plugin's folder is `skills/`

The maintainer submitted the plugin to Anthropic's plugin directory (roadmap F-PLUGIN-DIRECTORY). The directory's portal checks every file in the plugin's folder, and with `source: "./"` that folder was the whole repository (895 tracked files): the check ran out of time ("Checking the plugin took too long").

1. **The plugin's folder is `skills/`**, which holds the skill, the plugin's manifest and its icon, and nothing else. The manifest, `skills/.claude-plugin/plugin.json`, names the skill (`./forge-modelling`, still the repository's own and not a copy), the server (`forge mcp`), the version, the icon (`skills/.claude-plugin/icon.png`, Forge Studio's 512-pixel icon) and the hosts the skill's install steps reach (`install.sh` on GitHub, its releases and API, and crates.io for `cargo install`). `.claude-plugin/marketplace.json` lists it with `source: "./skills"`. Nothing moves: the skill's path, the guide's install lines and `npx skills add` are as before.
2. **Both files carry the version.** `validation/repo` (`metadata.rs`) holds each to `Cargo.toml`, and holds what git tracks under `skills/` to the skill, the manifest and the icon, so another file committed there fails the test before it reaches the directory's checks.
3. `claude plugin validate --profile directory --strict skills` passes with nothing to report.

## Addendum (2026-12-06, later): two plugins, the skill's named `mollendorff-forge`

With `skills/` as the folder, the directory's portal checked the plugin and refused three things:

- a local MCP server, which it takes only from a Verified organization, and the maintainer's is not one;
- the `network` field, which Claude Code does not read;
- the name `forge`, which a directory connector already has.

Decided by the maintainer:

1. **The plugin the directory lists is the skill alone**, named `mollendorff-forge` (the crate's name), in `skills/`. Its first step installs the binary and its commands do the work, which is how the agents of round D used Forge, five times in five.
2. **The server is a second plugin of the same marketplace**, `mollendorff-forge-mcp`, in `plugins/mollendorff-forge-mcp/`, whose manifest declares `forge mcp` and nothing else. A server declared only in the marketplace's entry, beside a manifest that has none, is not installed (tried with `strict` both ways), so it needs a plugin of its own.
3. **The install lines name both**: `/plugin install mollendorff-forge@forge` and `/plugin install mollendorff-forge-mcp@forge`.
4. **`metadata.rs` holds the rest**: both manifests at `Cargo.toml`'s version; the skill's manifest with no server and no `network`; each folder holding only what its manifest names.

