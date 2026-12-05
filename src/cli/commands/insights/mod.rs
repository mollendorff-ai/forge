//! `forge insights`: what is surprising in a model, each finding with the
//! command that shows it (ADR-082).
//!
//! The checks run the cores the other commands run: a break-even is found by
//! `forge break-even`'s bisection, a mean by `forge simulate`, an
//! equilibrium by `forge game`. Each finding's command is that command, so
//! running it shows the finding. What is never reported matters as much as
//! what is: a plain slope, a break-even more than 10% away, a mean within
//! sampling of the plan, a game with one equilibrium no cell beats.
//!
//! Built so far (ADR-082, "What is built, in order", steps 1 and 2): the
//! five checks, near break-even, near a turning point, the mean is not the
//! plan, a driver's sign is borrowed, and a game's equilibrium.

mod borrowed;
mod break_even;
mod equilibrium;
mod folder;
mod mean;
mod print;
mod sweep;
mod turning;

pub use print::insights;
#[cfg(feature = "cli")]
pub use print::InsightsArgs;

use crate::error::ForgeResult;
use crate::parser;
use crate::types::ParsedModel;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

/// How far an input moves, as a share of its plan figure, for its
/// break-even to count as near (ADR-082, check 1).
pub const BREAK_EVEN_BAND: f64 = 0.1;
/// How far the simulated mean must be from the plan's figure, as a share of
/// it, unless the two are on either side of 0 (check 3).
pub const MEAN_GAP: f64 = 0.1;
/// How many standard errors of the mean a gap must be, so that sampling
/// alone cannot give it (check 3, for an output and for an input).
pub const STANDARD_ERRORS: f64 = 3.0;
/// How near the plan a turning point must be, as a share of the swept width
/// (check 2).
pub const TURNING_POINT_NEAR: f64 = 0.25;
/// The points of a sweep, evenly spaced; the plan is added to them.
pub const SWEEP_POINTS: usize = 21;
/// How far an input with no range written is swept on each side of its plan
/// figure, as a share of it: half to one and a half times.
pub const SWEEP_SHARE: f64 = 0.5;
/// The calculations one file may take; what is left is listed as not
/// checked (decision 7).
pub const CALCULATIONS: usize = 5_000;
/// The findings printed for each file without `--all` (decision 5).
pub const PRINTED: usize = 10;
/// The seed of a simulation whose model gives none, so that the answer is
/// the same each time; the command then carries `--seed`.
pub const SEED: u64 = 1;

/// The thresholds a finding is reported past, given in every answer so a
/// reader can see why one was or was not reported.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Thresholds {
    pub break_even_band: f64,
    pub turning_point_near: f64,
    pub sweep_points: usize,
    pub sweep_share: f64,
    pub mean_gap: f64,
    pub standard_errors: f64,
    pub calculations: usize,
    pub printed: usize,
}

const THRESHOLDS: Thresholds = Thresholds {
    break_even_band: BREAK_EVEN_BAND,
    turning_point_near: TURNING_POINT_NEAR,
    sweep_points: SWEEP_POINTS,
    sweep_share: SWEEP_SHARE,
    mean_gap: MEAN_GAP,
    standard_errors: STANDARD_ERRORS,
    calculations: CALCULATIONS,
    printed: PRINTED,
};

/// One finding: which check, on what, the figures, a sentence that says it
/// with the numbers, and the command that shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Finding {
    /// `near_break_even`, `near_turning_point`, `mean_is_not_plan`,
    /// `borrowed_sign` or `game_equilibrium`
    pub check: &'static str,
    /// The output (a result, or a game's name)
    pub output: String,
    /// Other outputs that give the same finding, merged into this one
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    /// The input the finding is about, when it is one: the nearest
    /// break-even's, the swept one, the driver
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
    /// The output's figure at plan, or the equilibrium's first payoff
    pub plan: f64,
    pub figures: Figures,
    /// One sentence in plain words, with the numbers
    pub says: String,
    /// A command the reader can run as printed, which shows the finding
    pub command: String,
    /// The order within a check: the larger, the earlier
    #[serde(skip)]
    weight: f64,
}

impl Finding {
    /// The position of the finding's check in ADR-082's order, which is
    /// roughly how much each changes a decision, and of its kind within it.
    fn rank(&self) -> (usize, usize) {
        match &self.figures {
            Figures::BreakEven(_) => (1, 0),
            Figures::Turning(_) => (2, 0),
            Figures::Mean(_) => (3, 0),
            Figures::Borrowed(_) => (4, 0),
            Figures::Game(game) => (5, game.order()),
        }
    }
}

