//! What ISFORMULA and ISREF read: the reference an argument names, through
//! IF and CHOOSE, and what a LET or LAMBDA name bound to a reference names.

use super::super::typed::{self, Binding};
use super::super::{evaluate, EvalContext, Expr};
use crate::core::array_calculator::parser::Reference;
use crate::core::precision::same;

/// How [`chosen`] learns which argument an `IF` or a `CHOOSE` gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Choice {
    /// By reading its condition or index: the call is not evaluated
    /// otherwise (`ISREF(IF(...))`, `ISFORMULA(IF(...))`), so this is the
    /// one reading
    Read,
    /// By what it recorded when it was just evaluated
    /// ([`typed::record_given`]): a `LET` or `LAMBDA` name bound to it holds
    /// the value of that reading, and a second reading of a volatile
    /// condition could choose another (E-LET-CHOICE-READ-TWICE-IN-ISFORMULA)
    Recorded,
}

/// The argument an `IF` or a `CHOOSE` hands on, as Excel hands on a
/// reference: the one its condition or index chooses, and `None` when that
/// is a value (a condition that fails, an index with no argument, an `IF`
/// without the branch it chooses, an array of conditions). Any other call
/// is itself.
pub(super) fn chosen<'a>(arg: &'a Expr, ctx: &EvalContext, choice: Choice) -> Option<&'a Expr> {
    let Expr::FunctionCall { name, args } = arg else {
        return Some(arg);
    };
    let is_if = name.eq_ignore_ascii_case("IF");
    if !(is_if || name.eq_ignore_ascii_case("CHOOSE")) || args.len() < 2 {
        return Some(arg);
    }
    let pick = match choice {
        Choice::Recorded => typed::given_by(args).and_then(|at| args.get(at)),
        Choice::Read if is_if => match evaluate(&args[0], ctx) {
            Ok(condition) if condition.is_truthy() => args.get(1),
            Ok(_) => args.get(2),
            Err(_) => None,
        },
        Choice::Read => {
            let index = evaluate(&args[0], ctx).ok().and_then(|v| v.as_number());
            // CHOOSE counts from 1; a fraction is cut, as Excel does
            index.and_then(|n| {
                args[1..]
                    .iter()
                    .zip(1_u32..)
                    .find(|(_, at)| same(f64::from(*at), n.trunc()))
                    .map(|(branch, _)| branch)
            })
        },
    };
    pick.and_then(|branch| chosen(branch, ctx, choice))
}

/// Whether `arg` names a scalar or a column whose value a formula gives, or a
/// cell of such a column: `None` for a name that `LET` or `LAMBDA` bound to a
/// value, which is no reference. Anything else (a value, an operation,
/// INDEX) is not known to hold one.
///
/// For `LET` and `LAMBDA`, which call it on an argument they have just
/// evaluated: an `IF` or a `CHOOSE` in it gives the argument it recorded.
pub(in crate::core::array_calculator::evaluator) fn holds_formula(
    arg: &Expr,
    ctx: &EvalContext,
) -> Option<bool> {
    formula_in(arg, ctx, Choice::Recorded)
}

/// [`holds_formula`], each `IF` and `CHOOSE` read as `choice` says
pub(super) fn formula_in(arg: &Expr, ctx: &EvalContext, choice: Choice) -> Option<bool> {
    match chosen(arg, ctx, choice) {
        Some(Expr::Reference(Reference::TableColumn { table, column })) => {
            Some(ctx.formula_names.contains(&format!("{table}.{column}")))
        },
        Some(Expr::Reference(Reference::Scalar(name))) => {
            // A name that LET or LAMBDA bound is what it was bound to, not
            // the cell of the same name
            match ctx.typed_names.formula_of(name) {
                Some(Binding::Value) => return None,
                Some(Binding::Reference { holds_formula }) => return Some(holds_formula),
                None => {},
            }
            // A column of the row's own table first, as in evaluation: a
            // data column of that name hides a scalar with a formula
            if let Some(table) = ctx
                .formula_table
                .as_ref()
                .filter(|table| ctx.tables.get(*table).is_some_and(|c| c.contains_key(name)))
            {
                return Some(ctx.formula_names.contains(&format!("{table}.{name}")));
            }
            Some(
                ctx.formula_names.contains(
                    ctx.aliases
                        .as_ref()
                        .and_then(|aliases| aliases.get(name))
                        .unwrap_or(name),
                ),
            )
        },
        Some(Expr::ArrayIndex { array, .. }) => formula_in(array, ctx, choice),
        Some(Expr::FunctionCall { name, args }) if name.eq_ignore_ascii_case("INDEX") => Some(
            args.first()
                .is_some_and(|table| formula_in(table, ctx, choice) == Some(true)),
        ),
        _ => Some(false),
    }
}

