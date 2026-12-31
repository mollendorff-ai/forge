//! The command line of `forge-e2e-r`: finds Forge and R, loads the specs,
//! runs them and prints each result and a summary.

use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use clap::Parser;
use colored::Colorize;

use crate::analytics::{self, Env};
use crate::cli_runner::find_forge_binary;
use crate::monte_carlo;
use crate::r_validator::{check_r_available, RConfig};
use crate::types::{load_analytics_tests, AnalyticsTestSpec, TestResult};

/// E2E validation of forge analytics against R.
#[derive(Parser)]
#[command(name = "forge-e2e-r")]
#[command(about = "E2E validation of forge analytics against R")]
#[command(version)]
pub struct Cli {
    /// Run all tests (headless mode with colored output).
    #[arg(long)]
    all: bool,

    /// Path to test specs directory.
    #[arg(short, long, default_value = "tests/analytics")]
    tests: PathBuf,

    /// Path to forge binary (or set `FORGE_BIN` env var).
    #[arg(short, long)]
    binary: Option<PathBuf>,

    /// Compare decision trees with the spec's expected values and do not run R.
    /// For machines where the R package data.tree is not installed.
    #[arg(long)]
    expected_only: bool,

    /// Path to R validators directory.
    #[arg(long, default_value = "validators/r")]
    validators: PathBuf,

    /// The Rscript program that runs them.
    #[arg(long, default_value = "Rscript")]
    rscript: PathBuf,
}

/// Runs the command line `args` (the program's name first) and returns the
/// exit code.
///
/// The output goes to `out` and the errors to `err`. The code is 0 when every
/// test passed (or the arguments asked only for help or the version), 1 when
/// a test failed or errored, nothing passed, or the run could not start, and
/// 2 for arguments that are not understood.
pub fn main_with(
    args: impl IntoIterator<Item = OsString>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(e) => {
            let rendered = e.render();
            return if e.use_stderr() {
                let _ = write!(err, "{rendered}");
                2
            } else {
                let _ = write!(out, "{rendered}");
                0
            };
        },
    };
    match run(&cli, find_forge_binary, out, err) {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(e) => {
            let _ = writeln!(err, "Error: {e:#}");
            1
        },
    }
}

