//! `forge insights` on the command line: the first ten findings of each file,
//! each with its command, what was checked and what was not; `--all` prints
//! every finding, and `-o` writes the whole answer.

use super::{insights_core, Finding, Insights, PRINTED};
use crate::cli::console::outln;
use crate::cli::Console;
use crate::error::{ForgeError, ForgeResult};
use colored::Colorize;
use std::path::{Path, PathBuf};

/// Execute the insights command.
///
/// # Errors
///
/// As [`insights_core`], and when the output file cannot be written.
///
/// # Panics
///
/// Never in practice: an answer is plain data and always serialises.
pub fn insights(
    c: &mut Console<'_>,
    path: &Path,
    all: bool,
    output: Option<PathBuf>,
) -> ForgeResult<()> {
    outln!(c, "{}", "🔎 Forge - Insights".bold().green());
    let folder = path.is_dir();
    let what = if folder { "Folder" } else { "File" };
    outln!(c, "   {what}: {}", path.display());
    outln!(c);
    let answer = insights_core(path)?;
    for file in answer.files() {
        if folder {
            outln!(c, "{}", format!("📄 {}", file.file).bold());
        }
        print_file(c, file, all);
    }
    if let Some(out) = output {
        let text = super::super::prediction::serialize_for_file(&answer, &out)
            .expect("an answer serialises");
        std::fs::write(&out, text).map_err(ForgeError::Io)?;
        outln!(
            c,
            "{}",
            format!("💾 Insights written to {}", out.display())
                .bold()
                .green()
        );
    }
    Ok(())
}

/// The check's name as a heading.
const fn heading(finding: &Finding) -> &'static str {
    match finding.figures {
        super::Figures::BreakEven(_) => "Near break-even",
        super::Figures::Turning(_) => "Near a turning point",
        super::Figures::Mean(_) => "The mean is not the plan",
        super::Figures::Borrowed(_) => "A driver's sign is borrowed",
        super::Figures::Game(_) => "A game's equilibrium",
    }
}

fn print_file(c: &mut Console<'_>, file: &Insights, all: bool) {
    let shown = if all {
        file.findings.len()
    } else {
        file.findings.len().min(PRINTED)
    };
    if file.findings.is_empty() {
        outln!(c, "   No finding.");
    }
    for (k, finding) in file.findings[..shown].iter().enumerate() {
        outln!(
            c,
            "   {}",
            format!("{}. {}", k + 1, heading(finding)).bold()
        );
        outln!(c, "      {}", finding.says);
        if !finding.also.is_empty() {
            outln!(c, "      The same for {}.", finding.also.join(", "));
        }
        outln!(c, "      {}", finding.command.bright_blue());
    }
    let more = file.findings.len() - shown;
    if more > 0 {
        outln!(
            c,
            "   {}",
            format!("{more} more: --all prints every one, and -o writes them all.").yellow()
        );
    }
    let checked = &file.checked;
    outln!(
        c,
        "   Checked {} and {}: {} and {}.",
        counted(checked.inputs, "input"),
        counted(checked.outputs, "output"),
        counted(checked.calculations, "calculation"),
        counted(checked.runs, "simulated run"),
    );
    if !file.not_checked.is_empty() {
        outln!(c, "   Not checked:");
        for n in &file.not_checked {
            outln!(c, "      {} {}", n.name, n.why);
        }
    }
    outln!(c);
}

/// `1 output`, `2 outputs`.
fn counted(n: usize, what: &str) -> String {
    if n == 1 {
        format!("1 {what}")
    } else {
        format!("{n} {what}s")
    }
}

/// The arguments of `forge insights`.
#[cfg(feature = "cli")]
#[derive(clap::Args)]
#[command(
    about = "What is surprising in a model, each finding with the command that shows it",
    long_about = "Run the checks an analyst would make on a model, and say which results
deserve a look, each with the command that shows it (ADR-082).

CHECKS:
  - Near break-even: an output reaches 0 when an input moves by 10% or less
    of its plan figure; one finding per output, its inputs nearest first
  - Near a turning point: swept across an input, an output is at its worst
    inside the sweep, within a quarter of its width of the plan (lowest or
    highest when which way is better is not known)
  - The mean is not the plan: a simulated output's mean is across 0 from its
    figure at plan, or 10% or more from it, and more than three standard
    errors away; the uncertain inputs whose mean is off their plan are named
  - A driver's sign is borrowed: a simulated driver in a correlations: entry
    moves the output one way alone, and its rank correlation says the other
  - A game's equilibrium: more than one, one that another cell beats for
    every player, or one that a scenario of the model changes

An input is swept over the tornado's low and high, else over the P5 to P95
of its distribution, else from half to one and a half times its plan figure,
in 21 points, or in whole numbers when its plan figure is one.

An uncertain model is checked at plan (each MC.* input at its plan figure),
and its commands carry --plan. The outputs are the tornado's, the
simulation's and the games; a model that names none has the results no
other formula reads. A folder means each model in it that no other file of
it includes, or that names outputs of its own. Nothing is written to a
model. The same model gives the same answer every time.

EXAMPLES:
  forge insights model.yaml                   # The first ten findings
  forge insights model.yaml --all             # Every finding
  forge insights models                       # Each model of a folder
  forge insights model.yaml -o insights.json  # The answer (JSON or YAML)"
)]
pub struct InsightsArgs {
    /// A model, or a folder of models
    pub file: PathBuf,

