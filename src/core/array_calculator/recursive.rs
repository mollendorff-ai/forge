//! Columns that read the row above (`PREV`, ADR-053).
//!
//! `opening: "=PREV(closing, loan.principal)"` and `closing: "=opening -
//! paid"` read each other, but never in the same row: `opening` reads the
//! `closing` of the row above. So the two are calculated together, row by row,
//! instead of one whole column after the other.
//!
//! A dependency is *lagged* when a formula reads a column of its own table
//! only inside the first argument of `PREV`. The calculation order is found
//! in three steps:
//!
//! 1. Without the lagged dependencies the cells must have an order, as
//!    before: a cycle there is a circular dependency.
//! 2. With them, cells that reach each other form a group. A group must be
//!    columns of one table (a cycle through a scalar or another table needs a
//!    whole column before its first row exists).
//! 3. Each group is one step of the order, calculated row by row, its columns
//!    in the order of step 1 within each row.
//!
//! A model without `PREV` has no lagged dependency and no group, and gets the
//! order it always had.

use super::errors::{describe_cycle, locate_error};
use super::evaluator::{self, Value};
use super::graph;
use super::order::{scoped_arguments, Cell};
use super::parser::{Expr, Reference};
use super::rows::column_from;
use super::ArrayCalculator;
use crate::error::{ForgeError, ForgeResult};
use crate::types::{Column, ColumnValue};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// The names a formula of `table` reads in its own row, and the names it
/// reads only in an earlier row (inside the first argument of `PREV`). A
/// column of `table` is given by its short name, however it is written.
fn names_by_row(ast: &Expr, table: &str) -> (HashSet<String>, HashSet<String>) {
    fn walk(
        expr: &Expr,
        own: &str,
        (lagged, hidden): (bool, &mut Vec<String>),
        same: &mut HashSet<String>,
        earlier: &mut HashSet<String>,
    ) {
        match expr {
            Expr::Reference(reference) => {
                let name = match reference {
                    // A name that LET or LAMBDA binds here is no column
                    Reference::Scalar(name) if hidden.contains(name) => return,
                    Reference::Scalar(name) => name.clone(),
                    Reference::TableColumn { table, column } => format!("{table}.{column}"),
                };
                // `sales` and `m.sales` are one column in a formula of `m`
                let name = match name.split_once('.') {
                    Some((table, column)) if table == own => column.to_string(),
                    _ => name,
                };
                if lagged {
                    earlier.insert(name);
                } else {
                    same.insert(name);
                }
            },
            Expr::FunctionCall { name, args } => {
                if let Some(read) = scoped_arguments(name, args) {
                    for (arg, bound) in read {
                        let depth = hidden.len();
                        hidden.extend(bound.into_iter().map(str::to_string));
                        walk(arg, own, (lagged, hidden), same, earlier);
                        hidden.truncate(depth);
                    }
                    return;
                }
                let is_prev = name.eq_ignore_ascii_case("PREV");
                for (i, arg) in args.iter().enumerate() {
                    walk(
                        arg,
                        own,
                        (lagged || (is_prev && i == 0), hidden),
                        same,
                        earlier,
                    );
                }
            },
            Expr::CallResult { callable, args } => {
                walk(callable, own, (lagged, hidden), same, earlier);
                for arg in args {
                    walk(arg, own, (lagged, hidden), same, earlier);
                }
            },
            Expr::ArrayIndex { array, index } => {
                walk(array, own, (lagged, hidden), same, earlier);
                walk(index, own, (lagged, hidden), same, earlier);
            },
            Expr::BinaryOp { left, right, .. } => {
                walk(left, own, (lagged, hidden), same, earlier);
                walk(right, own, (lagged, hidden), same, earlier);
            },
            Expr::Range { start, end } => {
                walk(start, own, (lagged, hidden), same, earlier);
                walk(end, own, (lagged, hidden), same, earlier);
            },
            Expr::UnaryOp { operand, .. } => walk(operand, own, (lagged, hidden), same, earlier),
            Expr::Number(_) | Expr::Text(_) | Expr::Boolean(_) | Expr::Array { .. } => {},
        }
    }
    let (mut same, mut earlier) = (HashSet::new(), HashSet::new());
    walk(
        ast,
        table,
        (false, &mut Vec::new()),
        &mut same,
        &mut earlier,
    );
    earlier.retain(|name| !same.contains(name));
    (same, earlier)
}