/// The figures of a finding, by check.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Figures {
    BreakEven(break_even::Figures),
    Turning(turning::Figures),
    Mean(mean::Figures),
    Borrowed(borrowed::Figures),
    Game(equilibrium::Figures),
}

/// What was looked at in a file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Checked {
    /// The inputs moved, each once
    pub inputs: usize,
    /// The outputs and games checked
    pub outputs: usize,
    /// The model's calculations, the simulation's apart
    pub calculations: usize,
    /// The simulated runs
    pub runs: usize,
}

/// Something the checks could not look at, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotChecked {
    pub name: String,
    pub why: String,
}

/// What `forge insights` found in one model file.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Insights {
    pub file: String,
    /// Every finding, ranked: by check, then by the size of its gap
    pub findings: Vec<Finding>,
    pub checked: Checked,
    pub not_checked: Vec<NotChecked>,
    pub thresholds: Thresholds,
}

/// The answer for a file, or for each model of a folder.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Answer {
    File(Insights),
    Folder(Vec<Insights>),
}

impl Answer {
    /// Each file's insights, in order.
    #[must_use]
    pub fn files(&self) -> &[Insights] {
        match self {
            Self::File(one) => std::slice::from_ref(one),
            Self::Folder(all) => all,
        }
    }
}

/// Run the checks on a model, or on each model of a folder.
///
/// A folder's models are the files that no other file of it includes, or
/// that name outputs of their own (a tornado, a simulation's outputs, a
/// game). Nothing is written.
///
/// # Errors
///
/// Returns an error if the file cannot be read or parsed, or the folder
/// cannot be listed. In a folder, a file that cannot be read is listed as
/// not checked instead.
pub fn insights_core(path: &Path) -> ForgeResult<Answer> {
    if path.is_dir() {
        return folder::models(path).map(|files| {
            Answer::Folder(
                files
                    .into_iter()
                    .map(|(file, model)| {
                        model.map_or_else(
                            |e| unreadable(&file, &e.to_string()),
                            |model| file_insights(&file, model),
                        )
                    })
                    .collect(),
            )
        });
    }
    let model = parser::parse_model(path)?;
    Ok(Answer::File(file_insights(path, model)))
}

/// A file of a folder that could not be read: no finding, and why.
fn unreadable(file: &Path, why: &str) -> Insights {
    Insights {
        file: file.display().to_string(),
        findings: Vec::new(),
        checked: Checked::default(),
        not_checked: vec![NotChecked {
            name: file.display().to_string(),
            why: why.to_string(),
        }],
        thresholds: THRESHOLDS,
    }
}

/// What the checks share for one file: the file, whether it is uncertain
/// (its commands then carry `--plan`), the ranges it writes, and the tally.
struct Run<'a> {
    file: &'a Path,
    uncertain: bool,
    ranges: BTreeMap<String, sweep::Range>,
    calculations: usize,
    runs: usize,
    inputs: Vec<String>,
    outputs: Vec<String>,
    not_checked: Vec<NotChecked>,
}

impl<'a> Run<'a> {
    const fn new(file: &'a Path) -> Self {
        Self {
            file,
            uncertain: false,
            ranges: BTreeMap::new(),
            calculations: 0,
            runs: 0,
            inputs: Vec::new(),
            outputs: Vec::new(),
            not_checked: Vec::new(),
        }
    }

    /// The plan figure of `input`, which a check is about to move `to` (for a
    /// break-even, for a turning point); `None`, and listed, for a date or
    /// once the calculations are spent.
    fn input(&mut self, model: &ParsedModel, input: &str, to: &str) -> Option<f64> {
        // Every input an output reads is a scalar of the model or of a file
        // it includes, with a value at plan
        let (is_date, plan) = crate::cli::commands::scalar(model, input)
            .map_or((false, 0.0), |s| (s.is_date, s.value.unwrap_or_default()));
        if is_date {
            self.skip(input, "is a date, and dates are not varied".to_string());
            return None;
        }
        if self.spent() {
            self.skip(
                input,
                format!("was not moved {to}: the {CALCULATIONS} calculations were spent"),
            );
            return None;
        }
        Some(plan)
    }

    /// Note that `input` was moved, once.
    fn moved(&mut self, input: &str) {
        if !self.inputs.iter().any(|i| i == input) {
            self.inputs.push(input.to_string());
        }
    }

