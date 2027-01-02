//! Arguments typed in a formula, as Excel reads them in its value lists.
//!
//! `SUM`, `COUNT`, `AVERAGE`, `NPV` and the other functions that take a list
//! of values count a logical value or a number written as text when it is
//! typed into the list: `SUM(1, TRUE, "5")` is 7. Only in a reference or an
//! array are logical values and text left out (Excel's documentation of
//! `SUM`, `COUNT` and `STDEV`; roadmap E-TYPED-LOGICAL-AND-TEXT-ARGS).

use super::text::convert::no_number;
use super::{EvalContext, EvalError, Expr, Reference, Value};

/// What a name that `LET` or `LAMBDA` bound is to ISFORMULA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Binding {
    /// A value: no reference, so no cell with or without a formula
    Value,
    /// A reference, to a cell that holds a formula or does not
    Reference { holds_formula: bool },
}

type Names<V> = std::collections::HashMap<String, V, foldhash::fast::FixedState>;

/// The row and column of an item of an array
pub(super) type Item = (usize, usize);

/// The place of `item` among `items` items in rows of `columns`: one row or
/// one column is repeated along another array's, as the items pair up
/// (`each_item.rs`)
const fn place(columns: usize, items: usize, (row, column): Item) -> usize {
    let row = if items == columns { 0 } else { row };
    let column = if columns == 1 { 0 } else { column };
    row * columns + column
}

/// Which items of a value are text that is text, a date's shape or not
/// (`info::typed_texts`): one answer for a value read as a whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Texts {
    columns: usize,
    items: Vec<bool>,
}

impl Texts {
    /// The one answer `text` for every item
    pub(super) fn whole(text: bool) -> Self {
        Self::new(1, vec![text])
    }

    /// An answer for each item, row by row, in rows of `columns`
    pub(super) const fn new(columns: usize, items: Vec<bool>) -> Self {
        Self { columns, items }
    }

    /// Whether the item at `item` is text; every item, with none given.
    pub(super) fn at(&self, item: Option<Item>) -> bool {
        item.map_or_else(
            || self.items.iter().all(|text| *text),
            |item| self.items.get(place(self.columns, self.items.len(), item)) == Some(&true),
        )
    }
}

/// The names `LET` and `LAMBDA` bound, in a context: which hold a typed
/// value, and for each what it is to ISFORMULA.
#[derive(Debug, Clone, Default)]
pub struct TypedNames {
    typed: std::collections::HashSet<String, foldhash::fast::FixedState>,
    bound: Names<Binding>,
    /// The names bound to text that is text, a date's shape or not, or to an
    /// array with such items (`info::typed_texts`)
    text: Names<Texts>,
}

impl TypedNames {
    /// Whether `name` is bound to a typed value.
    pub(super) fn contains(&self, name: &str) -> bool {
        self.typed.contains(name)
    }

    /// Whether `name` is bound to text that is text, a date's shape or not
    /// (`LET(x, "2024-01-15", N(x))` is 0, as in Excel), read at `item` of
    /// the array it is bound to ([`Texts::at`]).
    pub(super) fn is_text(&self, name: &str, item: Option<Item>) -> bool {
        self.text.get(name).is_some_and(|texts| texts.at(item))
    }

    /// Say which items of what `name` is bound to are text that is text.
    pub(super) fn names_text(&mut self, name: &str, texts: Texts) {
        self.text.insert(name.to_string(), texts);
    }

    /// What `name` is to ISFORMULA when `LET` or `LAMBDA` bound it: `None`
    /// when it is not bound by either.
    pub(super) fn formula_of(&self, name: &str) -> Option<Binding> {
        self.bound.get(name).copied()
    }

    /// Say that `name`, bound to a reference, names a cell that holds a
    /// formula (`holds`) or does not.
    pub(super) fn names_formula(&mut self, name: &str, holds: bool) {
        self.bound.insert(
            name.to_string(),
            Binding::Reference {
                holds_formula: holds,
            },
        );
    }
}

impl EvalContext {
    /// Bind `name` to `value`, as `LET` and `LAMBDA` do: typed when what it
    /// was bound to is (see [`is_typed`]), a reference otherwise, whatever
    /// the name held before. A reference is not known to hold a formula
    /// until [`TypedNames::names_formula`] says so.
    pub(super) fn bind(&mut self, name: String, value: Value, typed: bool) {
        // An array's logical values are left out, as typed in: in a row
        // formula the name gives one of them, which is no more typed
        if typed && !matches!(value, Value::Array(_)) {
            self.typed_names.typed.insert(name.clone());
        } else {
            self.typed_names.typed.remove(&name);
        }
        self.typed_names.bound.insert(
            name.clone(),
            if typed {
                Binding::Value
            } else {
                Binding::Reference {
                    holds_formula: false,
                }
            },
        );
        self.unlay(&name);
        self.scalars.insert(name, value);
    }
}

impl EvalContext {
    /// Bind `name` to `value`, the result of `arg` evaluated in `outer`, as
    /// a `LAMBDA` binds a parameter to its argument: as [`bind`](Self::bind)
    /// does, and a parameter bound to a reference is what that names to
    /// ISFORMULA.
    pub(super) fn bind_arg(&mut self, name: &str, value: Value, arg: &Expr, outer: &Self) {
        let typed = gave_typed(arg, &value, outer);
        let holds = !typed && super::info::holds_formula(arg, outer) == Some(true);
        let texts = super::info::typed_texts(arg, &value, outer);
        self.bind(name.to_string(), value, typed);
        self.typed_names.names_text(name, texts);
        if !typed {
            self.typed_names.names_formula(name, holds);
        }
    }
}

/// Whether `arg` is typed into the list rather than a reference to cells.
///
/// A name (a scalar, a column) is a reference, and so is what `INDEX`,
/// `OFFSET` and `INDIRECT` give, or one row of a column (`t.a[2]`).
/// `XLOOKUP` gives one too, unless it gave its `if_not_found`. A name that `LET` or `LAMBDA` bound is what it was bound to:
/// typed for `LET(x, TRUE, ...)`, a reference for `LET(x, flag, ...)`
/// (roadmap E-LET-NAME-TYPED). `IF`, `IFS`, `CHOOSE`, `SWITCH` and `LET`
/// give one of their arguments, as Excel hands on a reference: typed when
/// the one they gave is (roadmap E-CHOSEN-RESULT-TYPED). Anything else (a
/// literal, an operation) is typed.
pub fn is_typed(arg: &Expr, ctx: &EvalContext) -> bool {
    typed_in(arg, &|name| ctx.typed_names.contains(name), true)
}

/// Whether `value`, that `arg` just evaluated in `ctx` gave (the body of a
/// `LAMBDA`, or what a name is bound to), is typed rather than a reference. A name bound to an array typed in
/// the formula is no typed value, as its items are not counted
/// ([`EvalContext::bind`]), and no reference either: where the value is an
/// array, such a name hands on what was typed.
pub(super) fn gave_typed(arg: &Expr, value: &Value, ctx: &EvalContext) -> bool {
    if matches!(value, Value::Array(_)) {
        let no_reference = |name: &str| ctx.typed_names.formula_of(name) == Some(Binding::Value);
        typed_in(arg, &no_reference, true)
    } else {
        is_typed(arg, ctx)
    }
}

thread_local! {
    /// For each call of `IF`, `CHOOSE`, `IFS` or `SWITCH` evaluated on this
    /// thread (by the address of its arguments), the argument it gave the
    /// last time: `Some(at)` for the one at `at`, `None` for none (`IF` with
    /// no else). Absent when it could not be told (an array, an error).
    static GIVEN: std::cell::RefCell<std::collections::HashMap<usize, Option<usize>, foldhash::fast::FixedState>> =
        std::cell::RefCell::default();
}

/// How many columns an array has, and the argument each of its items was given
type Items = (usize, Vec<usize>);

thread_local! {
    /// For each call of `IF`, `IFERROR` or `IFNA` last worked item by item,
    /// the place of the argument each item was given, past the arguments
    /// when it was given none
    static GIVEN_ITEMS: std::cell::RefCell<std::collections::HashMap<usize, Items, foldhash::fast::FixedState>> =
        std::cell::RefCell::default();
}

thread_local! {
    /// For each call of a `LAMBDA` evaluated on this thread (by the address
    /// of what it calls), which items of what it gave the last time are text
    /// that is text, a date's shape or not (`info::typed_texts`), and whether
    /// it is typed ([`gave_typed`])
    static GAVE: std::cell::RefCell<std::collections::HashMap<usize, (Texts, bool), foldhash::fast::FixedState>> =
        std::cell::RefCell::default();
}

