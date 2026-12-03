mod context;
mod errors;
pub mod evaluator;
mod formats;
mod games;
mod graph;
mod includes;
mod inputs;
mod names;
mod network;
mod order;
pub mod parser;
mod plan;
mod recursive;
pub mod references;
pub mod tokenizer;
pub mod whole_column;

use crate::error::{ForgeError, ForgeResult};
use crate::types::{Column, ColumnValue, ParsedModel, Table};
use std::collections::HashMap;
use std::rc::Rc;

use context::column_numbers;
use errors::{failure_report, locate_error, not_a_number};
use includes::IncludedTable;
use names::Sections;
use order::Cell;
pub use plan::CalcPlan;

/// Array-aware calculator for v1.0.0 models
/// Handles both row-wise (element-wise) and aggregation formulas
pub struct ArrayCalculator {
    model: ParsedModel,
    /// Scalars of included files as `@namespace.path`, calculated before the
    /// model (see [`ArrayCalculator::included_values`]).
    included: Vec<(String, evaluator::Value)>,
    /// Tables of included files as `@namespace.table`, with their calculated
    /// columns and the file they come from
    included_tables: Vec<IncludedTable>,
    /// Scalar names by their last part (`price` -> [`a.price`, `b.price`]),
    /// sorted. Calculation sets values, never names, so it is built once.
    by_last_part: std::cell::OnceCell<HashMap<String, Vec<String>>>,
    /// Each section's scalars by their last part, and the last parts that
    /// name one scalar only (see [`ArrayCalculator::short_names`]); built once
    sections: std::cell::OnceCell<Sections>,
    /// Every value a formula can read by its full name (scalars, included
    /// values, tables, scenarios), kept up to date as cells are calculated,
    /// so it is not rebuilt for each formula (see [`ArrayCalculator::evaluate_in_context`]).
    ctx: Option<evaluator::EvalContext>,
    /// Parsed formulas, order and name resolution, shared with other
    /// calculations of models with the same formulas
    plan: Rc<CalcPlan>,
    /// [`plan::fingerprint`] of the model as given, set by `calculate_all`
    fingerprint: u64,
    /// Position in the calculation order of the cell being calculated
    step: Option<usize>,
    /// What each game calculated so far worked out, for messages about a
    /// result it does not have
    game_reports: std::collections::BTreeMap<String, crate::games::GameReport>,
    /// Each game played once calculated so far, with its payoffs worked
    /// out: the round of a tournament
    game_tables: std::collections::BTreeMap<String, crate::games::table::Table>,
    /// The network as last calculated, each probability worked out
    worked_network: Option<crate::bayesian::BayesianConfig>,
}

/// What a calculation of every cell left: the failures, each starting with
/// its cell's name; the cells not calculated because they use a failed one;
/// and every failed or skipped cell.
#[derive(Default)]
struct Outcome {
    failures: Vec<String>,
    skipped: Vec<(Cell, Cell)>,
    failed: std::collections::BTreeSet<Cell>,
}

impl Outcome {
    /// The error for the failures, both lists in name order
    fn report(mut self) -> ForgeError {
        self.failures.sort();
        self.skipped.sort_by_key(|(cell, _)| cell.label());
        failure_report(&self.failures, &self.skipped)
    }
}

/// Why a lookup that cannot miss does not check: what was read a moment ago is
/// still there.
const KEPT: &str = "it was read a moment ago, and nothing removed it";

impl ArrayCalculator {
    #[must_use]
    pub fn new(model: ParsedModel) -> Self {
        Self::with_plan(model, CalcPlan::new())
    }

    /// A calculator that reuses `plan`: what an earlier calculation of a model
    /// with the same names and formulas worked out (parsed formulas, the
    /// calculation order, name resolution) is not worked out again. Results
    /// are the same as with [`ArrayCalculator::new`].
    #[must_use]
    pub const fn with_plan(model: ParsedModel, plan: Rc<CalcPlan>) -> Self {
        Self {
            model,
            included: Vec::new(),
            included_tables: Vec::new(),
            by_last_part: std::cell::OnceCell::new(),
            sections: std::cell::OnceCell::new(),
            ctx: None,
            plan,
            fingerprint: 0,
            step: None,
            game_reports: std::collections::BTreeMap::new(),
            game_tables: std::collections::BTreeMap::new(),
            worked_network: None,
        }
    }

    /// Calculate all formulas in the model
    /// Returns updated model with calculated values
    ///
    /// # Errors
    ///
    /// Returns an error if formula evaluation fails (circular dependency,
    /// unknown variable reference, or invalid expression).
    ///
    /// # Panics
    ///
    /// Panics if the model's table map is in an inconsistent state (should not
    /// occur with valid `ParsedModel` construction).
    pub fn calculate_all(mut self) -> ForgeResult<ParsedModel> {
        let outcome = self.calculate_cells()?;
        if outcome.failures.is_empty() {
            formats::check_formula_formats(&self.model)?;
            return Ok(self.model);
        }
        Err(outcome.report())
    }

    /// Calculate the model for one scalar, `name`, and return its value.
    ///
    /// Every cell is calculated, as [`Self::calculate_all`] does, but a failed
    /// formula that `name` does not use does not fail the answer: a search
    /// that moves an input (goal seek, break-even, sensitivity) can pass
    /// through values where an output it does not ask for has no answer, such
    /// as an IRR with cash flows of one sign.
    ///
    /// # Errors
    ///
    /// Returns the calculation's report when `name` failed or uses a failed
    /// cell, or when the model cannot be calculated at all (a cycle, a table
    /// of uneven columns); and an error when `name` is not a scalar with a
    /// value.
    pub fn calculate_scalar(mut self, name: &str) -> ForgeResult<f64> {
        let outcome = self.calculate_cells()?;
        if outcome.failed.contains(&Cell::Scalar(name.to_string())) {
            return Err(outcome.report());
        }
        if outcome.failures.is_empty() {
            formats::check_formula_formats(&self.model)?;
        }
        self.model
            .scalars
            .get(name)
            .ok_or_else(|| {
                ForgeError::Validation(
                    self.missing_game_result(name)
                        .or_else(|| self.missing_network_result(name))
                        .unwrap_or_else(|| format!("Output variable '{name}' not found in model")),
                )
            })?
            .value
            .ok_or_else(|| ForgeError::Validation(format!("Output variable '{name}' has no value")))
    }

    /// Calculate the model for some outputs, scalars and columns of tables,
    /// and return it. As [`Self::calculate_scalar`] does for one scalar, a
    /// failed formula that none of them uses does not fail the answer: a
    /// search that moves an input through many simulations (`forge simulate
    /// --seek`) can pass through values where a result it does not ask for
    /// has no answer, such as a ratio over an input at 0.
    ///
    /// # Errors
    ///
    /// Returns the calculation's report when an output failed or uses a failed
    /// cell, or when the model cannot be calculated at all (a cycle, a table
    /// of uneven columns).
    pub fn calculate_outputs(
        mut self,
        scalars: &[String],
        columns: &[(String, String)],
    ) -> ForgeResult<ParsedModel> {
        let outcome = self.calculate_cells()?;
        let asked =
            scalars
                .iter()
                .map(|name| Cell::Scalar(name.clone()))
                .chain(columns.iter().map(|(table, column)| Cell::Column {
                    table: table.clone(),
                    column: column.clone(),
                }));
        if asked.into_iter().any(|cell| outcome.failed.contains(&cell)) {
            return Err(outcome.report());
        }
        if outcome.failures.is_empty() {
            formats::check_formula_formats(&self.model)?;
        }
        Ok(self.model)
    }

