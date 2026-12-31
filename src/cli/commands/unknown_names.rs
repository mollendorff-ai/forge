//! A name that names nothing, found where the calculation does not stop at
//! it (roadmap E-UNKNOWN-NAME-UNDER-IFERROR).
//!
//! `=nothing_here + 1` is refused with `Unknown variable: nothing_here`. Read
//! by IFERROR, IFNA, TYPE or an IS function, the same name is Excel's
//! `#NAME?`, an error those functions take as an answer: `IFERROR(nothing_here,
//! 7)` is 7 and `ISNUMBER(nothing_here)` FALSE, in Excel as in Forge. The
//! figures stay Excel's, but a misspelt name under `IFERROR(..., 0)` would be a
//! silent 0, where Forge's rule everywhere else is to name it: `forge
//! calculate` and `forge validate` name each one in a warning.
//!
//! The names are found by walking each formula's tree, and read as the
//! calculator reads them ([`Reader`]): a name `LET` or `LAMBDA` binds is
//! theirs, not the model's.

use crate::core::array_calculator::parser::{parse, Expr, Reference};
use crate::core::array_calculator::references::{Named, Place, Reader};
use crate::core::array_calculator::tokenizer::tokenize;
use crate::types::ParsedModel;

/// The functions that take the error of a name that names nothing as an
/// answer, in their first argument: what they give is the same without it
fn takes_an_error(name: &str) -> bool {
    matches!(
        name,
        "IFERROR"
            | "IFNA"
            | "TYPE"
            | "ISBLANK"
            | "ISERROR"
            | "ISERR"
            | "ISNA"
            | "ISNUMBER"
            | "ISTEXT"
            | "ISNONTEXT"
            | "ISLOGICAL"
            | "ISREF"
            | "ISFORMULA"
    )
}

/// A name read under a function that takes its error as an answer
#[derive(Debug, Clone, PartialEq, Eq)]
struct Read {
    /// The name as the formula writes it
    name: String,
    /// The function that takes its error, as the formula writes it
    by: String,
}

