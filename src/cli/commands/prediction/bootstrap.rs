//! `forge bootstrap`: confidence intervals by resampling the data.

use super::write_result;
use crate::bootstrap::{BootstrapConfig, BootstrapEngine};
use crate::cli::commands::report::with_thousands;
use crate::cli::console::outln;
use crate::cli::Console;
use crate::core::array_calculator::evaluator::text::number_format::rounded_digits;
use crate::core::precision::to_15_digits;
use crate::error::{ForgeError, ForgeResult};
use crate::parser;
use colored::Colorize;
use num_traits::ToPrimitive;
use std::path::{Path, PathBuf};

/// The `bootstrap:` section of a model, with the overrides of the command
/// line applied.
fn load_config(
    file: &Path,
    iterations_override: Option<usize>,
    seed_override: Option<u64>,
    confidence_override: Option<Vec<f64>>,
) -> ForgeResult<BootstrapConfig> {
    let yaml_content = parser::read_model_text(file)?;

    let value: yaml_serde::Value = parser::read_sections(&yaml_content)
        .map_err(|e| ForgeError::Validation(format!("YAML parse error: {e}")))?;

    let mut config: BootstrapConfig = if let Some(bs_value) = value.get("bootstrap") {
        yaml_serde::from_value(bs_value.clone())
            .map_err(|e| ForgeError::Validation(format!("bootstrap config error: {e}")))?
    } else {
        return Err(ForgeError::Validation(
            "No 'bootstrap' section found in YAML".to_string(),
        ));
    };

    if let Some(n) = iterations_override {
        config.iterations = n;
    }
    if let Some(s) = seed_override {
        config.seed = Some(s);
    }
    if let Some(levels) = confidence_override {
        config.confidence_levels = levels;
    }
    Ok(config)
}

/// Run bootstrap resampling and return structured results (no printing).
///
/// # Errors
///
/// Returns an error if the file cannot be parsed, no bootstrap section exists,
/// or the analysis fails.
pub fn bootstrap_core(
    file: &Path,
    iterations_override: Option<usize>,
    seed_override: Option<u64>,
    confidence_override: Option<Vec<f64>>,
) -> ForgeResult<crate::bootstrap::BootstrapResult> {
    let config = load_config(
        file,
        iterations_override,
        seed_override,
        confidence_override,
    )?;
    let mut engine = BootstrapEngine::new(config).map_err(ForgeError::Validation)?;
    engine.analyze().map_err(ForgeError::Eval)
}

/// Execute the bootstrap command - resampling confidence intervals
///
/// # Errors
///
/// Returns an error if the file cannot be parsed, no bootstrap section exists,
/// or the analysis fails.
pub fn bootstrap(
    c: &mut Console<'_>,
    file: &Path,
    iterations_override: Option<usize>,
    seed_override: Option<u64>,
    confidence_override: Option<Vec<f64>>,
    output_file: Option<PathBuf>,
    verbose: bool,
) -> ForgeResult<()> {
    outln!(c, "{}", "🔄 Forge - Bootstrap Resampling".bold().green());
    outln!(c, "   File: {}", file.display());
    outln!(c);

    let result = bootstrap_core(
        file,
        iterations_override,
        seed_override,
        confidence_override,
    )?;

    // Display config
    outln!(c, "   {}", "Configuration:".bold());
    outln!(
        c,
        "      Iterations: {}",
        result.iterations.to_string().bright_blue()
    );
    outln!(
        c,
        "      Statistic: {}",
        format!("{:?}", result.statistic).bright_blue()
    );
    outln!(c, "      Data points: {}", result.sample_size);
    outln!(c, "      Confidence levels: {:?}", result.confidence_levels);
    outln!(c, "      Interval method: {:?}", result.method);
    if let Some(seed) = result.seed {
        outln!(c, "      Seed: {seed}");
    }
    outln!(c);

    if verbose {
        outln!(c, "{}", "🔄 Resampling...".cyan());
    }

    let statistic = result.original_estimate;
    let places = decimals(statistic, result.bootstrap_std_error);
    let figure = |x: f64| figure(x, places, statistic);
    // Display results
    outln!(c, "{}", "📊 Bootstrap Results:".bold().green());
    outln!(c);

    outln!(
        c,
        "   Original statistic: {}",
        figure(result.original_estimate).bold()
    );
    outln!(c, "   Bootstrap mean: {}", figure(result.bootstrap_mean));
    outln!(
        c,
        "   Bootstrap std error: {}",
        figure(result.bootstrap_std_error)
    );
    outln!(c, "   Bias: {}", figure(result.bias));
    outln!(c);

    // Confidence intervals
    outln!(c, "   {}", "Confidence Intervals:".bold());
    for ci in &result.confidence_intervals {
        outln!(
            c,
            "      {}% CI: [{}, {}]",
            percent(ci.level),
            figure(ci.lower),
            figure(ci.upper)
        );
    }
    outln!(c);

    // Write output if specified
    if let Some(output_path) = output_file {
        write_result(c, &result, &output_path)?;
    }

    outln!(c, "{}", "✅ Bootstrap analysis complete".bold().green());
    Ok(())
}

