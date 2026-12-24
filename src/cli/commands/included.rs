//! An included file's scalars in `calculate`'s answer, as `@namespace.path`
//! (F-STUDIO-INCLUDED-RESULTS): Studio's cards, `forge_calculate` and REST
//! read them by the paths a formula reads them by.

use crate::types::{ParsedModel, Variable};

/// Each scalar of each file `model` includes, calculated, as
/// `@namespace.path`: in the order of `_includes`, and each file's in its
/// own order. A file its included file includes is that file's to answer.
pub(super) fn included_scalars(model: &ParsedModel) -> impl Iterator<Item = (String, &Variable)> {
    model.includes.iter().flat_map(|include| {
        model
            .resolved_includes
            .get(&include.namespace)
            .into_iter()
            .flat_map(|resolved| &resolved.model.scalars)
            .map(|(name, var)| (format!("@{}.{name}", include.namespace), var))
    })
}

#[cfg(test)]
mod tests {
    //! The bagel's case as reported, then the blind cases of ADR-090, as a
    //! fresh agent wrote them from the roadmap item and `--help` alone, each
    //! figure by hand.

    use super::super::{calculate, calculate_core, results::CalculationResult};
    use crate::cli::console::capture;
    use std::path::{Path, PathBuf};

    /// Each file written in a folder of its own; the first is the model.
    fn files(dir: &Path, files: &[(&str, &str)]) -> PathBuf {
        for (name, text) in files {
            std::fs::write(dir.join(name), text).unwrap();
        }
        dir.join(files[0].0)
    }

    /// `main` calculated, without writing, under `scenario`.
    fn calculated(given: &[(&str, &str)], scenario: Option<&str>) -> CalculationResult {
        let dir = tempfile::tempdir().unwrap();
        let main = files(dir.path(), given);
        calculate_core(&main, true, scenario).unwrap()
    }

    /// Each path's value in the answer, within the last of 15 digits.
    fn holds(answer: &CalculationResult, expected: &[(&str, f64)]) {
        for (path, value) in expected {
            let got = answer.scalars.get(*path).copied().flatten();
            let close = got.is_some_and(|g| (g - value).abs() <= 1e-12 * value.abs().max(1.0));
            assert!(
                close,
                "{path}: {got:?}, by hand {value}; {:?}",
                answer.scalars
            );
        }
    }

    /// Reported 2026-12-18 (Remy, rc.51): Studio showed the bagel's loaded
    /// wage as a dash. By hand, from costs.yaml: `loaded_wage` = 18.50 *
    /// (1 + 0.15) = 21.275; under `flour_shock` the scenario's flour price,
    /// 1.70, and not the file's 1.15.
    #[test]
    fn an_included_files_results_are_in_the_answer() {
        let bagel = Path::new("examples/bagel/bagel.yaml");
        let plan = calculate_core(bagel, true, None).unwrap();
        holds(
            &plan,
            &[
                ("@costs.labour.loaded_wage", 21.275),
                ("@costs.ingredients.flour_per_kg", 1.15),
                ("year.profit", 786.320_361_712_362),
            ],
        );
        let shock = calculate_core(bagel, true, Some("flour_shock")).unwrap();
        holds(&shock, &[("@costs.ingredients.flour_per_kg", 1.7)]);
        let (result, captured) = capture(|c| calculate(c, bagel, true, false, None, false, &[]));
        result.unwrap();
        let out = captured.out;
        assert!(
            out.contains("@costs.labour.loaded_wage = 21.275\n"),
            "{out}"
        );
    }

