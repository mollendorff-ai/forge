//! Test runner - executes E2E validation tests against Gnumeric.
//!
//! Pipeline:
//! 1. Load test specs from YAML files
//! 2. For each test, generate a minimal YAML with the formula
//! 3. Run forge export to create XLSX
//! 4. Use Gnumeric (ssconvert) to recalculate and export to CSV; `LibreOffice`
//!    for a case whose `libreoffice` key says why Gnumeric cannot
//! 5. Compare results against expected values

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::csv::{batch_results, cell_number, single_result};
use crate::engine::{GnumericEngine, LibreOfficeEngine, LIBREOFFICE_MINIMUM};
use crate::staging::{scalar, stage};
use crate::types::{
    extract_skip_cases, extract_test_cases, SkipCase, TestCase, TestResult, TestSpec,
};
use crate::verdict::{fail, judge, not_calculated, WrittenAsValue};

/// The cases of a folder of specs, those skipped, and a warning for each file
/// that could not be parsed.
pub type Loaded = (Vec<TestCase>, Vec<SkipCase>, Vec<String>);

/// Test runner for E2E validation.
pub struct TestRunner {
    /// Path to the forge binary.
    forge_binary: PathBuf,
    /// Gnumeric engine for validation.
    engine: GnumericEngine,
    /// `LibreOffice`, for the cases Gnumeric cannot read, or why it cannot be used.
    libreoffice: Result<LibreOfficeEngine, String>,
    /// All loaded test cases.
    test_cases: Vec<TestCase>,
    /// All loaded skip cases.
    skip_cases: Vec<SkipCase>,
}

impl TestRunner {
    /// Creates a runner of the cases `test_cases` and `skip_cases`.
    #[must_use]
    pub const fn new(
        forge_binary: PathBuf,
        engine: GnumericEngine,
        libreoffice: Result<LibreOfficeEngine, String>,
        test_cases: Vec<TestCase>,
        skip_cases: Vec<SkipCase>,
    ) -> Self {
        Self {
            forge_binary,
            engine,
            libreoffice,
            test_cases,
            skip_cases,
        }
    }

    /// Loads every case of the `.yaml` files in `tests_dir` and its folders.
    ///
    /// # Errors
    ///
    /// Returns an error if the directory does not exist or a file cannot be read.
    pub fn load_test_cases(tests_dir: &Path) -> anyhow::Result<Loaded> {
        if !tests_dir.exists() {
            anyhow::bail!("Tests directory does not exist: {}", tests_dir.display());
        }
        let mut loaded = (Vec::new(), Vec::new(), Vec::new());
        Self::load_test_cases_recursive(tests_dir, &mut loaded)?;
        Ok(loaded)
    }

    fn load_test_cases_recursive(dir: &Path, loaded: &mut Loaded) -> anyhow::Result<()> {
        for path in fs::read_dir(dir)?.flatten().map(|entry| entry.path()) {
            if path.is_dir() {
                Self::load_test_cases_recursive(&path, loaded)?;
            } else if path.extension().is_some_and(|e| e == "yaml") {
                match yaml_serde::from_str::<TestSpec>(&fs::read_to_string(&path)?) {
                    Ok(spec) => {
                        loaded.0.extend(extract_test_cases(&spec, &path));
                        loaded.1.extend(extract_skip_cases(&spec));
                    },
                    Err(e) => loaded
                        .2
                        .push(format!("Warning: Failed to parse {}: {e}", path.display())),
                }
            }
        }
        Ok(())
    }

    /// Returns the total number of test cases.
    #[must_use]
    pub const fn total_tests(&self) -> usize {
        self.test_cases.len() + self.skip_cases.len()
    }

    /// Returns all test cases.
    #[must_use]
    pub fn test_cases(&self) -> &[TestCase] {
        &self.test_cases
    }

