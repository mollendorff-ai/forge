//! The included files of an exported model, calculated at plan: an uncertain
//! input (`MC.*`) of an included file at its plan value, as the main model's
//! are, so every value of the file, and of the files it includes, is known
//! when its sheet is written (roadmap E-EXPORT-INCLUDE-AT-PLAN).

use crate::types::{ParsedModel, Variable};

/// An uncertain input that holds its plan value: `forge export` sets it, in
/// the main model and in every file it includes, before the export.
fn at_its_plan(var: &Variable) -> bool {
    var.value.is_some()
        && var
            .formula
            .as_deref()
            .is_some_and(crate::monte_carlo::is_distribution)
}

/// Make each uncertain input that holds its plan value a value alone, here
/// and in the files `model` includes, so the calculator, which cannot draw
/// it, calculates at plan.
fn drop_planned_formulas(model: &mut ParsedModel) {
    for var in model.scalars.values_mut() {
        if at_its_plan(var) {
            var.formula = None;
        }
    }
    for included in model.resolved_includes.values_mut() {
        drop_planned_formulas(&mut included.model);
    }
}

/// `model`, an included file, calculated at plan, so a value it defines by
/// formula is cached and a value it reads from a file it includes is known.
/// Each uncertain input keeps its formula, for its note. A file that does not
/// calculate is written as it is: the main model's calculation reports that
/// error.
pub(super) fn calculated_at_plan(model: &ParsedModel) -> ParsedModel {
    let mut at_plan = model.clone();
    drop_planned_formulas(&mut at_plan);
    crate::core::ArrayCalculator::new(at_plan)
        .calculate_all()
        .map_or_else(
            |_| model.clone(),
            |mut calculated| {
                for (name, var) in &mut calculated.scalars {
                    if let Some(planned) = model.scalars.get(name).filter(|v| at_its_plan(v)) {
                        var.formula.clone_from(&planned.formula);
                    }
                }
                calculated
            },
        )
}

#[cfg(test)]
mod tests {
    use crate::cli::export_bytes_core;
    use calamine::{Data, Reader, Xlsx};

    /// Write `files` into a folder, export `main.yaml` as `forge export`
    /// does, and return the workbook and the export's warnings.
    fn export(files: &[(&str, &str)]) -> (Xlsx<std::io::Cursor<Vec<u8>>>, Vec<String>) {
        let dir = tempfile::TempDir::new().unwrap();
        for (name, content) in files {
            std::fs::write(dir.path().join(name), content).unwrap();
        }
        let exported = export_bytes_core(&dir.path().join("main.yaml")).unwrap();
        (
            Xlsx::new(std::io::Cursor::new(exported.bytes)).unwrap(),
            exported.warnings,
        )
    }

    const V: &str = "_forge_version: \"5.1.0\"\n";

    /// The minimal case of E-EXPORT-INCLUDE-AT-PLAN: `mid.yaml` has an
    /// uncertain input and reads `base.yaml`; `main.yaml` reads `mid.yaml`.
    fn minimal() -> Vec<(&'static str, String)> {
        vec![
            ("base.yaml", format!("{V}g:\n  a: 2\n")),
            (
                "mid.yaml",
                format!(
                    "{V}_includes:\n  - file: base.yaml\n    as: base\ng:\n  u: {{value: 1, formula: \"=MC.Normal(1, 0.1)\"}}\n  a: {{formula: \"=@base.g.a\"}}\n  b: {{formula: \"=a * 3\"}}\n"
                ),
            ),
            (
                "main.yaml",
                format!(
                    "{V}_includes:\n  - file: mid.yaml\n    as: m\nr:\n  x: {{formula: \"=@m.g.b + 1\"}}\n"
                ),
            ),
        ]
    }

    #[test]
    fn an_included_file_with_an_uncertain_input_is_written_with_its_values_at_plan() {
        let files = minimal();
        let files: Vec<(&str, &str)> = files.iter().map(|(n, c)| (*n, c.as_str())).collect();
        let (mut book, warnings) = export(&files);
        let sheet = book.worksheet_range("m.Scalars").unwrap();
        let names: Vec<String> = sheet.rows().map(|r| r[0].to_string()).collect();
        assert_eq!(names, ["Name", "m.g.u", "m.g.a", "m.g.b"]);
        // By hand: u is its plan value 1; a is base.yaml's 2, which the
        // workbook has no sheet for, so it is written as that value; b is
        // a * 3 = 6, a formula whose cached result is 6.
        assert_eq!(sheet.get_value((1, 1)), Some(&Data::Float(1.0)));
        assert_eq!(sheet.get_value((2, 1)), Some(&Data::Float(2.0)));
        assert_eq!(sheet.get_value((3, 1)), Some(&Data::Float(6.0)));
        let formulas = book.worksheet_formula("m.Scalars").unwrap();
        assert_eq!(
            formulas.get_value((3, 1)).map(String::as_str),
            Some("'m.Scalars'!$B$3 * 3")
        );
        // r.x is b + 1 = 7, as forge calculate --plan gives
        let r = book.worksheet_range("r").unwrap();
        assert_eq!(r.get_value((1, 1)), Some(&Data::Float(7.0)));
        assert_eq!(
            warnings,
            [
                "@m.g.u: written as its plan value 1 (function MC.Normal has no Excel equivalent; forge simulate draws it): =MC.Normal(1, 0.1)",
                "@m.g.a: written as a value ('@base.g.a' is in a file that the included file includes, and the workbook has sheets for the model's own includes only): =@base.g.a",
            ]
        );
    }

    #[test]
    fn the_bagel_shops_simulation_is_exported_with_the_prices_of_costs_yaml() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/bagel");
        let exported = export_bytes_core(&root.join("bagel_simulate.yaml")).unwrap();
        let mut book = Xlsx::new(std::io::Cursor::new(exported.bytes)).unwrap();
        let sheet = book.worksheet_range("costs.Scalars").unwrap();
        let value = |name: &str| {
            sheet
                .rows()
                .find(|r| r[0] == Data::String(name.to_string()))
                .map(|r| r[1].clone())
        };
        // Read from examples/bagel/costs.yaml, which costs_risk.yaml includes
        // as base and reads these four from
        assert_eq!(
            value("costs.ingredients.sesame_per_kg"),
            Some(Data::Float(9.40))
        );
        assert_eq!(
            value("costs.ingredients.honey_water_per_dozen"),
            Some(Data::Float(0.35))
        );
        assert_eq!(value("costs.labour.payroll_load"), Some(Data::Float(0.15)));
        assert_eq!(
            value("costs.fixed.maple_wood_per_month"),
            Some(Data::Float(950.0))
        );
        // By hand: the wage at plan, 18.50, loaded by 15%: 21.275
        let loaded = value("costs.labour.loaded_wage");
        assert!(
            matches!(loaded, Some(Data::Float(x)) if (x - 21.275).abs() < 1e-9),
            "{loaded:?}"
        );
        assert!(
            exported.warnings.iter().all(|w| !w.contains("left empty")),
            "{:?}",
            exported.warnings
        );
        // Each of the four is listed as written as its value
        let listed = exported
            .warnings
            .iter()
            .filter(|w| w.contains(": written as a value ('@base."))
            .count();
        assert_eq!(listed, 4, "{:?}", exported.warnings);
    }
}
