//! `forge real-options`: what the choice to wait, expand or abandon is worth.

use super::write_result;
use crate::cli::console::outln;
use crate::cli::Console;
use crate::core::precision::money;
use crate::error::{ForgeError, ForgeResult};
use crate::parser;
use crate::real_options::{RealOptionsConfig, RealOptionsEngine};
use colored::Colorize;
use std::path::{Path, PathBuf};

/// The `real_options:` section of the model in `file`.
fn load(file: &Path) -> ForgeResult<RealOptionsConfig> {
    let yaml_content = parser::read_model_text(file)?;

    // The section is read from YAML as it is, whatever else the file holds
    let value: yaml_serde::Value = parser::read_sections(&yaml_content)
        .map_err(|e| ForgeError::Validation(format!("YAML parse error: {e}")))?;

    let Some(ro_value) = value.get("real_options") else {
        return Err(ForgeError::Validation(
            "No 'real_options' section found in YAML".to_string(),
        ));
    };
    yaml_serde::from_value(ro_value.clone())
        .map_err(|e| ForgeError::Validation(format!("real_options config error: {e}")))
}

/// Value real options and return structured results (no printing).
///
/// # Errors
///
/// Returns an error if the file cannot be parsed, no `real_options` section exists,
/// or the analysis fails.
pub fn real_options_core(file: &Path) -> ForgeResult<crate::real_options::OptionsResult> {
    let engine = RealOptionsEngine::new(load(file)?).map_err(ForgeError::Validation)?;
    Ok(engine.analyze())
}

/// Execute the real-options command - value managerial flexibility
///
/// # Errors
///
/// Returns an error if the file cannot be parsed, no `real_options` section exists,
/// the option filter does not match, or the analysis fails.
pub fn real_options(
    c: &mut Console<'_>,
    file: &Path,
    option_filter: Option<&str>,
    compare_npv: bool,
    output_file: Option<PathBuf>,
    verbose: bool,
) -> ForgeResult<()> {
    outln!(c, "{}", "💎 Forge - Real Options Analysis".bold().green());
    outln!(c, "   File: {}", file.display());
    outln!(c);

    let result = real_options_core(file)?;

    // Display config
    outln!(c, "   {}", format!("Analysis: {}", result.name).bold());
    outln!(
        c,
        "      Method: {}",
        format!("{:?}", result.method).bright_blue()
    );
    outln!(
        c,
        "      Underlying value: {}",
        money(result.underlying.current_value)
    );
    outln!(
        c,
        "      Volatility: {:.1}%",
        result.underlying.volatility * 100.0
    );
    outln!(
        c,
        "      Risk-free rate: {:.1}%",
        result.underlying.risk_free_rate * 100.0
    );
    outln!(
        c,
        "      Time horizon: {} {}",
        result.underlying.time_horizon,
        if (result.underlying.time_horizon - 1.0).abs() < f64::EPSILON {
            "year"
        } else {
            "years"
        }
    );
    outln!(c);

    if verbose {
        outln!(c, "{}", "🔄 Valuing options...".cyan());
    }

    // Filter if specific option requested
    if let Some(filter) = option_filter {
        if !result.options.contains_key(filter) {
            return Err(ForgeError::Validation(format!(
                "Option '{}' not found. Available: {:?}",
                filter,
                result.options.keys().collect::<Vec<_>>()
            )));
        }
    }

    // Display results, options in the order the file lists them
    print_real_options_results(c, &result, option_filter, compare_npv);

    // Write output if specified
    if let Some(output_path) = output_file {
        write_result(c, &result, &output_path)?;
    }

    outln!(c, "{}", "✅ Real options analysis complete".bold().green());
    Ok(())
}

/// Print real options analysis results
fn print_real_options_results(
    c: &mut Console<'_>,
    result: &crate::real_options::OptionsResult,
    option_filter: Option<&str>,
    compare_npv: bool,
) {
    outln!(c, "{}", "📊 Real Options Results:".bold().green());
    outln!(c);

    match result.traditional_npv {
        Some(npv) => outln!(
            c,
            "   Traditional NPV (invest now, no flexibility): {}",
            money(npv).yellow()
        ),
        None if compare_npv => outln!(
            c,
            "   Traditional NPV: {}",
            "not given (set traditional_npv in real_options)".yellow()
        ),
        None => {},
    }
    outln!(c);

    outln!(c, "   {}", "Options (each valued on its own):".bold());
    // The options the file lists, each of which has a result
    let shown = result
        .option_order
        .iter()
        .filter(|name| option_filter.is_none_or(|filter| filter == name.as_str()))
        .filter_map(|name| result.options.get(name));
    for opt_result in shown {
        outln!(
            c,
            "      {} ({})",
            opt_result.name.bright_blue(),
            format!("{:?}", opt_result.option_type).dimmed(),
        );
        match opt_result.value_added {
            Some(v) => outln!(
                c,
                "         Adds over the traditional NPV: {}",
                money(v).bold().green()
            ),
            None => outln!(
                c,
                "         Adds over the traditional NPV: needs traditional_npv"
            ),
        }
        match opt_result.project_value {
            Some(pv) => outln!(c, "         Project value with this option: {}", money(pv)),
            None => outln!(
                c,
                "         Project value with this option: needs traditional_npv"
            ),
        }
        outln!(
            c,
            "         Rule of thumb: exercise when {}",
            opt_result.optimal_trigger
        );
    }
    outln!(c);

    if let (Some(best), Some(pv)) = (&result.best_option, result.project_value_with_options) {
        outln!(
            c,
            "   Project value with the best option ({}): {}",
            best.bright_blue(),
            money(pv).bold().green()
        );
    }
    if result.options.len() > 1 {
        outln!(
            c,
            "   {}",
            "Option values overlap, so they are compared, not added.".dimmed()
        );
    }

    outln!(c);
    outln!(
        c,
        "   {}: {}",
        "Decision".bold(),
        result.decision.bright_yellow()
    );
    outln!(
        c,
        "   {}: {}",
        "Recommendation".bold(),
        result.recommendation
    );
    outln!(c);
}

