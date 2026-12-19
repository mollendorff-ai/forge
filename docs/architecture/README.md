# Forge architecture

How Forge is built, for the people who maintain and extend it: the parts, how a model is read and calculated, the ways in, the checks, and the decisions behind each (the ADRs). Users start at the [main README](../../README.md) and [FEATURES.md](../FEATURES.md) instead.

## Reading order

```mermaid
flowchart LR
    o["00 Overview<br/>system and containers"] --> c["01 Components<br/>modules, layers"]
    c --> d["02 Data model<br/>YAML to ParsedModel"]
    d --> f["03 Formula evaluation"]
    f --> r["04 Dependency resolution"]
    c --> i["06 Interfaces<br/>CLI, MCP, browser"]
    i --> a["08 REST API"]
    c --> e["05 Excel"]
    c --> n["09 Analysis engines"]
    c --> t["07 Testing"]
    o --> dist["11 Distribution<br/>channels, where it runs"]
    i --> sec["12 Security<br/>boundaries, threats"]
    a --> sec
    n --> lim["13 Limits<br/>sizes, times"]
    sec --> lim
    o --> cross["14 Ideas across<br/>every part"]
    i --> cross
    o --> paths["15 Paths users take<br/>agent, Excel, Studio, pipeline"]
    i --> paths
    sec --> risks["16 Known risks<br/>and debt"]
    lim --> risks
    cross --> risks
    t --> x["10 Extending Forge"]
    r --> x
    n --> x
```

New to the code: 00, 01 and 07, then the page for what you are changing. Changing something: [10 - Extending Forge](10-EXTENDING-FORGE.md) has the checklist and links back to the page that explains it.

## Pages

| Page | What it covers |
| --- | --- |
| [00 - Overview](00-OVERVIEW.md) | What Forge does, how to read the C4 diagrams, the C4 system context and containers, the repository's folders, the principles |
| [01 - Components](01-COMPONENT-ARCHITECTURE.md) | The engine's C4 level 3 and its rules, the modules of the engine crate, one core behind four doors, what calculate does and how a write-up is read, feature builds, where state lives |
| [02 - Data model](02-DATA-MODEL.md) | A model file, how it is read and checked, how its includes are resolved, the types it becomes, names, format versions, writing results back |
| [03 - Formula evaluation](03-FORMULA-EVALUATION.md) | One calculation step by step, formulas to syntax trees, the evaluation context, finding a function, errors, precision, caching |
| [04 - Dependency resolution](04-DEPENDENCY-RESOLUTION.md) | One graph for the whole model, what a formula reads, the order, cycles, `PREV`, includes, games |
| [05 - Excel integration](05-EXCEL-INTEGRATION.md) | The workbook layout, formula translation both ways, what Excel cannot hold, export, import |
| [06 - Interfaces](06-INTERFACES.md) | The command line, the MCP server, forge-wasm and Forge Studio, each at C4 level 3, and keeping the doors in step |
| [07 - Testing architecture](07-TESTING-ARCHITECTURE.md) | Unit and property tests, the gates, the suites against other engines, the repository checks, the browser checks, which workflow runs what |
| [08 - REST API](08-API-SERVER-ARCHITECTURE.md) | `forge serve`: its C4 level 3, endpoints, requests and answers, security |
| [09 - Analysis engines](09-ANALYSIS-ENGINES.md) | Recalculating and section engines, Monte Carlo step by step, the plan and the refusal of an uncertain model, the others, games |
| [10 - Extending Forge](10-EXTENDING-FORGE.md) | Checklists: a function, a command, a key or format version, an analysis engine, a library, an ADR |
| [11 - Distribution](11-DISTRIBUTION.md) | How a release reaches each channel, where each piece runs (C4 deployment), which channels give the release and which `main`, and how each is checked |
| [12 - Security](12-SECURITY.md) | What each way in trusts, the boundaries between them and the user's files, each threat with what stops it and what is left to the user, the supply chain, the gaps found |
| [13 - Limits](13-LIMITS.md) | Each limit on a model, an analysis, a way in and what Forge ships, the code that holds it and what a user meets past it, what ends a request, measured times of calculate and simulate on the examples and on large models, the gaps found |
| [14 - Ideas across every part](14-CROSSCUTTING.md) | One engine behind four ways in, holding no state, determinism, how two numbers compare, refusing rather than guessing, a receipt for every number, Unicode names: for each, the parts that keep it, the ADRs and the check that fails when it breaks, and the gaps found |
| [15 - The paths users take](15-USER-PATHS.md) | An agent that finds Forge and answers with it, a modeller who brings a workbook from Excel, a Studio link opened offline and shared, a pipeline that checks models, an embedder: each a sequence diagram of the containers it crosses, each step with its code and the guide page that teaches it; what the agent trials found; the gaps found |
| [16 - Known risks and debt](16-RISKS.md) | What is known and not fixed: using Forge, checks that rest on review, ceilings near their limit, dependencies and the build, reaching users and agents; each with its effect, its owner and when it was last read, and what closed; each release reads it |

