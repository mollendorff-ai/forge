//! docs/WORKFLOWS.md names Forge commands in its diagrams and examples; each
//! must be one the binary has, and each page it links to must exist.

/// The commands a text names as `forge <command>`, each once, in order.
#[must_use]
pub fn commands_named(doc: &str) -> Vec<String> {
    let mut named = Vec::new();
    for (i, _) in doc.match_indices("forge ") {
        let word: String = doc[i + 6..]
            .chars()
            .take_while(|c| c.is_ascii_lowercase() || *c == '-')
            .collect();
        if !word.is_empty() && !named.contains(&word) {
            named.push(word);
        }
    }
    named
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{forge, read, root};

    #[test]
    fn commands_are_named_once_each_and_a_name_is_not_one() {
        assert_eq!(
            commands_named(
                "forge calculate, then forge report; forge calculate. Forge, one binary"
            ),
            ["calculate", "report"]
        );
    }

    #[test]
    fn every_command_the_workflows_page_names_exists() {
        let doc = read("docs/WORKFLOWS.md");
        let help = forge(&["--help"]).printed();
        let named = commands_named(&doc);
        for word in [
            "calculate",
            "validate",
            "report",
            "export",
            "variance",
            "mcp",
            "serve",
        ] {
            assert!(
                named.contains(&word.to_string()),
                "the page names forge {word}"
            );
        }
        for word in &named {
            // "forge validate" and the like; "Forge, one binary" is not a command
            assert!(
                help.contains(&format!("  {word} ")),
                "docs/WORKFLOWS.md names `forge {word}`, which `forge --help` does not list"
            );
        }
        for page in ["docs/PROMPTS.md", "docs/MCP.md"] {
            assert!(root().join(page).exists(), "{page}");
        }
        assert!(
            doc.contains("```mermaid"),
            "the diagrams are Mermaid, which GitHub draws"
        );
    }

    #[test]
    fn a_page_only_change_runs_the_repository_checks() {
        // push lists the paths that start CI, and pull_request lists none:
        // CI passed is the one check a merge queue requires (ADR-092), so it
        // reports on every pull request, and the changes job says which jobs
        // a change needs
        let ci = read(".github/workflows/ci.yml");
        let head = ci.split("\nconcurrency:").next().unwrap_or_default();
        // A roadmap-only change too: its lanes check holds every roadmap
        for path in ["docs/**", "**/*.md", "skills/**", ".asimov/**"] {
            assert_eq!(
                head.matches(&format!("      - '{path}'\n")).count(),
                1,
                "{path} is in the filter of push"
            );
        }
        let pull_request = head
            .split("\n  pull_request:")
            .nth(1)
            .and_then(|rest| rest.split("\n  merge_group:").next())
            .unwrap_or_default();
        assert!(
            !pull_request.contains("\n    paths:"),
            "pull_request has no paths filter, so CI passed reports on every pull request"
        );
        assert!(
            head.contains("\n  merge_group:\n"),
            "ci.yml runs in the merge queue"
        );
    }

    #[test]
    fn the_mutant_shards_run_on_a_pull_request_whenever_the_plan_found_a_mutant() {
        // With no if:, the implicit success() reads every job up the chain,
        // and queue-mutants (skipped on a pull request) skipped the shards:
        // Mutants on the diff then failed every pull request with a mutant
        let ci = read(".github/workflows/ci.yml");
        let shard = ci
            .split("\n  mutants-shard:\n")
            .nth(1)
            .and_then(|rest| rest.split("\n    steps:").next())
            .unwrap_or_default();
        let condition = shard
            .lines()
            .find(|line| line.starts_with("    if:"))
            .unwrap_or_default();
        for part in [
            "!cancelled()",
            "needs.mutants-plan.result == 'success'",
            "needs.mutants-plan.outputs.count != '0'",
        ] {
            assert!(
                condition.contains(part),
                "the shard job's if: has {part}: {condition}"
            );
        }
        assert!(
            !condition.contains("queue-mutants"),
            "the shards do not wait on the queue's decision, the plan does"
        );
    }

    /// The `if:` line of the job `id` of `ci`, as written.
    fn job_condition(ci: &str, id: &str) -> String {
        ci.split(&format!("\n  {id}:\n"))
            .nth(1)
            .and_then(|rest| rest.split("\n    steps:").next())
            .and_then(|job| job.lines().find(|line| line.starts_with("    if:")))
            .unwrap_or_default()
            .to_string()
    }

    #[test]
    fn a_run_a_newer_push_cancels_does_not_end_with_a_red_gate() {
        // always() runs a job in a run that a newer push has cancelled, and
        // CI passed, which sees its needs cancelled, then fails: a red check
        // and a mailed failure on a head nobody waits for. !cancelled() skips
        // it there; in a live run it still reaches the gate, which fails on
        // a failed, a cancelled or an unexpectedly skipped job
        let ci = read(".github/workflows/ci.yml");
        for id in ["mutants-plan", "mutants", "ci-passed"] {
            let condition = job_condition(&ci, id);
            assert!(condition.contains("!cancelled()"), "{id}: {condition}");
            assert!(!condition.contains("always()"), "{id}: {condition}");
        }
        assert!(
            ci.contains("if result in (\"failure\", \"cancelled\"):"),
            "the gate still fails on a failed or cancelled job of a live run"
        );
        assert_eq!(
            job_condition("", "ci-passed"),
            "",
            "a missing job has no condition"
        );
    }

    /// The actions `text` of the workflow `path` uses without pinning them to
    /// a commit
    fn unpinned_actions(path: &str, text: &str) -> Vec<String> {
        let mut wrong = Vec::new();
        for line in text.lines() {
            let Some(used) = line
                .trim_start()
                .strip_prefix("- uses: ")
                .or_else(|| line.trim_start().strip_prefix("uses: "))
            else {
                continue;
            };
            let used = used.split_whitespace().next().unwrap_or_default();
            let pinned = used.rsplit_once('@').is_some_and(|(_, sha)| {
                sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit())
            });
            if !used.starts_with("./") && !pinned {
                wrong.push(format!("{path}: {used}"));
            }
        }
        wrong
    }

    /// An action is pinned to a commit
    /// (a tag can be moved), so that what runs is what was reviewed.
    #[test]
    fn every_action_is_pinned_to_a_commit() {
        let mut wrong = Vec::new();
        let dir = root().join(".github/workflows");
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            wrong.extend(unpinned_actions(&path.display().to_string(), &text));
        }
        assert!(
            wrong.is_empty(),
            "actions not pinned to a commit: {wrong:#?}"
        );
    }

    #[test]
    fn an_action_on_a_tag_is_named() {
        let sha = "3d3c42e5aac5ba805825da76410c181273ba90b1";
        let text = format!(
            "steps:\n  - uses: actions/checkout@{sha} # v7\n  - uses: actions/cache@v4\n    \
             uses: ./local\n  - run: echo uses: x\n"
        );
        assert_eq!(
            unpinned_actions("ci.yml", &text),
            ["ci.yml: actions/cache@v4"]
        );
    }

    #[test]
    fn the_scorecard_runs_weekly_and_on_main_and_the_readme_shows_its_badge() {
        let workflow = read(".github/workflows/scorecard.yml");
        for needed in [
            "schedule:",
            "branches: [ main ]",
            "publish_results: true",
            "permissions: read-all",
        ] {
            assert!(workflow.contains(needed), "scorecard.yml has `{needed}`");
        }
        assert!(read("README.md")
            .contains("https://api.scorecard.dev/projects/github.com/mollendorff-ai/forge/badge"));
    }

    #[test]
    fn codeql_analyses_the_rust_and_the_workflows_on_pull_requests_and_weekly() {
        let workflow = read(".github/workflows/codeql.yml");
        for needed in [
            "pull_request:",
            "schedule:",
            "language: [ rust, actions ]",
            "github/codeql-action/init@",
            "github/codeql-action/analyze@",
            "permissions: read-all",
        ] {
            assert!(workflow.contains(needed), "codeql.yml has `{needed}`");
        }
    }

    /// Each workflow that reports on a pull request also runs on the merge
    /// queue's branch (ADR-092, R-MERGE-QUEUE-ADR-092).
    #[test]
    fn every_workflow_that_runs_on_a_pull_request_runs_in_the_merge_queue() {
        // validation.yml runs there as ci.yml's job
        for name in ["ci", "codeql", "diagrams", "expected-values"] {
            let workflow = read(&format!(".github/workflows/{name}.yml"));
            let triggers = workflow.split("\njobs:").next().unwrap_or_default();
            assert!(
                triggers.contains("\n  merge_group:"),
                "{name}.yml runs on merge_group"
            );
        }
        // The title and description it reads exist only on a pull request
        let expected = read(".github/workflows/expected-values.yml");
        assert!(expected.contains("if: github.event_name == 'pull_request'"));
    }

    #[test]
    fn a_failing_validation_suite_fails_ci_passed() {
        // ADR-092's addendum of 2026-12-13: CI passed is the one required
        // check and needs only ci.yml's jobs, so validation.yml is called by
        // ci.yml, and runs once: it has no trigger of its own for a change
        let validation = read(".github/workflows/validation.yml");
        let triggers = validation.split("\njobs:").next().unwrap_or_default();
        for trigger in ["workflow_call:", "schedule:", "workflow_dispatch:"] {
            assert!(triggers.contains(&format!("\n  {trigger}")), "{trigger}");
        }
        for trigger in ["push:", "pull_request:", "merge_group:"] {
            assert!(!triggers.contains(&format!("\n  {trigger}")), "{trigger}");
        }
        assert!(!triggers.contains("\nconcurrency:"), "the caller's applies");
        let ci = read(".github/workflows/ci.yml");
        assert!(ci.contains("\n    uses: ./.github/workflows/validation.yml\n"));
        let gate = ci.split("\n  ci-passed:\n").nth(1).unwrap_or_default();
        let gate = gate.split("\n  update-docs:\n").next().unwrap_or_default();
        assert!(gate.contains("\n      - validation\n"), "the gate needs it");
        assert!(
            gate.contains(
                r#"always = ["changes", "build", "repo-checks", "vscode", "validation"]"#
            ),
            "and wants it to succeed on every change"
        );
    }

    #[test]
    fn no_suite_can_outlast_the_merge_queue() {
        // The ruleset drops a queue entry whose checks take over 90 minutes
        // (check_response_timeout_minutes), and names no failed step
        let parsed: serde_json::Value =
            yaml_serde::from_str(&read(".github/workflows/validation.yml")).unwrap();
        let jobs = parsed["jobs"].as_object().expect("jobs");
        for (id, job) in jobs {
            let minutes = job["timeout-minutes"].as_u64();
            assert!(minutes.is_some_and(|m| m < 90), "{id}: {minutes:?}");
            for step in job["steps"].as_array().expect("steps") {
                let limit = step["timeout-minutes"].as_u64();
                assert!(limit < minutes, "{id}: {limit:?}");
            }
        }
    }

    /// Run the step of validation.yml that says whether the suites run, in a
    /// repository whose last commit adds `path`, or moves `from` there, as for
    /// `event`. The base is the commit before it, or `base`. Gives whether it succeeded and what
    /// it wrote to `GITHUB_OUTPUT`.
    fn suites_run(
        event: &str,
        from: Option<&str>,
        path: &str,
        base: Option<&str>,
    ) -> (bool, String) {
        let parsed: serde_json::Value =
            yaml_serde::from_str(&read(".github/workflows/validation.yml")).unwrap();
        let script = parsed["jobs"]["changes"]["steps"][1]["run"]
            .as_str()
            .expect("the step that says whether the suites run")
            .to_string();
        let dir = tempfile::tempdir().expect("a folder");
        let git = |args: &[&str]| {
            let out = crate::outside_this_repository(&mut std::process::Command::new("git"))
                .current_dir(dir.path())
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
                .args([
                    "-c",
                    "commit.gpgsign=false",
                    "-c",
                    "core.hooksPath=/dev/null",
                ])
                .args(args)
                .output()
                .expect("git runs");
            assert!(out.status.success(), "git {args:?}: {out:?}");
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        git(&["init", "-q"]);
        let write = |at: &str| {
            let file = dir.path().join(at);
            std::fs::create_dir_all(file.parent().expect("a parent")).expect("its folder");
            std::fs::write(file, "x").expect("the file");
        };
        if let Some(from) = from {
            write(from);
            git(&["add", "-A"]);
        }
        git(&["commit", "-q", "--allow-empty", "-m", "base"]);
        let first = git(&["rev-parse", "HEAD"]);
        if let Some(from) = from {
            std::fs::remove_file(dir.path().join(from)).expect("moved away");
        }
        write(path);
        git(&["add", "-A"]);
        git(&["commit", "-q", "-m", "change"]);
        let base = base.map_or(first, str::to_string);
        let output = dir.path().join("github_output");
        let ran = crate::outside_this_repository(&mut std::process::Command::new("bash"))
            .args(["--noprofile", "--norc", "-e", "-c", &script])
            .current_dir(dir.path())
            .env("GITHUB_OUTPUT", &output)
            .env("EVENT", event)
            .env("QUEUE_BASE", &base)
            .env("QUEUE_HEAD", "HEAD")
            .env("PUSH_BASE", &base)
            .output()
            .expect("bash runs the step");
        (
            ran.status.success(),
            std::fs::read_to_string(output).unwrap_or_default(),
        )
    }

    #[test]
    fn the_suites_run_for_what_they_read_whatever_the_event() {
        for event in ["pull_request", "merge_group", "push"] {
            for path in [
                "src/lib.rs",
                "validation/r/a.yaml",
                "Cargo.toml",
                // A dependency bump can change an answer
                "Cargo.lock",
                "build.rs",
                ".cargo/config.toml",
                ".github/workflows/validation.yml",
            ] {
                assert_eq!(
                    suites_run(event, None, path, None),
                    (true, "run=true\n".to_string()),
                    "{event} {path}"
                );
            }
            assert_eq!(
                suites_run(event, None, "docs/a.md", None),
                (true, "run=false\n".to_string()),
                "{event}: a page"
            );
            // A case moved out of a suite is a case the suite lost
            assert_eq!(
                suites_run(event, Some("validation/r/a.yaml"), "docs/a.yaml", None),
                (true, "run=true\n".to_string()),
                "{event}: moved out"
            );
        }
        for event in ["schedule", "workflow_dispatch"] {
            assert_eq!(
                suites_run(event, None, "docs/a.md", None),
                (true, "run=true\n".to_string()),
                "{event}"
            );
        }
    }

    #[test]
    fn a_diff_that_fails_does_not_skip_the_suites() {
        // Skipped suites are a success to CI passed: a base git does not
        // have must fail the step instead
        for event in ["merge_group", "push"] {
            let (ok, output) = suites_run(event, None, "src/lib.rs", Some(&"1".repeat(40)));
            assert!(!ok, "{event}");
            assert_eq!(output, "", "{event}");
        }
    }
}
