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

/// Give each uncertain column of `source` (an `MC.*` row formula) back to
/// `calculated`, here and in the files it includes at any depth: its values
/// stay the plan values it was calculated at, and its formula and metadata go
/// beside them, so the workbook writes the values with the formula in a note
/// and a line in the export's list (E-EXPORT-INCLUDED-UNCERTAIN-COLUMN).
pub fn keep_uncertain_columns(calculated: &mut ParsedModel, source: &ParsedModel) {
    let tables = calculated
        .tables
        .iter_mut()
        .filter_map(|(name, t)| source.tables.get(name).map(|source| (t, source)));
    for (t, source) in tables {
        let uncertain = source
            .row_formulas
            .iter()
            .filter(|(_, formula)| crate::monte_carlo::is_distribution(formula));
        for (column, formula) in uncertain {
            t.row_formulas.insert(column.clone(), formula.clone());
            t.formula_metadata.extend(
                source
                    .formula_metadata
                    .get(column)
                    .map(|meta| (column.clone(), meta.clone())),
            );
        }
    }
    let includes = calculated
        .resolved_includes
        .iter_mut()
        .filter_map(|(alias, included)| {
            source
                .resolved_includes
                .get(alias)
                .map(|source| (included, source))
        });
    for (included, source) in includes {
        keep_uncertain_columns(&mut included.model, &source.model);
    }
}