thread_local! {
    /// Whether a call was worked item by item since the formula's evaluation
    /// started: until one is, the items of an array are all text or none
    static BY_ITEM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a call of `IF`, `IFERROR` or `IFNA` gave each item of an array its
/// own argument since the formula's evaluation started.
pub(super) fn worked_by_item() -> bool {
    BY_ITEM.get()
}

/// Record which items of what the call of `callable` gave are text, and
/// whether it is typed. The body evaluated is a copy, gone once the call is,
/// so what its calls chose is read while it is there.
pub(super) fn record_call(callable: &Expr, texts: Texts, typed: bool) {
    let address = std::ptr::from_ref(callable) as usize;
    GAVE.with(|map| map.borrow_mut().insert(address, (texts, typed)));
}

/// Forget what `callable` gave: a node of a `LAMBDA`'s body may be where one
/// of its last call was.
pub(super) fn forget_call(callable: &Expr) {
    let address = std::ptr::from_ref(callable) as usize;
    GAVE.with(|map| map.borrow_mut().remove(&address));
}

/// Whether the call of `callable` gave text at `item` ([`Texts::at`]) when it
/// was last evaluated: `None` when it was not, or ended in an error.
pub(super) fn call_gave_text(callable: &Expr, item: Option<Item>) -> Option<bool> {
    let address = std::ptr::from_ref(callable) as usize;
    GAVE.with(|map| map.borrow().get(&address).map(|(texts, _)| texts.at(item)))
}

/// Whether the call of `callable` gave a typed value when it was last
/// evaluated: `None` when it was not, or ended in an error.
fn call_gave_typed(callable: &Expr) -> Option<bool> {
    let address = std::ptr::from_ref(callable) as usize;
    GAVE.with(|map| map.borrow().get(&address).map(|(_, typed)| *typed))
}

/// Record that the call with arguments `args` gave an array of `columns`
/// columns, whose items, row by row, were given the arguments at `given`.
pub(super) fn record_items(args: &[Expr], columns: usize, given: Vec<usize>) {
    BY_ITEM.set(true);
    GIVEN_ITEMS.with(|map| {
        map.borrow_mut()
            .insert(args.as_ptr() as usize, (columns, given))
    });
}

/// The place in `args` of the argument the call with `args` gave the item at
/// `row` and `column`, when it last worked item by item: its one row or
/// column is repeated along another array's, as the items pair up
/// (`each_item.rs`). `None` when it gave no such item.
pub(super) fn item_given(args: &[Expr], item: Item) -> Option<usize> {
    GIVEN_ITEMS.with(|map| {
        let map = map.borrow();
        map.get(&(args.as_ptr() as usize))
            .and_then(|(columns, given)| given.get(place(*columns, given.len(), item)).copied())
    })
}

/// Record that the call with arguments `args` gave the argument at `given`
/// (`None`: none), while it was evaluated, so its condition, index or match
/// values are read once and a volatile one cannot type a value by a branch
/// the call did not take.
pub fn record_given(args: &[Expr], given: Option<usize>) {
    GIVEN_ITEMS.with(|map| map.borrow_mut().remove(&(args.as_ptr() as usize)));
    GIVEN.with(|map| map.borrow_mut().insert(args.as_ptr() as usize, given));
}

/// Record that the call with arguments `args` gave no single argument.
pub fn forget_given(args: &[Expr]) {
    GIVEN_ITEMS.with(|map| map.borrow_mut().remove(&(args.as_ptr() as usize)));
    GIVEN.with(|map| map.borrow_mut().remove(&(args.as_ptr() as usize)));
}

/// The place in `args` of the argument the call with `args` gave when it was
/// last evaluated: `None` when it gave none (`IF` with no else) or that
/// cannot be told (an array, an error).
pub(super) fn given_by(args: &[Expr]) -> Option<usize> {
    GIVEN.with(|map| {
        map.borrow()
            .get(&(args.as_ptr() as usize))
            .copied()
            .flatten()
    })
}

/// Forget every call's choice, as a formula's evaluation starts: a record
/// is read only after its call is evaluated again, and one left by a tree
/// that is gone (whose address a new tree may take) would otherwise stay.
pub fn forget_every_choice() {
    GIVEN_ITEMS.with(|map| map.borrow_mut().clear());
    GIVEN.with(|map| map.borrow_mut().clear());
    GAVE.with(|map| map.borrow_mut().clear());
    BY_ITEM.set(false);
}

/// The argument the call with `args` gave when it was last evaluated: none
/// when it gave none (`IF` with no else gives FALSE), and `None` when that
/// cannot be told (an array, an error).
pub(super) fn chosen(args: &[Expr]) -> Option<Vec<&Expr>> {
    let given = GIVEN.with(|map| map.borrow().get(&(args.as_ptr() as usize)).copied())?;
    Some(given.and_then(|at| args.get(at)).into_iter().collect())
}

/// The arguments of `IF`, `CHOOSE`, `IFS`, `SWITCH`, `IFERROR`, `IFNA` or
/// `XLOOKUP` that may be what it gives, or hold it: not its condition, index
/// or the values it matches. `IFERROR` and `IFNA` give their value, or their fallback when
/// the value is an error, which text typed in the formula never is.
pub(super) fn results<'a>(name: &str, args: &'a [Expr]) -> Vec<&'a Expr> {
    match name {
        "IFERROR" | "IFNA" => match args.first() {
            Some(value @ (Expr::Text(_) | Expr::Array { .. })) => vec![value],
            _ => args.iter().collect(),
        },
        "IFS" => args.iter().skip(1).step_by(2).collect(),
        "XLOOKUP" => args.iter().skip(2).take(2).collect(),
        // a result for each match, and the default when there is one
        "SWITCH" => {
            let mut given: Vec<&Expr> = args.iter().skip(2).step_by(2).collect();
            if args.len().is_multiple_of(2) {
                given.extend(args.last());
            }
            given
        },
        _ => args.iter().skip(1).collect(),
    }
}

/// [`is_typed`], with `typed_name` saying which names are bound to a typed
/// value.
///
/// `evaluated` is true when `arg` was just evaluated, so each choice in it
/// recorded the argument it gave, and each call of a `LAMBDA` whether it gave
/// a typed value; false where it was not: the result a choice gives is then
/// not told, and it is typed only when every result it may give is.
fn typed_in(arg: &Expr, typed_name: &dyn Fn(&str) -> bool, evaluated: bool) -> bool {
    match arg {
        Expr::Reference(Reference::Scalar(name)) => typed_name(name),
        Expr::Reference(_) | Expr::ArrayIndex { .. } | Expr::Range { .. } => false,
        Expr::FunctionCall { name, args } => match name.to_uppercase().as_str() {
            "INDEX" | "OFFSET" | "INDIRECT" => false,
            // A cell of its return array, or the fallback, typed as it is
            "XLOOKUP" => {
                evaluated
                    && given_by(args) == Some(3)
                    && args
                        .get(3)
                        .is_some_and(|arg| typed_in(arg, typed_name, true))
            },
            "IF" | "CHOOSE" | "IFS" | "SWITCH" => {
                let name = name.to_uppercase();
                let may_give = results(&name, args);
                // Typed whichever it gives: the choice need not be read
                may_give.iter().all(|arg| typed_in(arg, typed_name, false))
                    || evaluated
                        && chosen(args).is_some_and(|given| {
                            given.iter().all(|arg| typed_in(arg, typed_name, true))
                        })
            },
            "LET" => let_typed(args, typed_name, evaluated),
            _ => true,
        },
        Expr::CallResult { callable, args } => evaluated
            .then(|| call_gave_typed(callable))
            .flatten()
            .unwrap_or_else(|| called_typed(callable, args, typed_name)),
        _ => true,
    }
}

/// Whether calling `callable` with `args` gives a typed value, read without
/// evaluating the call: a `LAMBDA` written in place gives its body, each
/// parameter typed when its argument is, so `LAMBDA(y, y)(flag)` hands on the reference as `IF` does.
fn called_typed(callable: &Expr, args: &[Expr], outer: &dyn Fn(&str) -> bool) -> bool {
    match callable {
        Expr::FunctionCall { name, args: lambda } if name.eq_ignore_ascii_case("LAMBDA") => {
            lambda.split_last().is_none_or(|(body, params)| {
                let bound: Vec<(&str, bool)> = params
                    .iter()
                    .zip(args)
                    .filter_map(|(param, arg)| match param {
                        Expr::Reference(Reference::Scalar(name)) => {
                            Some((name.as_str(), typed_in(arg, outer, false)))
                        },
                        // refused when the LAMBDA is evaluated
                        _ => None,
                    })
                    .collect();
                typed_in(body, &|name| bound_typed(&bound, outer, name), false)
            })
        },
        _ => true,
    }
}