    /// Blind case 1: an included file with only inputs, listed after the
    /// model's own in the file's order. 500 - 20 = 480.
    #[test]
    fn blind_an_included_file_of_inputs_only() {
        let answer = calculated(
            &[
                (
                    "main.yaml",
                    "_forge_version: \"5.7.0\"\n_includes:\n  - file: inputs.yaml\n    as: inp\nplan:\n  span:\n    formula: \"=@inp.limits.max_units - @inp.limits.min_units\"\n",
                ),
                (
                    "inputs.yaml",
                    "_forge_version: \"5.7.0\"\nlimits:\n  max_units: 500\n  min_units: 20\n",
                ),
            ],
            None,
        );
        holds(
            &answer,
            &[
                ("plan.span", 480.0),
                ("@inp.limits.max_units", 500.0),
                ("@inp.limits.min_units", 20.0),
            ],
        );
        let order: Vec<&String> = answer.scalars.keys().collect();
        assert_eq!(
            order,
            [
                "plan.span",
                "@inp.limits.max_units",
                "@inp.limits.min_units"
            ]
        );
    }

    /// Blind case 2: an included formula with no stored value reads its own
    /// file's scalars. 18.50 * 1.15 = 21.275; 8 * 21.275 = 170.2.
    #[test]
    fn blind_an_included_formula_with_no_stored_value() {
        let answer = calculated(
            &[
                (
                    "main.yaml",
                    "_forge_version: \"5.7.0\"\n_includes:\n  - file: costs.yaml\n    as: costs\nshift:\n  hours: 8\n  pay:\n    formula: \"=hours * @costs.labour.loaded_wage\"\n",
                ),
                (
                    "costs.yaml",
                    "_forge_version: \"5.7.0\"\nlabour:\n  wage_per_hour: 18.50\n  payroll_load: 0.15\n  loaded_wage:\n    formula: \"=wage_per_hour * (1 + payroll_load)\"\n",
                ),
            ],
            None,
        );
        holds(
            &answer,
            &[
                ("@costs.labour.wage_per_hour", 18.5),
                ("@costs.labour.payroll_load", 0.15),
                ("@costs.labour.loaded_wage", 21.275),
                ("shift.pay", 170.2),
            ],
        );
    }

    /// Blind case 3: two included files, in the order of `_includes` (b.yaml
    /// first). 1000 * 0.2 + 15 * 4 = 260.
    #[test]
    fn blind_two_included_files_in_the_order_of_includes() {
        let answer = calculated(
            &[
                (
                    "main.yaml",
                    "_forge_version: \"5.7.0\"\n_includes:\n  - file: b.yaml\n    as: fees\n  - file: a.yaml\n    as: tax\nnet:\n  cost:\n    formula: \"=@tax.tax.due + @fees.fees.total\"\n",
                ),
                (
                    "a.yaml",
                    "_forge_version: \"5.7.0\"\ntax:\n  rate: 0.2\n  base: 1000\n  due:\n    formula: \"=base * rate\"\n",
                ),
                (
                    "b.yaml",
                    "_forge_version: \"5.7.0\"\nfees:\n  flat: 15\n  count: 4\n  total:\n    formula: \"=flat * count\"\n",
                ),
            ],
            None,
        );
        holds(
            &answer,
            &[
                ("net.cost", 260.0),
                ("@fees.fees.flat", 15.0),
                ("@fees.fees.count", 4.0),
                ("@fees.fees.total", 60.0),
                ("@tax.tax.rate", 0.2),
                ("@tax.tax.base", 1000.0),
                ("@tax.tax.due", 200.0),
            ],
        );
        let order: Vec<&String> = answer.scalars.keys().collect();
        assert_eq!(
            order,
            [
                "net.cost",
                "@fees.fees.flat",
                "@fees.fees.count",
                "@fees.fees.total",
                "@tax.tax.rate",
                "@tax.tax.base",
                "@tax.tax.due"
            ]
        );
    }

    /// Blind case 4: the same name in the model and an included file, each
    /// its own. 0.5 * 2 = 1; 0.5 + 0.10 = 0.6; the included 0.10 * 3 = 0.3.
    #[test]
    fn blind_the_same_name_in_the_model_and_an_included_file() {
        let answer = calculated(
            &[
                (
                    "main.yaml",
                    "_forge_version: \"5.7.0\"\n_includes:\n  - file: inc.yaml\n    as: inc\nrates:\n  base: 0.50\n  doubled:\n    formula: \"=base * 2\"\nmix:\n  sum:\n    formula: \"=rates.base + @inc.rates.base\"\n",
                ),
                (
                    "inc.yaml",
                    "_forge_version: \"5.7.0\"\nrates:\n  base: 0.10\n  top:\n    formula: \"=base * 3\"\n",
                ),
            ],
            None,
        );
        holds(
            &answer,
            &[
                ("rates.base", 0.5),
                ("rates.doubled", 1.0),
                ("mix.sum", 0.6),
                ("@inc.rates.base", 0.1),
                ("@inc.rates.top", 0.3),
            ],
        );
    }

