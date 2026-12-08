# 08 - REST API

`forge serve` runs an HTTP API for systems that cannot speak MCP or run a command: every MCP tool, with JSON in and out: five endpoints of their own on model files (validate, calculate, audit, export, import), and one for each other tool (simulate, goal seek, scenarios, tornado, games, `edit`, the discovery tools and the rest), at `POST /api/v1/<name>`. It is a thin layer like the others ([06](06-INTERFACES.md)): the handlers call the same core functions as the MCP tools, and the other endpoints run the tool itself (ADR-081). ADR-001 explains why HTTP and not gRPC.

| | Code |
| --- | --- |
| Configuration, router, security layer, serving | `src/api/server.rs` (`ApiConfig`, `build_router`, `listed_origin`, `guard`, `run_api_server`) |
| Request and response types, the five handlers | `src/api/handlers.rs` |
| The other tools' routes, the OpenAPI document | `src/api/tools.rs` (`routes`, `served`, `answer`, `openapi`) |
| Running a tool by its name, for those routes | `ForgeMcpServer::call` in `src/mcp/server.rs` |
| A write-up sent to validate or calculate | `write_up_in` in `src/mcp/server/write_ups.rs` (ADR-085) |
| A model sent as text | `src/inline_model.rs` |
| `--root` | `src/path_root.rs` |
| Arguments of `forge serve` | `ServeArgs` in `src/cli/args/options.rs` |

## Its components