    /// Calculate every cell of the model in order. A failing cell does not
    /// stop the calculation: every cell that does not use it is still
    /// calculated, so all errors are reported at once. A failed cell gets no
    /// value, so nothing can read a number from it.
    ///
    /// # Errors
    ///
    /// Returns an error when the model cannot be calculated at all: an
    /// included file that fails, uneven columns in a table with row formulas,
    /// or a cycle.
    fn calculate_cells(&mut self) -> ForgeResult<Outcome> {
        self.clear_game_results();
        self.clear_network_results();
        self.fingerprint = plan::fingerprint(&self.model);
        (self.included, self.included_tables) = self.included_values()?;

        // A formula scalar's stored value (from the file, an import or an
        // earlier run) is never read: it is unknown until it is recalculated.
        // Callers that set a value on purpose (scenarios, sensitivity,
        // simulation) clear the formula when they do.
        for var in self.model.scalars.values_mut() {
            if var.formula.is_some() {
                var.value = None;
                var.is_date = false;
            }
        }

        // Row formulas need aligned columns
        let mut table_names: Vec<String> = self.model.tables.keys().cloned().collect();
        table_names.sort();
        for table_name in &table_names {
            let table = &self.model.tables[table_name];
            if !table.row_formulas.is_empty() {
                if let Err(e) = table.validate_lengths() {
                    return Err(ForgeError::Eval(format!("Table '{table_name}': {e}")));
                }
            }
        }

        // One order for table columns and scalars together, so a column that
        // uses a calculated scalar, and a scalar that sums a calculated
        // column, both see the current value.
        let mut outcome = Outcome::default();
        let order = self.planned_order()?;
        for (step, (cell, dependencies)) in order.iter().enumerate() {
            self.step = Some(step);
            let blocked_by = dependencies
                .iter()
                .find(|dep| outcome.failed.contains(*dep));
            if let Some(dep) = blocked_by {
                outcome.skipped.push((cell.clone(), dep.clone()));
                outcome.failed.extend(cell.members());
                continue;
            }
            let result = match cell {
                Cell::Column { table, column } => self.calculate_column(table, column),
                Cell::Scalar(name) => self.calculate_scalar_cell(name),
                Cell::Columns { table, columns } => self.calculate_columns(table, columns),
                Cell::Game(name) => self.calculate_game(name),
                Cell::Network => self.calculate_network_cell(),
            };
            if let Err(e) = result {
                outcome.failures.push(failure_text(e));
                outcome.failed.extend(cell.members());
            }
        }
        Ok(outcome)
    }

    /// Calculate one row-formula column and store it in its table
    fn calculate_column(&mut self, table_name: &str, col_name: &str) -> ForgeResult<()> {
        let formula = self.model.tables[table_name].row_formulas[col_name].clone();
        self.check_game_results(&formula)
            .and_then(|()| self.check_network_results(&formula))
            .map_err(|e| locate_error(e, &format!("{table_name}.{col_name}"), &formula))?;
        let result = self
            .evaluate_rowwise_formula_ast(table_name, col_name, &formula)
            .map_err(|e| locate_error(e, &format!("{table_name}.{col_name}"), &formula))?;
        // The evaluation kept the context, and the table is the one just read
        let ctx = self.ctx.as_mut().expect(KEPT);
        ctx.tables
            .entry(table_name.to_string())
            .or_default()
            .insert(col_name.to_string(), column_values(&result).into());
        let stored = self.model.tables.get_mut(table_name).expect(KEPT);
        stored.add_column(Column::new(col_name.to_string(), result));
        Ok(())
    }