#[cfg(test)]
mod tests {

    mod printed_numbers {
        //! The money `forge real-options` prints
        //! follow `forge report`'s rule (Session Prompt part 1, item 5): two decimals
        //! and thousands separators, four significant digits under 1, and money with
        //! the sign before the `$`. JSON and files keep the raw numbers.

        use crate::cli::forge;

        #[test]
        fn real_options_print_money_with_separators() {
            let text = forge(&["real-options", "examples/bagel/wait_option.yaml"]).printed();
            for expected in [
                "invest now, no flexibility): $60,000.00",
                "Adds over the traditional NPV: $4,604.68",
                "Project value with this option: $64,604.68",
                "Underlying value: $240,000.00",
                "exercise when value > $198,000.00",
                "project value $64,604.68.",
                "worth $4,604.68 more than deciding now",
            ] {
                assert!(text.contains(expected), "{expected}\n{text}");
            }
        }
    }

    mod output_file {
        //! `forge real-options -o results.json` wrote YAML into the JSON file;
        //! the other analyses write JSON for a `.json` path and YAML otherwise.

        use crate::cli::forge;

        #[test]
        fn a_json_path_gets_json_and_any_other_yaml() {
            let dir = tempfile::tempdir().unwrap();
            for (name, json) in [("ro.json", true), ("ro.yaml", false)] {
                let path = dir.path().join(name);
                let printed = forge(&[
                    "real-options",
                    "examples/real-options.yaml",
                    "-o",
                    path.to_str().unwrap(),
                ])
                .printed();
                assert!(printed.contains("Results written to"), "{printed}");
                let text = std::fs::read_to_string(&path).unwrap();
                let value: serde_json::Value = if json {
                    serde_json::from_str(&text).unwrap()
                } else {
                    yaml_serde::from_str(&text).unwrap()
                };
                assert_eq!(value["traditional_npv"], 2_000_000.0, "{name}");
                assert!(value["options"]["Double capacity if demand high"]["value"].is_f64());
            }
        }
    }

    mod horizon {
        //! A horizon of one is `1 year`, not `1 years` (the end-to-end pass of
        //! 2026-11-12).

        use crate::cli::forge;

        #[test]
        fn a_horizon_of_one_is_a_year() {
            let text = forge(&["real-options", "examples/bagel/wait_option.yaml"]).printed();
            assert!(text.contains("Time horizon: 1 year\n"), "{text}");
            let text = forge(&["real-options", "examples/real-options.yaml"]).printed();
            assert!(text.contains("Time horizon: 3 years\n"), "{text}");
        }
    }

    mod acquisition_example {
        //! `examples/acquisition/halo_option.yaml`: Quillon's Halo platform, which a
        //! DCF values at -40. Cox-Ross-Rubinstein, 200 steps, American, written
        //! from the textbook: S=220, sigma=0.45, r=0.04, q=0.05, T=2. Defer (call,
        //! K=260) = 37.62128284340222; abandon (put, K=90) = 3.0696346363395386.

        use crate::cli::real_options_core;
        use std::path::Path;

        #[test]
        fn the_right_to_wait_turns_halo_from_minus_40_to_plus_37() {
            let r = real_options_core(Path::new("examples/acquisition/halo_option.yaml")).unwrap();
            let defer = r.options["Launch Halo within two years, or never"].value;
            let abandon = r.options["Sell Halo's patents if it flops"].value;
            assert!((defer - 37.621_282_843_402_22).abs() <= 1e-9, "{defer}");
            assert!(
                (abandon - 3.069_634_636_339_538_6).abs() <= 1e-9,
                "{abandon}"
            );
            assert_eq!(r.traditional_npv, Some(-40.0));
        }
    }

    mod command {
        //! `forge real-options` end to end: what it refuses, `--verbose`,
        //! `--compare-npv`, `--option` and `-o`.

        use crate::cli::forge;
        use crate::cli::real_options_core;
        use std::path::Path;

        const HEAD: &str = "_forge_version: \"5.1.0\"\nreal_options:\n  name: Probe\n  method: binomial\n  underlying: {current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2}\n  binomial_steps: 50\n";
        const WAIT: &str = "    - {type: defer, name: Wait, max_deferral: 1, exercise_cost: 90}\n";
        const SELL: &str = "    - {type: abandon, name: Sell, salvage_value: 60}\n";

        /// A file in a temporary folder
        fn file(text: &str) -> (tempfile::TempDir, String) {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("m.yaml");
            std::fs::write(&path, text).unwrap();
            let path = path.to_str().unwrap().to_string();
            (dir, path)
        }