/// Whether `LET(name1, value1, ..., calculation)` gives a typed value: its
/// calculation is, with each name typed when its value was, each value read
/// with the names bound before it. A `LET` that was evaluated (`evaluated`)
/// evaluated each value and its calculation, so the choices their calls
/// recorded are read.
fn let_typed(args: &[Expr], outer: &dyn Fn(&str) -> bool, evaluated: bool) -> bool {
    let Some((calculation, pairs)) = args.split_last() else {
        return true;
    };
    let mut bound: Vec<(&str, bool)> = Vec::new();
    for [bound_name, value] in pairs.as_chunks::<2>().0 {
        let typed = typed_in(value, &|name| bound_typed(&bound, outer, name), evaluated);
        // A name that is no identifier is refused when LET is evaluated
        if let Expr::Reference(Reference::Scalar(name)) = bound_name {
            bound.push((name, typed));
        }
    }
    typed_in(
        calculation,
        &|name| bound_typed(&bound, outer, name),
        evaluated,
    )
}

/// Whether `name` is typed: as the last of `bound` that binds it, or as
/// `outer` says when none does.
fn bound_typed(bound: &[(&str, bool)], outer: &dyn Fn(&str) -> bool, name: &str) -> bool {
    bound
        .iter()
        .rev()
        .find(|(bound_name, _)| *bound_name == name)
        .map_or_else(|| outer(name), |&(_, typed)| typed)
}

/// The number a typed logical value or text stands for: TRUE 1, FALSE 0,
/// and text as `VALUE` reads it (`"5"`, `" 5 "`, `"50%"`, `"$5"`, a date).
/// `None` for text that is no number, and for any other value.
pub fn typed_number(value: &Value) -> Option<f64> {
    match value {
        Value::Boolean(b) => Some(f64::from(u8::from(*b))),
        Value::Text(text) => super::text::convert::read_number(text),
        _ => None,
    }
}

/// [`typed_number`] of a value typed into a list of numbers (SUM, AVERAGE,
/// COUNT, MODE)
///
/// # Errors
///
/// Excel's `#VALUE!` for text that is no number, and a refusal for one Excel
/// may read a date in.
pub fn listed_number(value: &Value) -> Result<f64, EvalError> {
    typed_number(value).ok_or_else(|| {
        let text = value.as_text();
        let message = format!("#VALUE!: \"{text}\" typed into the list is not a number");
        no_number(&text, message)
    })
}

/// [`listed_number`] where text that is no number is left out (COUNT, NPV)
///
/// # Errors
///
/// The refusal of a text Excel may read a date in.
pub fn listed_number_if_any(value: &Value) -> Result<Option<f64>, EvalError> {
    match listed_number(value) {
        Err(e) if e.refused => Err(e),
        read => Ok(read.ok()),
    }
}

#[cfg(test)]
mod tests {
    //! Expected figures are Excel's, by its documentation of each function
    //! (a logical value or a text representation of a number typed into the
    //! list is counted), worked by hand here; `LibreOffice` 26.2 gives the same
    //! for the logical values (`SUM(1, TRUE)` 2, `COUNT(1, TRUE, "5")` 3,
    //! `NPV(0.1, FALSE, 100)` 82.644628). Gnumeric 1.12 leaves both out.

    use super::super::tests::{eval, table};
    use super::super::{evaluate, EvalContext};
    use super::*;
    use crate::core::array_calculator::parser::Reference;

    fn close(formula: &str, expected: f64) {
        let ctx = table(&[("b", vec![Value::Boolean(true), Value::Number(2.0)])]);
        let got = eval(formula, &ctx);
        assert!(
            matches!(got, Ok(Value::Number(n)) if (n - expected).abs() < 1e-9),
            "{formula}: {got:?}, expected {expected}"
        );
    }

    #[test]
    fn the_four_cases_of_the_item_give_excels_figures() {
        // -1000/1.1 + 1/1.1^2 + 500/1.1^3 + 700/1.1^4, by hand
        let npv = -1000.0 / 1.1 + 1.0 / 1.21 + 500.0 / 1.331 + 700.0 / 1.4641;
        close("NPV(0.1, -1000, TRUE, 500, \"700\")", npv);
        close("NPV(0.1, -1000, TRUE, 500, \"700\")", -54.497_643_603_579);
        close("SUM(1, TRUE, \"5\")", 7.0);
        close("SUM(1, TRUE)", 2.0);
        close("COUNT(1, TRUE, \"5\")", 3.0);
    }

    // Blind cases (ADR-090): written by a fresh agent from the item and
    // Excel's documentation alone, each figure worked by hand
    #[test]
    fn typed_logical_values_count_as_1_and_0() {
        close("SUM(1, FALSE)", 1.0);
        close("SUM(TRUE)", 1.0);
        close("SUM(FALSE)", 0.0);
        close("SUM(TRUE, TRUE, TRUE)", 3.0);
        close("SUM(1=1, 2)", 3.0);
        close("SUM(1=2, 2)", 2.0);
        close("SUM(-TRUE, 5)", 4.0);
        close("COUNT(TRUE)", 1.0);
        close("COUNT(FALSE)", 1.0);
        close("AVERAGE(TRUE, FALSE)", 0.5);
        close("MAX(TRUE)", 1.0);
        close("MAX(-1, TRUE)", 1.0);
        close("MIN(TRUE, FALSE)", 0.0);
        close("PRODUCT(FALSE, 5)", 0.0);
        close("MEDIAN(TRUE, FALSE)", 0.5);
        // values 1 and 0, mean 0.5: (0.25 + 0.25) / 2 and / 1
        close("VAR.P(TRUE, FALSE)", 0.25);
        close("VAR(TRUE, FALSE)", 0.5);
        // 0/1.1 + 100/1.21 and 1/1.1 + 1/1.21
        close("NPV(0.1, FALSE, 100)", 100.0 / 1.21);
        close("NPV(0.1, TRUE, TRUE)", 1.0 / 1.1 + 1.0 / 1.21);
    }

    #[test]
    fn typed_numeric_text_counts_as_its_number() {
        close("SUM(\"5\")", 5.0);
        close("SUM(\" 5 \")", 5.0);
        close("SUM(\"1e3\")", 1000.0);
        close("SUM(\"50%\")", 0.5);
        close("SUM(\"$5\")", 5.0);
        close("SUM(\"(3)\")", -3.0);
        // (2026-01-01 - 1899-12-30) in days
        close("SUM(\"2026-01-01\")", 46023.0);
        close("COUNT(\"5\")", 1.0);
        close("COUNT(\"x\")", 0.0);
        close("COUNT(1, \"x\", TRUE)", 2.0);
        close("COUNT(\" 5 \", \"1e3\", \"50%\")", 3.0);
        // values 1, 1, 4
        close("AVERAGE(1, TRUE, \"4\")", 2.0);
        close("MIN(2, TRUE, \"0.5\")", 0.5);
        close("PRODUCT(TRUE, \"3\", 2)", 6.0);
        close("MEDIAN(1, TRUE, \"9\")", 1.0);
        // values 1, 1, 3: mean 5/3, squares 24/9, / 2, square root
        close("STDEV(1, TRUE, \"3\")", (4.0_f64 / 3.0).sqrt());
        close("STDEV.S(1, TRUE, \"3\")", (4.0_f64 / 3.0).sqrt());
        // -1000/1.1 + 500/1.21 + 700/1.331
        close("NPV(0.1, -1000, 500, \"700\")", 30.052_592_036_063);
        // Excel's NPV page: text that cannot be translated into a number is
        // ignored, so 110 is the first flow: 110/1.1
        close("NPV(0.1, \"x\", 110)", 100.0);
    }

    fn value_error(formula: &str) {
        let got = eval(formula, &EvalContext::new());
        assert!(
            matches!(&got, Err(e) if e.to_string().contains("#VALUE!")),
            "{formula}: {got:?}"
        );
    }

