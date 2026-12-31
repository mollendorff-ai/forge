//! `@namespace.path`: values and tables of included files, calculated
//! before the model, and what a formula that reads them is told when they
//! do not fit.

use super::{column_values, evaluator, scalar_value, ArrayCalculator};
use crate::error::{ForgeError, ForgeResult};

/// What the included files give a formula: their scalars as
/// `@namespace.path` with their values, and their tables.
pub(super) type Included = (Vec<(String, evaluator::Value)>, Vec<IncludedTable>);

/// A table of an included file, calculated.
#[derive(Debug, Clone)]
pub(super) struct IncludedTable {
    /// `@namespace.table`
    pub(super) name: String,
    /// The file, as its `_includes` entry names it
    pub(super) file: String,
    /// Each column's values
    pub(super) columns: Vec<(String, Vec<evaluator::Value>)>,
}

impl ArrayCalculator {
    /// The scalars of every included file, as `@namespace.path` with their
    /// values, and its tables as `@namespace.table`. Each included model is
    /// calculated first, with its own includes, so a value or column an
    /// included file defines by formula is available. Namespaces are taken in
    /// name order, so an error is the same on every run.
    pub(super) fn included_values(&mut self) -> ForgeResult<Included> {
        let mut namespaces: Vec<String> = self.model.resolved_includes.keys().cloned().collect();
        namespaces.sort();
        let mut values = Vec::new();
        let mut tables = Vec::new();
        for namespace in &namespaces {
            let resolved = self
                .model
                .resolved_includes
                .get_mut(namespace)
                .expect(super::KEPT);
            // Copied, unless the caller does not read the included models
            // back (see `ArrayCalculator::leaving_included_models`)
            let model = if self.keeps_included_models {
                resolved.model.clone()
            } else {
                std::mem::take(&mut resolved.model)
            };
            let mut calculator = Self::with_plan(model, self.plan.include(namespace));
            calculator.keeps_included_models = self.keeps_included_models;
            let calculated = calculator.calculate_all().map_err(|e| {
                let reason = match e {
                    ForgeError::Eval(msg) => msg,
                    other => other.to_string(),
                };
                ForgeError::Eval(format!(
                    "included file '{}' (as {namespace}): {reason}",
                    resolved.include.file
                ))
            })?;
            for (path, var) in &calculated.scalars {
                if let Some(value) = scalar_value(var) {
                    values.push((format!("@{namespace}.{path}"), value));
                }
            }
            for (name, table) in &calculated.tables {
                tables.push(IncludedTable {
                    name: format!("@{namespace}.{name}"),
                    file: resolved.include.file.clone(),
                    columns: table
                        .columns
                        .iter()
                        .map(|(col, c)| (col.clone(), column_values(&c.values)))
                        .collect(),
                });
            }
            // The model given back holds the included file calculated, so
            // that a caller reads its results (F-STUDIO-INCLUDED-RESULTS)
            if self.keeps_included_models {
                resolved.model = calculated;
            }
        }
        Ok((values, tables))
    }

    /// The evaluator's row count mismatch for a column of an included table,
    /// said with both files: a row formula pairs the rows of the two tables
    /// one by one. Any other error is returned as it is.
    pub(super) fn explain_included_mismatch(
        &self,
        err: ForgeError,
        table_name: &str,
    ) -> ForgeError {
        let ForgeError::Eval(msg) = &err else {
            return err;
        };
        let Some(at) = msg.find("Row count mismatch: @") else {
            return err;
        };
        let rest = &msg[at + "Row count mismatch: ".len()..];
        let parsed = rest.split_once(" has ").and_then(|(word, counts)| {
            let (rows, expected) = counts.split_once(" rows but expected ")?;
            let expected: String = expected.chars().take_while(char::is_ascii_digit).collect();
            Some((
                word,
                rows.parse::<usize>().ok()?,
                expected.parse::<usize>().ok()?,
            ))
        });
        let Some((word, rows, expected)) = parsed else {
            return err;
        };
        let file = word
            .strip_prefix('@')
            .and_then(|r| r.rsplit_once('.'))
            .and_then(|(table, _)| {
                let table = format!("@{table}");
                self.included_tables.iter().find(|t| t.name == table)
            })
            .map_or_else(|| "an included file".to_string(), |t| t.file.clone());
        let here = self
            .model
            .source
            .as_ref()
            .and_then(|p| p.file_name())
            .map_or_else(
                || "this model".to_string(),
                |f| f.to_string_lossy().into_owned(),
            );
        ForgeError::Eval(format!(
            "{word} has {rows} rows (in {file}), but table '{table_name}' has {expected} \
             (in {here}); a row formula pairs their rows one by one, so they must have as \
             many. To read one row whatever the lengths, use INDEX({word}, n); for a total, \
             put SUM({word}) in a scalar and use that"
        ))
    }
}

