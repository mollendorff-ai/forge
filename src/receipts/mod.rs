//! Every number has a receipt (ADR-085): a write-up names the result each of
//! its numbers is, as a Markdown link whose text is the number and whose
//! destination is the model with the result after the `#`:
//!
//! ```markdown
//! The shop makes [786.32](bagel.yaml#year.profit) in its first year.
//! ```
//!
//! [`read_write_up`] finds each receipt, calculates each model it names in
//! memory (once for each scenario, at plan when the link says `?plan`), and
//! writes the result in the receipt's own format. `forge calculate memo.md`
//! writes those numbers into the write-up; `forge validate memo.md` fails
//! when one differs.

mod links;
mod number;

use crate::cli::commands::{apply_scenario, expected_name, scalar, set_at_plan};
use crate::core::ArrayCalculator;
use crate::types::ParsedModel;
use links::Named;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Where a model a receipt names is read from, or why it may not be.
pub type Locate<'a> = dyn Fn(&Path) -> Result<PathBuf, String> + 'a;

/// A receipt of a write-up, and what Forge gives for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Receipt {
    /// The line it is on, from 1
    pub line: usize,
    /// Its link as written (`bagel.yaml?scenario=rainy_year#year.profit`)
    pub link: String,
    /// The number as the write-up has it (`?` for one not yet written)
    pub written: String,
    /// The result as Forge writes it in the same format; `None` when the
    /// receipt names nothing Forge can find
    pub forge: Option<String>,
    /// Why there is no result, or why the text cannot be one
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl Receipt {
    /// Whether the number written is the one Forge gives.
    #[must_use]
    pub fn is_right(&self) -> bool {
        self.forge.as_deref() == Some(self.written.as_str())
    }
}

/// A write-up read: its receipts, the models they name, and its text with
/// Forge's numbers in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WriteUp {
    pub receipts: Vec<Receipt>,
    /// How many models the receipts name that open and calculate
    pub models: usize,
    /// The write-up with each number Forge gives written in
    pub filled: String,
}

impl WriteUp {
    /// The receipts whose number is not Forge's, or that name nothing.
    pub fn wrong(&self) -> impl Iterator<Item = &Receipt> {
        self.receipts.iter().filter(|r| !r.is_right())
    }

    /// The receipts that name nothing Forge can find.
    pub fn refused(&self) -> impl Iterator<Item = &Receipt> {
        self.receipts.iter().filter(|r| r.reason.is_some())
    }
}

/// `markdown`'s receipts, each model they name read from `folder` and
/// calculated, and the text with Forge's numbers written in.
#[must_use]
pub fn read_write_up(markdown: &str, folder: &Path) -> WriteUp {
    read_write_up_with(markdown, folder, &|path| Ok(path.to_path_buf()))
}

/// [`read_write_up`], each model's path (from `folder`) passed through
/// `locate` before it is read: the MCP server's root refuses one outside it.
#[must_use]
pub fn read_write_up_with(markdown: &str, folder: &Path, locate: &Locate<'_>) -> WriteUp {
    let found = links::receipts(markdown);
    let mut runs: BTreeMap<Named, Result<ParsedModel, String>> = BTreeMap::new();
    let mut receipts = Vec::with_capacity(found.len());
    let mut filled = String::with_capacity(markdown.len());
    let mut copied = 0;
    for link in &found {
        let result = link.names.clone().and_then(|named| {
            let run = Named {
                result: String::new(),
                ..named.clone()
            };
            match runs
                .entry(run)
                .or_insert_with(|| calculated(folder, &named, locate))
            {
                Ok(model) => result_of(model, &named.result),
                Err(why) => Err(why.clone()),
            }
        });
        let forge =
            result.and_then(|(value, format)| in_format(&link.text, value, format.as_deref()));
        let (forge, reason) = match forge {
            Ok(text) => (Some(text), None),
            Err(why) => (None, Some(why)),
        };
        if let (Some(text), Some(at)) = (&forge, &link.text_at) {
            filled.push_str(&markdown[copied..at.start]);
            filled.push_str(text);
            copied = at.end;
        }
        receipts.push(Receipt {
            line: link.line,
            link: link.destination.clone(),
            written: link.text.clone(),
            forge,
            reason,
        });
    }
    filled.push_str(&markdown[copied..]);
    let mut opened: Vec<&str> = runs
        .iter()
        .filter(|(_, model)| model.is_ok())
        .map(|(run, _)| run.model.as_str())
        .collect();
    opened.dedup();
    WriteUp {
        receipts,
        models: opened.len(),
        filled,
    }
}

/// Write a write-up's filled-in text to `file`.
///
/// # Errors
///
/// Returns the reason when the file cannot be written.
pub fn write_filled(file: &Path, text: &str) -> Result<(), String> {
    std::fs::write(file, text).map_err(|e| format!("Cannot write {}: {e}", file.display()))
}