    /// Note that `name` was not checked, and why, once.
    fn skip(&mut self, name: &str, why: String) {
        if !self
            .not_checked
            .iter()
            .any(|n| n.name == name && n.why == why)
        {
            self.not_checked.push(NotChecked {
                name: name.to_string(),
                why,
            });
        }
    }

    /// Note that `name` was checked as an output, once.
    fn output(&mut self, name: &str) {
        if !self.outputs.iter().any(|o| o == name) {
            self.outputs.push(name.to_string());
        }
    }

    /// Whether the calculations are spent.
    const fn spent(&self) -> bool {
        self.calculations >= CALCULATIONS
    }

    /// The file as a command names it.
    fn file(&self) -> String {
        word(&self.file.display().to_string())
    }
}

/// Every check on the model of `file`.
fn file_insights(file: &Path, mut model: ParsedModel) -> Insights {
    let mut run = Run::new(file);
    let text = parser::read_model_text(file).unwrap_or_default();
    let yaml: yaml_serde::Value = parser::read_sections(&text).unwrap_or_default();
    run.ranges = sweep::written(&yaml, &model);
    let mut findings = Vec::new();
    match super::plan::set_at_plan(&mut model) {
        Ok(at_plan) => {
            run.uncertain = !at_plan.is_empty();
            let outputs = outputs(&yaml, &model, &mut run);
            findings.extend(break_even::check(&model, &outputs, &mut run));
            findings.extend(turning::check(&model, &outputs, &mut run));
        },
        Err(e) => run.skip("the plan", e.to_string()),
    }
    if model.analyses.iter().any(|a| a == "monte_carlo") {
        let (means, simulated) = mean::check(&mut run);
        findings.extend(means);
        findings.extend(
            simulated
                .iter()
                .flat_map(|s| borrowed::check(&model, s, &mut run)),
        );
    }
    if !model.games.is_empty() {
        findings.extend(equilibrium::check(&model, &mut run));
    }
    Insights {
        file: file.display().to_string(),
        findings: ranked(findings),
        checked: Checked {
            inputs: run.inputs.len(),
            outputs: run.outputs.len(),
            calculations: run.calculations,
            runs: run.runs,
        },
        not_checked: run.not_checked,
        thresholds: THRESHOLDS,
    }
}

/// The scalar outputs a break-even is looked for in: the tornado's output
/// and each scalar of `monte_carlo.outputs`; a model that names none of
/// those and no game has the scalars nothing reads. A column output is
/// noted as not checked: its rows are not checked one by one.
fn outputs(yaml: &yaml_serde::Value, model: &ParsedModel, run: &mut Run<'_>) -> Vec<String> {
    let tornado = yaml
        .get("tornado")
        .and_then(|t| t.get("output"))
        .and_then(yaml_serde::Value::as_str);
    let simulated = yaml
        .get("monte_carlo")
        .and_then(|m| m.get("outputs"))
        .and_then(yaml_serde::Value::as_sequence)
        .into_iter()
        .flatten()
        .filter_map(|o| o.get("variable").and_then(yaml_serde::Value::as_str));
    let named: Vec<&str> = tornado.into_iter().chain(simulated).collect();
    if named.is_empty() && model.games.is_empty() {
        return crate::core::ArrayCalculator::new(model.clone()).graph_ends();
    }
    let mut scalars = Vec::new();
    for name in named {
        match super::names::scalar_name(model, name, false) {
            Ok(full) if !scalars.contains(&full) => scalars.push(full),
            Ok(_) => {},
            Err(_) => run.skip(
                name,
                if model.names_calculated_result(name) {
                    "is a result of a game or the network: a game's equilibria are checked as a game"
                } else {
                    "is not a scalar (a column's rows are not checked one by one)"
                }
                .to_string(),
            ),
        }
    }
    scalars
}

/// Findings in ADR-082's order: by check, then by weight; a finding that
/// says what an earlier one of its check says, on another output, merged
/// into it.
fn ranked(mut findings: Vec<Finding>) -> Vec<Finding> {
    findings.sort_by(|a, b| a.rank().cmp(&b.rank()).then(b.weight.total_cmp(&a.weight)));
    let mut kept: Vec<Finding> = Vec::new();
    for finding in findings {
        match kept
            .iter_mut()
            .find(|k| k.check == finding.check && k.figures.alike(&finding.figures))
        {
            Some(first) => first.also.push(finding.output),
            None => kept.push(finding),
        }
    }
    kept
}