    const SHOCK_MAIN: &str = "_forge_version: \"5.7.0\"\n_includes:\n  - file: costs.yaml\n    as: costs\nbatches:\n  count: 10\n  flour_total:\n    formula: \"=count * @costs.ingredients.batch_flour_cost\"\nscenarios:\n  shock:\n    probability: 1\n    description: Flour up\n    scalars:\n      \"@costs.ingredients.flour_per_kg\": 1.70\n";
    const SHOCK_COSTS: &str = "_forge_version: \"5.7.0\"\ningredients:\n  flour_per_kg: 1.15\n  kg_per_batch: 20\n  batch_flour_cost:\n    formula: \"=flour_per_kg * kg_per_batch\"\n";

    /// Blind case 5: a scenario sets an included input, and the included
    /// formula that reads it follows. Plan: 1.15 * 20 = 23, 10 * 23 = 230;
    /// shock: 1.70 * 20 = 34, 10 * 34 = 340.
    #[test]
    fn blind_a_scenario_of_an_included_input_moves_its_formula() {
        let given = [("main.yaml", SHOCK_MAIN), ("costs.yaml", SHOCK_COSTS)];
        holds(
            &calculated(&given, None),
            &[
                ("@costs.ingredients.flour_per_kg", 1.15),
                ("@costs.ingredients.kg_per_batch", 20.0),
                ("@costs.ingredients.batch_flour_cost", 23.0),
                ("batches.flour_total", 230.0),
            ],
        );
        holds(
            &calculated(&given, Some("shock")),
            &[
                ("@costs.ingredients.flour_per_kg", 1.7),
                ("@costs.ingredients.kg_per_batch", 20.0),
                ("@costs.ingredients.batch_flour_cost", 34.0),
                ("batches.flour_total", 340.0),
            ],
        );
    }

    /// Blind case 6: a zero input and a formula that gives zero are listed
    /// as 0. 1 - 0.15 + 0 = 0.85; 0.15 - 0.15 = 0; 200 * 0.85 = 170.
    #[test]
    fn blind_an_included_zero_is_listed_as_zero() {
        let answer = calculated(
            &[
                (
                    "main.yaml",
                    "_forge_version: \"5.7.0\"\n_includes:\n  - file: inc.yaml\n    as: inc\norder:\n  list_price: 200\n  final:\n    formula: \"=list_price * @inc.terms.net_factor\"\n",
                ),
                (
                    "inc.yaml",
                    "_forge_version: \"5.7.0\"\nterms:\n  discount: 0.15\n  surcharge: 0\n  net_factor:\n    formula: \"=1 - discount + surcharge\"\n  zero_formula:\n    formula: \"=discount - discount\"\n",
                ),
            ],
            None,
        );
        holds(
            &answer,
            &[
                ("@inc.terms.discount", 0.15),
                ("@inc.terms.surcharge", 0.0),
                ("@inc.terms.net_factor", 0.85),
                ("@inc.terms.zero_formula", 0.0),
                ("order.final", 170.0),
            ],
        );
    }