/// One warning for each name under IFERROR, IFNA, TYPE or an IS function in a
/// formula of `model` that names nothing in it, in the model's order: the
/// scalars, then each table's columns.
#[must_use]
pub fn warnings(model: &ParsedModel) -> Vec<String> {
    let mut formulas: Vec<(String, Place<'_>, Vec<Read>)> = Vec::new();
    for (name, var) in &model.scalars {
        if let Some(formula) = &var.formula {
            formulas.push((name.clone(), Place::Scalar(name), guarded(formula)));
        }
    }
    for (table, columns) in &model.tables {
        for (column, formula) in &columns.row_formulas {
            formulas.push((
                format!("{table}.{column}"),
                Place::Column(table),
                guarded(formula),
            ));
        }
    }
    formulas.retain(|(_, _, reads)| !reads.is_empty());
    if formulas.is_empty() {
        return Vec::new();
    }
    let reader = Reader::new(model.clone());
    formulas
        .into_iter()
        .flat_map(|(cell, place, reads)| {
            reads
                .into_iter()
                .filter(|read| reader.read(&read.name, place) == Named::Other)
                .map(move |read| warning(&cell, &read))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// What the warning for `read` in the formula of `cell` says
fn warning(cell: &str, read: &Read) -> String {
    format!(
        "{cell}: '{}' names nothing in the model. {} reads it as an error (Excel's #NAME?), so the formula calculates without it; check its spelling",
        read.name, read.by
    )
}

/// The names `formula` reads under a function that takes an error as an
/// answer, each once, with the first such function; none when it does not
/// parse (the calculation says why)
fn guarded(formula: &str) -> Vec<Read> {
    let body = formula.strip_prefix('=').unwrap_or(formula);
    let Some(tree) = tokenize(body).ok().and_then(|tokens| parse(tokens).ok()) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    walk(&tree, None, &mut Vec::new(), &mut found);
    found
}

/// Each name under a function that takes an error in `expr`, `by` that
/// function when there is one above it, `bound` the names `LET` and `LAMBDA`
/// bind there. A name `LET` or `LAMBDA` binds holds an error, so what it is
/// bound to is read under them
fn walk<'e>(expr: &'e Expr, by: Option<&'e str>, bound: &mut Vec<&'e str>, found: &mut Vec<Read>) {
    match expr {
        Expr::Reference(reference) => {
            let name = match reference {
                Reference::Scalar(name) if bound.contains(&name.as_str()) => return,
                Reference::Scalar(name) => name.clone(),
                Reference::TableColumn { table, column } => format!("{table}.{column}"),
            };
            if let Some(by) = by {
                if !found.iter().any(|read| read.name == name) {
                    found.push(Read {
                        name,
                        by: by.to_string(),
                    });
                }
            }
        },
        Expr::FunctionCall { name, args } => call(name, args, by, bound, found),
        Expr::CallResult { callable, args } => {
            walk(callable, by, bound, found);
            for arg in args {
                walk(arg, by.or(Some("LAMBDA")), bound, found);
            }
        },
        Expr::ArrayIndex {
            array: left,
            index: right,
        }
        | Expr::BinaryOp { left, right, .. }
        | Expr::Range {
            start: left,
            end: right,
        } => {
            walk(left, by, bound, found);
            walk(right, by, bound, found);
        },
        Expr::UnaryOp { operand, .. } => walk(operand, by, bound, found),
        Expr::Array { items, .. } => {
            for item in items {
                walk(item, by, bound, found);
            }
        },
        Expr::Number(_) | Expr::Text(_) | Expr::Boolean(_) => {},
    }
}

/// [`walk`] of a call of `name` with `args`: its first argument under it when
/// it takes an error, and the names `LET` and `LAMBDA` bind left out
fn call<'e>(
    name: &'e str,
    args: &'e [Expr],
    by: Option<&'e str>,
    bound: &mut Vec<&'e str>,
    found: &mut Vec<Read>,
) {
    let upper = name.to_uppercase();
    let before = bound.len();
    match upper.as_str() {
        // LET(name1, value1, ..., calculation): each value with the names
        // bound before it, the calculation with all
        "LET" => {
            for pair in args.chunks(2) {
                match pair {
                    [Expr::Reference(Reference::Scalar(local)), value] => {
                        walk(value, by.or(Some(name)), bound, found);
                        bound.push(local);
                    },
                    // the calculation, or a name that is none (refused when
                    // LET is evaluated)
                    _ => {
                        for arg in pair {
                            walk(arg, by, bound, found);
                        }
                    },
                }
            }
        },
        // LAMBDA(parameter, ..., body)
        "LAMBDA" => {
            if let Some((body, parameters)) = args.split_last() {
                bound.extend(parameters.iter().filter_map(|parameter| match parameter {
                    Expr::Reference(Reference::Scalar(local)) => Some(local.as_str()),
                    _ => None,
                }));
                walk(body, by, bound, found);
            }
        },
        _ => {
            for (at, arg) in args.iter().enumerate() {
                let under = if at == 0 && takes_an_error(&upper) {
                    Some(name)
                } else {
                    by
                };
                walk(arg, under, bound, found);
            }
        },
    }
    bound.truncate(before);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(formula: &str) -> Vec<(String, String)> {
        guarded(formula)
            .into_iter()
            .map(|read| (read.name, read.by))
            .collect()
    }

    fn pair(name: &str, by: &str) -> (String, String) {
        (name.to_string(), by.to_string())
    }

    #[test]
    fn a_name_under_a_function_that_takes_an_error_is_found() {
        assert_eq!(
            names("=IFERROR(nothing_here, 7)"),
            [pair("nothing_here", "IFERROR")]
        );
        assert_eq!(names("=ifna(g.typo + 1, 0)"), [pair("g.typo", "ifna")]);
        assert_eq!(names("=ISBLANK(g.typo)"), [pair("g.typo", "ISBLANK")]);
        assert_eq!(
            names("=IFERROR(SUM(a, -b[1], {1}, c:d), 0) + ISNUMBER(e)"),
            [
                pair("a", "IFERROR"),
                pair("b", "IFERROR"),
                pair("c", "IFERROR"),
                pair("d", "IFERROR"),
                pair("e", "ISNUMBER"),
            ]
        );
        // each name once, with the first function that reads it
        assert_eq!(names("=IFERROR(x, 0) + ISTEXT(x)"), [pair("x", "IFERROR")]);
        // a function of the call's value reads it too
        assert_eq!(
            names("=IFERROR(LAMBDA(v, v + w)(z), 0)"),
            [pair("w", "IFERROR"), pair("z", "IFERROR")]
        );
    }

    #[test]
    fn a_name_read_elsewhere_is_left_to_the_calculation() {
        // not under such a function: an unknown name stops the calculation
        assert_eq!(names("=a + 1"), []);
        // IFERROR's fallback, and ISEVEN, which passes an error on
        assert_eq!(names("=IFERROR(1, b) + ISEVEN(c) + d"), []);
        assert_eq!(names("=1 + "), []);
        assert_eq!(names("=TRUE"), []);
    }

    /// A name LET or LAMBDA binds to a name that names nothing holds the
    /// error, so the calculation goes on when nothing reads it, or IFERROR
    /// does (the review of E-LAMBDA-BODY-READ-UNEVALUATED)
    #[test]
    fn a_name_bound_to_a_name_that_names_nothing_is_found() {
        assert_eq!(names("=LAMBDA(x, 5)(typo)"), [pair("typo", "LAMBDA")]);
        assert_eq!(
            names("=LAMBDA(x, IFERROR(x + 1, 0))(g.typo)"),
            [pair("g.typo", "LAMBDA")]
        );
        assert_eq!(
            names("=let(x, typo, y, x + z, IFERROR(y, 0) + w)"),
            [pair("typo", "let"), pair("z", "let")]
        );
        assert_eq!(names("=LAMBDA(x, x + w)(1)"), []);
    }

    #[test]
    fn a_name_let_or_lambda_binds_is_theirs() {
        assert_eq!(names("=LET(x, 5, IFERROR(x, 0))"), []);
        assert_eq!(
            names("=LET(x, IFERROR(y, 0), z, x, IFERROR(x + z + q, 0))"),
            [pair("y", "IFERROR"), pair("q", "IFERROR")]
        );
        // a name is bound only after its value
        assert_eq!(names("=IFERROR(LET(x, x, x), 0)"), [pair("x", "IFERROR")]);
        // bound only inside: the same name outside is the model's
        assert_eq!(
            names("=IFERROR(LET(x, 1, x) + x, 0)"),
            [pair("x", "IFERROR")]
        );
        assert_eq!(names("=IFERROR(LAMBDA(p, p)(1), 0)"), []);
        // a LET name that is none, and a LAMBDA with a parameter that is none
        // or no body, are refused by the calculation; what they read is read
        assert_eq!(
            names("=IFERROR(LET(1, a, b), 0) + IFERROR(LAMBDA(2, c)(1), 0) + IFERROR(LAMBDA(), 0)"),
            [
                pair("a", "IFERROR"),
                pair("b", "IFERROR"),
                pair("c", "IFERROR")
            ]
        );
    }

    /// The item's case and its kin, on a model: the figures stay Excel's
    /// (#NAME? caught: 7, FALSE, TRUE), and each name is named
    #[test]
    fn calculate_and_validate_name_each_name_that_names_nothing() {
        const MODEL: &str = "_forge_version: \"5.4.0\"\ninputs:\n  price: 10\nout:\n  x: {value: 7, formula: \"=IFERROR(nothing_here, 7)\"}\n  y: {value: 1, formula: \"=IF(ISNUMBER(nothing_here), 0, 1)\"}\n  z: {value: 10, formula: \"=IFERROR(price, 0)\"}\ng:\n  b: [1, 2]\n  k: \"=IF(ISBLANK(g.typo), 0, b)\"\n";
        let model =
            crate::parser::parse_model_text("m.yaml", MODEL, &std::collections::HashMap::new())
                .unwrap_or_default();
        assert_eq!(
            warnings(&model),
            [
                warning(
                    "out.x",
                    &Read {
                        name: "nothing_here".to_string(),
                        by: "IFERROR".to_string()
                    }
                ),
                warning(
                    "out.y",
                    &Read {
                        name: "nothing_here".to_string(),
                        by: "ISNUMBER".to_string()
                    }
                ),
                warning(
                    "g.k",
                    &Read {
                        name: "g.typo".to_string(),
                        by: "ISBLANK".to_string()
                    }
                ),
            ]
        );
        assert_eq!(
            warning("out.x", &Read { name: "nothing_here".to_string(), by: "IFERROR".to_string() }),
            "out.x: 'nothing_here' names nothing in the model. IFERROR reads it as an error (Excel's #NAME?), so the formula calculates without it; check its spelling"
        );
        // a model with no such function is not read again
        assert_eq!(
            warnings(&crate::types::ParsedModel::default()),
            Vec::<String>::new()
        );
    }

    /// The item's acceptance: `forge calculate` run in-process on
    /// `=IFERROR(nothing_here, 7)` gives 7, Excel's figure (#NAME? is an
    /// error, which IFERROR replaces), and names `nothing_here`; so does
    /// `forge validate`, which still passes
    #[test]
    fn forge_calculate_gives_excels_7_and_names_nothing_here() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.yaml");
        let written = std::fs::write(
            &path,
            "_forge_version: \"5.4.0\"\nout:\n  x: {formula: \"=IFERROR(nothing_here, 7)\"}\n",
        );
        assert!(written.is_ok());
        let said = "out.x: 'nothing_here' names nothing in the model. IFERROR reads it as an error";
        let (result, captured) = crate::cli::console::capture(|c| {
            super::super::calculate(c, &path, false, false, None, false, &[])
        });
        assert!(result.is_ok(), "{}", captured.err);
        assert!(captured.out.contains(said), "{}", captured.out);
        let result = super::super::calculate_core(&path, true, None).unwrap();
        assert_eq!(result.scalars["out.x"], Some(7.0));
        assert_eq!(result.warnings.len(), 1);
        assert!(
            result.warnings[0].starts_with(said),
            "{:?}",
            result.warnings
        );
        let json = serde_json::to_string(&result).unwrap_or_default();
        assert!(
            json.contains("\"warnings\":[\"out.x: 'nothing_here'"),
            "{json}"
        );
        let (validated, captured) = crate::cli::console::capture(|c| {
            super::super::validate::validate(c, std::slice::from_ref(&path))
        });
        assert!(validated.is_ok(), "{}", captured.out);
        assert!(captured.out.contains(said), "{}", captured.out);
    }

    /// The blind cases of item 4 (ADR-090; their figures are held in
    /// info.rs, mod blind), each with whether the agent expected a warning
    /// naming `nothing_here`: one under the first argument of IFERROR,
    /// IFNA, TYPE or an IS function, none for a name LET binds, none for N
    /// (no IS function), none where no name is unknown
    #[test]
    fn the_blind_cases_warn_where_the_agent_expected() {
        for (formula, warned) in [
            ("IFERROR(nothing_here, 7)", true),
            ("IFERROR(nothing_here+1, 7)", true),
            ("IFNA(nothing_here, 7)", true),
            ("IFNA(NA(), 7)", false),
            ("IFNA(1/0, 7)", false),
            ("IFERROR(1/0, 7)", false),
            ("IFERROR(inputs.price, 7)", false),
            ("ISNUMBER(nothing_here)", true),
            ("ISTEXT(nothing_here)", true),
            ("ISLOGICAL(nothing_here)", true),
            ("ISBLANK(nothing_here)", true),
            ("ISERROR(nothing_here)", true),
            ("ISNA(nothing_here)", true),
            ("TYPE(nothing_here)", true),
            ("N(nothing_here)", false),
            ("LET(nothing_here, 3, IFERROR(nothing_here, 7))", false),
            ("LET(nothing_here, 3, ISNUMBER(nothing_here))", false),
        ] {
            let text = format!(
                "_forge_version: \"5.4.0\"\ninputs:\n  price: 10\nout:\n  x: {{formula: '={formula}'}}\n"
            );
            let model =
                crate::parser::parse_model_text("m.yaml", &text, &std::collections::HashMap::new())
                    .unwrap_or_default();
            let found = warnings(&model);
            assert_eq!(found.len(), usize::from(warned), "{formula}: {found:?}");
            assert!(
                found.iter().all(|w| w.contains("'nothing_here'")),
                "{formula}"
            );
        }
    }
}