`forge serve` at C4 level 3 (the legend is in [00](00-OVERVIEW.md#reading-the-diagrams)). The MCP server's tools run in this process, through their routing table: they are one box here, drawn whole in [06](06-INTERFACES.md#the-mcp-server).

```mermaid
flowchart TB
    program(["<b>Program</b><br/>[Person: a job, a service]"]):::person
    subgraph restb["forge serve [Container: Rust, axum, tokio]"]
        serve["<b>serve</b><br/>[Component: src/api/mod.rs]<br/>the tokio runtime; run_api_server"]:::component
        config["<b>Configuration</b><br/>[Component: ApiConfig in src/api/server.rs]<br/>refuses an empty token, a host other than this<br/>machine without a token, CORS *, a bad origin"]:::component
        router["<b>Router and guards</b><br/>[Component: src/api/server.rs, build_router, guard]<br/>the routes; a root that is not a folder refused<br/>(Root::new); another origin not listed refused,<br/>the Host check, the token on /api/ only,<br/>CORS outside the guard, the 2 MB body limit,<br/>a panic answered 500;<br/>serve_until binds the address"]:::component
        handlers["<b>Own handlers</b><br/>[Component: src/api/handlers.rs]<br/>/, /health, /version; validate, calculate,<br/>audit, export, import (ADR-081)"]:::component
        toolroutes["<b>Tool routes</b><br/>[Component: src/api/tools.rs, routes, answer]<br/>POST /api/v1/&lt;tool&gt; for every other tool:<br/>the raw body on a blocking thread"]:::component
        openapi["<b>OpenAPI document</b><br/>[Component: src/api/tools.rs, openapi]<br/>GET /api/v1/openapi.json,<br/>built at start from the tools' schemas"]:::component
    end
    mcp["<b>ForgeMcpServer::call</b><br/>[Component of forge mcp, see 06]<br/>forge mcp's tools, and write_ups;<br/>run in this process"]:::component
    engine["<b>Engine library</b><br/>[Container, see 01]<br/>the five cores, inline_model, path_root"]:::container
    files[("<b>Model files</b><br/>[External]")]:::external

    program -- "requests, JSON answers<br/>[HTTP]" --> router
    serve -- "run_api_server<br/>[tokio, axum]" --> router
    router -- "build_router checks it<br/>[in process]" --> config
    router -- "an own endpoint" --> handlers
    router -- "a tool's endpoint" --> toolroutes
    router -- "the document" --> openapi
    toolroutes -- "call(name, arguments)<br/>[in process, spawn_blocking]" --> mcp
    openapi -- "the tools' input schemas" --> mcp
    handlers -- "a write-up: write_up_in<br/>[in process]" --> mcp
    handlers -- "resolve_model_input, the core<br/>[in process]" --> engine
    mcp -- "the cores<br/>[in process]" --> engine
    engine -- "reads, writes<br/>[file system]" --> files
    classDef person fill:#08427b,stroke:#052e56,color:#fff
    classDef system fill:#1168bd,stroke:#0b4884,color:#fff
    classDef container fill:#438dd5,stroke:#2e6295,color:#fff
    classDef component fill:#85bbf0,stroke:#5d82a8,color:#000
    classDef external fill:#999999,stroke:#6b6b6b,color:#fff
    classDef boundary fill:none,stroke:#888,stroke-dasharray:5 5
    class restb boundary
```

## A request

```mermaid
sequenceDiagram
    participant C as client
    participant G as guard<br/>(server.rs)
    participant H as handler<br/>(handlers.rs)
    participant I as resolve_model_input<br/>(inline_model.rs, path_root.rs)
    participant Core as *_core

    C->>G: POST /api/v1/calculate {file_path or content, includes, dry_run, scenario, plan}
    alt Host header not this machine (when listening on loopback)
        G-->>C: 403 {success: false, request_id, error}
    else token configured and missing or wrong
        G-->>C: 401 {success: false, request_id, error}
    else
        G->>H: the request
        Note over H: markdown, or a .md file_path: a write-up, sent to write_up_in instead (ADR-085)
        H->>I: file_path (inside --root), or content written to a temp folder
        I-->>H: a path
        H->>Core: calculate_core(path, dry_run, scenario) or calculate_plan_core
        Core-->>H: CalculationResult, or an error
        alt the core failed
            H-->>C: 422 {success: false, request_id, error}
        else
            H-->>C: 200 {success, request_id, data}
        end
    end
```

## Endpoints

| Method and path | Request | Calls | Answer's `data` |
| --- | --- | --- | --- |
| `GET /` | | | `name`, `version`, `description`, `endpoints` |
| `GET /health` | | | `status`, `uptime_message` |
| `GET /version` | | | `version`, `features` (the name of each tool the server serves) |
| `GET /api/v1/openapi.json` | | | An OpenAPI 3.1 document, made when the server starts (below) |
| `POST /api/v1/validate` | a model source, or a write-up: `markdown`, or a `.md` `file_path` | `validate_core`; for a write-up, `write_up_in` and what `forge_validate` does with it | `valid`, `file_path`, `message`, `result` (`ValidationResult`); for a write-up, what `forge_validate` answers |
| `POST /api/v1/calculate` | a model source, `dry_run`, `scenario`, `plan`; or a write-up, as validate, with `dry_run` | `calculate_core`, or `calculate_plan_core` when `plan` (which never writes: `dry_run` is then true); for a write-up, as validate | `calculated`, `file_path`, `dry_run`, `message`, `result` (`CalculationResult`), and `calculated_content` for inline content written back; for a write-up, what `forge_calculate` answers |
| `POST /api/v1/audit` | a model source, `variable`, `plan` | `audit_core(path, variable, plan)` | `audited`, `file_path`, `variable`, `message`, `result` (`AuditResult`) |
| `POST /api/v1/export` | `yaml_path` (or `file_path`, the name the other four give it), or `content` with `includes`; `excel_path`, or none; a field it does not know is refused (`deny_unknown_fields` in `src/api/export.rs`) | `export_core`, or `export_buffer_core` with no `excel_path` | `exported`, the paths, `message`; with no `excel_path`, also what `forge_export` answers: `excel_base64`, `byte_count`, `table_count`, `scalar_count`, `warnings` (ADR-081, addendum of 2026-12-05) |
| `POST /api/v1/import` | `excel_path`, `yaml_path` | `import_core` | `imported`, the paths, `message` |

Each of the other 19 tools (24 in all, beside the five own endpoints) has an endpoint made from the tool list when the server starts, so a new tool gets its endpoint, its line in `GET /`, its name in `features` and its path in the document with nothing else to write (ADR-081):

| Method and path | Request | Calls | Answer's `data` |
| --- | --- | --- | --- |
| `POST /api/v1/<name>`, the tool's name without `forge_` and with `-` for `_` (`forge_goal_seek` is `/api/v1/goal-seek`) | The tool's arguments, as `tools/call` takes them, read from the raw body as JSON whatever its `Content-Type`; no body is no arguments, for a tool that takes none | `ForgeMcpServer::call(name, arguments)` on a blocking thread (`spawn_blocking`), which reads the request as MCP does and runs the tool's method, which calls the command's core | What the tool answers, as JSON |

The five own endpoints keep their requests and answers, shaped differently from their tools', since clients read them; making them answer as their tools do waits for a version that may break them. They fail as their tools do, and read their body as a tool's endpoint does (`Arguments` in `src/api/tools.rs`; ADR-081, addendum of 2026-12-08).

A **model source** is flattened into the request: either `file_path` (a path on the server), or `content` (the YAML text) with `includes` (the text of each `_includes` entry, by its `as` name). Import takes paths only; export takes `yaml_path` (or `file_path`, not both) or `content`.

Every answer from a handler has the same envelope (`ApiResponse`): `success`, a `request_id` (a UUID), and `data`. A failure, at any endpoint, has the same envelope with `success: false` and `error`, in place of `data` (`failed` in `src/api/tools.rs`): **`422`** when the tool fails or the body is not its request (`Invalid parameters: ...`, the message MCP answers as `isError`), and **`400`** when the body is not JSON. Every endpoint reads its body as JSON whatever its `Content-Type` says, and no body as no arguments. Numbers in `data` are rounded to 15 significant digits, as everywhere Forge writes a number.

For the five own endpoints, a request their tool fails is **`422`** with `success: false` and `error`, the words the MCP tool fails with: `Validation failed: ...`, `Calculation failed: ...`, `Audit failed: ...`, `Export failed: ...`, `Import failed: ...`, or the message of a path that cannot be used (a file that is not there, one outside `--root`), unprefixed. The line is the tool's: the core function failing. A model that is read and checked but does not pass (a stored value that differs from its formula, a formula with no stored result, an `expect:` not met) is an answer, `200` with `valid: false` and its `message` and `result`, as `forge_validate` answers `passed: false`; so `calculated`, `audited`, `exported` and `imported` are `true` in every answer, kept for the clients that read them. A write-up refused (the `.md` file outside `--root`, a `scenario` or `content` beside it, `markdown` with a `file_path`; for calculate, a link to a model outside `--root`) is `422` too, with the words `forge_calculate` and `forge_validate` give (`write_up_answer` in `src/api/handlers.rs`; ADR-085, addendum of 2026-12-05); validate answers a link to a model outside `--root` `passed: false` with its reason among `not_forges`. The OpenAPI document gives each of the five its `400` and `422`. Every other status comes before a handler, and each but `404` and `405` is in the envelope, with a `request_id`:

| Status | From | Body |
| --- | --- | --- |
| `403` | `listed_origin`: an `Origin` header that is not the server's own (its host and port the `Host` header's) and that `--cors-origin` does not list; a browser sends one from a page, other programs none | `{"success": false, "request_id": ..., "error": "Requests from this origin are refused: list it with --cors-origin"}` |
| `403` | the guard: a `Host` header that does not name this machine, when listening on loopback | `{"success": false, "request_id": ..., "error": "Host header must name this machine"}` |
| `401` | the guard: a token is configured and the request to `/api/` has none, or another | `{"success": false, "request_id": ..., "error": "Missing or invalid API token"}`, with `WWW-Authenticate: Bearer` |
| `413` | axum's default body limit, 2 MB, on every endpoint that reads a body (read as `Bytes`, by the tools' endpoints and the five's `Arguments` alike); `too_large` in `src/api/server.rs` answers it | `{"success": false, "request_id": ..., "error": "The body is over 2 MB: send a smaller model, or its file_path"}` |
| `404`, `405` | axum's router: no such path, or not its method | empty |

A request that panics, at any endpoint, ends alone and the server goes on serving (ADR-089): tower-http's `CatchPanicLayer`, the outermost layer of `build_router` but CORS (`serve_until` adds the request log, `TraceLayer`, outside both), answers **`500`** with the envelope, `success: false` and `error` that says the request stopped on a bug in Forge, with the panic's message and where to report it (`stopped` in `src/api/server.rs`). A tool runs on a blocking thread (`off_thread` in `src/api/tools.rs`), and its panic is resumed on the request's task, so the layer reads the panic's own message.

No request has a time limit, and one whose client has gone still runs to its end. The five endpoints of their own (validate, calculate, audit, export, import) run their core on a blocking thread, as a tool does (`off_response` in `src/api/tools.rs`), so a slow calculation holds none of the runtime's worker threads and `/health` answers while it runs; [13](13-LIMITS.md#limits-of-the-ways-in) has the sizes and times of each way in.

## The OpenAPI document

`GET /api/v1/openapi.json` answers an OpenAPI 3.1 document built when the server starts (`openapi` in `src/api/tools.rs`), with a path for every endpoint above, itself included. Each tool's request body is the schema `tools/list` gives the tool, its `$defs` moved to `components.schemas`; the five own endpoints' bodies are schemars' schemas of their request types. OpenAPI 3.1's schema objects are JSON Schema 2020-12, which schemars writes, so no schema is translated. The document says each answer's envelope and not the shape of `data`: the MCP tools declare no output schema either. Tests check that every reference resolves, every schema is valid, the operation ids are unique, and that goal seek's body is its listed schema and `edit`'s has its `$defs` moved (the other tools' bodies are made by the same code); and that every served tool answers over REST what it answers over MCP (ADR-081).