/// A row added to the growing column `column`, held as an array among the
/// scalars; a name that holds anything else is left as it is.
fn add_row(scalars: &mut evaluator::NameMap<Value>, column: &str, value: Value) {
    if let Some(Value::Array(values)) = scalars.get_mut(column) {
        values.push(value);
    }
}

/// A row added to the growing column of a table, `(table, column)`.
fn push_row(
    tables: &mut evaluator::NameMap<evaluator::NameMap<std::sync::Arc<Vec<Value>>>>,
    (table, column): (&str, &str),
    value: Value,
) {
    if let Some(values) = tables.get_mut(table).and_then(|t| t.get_mut(column)) {
        std::sync::Arc::make_mut(values).push(value);
    }
}

/// The rows of a growing column that is taken back out of the context.
fn rows_of(value: Option<Value>) -> Vec<Value> {
    match value {
        Some(Value::Array(values)) => values.into_vec(),
        _ => Vec::new(),
    }
}

/// Cells and which reads which (an edge goes from the cell read).
type Graph = graph::Graph<Cell>;

/// One column's name, `table.column`, formula and parsed formula.
type RowFormula = (String, String, String, std::rc::Rc<Expr>);

/// Evaluate `formulas` row by row, in the order given within each row, each
/// column growing by one value per row so the next row can read it.
fn rows_together(
    ctx: &mut evaluator::EvalContext,
    table_name: &str,
    formulas: &[RowFormula],
    row_count: usize,
) -> ForgeResult<Vec<(String, ColumnValue)>> {
    // Each column grows by one value per row, under its bare name and
    // as `table.column`; what the bare name held before comes back
    let before: Vec<Option<Value>> = formulas
        .iter()
        .map(|(column, ..)| {
            ctx.tables
                .entry(table_name.to_string())
                .or_default()
                .insert(column.clone(), Vec::with_capacity(row_count).into());
            // The growing column hides the one laid for the formulas
            ctx.unlay(column);
            ctx.scalars.insert(
                column.clone(),
                Value::Array(Vec::with_capacity(row_count).into()),
            )
        })
        .collect();
    ctx.row_count = Some(row_count);
    ctx.growing_table = Some(table_name.to_string());
    let mut failure = None;
    'rows: for row in 0..row_count {
        ctx.current_row = Some(row);
        for (column, place, formula, ast) in formulas {
            ctx.formula_column = ctx.number_of(table_name, column);
            match evaluator::evaluate_cell(ast, formula, ctx) {
                Ok(value) => {
                    // Nothing else holds the growing column once a row is
                    // evaluated, so this pushes in place without a copy
                    add_row(&mut ctx.scalars, column, value.clone());
                    push_row(&mut ctx.tables, (table_name, column), value);
                },
                Err(e) => {
                    let hint = if e.message.contains("out of bounds") {
                        ". A column calculated with PREV is known only up to the row \
                         being calculated: read it in the same row after it is \
                         calculated, or in the row above through PREV"
                    } else {
                        ""
                    };
                    failure = Some(locate_error(
                        ForgeError::Eval(format!("row {}: {}{hint}", row + 1, e.message)),
                        place,
                        formula,
                    ));
                    break 'rows;
                },
            }
        }
    }
    ctx.growing_table = None;
    let mut results = Vec::with_capacity(formulas.len());
    for ((column, place, formula, _), held) in formulas.iter().zip(before) {
        let values = rows_of(ctx.scalars.remove(column));
        if let Some(held) = held {
            ctx.scalars.insert(column.clone(), held);
        }
        if failure.is_some() {
            // The table was entered above, and nothing removed it
            ctx.tables
                .get_mut(table_name)
                .expect(super::KEPT)
                .remove(column);
            continue;
        }
        match column_from(&values) {
            Ok(values) => results.push((column.clone(), values)),
            Err(e) => failure = Some(locate_error(ForgeError::Eval(e), place, formula)),
        }
    }
    failure.map_or(Ok(results), Err)
}

