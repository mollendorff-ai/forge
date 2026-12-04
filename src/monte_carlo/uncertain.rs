//! What is uncertain in a model.
//!
//! Each `MC.*` input of the model and of the files it includes, at any
//! depth, named as `forge simulate` names it. The refusal of the commands that cannot draw (`calculate`, the what-if
//! commands) and the plan (`--plan`, `forge simulate`) both read this walk,
//! so they agree on what is uncertain (roadmap F-UNCERTAIN-NESTED-AND-WRAPPED).

use super::is_distribution;
use crate::types::ParsedModel;
use std::collections::HashMap;
use std::path::PathBuf;

/// Where an uncertain input is.
#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    /// A scalar, with the `value:` written beside its formula
    Scalar(Option<f64>),
    /// A table column, each of whose rows is drawn on its own: the table's
    /// full name (with its includes' `@namespace.`), the column and the
    /// number of rows
    Column {
        /// The table, as [`crate::types::row_input_name`] takes it
        table: String,
        /// The column
        column: String,
        /// How many rows it has
        rows: usize,
    },
}

/// One uncertain input.
#[derive(Debug, Clone, PartialEq)]
pub struct Uncertain {
    /// Its full name: `price`, `@costs.flour`, `@a.@b.rate`, or
    /// `years.shock` for a column
    pub name: String,
    /// Its formula without the `=`: `MC.Normal(2, 1)`
    pub formula: String,
    /// Where it is
    pub place: Place,
}

/// Each uncertain input of `model` and of the files it includes, and of the
/// files those include, the model's own first, then each include in name
/// order.
///
/// # Errors
///
/// Returns an error naming the first formula that has a distribution inside
/// it (`=MAX(MC.Normal(2, 1), 0)`): nothing can draw one there, so it is
/// refused before it fails as an unknown function.
pub fn uncertain_inputs(model: &ParsedModel) -> Result<Vec<Uncertain>, String> {
    let mut found = Vec::new();
    walk(model, &read_at(model), &mut Vec::new(), &mut found)?;
    Ok(found)
}

/// Where each included file is read from: the shortest chain of aliases
/// that reaches it, the first in name order among the shortest. A file that
/// two includes reach is one file, and its inputs are named once, there
/// ([`ParsedModel::set_input`] sets them at every copy).
fn read_at(model: &ParsedModel) -> HashMap<PathBuf, Vec<String>> {
    let mut chosen = HashMap::new();
    let mut level: Vec<(Vec<String>, &ParsedModel)> = vec![(Vec::new(), model)];
    while !level.is_empty() {
        let mut next = Vec::new();
        for (chain, model) in level {
            let mut aliases: Vec<&String> = model.resolved_includes.keys().collect();
            aliases.sort();
            for alias in aliases {
                let included = &model.resolved_includes[alias];
                let mut on = chain.clone();
                on.push(alias.clone());
                chosen
                    .entry(included.resolved_path.clone())
                    .or_insert_with(|| on.clone());
                next.push((on, &included.model));
            }
        }
        level = next;
    }
    chosen
}

fn walk(
    model: &ParsedModel,
    read_at: &HashMap<PathBuf, Vec<String>>,
    chain: &mut Vec<String>,
    found: &mut Vec<Uncertain>,
) -> Result<(), String> {
    let prefix = if chain.is_empty() {
        String::new()
    } else {
        format!("@{}.", chain.join(".@"))
    };
    for (name, scalar) in &model.scalars {
        if let Some(formula) = &scalar.formula {
            if let Some(formula) = distribution(formula, &format!("{prefix}{name}"))? {
                found.push(Uncertain {
                    name: format!("{prefix}{name}"),
                    formula,
                    place: Place::Scalar(scalar.value),
                });
            }
        }
    }
    for (table_name, table) in &model.tables {
        for (column, formula) in &table.row_formulas {
            let name = format!("{prefix}{table_name}.{column}");
            if let Some(formula) = distribution(formula, &name)? {
                found.push(Uncertain {
                    name,
                    formula,
                    place: Place::Column {
                        table: format!("{prefix}{table_name}"),
                        column: column.clone(),
                        rows: table.row_count(),
                    },
                });
            }
        }
    }
    let mut namespaces: Vec<&String> = model.resolved_includes.keys().collect();
    namespaces.sort();
    for namespace in namespaces {
        let included = &model.resolved_includes[namespace];
        chain.push(namespace.clone());
        // Another copy of a file read elsewhere: the same inputs
        if read_at[&included.resolved_path] == *chain {
            walk(&included.model, read_at, chain, found)?;
        }
        chain.pop();
    }
    Ok(())
}

