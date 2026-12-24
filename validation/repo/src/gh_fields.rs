//! The `--json` fields a workflow asks `gh pr view` for must be ones `gh`
//! has: an unknown one ("Unknown JSON field: isInMergeQueue") made the release's
//! homebrew job read UNKNOWN for 140 minutes (rc.51).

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