impl ArrayCalculator {
    /// The columns of its own table that the formula of `table.column` reads
    /// only in an earlier row.
    fn lagged_dependencies(&self, table: &str, column: &str) -> Vec<Cell> {
        let own = &self.model.tables[table];
        let Ok(ast) = self.parsed_by_text(&own.row_formulas[column]) else {
            // A formula that does not parse fails when it is calculated
            return Vec::new();
        };
        let (_, earlier) = names_by_row(&ast, table);
        let mut cells: Vec<Cell> = earlier
            .iter()
            .filter(|name| own.row_formulas.contains_key(*name))
            .map(|name| Cell::Column {
                table: table.to_string(),
                column: name.clone(),
            })
            .collect();
        cells.sort();
        cells
    }

    /// The cells as a graph of every dependency, the same without the lagged
    /// ones, and whether there is a lagged one. Nodes are the cells in order.
    fn dependency_graphs(&self, cells: &BTreeSet<Cell>) -> (Graph, Graph, bool) {
        let mut full = Graph::default();
        let mut same_row = Graph::default();
        let mut index: BTreeMap<&Cell, usize> = BTreeMap::new();
        for cell in cells {
            let node = full.add_node(cell.clone());
            same_row.add_node(cell.clone());
            index.insert(cell, node);
        }
        let mut any_lagged = false;
        for cell in cells {
            let lagged = match cell {
                Cell::Column { table, column } => self.lagged_dependencies(table, column),
                _ => Vec::new(),
            };
            for dep in self.order_dependencies(cell) {
                if let (Some(&from), Some(&to)) = (index.get(&dep), index.get(cell)) {
                    full.add_edge(from, to);
                    if lagged.contains(&dep) {
                        any_lagged = true;
                    } else {
                        same_row.add_edge(from, to);
                    }
                }
            }
        }
        (full, same_row, any_lagged)
    }

    /// Every formula cell (table column or scalar) in dependency order, the
    /// columns that read each other through `PREV` as one step.
    ///
    /// Nodes are added in name order, so the order, and which error is
    /// reported first, is the same on every run.
    pub(super) fn calculation_order(&self) -> ForgeResult<Vec<Cell>> {
        let mut cells: BTreeSet<Cell> = BTreeSet::new();
        for (table_name, table) in &self.model.tables {
            for column in table.row_formulas.keys() {
                cells.insert(Cell::Column {
                    table: table_name.clone(),
                    column: column.clone(),
                });
            }
        }
        for (name, var) in &self.model.scalars {
            if var.formula.is_some() {
                cells.insert(Cell::Scalar(name.clone()));
            }
        }
        for name in self.model.games.keys() {
            cells.insert(Cell::Game(name.clone()));
        }
        if self.model.network.is_some() {
            cells.insert(Cell::Network);
        }

        let (full, same_row, any_lagged) = self.dependency_graphs(&cells);
        let index: BTreeMap<&Cell, usize> = cells.iter().zip(0..).collect();

        let within_a_row = same_row
            .topological_order()
            .ok_or_else(|| ForgeError::CircularDependency(describe_cycle(&same_row)))?;
        if !any_lagged {
            return Ok(within_a_row
                .into_iter()
                .map(|node| same_row[node].clone())
                .collect());
        }
        let position: BTreeMap<usize, usize> = within_a_row
            .iter()
            .enumerate()
            .map(|(at, &node)| (node, at))
            .collect();

        // Cells that reach each other through a lagged dependency
        let mut group_of: BTreeMap<usize, usize> = BTreeMap::new();
        let mut groups: Vec<Cell> = Vec::new();
        for mut component in full.strongly_connected() {
            if component.len() == 1 && !full.contains_edge(component[0], component[0]) {
                continue;
            }
            component.sort_by_key(|node| position[node]);
            let mut columns = Vec::new();
            let mut tables = BTreeSet::new();
            for &node in &component {
                if let Cell::Column { table, column } = &full[node] {
                    tables.insert(table.clone());
                    columns.push(column.clone());
                }
            }
            if columns.len() != component.len() || tables.len() != 1 {
                let mut names: Vec<String> = component.iter().map(|&n| full[n].label()).collect();
                names.sort();
                return Err(ForgeError::CircularDependency(format!(
                    "{} depend on each other. PREV reads the row above, so it breaks a cycle \
                     only among columns of one table; a scalar or another table in the cycle \
                     needs a whole column first",
                    names.join(", ")
                )));
            }
            for &node in &component {
                group_of.insert(node, groups.len());
            }
            groups.push(Cell::Columns {
                table: tables.into_iter().next().unwrap_or_default(),
                columns,
            });
        }

        // The same graph with each group as one node, nodes in name order
        let mut steps = Graph::default();
        let mut step_of: BTreeMap<usize, usize> = BTreeMap::new();
        let mut group_step: BTreeMap<usize, usize> = BTreeMap::new();
        for cell in &cells {
            let node = index[cell];
            let step = match group_of.get(&node) {
                Some(&group) => *group_step
                    .entry(group)
                    .or_insert_with(|| steps.add_node(groups[group].clone())),
                None => steps.add_node(cell.clone()),
            };
            step_of.insert(node, step);
        }
        for &(from, to) in full.edges() {
            let (from, to) = (step_of[&from], step_of[&to]);
            if from != to {
                steps.update_edge(from, to);
            }
        }
        // Cells that reach each other are one step, so the steps have no cycle
        let order = steps
            .topological_order()
            .expect("the cells of a cycle are one step");
        Ok(order.into_iter().map(|node| steps[node].clone()).collect())
    }