/// A confidence level in percent, with the digits it has: `97.5`
fn percent(level: f64) -> String {
    to_15_digits(level * 100.0).to_string()
}

/// The decimals of a bootstrap's figures, all alike so that the bounds can be
/// told apart: four, two for amounts whose error is 100 or more, and four
/// significant digits of an error under 0.001 (returns by the day). The
/// statistic stands for an error of 0.
fn decimals(statistic: f64, std_error: f64) -> usize {
    let spread = if std_error > 0.0 {
        std_error
    } else {
        statistic.abs()
    };
    if spread >= 100.0 {
        2
    } else if spread >= 0.001 || spread == 0.0 {
        4
    } else {
        (3.0 - spread.log10().floor()).to_usize().unwrap_or(4)
    }
}

/// `x` to `decimals` places with thousands separators, and to as many more as
/// it needs not to read 0. `x` is not nothing beside the statistic: that is
/// the noise of a sum, and 0 (`-0.0000` never is printed).
fn figure(x: f64, decimals: usize, statistic: f64) -> String {
    let x = if x.abs() <= statistic.abs() * 1e-12 {
        0.0
    } else {
        x
    };
    // None for 0, whose logarithm is not finite
    let needed = (-x.abs().log10().floor()).to_usize().unwrap_or(0);
    let (whole, fraction) = rounded_digits(x.abs(), decimals.max(needed));
    let sign = if x < 0.0 { "-" } else { "" };
    format!("{sign}{}.{fraction}", with_thousands(&whole))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::console::capture;

    #[test]
    fn test_bootstrap_config_parsing() {
        let yaml = r#"
_forge_version: "9.0.0"

bootstrap:
  iterations: 1000
  confidence_levels: [0.90, 0.95]
  data: [1.0, 2.0, 3.0, 4.0, 5.0]
  statistic: mean
"#;
        let value: yaml_serde::Value = yaml_serde::from_str(yaml).unwrap();
        let bs_value = value.get("bootstrap").unwrap();
        let config: BootstrapConfig = yaml_serde::from_value(bs_value.clone()).unwrap();
        assert_eq!(config.iterations, 1000);
        assert_eq!(config.data.len(), 5);
    }

    /// `--output` must write a file other tools can read (YAML, or JSON for
    /// a `.json` path), not a Rust debug dump.
    #[test]
    fn test_output_files_are_machine_readable() {
        let dir = tempfile::tempdir().unwrap();
        let model = dir.path().join("m.yaml");
        std::fs::write(
            &model,
            "_forge_version: \"5.0.0\"\n\nbootstrap:\n  iterations: 200\n  seed: 1\n  confidence_levels: [0.95]\n  data: [1.0, 2.0, 3.0, 4.0, 5.0]\n  statistic: mean\n",
        )
        .unwrap();

        let yaml_out = dir.path().join("out.yaml");
        capture(|c| bootstrap(c, &model, None, None, None, Some(yaml_out.clone()), false))
            .0
            .unwrap();
        let doc: yaml_serde::Value =
            yaml_serde::from_str(&std::fs::read_to_string(&yaml_out).unwrap()).unwrap();
        assert_eq!(doc["original_estimate"].as_f64(), Some(3.0));
        assert!(doc["confidence_intervals"].is_sequence());

        let json_out = dir.path().join("out.json");
        capture(|c| bootstrap(c, &model, None, None, None, Some(json_out.clone()), false))
            .0
            .unwrap();
        let doc: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&json_out).unwrap()).unwrap();
        assert_eq!(doc["original_estimate"].as_f64(), Some(3.0));
    }

    fn model(dir: &Path, name: &str, text: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    const SMALL: &str = "_forge_version: \"5.0.0\"\n\nbootstrap:\n  iterations: 50\n  seed: 1\n  confidence_levels: [0.95]\n  data: [1.0, 2.0, 3.0]\n  statistic: mean\n";

    /// Each way of failing, the same from the library and from the command.
    #[test]
    fn what_cannot_be_read_or_resampled_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let bca = SMALL
            .replace("[1.0, 2.0, 3.0]", "[1.0, 1.0, 1.0]")
            .replace("mean\n", "mean\n  method: bca\n");
        for (text, iterations, error) in [
            (
                "a: [1\n",
                None,
                "Validation error: YAML parse error: did not find expected ',' or ']' at line 2 column 1, while parsing a flow sequence at line 1 column 4",
            ),
            (
                "_forge_version: \"5.0.0\"\nx: 1\n",
                None,
                "Validation error: No 'bootstrap' section found in YAML",
            ),
            (
                "_forge_version: \"5.0.0\"\nbootstrap:\n  iterations: many\n",
                None,
                "Validation error: bootstrap config error: invalid type: string \"many\", expected usize",
            ),
            (SMALL, Some(0), "Validation error: Iterations must be positive"),
            (
                &bca,
                None,
                "Formula evaluation error: BCa interval undefined: every bootstrap value is on the same side of the estimate; use method percentile or basic",
            ),
        ] {
            let file = model(dir.path(), "m.yaml", text);
            let core = bootstrap_core(&file, iterations, None, None).unwrap_err();
            assert_eq!(core.to_string(), error);
            let command = capture(|c| bootstrap(c, &file, iterations, None, None, None, false)).0;
            assert_eq!(command.unwrap_err().to_string(), error);
        }
        let missing = dir.path().join("none.yaml");
        let gone = "IO error: No such file or directory (os error 2)";
        assert_eq!(
            bootstrap_core(&missing, None, None, None)
                .unwrap_err()
                .to_string(),
            format!(
                "IO error: {}: No such file or directory (os error 2)",
                missing.display()
            )
        );
        let ok = model(dir.path(), "ok.yaml", SMALL);
        let nowhere = dir.path().join("nodir").join("out.yaml");
        let result = capture(|c| bootstrap(c, &ok, None, None, None, Some(nowhere), false)).0;
        assert_eq!(result.unwrap_err().to_string(), gone);
    }

    /// `percentile_value` 0 and 100 are the minimum and the maximum, as in
    /// `PERCENTILE.INC(data, 0)` and `(data, 1)` of Excel's page and R's
    /// `quantile(type = 7)` at 0 and 1 (E-BOOTSTRAP-PERCENTILE-ENDS): 1 and 9
    /// on 1, 2, 4, 9; it refused both.
    #[test]
    fn percentile_value_0_and_100_are_the_minimum_and_the_maximum() {
        let dir = tempfile::tempdir().unwrap();
        for (value, want) in [("0", 1.0), ("100", 9.0), ("50", 3.0)] {
            let text = SMALL.replace("[1.0, 2.0, 3.0]", "[1, 2, 4, 9]").replace(
                "mean\n",
                &format!("percentile\n  percentile_value: {value}\n"),
            );
            let file = model(dir.path(), "m.yaml", &text);
            let result = bootstrap_core(&file, Some(200), None, None).unwrap();
            assert!(
                (result.original_estimate - want).abs() <= 1e-12,
                "{value}: {}",
                result.original_estimate
            );
            let printed = capture(|c| bootstrap(c, &file, Some(200), None, None, None, false)).0;
            printed.unwrap();
        }
    }

    /// A percentile that is missing, out of range or not used is said so, in
    /// the library and in the command (E-BOOTSTRAP-PERCENTILE-ENDS): the
    /// median in silence, and a figure that does nothing.
    #[test]
    fn a_percentile_value_that_is_missing_out_of_range_or_unused_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        for (settings, error) in [
            (
                "percentile\n",
                "Validation error: statistic: percentile needs a percentile_value, from 0 to 100",
            ),
            (
                "percentile\n  percentile_value: 100.5\n",
                "Validation error: Percentile 100.5 must be between 0 and 100",
            ),
            (
                "percentile\n  percentile_value: -1\n",
                "Validation error: Percentile -1 must be between 0 and 100",
            ),
            (
                "mean\n  percentile_value: 90\n",
                "Validation error: percentile_value is only used with statistic: percentile, not mean",
            ),
            (
                "max\n  percentile_value: 0\n",
                "Validation error: percentile_value is only used with statistic: percentile, not max",
            ),
        ] {
            let text = SMALL.replace("mean\n", settings);
            let file = model(dir.path(), "m.yaml", &text);
            let core = bootstrap_core(&file, None, None, None).unwrap_err();
            assert_eq!(core.to_string(), error);
            let command = capture(|c| bootstrap(c, &file, None, None, None, None, false)).0;
            assert_eq!(command.unwrap_err().to_string(), error);
        }
    }

    /// Blind cases, written by a fresh agent from Excel's `PERCENTILE.INC` and
    /// R's `quantile(type = 7)`, each figure checked in R by it
    /// (E-BOOTSTRAP-PERCENTILE-ENDS).
    #[test]
    fn blind_percentile_cases_from_r() {
        let dir = tempfile::tempdir().unwrap();
        let cases: [(&str, &str, f64); 14] = [
            ("[-3.5, -1, 0, 2.25]", "0", -3.5),
            ("[-3.5, -1, 0, 2.25]", "100", 2.25),
            ("[5, 5, 2, 2, 8]", "0", 2.0),
            ("[5, 5, 2, 2, 8]", "100", 8.0),
            ("[3, 7]", "0", 3.0),
            ("[3, 7]", "100", 7.0),
            ("[1, 2, 4, 9]", "25", 1.75),
            ("[1, 2, 4, 9]", "90", 7.5),
            ("[5, 5, 2, 2, 8]", "30", 2.6),
            ("[3, 7]", "40", 4.6),
            ("[-3.5, -1, 0, 2.25]", "75", 0.5625),
            ("[1, 2, 4, 9]", "0.0001", 1.000_003),
            ("[1, 2, 4, 9]", "99.9999", 8.999_985),
            ("[4.2, 4.2, 4.2, 4.2, 4.2]", "100", 4.2),
        ];
        for (data, value, want) in cases {
            let text = SMALL.replace("[1.0, 2.0, 3.0]", data).replace(
                "mean\n",
                &format!("percentile\n  percentile_value: {value}\n"),
            );
            let file = model(dir.path(), "m.yaml", &text);
            let got = bootstrap_core(&file, Some(200), None, None).unwrap();
            assert!(
                (got.original_estimate - want).abs() <= 1e-9,
                "{data} {value}: {}",
                got.original_estimate
            );
        }
        for (settings, error) in [
            (
                "percentile\n  percentile_value: -0.0001\n",
                "Percentile -0.0001 must be between 0 and 100",
            ),
            (
                "percentile\n  percentile_value: 100.0001\n",
                "Percentile 100.0001 must be between 0 and 100",
            ),
            (
                "min\n  percentile_value: 0\n",
                "percentile_value is only used with statistic: percentile, not min",
            ),
            (
                "median\n  percentile_value: 90\n",
                "percentile_value is only used with statistic: percentile, not median",
            ),
            (
                "std\n  percentile_value: 90\n",
                "percentile_value is only used with statistic: percentile, not std",
            ),
            (
                "var\n  percentile_value: 90\n",
                "percentile_value is only used with statistic: percentile, not var",
            ),
        ] {
            let file = model(dir.path(), "m.yaml", &SMALL.replace("mean\n", settings));
            let got = bootstrap_core(&file, None, None, None).unwrap_err();
            assert_eq!(got.to_string(), format!("Validation error: {error}"));
        }
        // No statistic given is the mean
        let file = model(
            dir.path(),
            "m.yaml",
            &SMALL.replace("  statistic: mean\n", "  percentile_value: 50\n"),
        );
        assert_eq!(
            bootstrap_core(&file, None, None, None)
                .unwrap_err()
                .to_string(),
            "Validation error: percentile_value is only used with statistic: percentile, not mean"
        );
    }

    /// The command line's iterations, seed and confidence levels replace the
    /// model's, in the library and in what the command prints.
    #[test]
    fn the_overrides_replace_the_models_settings() {
        let dir = tempfile::tempdir().unwrap();
        let ok = model(dir.path(), "ok.yaml", SMALL);
        let result = bootstrap_core(&ok, Some(10), Some(9), Some(vec![0.5])).unwrap();
        assert_eq!(result.confidence_intervals.len(), 1);
        assert!((result.confidence_intervals[0].level - 0.5).abs() <= 1e-12);
        let (done, printed) =
            capture(|c| bootstrap(c, &ok, Some(10), Some(9), Some(vec![0.5]), None, true));
        done.unwrap();
        for line in [
            "      Iterations: 10\n",
            "      Confidence levels: [0.5]\n",
            "      Seed: 9\n",
            "🔄 Resampling...\n",
            "      50% CI: [",
            "✅ Bootstrap analysis complete\n",
        ] {
            assert!(printed.out.contains(line), "{line}\n{printed:?}");
        }
        let unseeded = model(dir.path(), "u.yaml", &SMALL.replace("  seed: 1\n", ""));
        let (done, printed) = capture(|c| bootstrap(c, &unseeded, None, None, None, None, false));
        done.unwrap();
        assert!(!printed.out.contains("Seed:"), "{printed:?}");
        assert!(!printed.out.contains("🔄 Resampling..."), "{printed:?}");
        assert!(
            printed.out.contains("      Iterations: 50\n"),
            "{printed:?}"
        );
    }

    mod acquisition_example {
        //! examples/acquisition/premiums.yaml: the median premium of 24 comparable
        //! takeovers is 0.335, and 8 of the 24 paid less than 30%. numpy, 200,000
        //! resamples: standard error 0.0225, 90% interval [0.30, 0.375], 95%
        //! [0.29, 0.38]. Forge's own resampler (seed 11) must agree within
        //! resampling noise: a 30% offer sits at the bottom of the 90% interval.

        use super::super::bootstrap_core;
        use std::path::Path;

        #[test]
        fn a_30_percent_premium_is_at_the_bottom_of_the_range() {
            let r = bootstrap_core(
                Path::new("examples/acquisition/premiums.yaml"),
                None,
                None,
                None,
            )
            .unwrap();
            assert!((r.original_estimate - 0.335).abs() <= 1e-12);
            assert!((r.bootstrap_std_error - 0.0225).abs() <= 0.002);
            for (level, lower, upper) in [(0.90, 0.30, 0.375), (0.95, 0.29, 0.38)] {
                let ci = r
                    .confidence_intervals
                    .iter()
                    .find(|c| (c.level - level).abs() <= 1e-12)
                    .unwrap();
                assert!((ci.lower - lower).abs() <= 0.006, "{level}: {}", ci.lower);
                assert!((ci.upper - upper).abs() <= 0.006, "{level}: {}", ci.upper);
            }
        }
    }

    /// What the command shows of the configuration is in the result, so MCP,
    /// REST and Studio have it too (T1-CLI-FROM-CORES).
    #[test]
    fn the_result_says_what_was_resampled() {
        let result =
            bootstrap_core(Path::new("examples/bootstrap.yaml"), Some(50), None, None).unwrap();
        assert_eq!(result.iterations, 50);
        assert_eq!(result.statistic, crate::bootstrap::BootstrapStatistic::Mean);
        assert_eq!(result.sample_size, 12);
        assert_eq!(result.confidence_levels, [0.9, 0.95, 0.99]);
        assert_eq!(result.seed, Some(42));
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["statistic"], "mean");
        assert_eq!(json["sample_size"], 12);
        let unseeded = bootstrap_core(
            Path::new("examples/bagel/first_month.yaml"),
            Some(50),
            None,
            Some(vec![0.5]),
        )
        .unwrap();
        assert_eq!(unseeded.confidence_levels, [0.5]);
    }

    /// A level is printed as the percentage it is, so no two read alike and
    /// none reads 100%; a figure keeps four digits when it is small, and a
    /// zero has no sign (by hand: the twelve returns' mean, 0.0246.. / 1000)
    #[test]
    fn a_level_and_a_small_figure_are_printed_as_they_are() {
        let dir = tempfile::tempdir().unwrap();
        let ok = model(dir.path(), "ok.yaml", SMALL);
        let levels = Some(vec![0.5, 0.975, 0.995, 0.999]);
        let (done, printed) = capture(|c| bootstrap(c, &ok, None, None, levels, None, false));
        done.unwrap();
        for level in ["50%", "97.5%", "99.5%", "99.9%"] {
            let line = format!("      {level} CI: [");
            assert!(printed.out.contains(&line), "{line}\n{printed:?}");
        }
        let small = model(
            dir.path(),
            "small.yaml",
            "_forge_version: \"5.0.0\"\nbootstrap:\n  iterations: 200\n  statistic: mean\n  \
             seed: 42\n  confidence_levels: [0.95]\n  data: [0.000052, -0.000018, 0.000031, \
             0.000045, -0.000027, 0.000068]\n",
        );
        let (done, printed) = capture(|c| bootstrap(c, &small, None, None, None, None, false));
        done.unwrap();
        // (52 - 18 + 31 + 45 - 27 + 68) / 6 = 151 / 6 = 25.17 millionths
        assert!(
            printed.out.contains("Original statistic: 0.00002517"),
            "{printed:?}"
        );
        assert!(!printed.out.contains("0.0000\n"), "{printed:?}");
        assert!(!printed.out.contains("[0.0000, "), "{printed:?}");
    }

    /// By hand: the bounds of a growth factor near 1 stay apart, an amount has
    /// its thousands separated, and only noise and 0 read 0
    #[test]
    fn a_figure_keeps_its_digits_and_a_zero_no_sign() {
        for (statistic, error, places) in [
            (50.7, 2.0163, 4),
            (0.0292, 0.0068, 4),
            (1.0325, 0.000_369_3, 7),
            (0.000_025, 0.000_013_6, 8),
            (61_500.0, 100.0, 2),
            (1.0, 0.001, 4),
            (0.0005, 0.0, 7),
            (0.0, 0.0, 4),
        ] {
            assert_eq!(decimals(statistic, error), places, "{statistic}");
        }
        for (x, places, statistic, shown) in [
            (1.031_875, 7, 1.0325, "1.0318750"),
            (-0.000_04, 4, 1.0, "-0.00004"),
            (0.000_017_9, 4, 0.03, "0.00002"),
            (-1e-18, 4, 1.0, "0.0000"),
            (1e-12, 4, 1.0, "0.0000"),
            (0.0, 4, 0.0, "0.0000"),
            (-1_234_567.125, 2, 5.0, "-1,234,567.13"),
            (2_458_333_333_333.333_5, 2, 5.0, "2,458,333,333,333.33"),
        ] {
            assert_eq!(figure(x, places, statistic), shown, "{x}");
        }
    }

    /// Blind cases (ADR-090) of a fresh agent on another model, as it wrote
    /// them: its figures are from Python's decimal module
    #[test]
    fn blind_cases_of_a_level() {
        for (level, shown) in [
            ("0.975", "97.5"),
            ("0.95", "95"),
            ("0.999", "99.9"),
            ("0.9999", "99.99"),
            ("0.005", "0.5"),
            ("0.29", "29"),
            ("0.58", "58"),
            ("0.5", "50"),
            ("0.9", "90"),
            ("0.001", "0.1"),
        ] {
            assert_eq!(percent(level.parse().unwrap()), shown);
        }
    }
}