        /// The analysis with `npv` as its traditional NPV, and `options` listed
        fn analysis(npv: Option<&str>, options: &[&str]) -> (tempfile::TempDir, String) {
            let npv = npv.map_or(String::new(), |n| format!("  traditional_npv: {n}\n"));
            file(&format!("{HEAD}{npv}  options:\n{}", options.concat()))
        }

        #[test]
        fn a_file_a_section_or_a_config_that_does_not_fit_stops_the_command() {
            let (_a, empty) = file("_forge_version: \"5.1.0\"\nx: 1\n");
            let (_b, unknown_key) = file("_forge_version: \"5.1.0\"\nreal_options: {name: X, bogus: 1, underlying: {current_value: 1, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 1}}\n");
            let (_c, no_options) = file(HEAD);
            let (_e, not_yaml) = file("_forge_version: \"5.1.0\"\nreal_options: [1\n");
            let (_d, bad_volatility) = file(&format!(
                "{}  options:\n{WAIT}",
                HEAD.replace("volatility: 0.3", "volatility: -1")
            ));
            for (path, want) in [
                (
                    "/nonexistent/m.yaml",
                    "IO error: /nonexistent/m.yaml: No such file or directory (os error 2)",
                ),
                (
                    &empty,
                    "Validation error: No 'real_options' section found in YAML",
                ),
                (
                    &unknown_key,
                    "real_options config error: unknown field `bogus`, expected one of `name`, `method`, `underlying`, `options`, `binomial_steps`, `monte_carlo_iterations`, `seed`, `traditional_npv`",
                ),
                (
                    &not_yaml,
                    "YAML parse error: did not find expected ',' or ']' at line 3 column 1",
                ),
                (&no_options, "At least one option must be defined"),
                (&bad_volatility, "Volatility must be between 0 and 200%"),
            ] {
                let ran = forge(&["real-options", path]);
                assert!(!ran.success(), "{path}");
                let text = ran.both();
                assert!(text.contains(want), "{want}\n{text}");
                assert!(!text.contains("Real options analysis complete"), "{text}");
            }
            // The same refusals without printing
            let err = real_options_core(Path::new(&empty))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                "Validation error: No 'real_options' section found in YAML"
            );
            let err = real_options_core(Path::new(&no_options))
                .unwrap_err()
                .to_string();
            assert_eq!(err, "Validation error: At least one option must be defined");
        }

        #[test]
        fn an_option_the_file_does_not_list_is_refused_and_one_that_it_does_is_alone() {
            let (_dir, path) = analysis(Some("5"), &[WAIT, SELL]);
            let ran = forge(&["real-options", &path, "--option", "nope"]);
            assert!(!ran.success());
            let text = ran.both();
            assert!(
                text.contains("Option 'nope' not found. Available: [\"Sell\", \"Wait\"]"),
                "{text}"
            );
            let text = forge(&["real-options", &path, "--option", "Sell"]).printed();
            assert!(text.contains("Sell (Abandon)"), "{text}");
            assert!(!text.contains("Wait (Defer)"), "{text}");
        }

        #[test]
        fn without_a_traditional_npv_the_options_that_need_one_say_so() {
            let (_dir, path) = analysis(None, &[WAIT, SELL]);
            let text = forge(&["real-options", &path]).printed();
            for line in [
                "      Wait (Defer)\n         Adds over the traditional NPV: needs traditional_npv\n         Project value with this option: $19.72\n",
                "      Sell (Abandon)\n         Adds over the traditional NPV: $1.09\n         Project value with this option: needs traditional_npv\n",
            ] {
                assert!(text.contains(line), "{line}\n{text}");
            }
            // Asked for, the missing NPV is a line of its own; otherwise nothing is said
            assert!(!text.contains("Traditional NPV"), "{text}");
            let text = forge(&["real-options", &path, "--compare-npv"]).printed();
            assert!(
                text.contains(
                    "   Traditional NPV: not given (set traditional_npv in real_options)\n"
                ),
                "{text}"
            );
        }

        /// The investigator's case of 2026-12-07 (E-REAL-OPTIONS-COMPOUND-WRONG):
        /// on a 12M project, a compound of `exercise_cost` 10M was printed as
        /// adding 8,851,290.06 and named best, where 3,659,235 bounds any
        /// reading of it, and a switch had nothing to switch to. Those
        /// single-cost forms are refused, saying what to write (ADR-096)
        #[test]
        fn the_old_single_cost_switch_and_compound_are_refused_saying_what_to_add() {
            let head = "_forge_version: \"5.1.0\"\nreal_options:\n  name: Plant\n  method: binomial\n  underlying: {current_value: 12000000, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 3, dividend_yield: 0.02}\n  binomial_steps: 50\n  traditional_npv: 2000000\n  options:\n";
            for (option, want) in [
                (
                    "    - {type: compound, name: Pilot, exercise_cost: 10000000, expansion_factor: 2}\n",
                    "Option 'Pilot': a compound takes no exercise_cost: write its stages: [{cost: 2000000, at: 1}, {cost: 8000000, at: 3}]",
                ),
                (
                    "    - {type: switch, name: Swap, exercise_cost: 1000000}\n",
                    "Option 'Swap': a switch needs switch_to (the other mode: its current_value, volatility, correlation with the underlying, and dividend_yield)",
                ),
                (
                    "    - {type: stage, name: S, exercise_cost: 1}\n",
                    "unknown option type `stage`: expected defer, expand, contract, abandon, switch or compound",
                ),
            ] {
                let (_dir, path) = file(&format!("{head}{WAIT}{option}"));
                let ran = forge(&["real-options", &path]);
                assert!(!ran.success(), "{option}");
                let text = ran.both();
                assert!(text.contains(want), "{text}");
                assert!(!text.contains("ACCEPT"), "{text}");
                assert!(!text.contains("8,851,290"), "{text}");
                assert!(real_options_core(Path::new(&path)).is_err(), "{option}");
            }
        }