Other documents this folder relies on: [AGENTS.md](../../AGENTS.md) (the rules), [VALIDATION.md](../../VALIDATION.md) (what is checked against what, with results), [schema/README.md](../../schema/README.md) (the model formats), [studio/README.md](../../studio/README.md) (Forge Studio), [forge-wasm/README.md](../../forge-wasm/README.md), [docs/MCP.md](../MCP.md), [docs/STABILITY.md](../STABILITY.md) and [docs/GLOSSARY.md](../GLOSSARY.md).

The diagrams are [Mermaid](https://mermaid.js.org/), which GitHub draws in place; the C4 diagrams are flowcharts in C4's shapes, with the legend in [00](00-OVERVIEW.md#reading-the-diagrams) (ADR-087). Edit them as text, like the code.

## Research notes

Research done for a decision is kept in [research/](research/README.md), signed and with its sources: it informs an ADR and decides nothing.

## Architecture Decision Records

Each ADR records one decision: the context, the options, what was decided and why, and what was built. An ADR is a record at its date; when the code moves on, a dated note is added at its top rather than the decision rewritten. [10](10-EXTENDING-FORGE.md#write-an-adr) says how to write one.

### By subject

| Subject | What it covers | ADRs |
| --- | --- | --- |
| The model format | What a model file is, how it is checked and how Forge writes it | [009](ADR-009-YAML-FOR-AI-EFFICIENCY.md), [010](ADR-010-GIT-NATIVE-FINANCIAL-MODELING.md), [014](ADR-014-schema-versioning.md), [035](ADR-035-RICH-METADATA.md), [051](ADR-051-SCALAR-SHORT-FORM.md), [052](ADR-052-MULTI-DOCUMENT-ONE-NAMESPACE.md), [053](ADR-053-PERIODS-AND-THE-ROW-ABOVE.md), [054](ADR-054-A-DATE-IS-A-DATE.md), [058](ADR-058-AGGREGATES-IN-A-ROW-FORMULA.md), [059](ADR-059-AN-EMPTY-CELL.md), [060](ADR-060-A-DATE-AS-A-SCALAR.md), [061](ADR-061-A-NUMBER-FORMAT.md), [064](ADR-064-ARRAY-CONSTANTS.md), [069](ADR-069-ONE-MODEL-VALIDATOR.md), [071](ADR-071-A-YAML-MERGE-KEY-IS-REFUSED.md), [072](ADR-072-VALIDATOR-REVISITED.md), [075](ADR-075-FORGE-WRITES-THE-MODEL.md), [095](ADR-095-A-DATA-COLUMN-OF-MORE-THAN-ONE-KIND.md) |
| The calculator | Functions, precision and how two numbers compare | [008](ADR-008-FPA-NATIVE-FUNCTIONS.md), [011](ADR-011-XLFORMULA-EQUIVALENCE.md), [013](ADR-013-FUNCTION-REGISTRY.md), [015](ADR-015-FUNCTION-SCALAR-CLASSIFICATION.md), [065](ADR-065-HOW-TWO-NUMBERS-COMPARE.md), [066](ADR-066-A-LAST-SUM-NEAR-ZERO.md), [093](ADR-093-AN-ERROR-IN-AN-ITEM.md), [094](ADR-094-A-FUNCTION-OF-ONE-VALUE-WORKS-ON-EACH-ITEM.md) |
| The analyses | Simulation, scenarios, trees, options, games and what Forge finds surprising | [002](ADR-002-VARIANCE-YAML-ONLY.md), [016](ADR-016-monte-carlo-architecture.md), [017](ADR-017-MONTE-CARLO-SEQUENTIAL.md), [018](ADR-018-SCENARIO-ANALYSIS.md), [019](ADR-019-DECISION-TREES.md), [020](ADR-020-REAL-OPTIONS.md), [021](ADR-021-TORNADO-DIAGRAMS.md), [022](ADR-022-BOOTSTRAP-RESAMPLING.md), [023](ADR-023-BAYESIAN-NETWORKS.md), [050](ADR-050-KEEP-ALL-ANALYSIS-ENGINES.md), [067](ADR-067-A-SCENARIO-WITHOUT-A-PROBABILITY.md), [068](ADR-068-GAMES.md), [073](ADR-073-GAMES-OF-MANY-PLAYERS.md), [074](ADR-074-A-SCENARIO-STATES-ITS-RESULTS.md), [079](ADR-079-THE-SUMMARY-OF-HUGE-VALUES.md), [082](ADR-082-FORGE-SAYS-WHAT-IS-SURPRISING.md), [083](ADR-083-WHAT-IT-IS-WORTH-TO-FIND-OUT.md), [084](ADR-084-WHERE-A-TREES-CHOICE-CHANGES.md), [091](ADR-091-MC-EXPONENTIAL-AND-ELASTICITY.md), [096](ADR-096-COMPOUND-AND-SWITCH-REAL-OPTIONS.md), [097](ADR-097-MONTE-CARLO-DRAWS-ON-SEVERAL-THREADS.md) |
| Excel | The workbook out and in | [033](ADR-033-EXCEL-EXPORT.md), [034](ADR-034-EXCEL-IMPORT.md) |
| The ways in | The command line, the MCP server and REST, and what each answers | [001](ADR-001-NO-GRPC.md), [005](ADR-005-NO-LSP.md), [032](ADR-032-CLI-SCHEMA-EXAMPLES.md), [047](ADR-047-MCP-CORE-EXTRACTION.md), [048](ADR-048-RMCP-MIGRATION.md), [049](ADR-049-MCP-INLINE-CONTENT.md), [081](ADR-081-EVERY-TOOL-OVER-REST.md), [085](ADR-085-EVERY-NUMBER-HAS-A-RECEIPT.md), [089](ADR-089-A-PANIC-ENDS-ONE-REQUEST.md) |
| The browser and Studio | forge-wasm, Forge Studio, its download and its links | [055](ADR-055-FORGE-IN-THE-BROWSER.md), [056](ADR-056-FORGE-STUDIO.md), [070](ADR-070-STUDIO-DOWNLOAD-BUDGET.md), [076](ADR-076-SIMULATIONS-AND-GAMES-ON-THE-CARDS.md), [077](ADR-077-WHAT-STUDIO-SHOWS-FIRST-AND-HOW-IT-HELPS.md), [080](ADR-080-A-STUDIO-LINK-CARRIES-ITS-MODEL-AFTER-THE-HASH.md) |
| Testing and validation | Coverage, the suites against other engines, the generated cases | [004](ADR-004-100-PERCENT-TEST-COVERAGE.md), [006](ADR-006-COVERAGE-EXCLUSIONS.md), [007](ADR-007-E2E-GNUMERIC-VALIDATION.md), [027](ADR-027-E2E-TEST-MIGRATION.md), [036](ADR-036-TESTING-PHILOSOPHY.md), [037](ADR-037-EXTERNAL-VALIDATION-ENGINES.md), [038](ADR-038-EDGE-CASE-DISCOVERY.md), [039](ADR-039-STATISTICAL-VALIDATION.md), [040](ADR-040-FINANCIAL-ANALYTICS-VALIDATION.md), [041](ADR-041-AUTO-GENERATED-EXPECTED.md), [042](ADR-042-FUZZING-STRATEGY.md), [043](ADR-043-REGRESSION-DETECTION.md), [044](ADR-044-SMART-ROUTING.md), [045](ADR-045-COVERAGE-TRACKING.md), [046](ADR-046-R-VALIDATED-ANALYTICS.md), [057](ADR-057-VALIDATION-IN-THIS-REPOSITORY.md), [062](ADR-062-GENERATED-CASES.md), [090](ADR-090-WHO-CHECKS-AN-ANSWER-IS-NOT-WHO-WROTE-IT.md), [092](ADR-092-HOW-WORK-GETS-ONTO-MAIN.md), [098](ADR-098-ROADMAPS-HOLD-WHAT-IS-OPEN.md), [099](ADR-099-LANES-WITH-LESS-OF-THE-MAINTAINERS-HAND.md) |
| Distribution and agents | Editions and licence, updating, the plugin and the skill | [012](ADR-012-FEATURE-FLAGS.md), [024](ADR-024-SELF-UPDATE.md), [025](ADR-025-FEATURE-GATE-INVERSION.md), [031](ADR-031-LICENSE-ELASTIC-2.0.md), [086](ADR-086-A-CLAUDE-CODE-PLUGIN-NEVER-FETCHES-THE-BINARY.md), [088](ADR-088-THE-SKILLS-REFERENCE-OVER-FORGE-EXAMPLES.md) |
| Documentation and history | Where Forge came from, the guide and the diagrams | [063](ADR-063-ORIGIN-OF-FORGE.md), [078](ADR-078-A-WAY-IN-FOR-EACH-READER.md), [087](ADR-087-THE-C4-DIAGRAMS.md) |

### What replaced what

Each ADR superseded, partly superseded or extended by a later decision, and what came after it. Its own status, in the list below, says the same in a line. ADR-003, replaced by ADR-005, was removed ([below](#numbers-not-in-the-list)). Addenda that an ADR carries at its foot (ADR-051, ADR-056, ADR-076, ADR-077, ADR-081, ADR-083, ADR-085) amend it in place, and the list names each.

| Earlier | What changed | After it |
| --- | --- | --- |
| ADR-006 | Retired 2026-11-22: no coverage exclusions remain | [ADR-004](ADR-004-100-PERCENT-TEST-COVERAGE.md) and AGENTS.md, held by `validation/repo/src/no_skipping.rs` |
| ADR-011 | Superseded: `xlformula_engine` was removed | [ADR-007](ADR-007-E2E-GNUMERIC-VALIDATION.md), [ADR-037](ADR-037-EXTERNAL-VALIDATION-ENGINES.md), [ADR-046](ADR-046-R-VALIDATED-ANALYTICS.md): equivalence is tested against Gnumeric and R |
| ADR-012 | Superseded: the demo and enterprise binaries | [ADR-025](ADR-025-FEATURE-GATE-INVERSION.md) inverted its gates; both removed in v10.0.0-alpha.0, with no ADR |
| ADR-014 | Partly superseded: the editions are gone | [ADR-051](ADR-051-SCALAR-SHORT-FORM.md) for the format versions that remain |
| ADR-015 | Partly superseded: the demo build it served is gone | no ADR; the `scalar` field stays as metadata |
| ADR-016 | Section 7 superseded: Monte Carlo is always compiled in | the removal of the demo split, v10.0.0-alpha.0 |
| ADR-019 | Extended: where a tree's choice changes | [ADR-084](ADR-084-WHERE-A-TREES-CHOICE-CHANGES.md) |
| ADR-017 | Superseded: the draws run on several threads, with the same figures | [ADR-097](ADR-097-MONTE-CARLO-DRAWS-ON-SEVERAL-THREADS.md) |
| ADR-025 | Superseded: removed with the demo split | v10.0.0-alpha.0, with no ADR |
| ADR-027 | Partly superseded: its bug fixes were reversed to match Excel, then its suites came home | [ADR-038](ADR-038-EDGE-CASE-DISCOVERY.md); [ADR-057](ADR-057-VALIDATION-IN-THIS-REPOSITORY.md) |
| ADR-031 | Its first decision, Elastic-2.0, superseded on 2026-02-16 by its own update (MIT OR Apache-2.0) | itself; it supersedes ADR-030, removed |
| ADR-041 | Superseded, not built | [ADR-057](ADR-057-VALIDATION-IN-THIS-REPOSITORY.md) and [ADR-062](ADR-062-GENERATED-CASES.md) |
| ADR-042 | Superseded, not built | [ADR-062](ADR-062-GENERATED-CASES.md) and the property tests |
| ADR-043 | Superseded, not built | [ADR-057](ADR-057-VALIDATION-IN-THIS-REPOSITORY.md) |
| ADR-044 | Superseded: no automatic routing | a hand-written `gnumeric_skip` per case, no ADR |
| ADR-045 | Superseded, its scripts not built | a test, `validation/repo/src/function_cases.rs` |
| ADR-068 | Extended: games of many players and dynamics | [ADR-073](ADR-073-GAMES-OF-MANY-PLAYERS.md) |
| ADR-069 | Superseded: its size budget first, then the decision | [ADR-070](ADR-070-STUDIO-DOWNLOAD-BUDGET.md) (the budget, 2026-11-21); [ADR-072](ADR-072-VALIDATOR-REVISITED.md) (jsonschema again) |
| ADR-086 | Amended twice on 2026-12-06 by addenda: the plugin's folder is `skills/`, and two plugins | itself; [ADR-088](ADR-088-THE-SKILLS-REFERENCE-OVER-FORGE-EXAMPLES.md) for what the skill's reference serves |

### By number

| ADR | Title | Status |
|-----|-------|--------|
| [ADR-001](ADR-001-NO-GRPC.md) | HTTP REST Over gRPC | Accepted |
| [ADR-002](ADR-002-VARIANCE-YAML-ONLY.md) | Variance Analysis Accepts YAML Only | Accepted |
| [ADR-004](ADR-004-100-PERCENT-TEST-COVERAGE.md) | 100% Test Coverage Requirement | Accepted; enforced since 2026-11-16: CI fails below coverage floors that only rise to 100, and `make coverage` fails below 100 |
| [ADR-005](ADR-005-NO-LSP.md) | No Language Server Protocol (LSP) | Accepted |
| [ADR-006](ADR-006-COVERAGE-EXCLUSIONS.md) | Coverage Exclusions | Superseded (2026-11-22): no coverage exclusions remain |
| [ADR-007](ADR-007-E2E-GNUMERIC-VALIDATION.md) | E2E Validation via Gnumeric | Accepted |
| [ADR-008](ADR-008-FPA-NATIVE-FUNCTIONS.md) | FP&A-Native Functions | Accepted; addendum of 2026-12-10: the functions as built (VARIANCE_STATUS 1, 0, -1 within a 1% band; VARIANCE_PCT on \|budget\|) |
| [ADR-009](ADR-009-YAML-FOR-AI-EFFICIENCY.md) | YAML for AI Token Efficiency | Accepted |
| [ADR-010](ADR-010-GIT-NATIVE-FINANCIAL-MODELING.md) | Git-Native Financial Modeling | Accepted |
| [ADR-011](ADR-011-XLFORMULA-EQUIVALENCE.md) | xlformula_engine Functional Equivalence Testing | Superseded |
| [ADR-012](ADR-012-FEATURE-FLAGS.md) | Feature Flags for Demo/Enterprise Binary Split | Superseded |
| [ADR-013](ADR-013-FUNCTION-REGISTRY.md) | Function Registry - Single Source of Truth | Implemented |
| [ADR-014](ADR-014-schema-versioning.md) | Schema Versioning and Edition Enforcement | Partly superseded |
| [ADR-015](ADR-015-FUNCTION-SCALAR-CLASSIFICATION.md) | Function Scalar/Array Classification | Partly superseded |
| [ADR-016](ADR-016-monte-carlo-architecture.md) | Monte Carlo Simulation Architecture | Accepted (§7 superseded) |
| [ADR-017](ADR-017-MONTE-CARLO-SEQUENTIAL.md) | Monte Carlo Sequential Execution | Superseded (2026-12-18) by ADR-097: the draws run on several threads, with the same figures |
| [ADR-018](ADR-018-SCENARIO-ANALYSIS.md) | Scenario Analysis | Implemented |
| [ADR-019](ADR-019-DECISION-TREES.md) | Decision Trees | Implemented |
| [ADR-020](ADR-020-REAL-OPTIONS.md) | Real Options Analysis | Implemented; addendum of 2026-12-14: what a `real_options:` section refuses, and the tree where its probability leaves 0 to 1 |
| [ADR-021](ADR-021-TORNADO-DIAGRAMS.md) | Tornado Diagrams (Sensitivity Analysis) | Implemented |
| [ADR-022](ADR-022-BOOTSTRAP-RESAMPLING.md) | Bootstrap Resampling | Implemented |
| [ADR-023](ADR-023-BAYESIAN-NETWORKS.md) | Bayesian Networks | Implemented |
| [ADR-024](ADR-024-SELF-UPDATE.md) | Self-Update Command | Restored |
| [ADR-025](ADR-025-FEATURE-GATE-INVERSION.md) | Feature Gate Inversion | Superseded |
| [ADR-027](ADR-027-E2E-TEST-MIGRATION.md) | E2E Test Migration to forge-e2e | Partly superseded |
| [ADR-031](ADR-031-LICENSE-ELASTIC-2.0.md) | License Change - Elastic-2.0 to MIT OR Apache-2.0 | Accepted |
| [ADR-032](ADR-032-CLI-SCHEMA-EXAMPLES.md) | CLI Schema and Examples Commands | Accepted |
| [ADR-033](ADR-033-EXCEL-EXPORT.md) | Excel Export Design | Implemented |
| [ADR-034](ADR-034-EXCEL-IMPORT.md) | Excel Import Design | Implemented |
| [ADR-035](ADR-035-RICH-METADATA.md) | Rich Metadata Schema | Implemented |
| [ADR-036](ADR-036-TESTING-PHILOSOPHY.md) | Testing Philosophy | Accepted |
| [ADR-037](ADR-037-EXTERNAL-VALIDATION-ENGINES.md) | External Validation Engines | Accepted |
| [ADR-038](ADR-038-EDGE-CASE-DISCOVERY.md) | Edge Case Discovery | Accepted |
| [ADR-039](ADR-039-STATISTICAL-VALIDATION.md) | Statistical Validation | Accepted |
| [ADR-040](ADR-040-FINANCIAL-ANALYTICS-VALIDATION.md) | Financial Analytics Validation | Accepted; addendum of 2026-12-10: VARIANCE_PCT and VARIANCE_STATUS as built, on the budget's size |
| [ADR-041](ADR-041-AUTO-GENERATED-EXPECTED.md) | Auto-Generated Expected Values | Superseded by ADR-057 and ADR-062 (2026-11-23); its design was not built |
| [ADR-042](ADR-042-FUZZING-STRATEGY.md) | Property-Based Fuzzing Strategy | Superseded by ADR-062 and the property tests (2026-11-22); its design was not built |
| [ADR-043](ADR-043-REGRESSION-DETECTION.md) | Regression Detection Strategy | Superseded by ADR-057 (2026-11-23); its design was not built |
| [ADR-044](ADR-044-SMART-ROUTING.md) | Smart Test Routing | Superseded |
| [ADR-045](ADR-045-COVERAGE-TRACKING.md) | Function-Level Coverage Tracking | Superseded by a test, `validation/repo/src/function_cases.rs` (2026-11-23); its scripts were not built |
| [ADR-046](ADR-046-R-VALIDATED-ANALYTICS.md) | R-Validated Analytics E2E Tests | Accepted |
| [ADR-047](ADR-047-MCP-CORE-EXTRACTION.md) | Dual CLI/MCP Output Architecture (Core Extraction Pattern) | Accepted |
| [ADR-048](ADR-048-RMCP-MIGRATION.md) | Migrate MCP Server to rmcp SDK | Accepted |
| [ADR-049](ADR-049-MCP-INLINE-CONTENT.md) | MCP Inline Content for Sandboxed Clients | Accepted |
| [ADR-050](ADR-050-KEEP-ALL-ANALYSIS-ENGINES.md) | Keep All Ten Analysis Engines Supported | Accepted |
| [ADR-051](ADR-051-SCALAR-SHORT-FORM.md) | Scalar Short Form, No Nulls, Results Written Back in Place | Accepted; addendum of 2026-12-05: the MCP tools and REST write with no `.bak` |
| [ADR-052](ADR-052-MULTI-DOCUMENT-ONE-NAMESPACE.md) | The Documents of a File Share One Namespace | Accepted |
| [ADR-053](ADR-053-PERIODS-AND-THE-ROW-ABOVE.md) | Periods and the Row Above | Accepted |
| [ADR-054](ADR-054-A-DATE-IS-A-DATE.md) | A Date Is a Date | Accepted; addendum of 2026-12-14: Forge orders text as Excel does, and the export writes plain text live |
| [ADR-055](ADR-055-FORGE-IN-THE-BROWSER.md) | Forge in the Browser (forge-wasm) | Accepted; built (forge-wasm, in Forge Studio since 2026-11-12) |
| [ADR-056](ADR-056-FORGE-STUDIO.md) | Forge Studio, a Web Interface in This Repository | Accepted; built, at <https://forge.mollendorff.ai/>; addenda of 2026-11-11 (adding and deleting elements, the grid view) and 2026-11-14 (a welcome card) |
| [ADR-057](ADR-057-VALIDATION-IN-THIS-REPOSITORY.md) | The Validation Suites Live in This Repository | Accepted; built |
| [ADR-058](ADR-058-AGGREGATES-IN-A-ROW-FORMULA.md) | Aggregates in a Row Formula | Accepted; built |
| [ADR-059](ADR-059-AN-EMPTY-CELL.md) | An Empty Cell in a Number Column | Accepted; built; addendum of 2026-12-10: a formula column holds the kinds its rows give (`Mixed`), still never an empty cell |
| [ADR-060](ADR-060-A-DATE-AS-A-SCALAR.md) | A Date as a Scalar | Accepted; built |
| [ADR-061](ADR-061-A-NUMBER-FORMAT.md) | A Number Format, Next to the Unit | Accepted; built |
| [ADR-062](ADR-062-GENERATED-CASES.md) | Generated Cases Against Gnumeric and LibreOffice, in CI | Accepted; built |
| [ADR-063](ADR-063-ORIGIN-OF-FORGE.md) | Where Forge Came From, and Why It Is Not a Trading Engine | Accepted |
| [ADR-064](ADR-064-ARRAY-CONSTANTS.md) | Array Constants in Formulas | Accepted; built; amended 2026-11-15 after a check in Excel |
| [ADR-065](ADR-065-HOW-TWO-NUMBERS-COMPARE.md) | How Two Numbers Compare | Accepted by merging; checked in Excel (2026-11-18) |
| [ADR-066](ADR-066-A-LAST-SUM-NEAR-ZERO.md) | A Last Sum Near Zero Is Zero | Accepted by merging; measured in Excel (2026-11-18) |
| [ADR-067](ADR-067-A-SCENARIO-WITHOUT-A-PROBABILITY.md) | A Scenario Without a Probability Is Compared, Not Weighted | Accepted (option 1); built |
| [ADR-068](ADR-068-GAMES.md) | Games: a Payoff Table, Its Equilibria, and Tournaments | Accepted; built: games played once, tournaments, `forge game`, the `forge_game` MCP tool, Studio, and `validation/games`. Games of many players and the dynamics are ADR-073 |
| [ADR-069](ADR-069-ONE-MODEL-VALIDATOR.md) | One Model Validator, Without a JSON Schema Engine | Superseded by ADR-072 |
| [ADR-070](ADR-070-STUDIO-DOWNLOAD-BUDGET.md) | What Forge Studio's Download Budget Is For | Accepted |
| [ADR-071](ADR-071-A-YAML-MERGE-KEY-IS-REFUSED.md) | A YAML Merge Key Is Refused, With One Message | Accepted (option 1); built |
| [ADR-072](ADR-072-VALIDATOR-REVISITED.md) | jsonschema Checks Every Model Again | Accepted; built |
| [ADR-073](ADR-073-GAMES-OF-MANY-PLAYERS.md) | Games of Many Players, and Strategies That Spread | Accepted; built: the count form, the symmetric mixed equilibria, the `dynamics:` key and Forge Studio's view of them (2026-11-22) |
| [ADR-074](ADR-074-A-SCENARIO-STATES-ITS-RESULTS.md) | A Scenario States Its Results, and a Bayesian Network Reads the Model | Accepted (2026-11-22), all seven questions as recommended; built: `expect:`, `forge validate`, `calculate --scenario`, MCP, REST and Studio (steps 1 to 4); a network's formulas, `forge bayesian --scenario` and named queries (steps 5 and 6) |
| [ADR-075](ADR-075-FORGE-WRITES-THE-MODEL.md) | Forge Writes the Model | Accepted; built: the yaml-edit spike, `set_value`, `set_formula`, `add`, `delete` in `forge edit`, `forge_edit` and forge-wasm (steps 1 and 2), `rename` of a scalar, a group, a table and a column (step 3), `make_uncertain` and `make_certain` (step 4), and `rename`, `add_strategy`, `delete_strategy`, `add_player` and `delete_player` of a game's strategies and players (step 5), and `add_threshold`, a chance asked of a simulation's output (step 8, 2026-12-06) |
| [ADR-076](ADR-076-SIMULATIONS-AND-GAMES-ON-THE-CARDS.md) | Simulations and Games on Forge Studio's Cards | Accepted; steps 1 to 4 built (2026-11-22); addendum of 2026-11-26: the what-if commands take `--plan`, and `forge game` since 2026-12-01; addendum of 2026-12-03: a scenario that sets every uncertain input needs no `--plan` |
| [ADR-077](ADR-077-WHAT-STUDIO-SHOWS-FIRST-AND-HOW-IT-HELPS.md) | What Forge Studio Shows First, and How It Helps | Accepted; built (the docs, Tools' whole answer, a set's questions, every model's Model view, the help); an addendum of 2026-12-06: the Model view opens on an answer card (`studio/answer.js`), built |
| [ADR-078](ADR-078-A-WAY-IN-FOR-EACH-READER.md) | A Way In for Each Reader | Accepted by merging (2026-11-23): five readers, the guide in `docs/guide/`, each page tested from its first commit |
| [ADR-079](ADR-079-THE-SUMMARY-OF-HUGE-VALUES.md) | The Summary of a Simulation of Huge Values Is a Number | Accepted (2026-11-24, by merging #414); built: figures worked out again on scaled samples when the plain arithmetic overflows; the variance `None` past the largest `f64` |
| [ADR-080](ADR-080-A-STUDIO-LINK-CARRIES-ITS-MODEL-AFTER-THE-HASH.md) | A Studio Link Carries Its Model After the #, and Nowhere Else | Accepted (2026-11-24); built: `#name=…&gzip=…` and `#yaml=…` read and written by `studio/link.js`, asking before a link replaces your files, and a Content Security Policy on the page |
| [ADR-081](ADR-081-EVERY-TOOL-OVER-REST.md) | Every Tool over REST, Described by an OpenAPI Document Made from It | Accepted (2026-11-25); built: `POST /api/v1/<tool>` for every MCP tool, running the tool itself, and `GET /api/v1/openapi.json` made from the tools' schemas; addendum of 2026-12-04: 24 tools since `forge_insights`; addendum of 2026-12-05: `POST /api/v1/export` takes the model inline and answers the workbook as base64; addendum of 2026-12-08: the five endpoints of their own answer a failure as 422 and read a body with no `Content-Type` |
| [ADR-082](ADR-082-FORGE-SAYS-WHAT-IS-SURPRISING.md) | Forge Says What Is Surprising in a Model, with the Command That Shows It | Accepted (2026-11-28); built (2026-11-28): steps 1 to 4, and of step 5 the architecture pages and the guide page (docs/guide/insights.md) |
| [ADR-083](ADR-083-WHAT-IT-IS-WORTH-TO-FIND-OUT.md) | What It Is Worth to Find Out: the Best Choice under Uncertainty, and the Value of Knowing Each Input First | Accepted (2026-11-29); steps 1 to 6 built (2026-11-29), with their addenda |
| [ADR-084](ADR-084-WHERE-A-TREES-CHOICE-CHANGES.md) | Where a Decision Tree's Choice Changes, Found by `--vary` | Accepted (2026-12-01); built: `forge decision-tree --vary node.branch`, and `vary` on `forge_decision_tree`, forge-wasm's `decision_tree` and Studio's tree card |
| [ADR-085](ADR-085-EVERY-NUMBER-HAS-A-RECEIPT.md) | Every Number Has a Receipt: a Write-up Links Each Number to the Result It Is | Accepted (2026-12-02); built: `forge calculate memo.md` and `forge validate memo.md`, their MCP tools and REST's two handlers read a write-up, with its Studio links; addendum of 2026-12-05: a refused write-up is `422` over REST, as it is an error over MCP |
| [ADR-086](ADR-086-A-CLAUDE-CODE-PLUGIN-NEVER-FETCHES-THE-BINARY.md) | The Claude Code Plugin Brings the Skill and the Server, and Never Fetches the Binary | Accepted (2026-12-04); built: `.claude-plugin/marketplace.json`, one plugin whose skill is `skills/forge-modelling` and whose server is `forge mcp`, at Cargo.toml's version |
| [ADR-088](ADR-088-THE-SKILLS-REFERENCE-OVER-FORGE-EXAMPLES.md) | The Skill's Reference and the Questions' Models Are Served by `forge_examples` | Accepted (2026-12-05); built: `forge_examples name=reference` serves the skill's `references/yaml.md`, the seven models of `examples/questions/` are examples, and the server's instructions say to read it |
| [ADR-087](ADR-087-THE-C4-DIAGRAMS.md) | The C4 Diagrams: Four Surfaces Around One Engine, Each Drawn to Level 3 | Accepted (2026-12-04) by the architecture lane: flowcharts in C4's shapes, the engine a container drawn once, a level 3 for each surface; built 2026-12-05 on pages 00, 01, 06 and 08 (roadmap A-C4-PAGES) |
| [ADR-089](ADR-089-A-PANIC-ENDS-ONE-REQUEST.md) | A Panic Ends One Request, Not the Server | Accepted (2026-12-05) by the maintainer; built: the release profile unwinds, `forge serve` answers a panic with 500 (tower-http's `CatchPanicLayer`) and `forge mcp` with a JSON-RPC error |
| [ADR-090](ADR-090-WHO-CHECKS-AN-ANSWER-IS-NOT-WHO-WROTE-IT.md) | Who Checks an Answer Is Not Who Wrote It | Accepted (2026-12-08) by the maintainer; built: the release and audit lanes, blind cases before a merge (R-BLIND-TESTS, a step under Pull requests in `docs/SESSIONS.md`), and mutants on the diff (R-MUTANTS-ON-DIFF, the Mutants on the diff job of `ci.yml`) |
| [ADR-091](ADR-091-MC-EXPONENTIAL-AND-ELASTICITY.md) | MC.Exponential Takes the Mean, and Elasticity Is a Command of Its Own | Accepted (2026-12-09) by the features lane; the maintainer may revise it. Built: `MC.Exponential(mean)` (roadmap F-EXPONENTIAL-DISTRIBUTION). `forge elasticity`, its MCP tool `forge_elasticity` and the route `POST /api/v1/elasticity` (roadmap F-ELASTICITY-COMMAND) |
| [ADR-092](ADR-092-HOW-WORK-GETS-ONTO-MAIN.md) | How Work Gets onto Main: a Merge Queue, a File for Each Roadmap Item, and the Heavy Checks Left Where They Are | Accepted (2026-12-11) by the maintainer, as proposed, with the bypass of decision 1, item e granted; nothing built. Step 1 is roadmap R-MERGE-QUEUE (release lane), widened by R-MERGE-QUEUE-ADR-092; step 2 is R-ROADMAP-FILE-PER-ITEM, which waits for a change to asimov, outside Forge. An addendum of 2026-12-12 replaces item e: the page is no longer pushed, and the formula goes through the queue as a pull request of a GitHub App that is not on the bypass list. An addendum of 2026-12-13: `CI passed` cannot need another workflow's jobs, so `validation.yml` becomes a reusable workflow that `ci.yml` calls, and the oracles gate the queue through the one required check |
| [ADR-093](ADR-093-AN-ERROR-IN-AN-ITEM.md) | An Error in One Item of an Array Stays in Its Item | Accepted (2026-12-15) by the engine lane; built: `Value::Error`, kept in its item by the functions that work item by item and the operators, read by the IS functions, `ISERR` (new), `IFERROR`, `IFNA`, `TYPE`, `COUNT`, `COUNTA`, `IF`, `INDEX`, `ROWS` and `MATCH`, handed on by `CHOOSE`, `LET`, `LAMBDA`, `IFS` and `SWITCH`, and met as the formula's error by everything else, an error IFERROR does not read as an answer where Excel may have answered (roadmap E-ERROR-IN-AN-ITEM) |
| [ADR-094](ADR-094-A-FUNCTION-OF-ONE-VALUE-WORKS-ON-EACH-ITEM.md) | A Function of One Value Given an Array Works on Each Item | Accepted (2026-12-12) by the engine lane; the maintainer may revise it. Built: `each_item.rs` (roadmap E-TEXT-FUNCTIONS-OF-AN-ARRAY, E-NUMBER-FUNCTIONS-OF-AN-ARRAY); an item in error is ADR-093's |
| [ADR-095](ADR-095-A-DATA-COLUMN-OF-MORE-THAN-ONE-KIND.md) | A Data Column of More than One Kind | Accepted (2026-12-16) by the features lane; the maintainer may revise it. Built: `ColumnValue::Mixed` for data in model format 5.7.0, `null` an empty cell, and `forge import` keeping each cell's kind (roadmap F-MIXED-DATA-COLUMN) |
| [ADR-096](ADR-096-COMPOUND-AND-SWITCH-REAL-OPTIONS.md) | Compound and Switch Real Options | Accepted (2026-12-17) by the features lane; the maintainer may revise it. Built: a compound's `stages:` valued on the tree and by Geske's formula, a switch's `switch_to:` and costs valued on a two-value tree and by Margrabe's formula (roadmap F-REAL-OPTIONS-SWITCH-COMPOUND-INPUTS) |
| [ADR-097](ADR-097-MONTE-CARLO-DRAWS-ON-SEVERAL-THREADS.md) | Monte Carlo Draws on Several Threads | Accepted (2026-12-18) by the architecture lane; the maintainer may revise it. Supersedes ADR-017 |
| [ADR-098](ADR-098-ROADMAPS-HOLD-WHAT-IS-OPEN.md) | A Roadmap Holds What Is Open, and a Session's State Lives in the Repository | Accepted (2026-12-18) by the architecture lane, on the maintainer's call; the maintainer may revise it. Not built: A-ROADMAP-DONE-LOG-MOVE and R-ROADMAP-DONE-LOG. Extends ADR-092 |
| [ADR-099](ADR-099-LANES-WITH-LESS-OF-THE-MAINTAINERS-HAND.md) | Lanes Run with Less of the Maintainer's Hand | Accepted (2026-12-19) by the maintainer, as proposed. Nothing built: R-APPROVAL-CARDS-MEASURED, R-LANE-RESTART-BY-COORDINATOR, R-AUDIT-FIRED-BY-RELEASE and AU-AUDIT-FIRED-BY-RELEASE. Builds on ADR-098 |

### Numbers not in the list

- **ADR-003** (editor extensions) was removed when ADR-005 replaced it.
- **ADR-026** (FPGA acceleration for trading), **ADR-028** (crystal analysis for another project, never built) and **ADR-030** (a go-to-market plan from the Elastic-2.0 period) were removed as not Forge's work (CHANGELOG; ADR-063 tells the history).
- **ADR-029**: no record says what it was.

A number is never reused.

### A number that named another record

ADR-012 and ADR-063 cite an "ADR-011" on closing the source (2025-11-29). That was ADR-011 of the forge-protocol repository, never a file here. This folder's ADR-011 is the `xlformula_engine` record, renumbered on 2026-01-24 from ADR-004, a number the coverage ADR also had since 2025-12-04.