    // Excel's SUM page: 'If any arguments are error values, or text that
    // cannot be translated into numbers, Excel displays the #VALUE! error';
    // the AVERAGE, MAX, MIN, PRODUCT, MEDIAN and STDEV pages say the same of
    // an argument typed in (roadmap E-TYPED-TEXT-NOT-A-NUMBER)
    #[test]
    fn typed_text_that_is_no_number_is_value_error() {
        for formula in [
            "SUM(\"a\", 1)",
            "SUM(\"\", 1)",
            "LET(x, \"a\", SUM(x, 1))",
            "LAMBDA(x, SUM(x, 1))(\"a\")",
            "AVERAGE(\"a\", 1)",
            "MAX(\"a\", 1)",
            "MIN(\"a\", 5)",
            "PRODUCT(\"a\", 2)",
            "MEDIAN(\"a\", 1, 3)",
            "STDEV(\"a\", 1, 3)",
        ] {
            value_error(formula);
        }
        // COUNT counts numbers and NPV's page ignores such text
        close("COUNT(\"a\", 1)", 1.0);
        close("NPV(0.1, \"a\", 100)", 90.909_090_909_090_9);
        close("SUM(\"5\", 1)", 6.0);
    }

    #[test]
    fn a_reference_to_a_logical_value_or_text_is_still_left_out() {
        let mut ctx = EvalContext::new();
        ctx.scalars.insert("flag".to_string(), Value::Boolean(true));
        ctx.scalars
            .insert("five".to_string(), Value::Text("5".to_string()));
        for (formula, expected) in [
            ("SUM(flag, 1)", 1.0),
            ("SUM(five, 1)", 1.0),
            ("COUNT(flag, five, 1)", 1.0),
            ("NPV(0.1, flag, 110)", 100.0),
            ("SUM(INDEX(t.b, 1), 1)", 1.0),
            ("SUM(t.b[0], 1)", 1.0),
            // CHOOSE and IF hand on the reference they choose
            ("SUM(CHOOSE(1, flag), 1)", 1.0),
            ("SUM(IF(1 > 0, flag, 0), 1)", 1.0),
            ("SUM(IF(1 > 0, five, 0), 1)", 1.0),
            ("SUM(IF(1 > 0, TRUE, 0), 1)", 2.0),
            ("SUM(CHOOSE(2, 0, \"5\"), 1)", 6.0),
            // A LET or LAMBDA name bound to a reference is a reference
            ("SUM(LET(x, 1, TRUE), 1)", 2.0),
            ("LET(y, flag, SUM(y, 1))", 1.0),
            ("LET(y, five, COUNT(y, 1))", 1.0),
            ("LAMBDA(x, SUM(x, 1))(flag)", 1.0),
            ("LET(y, INDEX(t.b, 1), SUM(y, 1))", 1.0),
            // a name bound again to a reference is no longer typed
            ("LET(x, TRUE, LET(x, flag, SUM(x, 1)))", 1.0),
            ("LET(x, TRUE, x, flag, SUM(x, 1))", 1.0),
        ] {
            let ctx = if formula.contains("t.b") {
                table(&[("b", vec![Value::Boolean(true), Value::Number(2.0)])])
            } else {
                ctx.clone()
            };
            let got = eval(formula, &ctx);
            assert!(
                matches!(got, Ok(Value::Number(n)) if (n - expected).abs() < 1e-9),
                "{formula}: {got:?}"
            );
        }
    }

    // Roadmap E-LET-NAME-TYPED. A name that LET or LAMBDA binds to a value
    // is that value, not a cell (Excel's LET page: a name is given 'the
    // result of a calculation'), so a typed TRUE or "700" bound to it counts
    // as it would typed in its place, by the SUM, COUNT and NPV pages. The
    // figures are worked by hand; Excel's own are asked of the maintainer.
    #[test]
    fn a_let_or_lambda_name_bound_to_a_typed_value_is_typed() {
        let mut ctx = EvalContext::new();
        ctx.scalars.insert("flag".to_string(), Value::Boolean(true));
        for (formula, expected) in [
            ("LET(x, TRUE, SUM(x, 1))", 2.0),
            ("LAMBDA(x, SUM(x, 1))(TRUE)", 2.0),
            // -1000/1.1 + 700/1.21
            (
                "LET(n, \"700\", NPV(0.1, -1000, n))",
                -1000.0 / 1.1 + 700.0 / 1.21,
            ),
            ("LET(n, \"700\", COUNT(n, 1))", 2.0),
            ("SUM(LET(x, TRUE, x), 1)", 2.0),
            // bound to a typed name, or to an operation on a reference
            ("LET(x, TRUE, y, x, SUM(y, 1))", 2.0),
            ("LET(x, flag, LET(x, TRUE, SUM(x, 1)))", 2.0),
            ("LET(x, NOT(NOT(flag)), SUM(x, 1))", 2.0),
            ("LET(x, flag = TRUE, SUM(x, 1))", 2.0),
            ("LET(x, TRUE, LAMBDA(y, SUM(y, 1))(x))", 2.0),
            ("LET(x, flag, LAMBDA(y, SUM(y, 1))(x))", 1.0),
            ("LAMBDA(x, y, SUM(x, y))(TRUE, flag)", 1.0),
        ] {
            let got = eval(formula, &ctx);
            assert!(
                matches!(got, Ok(Value::Number(n)) if (n - expected).abs() < 1e-9),
                "{formula}: {got:?}, expected {expected}"
            );
        }
    }

    // Found by the review of E-LET-NAME-TYPED, figures by hand from the same
    // pages: a LAMBDA hands on the reference it is given, as IF does; an
    // array's logical values are left out, in a row formula too (one row of
    // {TRUE;TRUE} is no TRUE typed in); and IFS and SWITCH give only their
    // values and results, not their conditions or the values they match
    #[test]
    fn what_a_name_holds_is_typed_only_where_it_was_typed() {
        let mut ctx = table(&[("b", vec![Value::Boolean(true), Value::Number(2.0)])]);
        ctx.scalars.insert("flag".to_string(), Value::Boolean(true));
        let row = ctx.clone().with_row(0, 2);
        for (formula, ctx, expected) in [
            ("LET(x, LAMBDA(y, y)(flag), SUM(x, 1))", &ctx, 1.0),
            ("SUM(LAMBDA(y, y)(flag), 1)", &ctx, 1.0),
            ("LET(x, LAMBDA(y, y)(TRUE), SUM(x, 1))", &ctx, 2.0),
            ("SUM(LAMBDA(y, z, z)(flag, TRUE), 1)", &ctx, 2.0),
            ("SUM(LAMBDA(y, 1 = 1)(flag), 1)", &ctx, 2.0),
            ("LET(x, {TRUE; TRUE}, SUM(x, 1))", &row, 1.0),
            ("LET(c, flag, SUM(IFS(FALSE, 0, c, TRUE), 1))", &ctx, 2.0),
            ("SUM(IFS(FALSE, 0, TRUE, flag), 1)", &ctx, 1.0),
            ("SUM(SWITCH(3, flag, 5, TRUE), 1)", &ctx, 2.0),
            ("SUM(SWITCH(3, 1, 5, flag, 6, TRUE), 1)", &ctx, 2.0),
            // the matched result is the cell: SWITCH hands it on
            ("SUM(SWITCH(1, 1, flag, TRUE), 1)", &ctx, 1.0),
            ("SUM(SWITCH(2, 1, TRUE, flag), 1)", &ctx, 1.0),
            ("SUM(SWITCH(2, 1, TRUE, 2, flag), 1)", &ctx, 1.0),
        ] {
            let got = eval(formula, ctx);
            assert!(
                matches!(got, Ok(Value::Number(v)) if (v - expected).abs() < 1e-9),
                "{formula}: {got:?}, expected {expected}"
            );
        }
    }

