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
        ctx.columns = table.map(|(name, table)| {
            // Each column as a formula reads it, built once until the column
            // changes (see `ArrayCalculator::laid_columns`), and laid by
            // sharing it: nothing is put in the scalars or taken out again.
            // Found by its name, a key made only the first time
            if !self.laid_columns.contains_key(name) {
                self.laid_columns.insert(name.to_string(), Arc::default());
            }
            let laid = self.laid_columns.get_mut(name).expect("just laid");
            // A column is only ever added to the table, and dropped from what
            // is laid when it is calculated: the same count is the same columns
            if laid.by_name.len() != table.columns.len() {
                let columns = Arc::make_mut(laid);
                for (col_name, col) in &table.columns {
                    if !columns.by_name.contains_key(col_name) {
                        columns.insert(
                            col_name.clone(),
                            evaluator::Value::Array(Arc::new(column_values(&col.values)).into()),
                        );
                    }
                }
            }
            Arc::clone(laid)
        });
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
        // What is laid is shared again only with the kept columns, which a
        // column calculated next then changes without a copy
        ctx.columns = None;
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
        // The formula's evaluation laid the table, and nothing removed it
        let laid = self.laid_columns.get_mut(table).expect(super::KEPT);
        Arc::make_mut(laid).by_name.remove(column);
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

    /// A LET name and a LAMBDA parameter hide the column of their name in
    /// their own formula only, though the columns are shared from formula to
    /// formula. `x` is 1 and 2, the names 10 and 5. By hand: `y` is
    /// 10 + 1 = 11 in each row, `w` is 5 * 2 = 10, `z` reads the column
    /// again, 1 + 1 and 2 + 1, and `v` binds a name the table does not have,
    /// 10 + 1 and 10 + 2
    #[test]
    fn a_name_bound_over_a_column_hides_it_in_its_own_formula_only() {
        let model = model(
            &[("x", vec![1.0, 2.0])],
            &[
                ("y", "=LET(x, 10, x + 1)"),
                ("w", "=LAMBDA(x, x * 2)(5)"),
                ("z", "=x + 1"),
                ("v", "=LET(a, 10, a + x)"),
            ],
        );
        let calculated = ArrayCalculator::new(model).calculate_all().unwrap();
        let column = |name: &str| calculated.tables["t"].columns[name].values.clone();
        assert_eq!(column("y"), ColumnValue::Number(vec![11.0, 11.0]));
        assert_eq!(column("w"), ColumnValue::Number(vec![10.0, 10.0]));
        assert_eq!(column("z"), ColumnValue::Number(vec![2.0, 3.0]));
        assert_eq!(column("v"), ColumnValue::Number(vec![11.0, 12.0]));
    }

    /// A column whose name holds a dot is read by that name as it was when
    /// the columns were laid among the scalars, which a review found the
    /// change had broken: `a.b` is 1 and 2, so its sum is 3 in each row; a
    /// column `s.x` hides the scalar `s.x` (7) from its short name `x`, so
    /// `x * 10` is 10 and 20, not 70; and OFFSET of `a.b` reads it, 3
    #[test]
    fn a_column_whose_name_holds_a_dot_is_read_by_that_name() {
        let mut model = model(
            &[("a.b", vec![1.0, 2.0]), ("s.x", vec![1.0, 2.0])],
            &[
                ("y", "=SUM(a.b)"),
                ("w", "=x * 10"),
                ("v", "=SUM(OFFSET(a.b, 0, 0))"),
            ],
        );
        model.add_scalar(
            "s.x".to_string(),
            crate::types::Variable::new("s.x".to_string(), Some(7.0), None),
        );
        let calculated = ArrayCalculator::new(model).calculate_all().unwrap();
        let column = |name: &str| calculated.tables["t"].columns[name].values.clone();
        assert_eq!(column("y"), ColumnValue::Number(vec![3.0, 3.0]));
        assert_eq!(column("w"), ColumnValue::Number(vec![10.0, 20.0]));
        assert_eq!(column("v"), ColumnValue::Number(vec![3.0, 3.0]));
    }

    /// A column of `t` named `u.c` hides column `c` of table `u` from the
    /// name `u.c`, as main read it: its sum is 1 + 2 = 3, not 5 + 6, and
    /// COLUMN finds no table column there, so it is refused
    #[test]
    fn a_column_named_as_another_tables_column_hides_it() {
        let mut model = model(&[("u.c", vec![1.0, 2.0])], &[("r", "=SUM(u.c)")]);
        let mut other = Table::new("u".to_string());
        other.add_column(Column::new(
            "c".to_string(),
            ColumnValue::Number(vec![5.0, 6.0]),
        ));
        model.add_table(other);
        let calculated = ArrayCalculator::new(model.clone()).calculate_all().unwrap();
        assert_eq!(
            calculated.tables["t"].columns["r"].values,
            ColumnValue::Number(vec![3.0, 3.0])
        );
        model
            .tables
            .get_mut("t")
            .unwrap()
            .add_row_formula("k".to_string(), "=COLUMN(u.c)".to_string());
        let err = ArrayCalculator::new(model)
            .calculate_all()
            .unwrap_err()
            .to_string();
        assert!(err.contains("COLUMN needs a table column"), "{err}");
    }

    /// A short name of a section that hides a top-level scalar not yet
    /// calculated is laid for the section's formula and taken out after it:
    /// `x` in `s` is `s.x`, 3, so `s.y` is 3 * 2 = 6; the top-level `x`,
    /// calculated after `s.y`, is 6 + 1 = 7, and `z` reads it, 7 * 10 = 70
    #[test]
    fn a_short_name_over_a_scalar_not_yet_calculated_is_taken_out_after() {
        use crate::types::Variable;
        let mut model = ParsedModel::new();
        let scalar = |name: &str, value: Option<f64>, formula: Option<&str>| {
            Variable::new(name.to_string(), value, formula.map(str::to_string))
        };
        for variable in [
            scalar("s.x", Some(3.0), None),
            scalar("s.y", None, Some("=x * 2")),
            scalar("x", None, Some("=s.y + 1")),
            scalar("z", None, Some("=x * 10")),
        ] {
            model.add_scalar(variable.path.clone(), variable);
        }
        let calculated = ArrayCalculator::new(model).calculate_all().unwrap();
        let value = |name: &str| calculated.scalars[name].value;
        assert_eq!(value("s.y"), Some(6.0));
        assert_eq!(value("x"), Some(7.0));
        assert_eq!(value("z"), Some(70.0));
    }

    /// A column a row formula misspells is named among the names it may
    /// mean, though the columns are not among the scalars
    #[test]
    fn a_misspelled_column_names_the_column() {
        let model = model(&[("amount", vec![1.0])], &[("y", "=amont * 2")]);
        let err = ArrayCalculator::new(model)
            .calculate_all()
            .unwrap_err()
            .to_string();
        assert!(err.contains("Did you mean 'amount'?"), "{err}");
    }
}