## Security

The API reads and writes the files a request names, with the permissions of the user who runs it. So it starts closed (`ApiConfig` and `ApiConfig::check` in `src/api/server.rs`):

```mermaid
flowchart TB
    start["forge serve"] --> check{"ApiConfig::check and Root::new:<br/>an empty token, --cors-origin '*' or one<br/>that is not a header value, --root not a folder?"}
    check -- yes --> refuse["refuses to start"]
    check -- no --> host{"--host is loopback?<br/>(127.0.0.1, ::1, localhost: the default)"}
    host -- no --> tok{"a token?<br/>(--token or FORGE_API_TOKEN)"}
    tok -- no --> refuse
    tok -- yes --> listen["listens"]
    host -- yes --> listen
    listen --> req["each request"]
    req --> cors{"--cors-origin given?<br/>(the outer layer, before the guard)"}
    cors -- "no: browsers refuse<br/>cross-origin JSON" --> origin
    cors -- "yes: only those origins" --> origin{"an Origin header of another origin<br/>than this server, not listed<br/>by --cors-origin?"}
    origin -- yes --> r403o["403: a page of another site refused"]
    origin -- no --> rebinding{"loopback, and the Host header<br/>names another machine?"}
    rebinding -- yes --> r403["403: DNS rebinding refused"]
    rebinding -- no --> bearer{"a path under /api/,<br/>and a token configured?"}
    bearer -- "yes, missing or wrong<br/>(compared in constant time)" --> r401["401"]
    bearer -- "no, or right" --> handler["the handler"]
    handler --> root{"--root given?"}
    root -- yes --> inside["each path, and each file a model includes,<br/>resolved and refused unless inside it"]
    root -- no --> any["any path the user can reach"]
```