    // Blind cases of E-LET-NAME-TYPED (ADR-090), written by a fresh agent
    // from the item and Excel's documentation of SUM, COUNT, AVERAGE, MAX,
    // MIN and NPV alone, each figure worked by hand, kept as it wrote them.
    // It marked 7, 8, 20, 23, 24 and 39 unsure (NPV's page names no typed
    // logical value; a duplicate name in one LET; a reference passed to a
    // LAMBDA; LET handing on a reference), asked of the maintainer's Excel.
    #[test]
    fn blind_cases_of_a_let_or_lambda_name() {
        let mut ctx = EvalContext::new();
        ctx.scalars.insert("flag".to_string(), Value::Boolean(true));
        ctx.scalars
            .insert("five".to_string(), Value::Text("5".to_string()));
        ctx.scalars.insert("n".to_string(), Value::Number(3.0));
        for (formula, expected) in [
            // A. typed values bound to a name
            ("LET(x, TRUE, SUM(x, 1))", 2.0),
            ("LET(x, FALSE, SUM(x, 1))", 1.0),
            ("LET(x, FALSE, COUNT(x, 1))", 2.0),
            ("LET(x, \"5\", SUM(x, 1))", 6.0),
            ("LET(x, \"abc\", COUNT(x, 1))", 1.0),
            ("LET(x, \"700\", NPV(0.1, -1000, x))", -330.578_512),
            ("LET(x, TRUE, NPV(0.1, x))", 0.909_091),
            ("LET(x, \"abc\", NPV(0.1, -1000, x))", -909.090_909),
            // B. names bound to references
            ("LET(x, flag, SUM(x, 1))", 1.0),
            ("SUM(flag, 1)", 1.0),
            ("LET(x, five, SUM(x, 1))", 1.0),
            ("LET(x, n, SUM(x, 1))", 4.0),
            ("LET(x, flag, MAX(x, -5))", -5.0),
            ("LET(x, five, NPV(0.1, -1000, x))", -909.090_909),
            // C. rebinding, shadowing, name to name
            ("LET(x, TRUE, LET(x, FALSE, COUNT(x, 1)))", 2.0),
            ("LET(x, flag, LET(x, TRUE, SUM(x, 1)))", 2.0),
            ("LET(x, TRUE, LET(x, flag, SUM(x, 1)))", 1.0),
            ("LET(x, TRUE, y, x, SUM(y, 1))", 2.0),
            ("LET(x, flag, y, x, SUM(y, 1))", 1.0),
            ("LET(x, flag, x, TRUE, SUM(x, 1))", 2.0),
            // D. LAMBDA
            ("LAMBDA(x, SUM(x, 1))(TRUE)", 2.0),
            ("LAMBDA(x, y, SUM(x, y))(TRUE, \"5\")", 6.0),
            ("LAMBDA(x, y, SUM(x, y))(TRUE, five)", 1.0),
            ("LAMBDA(x, y, COUNT(x, y))(FALSE, flag)", 1.0),
            // E. other functions and computed values
            ("LET(x, 5, x)", 5.0),
            ("N(LET(x, TRUE, x))", 1.0),
            ("LET(x, TRUE, AVERAGE(x, 3))", 2.0),
            ("LET(x, flag, AVERAGE(x, 3))", 3.0),
            ("LET(x, TRUE, MIN(x, 5))", 1.0),
            ("LET(x, FALSE, MAX(x, -5))", 0.0),
            ("LET(x, flag*1, SUM(x, 1))", 2.0),
            ("LET(x, --five, SUM(x, 1))", 6.0),
            ("LET(x, 1=1, SUM(x, 1))", 2.0),
            ("LET(x, flag, y, x*1, SUM(y, 1))", 2.0),
            // F. IF and CHOOSE giving a name
            ("LET(x, flag, SUM(IF(TRUE, x), 1))", 1.0),
            ("LET(x, TRUE, SUM(IF(TRUE, x), 1))", 2.0),
            ("LET(x, TRUE, SUM(CHOOSE(1, x), 1))", 2.0),
            ("LET(x, five, SUM(CHOOSE(1, x), 1))", 1.0),
            ("SUM(LET(x, flag, x), 1)", 1.0),
        ] {
            let got = eval(formula, &ctx);
            assert!(
                matches!(got, Ok(Value::Number(v)) if (v - expected).abs() < 1e-6),
                "{formula}: {got:?}, expected {expected}"
            );
        }
    }

    /// What a LET or a LAMBDA gives is what its calculation handed on: the
    /// TRUE typed, or the reference to a cell that holds TRUE, which SUM and
    /// COUNT leave out (Excel's pages of SUM, COUNT, IF, LET and LAMBDA; by
    /// hand: a typed TRUE is 1, a referenced one 0)
    #[test]
    fn a_let_or_a_lambda_hands_on_what_its_choice_gave() {
        let mut ctx = EvalContext::new();
        ctx.scalars.insert("flag".to_string(), Value::Boolean(true));
        for (formula, want) in [
            // The item's own cases
            ("SUM(LET(x, TRUE, IF(TRUE, x, flag)))", 1.0),
            ("SUM(LAMBDA(x, IF(TRUE, x, flag))(TRUE))", 1.0),
            ("SUM(LET(x, TRUE, IF(FALSE, x, flag)))", 0.0),
            ("SUM(LAMBDA(x, IF(FALSE, x, flag))(TRUE))", 0.0),
            ("SUM(LAMBDA(x, LAMBDA(y, x))(flag)(1), 1)", 1.0),
            ("SUM(LAMBDA(x, LAMBDA(y, x))(TRUE)(1), 1)", 2.0),
            // A LAMBDA's argument chosen, and a LAMBDA in a LAMBDA
            (
                "SUM(LAMBDA(x, LAMBDA(y, IF(y, x, flag))(TRUE))(TRUE), 1)",
                2.0,
            ),
            (
                "SUM(LAMBDA(x, LAMBDA(y, IF(y, x, flag))(FALSE))(TRUE), 1)",
                1.0,
            ),
            ("SUM(LAMBDA(x, x)(IF(TRUE, TRUE, flag)), 1)", 2.0),
            ("SUM(LAMBDA(x, x)(IF(FALSE, TRUE, flag)), 1)", 1.0),
            // The choice made where the name is bound, and a LET in a LET
            ("SUM(LET(x, IF(TRUE, TRUE, flag), x))", 1.0),
            ("SUM(LET(x, IF(FALSE, TRUE, flag), x))", 0.0),
            ("SUM(LET(x, TRUE, LET(y, flag, CHOOSE(1, x, y))))", 1.0),
            ("SUM(LET(x, TRUE, LET(y, flag, CHOOSE(2, x, y))))", 0.0),
            ("SUM(IF(TRUE, LET(x, TRUE, IF(TRUE, x, flag)), 5))", 1.0),
            ("SUM(IF(TRUE, LAMBDA(x, IF(FALSE, x, flag))(TRUE), 5))", 0.0),
            ("COUNT(LET(x, TRUE, IF(TRUE, x, flag)), 9)", 2.0),
            ("COUNT(LET(x, TRUE, IF(FALSE, x, flag)), 9)", 1.0),
            // Two calls in one list, each its own answer
            (
                "SUM(LAMBDA(x, IF(x, x, flag))(TRUE), LAMBDA(x, IF(x, 5, flag))(FALSE))",
                1.0,
            ),
            (
                "SUM(LAMBDA(x, IF(x, 5, flag))(FALSE), LAMBDA(x, IF(x, x, flag))(TRUE))",
                1.0,
            ),
            // A call in the branch not taken, and one in a row of calls
            (
                "SUM(LET(x, TRUE, IF(FALSE, LAMBDA(y, flag)(1), x)), 1)",
                2.0,
            ),
            ("SUM(LET(x, LAMBDA(y, y)(flag), IF(TRUE, x, TRUE)), 1)", 1.0),
        ] {
            let got = eval(formula, &ctx);
            assert!(
                matches!(got, Ok(Value::Number(n)) if (n - want).abs() < 1e-9),
                "{formula}: {got:?}, expected {want}"
            );
        }
    }

    /// An array typed in the formula is no reference where a LAMBDA hands it
    /// on: MODE leaves its text out, so 3 comes twice and the date is none
    /// (Excel's MODE page), XNPV refuses its TRUE as typed (the maintainer's
    /// Excel, E-XNPV-LOGICAL-IS-NUM-ERROR), and ISREF is FALSE (its page)
    #[test]
    fn an_array_a_lambda_hands_on_is_no_reference() {
        let day = "\"2024-01-15\"";
        let days = format!("{{{day},{day},{day},3,3}}");
        let mut ctx = EvalContext::new();
        ctx.scalars.insert("flag".to_string(), Value::Boolean(true));
        for call in [
            "LAMBDA(x, x)(_)",
            "LAMBDA(x, LET(y, x, y))(_)",
            "LET(a, _, LAMBDA(x, x)(a))",
            "LAMBDA(x, LAMBDA(k, x))(_)(1)",
            "LET(a, _, LAMBDA(x, a)(1))",
            "LAMBDA(x, IF(TRUE, x, flag))(_)",
        ] {
            let mode = format!("MODE({})", call.replace('_', &days));
            let got = eval(&mode, &ctx);
            assert!(
                matches!(got, Ok(Value::Number(n)) if (n - 3.0).abs() < 1e-9),
                "{mode}: {got:?}"
            );
            let values = call.replace('_', "{1,TRUE}");
            let got = eval(&format!("XNPV(0.1, {values}, {{45000,45001}})"), &ctx);
            assert!(
                got.as_ref().is_err_and(|e| e.message.contains("#NUM!")),
                "{values}: {got:?}"
            );
            let got = eval(&format!("ISREF({values})"), &ctx);
            assert!(
                matches!(got, Ok(Value::Boolean(false))),
                "{values}: {got:?}"
            );
        }
    }