    /// Calculate one scalar formula and store its value
    fn calculate_scalar_cell(&mut self, scalar_name: &str) -> ForgeResult<()> {
        // Only a scalar with a formula is a step of the order
        let formula = self.model.scalars[scalar_name]
            .formula
            .clone()
            .unwrap_or_default();
        self.check_game_results(&formula)
            .and_then(|()| self.check_network_results(&formula))
            .map_err(|e| locate_error(e, scalar_name, &formula))?;
        let (value, is_date) = self
            .evaluate_scalar_formula_ast(scalar_name, &formula)
            .map_err(|e| locate_error(e, scalar_name, &formula))?;
        let var = self.model.scalars.get_mut(scalar_name).expect(KEPT);
        var.value = Some(value);
        var.is_date = is_date;
        // The scalar has a value now, which the context holds too
        let held = scalar_value(var).expect(KEPT);
        self.ctx
            .as_mut()
            .expect(KEPT)
            .scalars
            .insert(scalar_name.to_string(), held);
        Ok(())
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // AST-BASED FORMULA EVALUATION (v5.2.0 - Parser Architecture Refactor)
    // ═══════════════════════════════════════════════════════════════════════════

    /// The values every formula can read by their full name: scalars,
    /// values of included files (`@namespace.path`), tables and scenarios.
    fn base_context(&self) -> evaluator::EvalContext {
        let mut ctx = evaluator::EvalContext::new();
        for (name, scalar) in &self.model.scalars {
            if let Some(value) = scalar_value(scalar) {
                ctx.scalars.insert(name.clone(), value);
            }
        }
        for (name, value) in &self.included {
            ctx.scalars.insert(name.clone(), value.clone());
        }
        for table in &self.included_tables {
            ctx.tables.insert(
                table.name.clone(),
                table
                    .columns
                    .iter()
                    .map(|(name, values)| (name.clone(), values.clone().into()))
                    .collect(),
            );
        }
        ctx.column_numbers = std::rc::Rc::new(
            self.model
                .tables
                .iter()
                .map(|(name, table)| (name.clone(), column_numbers(table)))
                .collect(),
        );
        for (table_name, tbl) in &self.model.tables {
            let columns = tbl
                .columns
                .iter()
                .map(|(col_name, col)| (col_name.clone(), column_values(&col.values).into()))
                .collect();
            ctx.tables.insert(table_name.clone(), columns);
        }
        for (scenario_name, scenario) in &self.model.scenarios {
            ctx.scenarios.insert(
                scenario_name.clone(),
                scenario.overrides.clone().into_iter().collect(),
            );
        }
        ctx
    }

    /// The value of scalar `full`, read from the shared context, which mirrors
    /// the model's scalar values.
    fn model_value(&self, ctx: &evaluator::EvalContext, full: &str) -> Option<evaluator::Value> {
        debug_assert_eq!(
            ctx.scalars.get(full).and_then(evaluator::Value::as_number),
            self.model.scalars.get(full).and_then(|s| s.value),
            "context and model disagree on {full}"
        );
        ctx.scalars.get(full).cloned()
    }

    /// Evaluate with the context a formula of `table` (row formulas) or of
    /// section `section` (scalar formulas) sees: every value by its full name,
    /// then the short names (`price` for `summary.price`) that resolve to
    /// exactly one scalar from that section, then the columns of `table` by
    /// their own names. The columns, and the few short names that hide a name
    /// of their own, are laid over the shared context for this formula only
    /// and removed afterwards; the other short names are read through
    /// `aliases`, so a formula does not pay for every name in the model.
    fn evaluate_in_context<R>(
        &mut self,
        table: Option<&str>,
        section: Option<&str>,
        evaluate: impl FnOnce(&mut evaluator::EvalContext) -> R,
    ) -> R {
        let mut laid = self.lay_context(table, section);
        let result = evaluate(&mut laid.ctx);
        self.restore_context(laid);
        result
    }

    /// What the current step of the order worked out in an earlier
    /// calculation (`get`), or else `compute` it and keep it (`set`).
    fn step_cached<T: Clone>(
        &self,
        get: impl Fn(&plan::Step) -> Option<T>,
        set: impl FnOnce(&mut plan::Step, T),
        compute: impl FnOnce() -> ForgeResult<T>,
    ) -> ForgeResult<T> {
        let index = self
            .step
            .expect("a formula is evaluated in a step of the order");
        let fingerprint = self.fingerprint;
        if let Some(found) = self
            .plan
            .structure(fingerprint, |s| s.steps.get(index).and_then(&get))
        {
            return Ok(found);
        }
        let value = compute()?;
        // The plan has a step for each place of the order
        self.plan
            .structure(fingerprint, |s| set(&mut s.steps[index], value.clone()));
        Ok(value)
    }

    /// A formula's syntax tree, parsed once per plan.
    fn parsed(&self, formula: &str) -> ForgeResult<Rc<parser::Expr>> {
        self.step_cached(
            |step| step.ast.clone(),
            |step, ast| step.ast = Some(ast),
            || self.parsed_by_text(formula),
        )
    }

    fn parsed_by_text(&self, formula: &str) -> ForgeResult<Rc<parser::Expr>> {
        let body = formula.trim_start_matches('=').trim();
        self.plan
            .ast(body, || {
                let tokens = tokenizer::tokenize(body)
                    .map_err(|e| format!("syntax error: {}", e.message))?;
                parser::parse(tokens).map_err(|e| format!("syntax error: {}", e.message))
            })
            .map_err(ForgeError::Eval)
    }

    /// Evaluate a row-wise formula using the AST evaluator
    fn evaluate_rowwise_formula_ast(
        &mut self,
        table_name: &str,
        col_name: &str,
        formula: &str,
    ) -> ForgeResult<ColumnValue> {
        let table = &self.model.tables[table_name];
        let ast = self.parsed(formula)?;

        self.check_ambiguous_names(formula, None, table)?;
        let row_count = table.row_count();
        if row_count == 0 {
            return Err(ForgeError::Eval(
                "Cannot evaluate on empty table".to_string(),
            ));
        }
        self.evaluate_in_context(Some(table_name), None, |row_ctx| {
            row_ctx.formula_column = row_ctx.number_of(table_name, col_name);
            Self::evaluate_rows(&ast, formula, row_ctx, row_count)
        })
        .map_err(|e| self.explain_included_mismatch(e, table_name))
    }

    /// Evaluate a row formula in each of `row_count` rows. Only the row of
    /// the context changes (evaluation reads the context, never changes it).
    fn evaluate_rows(
        ast: &parser::Expr,
        formula: &str,
        row_ctx: &mut evaluator::EvalContext,
        row_count: usize,
    ) -> ForgeResult<ColumnValue> {
        row_ctx.current_row = Some(0);
        row_ctx.row_count = Some(row_count);
        let first_result = evaluator::evaluate_cell(ast, formula, row_ctx)
            .map_err(|e| ForgeError::Eval(format!("row 1: {}", e.message)))?;

        // Determine column type from first result and evaluate all rows
        match &first_result {
            evaluator::Value::Text(_) => {
                let mut results: Vec<String> = Vec::with_capacity(row_count);
                results.push(first_result.as_text());
                for row_idx in 1..row_count {
                    row_ctx.current_row = Some(row_idx);
                    let result = evaluator::evaluate_cell(ast, formula, row_ctx).map_err(|e| {
                        ForgeError::Eval(format!("row {}: {}", row_idx + 1, e.message))
                    })?;
                    results.push(result.as_text());
                }
                Ok(ColumnValue::Text(results))
            },
            evaluator::Value::Boolean(_) => {
                let mut results: Vec<bool> = Vec::with_capacity(row_count);
                results.push(first_result.as_bool().unwrap_or(false));
                for row_idx in 1..row_count {
                    row_ctx.current_row = Some(row_idx);
                    let result = evaluator::evaluate_cell(ast, formula, row_ctx).map_err(|e| {
                        ForgeError::Eval(format!("row {}: {}", row_idx + 1, e.message))
                    })?;
                    results.push(result.as_bool().unwrap_or(false));
                }
                Ok(ColumnValue::Boolean(results))
            },
            _ => {
                // Default to numeric
                let mut results: Vec<f64> = Vec::with_capacity(row_count);
                // A formula never gives an empty cell: it gives 0 (ADR-059)
                let first_num = first_result
                    .as_cell_number()
                    .ok_or_else(|| not_a_number(1, &first_result))?;
                results.push(first_num);
                for row_idx in 1..row_count {
                    row_ctx.current_row = Some(row_idx);
                    let result = evaluator::evaluate_cell(ast, formula, row_ctx).map_err(|e| {
                        ForgeError::Eval(format!("row {}: {}", row_idx + 1, e.message))
                    })?;
                    let value = result
                        .as_cell_number()
                        .ok_or_else(|| not_a_number(row_idx + 1, &result))?;
                    results.push(value);
                }
                Ok(ColumnValue::Number(results))
            },
        }
    }

    /// Evaluate the formula of scalar `scalar_name` using the AST evaluator:
    /// its value, and whether that is a date (ADR-060)
    fn evaluate_scalar_formula_ast(
        &mut self,
        scalar_name: &str,
        formula: &str,
    ) -> ForgeResult<(f64, bool)> {
        let ast = self.parsed(formula)?;

        let empty_table = Table::new("_scalar_context".to_string());
        let section = scalar_name.rsplit_once('.').map(|(section, _)| section);
        self.check_ambiguous_names(formula, section, &empty_table)?;
        let result = self
            .evaluate_in_context(None, section, |ctx| {
                evaluator::evaluate_cell(&ast, formula, ctx)
            })
            .map_err(|e| ForgeError::Eval(e.message))?;
        if let evaluator::Value::Array(items) = &result {
            if items.len() != 1 {
                return Err(ForgeError::Eval(format!(
                    "Scalar formula '{formula}' returns {} values. \
                     Aggregate it with a function such as SUM or INDEX.",
                    items.len()
                )));
            }
        }
        // A date, as a column of dates holds one (ADR-060)
        let single = match &result {
            evaluator::Value::Array(items) => items.first().unwrap_or(&result),
            other => other,
        };
        if let evaluator::Value::Text(text) = single {
            if let Some(serial) = evaluator::excel_date_serial(text) {
                return Ok((serial, true));
            }
        }
        // A formula never gives an empty cell: it gives 0 (ADR-059)
        result
            .as_cell_number()
            .map(|n| (n, false))
            .ok_or_else(|| ForgeError::Eval("result is not a number".to_string()))
    }
}

/// What a failed cell is reported as: an evaluation error as its message, which
/// already says where it is, and any other error as it reads.
fn failure_text(error: ForgeError) -> String {
    match error {
        ForgeError::Eval(msg) => msg,
        other => other.to_string(),
    }
}

/// A scalar's value as a formula reads it: a date as its text, as a cell of
/// a date column is (ADR-060), a number as itself.
fn scalar_value(scalar: &crate::types::Variable) -> Option<evaluator::Value> {
    scalar.date_text().map_or_else(
        || scalar.value.map(evaluator::Value::Number),
        |date| Some(evaluator::Value::Text(date)),
    )
}

fn column_values(values: &ColumnValue) -> Vec<evaluator::Value> {
    match values {
        ColumnValue::Number(nums) => nums.iter().map(|n| evaluator::Value::Number(*n)).collect(),
        // An empty cell is Null to the evaluator (ADR-059)
        ColumnValue::Blanks(nums) => nums
            .iter()
            .map(|n| n.map_or(evaluator::Value::Null, evaluator::Value::Number))
            .collect(),
        ColumnValue::Text(texts) => texts
            .iter()
            .map(|s| evaluator::Value::Text(s.clone()))
            .collect(),
        ColumnValue::Boolean(bools) => bools
            .iter()
            .map(|b| evaluator::Value::Boolean(*b))
            .collect(),
        ColumnValue::Date(dates) => dates
            .iter()
            .map(|d| evaluator::Value::Text(d.clone()))
            .collect(),
    }
}

#[cfg(test)]
mod aggregation_classifier_tests {
    use super::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table};