    /// Calculate columns of one table that read each other through `PREV`:
    /// row by row, the columns in the order given within each row.
    pub(super) fn calculate_columns(
        &mut self,
        table_name: &str,
        columns: &[String],
    ) -> ForgeResult<()> {
        let table = &self.model.tables[table_name];
        let mut formulas = Vec::with_capacity(columns.len());
        for column in columns {
            let formula = table.row_formulas[column].clone();
            let place = format!("{table_name}.{column}");
            let ast = self
                .parsed_by_text(&formula)
                .and_then(|ast| {
                    self.check_ambiguous_names_by_text(&formula, None, table)?;
                    Ok(ast)
                })
                .map_err(|e| locate_error(e, &place, &formula))?;
            // A whole column of the group does not exist until its last row (ADR-058)
            let whole = super::whole_column::whole_column_names(&ast);
            if let Some(name) = columns.iter().find(|c| {
                whole.contains(c.as_str()) || whole.contains(&format!("{table_name}.{c}"))
            }) {
                return Err(locate_error(
                    ForgeError::Eval(format!(
                        "reads all of {table_name}.{name}, which is calculated row by row with \
                         this column through PREV, so it needs a whole column first"
                    )),
                    &place,
                    &formula,
                ));
            }
            formulas.push((column.clone(), place, formula, ast));
        }
        let row_count = table.row_count();
        if row_count == 0 {
            let (_, place, formula, _) = &formulas[0];
            return Err(locate_error(
                ForgeError::Eval("Cannot evaluate on empty table".to_string()),
                place,
                formula,
            ));
        }

        let results = self.evaluate_in_context(Some(table_name), None, |ctx| {
            rows_together(ctx, table_name, &formulas, row_count)
        })?;

        for (column, values) in results {
            self.forget_laid_column(table_name, &column);
            let stored = self.model.tables.get_mut(table_name).expect(super::KEPT);
            stored.add_column(Column::new(column, values));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    //! Tests of `PREV` and of columns calculated together row by row (ADR-053).
    //! Expected numbers are worked out by hand in each test.

    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table, Variable};

    fn model(data: &[(&str, Vec<f64>)], formulas: &[(&str, &str)]) -> ParsedModel {
        let mut table = Table::new("t".to_string());
        for (column, values) in data {
            table.add_column(Column::new(
                (*column).to_string(),
                ColumnValue::Number(values.clone()),
            ));
        }
        for (column, formula) in formulas {
            table.add_row_formula((*column).to_string(), (*formula).to_string());
        }
        let mut model = ParsedModel::new();
        model.add_table(table);
        model
    }

    fn numbers(model: &ParsedModel, column: &str) -> Vec<f64> {
        let values = &model.tables["t"].columns[column].values;
        // The numbers of a column of numbers; a column of anything else has none
        values.numbers().map(|n| n.to_vec()).unwrap_or_default()
    }

    fn calculate(model: ParsedModel) -> Result<ParsedModel, String> {
        ArrayCalculator::new(model)
            .calculate_all()
            .map_err(|e| e.to_string())
    }

    #[test]
    fn a_column_reads_its_own_row_above() {
        let m = calculate(model(
            &[("x", vec![10.0, 20.0, 30.0, 40.0])],
            &[
                ("running", "=PREV(running, 0) + x"),
                ("growth", "=PREV(growth, 100) * 1.1"),
            ],
        ))
        .unwrap();
        assert_eq!(numbers(&m, "running"), [10.0, 30.0, 60.0, 100.0]);
        // 100 * 1.1 in the first row, then 1.1 times the row above
        let growth = numbers(&m, "growth");
        for (got, want) in growth.iter().zip([110.0, 121.0, 133.1, 146.41]) {
            assert!((got - want).abs() < 1e-9, "{growth:?}");
        }
    }

    /// `running` holds 100 from an earlier calculation and is laid with it
    /// while it is calculated row by row; `double` then reads the new
    /// `running`, 10, 30, 60, 100 (by hand), so 20, 60, 120, 200 and not 200
    /// in each row (E-MONTE-CARLO-SPEED)
    #[test]
    fn a_column_calculated_row_by_row_is_laid_with_its_new_values() {
        let m = calculate(model(
            &[
                ("x", vec![10.0, 20.0, 30.0, 40.0]),
                ("running", vec![100.0; 4]),
            ],
            &[
                ("running", "=PREV(running, 0) + x"),
                ("double", "=running * 2"),
            ],
        ))
        .unwrap();
        assert_eq!(numbers(&m, "running"), [10.0, 30.0, 60.0, 100.0]);
        assert_eq!(numbers(&m, "double"), [20.0, 60.0, 120.0, 200.0]);
    }

    /// opening reads closing in the row above; closing reads opening in its own
    /// row. A loan of 1000 at 1% a period, paying 300:
    /// 1000 -> +10 -300 = 710 -> +7.10 -300 = 417.10 -> +4.171 -300 = 121.271
    #[test]
    fn columns_that_read_each_other_are_calculated_row_by_row() {
        let mut m = model(
            &[("n", vec![1.0, 2.0, 3.0])],
            &[
                ("opening", "=PREV(closing, loan.principal)"),
                ("interest", "=opening * 0.01"),
                ("closing", "=opening + interest - 300"),
            ],
        );
        m.add_scalar(
            "loan.principal".to_string(),
            Variable::new("loan.principal".to_string(), Some(1000.0), None),
        );
        m.add_scalar(
            "loan.left".to_string(),
            Variable::new(
                "loan.left".to_string(),
                None,
                Some("=INDEX(t.closing, 3)".to_string()),
            ),
        );
        let m = calculate(m).unwrap();
        assert_eq!(numbers(&m, "opening"), [1000.0, 710.0, 417.1]);
        let closing = numbers(&m, "closing");
        for (got, want) in closing.iter().zip([710.0, 417.1, 121.271]) {
            assert!((got - want).abs() < 1e-9, "{closing:?}");
        }
        // A scalar that reads the group is calculated after it
        assert!((m.scalars["loan.left"].value.unwrap() - 121.271).abs() < 1e-9);
    }

    #[test]
    fn prev_reads_any_expression_and_any_number_of_rows_back() {
        let m = calculate(model(
            &[("x", vec![1.0, 2.0, 3.0, 4.0])],
            &[
                ("two_back", "=PREV(x, -1, 2)"),
                ("sum_above", "=PREV(x + x * 10, 0)"),
                ("change", "=x - PREV(x, x)"),
                ("row", "=PREV(ROW(), 0)"),
                // The first-row value is read in the formula's own row
                ("first", "=PREV(x, x * 100)"),
                ("nested", "=PREV(PREV(x, 7), 9)"),
            ],
        ))
        .unwrap();
        assert_eq!(numbers(&m, "two_back"), [-1.0, -1.0, 1.0, 2.0]);
        assert_eq!(numbers(&m, "sum_above"), [0.0, 11.0, 22.0, 33.0]);
        assert_eq!(numbers(&m, "change"), [0.0, 1.0, 1.0, 1.0]);
        assert_eq!(numbers(&m, "row"), [0.0, 1.0, 2.0, 3.0]);
        assert_eq!(numbers(&m, "first"), [100.0, 1.0, 2.0, 3.0]);
        assert_eq!(numbers(&m, "nested"), [9.0, 7.0, 1.0, 2.0]);
    }

    /// A column that another reads only through PREV, without a cycle, is still
    /// calculated first as a whole, and a text column works row by row too.
    #[test]
    fn a_lagged_read_without_a_cycle_and_a_text_column() {
        let m = calculate(model(
            &[("x", vec![1.0, 2.0, 3.0])],
            &[
                ("double", "=x * 2"),
                ("above", "=PREV(double, 0)"),
                (
                    "label",
                    "=IF(PREV(label, \"\") = \"\", \"first\", \"later\")",
                ),
            ],
        ))
        .unwrap();
        assert_eq!(numbers(&m, "above"), [0.0, 2.0, 4.0]);
        assert_eq!(
            m.tables["t"].columns["label"].values,
            ColumnValue::Text(vec!["first".into(), "later".into(), "later".into()])
        );
    }

    #[test]
    fn what_prev_refuses() {
        for (formulas, why) in [
            // A column that reads itself in its own row is still circular
            (
                vec![("a", "=a + 1")],
                "refers to itself (to read the row above, write PREV",
            ),
            (
                vec![("a", "=b + 1"), ("b", "=a * 2")],
                "depend on each other",
            ),
            // A cycle within the row stays one, whatever PREV does elsewhere
            (
                vec![("a", "=PREV(b, 0) + b"), ("b", "=a * 2")],
                "depend on each other",
            ),
            (
                vec![("a", "=PREV(x)")],
                "PREV takes a value, what to use in the first row",
            ),
            (vec![("a", "=PREV(x, 0, 0)")], "whole number, 1 or more"),
            (vec![("a", "=PREV(x, 0, 1.5)")], "whole number, 1 or more"),
            // Reading the whole of a column being calculated row by row (ADR-058)
            (
                vec![("a", "=PREV(b, 0) + 1"), ("b", "=a + INDEX(a, 3)")],
                "reads all of t.a, which is calculated row by row",
            ),
            (
                vec![("a", "=PREV(b, 0) + 1"), ("b", "=a - SUM(a)")],
                "so it needs a whole column first",
            ),
        ] {
            let err = calculate(model(&[("x", vec![1.0, 2.0, 3.0])], &formulas)).unwrap_err();
            assert!(err.contains(why), "{formulas:?}: {err}");
        }

        // PREV has no row above in a scalar
        let mut m = model(&[("x", vec![1.0, 2.0])], &[]);
        m.add_scalar(
            "s".to_string(),
            Variable::new("s".to_string(), None, Some("=PREV(1, 2)".to_string())),
        );
        assert!(calculate(m)
            .unwrap_err()
            .contains("only in a table's row formula"));

        // A cycle through a scalar needs the whole column before its first row
        let mut m = model(
            &[("x", vec![1.0, 2.0])],
            &[("a", "=PREV(b, 0) + 1"), ("b", "=total * 2")],
        );
        m.add_scalar(
            "total".to_string(),
            Variable::new("total".to_string(), None, Some("=SUM(t.a)".to_string())),
        );
        let err = calculate(m).unwrap_err();
        assert!(err.contains("only among columns of one table"), "{err}");
    }

    /// PREV of a column of another table reads that table's row above (the other
    /// table is calculated first), and a column may name itself in full.
    #[test]
    fn prev_across_tables_and_by_full_name() {
        let mut m = model(
            &[("v", vec![1.0, 2.0, 3.0, 4.0])],
            &[("cum", "=PREV(t.cum, 0) + v")],
        );
        let mut other = Table::new("u".to_string());
        other.add_column(Column::new(
            "w".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0, 40.0]),
        ));
        other.add_row_formula("from_t".to_string(), "=PREV(t.cum, -1) + w".to_string());
        m.add_table(other);
        let m = calculate(m).unwrap();
        assert_eq!(numbers(&m, "cum"), [1.0, 3.0, 6.0, 10.0]);
        assert_eq!(
            m.tables["u"].columns["from_t"].values,
            ColumnValue::Number(vec![9.0, 21.0, 33.0, 46.0])
        );
    }

    /// The error of a row names the column and the row, and the other columns of
    /// the group are not left half calculated.
    #[test]
    fn an_error_in_a_row_names_the_column_and_the_row() {
        let err = calculate(model(
            &[("x", vec![1.0, 0.0, 3.0])],
            &[("a", "=PREV(b, 1) / x"), ("b", "=a + 1")],
        ))
        .unwrap_err();
        assert!(err.contains("t.a row 2:"), "{err}");
    }

    /// `stock` reads the `sales` of its own row and, through `PREV`, of the
    /// row above, each written `sales` or `t.sales`: one column by either name
    /// (roadmap E-PREV-COLUMN-BY-BOTH-ITS-NAMES). By hand, `sales` being the
    /// `stock` of the row above (10 at first) plus n: 11, 22; 24, 37; 40, 56;
    /// 60, 80. With `stock` the rise in sales: 11, 11; 13, 2; 5, -8; -4, -9.
    #[test]
    fn a_column_read_by_both_its_names_is_one_column() {
        let near_far = [
            ("sales", "sales"),
            ("t.sales", "t.sales"),
            ("t.sales", "sales"),
            ("sales", "t.sales"),
        ];
        for (near, far) in near_far {
            for (stock, sales_by_hand, stock_by_hand) in [
                (
                    format!("={near} * 2 - PREV({far}, 0)"),
                    [11.0, 24.0, 40.0, 60.0],
                    [22.0, 37.0, 56.0, 80.0],
                ),
                (
                    format!("=IFERROR({near}, 0) - PREV({far}, 0)"),
                    [11.0, 13.0, 5.0, -4.0],
                    [11.0, 2.0, -8.0, -9.0],
                ),
            ] {
                let m = calculate(model(
                    &[("n", vec![1.0, 2.0, 3.0, 4.0])],
                    &[("sales", "=PREV(stock, 10) + n"), ("stock", &stock)],
                ))
                .unwrap_or_else(|e| panic!("{stock}: {e}"));
                assert_eq!(numbers(&m, "sales"), sales_by_hand, "{stock}");
                assert_eq!(numbers(&m, "stock"), stock_by_hand, "{stock}");
            }
            // Read in the same row both ways round, it is a cycle still
            let stock = format!("={near} - PREV({far}, 0)");
            let err = calculate(model(
                &[("n", vec![1.0, 2.0])],
                &[("sales", "=stock + n"), ("stock", &stock)],
            ))
            .unwrap_err();
            assert!(err.contains("Circular"), "{stock}: {err}");
        }
    }

    mod error_paths {
        //! What a group of columns that read each other through `PREV` says when
        //! one of them fails, and how its rows are kept.

        use super::{calculate, model, numbers};
        use crate::core::array_calculator::recursive::{add_row, names_by_row, push_row, rows_of};
        use crate::core::array_calculator::{evaluator, evaluator::Value, parser, tokenizer};
        use crate::types::{ColumnValue, ParsedModel, Variable};
        use std::sync::Arc;

        /// `a` reads the `b` of the row above, and `b` reads `a`, over `x`
        fn group(b: &str, x: Vec<f64>) -> ParsedModel {
            model(&[("x", x)], &[("a", "=PREV(b, 0) + x"), ("b", b)])
        }

        #[test]
        fn a_group_that_fails_says_where_and_what_it_left_out() {
            for (b, x, want) in [
                (
                    "=IF(x > 1, {1, 2}, a)",
                    vec![1.0, 2.0],
                    "t.b row 2: the result has 2 values, and a row formula gives one value a \
                     row. Aggregate it with a function such as SUM or INDEX (formula: =IF(x > \
                     1, {1, 2}, a))",
                ),
                (
                    "=a +",
                    vec![1.0, 2.0],
                    "t.b: syntax error: Unexpected end of expression (formula: =a +)",
                ),
                (
                    "=a + 1",
                    vec![],
                    "t.a: Cannot evaluate on empty table (formula: =PREV(b, 0) + x)",
                ),
                (
                    "=a + OFFSET(a, 1, 0)",
                    vec![1.0, 2.0],
                    "t.b row 1: OFFSET: row out of bounds. A column calculated with PREV is known only up to the row being calculated: read it in the same row after it is calculated, or in the row above through PREV (formula: =a + OFFSET(a, 1, 0))",
                ),
                (
                    "=a + INDEX(a, 2)",
                    vec![1.0, 2.0],
                    "t.b: reads all of t.a, which is calculated row by row with this column through PREV, so it needs a whole column first (formula: =a + INDEX(a, 2))",
                ),
            ] {
                let err = calculate(group(b, x)).unwrap_err();
                assert_eq!(err, format!("Formula evaluation error: {want}"), "{b}");
            }
        }

        #[test]
        fn a_name_that_fits_two_scalars_is_refused_in_a_group() {
            let mut m = group("=a + price", vec![1.0]);
            for path in ["p.price", "q.price"] {
                m.scalars.insert(
                    path.to_string(),
                    Variable::new(path.to_string(), Some(7.0), None),
                );
            }
            assert_eq!(
                calculate(m).unwrap_err(),
                "Formula evaluation error: t.b: Name 'price' in formula '=a + price' is ambiguous: it matches p.price, q.price. Use the full name. (formula: =a + price)"
            );
        }

        #[test]
        fn a_column_of_true_and_false_and_a_scalar_of_a_columns_name_are_kept() {
            let bools = calculate(group("=a > 0", vec![1.0, 2.0])).unwrap();
            assert_eq!(numbers(&bools, "a"), [1.0, 3.0]);
            assert_eq!(
                bools.tables["t"].columns["b"].values,
                ColumnValue::Boolean(vec![true, true])
            );
            // A scalar called `b` is what `b` means outside the table, and is back after it
            let mut m = group("=a + 1", vec![1.0, 2.0]);
            m.scalars.insert(
                "b".to_string(),
                Variable::new("b".to_string(), Some(7.0), None),
            );
            let m = calculate(m).unwrap();
            assert_eq!(numbers(&m, "b"), [2.0, 5.0]);
            assert_eq!(m.scalars["b"].value, Some(7.0));
        }

        #[test]
        fn a_formula_names_the_columns_it_reads_in_its_row_and_in_an_earlier_one() {
            let names = |formula: &str| {
                let ast = parser::parse(tokenizer::tokenize(formula).unwrap()).unwrap();
                let (same, earlier) = names_by_row(&ast, "t");
                let sorted = |names: std::collections::HashSet<String>| {
                    let mut names: Vec<String> = names.into_iter().collect();
                    names.sort();
                    names
                };
                (sorted(same), sorted(earlier))
            };
            assert_eq!(
                names("x[1] + PREV(y, 0)"),
                (vec!["x".to_string()], vec!["y".to_string()])
            );
            assert_eq!(
                names("SUM(a:b) + PREV(y, 0)"),
                (
                    vec!["a".to_string(), "b".to_string()],
                    vec!["y".to_string()]
                )
            );
            assert_eq!(names("{1, 2}[1]"), (vec![], vec![]));
            // A column of the table is one name, and one of another table keeps its own
            assert_eq!(
                names("t.y + PREV(y, 0) + PREV(t.z, 0) + PREV(u.y, 0)"),
                (
                    vec!["y".to_string()],
                    vec!["u.y".to_string(), "z".to_string()]
                )
            );
            // A name that LET binds is no column of the row: y is read only
            // through PREV
            assert_eq!(
                names("LET(y, 2, y * 3) + PREV(y, 0)"),
                (vec![], vec!["y".to_string()])
            );
        }

        #[test]
        fn rows_are_added_to_a_growing_column_and_nothing_else() {
            let one = || Value::Array(Arc::new(vec![Value::Number(1.0)]).into());
            let mut scalars = evaluator::NameMap::default();
            scalars.insert("a".to_string(), one());
            scalars.insert("n".to_string(), Value::Number(1.0));
            add_row(&mut scalars, "a", Value::Number(2.0));
            // What is not a growing column, or is not there, is left as it is
            add_row(&mut scalars, "n", Value::Number(2.0));
            add_row(&mut scalars, "missing", Value::Number(2.0));
            let grown = Value::Array(Arc::new(vec![Value::Number(1.0), Value::Number(2.0)]).into());
            assert_eq!(scalars["a"], grown);
            assert_eq!(scalars["n"], Value::Number(1.0));
            assert_eq!(scalars.len(), 2);

            let mut tables = evaluator::NameMap::default();
            let mut columns = evaluator::NameMap::default();
            columns.insert("c".to_string(), Arc::new(vec![Value::Number(1.0)]));
            tables.insert("t".to_string(), columns);
            push_row(&mut tables, ("t", "c"), Value::Number(2.0));
            push_row(&mut tables, ("t", "missing"), Value::Number(2.0));
            push_row(&mut tables, ("missing", "c"), Value::Number(2.0));
            assert_eq!(*tables["t"]["c"], [Value::Number(1.0), Value::Number(2.0)]);
            assert_eq!(tables["t"].len(), 1);
            assert_eq!(tables.len(), 1);

            assert_eq!(
                rows_of(Some(grown)),
                [Value::Number(1.0), Value::Number(2.0)]
            );
            assert_eq!(rows_of(Some(Value::Number(1.0))), []);
            assert_eq!(rows_of(None), []);
        }
    }
}