    /// Blind cases (ADR-090) of a fresh agent on another model, as it wrote
    /// them: derived by hand from the rule of Excel's pages of SUM, COUNT,
    /// AVERAGE, MAX, MIN, AND and OR, TRUE written as 1
    #[test]
    fn blind_cases_of_what_a_let_or_a_lambda_hands_on() {
        let mut ctx = EvalContext::new();
        for (name, value) in [
            ("flag", Value::Boolean(true)),
            ("off", Value::Boolean(false)),
            ("five", Value::Text("5".to_string())),
            ("ten", Value::Number(10.0)),
        ] {
            ctx.scalars.insert(name.to_string(), value);
        }
        for (formula, want) in [
            ("SUM(IF(flag,flag,TRUE))", 0.0),
            ("SUM(IF(off,flag,TRUE))", 1.0),
            ("SUM(IF(off,\"5\",five))", 0.0),
            ("SUM(IF(flag,\"5\",five))", 5.0),
            ("COUNT(IF(off,ten))", 1.0),
            ("SUM(IF(off,ten),2)", 2.0),
            ("AVERAGE(IF(off,ten),ten)", 5.0),
            ("MIN(IF(off,ten),ten)", 0.0),
            ("SUM(IF(TRUE,IF(flag,five)),IF(TRUE,IF(flag,\"5\")))", 5.0),
            ("SUM(CHOOSE(IF(flag,2,1),TRUE,off),TRUE)", 1.0),
            ("COUNT(CHOOSE(1,five,\"5\"),CHOOSE(2,five,\"5\"))", 1.0),
            ("MAX(CHOOSE(2,\"5\",five),1)", 1.0),
            ("MAX(CHOOSE(1,\"5\",five),1)", 5.0),
            ("AVERAGE(IFS(off,TRUE,flag,five),ten)", 10.0),
            ("AVERAGE(IFS(off,five,flag,TRUE),ten)", 5.5),
            ("SUM(SWITCH(five,\"5\",flag,TRUE))", 0.0),
            ("SUM(SWITCH(ten,1,flag,\"5\"))", 5.0),
            ("COUNT(SWITCH(ten,10,off,TRUE),SWITCH(ten,1,off,TRUE))", 1.0),
            ("SUM(IF(flag,{TRUE,TRUE}),1)", 1.0),
            ("COUNT(CHOOSE(1,{TRUE,TRUE},TRUE))", 0.0),
            ("COUNT(LET(x,{TRUE,TRUE},x),TRUE)", 1.0),
            ("SUM(LAMBDA(x,x)({TRUE,TRUE}),ten)", 10.0),
            ("SUM(LET(x,flag,x))", 0.0),
            ("SUM(LET(x,TRUE,x))", 1.0),
            ("SUM(LET(x,flag,x+0))", 1.0),
            ("COUNT(LET(x,five,x),LET(x,five,x+0))", 1.0),
            ("SUM(LAMBDA(x,x)(five),LAMBDA(x,x)(\"5\"))", 5.0),
            ("COUNT(LAMBDA(x,x)(flag))", 0.0),
            ("AVERAGE(LET(x,flag,x),ten)", 10.0),
            ("AVERAGE(LAMBDA(x,x)(TRUE),ten)", 5.5),
            ("MIN(LET(x,off,x),ten)", 10.0),
            ("MIN(LET(x,FALSE,x),ten)", 0.0),
            ("SUM(LET(x,flag,LAMBDA(x,x)(TRUE)))", 1.0),
            ("SUM(LET(x,TRUE,LAMBDA(x,x)(flag)))", 0.0),
            (
                "SUM(LET(x,five,LET(x,\"5\",x)),LET(x,\"5\",LET(x,five,x)))",
                5.0,
            ),
            ("LET(x,TRUE,y,LAMBDA(x,x)(flag),SUM(x,y))", 1.0),
            ("SUM(LET(x,flag,LAMBDA(y,LET(z,y,z))(x)))", 0.0),
            ("SUM(LET(x,five,LAMBDA(y,LET(z,y+0,z))(x)))", 5.0),
            ("SUM(LAMBDA(x,LAMBDA(y,x))(flag)(TRUE))", 0.0),
            ("SUM(LAMBDA(x,LAMBDA(y,y))(flag)(TRUE))", 1.0),
            ("SUM(LAMBDA(x,LAMBDA(x,x))(TRUE)(five))", 0.0),
            ("SUM(LAMBDA(x,LAMBDA(x,x))(five)(\"5\"))", 5.0),
            (
                "COUNT(LET(x,flag,LAMBDA(y,x)(TRUE)),LET(x,TRUE,LAMBDA(y,x)(flag)))",
                1.0,
            ),
            ("LET(y,IF(flag,off),COUNT(y,1))", 1.0),
            ("LET(y,IF(off,flag),COUNT(y,1))", 2.0),
            ("AND(IF(flag,off),TRUE)", 0.0),
            ("OR(LET(x,flag,x),FALSE)", 1.0),
            ("AND(LAMBDA(x,x)(five),TRUE)", 1.0),
            ("SUM(AND(LET(x,flag,x)),OR(LET(x,off,x)))", 1.0),
        ] {
            let got = eval(formula, &ctx);
            let number = got.as_ref().ok().and_then(Value::as_number);
            assert_eq!(number, Some(want), "{formula}: {got:?}");
        }
    }

    // Excel's IF, CHOOSE, IFS and SWITCH pages: each gives the value it chose,
    // and the SUM page counts a logical value typed into the list: the TRUE
    // chosen beside a reference is 1, so the sums are 2, by hand. A reference
    // chosen is left out: 1 (roadmap E-CHOSEN-RESULT-TYPED)
    #[test]
    fn a_typed_result_chosen_beside_a_reference_is_typed() {
        let mut ctx = EvalContext::new();
        ctx.scalars.insert("flag".to_string(), Value::Boolean(true));
        for (formula, expected) in [
            ("SUM(IF(TRUE, TRUE, flag), 1)", 2.0),
            // function names in any case, as the parser takes them
            ("SUM(if(TRUE, TRUE, flag), 1)", 2.0),
            ("SUM(if(FALSE, TRUE, flag), 1)", 1.0),
            ("SUM(choose(1, TRUE, flag), 1)", 2.0),
            ("SUM(switch(1, 1, TRUE, flag), 1)", 2.0),
            ("SUM(ifs(TRUE, TRUE, TRUE, flag), 1)", 2.0),
            ("SUM(let(x, TRUE, x), 1)", 2.0),
            ("SUM(lambda(y, y)(flag), 1)", 1.0),
            ("SUM(lambda(y, y)(TRUE), 1)", 2.0),
            ("SUM(Index({TRUE}, 1), 1)", 1.0),
            ("SUM(CHOOSE(1, TRUE, flag), 1)", 2.0),
            ("SUM(IFS(TRUE, TRUE, TRUE, flag), 1)", 2.0),
            ("SUM(SWITCH(1, 1, TRUE, flag), 1)", 2.0),
            ("SUM(SWITCH(3, 1, flag, TRUE), 1)", 2.0),
            ("SUM(IF(FALSE, TRUE, flag), 1)", 1.0),
            ("SUM(IF(TRUE, flag, TRUE), 1)", 1.0),
            ("SUM(CHOOSE(2, TRUE, flag), 1)", 1.0),
            ("SUM(IFS(FALSE, TRUE, TRUE, flag), 1)", 1.0),
            ("SUM(SWITCH(2, 1, TRUE, 2, flag), 1)", 1.0),
            ("SUM(SWITCH(3, 1, TRUE, flag), 1)", 1.0),
            // as a LET's calculation, the result given is told too
            ("SUM(LET(x, 1, IFS(TRUE, TRUE, flag, TRUE)), 1)", 2.0),
            ("SUM(LET(x, 1, IFS(TRUE, TRUE, TRUE, flag)), 1)", 2.0),
            (
                "SUM(LET(x, 1, SWITCH(1, flag, TRUE, 1, TRUE, TRUE)), 1)",
                2.0,
            ),
            ("SUM(LET(x, 1, SWITCH(1, 2, TRUE, flag)), 1)", 1.0),
            ("SUM(LET(x, 1, SWITCH(1, 1, flag, 3, TRUE)), 1)", 1.0),
            ("SUM(SWITCH(9, 1, flag, 2, flag, TRUE), 1)", 2.0),
            ("SUM(IFS(TRUE, TRUE, FALSE, flag), 1)", 2.0),
            // a one-element array is read as the scalar it stands for
            ("SUM(IFS({TRUE}, flag, TRUE, TRUE), 1)", 1.0),
            ("SUM(SWITCH(1, {1}, flag, TRUE), 1)", 1.0),
            // no else: the FALSE it gives is typed in, 0: (0 + 3) / 2
            ("AVERAGE(IF(FALSE, flag), 3)", 1.5),
            // (1 until 2027-01-02, as the row of IFS in a LET above: Forge's
            // own figure, where the same IF and IFS without a LET give 2)
            ("SUM(LET(c, TRUE, IF(c, TRUE, flag)), 1)", 2.0),
        ] {
            let got = eval(formula, &ctx);
            assert!(
                matches!(got, Ok(Value::Number(n)) if (n - expected).abs() < 1e-9),
                "{formula}: {got:?}, expected {expected}"
            );
        }
    }

