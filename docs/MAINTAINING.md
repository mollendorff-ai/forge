# Maintaining Forge

For the person who makes releases and merges pull requests: the release lane's session, by [AGENTS.md](../AGENTS.md#working-in-lanes). A contributor reads [CONTRIBUTING.md](../CONTRIBUTING.md); the design is in [docs/architecture/](architecture/README.md). This page says what the workflows do when a release is made, so that each step can be checked against them.

Every claim below is read from `.github/workflows/ci.yml` or `.github/workflows/release.yml`, and `validation/repo/src/roles.rs` fails when a job, a script, a secret or a file this page names is not there.

## What makes a release

A release is a version in `Cargo.toml` on `main` that has no tag yet. Nothing else starts one.

1. A pull request that changes the version is merged to `main`.
2. CI runs on that push. Its `Auto Release` job (`auto-release` in `ci.yml`) runs after the `test`, `lint`, `build` and `repo-checks` jobs pass. It reads `version` from `Cargo.toml` and creates the tag `v<version>` (an annotated tag, through the API if `git push` of the tag is refused). It then starts the Release workflow with `gh workflow run release.yml --ref v<version>`, because a tag pushed with `GITHUB_TOKEN` does not start workflows. If the tag exists but its GitHub release does not, and no Release run is queued or running, the next push to `main` starts it again.
3. The Release workflow (`release.yml`) runs the jobs below.

### The jobs of the Release workflow