/// `model`, an included file, calculated at plan, so a value it defines by
/// formula is cached and a value it reads from a file it includes is known.
/// An uncertain column is set at its plan values, one a row, here and in the
/// files it includes, as `forge export` sets the main model's (and where the
/// main model does not calculate, its formula is still there). Each uncertain
/// input keeps its formula, for its note. A file that does not calculate is
/// written as it is: the main model's calculation reports that error.
pub(super) fn calculated_at_plan(model: &ParsedModel) -> ParsedModel {
    let mut at_plan = model.clone();
    drop_planned_formulas(&mut at_plan);
    let plan = crate::monte_carlo::engine::plan_of(model).unwrap_or_default();
    for (name, plan) in &plan {
        if crate::types::parse_row_input_name(name).is_some() {
            // A name `plan_of` gives is one `set_input` takes
            let _ = at_plan.set_input(name, plan.value);
        }
    }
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
                keep_uncertain_columns(&mut calculated, model);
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

    /// The notes of a workbook's cells, all sheets together
    fn notes(bytes: &[u8]) -> String {
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut notes = String::new();
        for index in 0..archive.len() {
            let mut file = archive.by_index(index).unwrap();
            if file.name().unwrap().starts_with("xl/comments") {
                std::io::Read::read_to_string(&mut file, &mut notes).unwrap();
            }
        }
        notes
    }

    /// E-EXPORT-INCLUDED-UNCERTAIN-COLUMN, written first and seen to fail:
    /// an included table's uncertain column s was written as plain numbers
    /// with no note and no line in the export's list, and with an error in
    /// the main model m was cached 0. By hand: MC.Normal(1, 0.1) is 1 at
    /// plan (its mean), so s is 1, 1 and m = s * n is 1 * 1, 1 * 2 = 1, 2.
    #[test]
    fn an_included_uncertain_column_is_written_at_plan_with_its_note() {
        let include = "_forge_version: \"5.4.0\"\nt:\n  n: [1, 2]\n  s: \"=MC.Normal(1, 0.1)\"\n  m: \"=s * n\"\n";
        let main =
            "_forge_version: \"5.4.0\"\n_includes:\n  - file: inc.yaml\n    as: i\nr:\n  x: 1\n";
        let failing = format!("{main}  missing: {{formula: \"=MATCH(99, {{1, 2}}, 0)\"}}\n");
        for (main, calculates) in [(main.to_string(), true), (failing, false)] {
            let dir = tempfile::TempDir::new().unwrap();
            std::fs::write(dir.path().join("inc.yaml"), include).unwrap();
            std::fs::write(dir.path().join("main.yaml"), &main).unwrap();
            let exported = export_bytes_core(&dir.path().join("main.yaml")).unwrap();
            let warnings = exported.warnings.join("\n");
            assert_eq!(!warnings.contains("does not calculate"), calculates);
            assert!(
                warnings.contains(
                    "i.t.s: written as values (function MC.Normal has no Excel equivalent): \
                     =MC.Normal(1, 0.1)"
                ),
                "{warnings}"
            );
            assert!(
                notes(&exported.bytes).contains("=MC.Normal(1, 0.1)"),
                "{}",
                notes(&exported.bytes)
            );
            let mut book = Xlsx::new(std::io::Cursor::new(exported.bytes)).unwrap();
            let sheet = book.worksheet_range("i.t").unwrap();
            let header: Vec<String> = sheet
                .rows()
                .next()
                .unwrap()
                .iter()
                .map(ToString::to_string)
                .collect();
            let at = |name: &str| header.iter().position(|h| h == name).unwrap();
            let column =
                |c: usize| -> Vec<Data> { sheet.rows().skip(1).map(|r| r[c].clone()).collect() };
            assert_eq!(
                column(at("s")),
                [Data::Float(1.0), Data::Float(1.0)],
                "{main}"
            );
            assert_eq!(
                column(at("m")),
                [Data::Float(1.0), Data::Float(2.0)],
                "{main}"
            );
        }
    }

    /// At any depth: `mid.yaml` sums the uncertain column of the file it
    /// includes, 1 + 1 = 2 at plan by hand, whether or not the main model
    /// calculates
    #[test]
    fn a_nested_uncertain_column_is_at_plan_too() {
        let base = "_forge_version: \"5.4.0\"\nt:\n  n: [1, 2]\n  s: \"=MC.Normal(1, 0.1)\"\n";
        let mid = "_forge_version: \"5.4.0\"\n_includes:\n  - file: base.yaml\n    as: base\ng:\n  total: {formula: \"=SUM(@base.t.s)\"}\n";
        let main =
            "_forge_version: \"5.4.0\"\n_includes:\n  - file: mid.yaml\n    as: m\nr:\n  x: 1\n";
        let failing = format!("{main}  missing: {{formula: \"=MATCH(99, {{1, 2}}, 0)\"}}\n");
        for main in [main.to_string(), failing] {
            let (mut book, _) =
                export(&[("base.yaml", base), ("mid.yaml", mid), ("main.yaml", &main)]);
            let sheet = book.worksheet_range("m.Scalars").unwrap();
            let total = sheet
                .rows()
                .find(|r| r[0] == Data::String("m.g.total".to_string()));
            assert_eq!(
                total.map(|r| r[1].clone()),
                Some(Data::Float(2.0)),
                "{main}"
            );
        }
    }

    mod blind_uncertain_columns {
        //! Blind cases of E-EXPORT-INCLUDED-UNCERTAIN-COLUMN (docs/SESSIONS.md),
        //! written by a fresh agent (Sonnet 5.5, 2026-12-16) from the roadmap
        //! item and ADR-095 alone, as it wrote them (X1 to X12): each figure
        //! by hand in its comment, a plan value being the mean of a Normal,
        //! the midpoint of a Uniform and the mode of a Triangular.

        use super::notes;
        use crate::cli::export_bytes_core;
        use calamine::{Data, Reader, Xlsx};

        const V: &str = "_forge_version: \"5.7.0\"\n";
        const MAIN: &str = "_includes:\n  - file: inc.yaml\n    as: i\n";
        const ERR: &str = "missing: {formula: \"=MATCH(99, {1, 2}, 0)\"}\n";

        struct Exported {
            book: Xlsx<std::io::Cursor<Vec<u8>>>,
            notes: String,
            warnings: Vec<String>,
        }

        /// Export `main.yaml` of `files`, each given without its version line
        fn export(files: &[(&str, &str)]) -> Exported {
            let dir = tempfile::TempDir::new().unwrap();
            for (name, content) in files {
                std::fs::write(dir.path().join(name), format!("{V}{content}")).unwrap();
            }
            let exported = export_bytes_core(&dir.path().join("main.yaml")).unwrap();
            Exported {
                notes: notes(&exported.bytes),
                book: Xlsx::new(std::io::Cursor::new(exported.bytes)).unwrap(),
                warnings: exported.warnings,
            }
        }

        impl Exported {
            /// The values of the column headed `name` on `sheet`
            fn column(&mut self, sheet: &str, name: &str) -> Vec<Data> {
                let range = self.book.worksheet_range(sheet).unwrap();
                let mut rows = range.rows();
                let at = rows
                    .next()
                    .unwrap()
                    .iter()
                    .position(|h| *h == Data::String(name.to_string()))
                    .unwrap();
                rows.map(|r| r[at].clone()).collect()
            }

            /// Column B of the row named `name` in column A, on any sheet
            fn named(&mut self, name: &str) -> Option<Data> {
                let sheets = self.book.sheet_names();
                sheets.iter().find_map(|sheet| {
                    let range = self.book.worksheet_range(sheet).unwrap();
                    let row = range
                        .rows()
                        .find(|r| r[0] == Data::String(name.to_string()))?;
                    Some(row[1].clone())
                })
            }

            fn listed(&self, start: &str, formula: &str) -> bool {
                self.warnings
                    .iter()
                    .any(|w| w.starts_with(start) && w.ends_with(formula))
            }
        }

        fn f(values: &[f64]) -> Vec<Data> {
            values.iter().map(|v| Data::Float(*v)).collect()
        }

        const X1: &str = "t:\n  n: [1, 2]\n  s: \"=MC.Normal(1, 0.1)\"\n  m: \"=s * n\"\n";

        #[test]
        fn x1_x2_basic_include_with_and_without_an_error_in_main() {
            // m = s*n = 1*1, 1*2; s at its mean 1
            for main in [MAIN.to_string(), format!("{MAIN}{ERR}")] {
                let mut x = export(&[("inc.yaml", X1), ("main.yaml", &main)]);
                assert_eq!(x.column("i.t", "n"), f(&[1.0, 2.0]), "{main}");
                assert_eq!(x.column("i.t", "s"), f(&[1.0, 1.0]), "{main}");
                assert_eq!(x.column("i.t", "m"), f(&[1.0, 2.0]), "{main}");
                assert!(x.notes.contains("MC.Normal(1, 0.1)"), "{}", x.notes);
                assert!(x.listed("i.t.s", "MC.Normal(1, 0.1)"), "{:?}", x.warnings);
            }
        }

        #[test]
        fn x3_uniform_negative_and_mixed_sign_rows_main_broken() {
            // midpoint (2+4)/2 = 3; 3*1, 3*2, 3*-1
            let mut x = export(&[
                (
                    "inc.yaml",
                    "t:\n  n: [1, 2, -1]\n  s: \"=MC.Uniform(2, 4)\"\n  m: \"=s * n\"\n",
                ),
                ("main.yaml", &format!("{MAIN}{ERR}")),
            ]);
            assert_eq!(x.column("i.t", "s"), f(&[3.0, 3.0, 3.0]));
            assert_eq!(x.column("i.t", "m"), f(&[3.0, 6.0, -3.0]));
        }

        #[test]
        fn x4_triangular_a_column_of_one_row() {
            // mode 2 (not the mean 3); 2*5 = 10
            for main in [MAIN.to_string(), format!("{MAIN}{ERR}")] {
                let mut x = export(&[
                    (
                        "inc.yaml",
                        "t:\n  n: [5]\n  s: \"=MC.Triangular(1, 2, 6)\"\n  m: \"=s * n\"\n",
                    ),
                    ("main.yaml", &main),
                ]);
                assert_eq!(x.column("i.t", "s"), f(&[2.0]), "{main}");
                assert_eq!(x.column("i.t", "m"), f(&[10.0]), "{main}");
                assert!(x.notes.contains("MC.Triangular(1, 2, 6)"), "{}", x.notes);
            }
        }

        #[test]
        fn x5_zero_plan_value() {
            // mean 0; 0*3, 0*4; a written 0, not an empty cell
            let mut x = export(&[
                (
                    "inc.yaml",
                    "t:\n  n: [3, 4]\n  s: \"=MC.Normal(0, 1)\"\n  m: \"=s * n\"\n",
                ),
                ("main.yaml", &format!("{MAIN}{ERR}")),
            ]);
            assert_eq!(x.column("i.t", "s"), f(&[0.0, 0.0]));
            assert_eq!(x.column("i.t", "m"), f(&[0.0, 0.0]));
            assert!(x.notes.contains("MC.Normal(0, 1)"), "{}", x.notes);
        }

        #[test]
        fn x6_negative_mean_negative_n() {
            // -2*1 = -2; -2*-3 = 6
            let mut x = export(&[
                (
                    "inc.yaml",
                    "t:\n  n: [1, -3]\n  s: \"=MC.Normal(-2, 0.5)\"\n  m: \"=s * n\"\n",
                ),
                ("main.yaml", &format!("{MAIN}{ERR}")),
            ]);
            assert_eq!(x.column("i.t", "s"), f(&[-2.0, -2.0]));
            assert_eq!(x.column("i.t", "m"), f(&[-2.0, 6.0]));
        }

        #[test]
        fn x7_an_empty_cell_at_the_start_or_the_end_read_by_the_row_formula() {
            // An empty cell is 0 in arithmetic (ADR-095 decision 3): 1*0, 1*2
            // and, at the end, 1*2, 1*0
            for (n, m, empty) in [("[null, 2]", [0.0, 2.0], 0), ("[2, null]", [2.0, 0.0], 1)] {
                let mut x = export(&[
                    (
                        "inc.yaml",
                        &format!("t:\n  n: {n}\n  s: \"=MC.Normal(1, 0.1)\"\n  m: \"=s * n\"\n"),
                    ),
                    ("main.yaml", &format!("{MAIN}{ERR}")),
                ]);
                assert_eq!(x.column("i.t", "n")[empty], Data::Empty, "{n}");
                assert_eq!(x.column("i.t", "s"), f(&[1.0, 1.0]), "{n}");
                assert_eq!(x.column("i.t", "m"), f(&m), "{n}");
            }
        }

        #[test]
        fn x8_nested_include_main_mid_base() {
            // Uniform(0, 2) midpoint 1; m = 1, 2, 3; SUM = 6; r = 6 * 2 = 12
            let base = "t:\n  n: [1, 2, 3]\n  s: \"=MC.Uniform(0, 2)\"\n  m: \"=s * n\"\n";
            let mid = "_includes:\n  - file: base.yaml\n    as: b\ng:\n  total: {formula: \"=SUM(@b.t.m)\"}\n";
            let main =
                "_includes:\n  - file: mid.yaml\n    as: i\nr: {formula: \"=@i.g.total * 2\"}\n";
            let mut x = export(&[
                ("base.yaml", base),
                ("mid.yaml", mid),
                ("main.yaml", &format!("{main}{ERR}")),
            ]);
            assert_eq!(x.named("i.g.total"), Some(Data::Float(6.0)));
            // X8b: the main model calculates too
            let mut x = export(&[("base.yaml", base), ("mid.yaml", mid), ("main.yaml", main)]);
            assert_eq!(x.named("i.g.total"), Some(Data::Float(6.0)));
            assert_eq!(x.named("r"), Some(Data::Float(12.0)));
        }

        #[test]
        fn x9_sum_and_average_of_the_column_in_the_include_and_in_main() {
            // four rows of 10: SUM 40, AVERAGE 10 (Excel's SUM, AVERAGE pages)
            let inc = "t:\n  n: [1, 2, 3, 4]\n  s: \"=MC.Normal(10, 2)\"\ng:\n  sum_s: {formula: \"=SUM(t.s)\"}\n  avg_s: {formula: \"=AVERAGE(t.s)\"}\n";
            let main = format!("{MAIN}ms: {{formula: \"=SUM(@i.t.s)\"}}\n");
            let mut x = export(&[("inc.yaml", inc), ("main.yaml", &main)]);
            assert_eq!(x.named("i.g.sum_s"), Some(Data::Float(40.0)));
            assert_eq!(x.named("i.g.avg_s"), Some(Data::Float(10.0)));
            assert_eq!(x.named("ms"), Some(Data::Float(40.0)));
            let mut x = export(&[("inc.yaml", inc), ("main.yaml", &format!("{main}{ERR}"))]);
            assert_eq!(x.named("i.g.sum_s"), Some(Data::Float(40.0)));
            assert_eq!(x.named("i.g.avg_s"), Some(Data::Float(10.0)));
        }

        #[test]
        fn x10_two_distribution_columns_and_a_column_that_reads_both() {
            // midpoint 5; mode 3; 5+3 = 8
            let mut x = export(&[
                (
                    "inc.yaml",
                    "t:\n  n: [1, 1]\n  a: \"=MC.Uniform(0, 10)\"\n  b: \"=MC.Triangular(0, 3, 9)\"\n  c: \"=a + b\"\n",
                ),
                ("main.yaml", &format!("{MAIN}{ERR}")),
            ]);
            assert_eq!(x.column("i.t", "a"), f(&[5.0, 5.0]));
            assert_eq!(x.column("i.t", "b"), f(&[3.0, 3.0]));
            assert_eq!(x.column("i.t", "c"), f(&[8.0, 8.0]));
            assert!(x.notes.contains("MC.Uniform(0, 10)"), "{}", x.notes);
            assert!(x.notes.contains("MC.Triangular(0, 3, 9)"), "{}", x.notes);
            assert!(x.listed("i.t.a", "MC.Uniform(0, 10)"), "{:?}", x.warnings);
            assert!(
                x.listed("i.t.b", "MC.Triangular(0, 3, 9)"),
                "{:?}",
                x.warnings
            );
        }

        #[test]
        fn x11_an_uncertain_scalar_in_an_include_main_broken() {
            // plan = mean 5; 5*2 = 10
            let mut x = export(&[
                (
                    "inc.yaml",
                    "g:\n  x: {formula: \"=MC.Normal(5, 1)\"}\n  y: {formula: \"=x * 2\"}\n",
                ),
                ("main.yaml", &format!("{MAIN}{ERR}")),
            ]);
            assert_eq!(x.named("i.g.x"), Some(Data::Float(5.0)));
            assert_eq!(x.named("i.g.y"), Some(Data::Float(10.0)));
        }

        #[test]
        fn x12_control_an_uncertain_column_of_the_main_model() {
            // as X1
            let mut x = export(&[("main.yaml", X1)]);
            assert_eq!(x.column("t", "s"), f(&[1.0, 1.0]));
            assert_eq!(x.column("t", "m"), f(&[1.0, 2.0]));
            assert!(x.notes.contains("MC.Normal(1, 0.1)"), "{}", x.notes);
            assert!(x.listed("t.s", "MC.Normal(1, 0.1)"), "{:?}", x.warnings);
        }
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