    // Blind cases (ADR-090) from a fresh agent, written from Excel's pages
    // and hand derivations alone; `None` is an error. Its COUNT("5", 1) and
    // COUNT(TRUE, 1) of 2 are Excel's COUNT page, as Forge reads them.
    #[test]
    fn blind_cases_of_typed_arguments() {
        let mut ctx = EvalContext::new();
        ctx.scalars.insert("flag".to_string(), Value::Boolean(true));
        let cases: &[(&str, Option<f64>)] = &[
            ("SUM(\"\")", None),
            ("SUM(\"-2\", 1)", Some(-1.0)),
            ("SUM(\"1e2\", 1)", Some(101.0)),
            ("SUM(\" 5 \", 1)", Some(6.0)),
            ("SUM(FALSE)", Some(0.0)),
            ("SUM(SUM(\"abc\"), 1)", None),
            ("AVERAGE(\"abc\", 1)", None),
            ("AVERAGE(\"4\", 2)", Some(3.0)),
            ("AVERAGE(TRUE, 3)", Some(2.0)),
            ("MAX(\"7\", 1)", Some(7.0)),
            ("MAX(-1, \"-5\")", Some(-1.0)),
            ("MAX(TRUE, 0)", Some(1.0)),
            ("MIN(\"abc\", 1)", None),
            ("MIN(\"-3\", 1)", Some(-3.0)),
            ("PRODUCT(\"3\", 2)", Some(6.0)),
            ("PRODUCT(\"0\", 5)", Some(0.0)),
            ("MEDIAN(\"abc\", 1)", None),
            ("MEDIAN(\"1\", \"3\", 2)", Some(2.0)),
            ("STDEV(\"abc\", 1, 2)", None),
            ("STDEV(\"1\", 3)", Some(std::f64::consts::SQRT_2)),
            ("COUNT(\"5\", 1)", Some(2.0)),
            ("COUNT(TRUE, 1)", Some(2.0)),
            ("NPV(0.1, \"abc\", 110)", Some(100.0)),
            ("VARIANCE_STATUS(100, 100)", Some(0.0)),
            ("VARIANCE_STATUS(110, 100)", Some(1.0)),
            ("VARIANCE_STATUS(90, 100)", Some(-1.0)),
            ("VARIANCE_STATUS(105, 100, 0.1)", Some(0.0)),
            ("VARIANCE_STATUS(115, 100, 0.1)", Some(1.0)),
            ("VARIANCE_STATUS(85, 100, 0.1)", Some(-1.0)),
            ("VARIANCE_STATUS(100.0001, 100, 0)", Some(1.0)),
            ("VARIANCE_STATUS(100, 100, 0)", Some(0.0)),
            ("VARIANCE_STATUS(90, 100, \"cost\")", Some(1.0)),
            ("VARIANCE_STATUS(110, 100, \"cost\")", Some(-1.0)),
            ("VARIANCE_STATUS(110, 100, \"COST\")", Some(-1.0)),
            ("VARIANCE_STATUS(100.5, 100, \"cost\")", Some(0.0)),
            ("VARIANCE_STATUS(-90, -100)", Some(1.0)),
            ("VARIANCE_STATUS(-110, -100)", Some(-1.0)),
            ("VARIANCE_STATUS(5, 0)", Some(1.0)),
            ("VARIANCE_STATUS(-5, 0)", Some(-1.0)),
            ("VARIANCE_STATUS(0, 0)", Some(0.0)),
            ("VARIANCE_STATUS(110, 100, TRUE)", Some(0.0)),
            ("VARIANCE_STATUS(100.5, 100, FALSE)", Some(1.0)),
            ("VARIANCE_STATUS(160, 100, \"0.5\")", Some(1.0)),
            ("VARIANCE_STATUS(140, 100, \"0.5\")", Some(0.0)),
            ("VARIANCE_STATUS(110, 100, \"costs\")", None),
            ("VARIANCE_STATUS(110, 100, \"\")", None),
            ("VARIANCE_STATUS(SUM(60, 50), 100)", Some(1.0)),
            ("SUM(IF(FALSE, 1), 1)", Some(1.0)),
            ("SUM(IF(TRUE, \"5\"), 1)", Some(6.0)),
            ("SUM(IF(TRUE, \"abc\"), 1)", None),
            ("SUM(IF(TRUE, IF(TRUE, TRUE)), 1)", Some(2.0)),
            ("SUM(IF(TRUE, CHOOSE(1, flag)), 1)", Some(1.0)),
            ("SUM(IFS(FALSE, 0, TRUE, TRUE), 1)", Some(2.0)),
            ("SUM(IFS(TRUE, flag), 1)", Some(1.0)),
            ("SUM(IFS(FALSE, flag, TRUE, TRUE), 1)", Some(2.0)),
            ("SUM(IFS(FALSE, 1), 1)", None),
            ("SUM(CHOOSE(2, flag, TRUE), 1)", Some(2.0)),
            ("SUM(CHOOSE(1, flag, TRUE), 1)", Some(1.0)),
            ("SUM(CHOOSE(3, flag, TRUE), 1)", None),
            ("SUM(CHOOSE(0, flag, TRUE), 1)", None),
            ("SUM(SWITCH(2, 1, flag, TRUE), 1)", Some(2.0)),
            ("SUM(SWITCH(2, 1, TRUE, flag), 1)", Some(1.0)),
            ("SUM(SWITCH(1, 1, flag, TRUE), 1)", Some(1.0)),
            ("SUM(SWITCH(3, 1, TRUE, 2, TRUE), 1)", None),
            ("MAX(IF(TRUE, TRUE), 0)", Some(1.0)),
            ("AVERAGE(IF(TRUE, TRUE), 3)", Some(2.0)),
        ];
        for (formula, expected) in cases {
            let got = eval(formula, &ctx);
            let ok = expected.map_or_else(
                || got.is_err(),
                |e| matches!(&got, Ok(Value::Number(n)) if (n - e).abs() < 1e-9),
            );
            assert!(ok, "{formula}: {got:?}, expected {expected:?}");
        }
    }

    // E-CHOSEN-RESULT-READ-TWICE: a condition, index or match value that
    // differs on a second read (RAND) must not decide the type. By Excel's IF,
    // IFS, CHOOSE and SWITCH pages the choice is made once and the chosen
    // value handed on, so a TRUE typed in is counted whichever way the draw
    // fell: x is TRUE (typed, SUM(x, 0) is 1) or the FALSE of a cell (IF(x..)
    // gives 1). Derived by hand; no engine can run it (RAND differs in each).
    #[test]
    fn a_volatile_choice_is_read_once_and_types_the_value_by_it() {
        let ctx = table(&[("f", vec![Value::Boolean(false)])]);
        for formula in [
            "LET(x, IF(RAND() < 0.5, TRUE, INDEX(t.f, 1)), IF(x, SUM(x, 0), 1))",
            "LET(x, IFS(RAND() < 0.5, TRUE, TRUE, INDEX(t.f, 1)), IF(x, SUM(x, 0), 1))",
            "LET(x, CHOOSE(1 + INT(RAND() * 2), TRUE, INDEX(t.f, 1)), IF(x, SUM(x, 0), 1))",
            "LET(x, SWITCH(1, 1 + INT(RAND() * 2), TRUE, 1, INDEX(t.f, 1)), IF(x, SUM(x, 0), 1))",
            "LAMBDA(v, IF(v, SUM(v, 0), 1))(IF(RAND() < 0.5, TRUE, INDEX(t.f, 1)))",
        ] {
            for _ in 0..200 {
                let got = eval(formula, &ctx);
                assert!(
                    matches!(&got, Ok(Value::Number(n)) if n.to_bits() == 1.0_f64.to_bits()),
                    "{formula}: {got:?}"
                );
            }
        }
    }