/// The model `named` names, read from `folder` and calculated as the link
/// says: under its scenario, at plan with `?plan`. An uncertain model is
/// refused without `?plan`: a result at plan is not the model's mean, and the
/// link saying so makes the writer choose it.
fn calculated(folder: &Path, named: &Named, locate: &Locate<'_>) -> Result<ParsedModel, String> {
    let path = locate(&folder.join(&named.model)).map_err(|e| format!("{}: {e}", named.model))?;
    let mut model =
        crate::parser::parse_model(&path).map_err(|e| format!("{}: {e}", named.model))?;
    let at_plan = set_at_plan(&mut model).map_err(|e| format!("{}: {e}", named.model))?;
    if !named.plan && !at_plan.is_empty() {
        let inputs: Vec<&str> = at_plan.keys().map(String::as_str).collect();
        return Err(format!(
            "{} is uncertain ({} drawn from MC.*): add ?plan to the link to name its plan figures",
            named.model,
            inputs.join(", "),
        ));
    }
    if let Some(scenario) = &named.scenario {
        apply_scenario(&mut model, scenario).map_err(|e| format!("{}: {e}", named.model))?;
    }
    ArrayCalculator::new(model)
        .calculate_all()
        .map_err(|e| format!("{} does not calculate: {e}", named.model))
}

/// The result `name` of `model`, found as `expect:` finds it, with its
/// `format:`.
fn result_of(model: &ParsedModel, name: &str) -> Result<(f64, Option<String>), String> {
    let full = expected_name(model, name)?;
    let variable = scalar(model, &full)
        .filter(|v| v.value.is_some())
        .ok_or_else(|| format!("the model gives no number by the name '{name}'"))?;
    Ok((
        variable.value.unwrap_or_default(),
        variable.metadata.format.clone(),
    ))
}

