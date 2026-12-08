# ADR-081: Every Tool over REST, Described by an OpenAPI Document Made from It

**Status:** Accepted (2026-11-25); built: `POST /api/v1/<tool>` for every MCP tool and `GET /api/v1/openapi.json` (roadmap T3-API); an addendum of 2026-12-04 on the counts; an addendum of 2026-12-05: `POST /api/v1/export` takes the model inline and, with no `excel_path`, answers the workbook as base64 (roadmap F-REST-EXPORT-INLINE); an addendum of 2026-12-08: the five endpoints of their own fail as their tools do, and read a body with no `Content-Type` (roadmap F-REST-FAILURES-LOOK-LIKE-SUCCESS)
**Date:** 2026-11-25
**Decided by:** the maintainer (2026-11-25), who accepted the five decisions as written, the 422 for a tool's failure and the five endpoints left as they are among them; the design and the analysis are Claude's
**For:** ADR-047 (one core function under every surface), ADR-049 (inline content). It changes none of their decisions

---

## Context

`forge serve` answered five operations: `validate`, `calculate`, `audit`, `export` and `import`. The MCP server has 23 tools, so a system that could not speak MCP or run a command had none of the analyses: sensitivity, goal seek, break-even, variance, scenarios and their comparison, the tornado, simulation, decision trees, real options, bootstrap, Bayesian networks, games, `edit`, and the discovery tools. Roadmap T3-API asked for an endpoint for each, sharing its core function with the MCP tool, and an OpenAPI document generated from the handlers, not written by hand.

Two things were already in place. Each MCP tool reads a request type that derives `JsonSchema` (schemars 1.2, through rmcp), and `tools/list` gives that schema to every client. And each tool's method calls the command's core function. What was missing was a way to run a tool without an MCP session: rmcp's router calls a tool only with a `RequestContext`, whose `Peer` only rmcp can build.

## Decision

1. **Every MCP tool has an endpoint.** A tool without one of its own is served at `POST /api/v1/<name>`, its name as the command's: `forge_goal_seek` at `/api/v1/goal-seek`, `forge_decision_tree` at `/api/v1/decision-tree`. The routes are made from the tool list when the server starts, so a new tool gets its endpoint, its line in `GET /`, `/version`'s `features` and its path in the document with nothing else to write.
2. **An endpoint runs the tool itself.** `ForgeMcpServer::call(name, arguments)` reads the tool's request from the JSON body as `tools/call` reads it, and runs the tool's method, which calls the command's core function. The REST surface and the MCP surface share the request type, the method and the core: an endpoint cannot answer something else than its tool. A test runs every served tool both ways and compares the answers (`every_tool_has_an_endpoint_that_answers_what_the_tool_answers`), the time a run took aside. The server's `--root` and token hold for every endpoint, as for the five.
3. **The answer is the tool's JSON.** `200 {success: true, request_id, data}`, `data` being what the tool answers. A tool that fails, or arguments that are not its request, is `422 {success: false, request_id, error}` with the tool's message, as MCP answers `isError` with it. A body that is not JSON is `400` in the same shape. No body is no arguments, for the tools that take none (`functions`).
4. **The five endpoints of their own stay as they are.** `validate`, `calculate`, `audit`, `export` and `import` keep their requests and their answers (`valid`, `calculated`, ... in `data`), since clients use them. They call the same core functions as their tools already (T1-INTERFACE-PARITY), but their answers are shaped differently from their tools' JSON. Making them answer as their tools do would change what those clients read; it is left for a version that can break them.
5. **The OpenAPI document is made from the same schemas.** `GET /api/v1/openapi.json` answers an OpenAPI 3.1 document built when the server starts. Each tool's body is the schema `tools/list` gives the tool, its `$defs` moved to `components.schemas` and its references with them. The five endpoints' bodies are schemars' schemas of their request types, which now derive `JsonSchema`. OpenAPI 3.1's schema objects are JSON Schema 2020-12, which is what schemars writes, so no schema is translated. A test checks that every reference resolves, that every schema is valid JSON Schema 2020-12, that the operation ids are unique, and that each tool's body is its listed schema. On 2026-11-25 the document was checked against the OpenAPI 3.1 schema (`src/schemas/validation/schema.yaml` of the specification's `v3.1-dev` branch) with Python's `jsonschema` 4.26: no error, 27 paths, 66 references resolved.

## Alternatives

- **aide**, the library that writes OpenAPI from axum handlers with schemars: its 0.15.1 needs schemars 0.9, and rmcp uses 1.2. Two versions of schemars would be a duplicate this project does not allow for a library that has a newer one.
- **utoipa** (6.0): its own `ToSchema` derive on every request, beside the `JsonSchema` that MCP needs, gives two schemas of each request that can say different things, and its typed schema model would have to read back schemars' output. The document's own part is a handful of OpenAPI keys around schemas that already exist; writing them is less than keeping two derives in step.
- **One route `/api/v1/tools/{name}`**: shorter, but a client or a generated SDK then has one operation with 18 bodies, and the document cannot say which body goes with which tool.
- **Calling rmcp's router**: it needs a `RequestContext` whose `Peer` only rmcp can construct. `ForgeMcpServer::call` is a `match` over the 23 names; a test calls each tool through it, and a tool missing from it fails that test.

## Left out