#[cfg(test)]
mod tests {
    //! Tests for `@namespace.path`: formulas that read values from included files

    use crate::types::ParsedModel;
    use std::path::Path;

    /// Write `files` into a temp directory and calculate `main.yaml`.
    fn calculate(files: &[(&str, &str)]) -> Result<ParsedModel, String> {
        let dir = tempfile::TempDir::new().unwrap();
        for (name, content) in files {
            std::fs::write(dir.path().join(name), content).unwrap();
        }
        calculate_at(&dir.path().join("main.yaml"))
    }

    fn calculate_at(path: &Path) -> Result<ParsedModel, String> {
        let model = crate::parser::parse_model(path).expect("the model parses");
        super::ArrayCalculator::new(model)
            .calculate_all()
            .map_err(|e| e.to_string())
    }

    const RATES: &str = r#"
_forge_version: "5.0.0"
fx:
  usd_eur:
    value: 0.92
  eur_usd:
    value: null
    formula: "=1 / fx.usd_eur"
"#;

    fn main_with(body: &str) -> String {
        format!(
            "_forge_version: \"5.0.0\"\n_includes:\n  - file: rates.yaml\n    as: rates\n{body}"
        )
    }

    /// E-MONTE-CARLO-SPEED: a calculator that leaves the included models
    /// out gives the same scalars and tables; the model it gives back holds
    /// an empty model for the included file, where the other keeps it
    #[test]
    fn leaving_the_included_models_gives_the_same_results() {
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::write(dir.path().join("rates.yaml"), RATES).unwrap();
        let main =
            main_with("s:\n  eur:\n    value: null\n    formula: \"=1000 * @rates.fx.eur_usd\"\n");
        std::fs::write(dir.path().join("main.yaml"), main).unwrap();
        let model = crate::parser::parse_model(&dir.path().join("main.yaml")).unwrap();
        let kept = super::ArrayCalculator::new(model.clone())
            .calculate_all()
            .unwrap();
        let left = super::ArrayCalculator::new(model)
            .leaving_included_models()
            .calculate_all()
            .unwrap();
        // 1000 / 0.92, by hand
        let eur = left.scalars["s.eur"].value.unwrap();
        assert!((eur - 1000.0 / 0.92).abs() < 1e-9, "{eur}");
        assert_eq!(
            format!("{:?} {:?}", left.scalars, left.tables),
            format!("{:?} {:?}", kept.scalars, kept.tables)
        );
        assert!(left.resolved_includes["rates"].model.scalars.is_empty());
        assert_eq!(kept.resolved_includes["rates"].model.scalars.len(), 2);
    }

    #[test]
    fn scalar_formula_reads_an_included_value() {
        let main = main_with(
            "s:\n  amount:\n    value: 1000\n  eur:\n    value: null\n    formula: \"=s.amount * @rates.fx.usd_eur\"\n",
        );
        let model = calculate(&[("main.yaml", &main), ("rates.yaml", RATES)]).unwrap();
        assert_eq!(model.scalars["s.eur"].value, Some(920.0));
    }

    #[test]
    fn included_formulas_are_calculated_first() {
        // fx.eur_usd has a formula in the included file and no stored value
        let main = main_with("s:\n  r:\n    value: null\n    formula: \"=@rates.fx.eur_usd\"\n");
        let model = calculate(&[("main.yaml", &main), ("rates.yaml", RATES)]).unwrap();
        let r = model.scalars["s.r"].value.unwrap();
        assert!((r - 1.0 / 0.92).abs() < 1e-12, "{r}");
    }

    #[test]
    fn row_formula_reads_an_included_value() {
        let main = main_with("t:\n  usd: [10, 20, 30]\n  eur: \"=usd * @rates.fx.usd_eur\"\n");
        let model = calculate(&[("main.yaml", &main), ("rates.yaml", RATES)]).unwrap();
        let eur = numbers(&model, "t", "eur");
        assert_eq!(eur.len(), 3);
        for (got, want) in eur.iter().zip([10.0 * 0.92, 20.0 * 0.92, 30.0 * 0.92]) {
            assert!((got - want).abs() < 1e-12, "{eur:?}");
        }
    }

    #[test]
    fn nested_includes_resolve() {
        let base = "_forge_version: \"5.0.0\"\ncosts:\n  fee:\n    value: 0.005\n";
        let rates = "_forge_version: \"5.0.0\"\n_includes:\n  - file: base.yaml\n    as: base\nfx:\n  spread:\n    value: null\n    formula: \"=@base.costs.fee * 2\"\n";
        let main = main_with("s:\n  x:\n    value: null\n    formula: \"=@rates.fx.spread\"\n");
        let model = calculate(&[
            ("main.yaml", &main),
            ("rates.yaml", rates),
            ("base.yaml", base),
        ])
        .unwrap();
        assert_eq!(model.scalars["s.x"].value, Some(0.01));
    }