impl Figures {
    /// Whether two findings' figures are the same, whatever output they are
    /// on: two outputs equal by formula give them.
    fn alike(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::BreakEven(a), Self::BreakEven(b)) => a.alike(b),
            (Self::Turning(a), Self::Turning(b)) => a.alike(b),
            (Self::Mean(a), Self::Mean(b)) => a.alike(b),
            _ => false,
        }
    }
}

/// A word of a command as a shell reads it: as it is, or in double quotes
/// when it holds anything but letters, digits and `@._-/:+,=`.
fn word(text: &str) -> String {
    if !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || "@._-/:+,=".contains(c))
    {
        text.to_string()
    } else {
        format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// A number as a finding says it: as a report shows it, without `.00` on a
/// whole number (`16`, `15.97`, `0.0234`).
fn figure(x: f64) -> String {
    let shown = crate::cli::commands::display_number(x);
    shown
        .strip_suffix(".00")
        .map_or_else(|| shown.clone(), str::to_string)
}

/// `x` to ten significant digits, so that a bound a command prints reads
/// well and is the number the check used (`14.4`, not `14.400000000000002`).
fn tidy(x: f64) -> f64 {
    format!("{x:.9e}").parse().unwrap_or(x)
}

/// A flag and its number as a command takes them: `--min 14.4`, and
/// `--min=-5` for a negative number, which would otherwise read as a flag.
fn flag(name: &str, x: f64) -> String {
    if x < 0.0 {
        format!("--{name}={x}")
    } else {
        format!("--{name} {x}")
    }
}

/// A share as a percentage with two decimals, none for a whole one (`0.21%`,
/// `10%`).
fn percent(share: f64) -> String {
    let shown = format!("{:.2}", share * 100.0);
    format!("{}%", shown.strip_suffix(".00").unwrap_or(&shown))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder with these files, and the path of the first
    pub(super) fn files(files: &[(&str, &str)]) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in files {
            std::fs::write(dir.path().join(name), text).unwrap();
        }
        let first = dir.path().join(files[0].0);
        (dir, first)
    }

    /// The insights of one file
    pub(super) fn of(path: &Path) -> Insights {
        let answer = insights_core(path);
        assert!(answer.is_ok(), "{answer:?}");
        answer.unwrap_or(Answer::Folder(Vec::new())).files()[0].clone()
    }

    #[test]
    fn a_linear_model_far_from_break_even_gives_no_finding_and_says_what_was_checked() {
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
plan:
  units: 1000
  price: 40
  cost: 10
  revenue: {formula: \"=units * price\"}
  profit: {formula: \"=revenue - units * cost\"}
",
        )]);
        let found = of(&file);
        assert_eq!(found.findings, Vec::<Finding>::new());
        // The end of the graph is the output; it reads the three inputs
        assert_eq!(
            found.checked,
            Checked {
                inputs: 3,
                outputs: 1,
                // One at plan and two for each break-even; again at plan,
                // and 21 for each sweep, or 11 for one over the whole
                // numbers 5 to 15
                calculations: 1 + 3 * 2 + 1 + 21 + 21 + 11,
                runs: 0
            }
        );
        assert_eq!(found.not_checked, Vec::<NotChecked>::new());
        assert_eq!(found.thresholds, THRESHOLDS);
        let json = serde_json::to_value(&found).unwrap_or_default();
        assert_eq!(json["thresholds"]["break_even_band"], 0.1);
        assert_eq!(json["thresholds"]["turning_point_near"], 0.25);
        assert_eq!(json["thresholds"]["sweep_points"], 21);
        assert_eq!(json["checked"]["calculations"], 61);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_an_error_and_in_a_folder_is_not_checked() {
        let (dir, file) = files(&[("bad.yaml", "_forge_version: \"5.1.0\"\nx: [1, \n")]);
        assert!(insights_core(&file).is_err());
        let answer = insights_core(dir.path());
        assert!(answer.is_ok(), "{answer:?}");
        let all = answer.unwrap_or(Answer::Folder(Vec::new()));
        assert_eq!(all.files().len(), 1, "{all:?}");
        let one = &all.files()[0];
        assert_eq!(one.findings, Vec::<Finding>::new());
        assert_eq!(one.not_checked.len(), 1);
        assert!(one.not_checked[0].name.ends_with("bad.yaml"));
        assert!(insights_core(&dir.path().join("none")).is_err());
    }

    #[test]
    fn a_distribution_that_does_not_parse_leaves_the_plan_unchecked() {
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  x: {formula: \"=MC.Normal(1)\"}
  y: {formula: \"=x * 2\"}
",
        )]);
        let found = of(&file);
        assert_eq!(found.findings, Vec::<Finding>::new());
        assert_eq!(found.not_checked[0].name, "the plan");
    }

    #[test]
    fn a_games_result_named_as_an_output_is_said_to_be_a_games() {
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.5.0\"
c: {value: 1, formula: \"=MC.Uniform(0, 2)\"}
games:
  hunt:
    players: [me, you]
    strategies: [stag, hare]
    symmetric: true
    payoffs:
      stag: {stag: 4, hare: 0}
      hare: {stag: =3 - c, hare: =3 - c}
monte_carlo:
  iterations: 100
  seed: 1
  outputs:
    - variable: hunt.equilibria
",
        )]);
        let found = of(&file);
        let said: Vec<&str> = found
            .not_checked
            .iter()
            .filter(|n| n.name == "hunt.equilibria")
            .map(|n| n.why.as_str())
            .collect();
        assert_eq!(
            said,
            ["is a result of a game or the network: a game's equilibria are checked as a game"]
        );
    }

    #[test]
    fn named_outputs_replace_the_ends_and_a_column_output_is_not_checked() {
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  price: 10
  units: 100
  revenue: {formula: \"=price * units\"}
  spare: {formula: \"=price * 2\"}
t:
  n: [1, 2]
  m: \"=n * a.price\"
tornado:
  output: revenue
  inputs:
    - {name: price, low: 8, high: 12}
monte_carlo:
  outputs:
    - variable: a.revenue
    - variable: t.m
",
        )]);
        let found = of(&file);
        assert_eq!(found.checked.outputs, 1);
        assert_eq!(found.checked.inputs, 2);
        assert_eq!(found.not_checked[0].name, "t.m");
        assert!(found.not_checked[0].why.contains("one by one"));
    }

    #[test]
    fn findings_are_ranked_by_check_then_weight_and_alike_ones_are_merged() {
        let finding = |check, output: &str, weight, at: f64| Finding {
            check,
            output: output.to_string(),
            also: Vec::new(),
            input: None,
            plan: 1.0,
            figures: Figures::Mean(mean::Figures::for_test(at)),
            says: String::new(),
            command: String::new(),
            weight,
        };
        let game = Finding {
            figures: Figures::Game(equilibrium::Figures::empty()),
            ..finding("game_equilibrium", "g", 9.0, 0.0)
        };
        let kept = ranked(vec![
            game.clone(),
            finding("mean_is_not_plan", "a", 1.0, 5.0),
            finding("mean_is_not_plan", "b", 2.0, 6.0),
            finding("mean_is_not_plan", "c", 0.5, 5.0),
            Finding {
                figures: Figures::BreakEven(break_even::Figures {
                    read: 1,
                    inputs: Vec::new(),
                }),
                ..finding("near_break_even", "d", 0.1, 5.0)
            },
        ]);
        let order: Vec<&str> = kept.iter().map(|f| f.output.as_str()).collect();
        // d is a break-even; c says what a says, on another output
        assert_eq!(order, ["d", "b", "a", "g"]);
        assert_eq!(kept[2].also, ["c"]);
        assert!(!game.figures.alike(&kept[1].figures));
    }

    #[test]
    fn words_numbers_and_flags_as_a_command_and_a_sentence_have_them() {
        assert_eq!(
            word("examples/bagel/bagel.yaml"),
            "examples/bagel/bagel.yaml"
        );
        assert_eq!(word("@costs.labour.wage"), "@costs.labour.wage");
        assert_eq!(word("hypothèses.coût"), "hypothèses.coût");
        assert_eq!(word("my models/a.yaml"), "\"my models/a.yaml\"");
        assert_eq!(word(r#"a"b\c"#), r#""a\"b\\c""#);
        assert_eq!(word(""), "\"\"");
        assert_eq!(figure(16.0), "16");
        assert_eq!(figure(15.966_607), "15.97");
        assert_eq!(figure(0.0234), "0.0234");
        assert_eq!(figure(-15_925.94), "-15,925.94");
        assert_eq!(tidy(16.0 * 0.9).to_bits(), 14.4_f64.to_bits());
        assert_eq!(tidy(0.026 * 1.1).to_bits(), 0.0286_f64.to_bits());
        assert_eq!(flag("min", 14.4), "--min 14.4");
        assert_eq!(flag("max", -5.0), "--max=-5");
        assert_eq!(percent(0.002_087), "0.21%");
        assert_eq!(percent(0.1), "10%");
    }
}
