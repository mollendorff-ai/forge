# 11 - Distribution

How Forge gets from this repository to the people and agents that use it: what a release publishes, through which channel, where each piece then runs, and how a user checks what they got. Each release job, and what it needs before it, is in [MAINTAINING.md](../MAINTAINING.md#the-jobs-of-the-release-workflow); this page is the view from the other end, where each piece ends up.

## From a tag to each channel

A release is a version on `main` with no tag yet ([MAINTAINING.md](../MAINTAINING.md#what-makes-a-release)). CI tags it and starts the Release workflow (`.github/workflows/release.yml`), and every channel below is filled from that one run, except those that read `main` itself.

```mermaid
flowchart TB
    main["<b>main</b><br/>[the repository's default branch]"]:::container
    subgraph rel["Release workflow, on the tag"]
        build["<b>build</b><br/>five targets: Linux x86_64 and ARM64 musl,<br/>macOS ARM and Intel, Windows x86_64"]:::component
        release["<b>release</b><br/>checksums.txt, attestation,<br/>SBOM, cosign bundles"]:::component
        publish["<b>publish</b><br/>cargo publish"]:::component
        registryjob["<b>mcp-registry</b><br/>mcp-publisher, OIDC"]:::component
        homebrew["<b>homebrew</b><br/>writes Formula/forge.rb"]:::component
        studiojob["<b>studio</b><br/>starts pages.yml"]:::component
    end
    ghr[("<b>GitHub Releases</b><br/>[External]<br/>archives, checksums.txt, forge.cdx.json,<br/>forge.intoto.jsonl, *.sigstore")]:::external
    crates[("<b>crates.io</b><br/>[External]<br/>mollendorff-forge")]:::external
    registry[("<b>MCP Registry</b><br/>[External]<br/>io.github.mollendorff-ai/forge")]:::external
    pages[("<b>GitHub Pages</b><br/>[External]<br/>forge.mollendorff.ai")]:::external
    raw[("<b>The repository on GitHub</b><br/>[External]<br/>files of main")]:::external

    main -- "Auto Release tags v&lt;version&gt;" --> build
    build --> release --> ghr
    release --> publish --> crates
    publish --> registryjob --> registry
    release --> homebrew -- "pull request, queued" --> main
    release --> studiojob -- "build of the tag" --> pages
    main -- "served as it is" --> raw
    classDef container fill:#438dd5,stroke:#2e6295,color:#fff
    classDef component fill:#85bbf0,stroke:#5d82a8,color:#000
    classDef external fill:#999999,stroke:#6b6b6b,color:#fff
    classDef boundary fill:none,stroke:#888,stroke-dasharray:5 5
    class rel boundary
```

## Where each piece runs

```mermaid
flowchart TB
    subgraph machine["A user's machine [Deployment node: Linux, macOS or Windows]"]
        bin["<b>forge</b><br/>[Container: the binary]<br/>~/.local/bin, Homebrew's prefix<br/>or ~/.cargo/bin"]:::container
        client["<b>An MCP client</b><br/>[External: Claude Code, Codex, Cursor, ...]<br/>starts forge mcp over stdio"]:::external
        plugin["<b>The plugins and the skill</b><br/>[Files: the client's plugin cache<br/>or .claude/skills]"]:::container
        lib["<b>A Rust program</b><br/>[External]<br/>with the crate compiled in"]:::external
    end
    subgraph browser["A browser [Deployment node: any device]"]
        page["<b>Forge Studio</b><br/>[Container: page, worker, forge-wasm]"]:::container
        cache[("<b>Cache API, localStorage</b><br/>the page's files, the open models")]:::container
    end
    subgraph server["A server or CI runner [Deployment node]"]
        serve["<b>forge serve</b> or <b>forge validate</b><br/>[Container: the same binary]"]:::container
    end

    ghr[("<b>GitHub Releases</b>")]:::external
    crates[("<b>crates.io</b>")]:::external
    raw[("<b>The repository on GitHub</b>")]:::external
    pages[("<b>GitHub Pages</b>")]:::external
    registry[("<b>MCP Registry</b>")]:::external

    ghr -- "install.sh, forge update,<br/>brew, cargo binstall" --> bin
    crates -- "cargo install builds it" --> bin
    crates -- "cargo add" --> lib
    raw -- "claude plugin install,<br/>npx skills add" --> plugin
    registry -- "the client finds the entry" --> client
    plugin -- "declares forge mcp" --> client
    client -- "runs, from the PATH" --> bin
    pages -- "first visit, then each new release" --> page
    page --> cache
    ghr -- "install.sh in a job" --> serve
    classDef container fill:#438dd5,stroke:#2e6295,color:#fff
    classDef external fill:#999999,stroke:#6b6b6b,color:#fff
    classDef boundary fill:none,stroke:#888,stroke-dasharray:5 5
    class machine,browser,server boundary
```

None of the agent's ways in carries the binary: the plugin of `forge mcp` declares a command that must be on the `PATH`, and the skill's first step installs it (ADR-086). So every path to running Forge on a machine goes through one of the binary's channels.

## The channels

| Channel | What a user runs | What it gives | Which version | Written by | How a user checks it |
| --- | --- | --- | --- | --- | --- |
| `install.sh` | `curl -fsSL .../install.sh \| sh` | the binary in `~/.local/bin` (Linux, macOS) | the latest release (or `--version`) | the script on `main`; the archives of the release | the script checks the archive against `checksums.txt` |
| `forge update` | `forge update` | the binary, replaced in place | the latest release | `src/cli/commands/update.rs` | the same check against `checksums.txt` |
| Homebrew | `brew tap mollendorff-ai/forge https://github.com/mollendorff-ai/forge`, then `brew install mollendorff-ai/forge/forge` | the binary | the release in `Formula/forge.rb` | the `homebrew` job, after the release | the formula's `sha256` of each archive |
| `cargo binstall` | `cargo binstall mollendorff-forge` | the release's archive, by `[package.metadata.binstall]` | the newest on crates.io | `Cargo.toml`, the `publish` job | binstall's own checks |
| `cargo install` | `cargo install mollendorff-forge` | the binary, built on the machine | the newest on crates.io | the `publish` job | crates.io's checksum in the index |
| GitHub Releases | download an archive | the binary, and the files to check it | that release | the `release` job | `sha256sum -c checksums.txt`, `gh attestation verify`, `cosign verify-blob` with its `.sigstore` bundle ([SECURITY.md](../../SECURITY.md#checking-a-download)) |
| crates.io, as a library | `cargo add mollendorff-forge` | the engine crate ([EMBEDDING.md](../EMBEDDING.md)) | the version asked for | the `publish` job | `Cargo.lock` |
| Forge Studio | open <https://forge.mollendorff.ai/> | the page, forge-wasm and the examples of the release | the latest release | `pages.yml`, started by the `studio` job | the version the page shows; `pages.yml`'s last job opens the published page and compares its numbers with Forge's |
| The blog | open <https://forge.mollendorff.ai/blog/> | the posts of `docs/posts/`, built into pages under `/blog/` of Studio's site | `main`'s posts, with Studio of the latest release | `pages.yml` (it builds the posts beside Studio: one deployment, which a second would replace), started by the `studio` job and by `posts.yml` when a post changes on `main` | `validation/repo/src/posts_site.rs`: the links lead to pages that exist and the sitemap names each page once |
| MCP Registry | an MCP client's search | the entry: the crate's name and version, run as `forge mcp` | the latest release | the `mcp-registry` job, from `server.json` | the entry names `io.github.mollendorff-ai/forge` |
| Claude Code marketplace | `claude plugin marketplace add mollendorff-ai/forge` | the plugins `mollendorff-forge` (the skill) and `mollendorff-forge-mcp` (`forge mcp`) | `main` | `.claude-plugin/marketplace.json`, `skills/`, `plugins/` | the plugin's version, held to `Cargo.toml` by `metadata.rs` |
| The skill alone | `npx skills add mollendorff-ai/forge --skill forge-modelling` | `skills/forge-modelling/` | `main` | `skills/` | |
| Pages for agents | `llms.txt`, Context7 | links to the guide and reference on `main` | `main` | `llms.txt`, `context7.json` | |
| The model schema | `$schema` in an editor | `schema/forge.schema.json` | `main` | `schema/` | |
| VS Code extension | `npx vsce package`, then install the `.vsix` | formula colours, the schemas | the commit it is built from | `editors/vscode/`; not on the Marketplace | |

## Two clocks: the release and main

Most channels give the latest release. The marketplace, the skill, `llms.txt`, Context7 and the schema's URL give `main`, which other lanes merge into several times an hour. So between two releases an agent can read, in the skill or a page `llms.txt` points to, a flag or tool that its installed `forge` does not have yet. [SESSIONS.md](../SESSIONS.md) holds pages to naming only what the newest release has, and says how to tell (`git tag --contains`). `install.sh` is read from `main` too, but installs the latest release's archives, so a change to the script reaches users at once and a change to Forge only with a release.

The plugin's version in `.claude-plugin/marketplace.json` and in each `plugin.json` is the release's, held to `Cargo.toml` by `metadata.rs`; the files under it are `main`'s.

## Checking a release reached each channel

| Channel | Checked by | When |
| --- | --- | --- |
| GitHub Releases | the `release` job downloads every asset and runs `sha256sum -c checksums.txt` | each release |
| Homebrew and `cargo binstall` | `install.yml`: installs as a user does, on Linux and macOS, and `forge --version` must name the release | each release, and a pull request that changes `Formula/`, `scripts/homebrew-formula.sh` or `Cargo.toml` |
| `install.sh` | the tests of `validation/repo/src/install_script.rs`, in CI's repository checks | each pull request that changes it |
| Forge Studio | `pages.yml`'s last job opens the published page and checks its numbers | each release |
| The blog | `posts_site.rs` builds the site and checks its links and sitemap | each pull request |
| The version in every file | `metadata.rs` in `validation/repo` | each pull request |
| MCP Registry | the `mcp-registry` job fails when the publish fails | each release |

What is not checked by a workflow: that the marketplace installs (tried by hand when ADR-086 was built), that Context7 has indexed the newest `main`, and the listings in directories that read the MCP Registry.