        /// The investigator's project with its stages written: a 5M pilot by
        /// year 1, then 5M for the plant by year 3. Under `black_scholes` it is
        /// Geske's value, 2,654,565.61 worked to 30 digits in mpmath (`QuantLib`
        /// 1.44's `AnalyticCompoundOptionEngine`, the investigator's judge,
        /// gives 2,654,566.79 with a coarser bivariate normal); on the tree it may
        /// start early, so it is more, and still under the 3,659,235 of the
        /// right to build for 10M at any time (`QuantLib`'s CRR of 2,000 steps)
        #[test]
        fn the_investigators_plant_in_two_stages_is_valued_by_both_methods() {
            let file_of = |method: &str| {
                file(&format!(
                    "_forge_version: \"5.1.0\"\nreal_options:\n  name: Plant\n  method: {method}\n  underlying: {{current_value: 12000000, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 3, dividend_yield: 0.02}}\n  binomial_steps: 200\n  traditional_npv: 2000000\n  options:\n    - type: compound\n      name: Pilot\n      stages: [{{cost: 5000000, at: 1}}, {{cost: 5000000, at: 3}}]\n"
                ))
            };
            let (_dir, path) = file_of("black_scholes");
            let geske = real_options_core(Path::new(&path)).unwrap();
            let pilot = &geske.options["Pilot"];
            assert!((pilot.value - 2_654_565.61).abs() < 0.01, "{}", pilot.value);
            assert_eq!(pilot.project_value, Some(pilot.value));
            assert!((pilot.value_added.unwrap() - (pilot.value - 2e6)).abs() < 1e-9);
            let text = forge(&["real-options", &path]).printed();
            assert!(text.contains("Pilot (Compound)"), "{text}");
            assert!(text.contains("$2,654,565.61"), "{text}");
            assert!(
                text.contains("value > $10,000,000.00 (the stages' costs)"),
                "{text}"
            );
            let (_dir, path) = file_of("binomial");
            let tree = real_options_core(Path::new(&path)).unwrap().options["Pilot"].value;
            assert!(tree > 2_654_565.61 && tree < 3_659_235.0, "{tree}");
        }

        #[test]
        fn verbose_says_when_it_values_the_options() {
            let (_dir, path) = analysis(Some("5"), &[WAIT]);
            let text = forge(&["real-options", &path, "--verbose"]).printed();
            assert!(
                text.contains("\n🔄 Valuing options...\n📊 Real Options Results:\n"),
                "{text}"
            );
            assert!(!forge(&["real-options", &path])
                .printed()
                .contains("Valuing"));
        }