    fn calculate_column(formula: &str) -> ColumnValue {
        let mut model = ParsedModel::new();
        let mut table = Table::new("t".to_string());
        table.add_column(Column::new(
            "x".to_string(),
            ColumnValue::Number(vec![3.0, -2.0, 5.0]),
        ));
        table.add_row_formula("result".to_string(), formula.to_string());
        model.add_table(table);
        let calculated = ArrayCalculator::new(model).calculate_all().unwrap();
        calculated.tables["t"].columns["result"].values.clone()
    }

    #[test]
    fn test_max_with_several_arguments_is_row_wise() {
        assert_eq!(
            calculate_column("=MAX(0, x)"),
            ColumnValue::Number(vec![3.0, 0.0, 5.0])
        );
        assert_eq!(
            calculate_column("=MIN(x, 4)"),
            ColumnValue::Number(vec![3.0, -2.0, 4.0])
        );
    }

    #[test]
    fn test_single_argument_aggregate_in_table_reads_the_whole_column() {
        // x is 3, -2, 5 (ADR-058): by hand, the sum is 6 and the positives 8
        for (formula, expected) in [
            ("=SUM(x)", vec![6.0, 6.0, 6.0]),
            ("=MAX(x)", vec![5.0, 5.0, 5.0]),
            ("=x / SUM(x)", vec![0.5, -2.0 / 6.0, 5.0 / 6.0]),
            ("=SUMIF(x, \">0\", x)", vec![8.0, 8.0, 8.0]),
            ("=COUNTIF(x, \">\" & x) + 1", vec![2.0, 3.0, 1.0]),
            // ROW(x) is the row x is read at, and 1, 2, 3 read whole
            ("=ROW(x) * x", vec![3.0, -4.0, 15.0]),
            ("=SUM(ROW(x))", vec![6.0, 6.0, 6.0]),
        ] {
            assert_eq!(
                calculate_column(formula),
                ColumnValue::Number(expected),
                "{formula}"
            );
        }
    }

    #[test]
    fn test_a_column_that_aggregates_itself_is_circular() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("t".to_string());
        table.add_column(Column::new("x".to_string(), ColumnValue::Number(vec![1.0])));
        table.add_row_formula("total".to_string(), "=SUM(total)".to_string());
        model.add_table(table);
        let err = ArrayCalculator::new(model)
            .calculate_all()
            .unwrap_err()
            .to_string();
        assert!(err.contains("t.total refers to itself"), "{err}");
    }

    #[test]
    fn test_several_arguments_of_another_length_say_how_to_aggregate() {
        let mut model = ParsedModel::new();
        let mut other = Table::new("o".to_string());
        other.add_column(Column::new(
            "v".to_string(),
            ColumnValue::Number(vec![1.0, 2.0]),
        ));
        model.add_table(other);
        let mut table = Table::new("t".to_string());
        table.add_column(Column::new(
            "x".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0]),
        ));
        table.add_row_formula("m".to_string(), "=MAX(0, o.v)".to_string());
        model.add_table(table);
        let err = ArrayCalculator::new(model)
            .calculate_all()
            .unwrap_err()
            .to_string();
        assert!(err.contains("Row count mismatch"), "{err}");
        assert!(err.contains("SUM(o.v) with one argument"), "{err}");
    }

    #[test]
    fn test_function_name_inside_text_is_not_an_aggregate() {
        assert_eq!(
            calculate_column("=IF(x > 0, \"SUM(\", \"no\")"),
            ColumnValue::Text(vec![
                "SUM(".to_string(),
                "no".to_string(),
                "SUM(".to_string()
            ])
        );
    }
}

#[cfg(test)]
mod nan_inputs {
    //! A NaN in the data (`.nan` in YAML) is refused when the model is read,
    //! so no function sees one. Before, MEDIAN, MIN, SMALL, QUARTILE and RANK
    //! gave an answer that counted it as a value above the others (MEDIAN 2.5
    //! of 3, NaN, 2 and 1, where the exported workbook gave 2) and MAX, LARGE,
    //! PERCENTILE, SORT, MODE, STDEV and VAR an error.

    use crate::parser::parse_model_text;

    #[test]
    fn a_nan_in_a_column_is_refused_whatever_reads_it() {
        for formula in [
            "MEDIAN(t.x)",
            "MIN(t.x)",
            "MAX(t.x)",
            "SMALL(t.x, 1)",
            "LARGE(t.x, 1)",
            "PERCENTILE(t.x, 1)",
            "QUARTILE(t.x, 1)",
            "RANK(2, t.x)",
            "SUM(SORT(t.x))",
            "MODE(t.x)",
            "STDEV(t.x)",
            "VAR(t.x)",
        ] {
            let yaml = format!(
                "_forge_version: \"5.0.0\"\nt:\n  x: [3, .nan, 2, 1]\nout:\n  v:\n    formula: ={formula}\n"
            );
            let error = parse_model_text("m.yaml", &yaml, &std::collections::HashMap::new())
                .unwrap_err()
                .to_string();
            assert!(
                error.contains("'t.x row 2' is .nan, which is not a number"),
                "{formula}: {error}"
            );
        }
    }
}

#[cfg(test)]
mod tests {

    mod final_sum {
        //! Excel sets the result of a formula's last `+` or `-` to 0 when it is
        //! less than 8 units in the last place of the larger operand, and so does
        //! `SUM` at its last addition (ADR-066). Each case is a formula Excel for
        //! iPhone calculated on 2026-11-18, in three sheets, with Excel's answer:
        //! 0, or the binary result, which Rust computes here the same way. 68 of
        //! the 69: the other, `=1E15+1-1000000000000000.5`, is about a number
        //! typed in a formula, which Excel cuts to 15 digits (roadmap
        //! T1-EXCEL-LITERAL-DIGITS).

        use super::super::ArrayCalculator;
        use crate::parser::parse_single_document_yaml;
        use std::fmt::Write as _;
        use std::path::Path;

        const TINY: f64 = 0.1 + 0.2 - 0.3; // 5.551115123125783e-17

