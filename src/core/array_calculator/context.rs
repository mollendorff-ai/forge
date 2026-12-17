//! The shared context a formula is evaluated in, with the names of its table
//! and its section laid over it for that formula only.

use super::{column_values, evaluator, ArrayCalculator};
use crate::types::Table;
use std::rc::Rc;
use std::sync::Arc;

/// The number of each column of `table`, as the export lays it out: in model
/// order ([`Table::column_names`]), the first being 1 (column A).
pub(super) fn column_numbers(table: &Table) -> evaluator::NameMap<usize> {
    table
        .column_names()
        .into_iter()
        .zip(1..)
        .map(|(name, number)| (name.clone(), number))
        .collect()
}

/// The shared context with a formula's names laid over it, and what to put
/// back when the formula is done.
pub(super) struct LaidContext {
    pub(super) ctx: evaluator::EvalContext,
    pub(super) saved: Vec<(String, Option<evaluator::Value>)>,
    pub(super) aliases: Option<Rc<evaluator::Aliases>>,
}

impl ArrayCalculator {
    /// The shared context with what a formula of `table` or `section` sees
    /// laid over it: [`Self::evaluate_in_context`] without the formula, so
    /// that there is one of it whatever the formula returns.
    pub(super) fn lay_context(
        &mut self,
        table: Option<&str>,
        section: Option<&str>,
    ) -> LaidContext {
        let mut ctx = self.ctx.take().unwrap_or_else(|| self.base_context());
        // Each name laid over the shared context, with what it held before: a
        // name laid twice is put back to its first value last
        let mut saved: Vec<(String, Option<evaluator::Value>)> = Vec::new();
        let mut lay = |ctx: &mut evaluator::EvalContext, name: String, value: evaluator::Value| {
            let previous = ctx.scalars.insert(name.clone(), value);
            saved.push((name, previous));
        };

        // The shared context holds each calculated scalar under its full name
        // (a full name is never another short name's key, so this reads the
        // scalar's own value)
        let short_names = self.short_names(section);
        for (short_name, full) in &short_names.shadowing {
            if let Some(value) = self.model_value(&ctx, full) {
                lay(&mut ctx, short_name.clone(), value);
            }
        }
        let aliases = ctx.aliases.replace(Rc::clone(&short_names.aliases));
        // A row formula sets its column; any other formula has none
        ctx.formula_table = table.map(str::to_string);
        ctx.formula_column = None;
        let table = table.and_then(|name| self.model.tables.get(name).map(|table| (name, table)));
        if let Some((name, table)) = table {
            // Each column as a formula reads it, built once until the column
            // changes (see `ArrayCalculator::laid_columns`)
            // Found by its name, a key made only the first time
            if !self.laid_columns.contains_key(name) {
                self.laid_columns
                    .insert(name.to_string(), evaluator::NameMap::default());
            }
            let laid = self.laid_columns.get_mut(name).expect("just laid");
            for (col_name, col) in &table.columns {
                let values = laid
                    .entry(col_name.clone())
                    .or_insert_with(|| Arc::new(column_values(&col.values)));
                lay(
                    &mut ctx,
                    col_name.clone(),
                    evaluator::Value::Array(Arc::clone(values).into()),
                );
            }
        }
        ctx.current_row = None;
        ctx.row_count = Some(table.map_or(0, |(_, table)| table.row_count()));
        LaidContext {
            ctx,
            saved,
            aliases,
        }
    }

    /// The shared context as it was before [`Self::lay_context`].
    pub(super) fn restore_context(&mut self, laid: LaidContext) {
        let LaidContext {
            mut ctx,
            saved,
            aliases,
        } = laid;
        ctx.aliases = aliases;
        for (name, previous) in saved.into_iter().rev() {
            match previous {
                Some(value) => ctx.scalars.insert(name, value),
                None => ctx.scalars.remove(&name),
            };
        }
        self.ctx = Some(ctx);
    }

    /// Each table's column numbers, and the full names of the cells with a
    /// formula (see [`super::plan::ContextNames`])
    pub(super) fn context_names(&self) -> super::plan::ContextNames {
        let column_numbers = self
            .model
            .tables
            .iter()
            .map(|(name, table)| (name.clone(), column_numbers(table)))
            .collect();
        let formula_names = self
            .model
            .scalars
            .iter()
            .filter(|(_, scalar)| scalar.formula.is_some())
            .map(|(name, _)| name.clone())
            .chain(self.model.tables.iter().flat_map(|(table, tbl)| {
                tbl.row_formulas
                    .keys()
                    .map(move |column| format!("{table}.{column}"))
            }))
            .collect();
        (Rc::new(column_numbers), Rc::new(formula_names))
    }

    /// Drop column `column` of `table` as it was laid over the context: its
    /// values are changed (see [`Self::laid_columns`]). The table was laid
    /// for the formula that calculated the column
    pub(super) fn forget_laid_column(&mut self, table: &str, column: &str) {
        self.laid_columns
            .entry(table.to_string())
            .or_default()
            .remove(column);
    }
}

#[cfg(test)]
mod tests {
    //! A column laid over the context for a row formula is built once and
    //! kept until the column is calculated (E-MONTE-CARLO-SPEED). Expected
    //! figures by hand.

    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table};

    /// Table `t` with data columns and row formulas, in that order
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

    /// The numbers of column `column` of `t`, calculated
    fn calculated(model: ParsedModel, column: &str) -> ColumnValue {
        let calculated = ArrayCalculator::new(model).calculate_all().unwrap();
        calculated.tables["t"].columns[column].values.clone()
    }

    /// `y` holds 100 from an earlier calculation (a model calculated again)
    /// and is laid with it for its own formula; `z` then reads the `y` just
    /// calculated: x * 10 + 1 is 11 and 21, where the old `y` gives 101
    #[test]
    fn a_column_calculated_is_laid_with_its_new_values() {
        let model = model(
            &[("x", vec![1.0, 2.0]), ("y", vec![100.0, 100.0])],
            &[("y", "=x * 10"), ("z", "=y + 1")],
        );
        assert_eq!(
            calculated(model, "z"),
            ColumnValue::Number(vec![11.0, 21.0])
        );
    }
}