    #[test]
    fn group_named_like_the_namespace_is_not_a_cycle() {
        // `rates.usd` reads `@rates.fx.usd_eur`; without the `@` kept in the word,
        // the dependency scan would read `rates...` and could find a false cycle.
        let main = main_with(
            "rates:\n  usd:\n    value: null\n    formula: \"=@rates.fx.usd_eur * 100\"\n",
        );
        let model = calculate(&[("main.yaml", &main), ("rates.yaml", RATES)]).unwrap();
        assert_eq!(model.scalars["rates.usd"].value, Some(92.0));
    }

    #[test]
    fn unknown_included_value_says_what_is_missing() {
        let main = main_with("s:\n  x:\n    value: null\n    formula: \"=@rates.fx.nope\"\n");
        let err = calculate(&[("main.yaml", &main), ("rates.yaml", RATES)]).unwrap_err();
        assert!(
            err.contains("Unknown included value: @rates.fx.nope"),
            "{err}"
        );
        assert!(err.contains("`as: rates`"), "{err}");
    }

    #[test]
    fn reference_without_an_include_is_an_error() {
        let main = "_forge_version: \"5.0.0\"\ns:\n  x:\n    value: null\n    formula: \"=@rates.fx.usd_eur\"\n";
        let err = calculate(&[("main.yaml", main)]).unwrap_err();
        assert!(
            err.contains("Unknown included value: @rates.fx.usd_eur"),
            "{err}"
        );
    }

    #[test]
    fn failing_included_formula_names_the_file() {
        let bad = "_forge_version: \"5.0.0\"\nfx:\n  r:\n    value: null\n    formula: \"=1/0\"\n";
        let main = main_with("s:\n  x:\n    value: null\n    formula: \"=@rates.fx.r\"\n");
        let err = calculate(&[("main.yaml", &main), ("rates.yaml", bad)]).unwrap_err();
        assert!(
            err.contains("included file 'rates.yaml' (as rates)"),
            "{err}"
        );
        assert!(err.contains("Division by zero"), "{err}");
        assert_eq!(err.matches("Formula evaluation error").count(), 1, "{err}");
    }

    /// An included file with a price table, whose `with_tax` column is a formula
    /// that reads one of the file's own scalars.
    const PRICES: &str = r#"
_forge_version: "5.1.0"
tax:
  rate: 0.15
list:
  item: ["flour", "sesame", "salt"]
  per_kg: [1.15, 9.40, 0.80]
  with_tax: "=per_kg * (1 + tax.rate)"
"#;

    fn order(body: &str) -> String {
        format!(
            "_forge_version: \"5.1.0\"\n_includes:\n  - file: prices.yaml\n    as: prices\n{body}"
        )
    }

    fn numbers(model: &ParsedModel, table: &str, column: &str) -> Vec<f64> {
        model.tables[table].columns[column]
            .values
            .numbers()
            .expect("a column of numbers")
            .into_owned()
    }

    /// Checked outside Forge: 120 kg x 1.15 x 1.15, 6 x 9.40 x 1.15, 3 x 0.80 x 1.15.
    #[test]
    fn row_formula_reads_a_column_of_an_included_table() {
        let main = order(
            "order:\n  kg: [120, 6, 3]\n  cost: \"=kg * @prices.list.with_tax\"\n  raw: \"=kg * @prices.list.per_kg\"\n",
        );
        let model = calculate(&[("main.yaml", &main), ("prices.yaml", PRICES)]).unwrap();
        let cost = numbers(&model, "order", "cost");
        for (got, want) in cost.iter().zip([158.7, 64.86, 2.76]) {
            assert!((got - want).abs() < 1e-9, "{cost:?}");
        }
        let raw = numbers(&model, "order", "raw");
        for (got, want) in raw.iter().zip([138.0, 56.4, 2.4]) {
            assert!((got - want).abs() < 1e-9, "{raw:?}");
        }
    }

    #[test]
    fn scalar_formulas_aggregate_and_index_an_included_column() {
        let main = order(
            "total:\n  sum:\n    formula: \"=SUM(@prices.list.per_kg)\"\n  dearest:\n    formula: \"=MAX(@prices.list.with_tax)\"\n  salt:\n    formula: \"=INDEX(@prices.list.per_kg, MATCH(\\\"salt\\\", @prices.list.item, 0))\"\n",
        );
        let model = calculate(&[("main.yaml", &main), ("prices.yaml", PRICES)]).unwrap();
        assert!((model.scalars["total.sum"].value.unwrap() - 11.35).abs() < 1e-12);
        assert!((model.scalars["total.dearest"].value.unwrap() - 10.81).abs() < 1e-12);
        assert_eq!(model.scalars["total.salt"].value, Some(0.8));
    }