        /// Each formula is a scalar of group `p`, as `p.pN`; `v.a`, `v.b` and
        /// `v.c` are 0.1, 0.2 and 0.3, and `v.col` is 0.1, 0.2, -0.3.
        fn calculate(formulas: &[(&str, &str)]) -> crate::types::ParsedModel {
            let mut text = String::from(
                "_forge_version: \"5.4.0\"\nv:\n  a: 0.1\n  b: 0.2\n  c: 0.3\nt:\n  col: [0.1, 0.2, -0.3]\n  one: [1, 1, 1]\np:\n",
            );
            for (name, formula) in formulas {
                writeln!(
                    text,
                    "  {name}: {{formula: \"{}\"}}",
                    formula.replace('"', "\\\"")
                )
                .unwrap();
            }
            let model = parse_single_document_yaml(&text, Path::new("m.yaml")).unwrap();
            ArrayCalculator::new(model).calculate_all().unwrap()
        }

        fn check(cases: &[(&str, &str, f64)]) {
            let formulas: Vec<(&str, &str)> = cases.iter().map(|(n, f, _)| (*n, *f)).collect();
            let model = calculate(&formulas);
            for (name, formula, want) in cases {
                let got = model.scalars[&format!("p.{name}")].value.unwrap();
                // Adding 0 makes -0 the 0 that Excel shows
                assert_eq!(
                    (got + 0.0).to_bits(),
                    (want + 0.0).to_bits(),
                    "{name} {formula}: {got:e}, Excel {want:e}"
                );
            }
        }

        #[test]
        fn the_last_addition_of_a_formula_is_zero_near_zero() {
            check(&[
                ("s1", "=0.1+0.2-0.3", 0.0),
                ("s2", "=0.5-0.4-0.1", 0.0),
                ("s3", "=1E15+0.2-1E15", 0.0),
                ("s4", "=-0.3+0.1+0.2", 0.0),
                ("s5", "=0.1+0.2+(-0.3)", 0.0),
                ("s6", "=v.a+v.b-v.c", 0.0),
                ("s7", "=v.c-v.a-v.b", 0.0),
                ("u20", "=(0.1+0.2)-0.3", 0.0),
                ("u21", "=0.1+(0.2-0.3)", 0.0),
                ("u22", "=0.1+0.2-0.3*1", 0.0),
                ("u23", "=0.3-(0.1+0.2)", 0.0),
                ("u24", "=-0.1-0.2+0.3", 0.0),
            ]);
        }

        #[test]
        fn not_inside_parentheses_a_function_or_another_operation() {
            check(&[
                ("s8", "=(0.1+0.2-0.3)", TINY),
                ("s9", "=1*(0.1+0.2-0.3)", TINY),
                ("s10", "=(0.1+0.2-0.3)*1", TINY),
                ("s11", "=0.1+0.2-0.3+0", TINY),
                ("s12", "=ABS(0.1+0.2-0.3)", TINY),
                ("s15", "=IF(TRUE,0.1+0.2-0.3,1)", TINY),
                ("u19", "=-(0.1+0.2-0.3)", -TINY),
                ("u17", "=SUMPRODUCT(t.col,t.one)", TINY),
                ("u18", "=SUMIF(t.col,\"<>x\")", TINY),
            ]);
        }

        #[test]
        fn sum_is_zero_near_zero_at_its_last_addition() {
            check(&[
                ("s13", "=SUM(0.1,0.2,-0.3)", 0.0),
                ("s14", "=SUM(0.1,0.2)-0.3", 0.0),
                ("u13", "=SUM(t.col)", 0.0),
                ("u14", "=SUM(-0.3,0.1,0.2)", 0.0),
                ("u15", "=SUM(0.1,0.2,-0.3,0)", TINY),
                ("u16", "=1*SUM(0.1,0.2,-0.3)", 0.0),
                ("w13", "=SUM(1,6*2^-52,-1)", 0.0),
                ("w14", "=SUM(1,7*2^-52,-1)", 0.0),
                ("w15", "=SUM(1,8*2^-52,-1)", 8.0 * 2f64.powi(-52)),
            ]);
        }

        /// The cell holds 0, so what reads it reads 0: a balance check written
        /// as its own cell is TRUE, where the same check in one formula is not
        #[test]
        fn the_zero_is_the_cells_value() {
            check(&[
                ("s1", "=0.1+0.2-0.3", 0.0),
                ("s3", "=1E15+0.2-1E15", 0.0),
                ("s6", "=v.a+v.b-v.c", 0.0),
                // TRUE and FALSE are 1 and 0
                ("s16", "=0.1+0.2-0.3=0", 0.0),
                ("s17", "=IF(0.1+0.2-0.3=0,1,0)", 0.0),
                ("s18", "=p.s1=0", 1.0),
                ("s19", "=IF(p.s6=0,1,0)", 1.0),
                ("s20", "=p.s1*1E20", 0.0),
                ("s21", "=p.s3*4", 0.0),
            ]);
        }

        /// Less than 8 units in the last place of the larger operand: 7 is 0,
        /// 8 is kept, near 1, near 512 and near 1E15
        #[test]
        fn eight_units_in_the_last_place_is_the_line() {
            let ulp52 = 2f64.powi(-52);
            check(&[
                ("w1", "=1+5*2^-52-1", 0.0),
                ("w2", "=1+6*2^-52-1", 0.0),
                ("w3", "=1+7*2^-52-1", 0.0),
                ("w4", "=1+8*2^-52-1", 8.0 * ulp52),
                ("w5", "=512+5*2^-43-512", 0.0),
                ("w6", "=512+6*2^-43-512", 0.0),
                ("w7", "=512+7*2^-43-512", 0.0),
                ("w8", "=512+8*2^-43-512", 8.0 * 2f64.powi(-43)),
                // The larger operand's unit: 7 of 2's are 14 of 1.99...'s
                ("w9", "=2-(2-6*2^-52)", 0.0),
                ("w10", "=2-(2-10*2^-52)", 0.0),
                ("w11", "=2-(2-14*2^-52)", 0.0),
                ("w12", "=(2+6*2^-51)-(2-2*2^-52)", 0.0),
                ("s22", "=1+1E-15-1", 0.0),
                ("s23", "=1+5E-15-1", 1.0 + 5e-15 - 1.0),
                ("s24", "=1+1E-14-1", 1.0 + 1e-14 - 1.0),
                ("s25", "=1+1E-13-1", 1.0 + 1e-13 - 1.0),
                ("u1", "=1+2E-15-1", 1.0 + 2e-15 - 1.0),
                ("u2", "=1+3E-15-1", 1.0 + 3e-15 - 1.0),
                ("u3", "=1+3.5E-15-1", 1.0 + 3.5e-15 - 1.0),
                ("u4", "=1+4E-15-1", 1.0 + 4e-15 - 1.0),
                ("u5", "=1000+1E-12-1000", 1000.0 + 1e-12 - 1000.0),
                ("u6", "=1000+3E-12-1000", 1000.0 + 3e-12 - 1000.0),
                ("u7", "=1000+5E-12-1000", 1000.0 + 5e-12 - 1000.0),
                ("u8", "=1E-10+1E-25-1E-10", 1e-10 + 1e-25 - 1e-10),
                ("s26", "=1E15+1-1E15", 1.0),
                ("s27", "=1E15+3-1E15", 3.0),
                ("u9", "=1E15+0.5-1E15", 0.0),
                ("u10", "=1E15+1.5-1E15", 1.5),
                ("u11", "=2^53+2-2^53", 0.0),
                ("s28", "=1E-20-0", 1e-20),
                ("s29", "=3E-17+0", 3e-17),
                ("s30", "=1E-16-1E-17", 1e-16 - 1e-17),
            ]);
        }