        #[test]
        fn the_result_goes_to_a_file_or_the_command_says_why_it_could_not() {
            let (dir, path) = analysis(Some("5"), &[WAIT]);
            let out = dir.path().join("o.json");
            let text = forge(&["real-options", &path, "-o", out.to_str().unwrap()]).printed();
            assert!(
                text.contains(&format!("💾 Results written to {}\n", out.display())),
                "{text}"
            );
            let ran = forge(&["real-options", &path, "-o", "/nonexistent/o.json"]);
            assert!(!ran.success());
            let text = ran.both();
            assert!(
                text.contains("Error: IO error: No such file or directory (os error 2)"),
                "{text}"
            );
            assert!(!text.contains("Results written"), "{text}");
        }
    }

    mod blind_cases {
        //! Blind cases of ADR-096 (2026-12-17), written by a fresh agent on
        //! another model from the roadmap item, the ADR and `--help` alone,
        //! never the code, and put here as it wrote them (ADR-090). Its
        //! figures: Geske's formula and Margrabe's in mpmath (30 to 40
        //! digits), the Black-Scholes call in mpmath, `QuantLib` 1.44.1
        //! (`Fd2dBlackScholesVanillaEngine` on a spread option), and trees
        //! of its own written from the ADR (CRR for a compound; Rubinstein's
        //! two-value tree for a switch), each named on its case.

        use crate::cli::real_options_core;
        use std::path::Path;

        /// How near the figure must be
        enum Within {
            Dollars(f64),
            Share(f64),
        }

        /// The value of the one option of a `real_options:` section
        fn value(section: &str) -> f64 {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("m.yaml");
            std::fs::write(&path, format!("_forge_version: \"5.1.0\"\n{section}")).unwrap();
            let result = real_options_core(&path);
            assert!(result.is_ok(), "{result:?}\n{section}");
            result.unwrap().options.values().next().unwrap().value
        }

        /// What refusing the section says
        fn refusal(section: &str) -> String {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("m.yaml");
            std::fs::write(&path, format!("_forge_version: \"5.1.0\"\n{section}")).unwrap();
            real_options_core(Path::new(&path))
                .map_or_else(|e| e.to_string(), |r| format!("valued: {:?}", r.options))
        }

        fn check(name: &str, section: &str, want: f64, within: &Within) {
            let got = value(section);
            let near = match within {
                Within::Dollars(d) => (got - want).abs() <= *d,
                Within::Share(s) => (got - want).abs() <= s * want.abs(),
            };
            assert!(near, "{name}: {got} against {want}");
        }

        const PLANT: &str = "underlying: {current_value: 12000000, volatility: 0.30, risk_free_rate: 0.05, time_horizon: 3}";

        fn section(method: &str, steps: &str, underlying: &str, option: &str) -> String {
            format!("real_options:\n  name: \"case\"\n  method: {method}\n{steps}  {underlying}\n  options:\n{option}")
        }

        /// V1 to V5: compounds of two stages
        #[test]
        fn compounds_of_two_stages() {
            let pilot = "    - type: compound\n      name: \"Pilot, then plant\"\n      stages: [{cost: 2000000, at: 1}, {cost: 8000000, at: 3}]\n";
            let s300 = "  binomial_steps: 300\n";
            // V1: Geske, mpmath 30 digits; QuantLib 3,624,007.64
            check(
                "V1",
                &section("black_scholes", "", PLANT, pilot),
                3_624_010.66,
                &Within::Dollars(5.0),
            );
            // V1b: the last stage's date counts, not time_horizon
            let horizon_5 = PLANT.replace("time_horizon: 3", "time_horizon: 5");
            check(
                "V1b",
                &section("black_scholes", "", &horizon_5, pilot),
                3_624_010.66,
                &Within::Dollars(5.0),
            );
            // V2: with no yield the tree converges to Geske (mpmath)
            check(
                "V2",
                &section("binomial", s300, PLANT, pilot),
                3_624_010.66,
                &Within::Share(5e-4),
            );
            // V3: a free pilot is the call (S 12M, K 8M, 3 years), mpmath
            let free_pilot = "    - type: compound\n      name: \"Free pilot\"\n      stages: [{cost: 0, at: 1}, {cost: 8000000, at: 3}]\n";
            check(
                "V3",
                &section("black_scholes", "", PLANT, free_pilot),
                5_451_363.86,
                &Within::Dollars(5.0),
            );
            check(
                "V3 tree",
                &section("binomial", s300, PLANT, free_pilot),
                5_451_363.86,
                &Within::Share(5e-4),
            );
            // V4: a free plant is the call (K 2M, 1 year), mpmath
            let free_plant = "    - type: compound\n      name: \"Free plant\"\n      stages: [{cost: 2000000, at: 1}, {cost: 0, at: 3}]\n";
            check(
                "V4",
                &section("black_scholes", "", PLANT, free_plant),
                10_097_541.15,
                &Within::Dollars(5.0),
            );
            check(
                "V4 tree",
                &section("binomial", s300, PLANT, free_plant),
                10_097_541.15,
                &Within::Share(1e-4),
            );
            // V5: decided now, the call (K 8M, 3 years) less 1M, by hand
            let now = "    - type: compound\n      name: \"Decide now\"\n      stages: [{cost: 1000000, at: 0}, {cost: 8000000, at: 3}]\n";
            check(
                "V5",
                &section("black_scholes", "", PLANT, now),
                4_451_363.86,
                &Within::Dollars(5.0),
            );
            check(
                "V5 tree",
                &section("binomial", s300, PLANT, now),
                4_451_363.86,
                &Within::Share(5e-4),
            );
        }

        /// V6 to V9: compounds of three stages, with a yield, and at scale
        #[test]
        fn compounds_of_more_stages_a_yield_and_scale() {
            let pilot = "    - type: compound\n      name: \"Pilot, then plant\"\n      stages: [{cost: 2000000, at: 1}, {cost: 8000000, at: 3}]\n";
            let s300 = "  binomial_steps: 300\n";
            // V6: a free stage between changes nothing with no yield (Geske)
            for stages in [
                "[{cost: 2000000, at: 1}, {cost: 0, at: 2}, {cost: 8000000, at: 3}]",
                "[{cost: 0, at: 0.5}, {cost: 2000000, at: 1}, {cost: 8000000, at: 3}]",
            ] {
                let option = format!("    - type: compound\n      name: \"Three stages, middle free\"\n      stages: {stages}\n");
                check(
                    "V6",
                    &section("binomial", s300, PLANT, &option),
                    3_624_010.66,
                    &Within::Share(5e-4),
                );
            }
            // V7: three stages, the agent's own tree (about 2,134,500), below
            // the two two-stage compounds that drop a stage (Geske, mpmath)
            let three = "    - type: compound\n      name: \"Three stages\"\n      stages: [{cost: 1000000, at: 0.5}, {cost: 3000000, at: 1.5}, {cost: 8000000, at: 3}]\n";
            let v7 = value(&section("binomial", s300, PLANT, three));
            assert!((v7 - 2_134_500.0).abs() <= 0.003 * 2_134_500.0, "V7: {v7}");
            assert!(v7 < 3_063_916.12_f64.min(4_476_364.06), "V7: {v7}");
            // V8: with a yield a stage may start early: the agent's own tree,
            // and at least Geske's European value (mpmath 2,499,516.58)
            let yielding = "underlying: {current_value: 12000000, volatility: 0.30, risk_free_rate: 0.05, dividend_yield: 0.04, time_horizon: 3}";
            let v8 = value(&section("binomial", s300, yielding, pilot));
            assert!(
                (v8 - 2_682_782.58).abs() <= 0.002 * 2_682_782.58,
                "V8: {v8}"
            );
            assert!(v8 >= 2_499_516.58, "V8: {v8}");
            // V9: Geske is linear in scale (mpmath)
            let large = section(
                "black_scholes",
                "",
                "underlying: {current_value: 12000000000000, volatility: 0.30, risk_free_rate: 0.05, time_horizon: 3}",
                "    - type: compound\n      name: \"Large\"\n      stages: [{cost: 2000000000000, at: 1}, {cost: 8000000000000, at: 3}]\n",
            );
            check(
                "V9 large",
                &large,
                3_624_010_655_336.78,
                &Within::Share(1e-6),
            );
            let small = section(
                "black_scholes",
                "",
                "underlying: {current_value: 0.012, volatility: 0.30, risk_free_rate: 0.05, time_horizon: 3}",
                "    - type: compound\n      name: \"Small\"\n      stages: [{cost: 0.002, at: 1}, {cost: 0.008, at: 3}]\n",
            );
            check("V9 small", &small, 0.003_624_010_655, &Within::Share(1e-6));
        }

        /// V10 to V16: switches
        #[test]
        fn switches() {
            let ten = "underlying: {current_value: 10000000, volatility: 0.30, risk_free_rate: 0.05, dividend_yield: 0.02, time_horizon: 2}";
            let plain = "underlying: {current_value: 10000000, volatility: 0.30, risk_free_rate: 0.05, time_horizon: 2}";
            let gas = "    - type: switch\n      name: \"Run on gas\"\n      switch_to: {current_value: 11000000, volatility: 0.25, correlation: 0.6, dividend_yield: 0.03}\n      exercise_cost: 0\n";
            // V10: Margrabe by hand in mpmath, with both yields
            check(
                "V10",
                &section("black_scholes", "", ten, gas),
                1_807_940.16,
                &Within::Dollars(1.0),
            );
            // V11: a certain ratio, max(11M e^-0.08 - 10M e^-0.02, 0), by hand
            let same_risk = "    - type: switch\n      name: \"Same risk\"\n      switch_to: {current_value: 11000000, volatility: 0.30, correlation: 1, dividend_yield: 0.04}\n      exercise_cost: 0\n";
            let ten_q1 = ten.replace("dividend_yield: 0.02", "dividend_yield: 0.01");
            check(
                "V11",
                &section("black_scholes", "", &ten_q1, same_risk),
                352_293.08,
                &Within::Dollars(1.0),
            );
            // V11 on the tree, no yields: V2 is always 1.1 V1, so 1,000,000
            let same_no_yield = "    - type: switch\n      name: \"Same risk\"\n      switch_to: {current_value: 11000000, volatility: 0.30, correlation: 1}\n      exercise_cost: 0\n";
            check(
                "V11 tree",
                &section("binomial", "  binomial_steps: 100\n", plain, same_no_yield),
                1_000_000.0,
                &Within::Dollars(1.0),
            );
            // V12: correlation -1, Margrabe at a volatility of 0.55 (mpmath)
            let opposite = "    - type: switch\n      name: \"Opposite\"\n      switch_to: {current_value: 11000000, volatility: 0.25, correlation: -1, dividend_yield: 0.03}\n      exercise_cost: 0\n";
            check(
                "V12",
                &section("black_scholes", "", ten, opposite),
                3_410_818.29,
                &Within::Dollars(1.0),
            );
            let opposite_no_yield = "    - type: switch\n      name: \"Opposite\"\n      switch_to: {current_value: 11000000, volatility: 0.25, correlation: -1}\n      exercise_cost: 0\n";
            check(
                "V12 tree",
                &section(
                    "binomial",
                    "  binomial_steps: 200\n",
                    plain,
                    opposite_no_yield,
                ),
                3_700_520.93,
                &Within::Share(1e-3),
            );
            // V13: a switch that never pays is worth nothing (ADR-096)
            let hopeless = "    - type: switch\n      name: \"Hopeless\"\n      switch_to: {current_value: 1000, volatility: 0.25, correlation: 0.6}\n      exercise_cost: 0\n";
            check(
                "V13",
                &section("binomial", "  binomial_steps: 100\n", plain, hopeless),
                0.0,
                &Within::Dollars(0.01),
            );
            check(
                "V13 bs",
                &section("black_scholes", "", plain, hopeless),
                0.0,
                &Within::Dollars(0.01),
            );
            // V14: free both ways with no yields is Margrabe's (mpmath; and
            // QuantLib's European spread by finite differences)
            let both_free = "    - type: switch\n      name: \"Free both ways\"\n      switch_to: {current_value: 11000000, volatility: 0.25, correlation: 0.6}\n      exercise_cost: 0\n      switch_back_cost: 0\n";
            check(
                "V14",
                &section("binomial", "  binomial_steps: 200\n", plain, both_free),
                2_025_931.28,
                &Within::Share(1e-3),
            );
            // V15: once, at a cost, with yields: QuantLib 1.44.1's American
            // spread option (Fd2dBlackScholesVanillaEngine, 400 grid)
            let once = "    - type: switch\n      name: \"Run on gas, once\"\n      switch_to: {current_value: 11000000, volatility: 0.25, correlation: 0.6, dividend_yield: 0.03}\n      exercise_cost: 500000\n";
            check(
                "V15",
                &section("binomial", "  binomial_steps: 200\n", ten, once),
                1_583_300.0,
                &Within::Share(1.5e-3),
            );
            check(
                "V15 400",
                &section("binomial", "  binomial_steps: 400\n", ten, once),
                1_583_300.0,
                &Within::Share(8e-4),
            );
        }

        /// V16: back and forth, the agent's own Rubinstein tree; once and for
        /// all, `QuantLib`'s American spread option (844,273)
        #[test]
        fn a_switch_back_and_forth() {
            let plain = "underlying: {current_value: 10000000, volatility: 0.30, risk_free_rate: 0.05, time_horizon: 2}";
            let steps = "  binomial_steps: 200\n";
            let capture = |back: &str| {
                format!("    - type: switch\n      name: \"Dividend capture\"\n      switch_to: {{current_value: 10000000, volatility: 0.25, correlation: 0.6, dividend_yield: 0.06}}\n      exercise_cost: 300000\n{back}")
            };
            let both = value(&section(
                "binomial",
                steps,
                plain,
                &capture("      switch_back_cost: 200000\n"),
            ));
            assert!(
                (both - 1_556_252.0).abs() <= 0.005 * 1_556_252.0,
                "V16: {both}"
            );
            let once = value(&section("binomial", steps, plain, &capture("")));
            assert!(
                (once - 843_650.0).abs() <= 0.001 * 843_650.0,
                "V16 once: {once}"
            );
            assert!(both > 1.5 * once, "V16: {both} {once}");
            let never_back = value(&section(
                "binomial",
                steps,
                plain,
                &capture("      switch_back_cost: 1000000000000\n"),
            ));
            assert!(
                (never_back - 843_650.0).abs() <= 0.001 * 843_650.0,
                "V16 never back: {never_back}"
            );
            // With no yields at all, back and forth is once and for all
            // (QuantLib American 1,750,149; the agent's tree 1,749,327)
            let no_yield = |back: &str| {
                format!("    - type: switch\n      name: \"No yields\"\n      switch_to: {{current_value: 11000000, volatility: 0.25, correlation: 0.6}}\n      exercise_cost: 500000\n{back}")
            };
            let a = value(&section(
                "binomial",
                steps,
                plain,
                &no_yield("      switch_back_cost: 300000\n"),
            ));
            let b = value(&section("binomial", steps, plain, &no_yield("")));
            assert!((a - b).abs() < 1.0, "{a} {b}");
            assert!((b - 1_749_327.0).abs() <= 0.002 * 1_749_327.0, "{b}");
        }

        /// R-A to R-D: refusals, each naming the words the agent listed
        #[test]
        fn refusals() {
            let tree = |option: &str| section("binomial", "", PLANT, option);
            let compound = |stages: &str| {
                tree(&format!(
                    "    - type: compound\n      name: \"Pilot\"\n      stages: {stages}\n"
                ))
            };
            let cases: Vec<(String, &[&str])> = vec![
                (tree("    - type: compound\n      name: \"Pilot\"\n      exercise_cost: 8000000\n      expansion_factor: 1.5\n"), &["stages", "Pilot"]),
                (compound("[{cost: 2000000, at: 1}]"), &["two", "or more", "stages"]),
                (compound("[{cost: 2000000, at: 1}, {cost: 8000000, at: 1}]"), &["at", "strictly"]),
                (compound("[{cost: 2000000, at: 1}, {cost: 8000000, at: 4}]"), &["time_horizon", "at"]),
                (compound("[{cost: -1, at: 1}, {cost: 8000000, at: 3}]"), &["cost", "Pilot"]),
                (tree("    - type: defer\n      name: \"Wait\"\n      max_deferral: 1\n      exercise_cost: 1\n      stages: [{cost: 1, at: 1}, {cost: 1, at: 2}]\n"), &["stages", "Wait"]),
                (tree("    - type: expand\n      name: \"Grow\"\n      exercise_cost: 1\n      stages: [{cost: 1, at: 1}, {cost: 1, at: 2}]\n"), &["stages", "Grow"]),
                (format!("{}  monte_carlo_iterations: 10\n", compound("[{cost: 2000000, at: 1}, {cost: 8000000, at: 3}]")), &["monte_carlo_iterations"]),
                (section("black_scholes", "", PLANT, "    - type: compound\n      name: \"Pilot\"\n      stages: [{cost: 1000000, at: 0.5}, {cost: 3000000, at: 1.5}, {cost: 8000000, at: 3}]\n"), &["binomial", "Pilot", "stages"]),
            ];
            let switch = |method: &str, steps: &str, mode: &str, rest: &str| {
                section(
                    method,
                    steps,
                    PLANT,
                    &format!("    - type: switch\n      name: \"Gas\"\n{mode}{rest}"),
                )
            };
            let mode =
                "      switch_to: {current_value: 11000000, volatility: 0.25, correlation: 0.6}\n";
            let mut cases = cases;
            cases.extend([
                (switch("black_scholes", "", mode, "      exercise_cost: 100000\n"), &["binomial", "Gas"][..]),
                (switch("black_scholes", "", mode, "      exercise_cost: 0\n      switch_back_cost: 0\n"), &["binomial", "switch_back_cost"][..]),
                (switch("binomial", "", "      switch_to: {current_value: 11000000, volatility: 0.25, correlation: 1.2}\n", "      exercise_cost: 0\n"), &["correlation"][..]),
                (switch("binomial", "", "      switch_to: {current_value: 11000000, volatility: 0.25, correlation: -1.01}\n", "      exercise_cost: 0\n"), &["correlation"][..]),
                (switch("binomial", "", "      switch_to: {current_value: 11000000, volatility: 0, correlation: 0.6}\n", "      exercise_cost: 0\n"), &["volatility"][..]),
                (switch("binomial", "", "      switch_to: {current_value: 11000000, volatility: 2.5, correlation: 0.6}\n", "      exercise_cost: 0\n"), &["volatility"][..]),
                (switch("binomial", "", "      switch_to: {current_value: 0, volatility: 0.25, correlation: 0.6}\n", "      exercise_cost: 0\n"), &["current_value"][..]),
                (switch("binomial", "", "", "      exercise_cost: 0\n"), &["switch_to"][..]),
                (switch("binomial", "  binomial_steps: 1001\n", mode, "      exercise_cost: 0\n"), &["binomial_steps", "1,000"][..]),
                (tree("    - type: expand\n      name: \"Grow\"\n      exercise_cost: 1\n      switch_back_cost: 1\n"), &["switch_back_cost"][..]),
                (tree(&format!("    - type: expand\n      name: \"Grow\"\n      exercise_cost: 1\n{mode}")), &["switch_to"][..]),
                (switch("binomial", "", mode, "      exercise_cost: -1\n"), &["exercise_cost"][..]),
            ]);
            for (section, words) in &cases {
                let said = refusal(section);
                for word in *words {
                    assert!(said.contains(word), "{word} not in {said}\n{section}");
                }
                assert!(!said.starts_with("valued"), "{said}\n{section}");
            }
            // The edges that are valued: a free switch under black_scholes
            // (V10), and a volatility of 2
            assert!(refusal(&switch(
                "black_scholes",
                "",
                mode,
                "      exercise_cost: 0\n"
            ))
            .starts_with("valued"));
            let two = mode.replace("volatility: 0.25", "volatility: 2.0");
            assert!(
                refusal(&switch("binomial", "", &two, "      exercise_cost: 0\n"))
                    .starts_with("valued")
            );
        }
    }

    /// The method and the file's order of the options are in the result
    /// (T1-CLI-FROM-CORES).
    #[test]
    fn the_result_has_the_method_and_the_order_of_the_file() {
        let result =
            super::real_options_core(std::path::Path::new("examples/real-options.yaml")).unwrap();
        assert_eq!(
            result.method,
            crate::real_options::ValuationMethod::Binomial
        );
        assert_eq!(
            result.option_order,
            [
                "Wait up to 2 years before building",
                "Double capacity if demand high",
                "Sell assets for salvage value"
            ]
        );
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["method"], "binomial");
    }

    /// examples/plant-options.yaml: a staged plant and a switch of fuel,
    /// each figure from trees written outside Forge in Python (numpy), from
    /// ADR-096's rules (200 steps over each tree's last date):
    /// ```python
    /// # compound: CRR, u = exp(.35 sqrt(dt)), p = (exp((r - q) dt) - d) / (u - d);
    /// # backwards, last stage first: v = max(wait, next stage's v - cost)
    /// # while the step is at or before the stage's date, else 0
    /// compound([(3e6, 1), (35e6, 4)])            # 9609327.966619287
    /// # switch: Rubinstein's four branches of 1/4; log drift (r - q) dt less
    /// # log cosh of each move; each mode pays (1 - exp(-q dt)) of its value
    /// # a step; here = max(c1, c2 - 2M), there = max(c2, c1 - back)
    /// switch(38e6, .40, .5, .035, 2e6, 1.5e6)    # 8715034.099909738
    /// switch(38e6, .40, .5, .035, 2e6, None)     # 8556345.158005916
    /// ```
    /// `QuantLib` 1.44 agrees: the once-and-for-all switch, an American
    /// spread call max(gas - coal - 2M, 0) by `Fd2dBlackScholesVanillaEngine`
    /// (400 by 400 by 400), is 8,558,718.77; the stages each started exactly
    /// at their dates (Geske, `AnalyticCompoundOptionEngine`) are worth
    /// 9,258,425.09, below the tree's, where the pilot and the plant may
    /// start early.
    #[test]
    fn the_plant_example_is_pythons_trees_to_the_cent() {
        let result =
            super::real_options_core(std::path::Path::new("examples/plant-options.yaml")).unwrap();
        let cent = |name: &str, project: f64, added: f64| {
            let option = &result.options[name];
            let (p, a) = (option.project_value.unwrap(), option.value_added.unwrap());
            assert!((p - project).abs() < 0.01, "{name}: {p}");
            assert!((a - added).abs() < 0.01, "{name}: {a}");
        };
        // The compound is the project bought in stages: it adds its value
        // less the traditional NPV of 2M
        cent(
            "Pilot by year 1, then the plant by year 4",
            9_609_327.97,
            7_609_327.97,
        );
        // A switch is held on top of the project: 2M plus its value
        cent(
            "Convert to gas, and back if coal pays again",
            10_715_034.10,
            8_715_034.10,
        );
        cent(
            "Convert to gas once and for all",
            10_556_345.16,
            8_556_345.16,
        );
        let once = result.options["Convert to gas once and for all"]
            .value_added
            .unwrap();
        assert!((once - 8_558_718.77).abs() / 8_558_718.77 < 1e-3, "{once}");
        assert_eq!(
            result.best_option.as_deref(),
            Some("Convert to gas, and back if coal pays again")
        );
    }
}