#[cfg(test)]
mod tests {
    /// ISREF and ISFORMULA on a model, as Excel's pages say (Gnumeric 1.12,
    /// recalculating the exported workbook, gives the same six figures):
    /// inputs: {price: 10, calc: =inputs.price * 2}, g: {b: [1, 2, 0], k: =b * 1}
    mod on_a_model {
        use crate::core::array_calculator::ArrayCalculator;
        use crate::types::{Column, ColumnValue, ParsedModel, Table, Variable};

        fn answer(formula: &str) -> f64 {
            let mut model = ParsedModel::new();
            model.add_scalar(
                "inputs.price".to_string(),
                Variable::new("inputs.price".to_string(), Some(10.0), None),
            );
            model.add_scalar(
                "inputs.calc".to_string(),
                Variable::new(
                    "inputs.calc".to_string(),
                    None,
                    Some("=inputs.price * 2".to_string()),
                ),
            );
            let mut table = Table::new("g".to_string());
            table.add_column(Column::new(
                "b".to_string(),
                ColumnValue::Number(vec![1.0, 2.0, 0.0]),
            ));
            table.add_row_formula("k".to_string(), "=b * 1".to_string());
            model.add_table(table);
            model.add_scalar(
                "out.x".to_string(),
                Variable::new(
                    "out.x".to_string(),
                    None,
                    Some(format!("=IF({formula}, 1, 0)")),
                ),
            );
            let result = ArrayCalculator::new(model).calculate_all().unwrap();
            result.scalars["out.x"].value.unwrap()
        }

        #[test]
        fn isref_is_true_for_a_name_and_a_cell() {
            assert!(answer("ISREF(inputs.price)").abs() > 0.5);
            assert!(answer("ISREF(g.b)").abs() > 0.5);
            assert!(answer("ISREF(INDEX(g.b, 2))").abs() > 0.5);
            assert!(answer("ISREF(g.b[1])").abs() > 0.5);
        }

        #[test]
        fn isref_is_false_for_a_value() {
            assert!(answer("ISREF(5)").abs() < 0.5);
            assert!(answer("ISREF(inputs.price * 2)").abs() < 0.5);
            assert!(answer("ISREF(nothing_here)").abs() < 0.5);
            // An IF with no value to give for its condition is FALSE
            assert!(answer("ISREF(IF(FALSE, inputs.price))").abs() < 0.5);
            assert!(answer("ISREF(CHOOSE(1, 5, inputs.price))").abs() < 0.5);
            assert!(answer("ISREF(CHOOSE(0, 5, inputs.price))").abs() < 0.5);
            assert!(answer("ISREF(CHOOSE(3, 5, inputs.price))").abs() < 0.5);
            assert!(answer("ISREF(IF(1/0, inputs.price, inputs.price))").abs() < 0.5);
            assert!(answer("ISFORMULA(IF(FALSE, inputs.calc))").abs() < 0.5);
            assert!(answer("ISFORMULA(CHOOSE(2, 5, inputs.calc))").abs() > 0.5);
            assert!(answer("ISREF(CHOOSE(2.9, 5, inputs.price))").abs() > 0.5);
            // IF hands on the reference it chooses, with or without an else
            // branch, whichever branch it is (Excel's IF returns its value
            // argument, a reference when it is one)
            assert!(answer("ISFORMULA(IF(TRUE, inputs.calc))").abs() > 0.5);
            assert!(answer("ISFORMULA(IF(FALSE, inputs.price, inputs.calc))").abs() > 0.5);
            assert!(answer("IF(LET(a, IF(TRUE, inputs.calc), ISFORMULA(a)), 1, 0)").abs() > 0.5);
            assert!(
                answer("IF(LET(a, IF(FALSE, inputs.price, inputs.calc), ISFORMULA(a)), 1, 0)")
                    .abs()
                    > 0.5
            );
        }