        /// A row of a row formula is a cell, so each row's last addition is
        /// zero near zero; a column that carries the row above (PREV) too
        #[test]
        fn each_row_of_a_column_is_a_cell() {
            let text = "_forge_version: \"5.4.0\"\nt:\n  a: [0.1, 0.5, 1]\n  b: [0.2, -0.4, 2]\n  c: [0.3, 0.1, 3]\n  d: \"=a+b-c\"\n  kept: \"=(a+b-c)\"\n  run: \"=PREV(run, 0.3) - c\"\n";
            let model = parse_single_document_yaml(text, Path::new("m.yaml")).unwrap();
            let model = ArrayCalculator::new(model).calculate_all().unwrap();
            let column = |name: &str| {
                model.tables["t"].columns[name]
                    .values
                    .numbers()
                    .unwrap()
                    .to_vec()
            };
            assert_eq!(column("d"), [0.0, 0.0, 0.0]);
            assert_eq!(column("kept")[0].to_bits(), TINY.to_bits());
            // 0.3 - 0.3, then 0 - 0.1 and -0.1 - 3
            assert!(column("run")[0].abs() <= 0.0);
        }
    }

    mod one_scalar {
        //! `calculate_scalar` answers for one scalar: a failed formula that the
        //! scalar does not use does not fail it, as it fails `calculate_all`.

        use super::super::ArrayCalculator;
        use crate::parser::parse_single_document_yaml;
        use std::path::Path;

        fn calculator(text: &str) -> ArrayCalculator {
            let model = parse_single_document_yaml(
                &format!("_forge_version: \"5.4.0\"\n{text}"),
                Path::new("m.yaml"),
            )
            .unwrap();
            ArrayCalculator::new(model)
        }

        const MODEL: &str = "s:\n  x: 4\n  y: {formula: \"=x * 2\"}\n  bad: {formula: \"=1 / 0\"}\n  uses_bad: {formula: \"=bad + y\"}\n";

        #[test]
        fn a_failure_the_scalar_does_not_use_is_left_out() {
            let y = calculator(MODEL).calculate_scalar("s.y").unwrap();
            assert!((y - 8.0).abs() <= 0.0, "{y}");
            // calculate_all still fails on it
            let err = calculator(MODEL).calculate_all().unwrap_err().to_string();
            assert!(err.contains("s.bad"), "{err}");
        }

        #[test]
        fn a_failure_the_scalar_uses_fails_it_with_the_report() {
            for name in ["s.bad", "s.uses_bad"] {
                let err = calculator(MODEL)
                    .calculate_scalar(name)
                    .unwrap_err()
                    .to_string();
                assert!(err.contains("s.bad: "), "{name}: {err}");
            }
            let err = calculator(MODEL)
                .calculate_scalar("s.uses_bad")
                .unwrap_err()
                .to_string();
            assert!(err.contains("s.uses_bad (uses s.bad)"), "{err}");
        }

        #[test]
        fn a_scalar_that_is_not_there_or_has_no_value_is_an_error() {
            let err = calculator(MODEL).calculate_scalar("s.nothing").unwrap_err();
            assert!(err.to_string().contains("'s.nothing' not found"), "{err}");
            let err = calculator("s:\n  empty: {value: null}\n")
                .calculate_scalar("s.empty")
                .unwrap_err();
            assert!(err.to_string().contains("'s.empty' has no value"), "{err}");
        }

        #[test]
        fn a_model_that_cannot_be_calculated_is_an_error() {
            let err = calculator("s:\n  a: {formula: \"=b\"}\n  b: {formula: \"=a\"}\n")
                .calculate_scalar("s.a")
                .unwrap_err();
            assert!(err.to_string().contains("depend on each other"), "{err}");
            // With every formula calculated, the formats are checked as by
            // calculate_all
            let err = calculator("s:\n  d: {formula: \"=1 + 1\", format: \"yyyy-mm-dd\"}\n")
                .calculate_scalar("s.d")
                .unwrap_err();
            assert!(err.to_string().contains("is a date format"), "{err}");
        }
    }

    mod column_copies {
        //! A row formula that reads a whole column copied it for every row, so the
        //! time grew with the square of the rows for the copies alone: 16,000 rows of
        //! `=INDEX(d.v, MATCH(k, d.k, 0))` took 5.2 s, and `SUMIF` 6.3 s (release).
        //! A column is now shared, not copied. Roadmap T1-COLUMN-COPIES.
        //!
        //! Each row still searches the column, as in Excel, so the time still grows
        //! with the square of the rows; the copies were most of it.

        use crate::cli::calculate_core;
        use crate::core::precision;
        use std::fmt::Write as _;
        use std::time::{Duration, Instant};

        const ROWS: usize = 16_000;