    /// Print every finding, not only the first ten of each file
    #[arg(long)]
    pub all: bool,

    /// Output file (.json or .yaml): every finding, what was checked and
    /// the thresholds
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

#[cfg(feature = "cli")]
impl InsightsArgs {
    /// Run the command on `c`.
    ///
    /// # Errors
    ///
    /// As [`insights`].
    pub fn run(self, c: &mut Console<'_>) -> ForgeResult<()> {
        insights(c, &self.file, self.all, self.output)
    }
}

#[cfg(all(test, feature = "cli"))]
mod tests {
    use super::super::tests::files;
    use crate::cli::forge;

    #[test]
    fn the_bagel_folder_names_its_three_findings_each_with_its_command() {
        let out = forge(&["insights", "examples/bagel"]).printed();
        for line in [
            "   Folder: examples/bagel",
            "📄 examples/bagel/bagel.yaml",
            "   1. Near break-even",
            "      year.profit is 786.32 at plan and reaches 0 when any of the 15 inputs it reads",
            "   Checked 15 inputs and 1 output: 698 calculations and 0 simulated runs.",
            "   Checked 15 inputs and 2 outputs: 1031 calculations and 5000 simulated runs.",
            "      The same for year.first_year_return.",
            "      forge break-even examples/bagel/bagel.yaml --output-var year.profit --vary \
             assumptions.price_per_dozen --min 14.4 --max 16",
            "   2. The mean is not the plan",
            "      year.profit averages -15,925.94 over 5000 runs against 786.32 at plan",
            "   1. A game's equilibrium",
            "      In price_war the only equilibrium, both cut (19,188.94 each), and every \
             player gets more where both hold (21,489.38 each)",
            "📄 examples/bagel/actual.yaml",
            "   Not checked:",
            "      rivalry is a tournament: its standings are not an equilibrium",
        ] {
            assert!(out.contains(line), "{line}\n{out}");
        }
        assert!(!out.contains("costs.yaml"), "{out}");
    }

    #[test]
    fn ten_are_printed_all_with_all_and_the_answer_is_written() {
        // Twelve results, each 0 at an input 5% below its plan
        let results = (0..12).map(|k| {
            let m = k + 1;
            format!("  x{k}: 1\n  y{k}: {{formula: \"=x{k} * {m} - 0.95 * {m}\"}}\n")
        });
        let model: String = std::iter::once("_forge_version: \"5.1.0\"\na:\n".to_string())
            .chain(results)
            .collect();
        let (dir, file) = files(&[("m.yaml", &model)]);
        let path = file.display().to_string();
        let out = forge(&["insights", &path]).printed();
        assert!(out.contains("   10. Near break-even"), "{out}");
        assert!(!out.contains("   11. "), "{out}");
        assert!(out.contains("2 more: --all prints every one"), "{out}");
        let out = forge(&["insights", &path, "--all"]).printed();
        assert!(out.contains("   12. Near break-even"), "{out}");
        assert!(!out.contains("more: --all"), "{out}");
        let json = dir.path().join("insights.json");
        let json_path = json.display().to_string();
        let out = forge(&["insights", &path, "-o", &json_path]).printed();
        assert!(out.contains("Insights written to"), "{out}");
        let text = std::fs::read_to_string(&json).unwrap_or_default();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        assert_eq!(value["findings"].as_array().map(Vec::len), Some(12));
        assert_eq!(value["findings"][0]["check"], "near_break_even");
        let blocked = dir.path().join("no/such/insights.json");
        let ran = forge(&["insights", &path, "-o", &blocked.display().to_string()]);
        assert_eq!(ran.code, 1, "{ran:?}");
    }

    #[test]
    fn merged_findings_say_which_outputs_they_are_on_too() {
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  x: 10
  y: {formula: \"=x - 9.5\"}
  z: {formula: \"=x - 9.5\"}
",
        )]);
        let out = forge(&["insights", &file.display().to_string()]).printed();
        assert!(out.contains("      The same for a.z."), "{out}");
        assert!(out.contains("   File: "), "{out}");
    }

    #[test]
    fn a_turning_point_and_a_borrowed_sign_in_the_examples() {
        let out = forge(&["insights", "examples/capex-plan/capex.yaml"]).printed();
        assert!(out.contains("   1. Near a turning point"), "{out}");
        assert!(
            out.contains(
                "      writedown.double_declining is 16,875 at plan, and across \
                 machine.life_years from 4 to 12 it is highest, 17,777.78, at 6"
            ),
            "{out}"
        );
        let out = forge(&["insights", "examples/vineyard/vineyard_risk.yaml"]).printed();
        assert!(out.contains(". A driver's sign is borrowed"), "{out}");
        assert!(
            out.contains("      harvest.yield_factor shows as a negative driver of season.profit"),
            "{out}"
        );
    }

    #[test]
    fn a_model_with_nothing_surprising_says_so() {
        let out = forge(&["insights", "examples/bagel/first_month.yaml"]).printed();
        assert!(out.contains("   No finding."), "{out}");
        assert!(out.contains("   Checked 0 inputs and 0 outputs"), "{out}");
        let ran = forge(&["insights", "examples/bagel/none.yaml"]);
        assert_eq!(ran.code, 1, "{ran:?}");
    }
}
