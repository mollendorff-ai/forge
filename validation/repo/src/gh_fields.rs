//! What a workflow asks `gh` for is there to be had.
//!
//! The `--json` fields a workflow asks `gh pr view` for must be ones `gh`
//! has: an unknown one ("Unknown JSON field: isInMergeQueue") made the
//! release's homebrew job read UNKNOWN for 140 minutes (rc.51).
//!
//! That job waits for its formula's pull request through the merge queue
//! (roadmap R-FORMULA-WAIT-IN-THE-QUEUE). The wait is a script in
//! `release.yml`, which only a release runs, so it runs here as the runner
//! runs it, with a `gh` that answers as GitHub does and a `sleep` that does
//! not. GitHub takes a queued pull request's auto-merge away: REST's
//! `auto_merge` is null then, and only GraphQL's `isInMergeQueue` says where
//! it is.

/// The fields `gh pr view --json` lists (gh 2.x).
pub const PR_VIEW_FIELDS: [&str; 45] = [
    "additions",
    "assignees",
    "author",
    "autoMergeRequest",
    "baseRefName",
    "baseRefOid",
    "body",
    "changedFiles",
    "closed",
    "closedAt",
    "closingIssuesReferences",
    "comments",
    "commits",
    "createdAt",
    "deletions",
    "files",
    "fullDatabaseId",
    "headRefName",
    "headRefOid",
    "headRepository",
    "headRepositoryOwner",
    "id",
    "isCrossRepository",
    "isDraft",
    "labels",
    "latestReviews",
    "maintainerCanModify",
    "mergeCommit",
    "mergeStateStatus",
    "mergeable",
    "mergedAt",
    "mergedBy",
    "milestone",
    "number",
    "potentialMergeCommit",
    "projectCards",
    "projectItems",
    "reactionGroups",
    "reviewDecision",
    "reviewRequests",
    "reviews",
    "state",
    "statusCheckRollup",
    "title",
    "updatedAt",
];

/// The fields a text asks `gh pr view` for that `gh` does not have.
#[must_use]
pub fn unknown_pr_view_fields(text: &str) -> Vec<String> {
    let mut unknown = Vec::new();
    for line in text.lines().filter(|l| l.contains("gh pr view")) {
        let Some((_, rest)) = line.split_once("--json ") else {
            continue;
        };
        let list = rest.split_whitespace().next().unwrap_or("");
        for field in list.split(',').filter(|f| !f.is_empty()) {
            if !PR_VIEW_FIELDS.contains(&field) {
                unknown.push(field.to_string());
            }
        }
    }
    unknown
}

/// The workflow, by its path from the top.
pub const RELEASE: &str = ".github/workflows/release.yml";

/// The step of the job `homebrew` that waits.
pub const WAIT_STEP: &str = "Wait until the formula is on main";

/// The script of the step that waits for the formula's pull request.
///
/// # Panics
///
/// Panics if the workflow is not YAML or the job `homebrew` has no such step
/// with a script.
#[must_use]
pub fn wait_script(workflow: &str) -> String {
    let parsed: serde_json::Value = yaml_serde::from_str(workflow).expect("a workflow in YAML");
    parsed["jobs"]["homebrew"]["steps"]
        .as_array()
        .expect("a job homebrew with steps")
        .iter()
        .find(|step| step["name"] == WAIT_STEP)
        .and_then(|step| step["run"].as_str())
        .expect("the step that waits, with its script")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn the_field_that_failed_rc51_is_unknown() {
        // gh 2.x: `gh pr view --json` lists autoMergeRequest and no isInMergeQueue
        assert_eq!(
            unknown_pr_view_fields(
                "state=$(gh pr view \"$N\" --json state,autoMergeRequest,isInMergeQueue \\"
            ),
            vec!["isInMergeQueue".to_string()]
        );
    }

    #[test]
    fn known_fields_other_commands_and_a_bare_flag_pass() {
        assert_eq!(
            unknown_pr_view_fields("gh pr view 1 --json state,mergedAt"),
            Vec::<String>::new()
        );
        assert_eq!(
            unknown_pr_view_fields("gh pr list --json nope"),
            Vec::<String>::new()
        );
        assert_eq!(
            unknown_pr_view_fields("gh pr view 1 --web"),
            Vec::<String>::new()
        );
        assert_eq!(
            unknown_pr_view_fields("gh pr view 1 --json ,"),
            Vec::<String>::new()
        );
        assert_eq!(
            unknown_pr_view_fields("gh pr view 1 --json "),
            Vec::<String>::new()
        );
    }

    #[test]
    fn every_workflow_asks_gh_pr_view_for_fields_it_has() {
        let dir = crate::root().join(".github/workflows");
        let mut seen = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let text = std::fs::read_to_string(&path).unwrap();
            seen += 1;
            assert_eq!(
                unknown_pr_view_fields(&text),
                Vec::<String>::new(),
                "{path:?}"
            );
        }
        assert!(seen > 3);
    }

    /// A `gh` that answers each read of pull request 956 with the next line
    /// of `$FAKE_MOMENTS` (the last one repeats), in the shape of the API
    /// that was asked, through the `--jq` filter given. It answers only a
    /// query for these fields, as GitHub's schema names them: GitHub refuses
    /// an unknown one.
    const FAKE_GH: &str = r#"#!/bin/sh