        /// A table `d` of keys and values, and a table `q` whose row formula reads
        /// both columns of `d` whole in every row.
        fn model(formula: &str) -> String {
            let list = |f: &dyn Fn(usize) -> usize| {
                (0..ROWS)
                    .map(|i| f(i).to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let mut text = String::from("_forge_version: \"5.1.0\"\nd:\n");
            writeln!(text, "  k: [{}]", list(&|i| i)).unwrap();
            writeln!(text, "  v: [{}]", list(&|i| i * 2)).unwrap();
            // Keys in a scattered order, every one of d.k once
            writeln!(text, "q:\n  k: [{}]", list(&|i| (i * 7919) % ROWS)).unwrap();
            writeln!(text, "  r: \"{formula}\"").unwrap();
            text
        }

        /// The time one plain search of the column takes, as one row's formula
        /// does it, for every row: `ROWS` squared comparisons of whole numbers.
        /// What the calculator is held to, so a slow or busy machine slows both.
        fn one_search_per_row() -> Duration {
            let keys: Vec<usize> = (0..ROWS).collect();
            let values: Vec<usize> = (0..ROWS).map(|i| i * 2).collect();
            let start = Instant::now();
            let mut total = 0_usize;
            for row in 0..ROWS {
                let wanted = (row * 7919) % ROWS;
                for (key, value) in keys.iter().zip(&values) {
                    if std::hint::black_box(*key) == wanted {
                        total += value;
                    }
                }
            }
            std::hint::black_box(total);
            start.elapsed()
        }

        /// `took` is less than `times` the time of [`one_search_per_row`]. A fixed limit failed twice on a CI runner
        /// (2.09 s and 2.19 s against 2 s), and 5 s would hardly have told the
        /// copies from the search there. Against the same loop on the same
        /// machine, the search takes 4 times it for INDEX/MATCH and 15 for
        /// SUMIF, and the copies took about 29 and 35 times it (measured on the
        /// commit before the fix, 2026-11-18); the limits, 10 and 24, sit
        /// between. A debug build, where the same loop is slower too, took 0.9
        /// and 3.5 times it (measured 2026-11-20; release 3.4 and 11.8), so
        /// the limits hold in every build, the coverage run's included.
        fn in_time(before: Duration, took: Duration, times: u32, what: &str) {
            // The slower of the loop timed before the runs and after them: a
            // busy machine that slows the runs and then clears must not tighten
            // the limit
            let one = before.max(one_search_per_row());
            assert!(
                took < one * times,
                "16,000 rows of {what} took {took:?}, more than {times} times the {one:?} of one plain search of the column"
            );
        }

        /// How many times the calculator is timed.
        const RUNS: usize = 3;

        /// The fastest of `RUNS` timings. A shared machine has slow stretches: on
        /// 2026-12-03 one fell on the calculator and not on the loop timed after
        /// it, and INDEX/MATCH took 10.1 times the loop (the limit is 10) on a
        /// commit that changed nothing it reads. A slow stretch spoils one run;
        /// the copies were slow in every run, so the fastest still shows them.
        fn fastest(mut time: impl FnMut() -> Duration) -> Duration {
            (0..RUNS).map(|_| time()).min().unwrap_or_default()
        }

        /// The fastest time of `calculate_core` over the model, the plain loop
        /// timed before it, and the results of `q.r`.
        fn run(formula: &str) -> (Duration, Duration, Vec<f64>) {
            let before = one_search_per_row();
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("lookup.yaml");
            std::fs::write(&path, model(formula)).unwrap();
            let mut values = Vec::new();
            let took = fastest(|| {
                let start = Instant::now();
                let result = calculate_core(&path, true, None).unwrap();
                let took = start.elapsed();
                values = result.tables["q"].values["r"]
                    .iter()
                    .map(|v| serde_json::to_value(v).unwrap().as_f64().unwrap())
                    .collect();
                took
            });
            (before, took, values)
        }

        #[test]
        fn the_fastest_run_decides_and_a_run_slow_every_time_is_slow() {
            let secs = Duration::from_secs;
            // One slow run, then every other run fast
            let mut runs = std::iter::once(secs(9)).chain(std::iter::repeat(secs(1)));
            assert_eq!(fastest(|| runs.next().unwrap_or_default()), secs(1));
            assert_eq!(fastest(|| secs(29)), secs(29));
        }

        /// Row i of q looks up key (i * 7919) % ROWS, whose value is twice the key.
        fn expected() -> Vec<f64> {
            (0..ROWS)
                .map(|i| precision::count((i * 7919) % ROWS * 2))
                .collect()
        }

        #[test]
        fn sixteen_thousand_rows_of_index_match_calculate_in_time() {
            let (before, took, values) = run("=INDEX(d.v, MATCH(k, d.k, 0))");
            in_time(before, took, 10, "INDEX/MATCH");
            assert_eq!(values, expected());
        }

        #[test]
        fn sixteen_thousand_rows_of_sumif_calculate_in_time() {
            // SUMIF reads its ranges another way (collect_values_as_vec)
            let (before, took, values) = run("=SUMIF(d.k, k, d.v)");
            in_time(before, took, 24, "SUMIF");
            assert_eq!(values, expected());
        }
    }

    mod formula_depth {
        //! A formula nested too deep is refused with a message, not calculated until
        //! the stack overflows (roadmap T1-DEPTH). Before the limit, a formula of
        //! 10,000 parentheses, or of 100,000 terms added, ended `forge calculate`
        //! with a stack overflow (exit 134), and a `forge mcp` server died on the
        //! same formula in a call, taking its session with it.

        use crate::cli::calculate_core;
        use crate::core::array_calculator::parser::{parse, MAX_DEPTH};
        use crate::core::array_calculator::tokenizer::tokenize;
        use crate::core::precision;

        fn model(formula: &str) -> String {
            format!("_forge_version: \"5.1.0\"\nm:\n  x:\n    formula: \"={formula}\"\n")
        }

        fn accepted(formula: &str) -> bool {
            parse(tokenize(formula).unwrap()).is_ok()
        }

        /// What `m.x` calculates to, in a file of its own
        fn calculated(formula: &str) -> Result<f64, String> {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("m.yaml");
            std::fs::write(&path, model(formula)).unwrap();
            calculate_core(&path, true, None)
                .map(|result| result.scalars["m.x"].unwrap())
                .map_err(|e| e.to_string())
        }

        /// The longest chain `1+1+...` inside parentheses that is accepted as the
        /// first operand of a longer one, and the longest longer one: the deepest
        /// tree the limit lets through, nearly twice `MAX_DEPTH`.
        fn deepest() -> (String, f64) {
            let chain = |n: usize| vec!["1"; n].join("+");
            let inner = (1..=MAX_DEPTH)
                .take_while(|&n| accepted(&format!("({})+1", chain(n))))
                .last()
                .unwrap();
            let outer = (1..=MAX_DEPTH)
                .take_while(|&n| accepted(&format!("({}){}", chain(inner), "+1".repeat(n))))
                .last()
                .unwrap();
            (
                format!("({}){}", chain(inner), "+1".repeat(outer)),
                precision::count(inner + outer),
            )
        }

        #[test]
        fn a_formula_at_the_limit_calculates() {
            let pairs = MAX_DEPTH - 1;
            let parentheses = format!("{}7{}", "(".repeat(pairs), ")".repeat(pairs));
            assert_eq!(calculated(&parentheses), Ok(7.0));
            // The sign inside is one more level, so one call fewer
            let calls = format!("{}-3{}", "ABS(".repeat(pairs - 1), ")".repeat(pairs - 1));
            assert_eq!(calculated(&calls), Ok(3.0));
            let signs = format!("{}5", "-".repeat(pairs));
            assert_eq!(calculated(&signs), Ok(-5.0));
            let sum = vec!["1"; MAX_DEPTH].join("+");
            assert_eq!(calculated(&sum), Ok(precision::count(MAX_DEPTH)));
        }

        #[test]
        fn the_deepest_tree_the_limit_lets_through_calculates() {
            let (formula, value) = deepest();
            assert!(
                value > precision::count(MAX_DEPTH),
                "{value}: not the worst case"
            );
            assert_eq!(calculated(&formula), Ok(value));
        }

        #[test]
        fn a_formula_one_level_past_the_limit_is_refused_with_the_cell() {
            let pairs = MAX_DEPTH;
            let formula = format!("{}7{}", "(".repeat(pairs), ")".repeat(pairs));
            let message = calculated(&formula).unwrap_err();
            assert!(message.contains("m.x"), "{message}");
            assert!(
                message.contains(&format!("nested more than {MAX_DEPTH} levels")),
                "{message}"
            );
            let sum = vec!["1"; MAX_DEPTH + 1].join("+");
            assert!(calculated(&sum).is_err());
        }

        #[test]
        fn a_hundred_thousand_levels_are_refused() {
            let n = 100_000;
            for formula in [
                format!("{}1{}", "(".repeat(n), ")".repeat(n)),
                format!("{}1{}", "ABS(".repeat(n), ")".repeat(n)),
                format!("{}1", "-".repeat(n)),
                vec!["2"; n].join("^"),
                vec!["1"; n].join("+"),
                vec!["1"; n].join("&"),
                vec!["1"; n].join("="),
                format!("LAMBDA(q, q){}", "(1)".repeat(n)),
            ] {
                let message = calculated(&formula).unwrap_err();
                assert!(message.contains("nested more than"), "{message}");
            }
        }

        /// The command line and the MCP server, which ran out of stack before
        #[cfg(feature = "cli")]
        mod command_line_and_mcp {
            use super::{deepest, model, MAX_DEPTH};
            use crate::cli::forge;
            use crate::mcp::Session;

            const N: usize = 100_000;

            fn deep() -> String {
                format!("{}1{}", "(".repeat(N), ")".repeat(N))
            }

            #[test]
            fn forge_calculate_exits_with_an_error_not_a_stack_overflow() {
                let dir = tempfile::tempdir().unwrap();
                for (name, formula) in [
                    ("parentheses", deep()),
                    ("sum", vec!["1"; N].join("+")),
                    ("signs", format!("{}1", "-".repeat(N))),
                ] {
                    let path = dir.path().join(format!("{name}.yaml"));
                    std::fs::write(&path, model(&formula)).unwrap();
                    let ran = forge(&["calculate", "--dry-run", path.to_str().unwrap()]);
                    assert_eq!(ran.code, 1, "{name}: {}", ran.err);
                    assert!(ran.err.contains("m.x"), "{name}: {}", ran.err);
                    assert!(
                        ran.err
                            .contains(&format!("nested more than {MAX_DEPTH} levels")),
                        "{name}: {}",
                        ran.err
                    );
                }
            }

            /// The answers of the MCP server to `forge_calculate` on each model, in
            /// order, with the server still serving after the last
            fn answers(models: &[String]) -> Vec<String> {
                let mut session = Session::start(None);
                let answers = (1..)
                    .zip(models)
                    .map(|(id, content)| {
                        session.call(
                            id,
                            "forge_calculate",
                            &serde_json::json!({"content": content, "dry_run": true}),
                        )
                    })
                    .collect();
                assert!(session.is_serving(), "the server is alive");
                answers
            }

            #[test]
            fn forge_mcp_answers_a_deep_formula_with_an_error_and_the_next_call() {
                let fine = model("1 + 2");
                let (worst, value) = deepest();
                let answers = answers(&[
                    model(&deep()),
                    fine,
                    model(&vec!["1"; N].join("+")),
                    model(&worst),
                ]);
                assert!(answers[0].contains("nested more than"), "{answers:?}");
                assert!(answers[1].contains("\\\"m.x\\\":3.0"), "{answers:?}");
                assert!(answers[2].contains("nested more than"), "{answers:?}");
                let expected = format!("\\\"m.x\\\":{value:.1}");
                assert!(answers[3].contains(&expected), "{answers:?}");
            }
        }
    }
}

#[cfg(test)]
mod error_paths {
    //! What the calculator says when a formula fails in a later row, does not
    //! parse, or its `format:` does not fit its value, and the other ways a
    //! calculation stops.