    /// The skipped cases, as results.
    fn skipped(&self) -> impl Iterator<Item = TestResult> + '_ {
        self.skip_cases.iter().map(|sc| TestResult::Skip {
            name: sc.name.clone(),
            reason: sc.reason.clone(),
        })
    }

    /// Runs all tests one at a time, giving each result to `on_result` as it
    /// comes.
    pub fn run_all_streaming<F>(&self, on_result: F) -> Vec<TestResult>
    where
        F: FnMut(&TestResult),
    {
        self.skipped()
            .chain(self.test_cases.iter().map(|tc| self.run_test(tc)))
            .inspect(on_result)
            .collect()
    }

    /// Runs all tests in batch mode (one workbook per source file, faster).
    ///
    /// Cases are grouped by the file they came from so that each batch
    /// carries that file's table data. Every case is checked twice: Forge's
    /// own `calculate` result and Gnumeric's recalculation of Forge's export.
    #[must_use]
    pub fn run_batch(&self) -> Vec<TestResult> {
        // One workbook per source file and engine
        let mut groups: Vec<Vec<&TestCase>> = Vec::new();
        for tc in &self.test_cases {
            let same = |cases: &&mut Vec<&TestCase>| {
                cases[0].source_file == tc.source_file
                    && cases[0].libreoffice.is_some() == tc.libreoffice.is_some()
            };
            match groups.iter_mut().find(same) {
                Some(cases) => cases.push(tc),
                None => groups.push(vec![tc]),
            }
        }
        self.skipped()
            .chain(groups.iter().flat_map(|cases| self.run_group(cases)))
            .collect()
    }

    /// Runs one group of cases that share a source file in a single workbook.
    fn run_group(&self, cases: &[&TestCase]) -> Vec<TestResult> {
        let first = cases[0];
        let scalars: String = cases
            .iter()
            .enumerate()
            .map(|(i, tc)| scalar(&format!("test_{i}"), &tc.formula))
            .collect();
        let (temp_dir, yaml_path) = match stage(
            &first.source_file,
            &first.forge_version,
            &scalars,
            "batch.yaml",
        ) {
            Ok(staged) => staged,
            Err(e) => return cases.iter().map(|tc| fail(tc, None, e.clone())).collect(),
        };
        let xlsx_path = temp_dir.path().join("batch.xlsx");
        let each = |values: Result<Vec<Result<f64, String>>, String>| {
            values.unwrap_or_else(|e| vec![Err(e); cases.len()])
        };

        let forge_values = each(self.forge_calculate(&yaml_path, "test_", cases.len()));
        let gnumeric_values = each(
            self.forge_export_and_recalc(
                &yaml_path,
                &xlsx_path,
                temp_dir.path(),
                first.libreoffice.is_some(),
            )
            .map(|(csv_files, as_values)| {
                batch_results(&csv_files, cases.len())
                    .into_iter()
                    .enumerate()
                    .map(|(i, v)| not_calculated(&as_values, &format!("assumptions.test_{i}"), v))
                    .collect()
            }),
        );
        let roundtrip_values = each(
            self.forge_import(&xlsx_path, temp_dir.path())
                .and_then(|back| self.forge_calculate(&back, "test_", cases.len())),
        );

        cases
            .iter()
            .enumerate()
            .map(|(i, tc)| {
                judge(
                    tc,
                    &forge_values[i],
                    &gnumeric_values[i],
                    &roundtrip_values[i],
                )
            })
            .collect()
    }

    /// Runs `forge calculate` on a copy of the spec and reads back the values
    /// of `{prefix}{i}` (or `test_result` when `count` is 0) from the
    /// `assumptions` group. This is Forge's own answer, with no Excel involved.
    fn forge_calculate(
        &self,
        yaml_path: &Path,
        prefix: &str,
        count: usize,
    ) -> Result<Vec<Result<f64, String>>, String> {
        let output = Command::new(&self.forge_binary)
            .arg("calculate")
            .arg(yaml_path)
            .output()
            .map_err(|e| format!("Failed to run forge calculate: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "forge calculate failed: {}{}",
                String::from_utf8_lossy(&output.stderr).trim(),
                String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .filter(|l| l.contains("Error"))
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
        }

        let content = fs::read_to_string(yaml_path)
            .map_err(|e| format!("Failed to read calculated YAML: {e}"))?;
        let doc: yaml_serde::Value = yaml_serde::from_str(&content)
            .map_err(|e| format!("Failed to parse calculated YAML: {e}"))?;
        let group = doc
            .get("assumptions")
            .ok_or("forge calculate output has no assumptions group")?;

        // A scalar is `{value: ...}` (model format 5.0.0), or a plain number
        // in the 5.1.0 short form that `forge import` writes (Forge ADR-051).
        let read = |key: &str| -> Result<f64, String> {
            group
                .get(key)
                .and_then(|entry| {
                    let value = entry.get("value").unwrap_or(entry);
                    // A date (Forge ADR-060) is its day number
                    value
                        .as_f64()
                        .or_else(|| value.as_str().and_then(cell_number))
                })
                .ok_or_else(|| format!("forge calculate gave no numeric value for {key}"))
        };

        if count == 0 {
            Ok(vec![read("test_result")])
        } else {
            Ok((0..count).map(|i| read(&format!("{prefix}{i}"))).collect())
        }
    }

    /// Runs `forge export`, then has Gnumeric (or `LibreOffice`) recalculate
    /// the workbook.
    fn forge_export_and_recalc(
        &self,
        yaml_path: &Path,
        xlsx_path: &Path,
        out_dir: &Path,
        in_libreoffice: bool,
    ) -> Result<(Vec<PathBuf>, Vec<WrittenAsValue>), String> {
        let output = Command::new(&self.forge_binary)
            .arg("export")
            .arg(yaml_path)
            .arg(xlsx_path)
            .output()
            .map_err(|e| format!("Failed to run forge: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "forge export failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        // A formula Excel cannot express is written as its value, which
        // Gnumeric would only read back: list them (`- name: written as ...`).
        let written_as_values = String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|l| l.trim().strip_prefix("- ")?.split_once(": written as "))
            .map(|(name, rest)| (name.to_string(), rest.to_string()))
            .collect();
        let csv_files = if in_libreoffice {
            let engine = self.libreoffice.as_ref().map_err(|why| {
                format!(
                    "this case is recalculated by LibreOffice {}.{} or later, which cannot be used: {why}",
                    LIBREOFFICE_MINIMUM.0, LIBREOFFICE_MINIMUM.1
                )
            })?;
            engine.xlsx_to_csv_all_sheets(xlsx_path, out_dir)
        } else {
            self.engine.xlsx_to_csv_all_sheets(xlsx_path, out_dir)
        }
        .map_err(|e| format!("CSV conversion failed: {e}"))?;
        Ok((csv_files, written_as_values))
    }

    /// Runs `forge import` on Forge's own exported workbook, so the result can be
    /// calculated again: a formula that does not survive export and import shows up here.
    fn forge_import(&self, xlsx_path: &Path, out_dir: &Path) -> Result<PathBuf, String> {
        let back = out_dir.join("roundtrip.yaml");
        let output = Command::new(&self.forge_binary)
            .arg("import")
            .arg(xlsx_path)
            .arg(&back)
            .output()
            .map_err(|e| format!("Failed to run forge import: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "forge import failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        Ok(back)
    }

    /// Runs a single test case.
    ///
    /// The case passes only when Forge's own `calculate` result, the engine's
    /// recalculation of Forge's exported workbook, and Forge's result after
    /// export and import all equal the expected value.
    #[must_use]
    pub fn run_test(&self, test_case: &TestCase) -> TestResult {
        let (temp_dir, yaml_path) = match stage(
            &test_case.source_file,
            &test_case.forge_version,
            &scalar("test_result", &test_case.formula),
            "test.yaml",
        ) {
            Ok(staged) => staged,
            Err(e) => return fail(test_case, None, e),
        };
        let xlsx_path = temp_dir.path().join("test.xlsx");
        let first =
            |values: Result<Vec<Result<f64, String>>, String>| values.and_then(|mut v| v.remove(0));

        // Forge's own answer first: `export` does not run Forge's evaluator
        // on the formula, `calculate` does.
        let forge_value = first(self.forge_calculate(&yaml_path, "", 0));

        let gnumeric_value = self
            .forge_export_and_recalc(
                &yaml_path,
                &xlsx_path,
                temp_dir.path(),
                test_case.libreoffice.is_some(),
            )
            .and_then(|(files, as_values)| {
                not_calculated(&as_values, "assumptions.test_result", single_result(&files))
            });

        let roundtrip_value = first(
            self.forge_import(&xlsx_path, temp_dir.path())
                .and_then(|back| self.forge_calculate(&back, "", 0)),
        );

        judge(test_case, &forge_value, &gnumeric_value, &roundtrip_value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{script, serial, FORGE, SOFFICE, SSCONVERT};

    /// A folder with a spec, and runners whose Forge and ssconvert are
    /// scripts. It holds the lock of [`serial`] while it lives.
    struct Rig {
        dir: tempfile::TempDir,
        spec: PathBuf,
        _serial: Box<dyn std::any::Any>,
    }

    impl Rig {
        fn new() -> Self {
            let serial: Box<dyn std::any::Any> = Box::new(serial());
            let dir = tempfile::tempdir().unwrap();
            let spec = dir.path().join("spec.yaml");
            fs::write(&spec, "_forge_version: \"1.0.0\"\nt:\n  v: [1]\n").unwrap();
            Self {
                dir,
                spec,
                _serial: serial,
            }
        }

        /// A runner whose Forge runs `forge` and ssconvert `ssconvert`, with
        /// `LibreOffice` when `libreoffice` is set.
        fn runner(&self, forge: &str, ssconvert: &str, libreoffice: bool) -> TestRunner {
            let soffice = script(self.dir.path(), "soffice", SOFFICE);
            let libreoffice = if libreoffice {
                LibreOfficeEngine::detect(&soffice)
            } else {
                Err("not installed".to_string())
            };
            TestRunner::new(
                script(self.dir.path(), "forge", forge),
                GnumericEngine::detect(&script(self.dir.path(), "ssconvert", ssconvert)).unwrap(),
                libreoffice,
                Vec::new(),
                vec![SkipCase {
                    name: "a.skipped".to_string(),
                    reason: "why".to_string(),
                }],
            )
        }

        /// The case `name` of the spec: `formula`, expected to give `expected`.
        fn case(&self, name: &str, formula: &str, expected: f64) -> TestCase {
            TestCase {
                name: name.to_string(),
                formula: formula.to_string(),
                expected,
                source_file: self.spec.clone(),
                forge_version: "1.0.0".to_string(),
                gnumeric_skip: None,
                libreoffice: None,
            }
        }
    }

    fn in_libreoffice(mut tc: TestCase) -> TestCase {
        tc.libreoffice = Some("LET".to_string());
        tc
    }

    /// Each result's name, and its error if it failed.
    fn verdicts(results: &[TestResult]) -> Vec<(String, Option<String>)> {
        results
            .iter()
            .map(|r| match r {
                TestResult::Pass { name, .. } | TestResult::Skip { name, .. } => {
                    (name.clone(), None)
                },
                TestResult::Fail { name, error, .. } => (name.clone(), Some(error.clone())),
            })
            .collect()
    }

    fn named(name: &str, error: Option<&str>) -> (String, Option<String>) {
        (name.to_string(), error.map(str::to_string))
    }

    #[test]
    fn cases_run_one_at_a_time_in_order_and_each_is_judged_three_ways() {
        let rig = Rig::new();
        let mut runner = rig.runner(FORGE, SSCONVERT, true);
        runner.test_cases = vec![
            rig.case("a.right", "=2", 2.0),
            rig.case("a.wrong", "=3", 2.0),
            in_libreoffice(rig.case("a.in_libreoffice", "=4", 4.0)),
        ];
        assert_eq!(runner.total_tests(), 4);
        assert_eq!(runner.test_cases().len(), 3);
        let mut seen = Vec::new();
        let results = runner.run_all_streaming(|r| seen.push(r.name().to_string()));
        assert_eq!(
            seen,
            ["a.skipped", "a.right", "a.wrong", "a.in_libreoffice"]
        );
        assert_eq!(
            verdicts(&results),
            vec![
                named("a.skipped", None),
                named("a.right", None),
                named("a.wrong", Some("forge calculate gave 3, expected 2; Gnumeric recalculation of the export gave 3, expected 2; after forge export and forge import, forge calculate gave 3, expected 2")),
                named("a.in_libreoffice", None),
            ]
        );
    }

    #[test]
    fn a_batch_is_one_workbook_for_each_spec_and_engine() {
        let rig = Rig::new();
        let mut runner = rig.runner(FORGE, SSCONVERT, true);
        let mut elsewhere = rig.case("b.elsewhere", "=5", 5.0);
        elsewhere.source_file = rig.dir.path().join("elsewhere.yaml");
        runner.test_cases = vec![
            rig.case("a.as_value", "=asvalue", 1.0),
            in_libreoffice(rig.case("a.in_libreoffice", "=4", 4.0)),
            elsewhere,
            rig.case("a.right", "=2", 2.0),
        ];
        assert_eq!(
            verdicts(&runner.run_batch()),
            vec![
                named("a.skipped", None),
                named("a.as_value", Some("forge calculate gave no numeric value for test_0; forge export wrote this formula as a value, so the spreadsheet engine did not calculate it: written as a value (no Excel function); export and import: forge calculate gave no numeric value for test_0")),
                named("a.right", None),
                named("a.in_libreoffice", None),
                named("b.elsewhere", None),
            ]
        );
    }

    #[test]
    fn a_case_for_libreoffice_fails_where_it_cannot_be_used() {
        let rig = Rig::new();
        let runner = rig.runner(FORGE, SSCONVERT, false);
        let result = runner.run_test(&in_libreoffice(rig.case("a.let", "=4", 4.0)));
        assert_eq!(
            verdicts(&[result]),
            vec![named("a.let", Some("this case is recalculated by LibreOffice 24.8 or later, which cannot be used: not installed"))]
        );
    }

    #[test]
    fn a_forge_that_cannot_run_or_fails_fails_every_case() {
        let rig = Rig::new();
        let mut runner = rig.runner(FORGE, SSCONVERT, false);
        runner.forge_binary = rig.dir.path().join("missing");
        runner.test_cases = vec![rig.case("a.one", "=1", 1.0), rig.case("a.two", "=2", 2.0)];
        let missing = "No such file or directory (os error 2)";
        let not_run = format!("Failed to run forge calculate: {missing}; Failed to run forge: {missing}; export and import: Failed to run forge import: {missing}");
        assert_eq!(
            verdicts(&runner.run_batch()),
            vec![
                named("a.skipped", None),
                named("a.one", Some(&not_run)),
                named("a.two", Some(&not_run))
            ]
        );
        let failing = rig.runner(
            "echo broken >&2; echo 'Error: no'; echo fine; exit 1",
            SSCONVERT,
            false,
        );
        assert_eq!(
            verdicts(&[failing.run_test(&rig.case("a.one", "=1", 1.0))]),
            vec![named("a.one", Some("forge calculate failed: brokenError: no; forge export failed: broken\n; export and import: forge import failed: broken"))]
        );
    }

    #[test]
    fn what_forge_calculate_wrote_is_read_or_said_to_be_unreadable() {
        let rig = Rig::new();
        let model = rig.dir.path().join("model.yaml");
        let calculate = |body: &str, count: usize| {
            fs::write(&model, "").unwrap();
            rig.runner(body, SSCONVERT, false)
                .forge_calculate(&model, "test_", count)
        };
        assert_eq!(
            calculate(
                r#"printf 'assumptions:\n  test_0: {value: "2026-10-31"}\n  test_1: 5\n  test_2: {value: text}\n' > "$2""#,
                4
            ),
            Ok(vec![
                Ok(46326.0),
                Ok(5.0),
                Err("forge calculate gave no numeric value for test_2".to_string()),
                Err("forge calculate gave no numeric value for test_3".to_string()),
            ])
        );
        assert_eq!(
            calculate(r#"printf 'assumptions:\n  test_result: 7\n' > "$2""#, 0),
            Ok(vec![Ok(7.0)])
        );
        assert_eq!(
            calculate(r#"echo 'x: 1' > "$2""#, 1),
            Err("forge calculate output has no assumptions group".to_string())
        );
        assert!(calculate(r#"echo '{' > "$2""#, 1)
            .is_err_and(|e| e.starts_with("Failed to parse calculated YAML: ")));
        assert!(calculate(r#"rm "$2""#, 1)
            .is_err_and(|e| e.starts_with("Failed to read calculated YAML: ")));
    }

    #[test]
    fn a_workbook_the_engine_cannot_convert_fails_its_case() {
        let rig = Rig::new();
        let ssconvert = r#"[ "$1" = --version ] && exit 0; echo unreadable >&2; exit 1"#;
        let runner = rig.runner(FORGE, ssconvert, false);
        assert_eq!(
            verdicts(&[runner.run_test(&rig.case("a.one", "=1", 1.0))]),
            vec![named(
                "a.one",
                Some("CSV conversion failed: ssconvert failed: unreadable\n")
            )]
        );
    }

    #[test]
    fn a_case_whose_model_cannot_be_staged_fails() {
        let rig = Rig::new();
        fs::write(
            &rig.spec,
            "_forge_version: \"1.0.0\"\n_includes:\n  - file: absent.yaml\n    as: r\n",
        )
        .unwrap();
        let mut runner = rig.runner(FORGE, SSCONVERT, false);
        let error = format!(
            "Failed to stage the model: Failed to copy include {}: No such file or directory (os error 2)",
            rig.dir.path().join("absent.yaml").display()
        );
        assert_eq!(
            verdicts(&[runner.run_test(&rig.case("a.one", "=1", 1.0))]),
            vec![named("a.one", Some(&error))]
        );
        runner.test_cases = vec![rig.case("a.one", "=1", 1.0)];
        assert_eq!(
            verdicts(&runner.run_batch()),
            vec![named("a.skipped", None), named("a.one", Some(&error))]
        );
    }

    #[test]
    fn the_cases_of_a_folder_and_its_folders_are_loaded() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("inner")).unwrap();
        fs::write(
            dir.path().join("inner/one.yaml"),
            "_forge_version: \"1.0.0\"\nassumptions:\n  a:\n    formula: \"=1\"\n    expected: 1\n  b:\n    formula: \"=2\"\n    skip: why\n",
        )
        .unwrap();
        fs::write(dir.path().join("notes.txt"), "not a spec").unwrap();
        fs::write(dir.path().join("broken.yaml"), "[").unwrap();
        let (cases, skips, warnings) = TestRunner::load_test_cases(dir.path()).unwrap();
        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].source_file, dir.path().join("inner/one.yaml"));
        assert_eq!(skips.len(), 1);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].starts_with(&format!(
            "Warning: Failed to parse {}: ",
            dir.path().join("broken.yaml").display()
        )));
    }

    #[test]
    fn a_folder_that_is_not_there_or_cannot_be_read_is_an_error() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing");
        assert_eq!(
            TestRunner::load_test_cases(&missing)
                .unwrap_err()
                .to_string(),
            format!("Tests directory does not exist: {}", missing.display())
        );
        let file = dir.path().join("file");
        fs::write(&file, "").unwrap();
        assert!(TestRunner::load_test_cases(&file).is_err());
        fs::create_dir_all(dir.path().join("specs/inner")).unwrap();
        fs::write(dir.path().join("specs/inner/bytes.yaml"), [0xff, 0xfe]).unwrap();
        assert!(TestRunner::load_test_cases(&dir.path().join("specs")).is_err());
    }

    mod doc_counts {
        //! The counts of cases, `LibreOffice` cases and files written in the
        //! docs are what the suite loads (roadmap T1-CLAIMS). A count that differs
        //! fails here, with the text to write.

        use crate::runner::TestRunner;
        use std::path::Path;

        fn group(n: usize) -> String {
            if n >= 1000 {
                format!("{},{:03}", n / 1000, n % 1000)
            } else {
                n.to_string()
            }
        }

        fn files(dir: &Path) -> usize {
            std::fs::read_dir(dir).map_or(0, |entries| {
                entries
                    .flatten()
                    .map(|e| {
                        let path = e.path();
                        if path.is_dir() {
                            files(&path)
                        } else {
                            usize::from(path.extension().is_some_and(|x| x == "yaml"))
                        }
                    })
                    .sum()
            })
        }

        #[test]
        fn a_count_is_written_with_a_comma_between_thousands() {
            assert_eq!([group(7), group(2182)], ["7", "2,182"]);
        }

        #[test]
        fn the_docs_count_the_cases_the_suite_loads() {
            let here = Path::new(env!("CARGO_MANIFEST_DIR"));
            let (cases, skips, warnings) =
                TestRunner::load_test_cases(&here.join("tests")).unwrap();
            assert_eq!(warnings, Vec::<String>::new());
            let total = cases.len() + skips.len();
            let libreoffice = cases.iter().filter(|c| c.libreoffice.is_some()).count();
            let forge_only = cases.iter().filter(|c| c.gnumeric_skip.is_some()).count();
            let spec_files = files(&here.join("tests"));
            assert!(
                total > 1900 && libreoffice > 100,
                "{total} cases, {libreoffice} for LibreOffice"
            );

            let root = here.join("../..");
            let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap_or_default();
            let wanted = [
                (
                    "README.md",
                    format!("{} formula tests compare Forge with Gnumeric", group(total)),
                ),
                ("VALIDATION.md", format!("{} formula cases", group(total))),
                (
                    "VALIDATION.md",
                    format!("LibreOffice for {libreoffice} cases"),
                ),
                (
                    "VALIDATION.md",
                    format!("of which {libreoffice} are recalculated by LibreOffice"),
                ),
                (
                    "VALIDATION.md",
                    format!("{forge_only} cases are checked against Forge only"),
                ),
                (
                    "validation/gnumeric/README.md",
                    format!(
                        "**{} formula tests** across {spec_files} YAML files",
                        group(total)
                    ),
                ),
                (
                    "validation/gnumeric/README.md",
                    format!("for the {libreoffice} cases Gnumeric 1.12 cannot judge"),
                ),
            ];
            let missing: Vec<String> = wanted
                .iter()
                .filter_map(|(path, text)| {
                    (!read(path).contains(text.as_str()))
                        .then_some(format!("{path} must say: {text}"))
                })
                .collect();
            assert_eq!(
                missing,
                Vec::<String>::new(),
                "{total} cases, {libreoffice} for LibreOffice, {spec_files} files"
            );
        }
    }
}