        #[test]
        fn isformula_is_true_for_a_name_a_column_and_a_cell_with_a_formula() {
            assert!(answer("ISFORMULA(inputs.calc)").abs() > 0.5);
            assert!(answer("ISFORMULA(g.k)").abs() > 0.5);
            assert!(answer("ISFORMULA(g.k[1])").abs() > 0.5);
            assert!(answer("ISFORMULA(INDEX(g.k, 2))").abs() > 0.5);
            assert!(answer("ISFORMULA(INDEX(g.b, 2))").abs() < 0.5);
            assert!(answer("ISFORMULA(INDEX())").abs() < 0.5);
            assert!(answer("ISFORMULA(SUM(g.k))").abs() < 0.5);
            // A short name stands for the scalar it names
            assert!(answer("ISFORMULA(calc)").abs() > 0.5);
        }

        #[test]
        fn isformula_is_false_without_one() {
            assert!(answer("ISFORMULA(inputs.price)").abs() < 0.5);
            assert!(answer("ISFORMULA(g.b)").abs() < 0.5);
            assert!(answer("ISFORMULA(inputs.calc + 1)").abs() < 0.5);
        }

        // E-ISFORMULA-OF-A-LET-NAME. Excel's ISFORMULA page: a reference that
        // is not valid for the function, such as a defined name that is not a
        // reference, is #VALUE!; a LET name is the value it is bound to (a
        // reference when it is bound to one), never the cell of its spelling.
        fn model_with(formula: &str, row: bool) -> ParsedModel {
            let mut model = ParsedModel::new();
            model.add_scalar(
                "inputs.price".to_string(),
                Variable::new("inputs.price".to_string(), Some(10.0), None),
            );
            model.add_scalar(
                "inputs.calc".to_string(),
                Variable::new(
                    "inputs.calc".to_string(),
                    None,
                    Some("=inputs.price * 2".to_string()),
                ),
            );
            let mut table = Table::new("g".to_string());
            table.add_column(Column::new(
                "b".to_string(),
                ColumnValue::Number(vec![1.0, 2.0]),
            ));
            table.add_row_formula("k".to_string(), "=b * 1".to_string());
            if row {
                table.add_row_formula("r".to_string(), format!("={formula}"));
            }
            model.add_table(table);
            if !row {
                model.add_scalar(
                    "out.x".to_string(),
                    Variable::new("out.x".to_string(), None, Some(format!("={formula}"))),
                );
            }
            model
        }

        fn let_answer(formula: &str) -> Result<f64, String> {
            let result = ArrayCalculator::new(model_with(formula, false))
                .calculate_all()
                .map_err(|e| e.to_string())?;
            Ok(result.scalars["out.x"].value.unwrap_or(f64::NAN))
        }

        #[test]
        fn a_let_name_bound_to_a_value_is_no_cell_with_a_formula() {
            for formula in [
                "LET(calc, 5, ISFORMULA(calc))",
                "LET(calc, inputs.price * 2, ISFORMULA(calc))",
                "LET(calc, TRUE, ISFORMULA(calc))",
                "LET(calc, 5, IF(ISFORMULA(calc), 1, 0))",
                "LAMBDA(calc, ISFORMULA(calc))(5)",
            ] {
                let got = let_answer(formula);
                assert!(
                    matches!(&got, Err(e) if e.contains("#VALUE!")),
                    "{formula}: {got:?}"
                );
            }
        }