/// Runs the tests, finding Forge with `find` when `--binary` is not given,
/// and says whether they were a success.
fn run(
    cli: &Cli,
    find: fn() -> Option<PathBuf>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> anyhow::Result<bool> {
    let forge_binary =
        cli.binary.clone().or_else(find).ok_or_else(|| {
            anyhow::anyhow!("Forge binary not found. Set FORGE_BIN or use --binary")
        })?;

    if !forge_binary.exists() {
        anyhow::bail!("Forge binary not found: {}", forge_binary.display());
    }

    let r_config = RConfig {
        rscript_bin: cli.rscript.clone(),
        validators_dir: cli.validators.clone(),
        ..Default::default()
    };
    let r_version = check_r_available(&r_config).map_err(|_| {
        anyhow::anyhow!(
            "R (Rscript) not found. Install with:\n  macOS: brew install r\n  Ubuntu: apt install r-base"
        )
    })?;

    let _ = writeln!(out, "{}", "forge-e2e-r".bold());
    let _ = writeln!(out, "  Forge: {}", forge_binary.display());
    let _ = writeln!(out, "  R: {r_version}");
    let _ = writeln!(out, "  Tests: {}", cli.tests.display());
    let _ = writeln!(out, "  Validators: {}", cli.validators.display());
    let _ = writeln!(out);

    let tests = load_tests(&cli.tests, err)?;
    let _ = writeln!(out, "Loaded {} tests", tests.len());
    let _ = writeln!(out);

    if !cli.all {
        let _ = writeln!(out, "Use --all to run all tests");
        return Ok(true);
    }
    let env = Env {
        forge: &forge_binary,
        r: &r_config,
        expected_only: cli.expected_only,
    };
    Ok(run_all(&tests, &env, out))
}

/// The specs in the `.yaml` files of `dir`.
///
/// # Errors
///
/// Returns an error if `dir` is not there or a file cannot be read. A file
/// that cannot be parsed is warned about, on `err`, and left out; one that
/// loads no test is an error, for a check that holds nothing passes in silence.
fn load_tests(dir: &Path, err: &mut dyn Write) -> anyhow::Result<Vec<AnalyticsTestSpec>> {
    if !dir.exists() {
        anyhow::bail!("Tests directory not found: {}", dir.display());
    }
    let mut tests = Vec::new();
    for path in fs::read_dir(dir)?.flatten().map(|entry| entry.path()) {
        if path.extension().is_some_and(|e| e == "yaml") {
            match load_analytics_tests(&fs::read_to_string(&path)?) {
                Ok(specs) if specs.is_empty() => {
                    anyhow::bail!(
                        "{} loads no test: it has no `tests:` to run",
                        path.display()
                    );
                },
                Ok(specs) => tests.extend(specs),
                Err(e) => {
                    let _ = writeln!(err, "Warning: Failed to parse {}: {e}", path.display());
                },
            }
        }
    }
    Ok(tests)
}

/// Runs every spec, prints each result and the summary, and says whether the
/// run was a success: nothing failed or errored, and something passed.
fn run_all(tests: &[AnalyticsTestSpec], env: &Env, out: &mut dyn Write) -> bool {
    let start = Instant::now();
    let _ = writeln!(out, "{}", "Running tests...".cyan());
    let results: Vec<TestResult> = tests
        .iter()
        .map(|test| {
            let result = analytics::run(test, env).unwrap_or_else(|| monte_carlo::run(test, env));
            print_result(&result, out);
            result
        })
        .collect();
    summarize(&results, start.elapsed().as_secs_f64(), out)
}

/// Prints the summary of `results` that took `seconds`, and says whether
/// they were a success.
fn summarize(results: &[TestResult], seconds: f64, out: &mut dyn Write) -> bool {
    let _ = writeln!(out);
    let _ = writeln!(out, "{}", "=".repeat(60));

    let passed = results.iter().filter(|r| r.is_pass()).count();
    let failed = results.iter().filter(|r| r.is_fail()).count();
    let errored = results.iter().filter(|r| r.is_error()).count();
    let skipped = results
        .iter()
        .filter(|r| matches!(r, TestResult::Skip { .. }))
        .count();

    // An error (missing R package, Forge crash, unparseable output) means the
    // test did not run, so it counts against the run just like a failure.
    // A run that passed nothing proves nothing, so it fails too.
    let bad = failed + errored;
    let success = bad == 0 && passed > 0;
    if success {
        let _ = writeln!(
            out,
            "  {} {} passed, {skipped} skipped in {seconds:.2}s",
            "PASS".green(),
            passed.to_string().green(),
        );
    } else {
        let _ = writeln!(
            out,
            "  {} {passed} passed, {} failed, {} errored, {skipped} skipped in {seconds:.2}s",
            "FAIL".red(),
            failed.to_string().red(),
            errored.to_string().red(),
        );
        if bad == 0 {
            let _ = writeln!(out, "  No test passed: nothing was validated.");
        }
    }

    if skipped > 0 {
        let _ = writeln!(
            out,
            "  {} {skipped} of {} tests were skipped, not validated (no runner yet, or Forge lacks the feature).",
            "NOTE".yellow(),
            results.len()
        );
    }

    let unchecked_by_r = results
        .iter()
        .filter(|r| matches!(r, TestResult::Pass { details, .. } if details.contains("R not run")))
        .count();
    if unchecked_by_r > 0 {
        let _ = writeln!(
            out,
            "  {} {unchecked_by_r} passed tests were compared with the spec's expected values only; R was not run for them.",
            "NOTE".yellow()
        );
    }

    let _ = writeln!(out, "{}", "=".repeat(60));
    success
}

fn print_result(result: &TestResult, out: &mut dyn Write) {
    let _ = match result {
        TestResult::Pass { name, .. } => writeln!(out, "  {} {}", "✓".green(), name),
        TestResult::Fail { name, reason } => {
            writeln!(out, "  {} {}\n      {reason}", "✗".red(), name.red())
        },
        TestResult::Error { name, error } => {
            writeln!(out, "  {} {} (error)\n      {error}", "✗".red(), name.red())
        },
        TestResult::Skip { name, reason } => {
            writeln!(
                out,
                "  {} {} ({})",
                "○".yellow(),
                name.dimmed(),
                reason.dimmed()
            )
        },
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{script, serial};

    /// Runs the command line `args`, giving the exit code, what it printed
    /// and what it said on the error stream.
    fn main_of(args: &[&str]) -> (u8, String, String) {
        colored::control::set_override(false);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let args = std::iter::once("forge-e2e-r").chain(args.iter().copied());
        let code = main_with(args.map(OsString::from), &mut out, &mut err);
        (
            code,
            String::from_utf8_lossy(&out).into_owned(),
            String::from_utf8_lossy(&err).into_owned(),
        )
    }

    /// A folder with a fake Forge, a fake Rscript and a spec of tests
    struct Setup {
        dir: tempfile::TempDir,
    }

    impl Setup {
        fn new(specs: &[(&str, &str)]) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let tests = dir.path().join("tests");
            std::fs::create_dir(&tests).unwrap();
            for (name, text) in specs {
                std::fs::write(tests.join(name), text).unwrap();
            }
            let json =
                r#"{"monte_carlo_results":{"outputs":{"test_output":{"mean":10,"std_dev":2}}}}"#;
            script(
                dir.path(),
                "forge",
                &format!("printf '%s' '{json}' > \"$4\""),
            );
            // R agrees with Forge's mean in one validator, and not in the other
            for (file, mean) in [("monte_carlo_validator.R", 10), ("other.R", 99)] {
                let r = format!(
                    r#"{{"validator":"v","success":true,"results":{{"mean":{mean},"std":2}}}}"#
                );
                std::fs::write(dir.path().join(file), format!("printf '%s' '{r}'\n")).unwrap();
            }
            script(
                dir.path(),
                "Rscript",
                "case \"$1\" in --version) echo 'R scripting front-end version 4.3.0' >&2;; *) exec sh \"$@\";; esac",
            );
            Self { dir }
        }

        fn path(&self, name: &str) -> String {
            self.dir.path().join(name).display().to_string()
        }

        /// Runs the specs of the folder `tests`, with Forge and R here, and `more`
        fn run_in(&self, tests: &str, more: &[&str]) -> (u8, String, String) {
            let (forge, rscript, validators) =
                (self.path("forge"), self.path("Rscript"), self.path(""));
            let mut args = vec![
                "--binary",
                &forge,
                "--rscript",
                &rscript,
                "--tests",
                tests,
                "--validators",
                &validators,
            ];
            args.extend(more);
            main_of(&args)
        }

        /// Runs the specs written to this folder, with `more`
        fn run(&self, more: &[&str]) -> (u8, String, String) {
            self.run_in(&self.path("tests"), more)
        }
    }

    const NORMAL: &str = "tests:\n  normal:\n    distribution: normal\n    params: {mean: 10, sd: 2}\n    iterations: 10\n";
    const SKIPPED: &str = "tests:\n  not_mc:\n    seed: 1\n";
    const FAILING: &str = "tests:\n  off:\n    distribution: normal\n    params: {mean: 10}\n  wrong:\n    distribution: normal\n    params: {mean: 10, sd: 2}\n    r_validator: other.R\n";

    #[test]
    fn the_version_and_the_help_are_printed_with_exit_code_0() {
        let (code, out, err) = main_of(&["--version"]);
        assert_eq!(
            (code, out.starts_with("forge-e2e-r "), err.as_str()),
            (0, true, "")
        );
        let (code, out, _) = main_of(&["--help"]);
        assert_eq!(code, 0);
        assert!(
            out.contains("E2E validation of forge analytics against R"),
            "{out}"
        );
        assert!(out.contains("--rscript"), "{out}");
    }

    #[test]
    fn arguments_that_are_not_understood_are_said_with_exit_code_2() {
        let (code, out, err) = main_of(&["--nonsense"]);
        assert_eq!((code, out.as_str()), (2, ""));
        assert!(err.contains("unexpected argument '--nonsense'"), "{err}");
    }

    #[test]
    fn without_all_it_lists_the_tests_and_says_how_to_run_them() {
        let _serial = serial();
        let setup = Setup::new(&[("a.yaml", NORMAL), ("b.yaml", SKIPPED)]);
        let (code, out, err) = setup.run(&[]);
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(out.starts_with("forge-e2e-r\n  Forge: "), "{out}");
        assert!(
            out.contains("  R: R scripting front-end version 4.3.0\n"),
            "{out}"
        );
        assert!(
            out.contains(&format!("  Tests: {}\n", setup.path("tests"))),
            "{out}"
        );
        assert!(
            out.contains("Loaded 2 tests\n\nUse --all to run all tests\n"),
            "{out}"
        );
    }

    #[test]
    fn all_runs_each_test_and_exits_0_when_they_pass() {
        let _serial = serial();
        let setup = Setup::new(&[("a.yaml", NORMAL), ("b.yaml", SKIPPED)]);
        let (code, out, _) = setup.run(&["--all", "--expected-only"]);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("Running tests...\n"), "{out}");
        assert!(out.contains("  ✓ normal\n"), "{out}");
        assert!(
            out.contains("  ○ not_mc (No distribution specified (not a Monte Carlo test))\n"),
            "{out}"
        );
        assert!(out.contains("  PASS 1 passed, 1 skipped in "), "{out}");
        assert!(
            out.contains("  NOTE 1 of 2 tests were skipped, not validated (no runner yet, or Forge lacks the feature).\n"),
            "{out}"
        );
        assert!(!out.contains("R was not run"), "{out}");
    }

    #[test]
    fn all_exits_1_and_says_what_failed_and_what_could_not_run() {
        let _serial = serial();
        let setup = Setup::new(&[("a.yaml", FAILING)]);
        let (code, out, _) = setup.run(&["--all"]);
        assert_eq!(code, 1, "{out}");
        assert!(
            out.contains("  ✗ wrong\n      Mean mismatch: forge=10.0000, R=99.0000 (diff=89.90%, tol=1.0%)\n"),
            "{out}"
        );
        assert!(
            out.contains("  ○ off (Cannot build formula: Missing 'sd' param)\n"),
            "{out}"
        );
        assert!(
            out.contains("  FAIL 0 passed, 1 failed, 0 errored, 1 skipped in "),
            "{out}"
        );
    }

    #[test]
    fn a_run_that_passed_nothing_is_not_a_success() {
        let _serial = serial();
        let setup = Setup::new(&[("a.yaml", SKIPPED)]);
        let (code, out, _) = setup.run(&["--all"]);
        assert_eq!(code, 1, "{out}");
        assert!(
            out.contains("  FAIL 0 passed, 0 failed, 0 errored, 1 skipped in "),
            "{out}"
        );
        assert!(
            out.contains("  No test passed: nothing was validated.\n"),
            "{out}"
        );
    }

    #[test]
    fn a_missing_forge_r_or_tests_folder_is_an_error_with_exit_code_1() {
        let _serial = serial();
        let setup = Setup::new(&[("a.yaml", NORMAL)]);
        let tests = setup.path("tests");
        let (code, out, err) = main_of(&["--binary", "/no/forge", "--tests", &tests]);
        assert_eq!((code, out.as_str()), (1, ""));
        assert_eq!(err, "Error: Forge binary not found: /no/forge\n");
        let forge = setup.path("forge");
        let (code, _, err) = main_of(&["--binary", &forge, "--rscript", "/no/rscript"]);
        assert_eq!(code, 1);
        assert!(
            err.starts_with("Error: R (Rscript) not found. Install with:"),
            "{err}"
        );
        let (code, _, err) = setup.run_in("/no/tests", &[]);
        assert_eq!(code, 1);
        assert_eq!(err, "Error: Tests directory not found: /no/tests\n");
    }

    #[test]
    fn without_binary_forge_is_found_where_the_finder_looks() {
        colored::control::set_override(false);
        let (cli, mut out, mut err) = (Cli::parse_from(["x"]), Vec::new(), Vec::new());
        let result = run(&cli, || None, &mut out, &mut err);
        assert_eq!(
            result.map_err(|e| e.to_string()),
            Err("Forge binary not found. Set FORGE_BIN or use --binary".to_string())
        );
        let result = run(
            &cli,
            || Some(PathBuf::from("/found/forge")),
            &mut out,
            &mut err,
        );
        assert_eq!(
            result.map_err(|e| e.to_string()),
            Err("Forge binary not found: /found/forge".to_string())
        );
    }

    #[test]
    fn a_file_that_is_not_a_spec_is_warned_about_and_left_out() {
        let _serial = serial();
        let setup = Setup::new(&[
            ("a.yaml", NORMAL),
            ("bad.yaml", "tests: [1]"),
            ("c.txt", "x"),
        ]);
        let (code, out, err) = setup.run(&[]);
        assert_eq!(code, 0);
        assert!(out.contains("Loaded 1 tests\n"), "{out}");
        let bad = setup.path("tests/bad.yaml");
        assert!(
            err.starts_with(&format!("Warning: Failed to parse {bad}: ")),
            "{err}"
        );
    }

    #[test]
    fn a_spec_file_that_loads_no_test_is_an_error() {
        let _serial = serial();
        let setup = Setup::new(&[
            ("a.yaml", NORMAL),
            (
                "assumptions.yaml",
                "assumptions:\n  x:\n    formula: \"=1+1\"\n    expected: 2\n",
            ),
        ]);
        let (code, out, err) = setup.run(&["--all"]);
        let file = setup.path("tests/assumptions.yaml");
        assert_eq!(code, 1, "{out}{err}");
        assert!(err.contains(&format!("{file} loads no test")), "{err}");
        assert!(!out.contains("Running tests"), "{out}");
    }

    #[test]
    fn a_spec_file_that_cannot_be_read_is_an_error() {
        let _serial = serial();
        let setup = Setup::new(&[]);
        std::fs::create_dir(setup.dir.path().join("tests/dir.yaml")).unwrap();
        let (code, _, err) = setup.run(&[]);
        assert_eq!(code, 1);
        assert!(err.starts_with("Error: Is a directory"), "{err}");
        let not_a_folder = setup.path("forge");
        let (code, _, err) = setup.run_in(&not_a_folder, &[]);
        assert_eq!(code, 1);
        assert!(err.starts_with("Error: Not a directory"), "{err}");
    }

    #[test]
    fn the_summary_notes_the_passes_that_did_not_run_r() {
        colored::control::set_override(false);
        let passed = |details: &str| TestResult::Pass {
            name: "t".to_string(),
            details: details.to_string(),
        };
        let results = [passed("compared (R not run)"), passed("compared")];
        let mut out = Vec::new();
        assert!(summarize(&results, 1.5, &mut out));
        let out = String::from_utf8_lossy(&out).into_owned();
        assert!(
            out.contains("  PASS 2 passed, 0 skipped in 1.50s\n"),
            "{out}"
        );
        assert!(
            out.contains("  NOTE 1 passed tests were compared with the spec's expected values only; R was not run for them.\n"),
            "{out}"
        );
        assert!(!out.contains("were skipped"), "{out}");
    }

    #[test]
    fn each_kind_of_result_is_printed_with_its_reason() {
        colored::control::set_override(false);
        let results = [
            TestResult::Pass {
                name: "a".to_string(),
                details: "d".to_string(),
            },
            TestResult::Fail {
                name: "b".to_string(),
                reason: "wrong".to_string(),
            },
            TestResult::Error {
                name: "c".to_string(),
                error: "broke".to_string(),
            },
            TestResult::Skip {
                name: "d".to_string(),
                reason: "later".to_string(),
            },
        ];
        let mut out = Vec::new();
        for result in &results {
            print_result(result, &mut out);
        }
        assert_eq!(
            String::from_utf8_lossy(&out),
            "  ✓ a\n  ✗ b\n      wrong\n  ✗ c (error)\n      broke\n  ○ d (later)\n"
        );
    }
}