| Job | What it does |
| --- | --- |
| `test` | The gate: `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --verbose` and `cargo build --release`, on stable |
| `build` | Builds the binary for five targets (Linux x86_64 and ARM64 musl, macOS ARM and Intel, Windows x86_64) with `FORGE_RELEASE=1` on the four native builds, so they carry no commit stamp (the cross build of Linux ARM64 does not set it, and is plain because the commit is the release's tag), and uploads an archive for each: `.tar.gz`, `.zip` on Windows |
| `release` | Writes `checksums.txt` with `scripts/release-checksums.sh`, checks it with `sha256sum -c`, signs one build attestation with the five archives as its subjects (`actions/attest-build-provenance`) and writes its bundle as `forge.intoto.jsonl`, makes the SBOM `forge.cdx.json` (`cargo-cyclonedx`, from `Cargo.lock`), signs each archive and the SBOM keylessly (`cosign sign-blob`, one `<file>.sigstore` bundle each), creates the GitHub release with generated notes, then downloads every asset and checks `checksums.txt` again |
| `studio` | Starts the `pages.yml` workflow for this tag, which publishes Forge Studio at <https://forge.mollendorff.ai/> |
| `publish` | `cargo publish` to crates.io with the `CRATES_IO_TOKEN` secret; it does not fail the run when the version is already published (`continue-on-error`) |
| `mcp-registry` | Publishes `server.json` as this version's entry in the [MCP Registry](https://registry.modelcontextprotocol.io/) with `mcp-publisher` (pinned by version and checksum), signed in with the job's own OIDC token: no secret. It checks first that `server.json` names the tag's version, and tries the publish five times while crates.io serves the new version |
| `homebrew` | Downloads the release's `checksums.txt`, writes `Formula/forge.rb` with `scripts/homebrew-formula.sh`, opens a pull request from `release/formula-<version>` with the token of a GitHub App, queues it and waits until it has merged: `main`'s ruleset takes no push from a job. The App has Contents and Pull requests read and write, is installed on this repository alone and is not on the ruleset's bypass list; its key is the `FORMULA_APP_PRIVATE_KEY` secret and its id the `FORMULA_APP_ID` variable of the environment `release-formula`, which only a tag matching `v*` may use |
| `install` | Calls `install.yml`: `brew install` and `cargo binstall` as a user runs them, each of which must print the released version |

`build`, `release`, `studio`, `publish`, `mcp-registry` and `homebrew` each need the job before them (`test`, then `build`, then `release`; `studio`, `publish` and `homebrew` after `release`; `mcp-registry` after `publish`; `install` after `homebrew` and `publish`). A red `test` stops everything, so nothing is built from a commit that does not pass the gate.

## Making a release

Do these in one pull request, as the release commits before it did (`git log --grep "Release 10.0.0"`):

1. **Choose the version.** Forge is a release candidate (`10.0.0-rc.N`); the next is `rc.N+1`. [STABILITY.md](STABILITY.md) says what the stable release waits for: a candidate published for two weeks with no open report of a wrong answer. A wrong answer fixed in a release starts the two weeks again from that candidate.
2. **Change the version in the places that write it:** `version` in `Cargo.toml`, the `mollendorff-forge` entry of `Cargo.lock` (run `cargo build` and commit what it changes), the status line of `README.md` ("Forge is a release candidate (v10.0.0-rc.N)"), the first paragraph of `docs/STABILITY.md`, the `Cargo.toml` example of `docs/EMBEDDING.md`, and the version in `CITATION.cff` (with its `date-released`, the release's date), in `server.json` (the MCP Registry's entry, twice), in `.claude-plugin/marketplace.json` (the Claude Code plugin's entry) in `skills/.claude-plugin/plugin.json` (the plugin's own manifest) and in `plugins/mollendorff-forge-mcp/.claude-plugin/plugin.json` (the manifest of the plugin of `forge mcp`), which `validation/repo` holds against `Cargo.toml`. `.well-known/security.txt` carries an `Expires` date a year ahead (2027-11-26 now); no test fails when it passes, so renew it in the release before that date. `Formula/forge.rb` is written by the `homebrew` job after the release; leave it.
3. **Date the changelog.** Run `make changelog VERSION=10.0.0-rc.N`: [scriv](https://scriv.readthedocs.io) moves every fragment in `changelog.d/` (each change adds one, [changelog.d/README.md](../changelog.d/README.md)) into `CHANGELOG.md` under `## [10.0.0-rc.N] - YYYY-MM-DD`, sorted into Added, Changed, Fixed and Removed, and deletes the fragments. Add a short paragraph under the new heading. `## [Unreleased]` keeps only its two comment lines, scriv's marker last. A merge of `main` into the release branch after `make changelog` can bring a new fragment: running scriv again adds a second heading, so fold the fragment into the release's sections by hand (dropping its `<!-- test: ... -->` comment, as scriv does), `git rm` it, and name a fix a user would notice in the release's paragraph (done for #722 in rc.46).
4. **Read the risks.** Read [the register of known risks](architecture/16-RISKS.md): move a row whose item is done to its Closed table (`validation/repo/src/risks.rs` fails on one), read again a row whose date is older than the last release and date it, and add what this release leaves open (a new duplicate crate, a ceiling nearer its limit). A risk that is a wrong answer holds the stable release ([STABILITY.md](STABILITY.md)). **Then move the finished items**: for every lane that has items in its `done:`, run `scripts/roadmap-archive.py <lane>` (ADR-098). It moves them, word for word, to `.asimov/done/<lane>.yaml` and prints their ids; `cargo test -p mollendorff-forge-repo -- lanes risks` then holds that no id was lost or doubled.
5. **Queue it only when CI is green on the pull request, and read `main`'s own run after the merge.** `ci.yml` calls `validation.yml`, so `CI passed`, the one check the merge queue requires, also fails when a Gnumeric, R or games suite does. A release made from a red `main` publishes what the checks refused.
6. **Watch the run.** Open the Actions tab: `CI` on `main` (its `Auto Release` job), then `Release` (its `Install check` jobs come last), then `Studio on Pages`. The release page must have five archives, `checksums.txt`, `forge.cdx.json`, `forge.intoto.jsonl` (the build provenance, one line) and a `.sigstore` bundle for each archive and for the SBOM (six).

## After a release

- `brew install mollendorff-ai/forge/forge` and `cargo binstall mollendorff-forge` print the new version (the `Install` workflow checks both).
- `gh attestation verify <archive> --repo mollendorff-ai/forge` verifies where an archive was built.
- `cosign verify-blob --bundle <file>.sigstore --certificate-identity-regexp 'https://github.com/mollendorff-ai/forge/' --certificate-oidc-issuer https://token.actions.githubusercontent.com <file>` accepts an archive or the SBOM, and rejects one that was changed.
- The `crates.io` page for `mollendorff-forge` shows the version. `docs.rs` builds the crate's documentation from `src/lib.rs`.
- <https://forge.mollendorff.ai/> shows the release in its help links, which point at the tag.
- The blog posts of `docs/posts/` are published under <https://forge.mollendorff.ai/blog/> by the same `pages.yml`, which builds them beside Studio (one deployment: a second would replace the first). `posts.yml` starts it with the latest release whenever a post changes on `main`. To publish the posts by hand, run `gh workflow run posts.yml`.

## When a step fails

- **A job fails downloading an artifact ("No artifacts found").** This is the runner, not the change: re-run the failed jobs once, after the whole run has finished.
- **The tag exists and the release does not.** Push to `main` (or run `gh workflow run release.yml --ref v<version>`): `Auto Release` starts the Release workflow again when none is queued or running.
- **`publish` is red.** `crates.io` refuses a version published twice and the job tolerates that; any other failure is the token or the crate, and `cargo publish` can be run by hand with the token.
- **`mcp-registry` is red.** The release is out: nothing is undone. Read the job's log. A version the registry already has is refused, so a re-run after a success fails; any other failure (the README on crates.io not yet serving `mcp-name:`, the registry down, or a `publish` that failed for another reason than a version already there: its `continue-on-error` hides that, so read `publish`'s log too) is cleared by re-running the job once the run has finished.
- **`homebrew` is red.** It opens the formula's pull request and waits up to 140 minutes for the queue to merge it. A red `homebrew` is the token step (the environment, `FORMULA_APP_ID` or `FORMULA_APP_PRIVATE_KEY` is missing or wrong, or the App is not installed on this repository), a pull request the queue ejected or that was closed, or no merge in time. Read the job's log; the release is out and nothing is undone. For an ejected pull request, read the queue's run, fix what it names, and run the job again: it replaces the branch `release/formula-<version>` and reuses a pull request only while it is open; it also fails after five minutes with the pull request neither queued nor merged (the queue let it go). Without the App, write the formula by hand (`scripts/homebrew-formula.sh <version> checksums.txt > Formula/forge.rb`), open its pull request and queue it.

## Weekly and on demand

`.github/workflows/weekly.yml` runs `cargo audit` on the dependencies on Mondays and when `Cargo.lock` changes; on Mondays and on demand it also runs the tests on the toolchains `weekly.yml` lists, and clippy and the property tests (with the week's seed) on stable, so a new Rust release or advisory that breaks the build shows without a code change. `.github/workflows/scorecard.yml` rates how the repository is run (the OpenSSF Scorecard: pinned actions, a security policy, signed releases and the rest) on Tuesdays and on every push to `main`, publishes the score the README's badge shows and uploads the findings to the Security tab; it changes nothing in the repository. `.github/workflows/validation.yml` runs the suites against Gnumeric, LibreOffice, R and the games' reference implementations on Mondays, on a push or pull request that changes `src/`, `validation/` or `Cargo.toml`, and on demand (`workflow_dispatch`, with a seed). A failure there is a wrong answer or a changed engine, and [VALIDATION.md](../VALIDATION.md) says what each suite compares.

## Dependencies

Dependabot opens the pull requests (`.github/dependabot.yml`). A dependency that brings a second version of a crate is not merged by anyone but the maintainer: the duplicate is allowed in `clippy.toml` with its reason and counted in `validation/repo/src/no_skipping.rs` (AGENTS.md, "Libraries before code of our own"). The WebAssembly module of Forge Studio must stay under 3,000,000 bytes gzipped (ADR-070); the `forge-wasm` job of `ci.yml` prints its size.