    /// Blind case 7: booleans of an included file are answered as the
    /// model's own are (the agent's question: whichever way the model's own
    /// go, the included ones go the same). 150 > 100 is TRUE. Format 5.7.0
    /// takes no `true` input, so `active` is 1, as the maintainer agreed on
    /// 2026-12-18; it has no text scalar either (`="Standard"` is "result is
    /// not a number"), and the agent made its text figures ("Standard",
    /// "on", "Standard-on") hang on the format taking one, so they are not
    /// held here. The model reads the size: 150.
    #[test]
    fn blind_an_included_files_booleans_as_the_models_own() {
        let flags = "flags:\n  active: 1\n  big:\n    formula: \"=size > 100\"\n  size: 150\n";
        let answer = calculated(
            &[
                (
                    "main.yaml",
                    "_forge_version: \"5.7.0\"\n_includes:\n  - file: inc.yaml\n    as: inc\nout:\n  size:\n    formula: \"=@inc.flags.size\"\n",
                ),
                ("inc.yaml", &format!("_forge_version: \"5.7.0\"\n{flags}")),
            ],
            None,
        );
        let own = calculated(
            &[("own.yaml", &format!("_forge_version: \"5.7.0\"\n{flags}"))],
            None,
        );
        holds(
            &answer,
            &[
                ("out.size", 150.0),
                ("@inc.flags.size", 150.0),
                ("@inc.flags.active", 1.0),
                ("@inc.flags.big", 1.0),
            ],
        );
        for name in ["active", "big", "size"] {
            let (path, inc) = (format!("flags.{name}"), format!("@inc.flags.{name}"));
            assert_eq!(answer.scalars.get(&inc), own.scalars.get(&path), "{name}");
            assert_eq!(answer.kinds.get(&inc), own.kinds.get(&path), "{name}");
        }
    }

    /// Blind case 8: an include inside an include. The model lists its own
    /// includes' scalars, and not the third file's, which it cannot name
    /// (the agent's expectation, written as its question). 0.25 * 4 = 1;
    /// 1 + 7 = 8. `value` is a reserved key, so the maintainer agreed on
    /// 2026-12-18 to name the result `total`, its figure unchanged.
    #[test]
    fn blind_an_include_inside_an_include() {
        let answer = calculated(
            &[
                (
                    "main.yaml",
                    "_forge_version: \"5.7.0\"\n_includes:\n  - file: mid.yaml\n    as: mid\ntop:\n  total:\n    formula: \"=@mid.mid.scaled + @mid.mid.plain\"\n",
                ),
                (
                    "mid.yaml",
                    "_forge_version: \"5.7.0\"\n_includes:\n  - file: base.yaml\n    as: base\nmid:\n  scaled:\n    formula: \"=@base.core.rate * 4\"\n  plain: 7\n",
                ),
                ("base.yaml", "_forge_version: \"5.7.0\"\ncore:\n  rate: 0.25\n"),
            ],
            None,
        );
        holds(
            &answer,
            &[
                ("top.total", 8.0),
                ("@mid.mid.scaled", 1.0),
                ("@mid.mid.plain", 7.0),
            ],
        );
        assert!(
            !answer.scalars.contains_key("@base.core.rate"),
            "{:?}",
            answer.scalars
        );
    }

    const INCLUDED_PRICES: &str = "_forge_version: \"5.7.0\"\nfee:\n  flat: 5\nprices:\n  per_kg: [2, 3, 4]\n  total:\n    formula: \"=per_kg * 2\"\n  grand:\n    formula: \"=SUM(total)\"\n";

    /// Blind case 9: an included table's columns are not scalars, as the
    /// model's own are not (the agent's expectation, written as its
    /// question); its scalars are. 2 * 2 + 3 * 2 + 4 * 2 = 18; 18 + 5 = 23.
    /// `grand` inside the table is a column, 18 in each row (the agent's
    /// fallback, agreed by the maintainer on 2026-12-18).
    #[test]
    fn blind_an_included_table_is_not_in_the_scalars() {
        let answer = calculated(
            &[
                (
                    "main.yaml",
                    "_forge_version: \"5.7.0\"\n_includes:\n  - file: inc.yaml\n    as: inc\nsum:\n  all:\n    formula: \"=SUM(@inc.prices.total) + @inc.fee.flat\"\n",
                ),
                (
                    "inc.yaml",
                    INCLUDED_PRICES,
                ),
            ],
            None,
        );
        holds(&answer, &[("sum.all", 23.0), ("@inc.fee.flat", 5.0)]);
        assert!(
            !answer.scalars.keys().any(|k| k.starts_with("@inc.prices")),
            "{:?}",
            answer.scalars
        );
        let alone = calculated(&[("inc.yaml", INCLUDED_PRICES)], None);
        let grand = &alone.tables["prices"].values["grand"];
        assert_eq!(grand, &vec![serde_json::json!(18.0); 3]);
    }