    // Blind cases of a fresh agent (ADR-090): a typed logical value counts in
    // SUM's list, a reference to one is left out (Excel's SUM page). t.f[1]
    // is a cell holding TRUE, the agent's A3.
    #[test]
    fn a_chosen_logical_is_typed_or_a_reference_by_its_branch() {
        let ctx = table(&[("f", vec![Value::Boolean(true)])]);
        let a3 = "INDEX(t.f, 1)";
        for (formula, expected) in [
            ("SUM(TRUE, 1)".to_string(), 2.0),
            (format!("SUM({a3}, 1)"), 1.0),
            (format!("SUM({a3} * 1, 1)"), 2.0),
            (format!("SUM(IF(1=1, TRUE, {a3}), 1)"), 2.0),
            (format!("SUM(IF(1=2, TRUE, {a3}), 1)"), 1.0),
            (format!("SUM(IF({a3}, {a3}, 0), 1)"), 1.0),
            (format!("SUM(IF(1=1, {a3} * 1, {a3}), 1)"), 2.0),
            (format!("LET(x, IF(1=1, TRUE, {a3}), SUM(x, 1))"), 2.0),
            (format!("LET(x, IF(1=2, TRUE, {a3}), SUM(x, 1))"), 1.0),
            (format!("SUM(CHOOSE(1, TRUE, {a3}), 1)"), 2.0),
            (format!("SUM(CHOOSE(2, TRUE, {a3}), 1)"), 1.0),
            (format!("SUM(IFS(1=1, TRUE, 1=1, {a3}), 1)"), 2.0),
            (format!("SUM(IFS(1=2, TRUE, 1=1, {a3}), 1)"), 1.0),
            (format!("SUM(SWITCH(1, 1, TRUE, 2, {a3}), 1)"), 2.0),
            (format!("SUM(SWITCH(2, 1, TRUE, 2, {a3}), 1)"), 1.0),
            (format!("SUM(SWITCH(3, 1, TRUE, {a3}), 1)"), 1.0),
            (format!("LET(x, CHOOSE(2, TRUE, {a3}), SUM(x, 1))"), 1.0),
        ] {
            let got = eval(&formula, &ctx);
            assert!(
                matches!(&got, Ok(Value::Number(n)) if n.to_bits() == f64::to_bits(expected)),
                "{formula}: {got:?}, expected {expected}"
            );
        }
    }

    #[test]
    fn a_choice_that_cannot_be_told_is_none() {
        let ctx = EvalContext::new();
        let parsed = |formula: &str| {
            let tokens = crate::core::array_calculator::tokenizer::tokenize(formula);
            let ast = crate::core::array_calculator::parser::parse(tokens.unwrap_or_default());
            ast.unwrap_or(Expr::Number(0.0))
        };
        // Evaluate a call, then ask which argument it gave: the number of
        // arguments (0 or 1), or None where that cannot be told
        let gives = |formula: &str, earlier: bool| {
            let call = parsed(formula);
            let args = match &call {
                Expr::FunctionCall { args, .. } => args.as_slice(),
                _ => &[],
            };
            if earlier {
                // a record of an earlier evaluation of the same call
                record_given(args, Some(0));
            }
            let _ = evaluate(&call, &ctx);
            chosen(args).map(|given| given.len())
        };
        // A call that gave no single argument (an error, an array) leaves
        // no record, and a record of an earlier evaluation is forgotten:
        // an array condition and IFS with no true condition clear it
        assert_eq!(gives("IF({1;2}, 1, 2)", true), None);
        assert_eq!(gives("IFS(FALSE, 1)", true), None);
        assert_eq!(gives("1", false), None);
        assert_eq!(gives("ABS(1)", false), None);
        // what it gives: one argument, or none for IF with no else
        assert_eq!(gives("IF(FALSE, 1)", false), Some(0));
        assert_eq!(gives("IF(FALSE, 1, 2)", false), Some(1));
        assert_eq!(gives("CHOOSE(2, 7, 8)", false), Some(1));
        assert_eq!(gives("IFS(FALSE, 1, TRUE, 2)", false), Some(1));
        assert_eq!(gives("SWITCH(1, 2, 3, 4)", false), Some(1));
        assert_eq!(gives("SWITCH(2, 2, 3, 4)", false), Some(1));
        // the place of what it gave, as LET reads it for ISFORMULA
        let args = [Expr::Boolean(true), Expr::Number(1.0), Expr::Number(2.0)];
        record_given(&args, Some(2));
        assert_eq!(given_by(&args), Some(2));
        record_given(&args, None);
        assert_eq!(given_by(&args), None);
        // E-LET-CHOICE-READ-TWICE-IN-ISFORMULA: a record outlived its tree;
        // every one is forgotten as a formula's evaluation starts
        record_given(&args, Some(1));
        forget_every_choice();
        assert!(chosen(&args).is_none());
        assert_eq!(given_by(&args), None);
        record_given(&args, Some(1));
        let _ = super::super::evaluate_cell(&Expr::Number(1.0), "=1", &EvalContext::new());
        assert!(chosen(&args).is_none());
    }

    #[test]
    fn an_array_argument_is_no_value_list() {
        // LARGE's first argument is an array: a typed TRUE gives it no
        // number (Excel #NUM!), where a value list would read it as 1
        assert!(eval("LARGE(TRUE, 1)", &EvalContext::new()).is_err());
    }

    #[test]
    fn what_is_typed_and_what_it_stands_for() {
        let ctx = EvalContext::new();
        let name = Expr::Reference(Reference::Scalar("x".to_string()));
        assert!(!is_typed(&name, &ctx));
        assert!(is_typed(&Expr::Boolean(true), &ctx));
        let call = |name: &str| Expr::FunctionCall {
            name: name.to_string(),
            args: vec![],
        };
        assert!(is_typed(&call("IF"), &ctx));
        assert!(is_typed(&call("ABS"), &ctx));
        assert!(is_typed(&call("LET"), &ctx));
        for reference in ["INDEX", "OFFSET", "INDIRECT", "XLOOKUP"] {
            assert!(!is_typed(&call(reference), &ctx), "{reference}");
        }
        assert!(!is_typed(
            &Expr::Range {
                start: Box::new(name.clone()),
                end: Box::new(name.clone()),
            },
            &ctx
        ));
        // A LET whose name is no identifier (refused when evaluated) binds
        // nothing: its x is still the outer reference
        let let_of = |bound: Expr| Expr::FunctionCall {
            name: "LET".to_string(),
            args: vec![bound, Expr::Boolean(true), name.clone()],
        };
        assert!(!is_typed(&let_of(Expr::Number(1.0)), &ctx));
        assert!(is_typed(&let_of(name.clone()), &ctx));
        // A call of what is no LAMBDA written in place is typed, as any other
        // value; a LAMBDA whose parameter is no identifier binds nothing
        let called = |callable: Expr| Expr::CallResult {
            callable: Box::new(callable),
            args: vec![name.clone()],
        };
        assert!(is_typed(&called(name.clone()), &ctx));
        let abs_of_x = Expr::FunctionCall {
            name: "ABS".to_string(),
            args: vec![name.clone()],
        };
        assert!(is_typed(&called(abs_of_x), &ctx));
        assert!(is_typed(&called(call("LAMBDA")), &ctx));
        let lambda = |params: Vec<Expr>| Expr::FunctionCall {
            name: "LAMBDA".to_string(),
            args: params,
        };
        assert!(!is_typed(
            &called(lambda(vec![Expr::Number(1.0), name.clone()])),
            &ctx
        ));
        assert!(is_typed(
            &called(lambda(vec![name.clone(), Expr::Boolean(true)])),
            &ctx
        ));
        assert_eq!(typed_number(&Value::Boolean(false)), Some(0.0));
        assert_eq!(typed_number(&Value::Text("x".to_string())), None);
        assert_eq!(typed_number(&Value::Null), None);
    }
}
