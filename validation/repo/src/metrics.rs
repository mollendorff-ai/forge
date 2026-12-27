//! The numbers about how Forge is built (`scripts/metrics.py`, printed on
//! `docs/METRICS.md`): the script is run on a made-up repository whose
//! figures are counted by hand here, and on this one.

#[cfg(test)]
mod tests {
    use crate::{read, root};
    use std::path::Path;
    use std::process::Command;

    /// Run `git` in `dir` at a given date, giving what it prints.
    fn git(dir: &Path, date: &str, args: &[&str]) -> String {
        // A commit hook hands its own index to what it runs (`git commit -a`):
        // the made-up repository must use its own
        let out = Command::new("git")
            .current_dir(dir)
            .env_remove("GIT_INDEX_FILE")
            .env("GIT_COMMITTER_DATE", date)
            .env("GIT_AUTHOR_DATE", date)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .output();
        out.map(|o| {
            assert!(o.status.success(), "git {args:?} failed");
            String::from_utf8_lossy(&o.stdout).into_owned()
        })
        .unwrap_or_default()
    }

    fn write(dir: &Path, path: &str, text: &str) {
        let file = dir.join(path);
        let made = file.parent().map(std::fs::create_dir_all);
        assert!(made.is_some_and(|r| r.is_ok()));
        assert!(std::fs::write(file, text).is_ok());
    }

    /// The script's report on a repository of five commits, three of them
    /// pull requests: #1 of the engine lane on Monday 2026-12-07 (ISO week
    /// 50), #2 of the manual lane on 2026-12-08 (week 50) and #3 of a branch
    /// that names no lane on 2026-11-30 (week 49, the Monday before).
    fn populate(dir: &Path) {
        let dir = dir.to_path_buf();
        git(&dir, "2026-11-30T10:00:00Z", &["init", "-q", "-b", "main"]);
        write(
            &dir,
            ".asimov/roadmap/audit.yaml",
            "current: {}\nbacklog:\n  - id: A\n    kind: \"A wrong answer given in silence\"\n    why: \"Found by the audit lane\"\ndone:\n  - id: B\n    kind: \"A wrong answer given in silence\"\n    why: \"Found 2026-12-01 by the audit lane\"\n  - id: C\n    kind: \"A message\"\n    why: \"Found by the audit lane\"\n",
        );
        write(
            &dir,
            ".asimov/roadmap/engine.yaml",
            "backlog: []\ndone:\n  - id: D\n    kind: \"A wrong answer given in silence\"\n    why: \"Found by an investigator\"\n",
        );
        for file in [
            "validation/gnumeric/tests/a/one.yaml",
            "validation/gnumeric/tests/b/two.yaml",
            "validation/r/validators/r/one.R",
            "validation/sweep/one.py",
        ] {
            write(&dir, file, "x\n");
        }
        git(&dir, "2026-11-30T10:00:00Z", &["add", "-A"]);
        let commits = [
            (
                "2026-11-30T10:00:00Z",
                "Merge pull request #3 from o/claude/posts-3",
            ),
            (
                "2026-12-07T09:00:00Z",
                "Merge pull request #1 from o/claude/engine-x-1",
            ),
            (
                "2026-12-08T09:00:00Z",
                "Merge pull request #2 from o/claude/manual-y-2",
            ),
            (
                "2026-12-09T09:00:00Z",
                "Merge remote-tracking branch 'origin/main' into z",
            ),
            ("2026-12-10T09:00:00Z", "engine: a squashed change (#4)"),
        ];
        for (date, subject) in commits {
            git(
                &dir,
                date,
                &["commit", "-q", "--allow-empty", "-m", subject],
            );
            if subject.starts_with("Merge pull request #3") {
                git(&dir, date, &["tag", "v1"]);
            }
        }
        git(&dir, "2026-12-10T09:00:00Z", &["tag", "v2"]);
    }

    /// Run `check` on the small repository, in a folder that is then removed.
    fn with_small_repository(check: impl Fn(&Path)) {
        let ran = tempfile::tempdir().ok().map(|dir| {
            populate(dir.path());
            check(dir.path());
        });
        assert!(ran.is_some());
    }

    /// What `scripts/metrics.py` prints for a repository.
    fn report_of(dir: &Path) -> String {
        let out = Command::new("python3")
            .arg("-I")
            .arg(root().join("scripts/metrics.py"))
            .arg(dir)
            .output();
        out.map(|o| {
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
            String::from_utf8_lossy(&o.stdout).into_owned()
        })
        .unwrap_or_default()
    }

    #[test]
    fn merged_pull_requests_are_counted_per_week_and_lane() {
        with_small_repository(|dir| {
            let report = report_of(dir);
            // #3 has no lane (week 49); #1 and the squash commit #4 are the
            // engine's and #2 the manual lane's (week 50); the merge of main
            // into a branch is no pull request
            assert!(report.contains("| 2026-W49 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 1 |"));
            assert!(report.contains("| 2026-W50 | 2 | 0 | 1 | 0 | 0 | 0 | 0 | 3 |"));
            assert!(report.contains("4 merged pull requests in all."));
        });
    }

    #[test]
    fn roadmap_items_and_wrong_answers_are_counted_by_hand() {
        with_small_repository(|dir| {
            let report = report_of(dir);
            assert!(report.contains("| audit | 2 | 1 |"));
            assert!(report.contains("| engine | 1 | 0 |"));
            // A and B are the audit lane's wrong answers and B is done; D is the engine's
            assert!(report.contains("| found by the audit lane | 2 | 1 |"));
            assert!(report.contains("| all, whoever found them | 3 | 2 |"));
        });
    }

    #[test]
    fn oracle_files_and_releases_are_counted() {
        with_small_repository(|dir| {
            let report = report_of(dir);
            assert!(report.contains("(validation/gnumeric/tests) | 2 |"));
            assert!(report.contains("| R scripts (validation/r) | 1 |"));
            assert!(report.contains("| Sweep scripts (validation/sweep) | 1 |"));
            assert!(report.contains("2 tagged releases, from v1 (2026-11-30) to v2 (2026-12-10)."));
            assert!(report.contains("| v2 | 2026-12-10 |"));
            assert!(report.contains("Weekly cost and token use"));
        });
    }

    #[test]
    fn the_same_commit_gives_the_same_text() {
        with_small_repository(|dir| {
            let first = report_of(dir);
            assert!(first.starts_with("Measured at commit `"));
            assert_eq!(first, report_of(dir));
        });
        // and this repository's own commit gives a report with every part
        assert!(report_of(root()).contains("### Releases"));
    }

    #[test]
    fn the_page_says_how_each_figure_is_counted_and_what_is_not_measured() {
        let page = read("docs/METRICS.md");
        for heading in [
            "Merged pull requests per week and lane",
            "Roadmap items per lane",
            "Wrong answers",
            "Checks against outside oracles",
            "Releases",
            "Not measured yet",
            "Limits",
        ] {
            assert!(page.contains(heading), "docs/METRICS.md lacks {heading}");
        }
        assert!(page.contains("Measured at commit `"));
        assert!(page.contains("scripts/metrics.py"));
    }
}