/// `value` written as the receipt's text `written` is: in its format, or,
/// for `?`, in the result's own.
fn in_format(written: &str, value: f64, format: Option<&str>) -> Result<String, String> {
    let text = if written == "?" {
        number::first_written(value, format)
    } else {
        let shape = number::shape(written).ok_or_else(|| {
            format!(
                "'{written}' is not a number a receipt can hold: digits, ',' between thousands, \
                 '.', a minus sign and '%' (a currency sign or a word goes outside the link)"
            )
        })?;
        number::write(value, shape)
    };
    text.ok_or_else(|| format!("the result is not a number ({value})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: &str = "_forge_version: \"5.4.0\"\nplan:\n  price: 40\n  units: 1234\n  revenue:\n    formula: \"=plan.price * plan.units\"\n  margin:\n    formula: \"=0.2032 / 100\"\n    format: \"0.0%\"\nscenarios:\n  slow:\n    scalars:\n      plan.units: 500\n";

    fn folder_with(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("temp dir");
        for (name, text) in files {
            std::fs::write(dir.path().join(name), text).expect("file written");
        }
        dir
    }

    fn read(markdown: &str, files: &[(&str, &str)]) -> WriteUp {
        let dir = folder_with(files);
        read_write_up(markdown, dir.path())
    }

    #[test]
    fn a_right_number_is_kept_and_a_wrong_one_is_named() {
        let text = "Revenue is [49,360](m.yaml#plan.revenue), or [49,000](m.yaml#revenue) \
                    when rounded wrongly, and [20,000.00](m.yaml?scenario=slow#revenue) when slow.\n";
        let up = read(text, &[("m.yaml", MODEL)]);
        assert_eq!(up.receipts.len(), 3);
        assert!(up.receipts[0].is_right());
        assert_eq!(up.receipts[1].forge.as_deref(), Some("49,360"));
        assert!(!up.receipts[1].is_right());
        assert!(up.receipts[2].is_right());
        assert_eq!(up.wrong().count(), 1);
        assert_eq!(up.refused().count(), 0);
        assert_eq!(up.models, 1, "one model, under two runs");
        assert_eq!(
            up.filled,
            text.replace("[49,000]", "[49,360]"),
            "only the wrong number changes"
        );
    }

    #[test]
    fn a_number_not_yet_written_is_written_in_the_results_format() {
        let up = read(
            "[?](m.yaml#margin) of [?](m.yaml#revenue), [?][r]\n\n[r]: m.yaml#price\n",
            &[("m.yaml", MODEL)],
        );
        assert_eq!(
            up.filled,
            "[0.2%](m.yaml#margin) of [49,360.00](m.yaml#revenue), [40.00][r]\n\n[r]: m.yaml#price\n"
        );
        assert_eq!(up.wrong().count(), 3, "a ? is not yet a number");
    }

    #[test]
    fn a_receipt_that_names_nothing_says_why_and_is_left_as_written() {
        let uncertain = "_forge_version: \"5.1.0\"\nplan:\n  units:\n    value: 10\n    formula: \"=MC.Triangular(5, 10, 20)\"\n  revenue:\n    formula: \"=plan.units * 2\"\n";
        let broken = "_forge_version: \"5.1.0\"\nplan:\n  x:\n    formula: \"=nothing_here + 1\"\n";
        let bad_draw =
            "_forge_version: \"5.1.0\"\nplan:\n  units:\n    formula: \"=MC.Triangular(5)\"\n";
        let text = "[1](m.yaml#nope) [2](gone.yaml#x) [3](m.yaml?scenario=wet#revenue) \
                    [4](u.yaml#revenue) [20](u.yaml?plan#revenue) [5](b.yaml#x) [$6](m.yaml#price) \
                    [7](m.yaml#) [8](d.yaml#units)\n";
        let up = read(
            text,
            &[
                ("m.yaml", MODEL),
                ("u.yaml", uncertain),
                ("b.yaml", broken),
                ("d.yaml", bad_draw),
            ],
        );
        let reasons: Vec<String> = up
            .receipts
            .iter()
            .map(|r| r.reason.clone().unwrap_or_default())
            .collect();
        assert!(reasons[0].contains("'nope'"), "{}", reasons[0]);
        assert!(reasons[1].starts_with("gone.yaml: "), "{}", reasons[1]);
        assert!(
            reasons[2].contains("Scenario 'wet' not found"),
            "{}",
            reasons[2]
        );
        assert!(
            reasons[3].starts_with("u.yaml is uncertain (plan.units drawn from MC.*): add ?plan to the link to name its plan figures"),
            "{}",
            reasons[3]
        );
        assert!(up.receipts[4].is_right(), "at plan, units is 10");
        assert!(
            reasons[5].starts_with("b.yaml does not calculate"),
            "{}",
            reasons[5]
        );
        assert!(
            reasons[6].starts_with("'$6' is not a number a receipt can hold"),
            "{}",
            reasons[6]
        );
        assert_eq!(reasons[7], "it names no result after the #");
        assert!(
            reasons[8].starts_with("d.yaml: "),
            "a draw that does not parse: {}",
            reasons[8]
        );
        assert!(reasons[2].starts_with("m.yaml: "), "{}", reasons[2]);
        assert_eq!(up.refused().count(), 8);
        assert_eq!(up.filled, text, "nothing Forge cannot give is changed");
        // m.yaml, and u.yaml at plan
        assert_eq!(up.models, 2);
    }

    #[test]
    fn a_model_the_caller_refuses_is_not_read() {
        let dir = folder_with(&[("m.yaml", MODEL)]);
        let up = read_write_up_with("[40](m.yaml#price)", dir.path(), &|_| {
            Err("outside the root".to_string())
        });
        assert_eq!(
            up.receipts[0].reason.as_deref(),
            Some("m.yaml: outside the root")
        );
    }

    #[test]
    fn a_bare_name_that_fits_two_results_is_refused() {
        let two = MODEL.replace("scenarios:", "other:\n  price: 41\nscenarios:");
        let up = read("[40](m.yaml#price)", &[("m.yaml", &two)]);
        let reason = up.receipts[0].reason.clone().unwrap_or_default();
        assert!(
            reason.contains("could be any of other.price, plan.price"),
            "{reason}"
        );
    }

    #[test]
    fn a_file_that_cannot_be_written_says_so() {
        let written = write_filled(Path::new("/nonexistent/memo.md"), "x");
        assert!(written.is_err_and(|e| e.starts_with("Cannot write /nonexistent/memo.md: ")));
    }

    #[test]
    fn a_result_that_is_not_a_number_is_said_so() {
        assert_eq!(
            in_format("1", f64::INFINITY, None),
            Err("the result is not a number (inf)".to_string())
        );
    }

    #[test]
    fn a_write_up_with_no_receipt_is_itself() {
        let up = read("No numbers here, [a link](m.yaml).\n", &[]);
        assert_eq!(up.receipts, Vec::new());
        assert_eq!(up.models, 0);
        assert_eq!(up.filled, "No numbers here, [a link](m.yaml).\n");
    }

    /// The roadmap's acceptance: a write-up of examples/bagel's results, the
    /// file as written, a scenario and a game, filled in with the numbers
    /// forge calculate, scenarios and game print.
    #[test]
    fn the_bagel_write_up_is_filled_in_with_forges_numbers() {
        let bagel = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/bagel");
        let text = "It makes [?](bagel.yaml#year.profit) in its first year on the plan, and \
                    [-71,197](bagel.yaml?scenario=rainy_year#year.profit) in a rainy year. If both \
                    shops cut, each makes [?](price_war.yaml#price_war.equilibrium_1.lune.payoff) a \
                    month, and holding pays only above [?](price_war.yaml#war.matching_holds_above).\n";
        let up = read_write_up(text, &bagel);
        let forge: Vec<&str> = up
            .receipts
            .iter()
            .map(|r| r.forge.as_deref().unwrap_or_default())
            .collect();
        assert_eq!(forge, ["786.32", "-71,197", "19,188.94", "0.6403"]);
        assert_eq!(up.models, 2);
        assert!(up.filled.contains("[786.32](bagel.yaml#year.profit)"));
        let again = read_write_up(&up.filled, &bagel);
        assert_eq!(
            again.wrong().count(),
            0,
            "filled in, every number is Forge's"
        );
    }
}
