//! What a formula sees besides the context's own names: the columns of its
//! table laid over them, the short names of its section (T1-SCALAR-SCALING),
//! and a row hidden while a table argument is read as a whole column.

use super::{evaluate_expr, EvalContext, EvalError, NameMap, Value};
use crate::core::array_calculator::parser::Expr;

/// The short names a formula of one section may use.
///
/// Those of its own section come first (`price` for `summary.price` in
/// `summary`), then the ones that name exactly one scalar in the model, from
/// whichever section.
#[derive(Debug, Default)]
pub struct Aliases {
    /// The section's own scalars, by their last part
    pub own: std::rc::Rc<NameMap<String>>,
    /// Every last part that names one scalar only, and no top-level scalar
    pub unique: std::rc::Rc<NameMap<String>>,
}

impl Aliases {
    /// The full name `short` stands for
    #[must_use]
    pub fn get(&self, short: &str) -> Option<&String> {
        self.own.get(short).or_else(|| self.unique.get(short))
    }

    /// Every short name
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.own.keys().chain(self.unique.keys())
    }
}

/// The columns of a row formula's table, laid over the context by their own
/// names (see [`EvalContext::columns`]).
#[derive(Debug, Clone, Default)]
pub struct LaidColumns {
    /// Each column's values, as a formula reads them
    pub by_name: NameMap<Value>,
    /// Whether a column's name holds a dot (`a.b`): only then can a full
    /// name (`a.b`, `s.x`) be a column's, so only then is a full name looked
    /// for among the columns
    pub dotted: bool,
}

impl LaidColumns {
    /// Lay column `name` with `values`
    pub fn insert(&mut self, name: String, values: Value) {
        self.dotted |= name.contains('.');
        self.by_name.insert(name, values);
    }
}

impl EvalContext {
    /// The value of a name a formula reads without a table: the laid
    /// column's of that name, else the scalar's, else that of the full name
    /// it is a short name for
    #[must_use]
    pub fn get_scalar(&self, name: &str) -> Option<&Value> {
        self.columns
            .as_ref()
            .and_then(|columns| columns.by_name.get(name))
            .or_else(|| self.scalars.get(name))
            .or_else(|| {
                let full = self.aliases.as_ref()?.get(name)?;
                self.named(full)
            })
    }

    /// The value held under the full name `key` (`a.b`) exactly: the laid
    /// column's of that name, else the scalar's. A column's name may hold a
    /// dot, and was found by it when the columns were laid among the scalars
    #[must_use]
    pub fn named(&self, key: &str) -> Option<&Value> {
        self.columns
            .as_ref()
            .filter(|columns| columns.dotted)
            .and_then(|columns| columns.by_name.get(key))
            .or_else(|| self.scalars.get(key))
    }

    /// Take `name` out of the columns laid over the context, for a name
    /// bound over them that must hide the column (see [`EvalContext::columns`]).
    /// The columns are copied only when they hold the name.
    pub fn unlay(&mut self, name: &str) {
        if let Some(columns) = self.columns.as_mut() {
            if columns.by_name.contains_key(name) {
                std::sync::Arc::make_mut(columns).by_name.remove(name);
            }
        }
    }

    /// The names a formula reads without a table: the laid columns', the
    /// scalars' and the short names'.
    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.columns
            .iter()
            .flat_map(|columns| columns.by_name.keys())
            .chain(self.scalars.keys())
            .chain(self.aliases.iter().flat_map(|a| a.keys()))
            .map(String::as_str)
    }
}

/// The names a place of a formula reads: what a `LAMBDA` written there reads
/// wherever it is called.
#[derive(Debug, Clone, Default)]
pub struct Names {
    scalars: NameMap<Value>,
    columns: Option<std::sync::Arc<LaidColumns>>,
    typed: super::typed::TypedNames,
}

thread_local! {
    /// The names whose turn to be let go is to come, while some are.
    static LET_GO: std::cell::RefCell<Option<Vec<NameMap<Value>>>> =
        const { std::cell::RefCell::new(None) };
}

impl Drop for Names {
    /// One of the names may be a `LAMBDA` that holds names of its own, and so
    /// on for thousands: each waits its turn here, as letting one go inside
    /// the other runs out of stack.
    fn drop(&mut self) {
        let mut next = Some(std::mem::take(&mut self.scalars));
        let first = LET_GO.with_borrow_mut(|waiting| {
            let first = waiting.is_none();
            waiting
                .get_or_insert_default()
                .extend(next.take_if(|_| !first));
            first
        });
        while let Some(names) = next {
            drop(names);
            next = LET_GO.with_borrow_mut(|waiting| waiting.as_mut().and_then(Vec::pop));
        }
        if first {
            LET_GO.set(None);
        }
    }
}

impl EvalContext {
    /// The names read here, kept.
    pub(super) fn names_here(&self) -> Names {
        Names {
            scalars: self.scalars.clone(),
            columns: self.columns.clone(),
            typed: self.typed_names.clone(),
        }
    }

    /// This context with the names of another place of the formula in the
    /// stead of its own, which are not copied.
    pub(super) fn with_names(&self, names: &Names) -> Self {
        Self {
            scalars: names.scalars.clone(),
            columns: names.columns.clone(),
            tables: self.tables.clone(),
            scenarios: self.scenarios.clone(),
            current_row: self.current_row,
            formula_row: self.formula_row,
            row_count: self.row_count,
            lag: self.lag.clone(),
            growing_table: self.growing_table.clone(),
            whole_args: self.whole_args.clone(),
            hidden_row: self.hidden_row.clone(),
            given: self.given.clone(),
            holding: self.holding.clone(),
            item: self.item.clone(),
            calls: self.calls.clone(),
            reader: self.reader.clone(),
            beside: self.beside.clone(),
            aliases: self.aliases.clone(),
            column_numbers: self.column_numbers.clone(),
            formula_table: self.formula_table.clone(),
            formula_column: self.formula_column,
            typed_names: names.typed.clone(),
            formula_names: self.formula_names.clone(),
        }
    }
}

/// Evaluate `expr` with the row hidden, so a column reads as a whole.
///
/// For the table argument of VLOOKUP, HLOOKUP and OFFSET. It used to be
/// evaluated in a copy of the context without a row, which copied every
/// scalar and table for each row of a row formula.
///
/// # Errors
///
/// Returns `EvalError` if `expr` cannot be evaluated.
pub fn evaluate_without_row(expr: &Expr, ctx: &EvalContext) -> Result<Value, EvalError> {
    let before = ctx.hidden_row.get();
    ctx.hidden_row.set(before + 1);
    let result =
        evaluate_expr(expr, ctx).and_then(|value| super::error_item::met(value, ctx.reader.get()));
    ctx.hidden_row.set(before);
    result
}
