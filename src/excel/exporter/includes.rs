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
    fn a_formula_with_a_stale_value_is_calculated_not_taken_as_a_plan() {
        // A value beside a formula that is not a distribution is the last
        // result written, not a plan: b is a * 2 = 1 * 2 = 2 by hand, not 5
        let (mut book, _) = export(&[
            (
                "inc.yaml",
                &format!(
                    "{V}g:\n  u: {{value: 3, formula: \"=MC.Normal(3, 1)\"}}\n  a: 1\n  b: {{value: 5, formula: \"=a * 2\"}}\n"
                ),
            ),
            (
                "main.yaml",
                &format!("{V}_includes:\n  - file: inc.yaml\n    as: i\nr:\n  x: 1\n"),
            ),
        ]);
        let sheet = book.worksheet_range("i.Scalars").unwrap();
        assert_eq!(sheet.get_value((3, 1)), Some(&Data::Float(2.0)));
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
        // LibreOffice 26.2.5.2 recalculated this workbook, its cached values
        // stripped as validation/sweep/harness.py does, to a year's profit of
        // 786.320361712362 (2026-12-13); before the fix it gave 68,978.97
        let year = book.worksheet_range("year").unwrap();
        let profit = year
            .rows()
            .find(|r| r[0] == Data::String("profit".to_string()))
            .map(|r| r[1].clone());
        assert!(
            matches!(profit, Some(Data::Float(x)) if (x - 786.320_361_712_362).abs() < 1e-9),
            "{profit:?}"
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

    mod blind {
        //! Blind cases (docs/SESSIONS.md), written by a fresh agent from the
        //! roadmap items and FEATURES.md alone, each figure derived by hand
        //! in its comment. Files start `_forge_version: "5.1.0"`.

        use super::{export, V};
        use calamine::{Data, Reader, Xlsx};

        type Book = Xlsx<std::io::Cursor<Vec<u8>>>;

        /// Export the files, given without their version line
        fn book(files: &[(&str, &str)]) -> (Book, Vec<String>) {
            let files: Vec<(&str, String)> =
                files.iter().map(|(n, c)| (*n, format!("{V}{c}"))).collect();
            let files: Vec<(&str, &str)> = files.iter().map(|(n, c)| (*n, c.as_str())).collect();
            export(&files)
        }

        /// Column B of the row named `name` (column A) on `sheet`; empty when
        /// there is no such row
        fn cell(book: &mut Book, sheet: &str, name: &str) -> Data {
            let range = book.worksheet_range(sheet).unwrap();
            range
                .rows()
                .find(|r| r[0] == Data::String(name.to_string()))
                .map_or(Data::Empty, |r| r[1].clone())
        }

        /// The values of column `column` (from 0) of a table's sheet
        fn column(book: &mut Book, sheet: &str, column: usize) -> Vec<Data> {
            let range = book.worksheet_range(sheet).unwrap();
            range.rows().skip(1).map(|r| r[column].clone()).collect()
        }

        const fn f(n: f64) -> Data {
            Data::Float(n)
        }

        fn listed(warnings: &[String], name: &str) -> bool {
            warnings.iter().any(|w| w.starts_with(name))
        }

        const MID_OF_BASE: &str = "_includes:\n  - file: base.yaml\n    as: base\n";

        #[test]
        fn case_1_the_minimal_reported_case() {
            // base.g.a = 2; mid.g.a = 2; mid.g.b = a * 3 = 6; r.x = 6 + 1 = 7
            let (mut b, warnings) = book(&[
                ("base.yaml", "g:\n  a: 2\n"),
                (
                    "mid.yaml",
                    &format!("{MID_OF_BASE}g:\n  u: {{value: 1, formula: \"=MC.Normal(1, 0.1)\"}}\n  a: {{formula: \"=@base.g.a\"}}\n  b: {{formula: \"=a * 3\"}}\n"),
                ),
                (
                    "main.yaml",
                    "_includes:\n  - file: mid.yaml\n    as: m\nr:\n  x: {formula: \"=@m.g.b + 1\"}\n",
                ),
            ]);
            assert_eq!(cell(&mut b, "m.Scalars", "m.g.u"), f(1.0));
            assert_eq!(cell(&mut b, "m.Scalars", "m.g.a"), f(2.0));
            assert_eq!(cell(&mut b, "m.Scalars", "m.g.b"), f(6.0));
            assert_eq!(cell(&mut b, "r", "x"), f(7.0));
            assert!(listed(&warnings, "@m.g.u"), "{warnings:?}");
            assert!(listed(&warnings, "@m.g.a"), "{warnings:?}");
        }

        #[test]
        fn case_2_an_include_with_no_uncertain_input() {
            // usd = 200 * 1.25 = 250
            let (mut b, _) = book(&[
                ("base.yaml", "fx:\n  eur_usd: 1.25\n"),
                (
                    "main.yaml",
                    "_includes:\n  - file: base.yaml\n    as: rates\namt:\n  eur: 200\n  usd: {formula: \"=eur * @rates.fx.eur_usd\"}\n",
                ),
            ]);
            assert_eq!(cell(&mut b, "rates.Scalars", "rates.fx.eur_usd"), f(1.25));
            assert_eq!(cell(&mut b, "amt", "usd"), f(250.0));
        }

        #[test]
        fn case_3_an_uncertain_input_in_the_nested_file() {
            // s at plan 4; p = 4 * 2 = 8; q = 10 + 8 = 18; t = 18 * 2 = 36
            let (mut b, warnings) = book(&[
                (
                    "base.yaml",
                    "g:\n  s: {value: 4, formula: \"=MC.Normal(4, 0.5)\"}\n  k: 10\n",
                ),
                (
                    "mid.yaml",
                    &format!("{MID_OF_BASE}h:\n  p: {{formula: \"=@base.g.s * 2\"}}\n  q: {{formula: \"=@base.g.k + p\"}}\n"),
                ),
                (
                    "main.yaml",
                    "_includes:\n  - file: mid.yaml\n    as: m\nz:\n  t: {formula: \"=@m.h.q * 2\"}\n",
                ),
            ]);
            assert_eq!(cell(&mut b, "m.Scalars", "m.h.p"), f(8.0));
            assert_eq!(cell(&mut b, "m.Scalars", "m.h.q"), f(18.0));
            assert_eq!(cell(&mut b, "z", "t"), f(36.0));
            assert!(listed(&warnings, "@m.h.p"), "{warnings:?}");
            assert!(listed(&warnings, "@m.h.q"), "{warnings:?}");
        }

        #[test]
        fn case_4_plan_values_of_zero_and_below() {
            // sum = 0 + (-3) + 5 = 2; prod = -3 * 5 = -15
            let (mut b, warnings) = book(&[
                (
                    "base.yaml",
                    "g:\n  z: {value: 0, formula: \"=MC.Normal(0, 1)\"}\n  n: {value: -3, formula: \"=MC.Normal(-3, 0.2)\"}\n  c: 5\n",
                ),
                (
                    "main.yaml",
                    "_includes:\n  - file: base.yaml\n    as: b\nr:\n  sum: {formula: \"=@b.g.z + @b.g.n + @b.g.c\"}\n  prod: {formula: \"=@b.g.n * @b.g.c\"}\n",
                ),
            ]);
            assert_eq!(cell(&mut b, "b.Scalars", "b.g.z"), f(0.0));
            assert_eq!(cell(&mut b, "b.Scalars", "b.g.n"), f(-3.0));
            assert_eq!(cell(&mut b, "b.Scalars", "b.g.c"), f(5.0));
            assert_eq!(cell(&mut b, "r", "sum"), f(2.0));
            assert_eq!(cell(&mut b, "r", "prod"), f(-15.0));
            assert!(listed(&warnings, "@b.g.z"), "{warnings:?}");
            assert!(listed(&warnings, "@b.g.n"), "{warnings:?}");
        }

        #[test]
        fn case_5_an_included_table_beside_an_uncertain_scalar() {
            // d = 2, 4, 6; SUM(d) = 12; w = 10 + 1 = 11
            let (mut b, _) = book(&[
                (
                    "base.yaml",
                    "g:\n  u: {value: 10, formula: \"=MC.Normal(10, 1)\"}\nprices:\n  n: [1, 2, 3]\n  d: \"=n * 2\"\n",
                ),
                (
                    "main.yaml",
                    "_includes:\n  - file: base.yaml\n    as: rates\ntot:\n  s: {formula: \"=SUM(@rates.prices.d)\"}\n  w: {formula: \"=@rates.g.u + 1\"}\n",
                ),
            ]);
            let numbers = |v: &[f64]| v.iter().map(|n| Data::Float(*n)).collect::<Vec<_>>();
            assert_eq!(column(&mut b, "rates.prices", 0), numbers(&[1.0, 2.0, 3.0]));
            assert_eq!(column(&mut b, "rates.prices", 1), numbers(&[2.0, 4.0, 6.0]));
            assert_eq!(cell(&mut b, "rates.Scalars", "rates.g.u"), f(10.0));
            assert_eq!(cell(&mut b, "tot", "s"), f(12.0));
            assert_eq!(cell(&mut b, "tot", "w"), f(11.0));
        }

        #[test]
        fn case_6_two_includes_one_uncertain() {
            // u at plan 7; v = 14; y = 14 * 0.5 = 7
            let (mut b, _) = book(&[
                (
                    "a.yaml",
                    "g:\n  u: {value: 7, formula: \"=MC.Uniform(5, 9)\"}\n  v: {formula: \"=u * 2\"}\n",
                ),
                ("b.yaml", "g:\n  r: 0.5\n"),
                (
                    "main.yaml",
                    "_includes:\n  - file: a.yaml\n    as: a\n  - file: b.yaml\n    as: b\nout:\n  y: {formula: \"=@a.g.v * @b.g.r\"}\n",
                ),
            ]);
            assert_eq!(cell(&mut b, "a.Scalars", "a.g.u"), f(7.0));
            assert_eq!(cell(&mut b, "a.Scalars", "a.g.v"), f(14.0));
            assert_eq!(cell(&mut b, "b.Scalars", "b.g.r"), f(0.5));
            assert_eq!(cell(&mut b, "out", "y"), f(7.0));
        }

        #[test]
        fn case_7_a_chain_on_an_uncertain_input() {
            // u = 3; d1 = 4; d2 = 16; q.a = 3; q.c = 16 - 3 = 13
            let (mut b, _) = book(&[
                (
                    "base.yaml",
                    "g:\n  u: {value: 3, formula: \"=MC.Normal(3, 0.3)\"}\n  d1: {formula: \"=u + 1\"}\n  d2: {formula: \"=d1 * d1\"}\n",
                ),
                (
                    "main.yaml",
                    "_includes:\n  - file: base.yaml\n    as: b\nq:\n  a: {formula: \"=@b.g.u\"}\n  c: {formula: \"=@b.g.d2 - @b.g.u\"}\n",
                ),
            ]);
            assert_eq!(cell(&mut b, "b.Scalars", "b.g.u"), f(3.0));
            assert_eq!(cell(&mut b, "b.Scalars", "b.g.d1"), f(4.0));
            assert_eq!(cell(&mut b, "b.Scalars", "b.g.d2"), f(16.0));
            assert_eq!(cell(&mut b, "q", "a"), f(3.0));
            assert_eq!(cell(&mut b, "q", "c"), f(13.0));
        }

        #[test]
        fn case_8_a_table_of_an_include_that_reads_its_own_include() {
            // rate = 3; m = 3, 6, 9; SUM = 18
            let (mut b, warnings) = book(&[
                ("base.yaml", "g:\n  rate: 3\n"),
                (
                    "mid.yaml",
                    &format!("{MID_OF_BASE}t:\n  n: [1, 2, 3]\n  m: \"=n * @base.g.rate\"\n"),
                ),
                (
                    "main.yaml",
                    "_includes:\n  - file: mid.yaml\n    as: mm\ns:\n  tot: {formula: \"=SUM(@mm.t.m)\"}\n",
                ),
            ]);
            let numbers = |v: &[f64]| v.iter().map(|n| Data::Float(*n)).collect::<Vec<_>>();
            assert_eq!(column(&mut b, "mm.t", 0), numbers(&[1.0, 2.0, 3.0]));
            assert_eq!(column(&mut b, "mm.t", 1), numbers(&[3.0, 6.0, 9.0]));
            assert_eq!(cell(&mut b, "s", "tot"), f(18.0));
            assert!(listed(&warnings, "mm.t.m"), "{warnings:?}");
        }
    }
}
