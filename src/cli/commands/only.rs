//! `--only` on `forge calculate` and `forge scenarios`: the results a reader
//! asked for, and no others (F-CALCULATE-QUIET-SUMMARY). A name is a result
//! (`terms.payment`), a group of them (`terms`), a table (`schedule`) or a
//! table's column (`schedule.payment`); what is written to the file is the
//! same with or without it.

use crate::error::{ForgeError, ForgeResult};

/// The names given to `--only`; none means every result
pub struct Only<'a>(pub &'a [String]);

impl Only<'_> {
    /// Whether the result at `path` is printed: every one when no name was
    /// given, else one that is a name or lies under one (`terms` holds
    /// `terms.payment`, not `terms_2.payment`)
    #[must_use]
    pub fn shows(&self, path: &str) -> bool {
        self.0.is_empty() || self.0.iter().any(|name| under(path, name))
    }

    /// Each name matches at least one of the results `paths`, or the run is
    /// refused with the names there are: a name that matched nothing would
    /// print nothing, in silence
    ///
    /// # Errors
    ///
    /// A name that is empty, or that is no result, group or table of the
    /// model.
    pub fn check<'p>(&self, paths: impl IntoIterator<Item = &'p str>) -> ForgeResult<()> {
        let paths: Vec<&str> = paths.into_iter().collect();
        let missing: Vec<&str> = self
            .0
            .iter()
            .map(String::as_str)
            .filter(|name| !paths.iter().any(|path| under(path, name)))
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        let mut groups: Vec<&str> = paths.iter().map(|p| group_of(p)).collect();
        groups.dedup();
        Err(ForgeError::Validation(format!(
            "--only {}: no result, group or table of the model is named so. It has: {}",
            missing
                .iter()
                .map(|m| format!("'{m}'"))
                .collect::<Vec<_>>()
                .join(", "),
            groups.join(", ")
        )))
    }
}