    /// Blind case 10: a scenario moves an included input the model does not
    /// read; its values are still listed. Plan 12 * 3 = 36; high 20 * 3 = 60.
    #[test]
    fn blind_an_included_input_the_model_does_not_read() {
        let given = [
            (
                "main.yaml",
                "_forge_version: \"5.7.0\"\n_includes:\n  - file: inc.yaml\n    as: inc\nother:\n  fixed: 100\nscenarios:\n  high:\n    probability: 1\n    description: unit up\n    scalars:\n      \"@inc.cost.unit\": 20\n",
            ),
            (
                "inc.yaml",
                "_forge_version: \"5.7.0\"\ncost:\n  unit: 12\n  qty: 3\n  total:\n    formula: \"=unit * qty\"\n",
            ),
        ];
        holds(
            &calculated(&given, None),
            &[
                ("other.fixed", 100.0),
                ("@inc.cost.unit", 12.0),
                ("@inc.cost.total", 36.0),
            ],
        );
        holds(
            &calculated(&given, Some("high")),
            &[
                ("other.fixed", 100.0),
                ("@inc.cost.unit", 20.0),
                ("@inc.cost.qty", 3.0),
                ("@inc.cost.total", 60.0),
            ],
        );
    }

    /// Blind case 11: a chain across the included file's groups. 6 / 4 = 1.5;
    /// 1.5 * 2 = 3; 3 - 1.5 = 1.5.
    #[test]
    fn blind_a_chain_across_an_included_files_groups() {
        let answer = calculated(
            &[
                (
                    "main.yaml",
                    "_forge_version: \"5.7.0\"\n_includes:\n  - file: inc.yaml\n    as: inc\nr:\n  out:\n    formula: \"=@inc.b.z - @inc.b.y\"\n",
                ),
                (
                    "inc.yaml",
                    "_forge_version: \"5.7.0\"\na:\n  x: 6\nb:\n  y:\n    formula: \"=a.x / 4\"\n  z:\n    formula: \"=y * 2\"\n",
                ),
            ],
            None,
        );
        holds(
            &answer,
            &[
                ("@inc.a.x", 6.0),
                ("@inc.b.y", 1.5),
                ("@inc.b.z", 3.0),
                ("r.out", 1.5),
            ],
        );
    }

    /// Blind case 12: the bagel, every included input, and month 1's flour
    /// under `flour_shock`: 55 * 0.85 * 30 = 1402.5 dozens; 1402.5 * 12 / 9
    /// = 1870 kg; 1870 * 1.70 = 3179 (the plan's 1870 * 1.15 = 2150.5).
    #[test]
    fn blind_the_bagels_included_inputs_and_its_flour_shock() {
        let bagel = Path::new("examples/bagel/bagel.yaml");
        holds(
            &calculate_core(bagel, true, None).unwrap(),
            &[
                ("@costs.ingredients.flour_per_kg", 1.15),
                ("@costs.ingredients.sesame_per_kg", 9.4),
                ("@costs.ingredients.honey_water_per_dozen", 0.35),
                ("@costs.labour.wage_per_hour", 18.5),
                ("@costs.labour.payroll_load", 0.15),
                ("@costs.labour.loaded_wage", 21.275),
                ("@costs.fixed.maple_wood_per_month", 950.0),
            ],
        );
        let shock = calculate_core(bagel, true, Some("flour_shock")).unwrap();
        holds(
            &shock,
            &[
                ("@costs.ingredients.flour_per_kg", 1.7),
                ("@costs.labour.loaded_wage", 21.275),
            ],
        );
        let flour = &shock.tables["months"].values["flour"];
        assert_eq!(flour[0], serde_json::json!(3179.0), "{flour:?}");
    }
}