        #[test]
        fn a_let_name_bound_to_a_reference_is_that_reference() {
            for (formula, expected) in [
                // the mirror: r is inputs.calc, which holds a formula
                ("IF(LET(r, inputs.calc, ISFORMULA(r)), 1, 0)", 1.0),
                ("IF(LET(r, inputs.price, ISFORMULA(r)), 1, 0)", 0.0),
                ("IF(LET(r, inputs.price, ISREF(r)), 1, 0)", 1.0),
                // through a name bound to a name, a cell and a choice
                ("IF(LET(r, inputs.calc, s, r, ISFORMULA(s)), 1, 0)", 1.0),
                ("IF(LET(r, g.k, ISFORMULA(INDEX(r, 1))), 1, 0)", 1.0),
                ("IF(LET(r, g.b, ISFORMULA(INDEX(r, 1))), 1, 0)", 0.0),
                (
                    "IF(LET(r, inputs.calc, ISFORMULA(IF(TRUE, r, 5))), 1, 0)",
                    1.0,
                ),
                // a rebound name is what it is bound to last
                ("IF(LET(r, inputs.calc, r, 5, ISREF(r)), 1, 0)", 0.0),
                ("IF(LET(calc, inputs.calc, ISFORMULA(calc)), 1, 0)", 1.0),
                ("IF(LET(calc, inputs.price, ISFORMULA(calc)), 1, 0)", 0.0),
            ] {
                assert_eq!(let_answer(formula), Ok(expected), "{formula}");
            }
        }

        // Blind cases of a fresh agent (ADR-090), its A1 being inputs.price
        // (a constant) and its A2 inputs.calc (a formula)
        #[test]
        fn isformula_of_let_names_blind_cases() {
            for (formula, expected) in [
                ("IF(LET(a, inputs.calc, ISFORMULA(a)), 1, 0)", Ok(1.0)),
                ("IF(LET(a, inputs.price, ISFORMULA(a)), 1, 0)", Ok(0.0)),
                ("IF(LET(a, inputs.calc, b, a, ISFORMULA(b)), 1, 0)", Ok(1.0)),
                (
                    "IF(LET(a, IF(TRUE, inputs.calc, inputs.price), ISFORMULA(a)), 1, 0)",
                    Ok(1.0),
                ),
                (
                    "LET(a, inputs.price, a + IF(ISFORMULA(inputs.calc), 1, 0))",
                    Ok(11.0),
                ),
            ] {
                assert_eq!(let_answer(formula), expected, "{formula}");
            }
            for formula in [
                "LET(a, TRUE, ISFORMULA(a))",
                "LET(a, \"inputs.calc\", ISFORMULA(a))",
                "LET(a, inputs.calc * 1, ISFORMULA(a))",
            ] {
                let got = let_answer(formula);
                assert!(
                    matches!(&got, Err(e) if e.contains("#VALUE!")),
                    "{formula}: {got:?}"
                );
            }
        }

        // The mirror in a LAMBDA: a parameter bound to a reference is that
        // reference (Excel's ISFORMULA page), a value is no reference
        #[test]
        fn a_lambda_parameter_is_what_it_is_bound_to() {
            for (formula, expected) in [
                ("IF(LAMBDA(r, ISFORMULA(r))(inputs.calc), 1, 0)", 1.0),
                ("IF(LAMBDA(r, ISFORMULA(r))(inputs.price), 1, 0)", 0.0),
                ("IF(LAMBDA(calc, ISFORMULA(calc))(inputs.price), 1, 0)", 0.0),
            ] {
                assert_eq!(let_answer(formula), Ok(expected), "{formula}");
            }
        }

        // E-LET-CHOICE-READ-TWICE-IN-ISFORMULA: Excel reads IF's condition
        // once, so the reference ISFORMULA sees is the one whose value a
        // holds. inputs.calc is 20 and inputs.price 10, so a = inputs.calc
        // exactly when a came from inputs.calc, the cell with a formula.
        // Reading the condition again draws again: two independent draws
        // disagree half the time, and 200 runs all agree with chance 2^-200.
        #[test]
        fn a_let_name_bound_to_a_volatile_choice_is_the_reference_it_holds() {
            let formula = "LET(a, IF(RAND() < 0.5, inputs.calc, inputs.price), \
                           IF(ISFORMULA(a) = (a = inputs.calc), 1, 0) + 10 * (a = inputs.calc))";
            let mut from_calc = 0;
            for _ in 0..200 {
                let got = let_answer(formula);
                assert!(got == Ok(1.0) || got == Ok(11.0), "{formula}: {got:?}");
                from_calc += usize::from(got == Ok(11.0));
            }
            // both branches were taken, so the test held something
            assert!((1..200).contains(&from_calc), "{from_calc}");
            // the same through CHOOSE, and a LAMBDA's parameter
            for formula in [
                "LET(a, CHOOSE(IF(RAND() < 0.5, 1, 2), inputs.calc, inputs.price), \
                 IF(ISFORMULA(a) = (a = inputs.calc), 1, 0))",
                "LAMBDA(a, IF(ISFORMULA(a) = (a = inputs.calc), 1, 0))\
                 (IF(RAND() < 0.5, inputs.calc, inputs.price))",
            ] {
                for _ in 0..200 {
                    assert_eq!(let_answer(formula), Ok(1.0), "{formula}");
                }
            }
        }