    use super::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table, Variable};

    fn model(body: &str) -> ParsedModel {
        let text = format!("_forge_version: \"5.4.0\"\n{body}");
        crate::parser::parse_model_text("m.yaml", &text, &std::collections::HashMap::new()).unwrap()
    }

    fn calculate_error(model: ParsedModel) -> String {
        ArrayCalculator::new(model)
            .calculate_all()
            .unwrap_err()
            .to_string()
    }

    #[test]
    fn a_row_that_fails_after_the_first_names_its_row_and_its_formula() {
        for (formula, want) in [
            // The kind of column is the first row's: text, true/false or numbers
            (
                "=IF(x > 1, 1 / 0, \\\"a\\\")",
                "t.r row 2: Division by zero (formula: =IF(x > 1, 1 / 0, \"a\"))",
            ),
            (
                "=IF(x > 1, 1 / 0, TRUE)",
                "t.r row 2: Division by zero (formula: =IF(x > 1, 1 / 0, TRUE))",
            ),
            (
                "=IF(x > 1, \\\"a\\\", 1)",
                "t.r row 2: result is not a number (formula: =IF(x > 1, \"a\", 1))",
            ),
            (
                "=1 +",
                "t.r: syntax error: Unexpected end of expression (formula: =1 +)",
            ),
        ] {
            let m = model(&format!(
                "t:\n  x: [1, 2]\n  r: {{formula: \"{formula}\"}}\n"
            ));
            assert_eq!(
                calculate_error(m),
                format!("Formula evaluation error: {want}"),
                "{formula}"
            );
        }
    }

    #[test]
    fn a_table_with_formulas_and_no_rows_cannot_be_calculated() {
        let mut m = ParsedModel::new();
        let mut table = Table::new("t".to_string());
        table.add_column(Column::new("x".to_string(), ColumnValue::Number(vec![])));
        table.add_row_formula("r".to_string(), "=x * 2".to_string());
        m.add_table(table);
        assert_eq!(
            calculate_error(m),
            "Formula evaluation error: t.r: Cannot evaluate on empty table (formula: =x * 2)"
        );
    }

    #[test]
    fn a_cycle_stops_the_calculation_of_the_outputs_too() {
        let m = model("s:\n  a: {formula: \"=b + 1\"}\n  b: {formula: \"=a + 1\"}\n");
        let err = ArrayCalculator::new(m)
            .calculate_outputs(&["s.a".to_string()], &[])
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "Circular dependency detected: scalars s.a, s.b depend on each other"
        );
    }

    #[test]
    fn a_column_named_like_a_scalar_is_read_in_its_table_and_the_scalar_elsewhere() {
        let m = model(
            "x: 5\nt:\n  x: [1, 2]\n  r: {formula: \"=x * 2\"}\nafter: {formula: \"=x + 1\"}\n",
        );
        let done = ArrayCalculator::new(m).calculate_all().unwrap();
        assert_eq!(
            done.tables["t"].columns["r"].values,
            ColumnValue::Number(vec![2.0, 4.0])
        );
        assert_eq!(done.scalars["after"].value, Some(6.0));
    }

    #[test]
    fn a_column_of_true_and_false_is_calculated_in_every_row() {
        let done =
            ArrayCalculator::new(model("t:\n  x: [1, 2, 3]\n  big: {formula: \"=x > 1\"}\n"))
                .calculate_all()
                .unwrap();
        assert_eq!(
            done.tables["t"].columns["big"].values,
            ColumnValue::Boolean(vec![false, true, true])
        );
    }

    #[test]
    fn a_scalar_formula_that_gives_a_column_is_refused_and_one_row_is_its_value() {
        let many = calculate_error(model("t:\n  x: [1, 2]\ns:\n  a: {formula: \"=t.x\"}\n"));
        assert_eq!(
            many,
            "Formula evaluation error: s.a: Scalar formula '=t.x' returns 2 values. Aggregate it with a function such as SUM or INDEX. (formula: =t.x)"
        );
        let one = ArrayCalculator::new(model("t:\n  x: [7]\ns:\n  a: {formula: \"=t.x\"}\n"))
            .calculate_all()
            .unwrap();
        assert_eq!(one.scalars["s.a"].value, Some(7.0));
    }

    #[test]
    fn an_empty_cell_is_null_to_a_formula() {
        use super::column_values;
        use crate::core::array_calculator::evaluator::Value;
        let values = column_values(&ColumnValue::Blanks(vec![Some(1.0), None]));
        assert_eq!(values, [Value::Number(1.0), Value::Null]);
    }

    #[test]
    fn a_failure_that_is_not_an_evaluation_is_reported_as_it_reads() {
        use super::failure_text;
        use crate::error::ForgeError;
        assert_eq!(
            failure_text(ForgeError::Eval("t.r: Division by zero".to_string())),
            "t.r: Division by zero"
        );
        assert_eq!(
            failure_text(ForgeError::Validation("no such name".to_string())),
            "Validation error: no such name"
        );
    }

    #[test]
    fn a_section_scalar_with_no_value_does_not_hide_the_top_level_one_it_is_named_like() {
        let mut m = ParsedModel::new();
        m.scalars.insert(
            "price".to_string(),
            Variable::new("price".to_string(), Some(5.0), None),
        );
        m.scalars.insert(
            "s.price".to_string(),
            Variable::new("s.price".to_string(), None, None),
        );
        m.scalars.insert(
            "s.r".to_string(),
            Variable::new("s.r".to_string(), None, Some("=price + 1".to_string())),
        );
        let done = ArrayCalculator::new(m).calculate_all().unwrap();
        assert_eq!(done.scalars["s.r"].value, Some(6.0));
    }
}