/// Whether `path` is `name` or lies under it, a dot after it
fn under(path: &str, name: &str) -> bool {
    !name.is_empty()
        && path
            .strip_prefix(name)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// What a path's results are listed under in a refusal: its group or table,
/// or the path itself for a scalar of no group
fn group_of(path: &str) -> &str {
    path.rsplit_once('.').map_or(path, |(group, _)| group)
}

#[cfg(test)]
mod tests {
    use super::Only;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn no_name_shows_every_result() {
        assert!(Only(&[]).shows("terms.payment"));
        assert!(Only(&[]).check(["terms.payment"]).is_ok());
    }

    #[test]
    fn a_group_holds_its_results_and_not_a_group_that_starts_like_it() {
        let given = names(&["year"]);
        let only = Only(&given);
        assert!(only.shows("year.profit"));
        assert!(only.shows("year"));
        assert!(!only.shows("year_one.interest"));
        assert!(!only.shows("years.profit"));
    }

    #[test]
    fn a_name_that_is_empty_or_names_nothing_is_refused_with_the_groups_there_are() {
        for bad in ["", "terms.", "term", "nothing"] {
            let given = names(&["terms.payment", bad]);
            let err = Only(&given)
                .check(["terms.payment", "terms.months", "schedule.payment", "total"])
                .unwrap_err()
                .to_string();
            assert!(err.contains(&format!("--only '{bad}':")), "{bad}: {err}");
            assert!(
                err.ends_with("It has: terms, schedule, total"),
                "{bad}: {err}"
            );
        }
    }

    /// The blind cases of F-CALCULATE-QUIET-SUMMARY (ADR-090), as a fresh
    /// agent wrote them from the item and `--help` alone, each figure by hand
    /// in its comment; run in-process as `forge` on the command line
    mod blind {
        use crate::cli::{forge, Ran};
        use std::path::PathBuf;

        // year.interest = 10 * 0.5 = 5; year_one.interest = 14 * 0.5 = 7;
        // terms.rate = 0.05 * 2 = 0.1; terms.months = 6 * 2 = 12;
        // t.a = [1, 2], t.b = a * 2 = [2, 4]; u.c = [10, 20], u.d = c + 1 = [11, 21]
        const A: &str = "_forge_version: \"5.7.0\"\nyear:\n  interest:\n    value: 5\n    formula: \"=10 * 0.5\"\nyear_one:\n  interest:\n    value: 7\n    formula: \"=14 * 0.5\"\nterms:\n  rate:\n    value: 0.1\n    formula: \"=0.05 * 2\"\n  months:\n    value: 12\n    formula: \"=6 * 2\"\nt: {a: [1, 2], b: \"=a * 2\"}\nu: {c: [10, 20], d: \"=c + 1\"}\n";

        // low: year.interest = 10 * 0.2 = 2, year_one.interest = 14 * 0.2 = 2.8;
        // high: 10 * 0.4 = 4 and 14 * 0.4 = 5.6; weighted 0.25 * 2 + 0.75 * 4
        // = 3.5 and 0.25 * 2.8 + 0.75 * 5.6 = 4.9
        const S: &str = "_forge_version: \"5.7.0\"\nyear:\n  interest:\n    value: 5\n    formula: \"=10 * rate\"\n  rate:\n    value: 0.5\nyear_one:\n  interest:\n    value: 7\n    formula: \"=14 * rate\"\n  rate:\n    value: 0.5\nscenarios:\n  low:\n    probability: 0.25\n    description: low rate\n    scalars:\n      year.rate: 0.2\n      year_one.rate: 0.2\n  high:\n    probability: 0.75\n    description: high rate\n    scalars:\n      year.rate: 0.4\n      year_one.rate: 0.4\n";

        fn file(dir: &tempfile::TempDir, name: &str, text: &str) -> PathBuf {
            let path = dir.path().join(name);
            std::fs::write(&path, text).unwrap();
            path
        }

        fn run(command: &str, text: &str, only: &[&str]) -> Ran {
            let dir = tempfile::tempdir().unwrap();
            let path = file(&dir, "m.yaml", text);
            let mut args = vec![command, path.to_str().unwrap()];
            for name in only {
                args.extend(["--only", name]);
            }
            forge(&args)
        }

        fn shows(out: &str, must: &[&str], must_not: &[&str]) {
            for m in must {
                assert!(out.contains(m), "missing {m:?}:\n{out}");
            }
            for m in must_not {
                assert!(!out.contains(m), "shows {m:?}:\n{out}");
            }
        }

        #[test]
        fn case_1_a_group_shows_its_scalars_and_nothing_else() {
            let out = run("calculate", A, &["terms"]).printed();
            shows(
                &out,
                &[
                    "Calculation Results",
                    "📐 Scalars:",
                    "terms.rate = 0.1",
                    "terms.months = 12",
                ],
                &[
                    "year.interest",
                    "year_one.interest",
                    "📊 Table",
                    "a = ",
                    "b = ",
                    "c = ",
                    "d = ",
                ],
            );
        }

        #[test]
        fn case_2_a_group_is_not_a_prefix_of_another_groups_name() {
            let out = run("calculate", A, &["year"]).printed();
            shows(
                &out,
                &["year.interest = 5"],
                &["year_one.interest", "terms.", "📊 Table"],
            );
            let out = run("calculate", A, &["year_one"]).printed();
            shows(&out, &["year_one.interest = 7"], &["year.interest"]);
        }

        #[test]
        fn case_3_one_column_of_a_table() {
            let out = run("calculate", A, &["t.b"]).printed();
            shows(
                &out,
                &["📊 Table: t", "b = [2, 4]"],
                &["a = [1, 2]", "Table: u", "📐 Scalars:", "terms.", "year"],
            );
        }

        #[test]
        fn case_4_a_table() {
            let out = run("calculate", A, &["t"]).printed();
            shows(
                &out,
                &["📊 Table: t", "a = [1, 2]", "b = [2, 4]"],
                &["Table: u", "c = ", "d = ", "year", "terms."],
            );
        }

        #[test]
        fn case_5_two_names() {
            let out = run("calculate", A, &["terms.rate", "u.d"]).printed();
            shows(
                &out,
                &["terms.rate = 0.1", "📊 Table: u", "d = [11, 21]"],
                &["terms.months", "c = [10, 20]", "year.interest", "Table: t"],
            );
        }

        #[test]
        fn case_6_a_comma_list_is_the_flag_given_for_each() {
            let out = run("calculate", A, &["year,terms.months,t"]).printed();
            shows(
                &out,
                &[
                    "year.interest = 5",
                    "terms.months = 12",
                    "📊 Table: t",
                    "a = [1, 2]",
                    "b = [2, 4]",
                ],
                &["year_one.interest", "terms.rate", "Table: u"],
            );
            // The same lines, but for the temporary file's name
            let each = run("calculate", A, &["year", "terms.months", "t"]).printed();
            let results = |o: &str| {
                o.lines()
                    .filter(|l| !l.contains(".yaml"))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            assert_eq!(results(&out), results(&each));
        }

        #[test]
        fn case_7_a_name_that_matches_nothing_is_refused_and_nothing_is_printed() {
            for only in [&["nope"][..], &["terms,nope"]] {
                let ran = run("calculate", A, only);
                assert!(!ran.success(), "{only:?}: {}", ran.both());
                assert!(ran.err.contains("'nope'"), "{only:?}: {}", ran.err);
                shows(&ran.err, &["year", "year_one", "terms", "t", "u"], &[]);
                shows(
                    &ran.out,
                    &[],
                    &["Calculation Results", "year.interest = 5", "terms.rate"],
                );
            }
        }

        #[test]
        fn case_8_an_empty_name_or_a_trailing_dot_is_refused() {
            for only in ["", "terms.", "terms,"] {
                let ran = run("calculate", A, &[only]);
                assert!(!ran.success(), "{only:?}: {}", ran.both());
                assert!(ran.err.contains("It has: "), "{only:?}: {}", ran.err);
                shows(&ran.out, &[], &["Calculation Results", "terms.rate"]);
            }
        }

        #[test]
        fn case_9_scenarios_print_the_results_asked_for_and_their_expected_values() {
            let out = run("scenarios", S, &["year.interest"]).printed();
            shows(
                &out,
                &["year.interest: 2", "year.interest: 4", "year.interest: 3.5"],
                &["year_one", "year.rate"],
            );
            let out = run("scenarios", S, &["year"]).printed();
            shows(
                &out,
                &["year.interest: 2", "year.interest: 4", "year.interest: 3.5"],
                &["year_one"],
            );
            let out = run("scenarios", S, &["year_one.interest,year.interest"]).printed();
            shows(
                &out,
                &[
                    "year_one.interest: 2.8",
                    "year_one.interest: 5.6",
                    "year_one.interest: 4.9",
                    "year.interest: 3.5",
                ],
                &["rate:"],
            );
            let ran = run("scenarios", S, &["nope"]);
            assert!(!ran.success(), "{}", ran.both());
            assert!(ran.err.contains("'nope'"), "{}", ran.err);
        }

        /// -PMT((1 + 0.0479 / 2) ^ (1 / 6) - 1, 300, 450000) = 2563.6876295653155
        /// (Python), the item's 2,563.69
        #[test]
        fn case_10_the_mortgage_prints_its_payment_and_none_of_the_schedule() {
            let mortgage = std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("examples/mortgage/mortgage.yaml"),
            )
            .unwrap();
            let out = run("calculate", &mortgage, &["terms.payment"]).printed();
            shows(
                &out,
                &["terms.payment = 2563.68762956"],
                &[
                    "Table: schedule",
                    "loan.principal",
                    "terms.months",
                    "terms.monthly_rate",
                    "as_agreed.",
                    "with_extra.",
                    "saved.",
                ],
            );
            assert_eq!(
                out.lines().filter(|l| l.contains(" = ")).count(),
                1,
                "{out}"
            );
            let out = run("calculate", &mortgage, &["terms"]).printed();
            shows(
                &out,
                &["terms.monthly_rate", "terms.months = 300", "terms.payment"],
                &["loan.", "as_agreed.", "Table: schedule"],
            );
            let out = run("calculate", &mortgage, &["schedule.payment"]).printed();
            let column = out
                .lines()
                .find(|l| l.trim_start().starts_with("payment = ["))
                .unwrap();
            assert_eq!(column.matches(", ").count() + 1, 300, "{column}");
            shows(
                &out,
                &["📊 Table: schedule"],
                &["opening = ", "interest = ", "closing = "],
            );
        }

        #[test]
        fn case_11_the_file_is_written_as_without_it() {
            let stale = A.replace("value: 12", "value: 99");
            let dir = tempfile::tempdir().unwrap();
            let with = file(&dir, "with.yaml", &stale);
            let without = file(&dir, "without.yaml", &stale);
            assert!(
                forge(&["calculate", with.to_str().unwrap(), "--only", "terms.rate"]).success()
            );
            assert!(forge(&["calculate", without.to_str().unwrap()]).success());
            let written = std::fs::read_to_string(&with).unwrap();
            assert_eq!(written, std::fs::read_to_string(&without).unwrap());
            assert!(written.contains("value: 12"), "{written}");
            assert!(!written.contains("value: 99"), "{written}");
        }

        /// Found by the code review: the file was written before the name
        /// was refused, so a mistyped --only rewrote a stale file
        #[test]
        fn a_refused_name_leaves_the_file_as_it_was() {
            let stale = A.replace("value: 12", "value: 99");
            let dir = tempfile::tempdir().unwrap();
            let path = file(&dir, "m.yaml", &stale);
            let ran = forge(&["calculate", path.to_str().unwrap(), "--only", "nope"]);
            assert!(!ran.success(), "{}", ran.both());
            assert_eq!(std::fs::read_to_string(&path).unwrap(), stale);
            // A run that writes nothing refuses it too: a dry run, and at plan
            for extra in [&["--dry-run"][..], &["--plan"]] {
                let mut args = vec!["calculate", path.to_str().unwrap(), "--only", "nope"];
                args.extend(extra);
                let ran = forge(&args);
                assert!(!ran.success(), "{extra:?}: {}", ran.both());
                assert!(ran.err.contains("'nope'"), "{extra:?}: {}", ran.err);
            }
            // A model that cannot be read is named as it is without --only
            let missing = dir.path().join("absent.yaml");
            let ran = forge(&["calculate", missing.to_str().unwrap(), "--only", "terms"]);
            assert!(!ran.success());
            assert!(ran.err.contains("absent.yaml"), "{}", ran.err);
        }

        // hypothèses.coût_unitaire = 4 * 2 = 8; hypotheses.other = 1 + 2 = 3
        #[test]
        fn case_12_a_unicode_group_is_matched_whole() {
            let f = "_forge_version: \"5.7.0\"\nhypothèses:\n  coût_unitaire:\n    value: 8\n    formula: \"=4 * 2\"\nhypotheses:\n  other:\n    value: 3\n    formula: \"=1 + 2\"\n";
            let out = run("calculate", f, &["hypothèses"]).printed();
            shows(
                &out,
                &["hypothèses.coût_unitaire = 8"],
                &["hypotheses.other"],
            );
            let out = run("calculate", f, &["hypothèses.coût_unitaire"]).printed();
            shows(
                &out,
                &["hypothèses.coût_unitaire = 8"],
                &["hypotheses.other"],
            );
            assert!(!run("calculate", f, &["Hypothèses"]).success());
        }

        #[test]
        fn a_write_up_refuses_it() {
            let dir = tempfile::tempdir().unwrap();
            let memo = file(&dir, "memo.md", "# Memo\n");
            for extra in [&[][..], &["--studio-link"]] {
                let mut args = vec!["calculate", memo.to_str().unwrap(), "--only", "terms"];
                args.extend(extra);
                let ran = forge(&args);
                assert!(!ran.success());
                assert!(
                    ran.err.contains("--only names a model's results"),
                    "{}",
                    ran.err
                );
            }
        }
    }
}