    /// A row formula pairs rows one by one: a column of another length is an
    /// error that names both files and says what to do instead.
    #[test]
    fn an_included_column_of_another_length_names_both_files() {
        let main = order("order:\n  kg: [120, 6]\n  cost: \"=kg * @prices.list.per_kg\"\n");
        let err = calculate(&[("main.yaml", &main), ("prices.yaml", PRICES)]).unwrap_err();
        for part in [
            "order.cost",
            "@prices.list.per_kg has 3 rows (in prices.yaml)",
            "table 'order' has 2 (in main.yaml)",
            "INDEX(@prices.list.per_kg, n)",
        ] {
            assert!(err.contains(part), "missing {part}: {err}");
        }
        // A lookup reads the whole column, so the lengths do not matter there
        let main =
            order("order:\n  kg: [120, 6]\n  flour: \"=kg * INDEX(@prices.list.per_kg, 1)\"\n");
        let model = calculate(&[("main.yaml", &main), ("prices.yaml", PRICES)]).unwrap();
        let flour = numbers(&model, "order", "flour");
        assert!(
            (flour[0] - 138.0).abs() < 1e-9 && (flour[1] - 6.9).abs() < 1e-9,
            "{flour:?}"
        );
    }

    #[test]
    fn an_unknown_included_column_is_an_error() {
        let main = order("order:\n  kg: [1, 2, 3]\n  cost: \"=kg * @prices.list.nope\"\n");
        let err = calculate(&[("main.yaml", &main), ("prices.yaml", PRICES)]).unwrap_err();
        assert!(
            err.contains("Unknown included value: @prices.list.nope"),
            "{err}"
        );
    }

    /// An included file that cannot be calculated for a reason other than a
    /// formula's error says so, with the file; a scalar it gives no value is
    /// no value to read
    #[test]
    fn an_included_cycle_and_an_included_scalar_without_a_value() {
        let cycle = "_forge_version: \"5.0.0\"\nfx:\n  a:\n    value: null\n    formula: \"=fx.b\"\n  b:\n    value: null\n    formula: \"=fx.a\"\n";
        let main = main_with("s:\n  x:\n    value: null\n    formula: \"=@rates.fx.a\"\n");
        let err = calculate(&[("main.yaml", &main), ("rates.yaml", cycle)]).unwrap_err();
        assert!(
            err.contains("included file 'rates.yaml' (as rates): Circular dependency"),
            "{err}"
        );
        assert!(err.contains("fx.a, fx.b depend on each other"), "{err}");
        let empty = "_forge_version: \"5.0.0\"\nfx:\n  none:\n    value: null\n";
        let main = main_with("s:\n  x:\n    value: null\n    formula: \"=@rates.fx.none\"\n");
        let err = calculate(&[("main.yaml", &main), ("rates.yaml", empty)]).unwrap_err();
        assert!(
            err.contains("Unknown included value: @rates.fx.none"),
            "{err}"
        );
    }

    /// Only the evaluator's row count mismatch of an included column is
    /// explained; any other error, or a mismatch it cannot read, is passed
    /// on as it is. A column of no included table, and a model read from no
    /// file, are named as such
    #[test]
    fn only_a_readable_mismatch_of_an_included_column_is_explained() {
        use crate::error::ForgeError;
        let calc = super::ArrayCalculator::new(ParsedModel::new());
        let explain = |err: ForgeError| calc.explain_included_mismatch(err, "order").to_string();
        let eval = |msg: &str| ForgeError::Eval(msg.to_string());
        assert_eq!(
            explain(ForgeError::Parse("bad".into())),
            ForgeError::Parse("bad".into()).to_string()
        );
        for unread in [
            "Division by zero",
            "Row count mismatch: @p.l.c 3 rows",
            "Row count mismatch: @p.l.c has 3 rows",
            "Row count mismatch: @p.l.c has three rows but expected 2",
            "Row count mismatch: @p.l.c has 3 rows but expected two",
        ] {
            assert_eq!(explain(eval(unread)), eval(unread).to_string(), "{unread}");
        }
        let explained = explain(eval("Row count mismatch: @p.l.c has 3 rows but expected 2"));
        assert!(
            explained.contains(
                "@p.l.c has 3 rows (in an included file), but table 'order' has 2 (in this model)"
            ),
            "{explained}"
        );
    }
}
