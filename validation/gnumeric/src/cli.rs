//! The command line of `forge-e2e-gnumeric`: finds Forge, Gnumeric and
//! `LibreOffice`, loads the specs, runs them and prints each result in TAP
//! (Test Anything Protocol) version 14, then a summary.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use clap::Parser;

use crate::engine::{GnumericEngine, LibreOfficeEngine};
use crate::runner::TestRunner;
use crate::types::TestResult;

/// E2E validation of forge against Gnumeric.
#[derive(Parser)]
#[command(name = "forge-e2e-gnumeric")]
#[command(about = "E2E validation of forge against Gnumeric")]
#[command(version)]
pub struct Cli {
    /// Path to test specs directory.
    #[arg(short, long, default_value = "tests")]
    tests: PathBuf,

    /// Path to forge binary (or set `FORGE_BIN` env var).
    #[arg(short, long)]
    binary: Option<PathBuf>,

    /// Use batch mode (single XLSX, faster).
    #[arg(long)]
    batch: bool,

    /// The ssconvert program of Gnumeric.
    #[arg(long, default_value = "ssconvert")]
    ssconvert: PathBuf,

    /// The soffice program of `LibreOffice`.
    #[arg(long, default_value = "soffice")]
    soffice: PathBuf,
}

/// The Forge to run: `--binary`, else `FORGE_BIN` (`env`), else `fallback`
/// if it is there.
fn find_forge(binary: Option<PathBuf>, env: Option<OsString>, fallback: &Path) -> Option<PathBuf> {
    binary
        .or_else(|| env.map(PathBuf::from))
        .or_else(|| fallback.exists().then(|| fallback.to_path_buf()))
}

/// Runs the command line `args` (the program's name first) and returns the
/// exit code.
///
/// The output goes to `out` and the errors to `err`. The code is 0 when no
/// case failed (or the arguments asked only for help or the version), 1 when
/// a case failed or the run could not start, and 2 for arguments that are
/// not understood.
pub fn main_with(args: Vec<OsString>, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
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
    let forge = find_forge(
        cli.binary.clone(),
        std::env::var_os("FORGE_BIN"),
        Path::new("../../target/release/forge"),
    );
    match run(&cli, forge, out, err) {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(e) => {
            let _ = writeln!(err, "Error: {e:#}");
            1
        },
    }
}