| Setting | Flag | Environment | Default |
| --- | --- | --- | --- |
| Address | `--host`, `--port` | `FORGE_HOST`, `FORGE_PORT` | `127.0.0.1:8080` |
| Token on `/api/v1/*` | `--token` | `FORGE_API_TOKEN` | none (required off loopback) |
| Browser origins | `--cors-origin` (repeatable) | | none |
| Folder every path stays in | `--root` | | none |

The token holds for every path under `/api/`, the tools' and the OpenAPI document's included; `/`, `/health` and `/version` answer without it (`guard` in `src/api/server.rs`). A request with an `Origin` header of another origin than the server's own, that `--cors-origin` does not list, is refused on every path (`listed_origin` in `src/api/server.rs`); a page served from the API's own host and port, by a proxy in front of it, needs no listing, and a page that rebinds its name to this machine meets the `Host` check instead. Without it, a page of another site could still reach every route that reads a body, since each reads it whatever its `Content-Type`, with a `text/plain` request that a browser sends without asking first. `--root` holds for every endpoint that names a file. It limits what requests name; it is not a sandbox (a process that can change links inside the root while a request runs can get around it, as `src/path_root.rs` says).

[12 - Security](12-SECURITY.md) has every way in, what each trusts, and what stops each threat.

## Running and tests

`run_api_server` binds, serves until Ctrl+C or SIGTERM, and shuts down gracefully. Its tests run in-process: `build_router` is exercised with axum's `oneshot` for the endpoints and every refusal of the guard and of `ApiConfig::check` (a few older tests, the `404` one among them, build a router of one route), and a few tests serve on a free port until told to stop, by Ctrl+C and SIGTERM too, so the whole server is covered without a separate process.

```bash
forge serve                                   # 127.0.0.1:8080, no token needed
FORGE_API_TOKEN=... forge serve --host 0.0.0.0 --root /srv/models
curl -s localhost:8080/api/v1/calculate -H 'Content-Type: application/json' \
  -d '{"file_path": "model.yaml", "dry_run": true}'
```