n=$(($(cat "$FAKE_MOMENTS.read" 2>/dev/null || echo 0) + 1))
echo "$n" >"$FAKE_MOMENTS.read"
moment=$(sed -n "${n}p" "$FAKE_MOMENTS")
[ -n "$moment" ] || moment=$(tail -n 1 "$FAKE_MOMENTS")
state=open merged=false queued=false auto=null
case "$moment" in
checks) auto='{"enabledAt":"2026-12-26T05:20:00Z"}' ;;
queued) queued=true ;;
dropped) ;;
merged) state=merged merged=true ;;
closed) state=closed ;;
*) exit 1 ;;
esac
call="$*"
filter=""
while [ $# -gt 1 ]; do
    [ "$1" = --jq ] && filter="$2"
    shift
done
case "$call" in
"api repos/mollendorff-ai/forge/pulls/956 "*)
    [ "$state" = merged ] && state=closed
    json="{\"state\":\"$state\",\"merged\":$merged,\"auto_merge\":$auto}" ;;
"api graphql "*"{ state merged isInMergeQueue autoMergeRequest { enabledAt } }"*"owner=mollendorff-ai "*"name=forge "*"number=956 "*)
    state=$(echo "$state" | tr a-z A-Z)
    json="{\"data\":{\"repository\":{\"pullRequest\":{\"state\":\"$state\",\"merged\":$merged,\"isInMergeQueue\":$queued,\"autoMergeRequest\":$auto}}}}" ;;
*) exit 1 ;;
esac
echo "$json" | jq -r "$filter"
"#;

    /// The wait's exit code, what it printed and how often it read the pull
    /// request, which goes through `moments`.
    fn wait_through(moments: &[&str]) -> (Option<i32>, String, usize) {
        let dir = tempfile::tempdir().expect("a folder");
        for (name, script) in [("gh", FAKE_GH), ("sleep", "#!/bin/sh\n")] {
            let tool = dir.path().join(name);
            std::fs::write(&tool, script).expect("a fake tool");
            std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        }
        let file = dir.path().join("moments");
        std::fs::write(&file, moments.join("\n")).expect("the moments");
        let path = format!(
            "{}:{}",
            dir.path().display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let out = std::process::Command::new("bash")
            .args(["--noprofile", "--norc", "-e", "-c"])
            .arg(wait_script(&read(RELEASE)))
            .env("PATH", path)
            .env("FAKE_MOMENTS", &file)
            .env("GITHUB_REPOSITORY", "mollendorff-ai/forge")
            .env("NUMBER", "956")
            .output()
            .expect("bash runs the wait");
        let reads = std::fs::read_to_string(dir.path().join("moments.read"))
            .map_or(0, |n| n.trim().parse().expect("a count"));
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            reads,
        )
    }

    #[test]
    fn a_pull_request_in_the_merge_queue_is_waited_for_until_it_merges() {
        // #956 of rc.53, as GitHub reported it: enqueued 05:20:47 UTC and
        // merged 05:32:13, eleven reads a minute apart. The job gave up at
        // 05:24:59, after five
        let mut moments = vec!["queued"; 11];
        moments.push("merged");
        let (code, printed, reads) = wait_through(&moments);
        assert_eq!((code, reads), (Some(0), 12), "{printed}");
    }

    #[test]
    fn a_pull_request_waiting_for_its_checks_then_queued_is_waited_for() {
        let mut moments = vec!["checks"; 6];
        moments.extend(["queued"; 6]);
        moments.push("merged");
        let (code, printed, reads) = wait_through(&moments);
        assert_eq!((code, reads), (Some(0), 13), "{printed}");
    }

    #[test]
    fn a_pull_request_the_queue_let_go_fails_on_the_fifth_read() {
        let (code, printed, reads) = wait_through(&["queued", "dropped"]);
        assert_eq!((code, reads), (Some(1), 6), "{printed}");
        assert!(printed.contains("left the queue"), "{printed}");
    }

    #[test]
    fn four_idle_reads_and_then_the_queue_again_start_the_count_over() {
        let moments = [
            "dropped", "dropped", "dropped", "dropped", "queued", "dropped", "dropped", "dropped",
            "dropped", "merged",
        ];
        let (code, printed, reads) = wait_through(&moments);
        assert_eq!((code, reads), (Some(0), 10), "{printed}");
    }

    #[test]
    fn a_closed_pull_request_fails_at_once() {
        let (code, printed, reads) = wait_through(&["closed"]);
        assert_eq!((code, reads), (Some(1), 1), "{printed}");
        assert!(printed.contains("closed without merging"), "{printed}");
    }

    #[test]
    fn a_wait_that_never_reads_the_pull_request_ends_after_140_reads() {
        let (code, printed, reads) = wait_through(&["unreadable"]);
        assert_eq!((code, reads), (Some(1), 140), "{printed}");
        assert!(printed.contains("did not merge"), "{printed}");
    }
}