        // The code review of PR 834 asked whether a recursive LAMBDA, which
        // runs the same IF again inside its chosen branch, overwrites the
        // outer call's choice. It does not: each call evaluates its own copy
        // of the LAMBDA's body (Value::Lambda holds the body as a Box<Expr>,
        // cloned each time the name is read), so the inner IF is another node
        // at another address and the outer record survives. A change that
        // shares one body between calls (an Rc, an Arc) breaks that, and
        // fails this test: record_given would then have to come after the
        // branch is evaluated, in IF, IFS, CHOOSE and SWITCH. At n = 1 the
        // outer IF takes CHOOSE(1, self)(self, 0), whose inner IF takes
        // inputs.calc. The outer a holds what the inner call returned,
        // ISFORMULA's TRUE: a value, no reference, so ISFORMULA(a) is
        // #VALUE! (Excel's ISFORMULA page, as for LET(calc, 5,
        // ISFORMULA(calc)) above), not the inner choice's TRUE
        #[test]
        fn a_recursive_lambda_does_not_take_the_inner_calls_choice() {
            let got = let_answer(
                "LET(f, LAMBDA(self, n, LET(a, IF(n > 0, CHOOSE(1, self)(self, n - 1), inputs.calc), \
                 ISFORMULA(a))), IF(CHOOSE(1, f)(f, 1), 1, 0))",
            );
            assert!(matches!(&got, Err(e) if e.contains("#VALUE!")), "{got:?}");
            // at n = 0 the IF takes inputs.calc itself
            assert_eq!(
                let_answer(
                    "LET(f, LAMBDA(self, n, LET(a, IF(n > 0, CHOOSE(1, self)(self, n - 1), inputs.calc), \
                     ISFORMULA(a))), IF(CHOOSE(1, f)(f, 0), 1, 0))"
                ),
                Ok(1.0)
            );
        }

        #[test]
        fn a_let_name_spelt_like_a_formula_column_in_a_row_formula() {
            // g.k holds a formula; LET binds k to 5 in the row formula
            for (formula, ok) in [
                ("LET(k, 5, IF(ISFORMULA(k), 1, 0))", false),
                ("LET(k, g.b, IF(ISFORMULA(k), 1, 0))", true),
            ] {
                let got = ArrayCalculator::new(model_with(formula, true)).calculate_all();
                assert_eq!(got.is_ok(), ok, "{formula}");
                if let Err(e) = got {
                    assert!(e.to_string().contains("#VALUE!"), "{formula}: {e}");
                }
            }
        }

        #[test]
        fn isformula_in_a_row_formula_reads_the_tables_own_column() {
            let mut model = ParsedModel::new();
            let mut table = Table::new("g".to_string());
            table.add_column(Column::new(
                "b".to_string(),
                ColumnValue::Number(vec![1.0, 2.0]),
            ));
            table.add_row_formula("k".to_string(), "=b * 1".to_string());
            table.add_row_formula("f".to_string(), "=IF(ISFORMULA(k), 1, 0)".to_string());
            table.add_row_formula("p".to_string(), "=IF(ISFORMULA(b), 1, 0)".to_string());
            model.add_table(table);
            let result = ArrayCalculator::new(model).calculate_all().unwrap();
            let numbers = |c: &str| {
                result.tables["g"].columns[c]
                    .values
                    .numbers()
                    .unwrap()
                    .to_vec()
            };
            assert_eq!(numbers("f"), vec![1.0, 1.0]);
            assert_eq!(numbers("p"), vec![0.0, 0.0]);
        }