/// The distribution `formula` is, without its `=`; `None` for any other
/// formula; an error for one with a distribution inside it.
fn distribution(formula: &str, name: &str) -> Result<Option<String>, String> {
    let trimmed = formula.trim();
    let content = trimmed.strip_prefix('=').unwrap_or(trimmed).trim_start();
    if is_distribution(trimmed) && ends_at_its_call(content) {
        return Ok(Some(content.to_string()));
    }
    if wraps_distribution(trimmed) {
        return Err(format!(
            "{name}: its formula {trimmed} has a distribution inside it, which nothing can draw or plan: \
             a distribution is a formula of its own. Give it an input of its own whose formula is only \
             the MC.* call, read that input in this formula, and forge simulate and --plan run it."
        ));
    }
    Ok(None)
}

/// Whether nothing follows the call `content` begins with
/// (`MC.Normal(1, 2)`, not `MC.Normal(1, 2) + 1`): true too when its
/// parentheses do not close, which the distribution's parser then says.
fn ends_at_its_call(content: &str) -> bool {
    let mut depth = 0_usize;
    let mut quoted = false;
    for (at, c) in content.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted && depth == 1 => return content[at + 1..].trim().is_empty(),
            ')' if !quoted => depth = depth.saturating_sub(1),
            _ => {},
        }
    }
    true
}