- **Typed answers.** The document says each answer's envelope (`Answer`, `Failure`) and not the shape of `data`: the MCP tools declare no output schema either. Typing them means an `outputSchema` for each tool first, which MCP would then use too.
- **forge-wasm.** Forge Studio calls the core functions in the browser (ADR-055); it has no HTTP server.
- **Long runs.** A large simulation holds its request open until it ends; jobs that are started and then polled are for a user who needs them.
- **GET for the discovery tools.** `schema`, `functions`, `templates` and `examples` are POST like the others, so every tool has one shape.

## Consequences

- A system that speaks HTTP has every analysis Forge has, with the same answers as an agent over MCP.
- A new MCP tool needs no REST work and no document work; the tests that compare the two surfaces and check the document include it at once.
- The architecture pages that describe the API server (08, 01, `EMBEDDING.md`) and the guide's FEATURES page still say five operations: they are filed for the architecture and manual lanes.

## Addendum (2026-12-04): the counts, a tool later

The counts above are those of 2026-11-25. `forge_insights` became the 24th MCP tool on 2026-11-28 (ADR-082), and its endpoint, `/api/v1/insights`, came with it, with no REST work, as the consequences say: `ForgeMcpServer::call` matches 24 names, and one route for every tool would have 19 bodies, the five endpoints of their own aside. The pages the last consequence names (08, 01 and `EMBEDDING.md`) and the guide's FEATURES page now say every tool.

## Addendum (2026-12-05): export takes the model inline

`POST /api/v1/export` named two files on the machine running Forge, so a client with no folder shared with the server could not export, though `forge_export` takes the model as `content` and, with no `excel_path`, answers the workbook as base64 (roadmap F-REST-EXPORT-INLINE). The endpoint now takes the tool's arguments: `yaml_path` or `content` (with `includes`), and `excel_path` or none. With none, `data` holds what `forge_export` answers beside the endpoint's own fields: `excel_base64`, `byte_count`, `table_count`, `scalar_count` and `warnings`. This keeps decision 4: a request that names both files gets the answer it got before, field for field, and only a request that could not be made before gets the new fields. A failure is still `exported: false` with its `message`, and `--root` still holds for `excel_path`. The OpenAPI document says so, from the request type's schema as before. The other four endpoints of their own already took `content`.

## Addendum (2026-12-08): the five endpoints fail as their tools do

Decided by the maintainer on 2026-12-08 (roadmap F-REST-FAILURES-LOOK-LIKE-SUCCESS). Decision 4 kept the five endpoints' answers, and with them a failure answered as `200 {success: true, data: {valid: false, message}}`: a file that is not there, a model that does not parse or calculate, and an `export` sent `output_path` for `excel_path` (no model named) all came back with `success: true`. A client that read the status or `success`, as it does for every other endpoint, took a failed calculation for a good one. And the five read their body with axum's `Json`, so a body sent without `Content-Type: application/json` (as `curl -d` sends it) was a plain-text `415`, where the tools' endpoints read it.

1. **A request the tool fails is `422 {success: false, request_id, error}`**, with the message the MCP tool fails with (`Validation failed: ...`, `Calculation failed: ...`, `Audit failed: ...`, `Export failed: ...`, `Import failed: ...`, or the message of a path that cannot be used, unprefixed, as the tool gives it). The line is where the tool draws it: the core function failing. A model that is read and checked but does not pass (a stored value that differs from its formula, a formula with no stored result, an `expect:` not met) is an answer, `200` with `valid: false` and its `message` and `result`, as `forge_validate` answers `passed: false`. So `calculated`, `audited`, `exported` and `imported` are `true` in every answer, and stay in it for the clients that read them.
2. **The body is read as a tool's.** The five read it as the tools' endpoints do: JSON whatever the `Content-Type` says, no body as no arguments, `400 {success: false, ...}` for a body that is not JSON and `422` with `Invalid parameters: ...` (MCP's words) for JSON that is not the request. The cross-origin check (`listed_origin`) already holds for a `text/plain` body on every route. A body over 2 MB was already `413` in the same shape (roadmap F-SERVE-SLOW-ENDPOINTS). Reading the body is deserializing what a client sent, which CodeQL's rule `rust/unsafe-deserialization` reports on this parse (alert 34, on pull request 709); its parse moved here from the tools' routes, where it already was. What that class of attack needs is not there: the body becomes `serde_json::Value` and then the endpoint's own request type, never a type the body names, so it cannot choose what code runs; it is at most 2 MB; and serde_json refuses nesting past 128 levels with an error, not a stack overflow (`a_body_nested_past_the_limit_is_refused_not_followed`). The paths and text it carries are checked where they are used (`--root`, inline content in a temporary folder), as before. The alert is a false positive for these reasons, dismissed by the maintainer with them.
3. **The OpenAPI document says so:** each of the five has `400` and `422` as `Failure`, the 422 of `validate` and `calculate` naming a refused write-up too (ADR-085).

This breaks a client that read `data.calculated: false` (or `valid`, `audited`, `exported`, `imported`) and its `message` for a missing file or a model that does not calculate: it now gets 422 and `error`. Forge is in its release candidates; the change is in the changelog. `docs/FEATURES.md` (the manual lane's), `docs/EMBEDDING.md` and page 08 (the architecture lane's) said the five always answer 200, and are filed for those lanes.