/// Runs the cases with the Forge `forge`, and says whether none failed.
fn run(
    cli: &Cli,
    forge: Option<PathBuf>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> anyhow::Result<bool> {
    let forge_binary = forge.ok_or_else(|| {
        anyhow::anyhow!(
            "Forge binary not found. Set FORGE_BIN or use --binary, or build forge in this repository (cargo build --release)"
        )
    })?;
    if !forge_binary.exists() {
        anyhow::bail!("Forge binary not found: {}", forge_binary.display());
    }
    let engine = GnumericEngine::detect(&cli.ssconvert).ok_or_else(|| {
        anyhow::anyhow!(
            "Gnumeric (ssconvert) not found. Install with:\n  macOS: brew install gnumeric\n  Ubuntu: apt install gnumeric"
        )
    })?;
    // LibreOffice, for the cases Gnumeric cannot read (a case that needs it
    // fails when it cannot be used)
    let libreoffice = LibreOfficeEngine::detect(&cli.soffice);
    let (cases, skips, warnings) = TestRunner::load_test_cases(&cli.tests)?;
    for warning in &warnings {
        let _ = writeln!(err, "{warning}");
    }
    let in_libreoffice = cases.iter().filter(|tc| tc.libreoffice.is_some()).count();
    let engines = format!(
        "# Forge: {}\n# Engine: {}\n{}\n",
        forge_binary.display(),
        GnumericEngine::NAME,
        match &libreoffice {
            Ok(lo) => format!(
                "# Engine for {in_libreoffice} cases Gnumeric cannot read: {}",
                lo.version()
            ),
            Err(why) => {
                format!("# LibreOffice cannot be used ({why}): {in_libreoffice} cases will fail")
            },
        }
    );
    let runner = TestRunner::new(forge_binary, engine, libreoffice, cases, skips);
    Ok(run_all(cli, &runner, &engines, out))
}

/// Runs every case, printing the header (`engines` says which Forge and
/// engines), each result and the summary, and says whether none failed.
fn run_all(cli: &Cli, runner: &TestRunner, engines: &str, out: &mut dyn Write) -> bool {
    let total = runner.total_tests();
    let mode = if cli.batch { "batch" } else { "streaming" };

    // TAP header: diagnostic comments then version and plan
    let _ = write!(out, "# forge-e2e-gnumeric\n{engines}");
    let in_libreoffice = runner
        .test_cases()
        .iter()
        .filter(|tc| tc.libreoffice.is_some())
        .count();
    let _ = writeln!(out, "# Tests: {}", cli.tests.display());
    let _ = writeln!(out, "# Mode: {mode}");
    let _ = writeln!(out, "TAP version 14");
    let _ = writeln!(out, "1..{total}");

    let start = Instant::now();
    let mut n: usize = 0;
    let mut print = |result: &TestResult| {
        n += 1;
        print_tap_line(n, result, out);
    };
    let results = if cli.batch {
        let results = runner.run_batch();
        results.iter().for_each(&mut print);
        results
    } else {
        runner.run_all_streaming(&mut print)
    };
    let elapsed = start.elapsed();

    let passed = results.iter().filter(|r| r.is_pass()).count();
    let failed = results.iter().filter(|r| r.is_fail()).count();
    let skipped = results.len() - passed - failed;

    let forge_only = runner
        .test_cases()
        .iter()
        .filter(|tc| tc.gnumeric_skip.is_some())
        .count();
    if forge_only > 0 {
        let _ = writeln!(
            out,
            "# {forge_only} cases checked against Forge only (neither engine gives Excel's answer)"
        );
    }
    if in_libreoffice > 0 {
        let _ = writeln!(
            out,
            "# {in_libreoffice} cases recalculated by LibreOffice instead of Gnumeric"
        );
    }
    let _ = writeln!(
        out,
        "# {passed} passed, {failed} failed, {skipped} skipped in {:.2}s",
        elapsed.as_secs_f64()
    );
    failed == 0
}

/// Prints the TAP line of the `n`th result, and for a failure its details.
fn print_tap_line(n: usize, result: &TestResult, out: &mut dyn Write) {
    let _ = match result {
        TestResult::Pass { name, .. } => writeln!(out, "ok {n} - {name}"),
        TestResult::Fail {
            name,
            formula,
            expected,
            actual,
            error,
        } => {
            let actual = actual.map_or_else(String::new, |a| format!("  actual: {a}\n"));
            write!(
                out,
                "not ok {n} - {name}\n  ---\n  formula: \"{formula}\"\n  expected: {expected}\n{actual}  error: \"{error}\"\n  ...\n"
            )
        },
        TestResult::Skip { name, reason } => writeln!(out, "ok {n} - {name} # SKIP {reason}"),
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{script, serial, FORGE, SOFFICE, SSCONVERT};
    use std::fs;

    /// A folder of specs and stand-ins for Forge, ssconvert and soffice.
    struct Setup {
        dir: tempfile::TempDir,
        forge: PathBuf,
        ssconvert: PathBuf,
        soffice: PathBuf,
        tests: PathBuf,
    }

    impl Setup {
        /// The setup whose one spec holds `scalars` (an `assumptions` group).
        fn new(scalars: &str) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let tests = dir.path().join("tests");
            fs::create_dir(&tests).unwrap();
            fs::write(
                tests.join("spec.yaml"),
                format!("_forge_version: \"1.0.0\"\nassumptions:\n{scalars}"),
            )
            .unwrap();
            Self {
                forge: script(dir.path(), "forge", FORGE),
                ssconvert: script(dir.path(), "ssconvert", SSCONVERT),
                soffice: script(dir.path(), "soffice", SOFFICE),
                tests,
                dir,
            }
        }

        /// Runs the command line with `extra` after the setup's programs and
        /// specs: the exit code, the output and the errors.
        fn run(&self, extra: &[&str]) -> (u8, String, String) {
            let mut args: Vec<OsString> = vec!["forge-e2e-gnumeric".into()];
            for (flag, path) in [
                ("--binary", &self.forge),
                ("--ssconvert", &self.ssconvert),
                ("--soffice", &self.soffice),
                ("--tests", &self.tests),
            ] {
                args.push(flag.into());
                args.push(path.into());
            }
            args.extend(extra.iter().map(OsString::from));
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = main_with(args, &mut out, &mut err);
            (
                code,
                String::from_utf8(out).unwrap(),
                String::from_utf8(err).unwrap(),
            )
        }
    }

    /// The output with each test's number replaced by `_`, as the order of
    /// the cases of one spec is not fixed.
    fn unnumbered(out: &str) -> String {
        out.lines()
            .map(|line| {
                let (head, rest) = line.split_once(" - ").unwrap_or((line, ""));
                match head.rsplit_once(' ') {
                    Some((ok, n)) if !rest.is_empty() && n.parse::<usize>().is_ok() => {
                        format!("{ok} _ - {rest}\n")
                    },
                    _ => format!("{line}\n"),
                }
            })
            .collect()
    }

    #[test]
    fn every_case_is_reported_in_tap_and_a_failure_fails_the_run() {
        let _serial = serial();
        let setup = Setup::new(concat!(
            "  right: {formula: \"=2\", expected: 2}\n",
            "  wrong: {formula: \"=3\", expected: 2}\n",
            "  skipped: {formula: \"=1\", expected: 1, skip: why}\n",
            "  forge_only: {formula: \"=5\", expected: 5, gnumeric_skip: no Excel answer}\n",
            "  let: {formula: \"=4\", expected: 4, libreoffice: LET}\n",
        ));
        fs::write(setup.tests.join("broken.yaml"), "[").unwrap();
        let (code, out, err) = setup.run(&[]);
        assert_eq!(code, 1);
        let out = unnumbered(&out);
        let header = format!(
            "# forge-e2e-gnumeric\n# Forge: {}\n# Engine: Gnumeric (ssconvert)\n# Engine for 1 cases Gnumeric cannot read: LibreOffice 24.8.4.2 480(Build:2)\n# Tests: {}\n# Mode: streaming\nTAP version 14\n1..5\n",
            setup.forge.display(),
            setup.tests.display()
        );
        assert!(out.starts_with(&header), "{out}");
        for block in [
            "ok _ - assumptions.right\n",
            "not ok _ - assumptions.wrong\n  ---\n  formula: \"=3\"\n  expected: 2\n  actual: 3\n  error: \"forge calculate gave 3, expected 2; Gnumeric recalculation of the export gave 3, expected 2; after forge export and forge import, forge calculate gave 3, expected 2\"\n  ...\n",
            "ok _ - assumptions.skipped # SKIP why\n",
            "ok _ - assumptions.forge_only\n",
            "ok _ - assumptions.let\n",
            "# 1 cases checked against Forge only (neither engine gives Excel's answer)\n# 1 cases recalculated by LibreOffice instead of Gnumeric\n# 3 passed, 1 failed, 1 skipped in ",
        ] {
            assert!(out.contains(block), "{block} not in {out}");
        }
        assert!(err.starts_with(&format!(
            "Warning: Failed to parse {}: ",
            setup.tests.join("broken.yaml").display()
        )));
    }

    #[test]
    fn a_batch_where_nothing_fails_is_a_success() {
        let _serial = serial();
        let mut setup = Setup::new("  right: {formula: \"=2\", expected: 2}\n");
        setup.soffice = setup.dir.path().join("missing");
        let (code, out, err) = setup.run(&["--batch"]);
        assert_eq!((code, err.as_str()), (0, ""));
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(
            lines[3],
            "# LibreOffice cannot be used (soffice not found (No such file or directory (os error 2))): 0 cases will fail"
        );
        assert_eq!(
            lines[5..9],
            [
                "# Mode: batch",
                "TAP version 14",
                "1..1",
                "ok 1 - assumptions.right"
            ]
        );
        assert!(lines[9].starts_with("# 1 passed, 0 failed, 0 skipped in "));
        assert_eq!(lines.len(), 10);
    }

    #[test]
    fn a_failure_without_a_value_shows_none() {
        let mut out = Vec::new();
        let result = TestResult::Fail {
            name: "a.b".to_string(),
            formula: "=X".to_string(),
            expected: 1.0,
            actual: None,
            error: "broken".to_string(),
        };
        print_tap_line(7, &result, &mut out);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "not ok 7 - a.b\n  ---\n  formula: \"=X\"\n  expected: 1\n  error: \"broken\"\n  ...\n"
        );
    }

    #[test]
    fn what_is_missing_stops_the_run_with_why() {
        let _serial = serial();
        let setup = Setup::new("");
        let broken = |what: &str, path: PathBuf| {
            let mut s = Setup::new("");
            match what {
                "forge" => s.forge = path,
                "ssconvert" => s.ssconvert = path,
                _ => s.tests = path,
            }
            let (code, out, err) = s.run(&[]);
            assert_eq!((code, out.as_str()), (1, ""));
            err
        };
        let missing = setup.dir.path().join("missing");
        assert_eq!(
            broken("forge", missing.clone()),
            format!("Error: Forge binary not found: {}\n", missing.display())
        );
        assert_eq!(
            broken("ssconvert", missing.clone()),
            "Error: Gnumeric (ssconvert) not found. Install with:\n  macOS: brew install gnumeric\n  Ubuntu: apt install gnumeric\n"
        );
        assert_eq!(
            broken("tests", missing.clone()),
            format!(
                "Error: Tests directory does not exist: {}\n",
                missing.display()
            )
        );
        let cli = Cli::try_parse_from(["forge-e2e-gnumeric"]).unwrap();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert!(run(&cli, None, &mut out, &mut err)
            .unwrap_err()
            .to_string()
            .starts_with("Forge binary not found. Set FORGE_BIN"));
    }

    #[test]
    fn help_and_version_are_output_and_a_bad_argument_an_error() {
        let call = |args: &[&str]| {
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = main_with(
                args.iter().map(OsString::from).collect(),
                &mut out,
                &mut err,
            );
            (
                code,
                String::from_utf8(out).unwrap(),
                String::from_utf8(err).unwrap(),
            )
        };
        let (code, out, err) = call(&["forge-e2e-gnumeric", "--version"]);
        assert_eq!(
            (code, out.as_str(), err.as_str()),
            (
                0,
                concat!("forge-e2e-gnumeric ", env!("CARGO_PKG_VERSION"), "\n"),
                ""
            )
        );
        let (code, out, err) = call(&["forge-e2e-gnumeric", "--nonsense"]);
        assert_eq!((code, out.as_str()), (2, ""));
        assert!(err.contains("--nonsense"));
    }

    #[test]
    fn forge_is_the_one_given_else_the_environments_else_the_built_one() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let built = dir.path().join("forge");
        let nowhere = dir.path().join("nowhere");
        assert_eq!(
            find_forge(Some(PathBuf::from("a")), Some("b".into()), &built),
            Some(PathBuf::from("a"))
        );
        assert_eq!(
            find_forge(None, Some("b".into()), &built),
            Some(PathBuf::from("b"))
        );
        assert_eq!(find_forge(None, None, &built), None);
        fs::write(&built, "").unwrap();
        assert_eq!(find_forge(None, None, &built), Some(built));
        assert_eq!(find_forge(None, None, &nowhere), None);
    }
}