        #[test]
        fn a_data_column_hides_a_scalar_with_a_formula_of_the_same_short_name() {
            // g.b is data, inputs.b has a formula: in g's rows, b is the column
            let mut model = ParsedModel::new();
            model.add_scalar(
                "inputs.b".to_string(),
                Variable::new("inputs.b".to_string(), None, Some("=1 + 1".to_string())),
            );
            let mut table = Table::new("g".to_string());
            table.add_column(Column::new(
                "b".to_string(),
                ColumnValue::Number(vec![1.0, 2.0]),
            ));
            table.add_row_formula("p".to_string(), "=IF(ISFORMULA(b), 1, 0)".to_string());
            table.add_row_formula(
                "q".to_string(),
                "=IF(ISFORMULA(inputs.b), 1, 0)".to_string(),
            );
            model.add_table(table);
            let result = ArrayCalculator::new(model).calculate_all().unwrap();
            let numbers = |c: &str| {
                result.tables["g"].columns[c]
                    .values
                    .numbers()
                    .unwrap()
                    .to_vec()
            };
            assert_eq!(numbers("p"), vec![0.0, 0.0]);
            assert_eq!(numbers("q"), vec![1.0, 1.0]);
        }

        /// Cases written blind (ADR-090) by a fresh agent from Excel's pages
        /// alone, its numbers in the comments. Left out: those it marked
        /// undecided, INDIRECT and OFFSET, array constants, and cells of
        /// text.
        #[test]
        fn the_cases_written_blind() {
            let cases: [(&str, bool); 41] = [
                ("ISREF(nosuch.name)", false),                              // 1
                ("ISREF(nosuch)", false),                                   // 2
                ("ISREF(10)", false),                                       // 5
                ("ISREF(0)", false),                                        // 6
                ("ISREF(\"x\")", false),                                    // 7
                ("ISREF(\"inputs.price\")", false),                         // 8
                ("ISREF(TRUE)", false),                                     // 9
                ("ISREF(inputs.price)", true),                              // 11
                ("ISREF(price)", true),                                     // 12
                ("ISREF(inputs.calc)", true),                               // 13
                ("ISREF((inputs.price))", true),                            // 15
                ("ISREF(inputs.price * 2)", false),                         // 16
                ("ISREF(inputs.price + 0)", false),                         // 17
                ("ISREF(-inputs.price)", false),                            // 18
                ("ISREF(g.b)", true),                                       // 20
                ("ISREF(g.k)", true),                                       // 21
                ("ISREF(g.b[0])", true),                                    // 22
                ("ISREF(g.k[0])", true),                                    // 23
                ("ISREF(g.b[2])", true),                                    // 24
                ("ISREF(INDEX(g.k, 2))", true),                             // 25
                ("ISREF(INDEX(g.b, 3))", true),                             // 26
                ("ISREF(INDEX(INDEX(g.k, 2), 1))", true),                   // 27
                ("ISREF(INDEX(g.b, 5))", false),                            // 28
                ("ISREF(IF(TRUE, inputs.price, inputs.calc))", true),       // 30
                ("ISREF(IF(FALSE, inputs.price, 5))", false),               // 31
                ("ISREF(IF(g.b[0] > 0, g.k[0], g.k[1]))", true),            // 32
                ("ISREF(SUM(g.b))", false),                                 // 33
                ("ISREF(1/0)", false),                                      // 34
                ("ISREF(NA())", false),                                     // 35
                ("ISFORMULA(inputs.calc)", true),                           // 47
                ("ISFORMULA(calc)", true),                                  // 48
                ("ISFORMULA(inputs.price)", false),                         // 49
                ("ISFORMULA(g.b[0])", false),                               // 51
                ("ISFORMULA(g.b[2])", false),                               // 52
                ("ISFORMULA(g.k[0])", true),                                // 53
                ("ISFORMULA(g.k[2])", true),                                // 54
                ("ISFORMULA(INDEX(g.k, 2))", true),                         // 55
                ("ISFORMULA(INDEX(g.b, 3))", false),                        // 56
                ("ISFORMULA(INDEX(INDEX(g.k, 3), 1))", true),               // 57
                ("ISFORMULA(IF(TRUE, inputs.calc, inputs.price))", true),   // 59
                ("ISFORMULA(IF(FALSE, inputs.calc, inputs.price))", false), // 60
            ];
            for (formula, expected) in cases {
                assert_eq!(answer(formula) > 0.5, expected, "{formula}");
            }
        }
    }
}