/// Whether `formula` calls an `MC.*` function anywhere outside a text in
/// double quotes: `MC.` not part of a longer name (`@ABMC.x`, `sales.MC.x`).
fn wraps_distribution(formula: &str) -> bool {
    let mut quoted = false;
    let mut before: Option<char> = None;
    for (at, c) in formula.char_indices() {
        if c == '"' {
            quoted = !quoted;
        } else if !quoted
            && formula[at..].starts_with("MC.")
            && !before.is_some_and(|b| b.is_alphanumeric() || matches!(b, '_' | '.' | '@'))
        {
            return true;
        }
        before = Some(c);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Column, ColumnValue, Include, ResolvedInclude, Table, Variable};

    fn with_scalar(name: &str, formula: &str) -> ParsedModel {
        let mut model = ParsedModel::new();
        model.add_scalar(
            name.to_string(),
            Variable::new(name.to_string(), Some(3.0), Some(formula.to_string())),
        );
        model
    }

    fn including(mut model: ParsedModel, namespace: &str, included: ParsedModel) -> ParsedModel {
        model.resolved_includes.insert(
            namespace.to_string(),
            ResolvedInclude {
                include: Include::new(format!("{namespace}.yaml"), namespace.to_string()),
                resolved_path: std::path::PathBuf::from(format!("{namespace}.yaml")),
                model: included,
            },
        );
        model
    }

    /// An input two includes down is named through both, after the model's
    /// own, and the includes are taken in name order
    #[test]
    fn inputs_of_an_includes_include_are_named_through_both() {
        let rates = with_scalar("rate", "=MC.Normal(2, 1)");
        let costs = including(with_scalar("flour", "= MC.Uniform(1, 3)"), "rates", rates);
        let model = including(
            including(
                with_scalar("price", "=MC.Triangular(1, 2, 4)"),
                "costs",
                costs,
            ),
            "a",
            with_scalar("fixed", "=2"),
        );
        let found = uncertain_inputs(&model).unwrap_or_default();
        let names: Vec<&str> = found.iter().map(|u| u.name.as_str()).collect();
        assert_eq!(names, ["price", "@costs.flour", "@costs.@rates.rate"]);
        assert_eq!(found[1].formula, "MC.Uniform(1, 3)");
        assert_eq!(found[2].place, Place::Scalar(Some(3.0)));
    }

    /// A column whose formula is a distribution is one input, with its table
    /// as a row's name takes it
    #[test]
    fn a_column_of_an_include_is_named_with_its_table() {
        let mut table = Table::new("years".to_string());
        table.add_column(Column::new(
            "n".to_string(),
            ColumnValue::Number(vec![1.0, 2.0]),
        ));
        table.add_row_formula("shock".to_string(), "=MC.Normal(0, 1)".to_string());
        table.add_row_formula("twice".to_string(), "=n * 2".to_string());
        let mut included = ParsedModel::new();
        included.add_table(table);
        let model = including(ParsedModel::new(), "b", included);
        assert_eq!(
            uncertain_inputs(&model),
            Ok(vec![Uncertain {
                name: "@b.years.shock".to_string(),
                formula: "MC.Normal(0, 1)".to_string(),
                place: Place::Column {
                    table: "@b.years".to_string(),
                    column: "shock".to_string(),
                    rows: 2,
                },
            }])
        );
    }

    /// A distribution inside a formula is refused with the input's full
    /// name, in a scalar or a column, at any depth
    #[test]
    fn a_distribution_inside_a_formula_is_refused() {
        let inner = with_scalar("floor", "=MAX(MC.Normal(2, 1), 0)");
        let model = including(
            ParsedModel::new(),
            "a",
            including(ParsedModel::new(), "b", inner),
        );
        let err = uncertain_inputs(&model).unwrap_err();
        assert!(
            err.starts_with(
                "@a.@b.floor: its formula =MAX(MC.Normal(2, 1), 0) has a distribution inside it"
            ),
            "{err}"
        );
        let mut table = Table::new("t".to_string());
        table.add_row_formula("x".to_string(), "=1 + MC.Uniform(0, 1)".to_string());
        let mut model = ParsedModel::new();
        model.add_table(table);
        assert!(uncertain_inputs(&model)
            .unwrap_err()
            .starts_with("t.x: its formula =1 + MC.Uniform(0, 1)"));
    }

    /// A distribution with more after it is inside a formula; one whose
    /// parentheses do not close is left to its parser
    #[test]
    fn a_distribution_with_more_after_it_is_inside_a_formula() {
        for formula in ["=MC.Normal(1, 2) + 1", "=MC.Normal(1, 2) * MC.Normal(0, 1)"] {
            let err = uncertain_inputs(&with_scalar("x", formula)).unwrap_err();
            assert!(
                err.starts_with(&format!(
                    "x: its formula {formula} has a distribution inside it"
                )),
                "{err}"
            );
        }
        assert!(ends_at_its_call("MC.Discrete(\"(\", 1)"));
        assert!(ends_at_its_call("MC.Normal(MAX(1, 2), 3) "));
        assert!(ends_at_its_call("MC.Normal(1, 2"));
        assert!(!ends_at_its_call("MC.Normal(1, 2))"));
    }

    /// A file that two includes reach is walked once, where the shortest
    /// chain reads it
    #[test]
    fn a_file_two_includes_reach_is_walked_once() {
        let market = || with_scalar("rate", "=MC.Normal(2, 1)");
        let costs = including(ParsedModel::new(), "market", market());
        let model = including(
            including(ParsedModel::new(), "costs", costs),
            "market",
            market(),
        );
        let found = uncertain_inputs(&model).unwrap_or_default();
        let names: Vec<&str> = found.iter().map(|u| u.name.as_str()).collect();
        assert_eq!(names, ["@market.rate"]);
    }

    /// `MC.` in a text or in a longer name is no distribution
    #[test]
    fn mc_in_a_text_or_a_name_is_not_a_distribution() {
        assert!(wraps_distribution("=MC.Normal(1, 2) + 1"));
        assert!(wraps_distribution("=2*MC.Normal(1, 2)"));
        assert!(!wraps_distribution("=IF(a, \"MC.Normal\", \"b\")"));
        assert!(!wraps_distribution(
            "=@ABMC.x + sales.MC.y + my_MC.z + 価MC.w"
        ));
        assert!(!wraps_distribution("=a + b"));
        let model = with_scalar("label", "=CONCAT(\"MC.\", \"x\")");
        assert_eq!(uncertain_inputs(&model), Ok(vec![]));
    }
}
