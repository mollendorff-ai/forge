//! What each formula reads, and the order the cells are calculated in: a
//! column or a scalar after everything it reads, a cycle refused.

use super::names::ScalarName;
use super::parser::{parse, Expr, Reference};
use super::tokenizer::{tokenize, Token};
use super::{plan, ArrayCalculator};
use crate::error::ForgeResult;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// A cell with a formula: a whole table column (row formula) or a scalar.
/// Ordered by kind, then name, so iteration is deterministic.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Cell {
    Column {
        table: String,
        column: String,
    },
    Scalar(String),
    /// Columns of one table that read each other through `PREV`, calculated
    /// together row by row, in this order within a row (`recursive`)
    Columns {
        table: String,
        columns: Vec<String>,
    },
    /// A game: its payoffs worked out and its equilibria found, its results
    /// stored as scalars named under it (ADR-068)
    Game(String),
    /// The Bayesian network: its probabilities worked out and its queries
    /// answered, each posterior stored as a scalar named under it (ADR-074)
    Network,
}

impl Cell {
    pub(super) fn label(&self) -> String {
        match self {
            Self::Column { table, column } => format!("{table}.{column}"),
            Self::Scalar(name) => name.clone(),
            Self::Columns { table, columns } => format!("{table}.{}", columns.join(", ")),
            Self::Game(name) => format!("games.{name}"),
            Self::Network => crate::bayesian::written::SECTION.to_string(),
        }
    }

    /// The single cells this step calculates: itself, or each column of a
    /// group. Other cells name these as what they depend on.
    pub(super) fn members(&self) -> Vec<Self> {
        match self {
            Self::Columns { table, columns } => columns
                .iter()
                .map(|column| Self::Column {
                    table: table.clone(),
                    column: column.clone(),
                })
                .collect(),
            other => vec![other.clone()],
        }
    }
}

/// A character that can be part of a name in a formula. `@` starts a value
/// from an included file (`@rates.fx.usd_eur`); keeping it in the word means
/// such a name never matches a cell of this model, even when a group here has
/// the same name as the include.
pub(super) fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '.' || c == '@'
}

/// The names a formula reads (`revenue`, `assumptions.rate`), without the
/// contents of string literals but for the one text INDIRECT is given, which
/// names what it reads (`INDIRECT("d.k")` reads `d.k`). A name that LET or LAMBDA binds is not one
/// where it is bound: `LET(x, 2, x * 3)` reads no cell called `x`. A formula
/// that does not parse is read by its text, function names and numbers
/// included; they match no cell, so they add no dependency.
pub(super) fn formula_words(formula: &str) -> Vec<String> {
    let body = formula.trim_start_matches('=').trim();
    let Some(ast) = tokenize(body).ok().and_then(|tokens| parse(tokens).ok()) else {
        return text_words(formula);
    };
    let mut words = Vec::new();
    free_words(&ast, &mut Vec::new(), &mut words);
    words
}

fn text_words(formula: &str) -> Vec<String> {
    let stripped = strip_string_literals(formula);
    let mut words: Vec<String> = Vec::new();
    for word in stripped.split(|c: char| !is_name_char(c)) {
        if !word.is_empty() && !words.iter().any(|w| w == word) {
            words.push(word.to_string());
        }
    }
    words
}

/// The arguments of a `LET` or `LAMBDA` call that are read, each with the
/// names bound where it is read: a `LET` value sees the names before it, its
/// calculation all of them, a `LAMBDA`'s body its parameters. None for a call
/// that binds nothing, or that is not written as Excel does (the evaluator
/// then names the mistake).
pub(super) fn scoped_arguments<'a>(
    name: &str,
    args: &'a [Expr],
) -> Option<Vec<(&'a Expr, Vec<&'a str>)>> {
    let is_name = |e: &'a Expr| match e {
        Expr::Reference(Reference::Scalar(n)) => Some(n.as_str()),
        _ => None,
    };
    if name.eq_ignore_ascii_case("LET") && args.len() >= 3 && args.len() % 2 == 1 {
        let pairs = args.len() / 2;
        let names = (0..pairs)
            .map(|i| is_name(&args[2 * i]))
            .collect::<Option<Vec<_>>>()?;
        let mut read: Vec<_> = (0..pairs)
            .map(|i| (&args[2 * i + 1], names[..i].to_vec()))
            .collect();
        read.push((&args[args.len() - 1], names));
        Some(read)
    } else if let (true, Some((body, params))) =
        (name.eq_ignore_ascii_case("LAMBDA"), args.split_last())
    {
        let params = params.iter().map(is_name).collect::<Option<Vec<_>>>()?;
        Some(vec![(body, params)])
    } else {
        None
    }
}

/// The names `expr` reads, in order and once each, leaving out a name where
/// `hidden` (the names bound around it) has it
fn free_words(expr: &Expr, hidden: &mut Vec<String>, words: &mut Vec<String>) {
    match expr {
        Expr::Reference(reference) => {
            let word = match reference {
                Reference::Scalar(name) if hidden.contains(name) => return,
                Reference::Scalar(name) => name.clone(),
                Reference::TableColumn { table, column } => format!("{table}.{column}"),
            };
            if !words.contains(&word) {
                words.push(word);
            }
        },
        Expr::FunctionCall { name, args } => {
            if let (true, Some(Expr::Text(text))) =
                (name.eq_ignore_ascii_case("INDIRECT"), args.first())
            {
                if !text.is_empty() && !hidden.contains(text) && !words.contains(text) {
                    words.push(text.clone());
                }
            }
            if let Some(read) = scoped_arguments(name, args) {
                for (arg, bound) in read {
                    let depth = hidden.len();
                    hidden.extend(bound.into_iter().map(str::to_string));
                    free_words(arg, hidden, words);
                    hidden.truncate(depth);
                }
            } else {
                for arg in args {
                    free_words(arg, hidden, words);
                }
            }
        },
        Expr::CallResult { callable, args } => {
            free_words(callable, hidden, words);
            for arg in args {
                free_words(arg, hidden, words);
            }
        },
        Expr::ArrayIndex { array: a, index: b }
        | Expr::BinaryOp {
            left: a, right: b, ..
        }
        | Expr::Range { start: a, end: b } => {
            free_words(a, hidden, words);
            free_words(b, hidden, words);
        },
        Expr::UnaryOp { operand, .. } => free_words(operand, hidden, words),
        Expr::Number(_) | Expr::Text(_) | Expr::Boolean(_) | Expr::Array { .. } => {},
    }
}

/// Strip string literals from a formula before extracting references.
/// This prevents content inside quotes from being parsed as column references.
/// e.g., =LEN("Hello") should not treat "Hello" as a column reference.
pub(super) fn strip_string_literals(formula: &str) -> String {
    let mut result = String::with_capacity(formula.len());
    let mut in_string = false;
    let mut quote_char = '"';

    for c in formula.chars() {
        if !in_string && (c == '"' || c == '\'') {
            in_string = true;
            quote_char = c;
        } else if in_string && c == quote_char {
            in_string = false;
        } else if !in_string {
            result.push(c);
        }
        // Characters inside strings are skipped
    }

    result
}

/// What a formula may read that no name in it says: the tables whose
/// columns OFFSET moves across from a reference in its first argument, and
/// whether an INDIRECT builds its text (any text but one written in the call).
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Reach {
    tables: Vec<String>,
    built_text: bool,
}

impl Reach {
    /// Whether the formula reaches past its names at all
    const fn is_some(&self) -> bool {
        !self.tables.is_empty() || self.built_text
    }
}

/// The [`Reach`] of `formula`, read from its tokens
pub(super) fn reach_of(formula: &str) -> Reach {
    let tokens = tokenize(formula.trim_start_matches('=').trim()).unwrap_or_default();
    let mut reach = Reach::default();
    for (at, token) in tokens.iter().enumerate() {
        let Token::Identifier(word) = token else {
            continue;
        };
        if !matches!(tokens.get(at + 1), Some(Token::OpenParen)) {
            continue;
        }
        if word.eq_ignore_ascii_case("INDIRECT") {
            reach.built_text |= !matches!(
                (tokens.get(at + 2), tokens.get(at + 3)),
                (Some(Token::Text(_)), Some(Token::CloseParen))
            );
        } else if word.eq_ignore_ascii_case("OFFSET") {
            // The tables named in the first argument
            let mut depth = 0_usize;
            for token in &tokens[at + 2..] {
                match token {
                    Token::OpenParen => depth += 1,
                    Token::CloseParen | Token::Comma if depth == 0 => break,
                    Token::CloseParen => depth -= 1,
                    Token::Identifier(name) => {
                        if let Some((table, _)) = name.split_once('.') {
                            reach.tables.push(table.to_string());
                        }
                    },
                    _ => {},
                }
            }
        }
    }
    reach
}

impl ArrayCalculator {
    /// [`ArrayCalculator::calculation_order`] with each cell's dependencies,
    /// from the plan when a model with the same formulas was ordered before.
    pub(super) fn planned_order(&self) -> ForgeResult<plan::Order> {
        if let Some(order) = self.plan.structure(self.fingerprint, |s| s.order.clone()) {
            return Ok(order);
        }
        let order = self
            .calculation_order()?
            .into_iter()
            .map(|cell| {
                let deps = self.cell_dependencies(&cell);
                (cell, deps)
            })
            .collect::<Vec<_>>();
        let order = Rc::new(order);
        self.plan.structure(self.fingerprint, |s| {
            s.steps = vec![plan::Step::default(); order.len()];
            s.order = Some(Rc::clone(&order));
        });
        Ok(order)
    }

    /// The cells `cell` is calculated after: those it names
    /// ([`Self::cell_dependencies`]), and for a scalar the formula cells it
    /// may reach past its names ([`Self::reached_dependencies`]). Only the
    /// order reads the second kind: a cell is skipped, and an output found,
    /// by the cells it names.
    pub(super) fn order_dependencies(&self, cell: &Cell) -> Vec<Cell> {
        let mut deps = self.cell_dependencies(cell);
        if let Cell::Scalar(name) = cell {
            for dep in self.reached_dependencies(name) {
                if !deps.contains(&dep) {
                    deps.push(dep);
                }
            }
        }
        deps
    }

    /// The formula cells a scalar's OFFSET or INDIRECT may reach though its
    /// formula does not name them (E-INDIRECT-FORMULA-COLUMN): every formula
    /// column of a table OFFSET moves across, and, for an INDIRECT whose text
    /// is built, every formula column and formula scalar. Each is calculated
    /// first unless it reaches, through the names of the formulas on its
    /// way, a scalar with such a reach (this one among them): so no edge
    /// added here closes a cycle, since every way back from the cell it
    /// leads to is made of named edges. A cell left out stays where it was,
    /// and OFFSET or INDIRECT then names the order in its refusal.
    fn reached_dependencies(&self, name: &str) -> Vec<Cell> {
        let reach = self.reach_of_scalar(name);
        if !reach.is_some() {
            return Vec::new();
        }
        let columns: Vec<Cell> = self
            .model
            .tables
            .iter()
            .filter(|(table, _)| reach.built_text || reach.tables.contains(table))
            .flat_map(|(table, t)| {
                t.row_formulas.keys().map(move |column| Cell::Column {
                    table: table.clone(),
                    column: column.clone(),
                })
            })
            .collect();
        let scalars: Vec<Cell> = self
            .model
            .scalars
            .iter()
            .filter(|(other, scalar)| {
                reach.built_text && *other != name && scalar.formula.is_some()
            })
            .map(|(other, _)| Cell::Scalar(other.clone()))
            .collect();
        let back = self.reaching_a_reach(columns.iter().chain(&scalars));
        columns
            .into_iter()
            .chain(scalars)
            .filter(|cell| !back.contains(cell))
            .collect()
    }

    /// The [`Reach`] of scalar `name`'s formula
    fn reach_of_scalar(&self, name: &str) -> Reach {
        reach_of(
            self.model
                .scalars
                .get(name)
                .and_then(|scalar| scalar.formula.as_deref())
                .unwrap_or(""),
        )
    }

    /// The cells among `cells`, and every cell they name on the way, that
    /// reach through named edges a scalar whose formula reaches past its
    /// names: found in one walk, each cell's named edges read once
    fn reaching_a_reach<'a>(&self, cells: impl Iterator<Item = &'a Cell>) -> BTreeSet<Cell> {
        // Each cell reached from `cells`, with the cells it names
        let mut named: BTreeMap<Cell, Vec<Cell>> = BTreeMap::new();
        let mut stack: Vec<Cell> = cells.cloned().collect();
        while let Some(cell) = stack.pop() {
            if named.contains_key(&cell) {
                continue;
            }
            let deps = self.cell_dependencies(&cell);
            stack.extend(deps.iter().cloned());
            named.insert(cell, deps);
        }
        // From the scalars with a reach, back along the named edges
        let mut named_by: BTreeMap<&Cell, Vec<&Cell>> = BTreeMap::new();
        for (cell, deps) in &named {
            for dep in deps {
                named_by.entry(dep).or_default().push(cell);
            }
        }
        let mut back: BTreeSet<Cell> = BTreeSet::new();
        let mut stack: Vec<&Cell> = named
            .keys()
            .filter(|cell| matches!(cell, Cell::Scalar(n) if self.reach_of_scalar(n).is_some()))
            .collect();
        while let Some(cell) = stack.pop() {
            if back.insert(cell.clone()) {
                stack.extend(named_by.get(cell).into_iter().flatten());
            }
        }
        back
    }

    /// The formula cells that `cell`'s formula names. Names that are data
    /// (an input column, a scalar without a formula) need no edge and are
    /// left out.
    pub(super) fn cell_dependencies(&self, cell: &Cell) -> Vec<Cell> {
        let mut deps = Vec::new();
        match cell {
            Cell::Column { table, column } => {
                let own = &self.model.tables[table];
                let formula = &own.row_formulas[column];
                for word in formula_words(formula) {
                    if let Some(dep) = self.qualified_column(&word) {
                        deps.push(dep);
                    } else if !word.contains('.') && own.row_formulas.contains_key(&word) {
                        // A bare name is a column of this table first, as in
                        // evaluation (columns shadow scalar short names)
                        deps.push(Cell::Column {
                            table: table.clone(),
                            column: word.clone(),
                        });
                    } else if !word.contains('.') && own.columns.contains_key(&word) {
                        // An input column
                    } else if let Some(section) =
                        self.game_of(&word).or_else(|| self.network_of(&word))
                    {
                        deps.push(section);
                    } else if let ScalarName::Found(full) = self.resolve_scalar_name(&word, None) {
                        deps.push(Cell::Scalar(full));
                    }
                }
            },
            Cell::Columns { .. } => {
                let members = cell.members();
                for member in &members {
                    for dep in self.cell_dependencies(member) {
                        if !members.contains(&dep) && !deps.contains(&dep) {
                            deps.push(dep);
                        }
                    }
                }
            },
            Cell::Scalar(name) => {
                let formula = self.model.scalars[name].formula.as_deref().unwrap_or("");
                for full in self.extract_scalar_dependencies(formula, name) {
                    deps.push(Cell::Scalar(full));
                }
                for word in formula_words(formula) {
                    if let Some(dep) = self
                        .qualified_column(&word)
                        .or_else(|| self.game_of(&word))
                        .or_else(|| self.network_of(&word))
                    {
                        deps.push(dep);
                    }
                }
            },
            Cell::Game(name) => deps = self.game_dependencies(name),
            Cell::Network => deps = self.network_dependencies(),
        }
        deps
    }

    /// `table.column` where the column has a row formula
    pub(super) fn qualified_column(&self, word: &str) -> Option<Cell> {
        let (table, column) = word.split_once('.')?;
        self.model
            .tables
            .get(table)
            .filter(|t| t.row_formulas.contains_key(column))
            .map(|_| Cell::Column {
                table: table.to_string(),
                column: column.to_string(),
            })
    }

    /// Extract scalar dependencies from a formula, using the same name
    /// resolution as evaluation (`resolve_scalar_name`)
    pub(super) fn extract_scalar_dependencies(
        &self,
        formula: &str,
        scalar_name: &str,
    ) -> Vec<String> {
        let mut deps = Vec::new();

        let section = scalar_name.rsplit_once('.').map(|(section, _)| section);
        for word in formula_words(formula) {
            if let ScalarName::Found(full) = self.resolve_scalar_name(&word, section) {
                if !deps.contains(&full) {
                    deps.push(full);
                }
            }
            // Anything else is a table.column reference, a function name or a
            // literal, so no dependency edge is needed
        }

        deps
    }
}

#[cfg(test)]
mod tests {
    //! Tests that table columns and scalars are calculated in one dependency order,
    //! and that a formula scalar's stored value is never read

    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table, Variable};

    fn scalar(model: &mut ParsedModel, name: &str, value: Option<f64>, formula: Option<&str>) {
        model.add_scalar(
            name.to_string(),
            Variable::new(name.to_string(), value, formula.map(str::to_string)),
        );
    }

    fn table(name: &str, data: &[(&str, Vec<f64>)], formulas: &[(&str, &str)]) -> Table {
        let mut table = Table::new(name.to_string());
        for (column, values) in data {
            table.add_column(Column::new(
                (*column).to_string(),
                ColumnValue::Number(values.clone()),
            ));
        }
        for (column, formula) in formulas {
            table.add_row_formula((*column).to_string(), (*formula).to_string());
        }
        table
    }

    fn numbers(model: &ParsedModel, table: &str, column: &str) -> Vec<f64> {
        let values = &model.tables[table].columns[column].values;
        // The numbers of a column of numbers; a column of anything else has none
        values.numbers().map(|n| n.to_vec()).unwrap_or_default()
    }

    fn value(model: &ParsedModel, name: &str) -> f64 {
        model.scalars[name].value.unwrap()
    }

    #[test]
    fn test_column_uses_recalculated_scalar_not_stored_value() {
        // The stored 999 is stale (from the file, an import or an earlier run)
        let mut model = ParsedModel::new();
        scalar(&mut model, "assumptions.base", Some(10.0), None);
        scalar(
            &mut model,
            "assumptions.double",
            Some(999.0),
            Some("=assumptions.base * 2"),
        );
        model.add_table(table(
            "t",
            &[("x", vec![1.0, 2.0, 3.0])],
            &[("y", "=x * assumptions.double")],
        ));

        let result = ArrayCalculator::new(model).calculate_all().unwrap();
        assert_eq!(numbers(&result, "t", "y"), vec![20.0, 40.0, 60.0]);
        assert!((value(&result, "assumptions.double") - 20.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_column_uses_calculated_scalar_without_stored_value() {
        let mut model = ParsedModel::new();
        scalar(&mut model, "assumptions.base", Some(10.0), None);
        scalar(
            &mut model,
            "assumptions.double",
            None,
            Some("=assumptions.base * 2"),
        );
        model.add_table(table(
            "t",
            &[("x", vec![1.0, 2.0])],
            &[("y", "=x * double")],
        ));

        let result = ArrayCalculator::new(model).calculate_all().unwrap();
        assert_eq!(numbers(&result, "t", "y"), vec![20.0, 40.0]);
    }

    #[test]
    fn test_share_of_total_is_not_a_cycle() {
        // share reads total; total sums an input column of the same table
        let mut model = ParsedModel::new();
        model.add_table(table(
            "t",
            &[("revenue", vec![100.0, 300.0])],
            &[("share", "=revenue / summary.total")],
        ));
        scalar(&mut model, "summary.total", None, Some("=SUM(t.revenue)"));
        scalar(&mut model, "summary.top", None, Some("=MAX(t.share)"));

        let result = ArrayCalculator::new(model).calculate_all().unwrap();
        assert_eq!(numbers(&result, "t", "share"), vec![0.25, 0.75]);
        assert!((value(&result, "summary.total") - 400.0).abs() < f64::EPSILON);
        assert!((value(&result, "summary.top") - 0.75).abs() < f64::EPSILON);
    }

    #[test]
    fn test_column_in_one_table_uses_calculated_column_of_another() {
        let mut model = ParsedModel::new();
        model.add_table(table("a", &[("x", vec![1.0, 2.0])], &[("y", "=x * 10")]));
        model.add_table(table("b", &[("z", vec![3.0, 4.0])], &[("w", "=z + a.y")]));

        let result = ArrayCalculator::new(model).calculate_all().unwrap();
        assert_eq!(numbers(&result, "b", "w"), vec![13.0, 24.0]);
    }

    #[test]
    fn test_cycle_through_a_column_and_a_scalar_is_named() {
        let mut model = ParsedModel::new();
        model.add_table(table("t", &[("x", vec![1.0, 2.0])], &[("y", "=x * s.k")]));
        scalar(&mut model, "s.k", None, Some("=SUM(t.y)"));

        let err = ArrayCalculator::new(model)
            .calculate_all()
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("formulas t.y, s.k depend on each other"),
            "{err}"
        );
    }

    #[test]
    fn test_stored_value_of_a_failing_formula_is_not_used() {
        // Before, a stale stored value could stand in for a formula that was never
        // recalculated; now the formula must calculate or the model fails
        let mut model = ParsedModel::new();
        scalar(&mut model, "s.bad", Some(5.0), Some("=1 / 0"));
        scalar(&mut model, "s.uses_bad", None, Some("=s.bad + 1"));

        let err = ArrayCalculator::new(model)
            .calculate_all()
            .unwrap_err()
            .to_string();
        assert!(err.contains("s.bad: Division by zero"), "{err}");
    }

    #[test]
    fn test_order_is_the_same_on_every_run() {
        // Several independent failures: the same one is reported every time
        let build = || {
            let mut model = ParsedModel::new();
            for name in ["s.a", "s.b", "s.c", "s.d"] {
                scalar(&mut model, name, None, Some("=1 / 0"));
            }
            model
        };
        let first = ArrayCalculator::new(build())
            .calculate_all()
            .unwrap_err()
            .to_string();
        for _ in 0..20 {
            let again = ArrayCalculator::new(build())
                .calculate_all()
                .unwrap_err()
                .to_string();
            assert_eq!(first, again);
        }
    }

    // E-LET-NAME-TAKEN-FOR-A-SCALAR: the figures are Excel's LET page (a
    // name is the value it is bound to, whatever cell is called the same),
    // worked by hand; LibreOffice 26.2 gives 6 for a cell named x holding
    // LET(x, 2, x * 3)

    fn calculated(model: ParsedModel) -> ParsedModel {
        ArrayCalculator::new(model).calculate_all().unwrap()
    }

    #[test]
    fn a_let_name_is_not_the_scalar_it_is_called() {
        let mut model = ParsedModel::new();
        scalar(&mut model, "t.x", None, Some("=LET(x, 2, x * 3)"));
        assert!((value(&calculated(model), "t.x") - 6.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_lambda_parameter_is_not_the_scalar_it_is_called() {
        let mut model = ParsedModel::new();
        scalar(&mut model, "t.x", None, Some("=LAMBDA(x, x * 3)(2)"));
        assert!((value(&calculated(model), "t.x") - 6.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_lambda_parameter_is_not_the_column_it_is_called() {
        let mut model = ParsedModel::new();
        model.add_table(table(
            "t",
            &[("a", vec![1.0, 2.0])],
            &[("x", "=LAMBDA(x, x * 3)(a)")],
        ));
        assert_eq!(numbers(&calculated(model), "t", "x"), vec![3.0, 6.0]);
    }

    #[test]
    fn a_let_name_is_not_a_cycle_between_two_scalars() {
        let mut model = ParsedModel::new();
        scalar(&mut model, "t.y", None, Some("=LET(z, 2, z * 3)"));
        scalar(&mut model, "t.z", None, Some("=t.y + 1"));
        let result = calculated(model);
        assert!((value(&result, "t.y") - 6.0).abs() < f64::EPSILON);
        assert!((value(&result, "t.z") - 7.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_name_read_outside_the_let_that_binds_it_is_still_read() {
        // rate is bound inside the LET only: the rate after it is t.rate
        let mut model = ParsedModel::new();
        scalar(&mut model, "t.y", None, Some("=LET(a, 1, a) + rate"));
        scalar(&mut model, "t.rate", None, Some("=t.y"));
        let err = ArrayCalculator::new(model)
            .calculate_all()
            .unwrap_err()
            .to_string();
        assert!(err.contains("depend on each other"), "{err}");
    }

    #[test]
    fn a_let_value_sees_only_the_names_before_it() {
        // The second value reads t.b (no name b is bound before it); a is bound
        let mut model = ParsedModel::new();
        scalar(&mut model, "t.a", None, Some("=t.c + 1"));
        scalar(&mut model, "t.c", None, Some("=LET(a, 2, b, a + 1, a * b)"));
        let result = calculated(model);
        assert!((value(&result, "t.c") - 6.0).abs() < f64::EPSILON);
        assert!((value(&result, "t.a") - 7.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_let_value_reads_a_later_name_as_the_cell() {
        let mut model = ParsedModel::new();
        scalar(&mut model, "t.b", None, Some("=LET(a, b, b, 1, a + b)"));
        let err = ArrayCalculator::new(model)
            .calculate_all()
            .unwrap_err()
            .to_string();
        assert!(err.contains("t.b"), "{err}");
    }

    #[test]
    fn a_formula_that_does_not_parse_is_read_by_its_text() {
        use super::formula_words;
        assert_eq!(formula_words("=LET(x, 2"), ["LET", "x", "2"]);
        assert_eq!(formula_words("=LET(x, 2, x) + b.c"), ["b.c"]);
    }

    #[test]
    fn two_names_for_one_scalar_are_one_dependency() {
        // rate and t.rate are the same scalar, found once
        let mut model = ParsedModel::new();
        scalar(&mut model, "t.rate", Some(0.1), None);
        scalar(&mut model, "t.y", None, Some("=rate + t.rate"));
        let calculator = ArrayCalculator::new(model);
        assert_eq!(
            calculator.extract_scalar_dependencies("=rate + t.rate", "t.y"),
            ["t.rate"]
        );
    }

    #[test]
    fn a_call_that_binds_names_wrongly_binds_nothing() {
        use super::{scoped_arguments, Expr, Reference};
        let one = Expr::Number(1.0);
        assert!(scoped_arguments("LET", &[one.clone(), one.clone(), one.clone()]).is_none());
        assert!(scoped_arguments("LAMBDA", &[one.clone(), one.clone()]).is_none());
        assert!(scoped_arguments("LAMBDA", &[]).is_none());
        assert!(scoped_arguments("SUM", &[]).is_none());
        // An even number of arguments has no calculation to end on
        let name = |n: &str| Expr::Reference(Reference::Scalar(n.to_string()));
        let even = [name("a"), one.clone(), name("b"), one.clone()];
        assert!(scoped_arguments("LET", &even).is_none());
        // Two names and a calculation: the second value sees the first name
        // only, and the calculation both
        let five = [name("a"), one.clone(), name("b"), one, name("a")];
        let read = scoped_arguments("let", &five).unwrap();
        let bound: Vec<_> = read.iter().map(|(_, names)| names.clone()).collect();
        assert_eq!(bound, [vec![], vec!["a"], vec!["a", "b"]]);
    }

    /// The text INDIRECT is given is a name it reads: a formula column or
    /// scalar it names is calculated first (E-INDIRECT-FORMULA-COLUMN), and
    /// a cycle through the text is a cycle, as through any name
    #[test]
    fn indirects_text_orders_what_it_names_and_cycles_through_it_are_cycles() {
        let mut model = ParsedModel::new();
        model.add_table(table("d", &[("a", vec![1.0, 2.0])], &[("k", "=a * 2")]));
        scalar(&mut model, "s.x", None, Some("=SUM(INDIRECT(\"d.k\"))"));
        scalar(&mut model, "s.v", Some(7.0), None);
        scalar(&mut model, "s.w", None, Some("=s.v * 3"));
        scalar(
            &mut model,
            "s.y",
            None,
            Some("=INDIRECT(\"s.w\") + INDIRECT(\"\")*0"),
        );
        let result = ArrayCalculator::new(model).calculate_all();
        assert!(result.is_err(), "INDIRECT(\"\") is refused");
        let mut model = ParsedModel::new();
        model.add_table(table("d", &[("a", vec![1.0, 2.0])], &[("k", "=a * 2")]));
        scalar(&mut model, "s.x", None, Some("=SUM(INDIRECT(\"d.k\"))"));
        scalar(&mut model, "s.v", Some(7.0), None);
        scalar(&mut model, "s.w", None, Some("=s.v * 3"));
        scalar(&mut model, "s.y", None, Some("=INDIRECT(\"s.w\")"));
        // 2 x (1 + 2), and 7 x 3, by hand
        let result = ArrayCalculator::new(model).calculate_all().unwrap();
        assert!((value(&result, "s.x") - 6.0).abs() < f64::EPSILON);
        assert!((value(&result, "s.y") - 21.0).abs() < f64::EPSILON);

        for (formulas, scalars) in [
            (
                vec![("k", "=SUM(INDIRECT(\"d.m\"))"), ("m", "=k + 1")],
                vec![],
            ),
            (
                vec![],
                vec![("s.x", "=INDIRECT(\"s.y\")"), ("s.y", "=s.x + 1")],
            ),
        ] {
            let mut model = ParsedModel::new();
            model.add_table(table("d", &[("a", vec![1.0, 2.0])], &formulas));
            for (name, formula) in scalars {
                scalar(&mut model, name, None, Some(formula));
            }
            let err = ArrayCalculator::new(model).calculate_all().unwrap_err();
            assert!(
                matches!(err, crate::error::ForgeError::CircularDependency(_)),
                "{err}"
            );
        }
    }

    /// A scalar whose OFFSET moves across a table, or whose INDIRECT builds
    /// its text, is calculated after the formula cells it may reach; a cell
    /// that reaches it back, even through other names, is left where it was,
    /// so no cycle is made: there OFFSET reads only what is calculated, and
    /// refuses the rest with the order named
    #[test]
    fn a_reach_past_the_names_orders_only_what_does_not_reach_back() {
        // OFFSET(d.a, 0, 2) is d.k, 2 x (1 + 2) = 6 by hand; d.m reaches the
        // scalar through s.mid, so it is not ordered before it, and no cycle
        // is reported
        let mut model = ParsedModel::new();
        model.add_table(table(
            "d",
            &[("a", vec![1.0, 2.0]), ("b", vec![10.0, 20.0])],
            &[("k", "=a * 2"), ("m", "=a + s.mid")],
        ));
        scalar(&mut model, "s.x", None, Some("=SUM(OFFSET(d.a, 0, 2))"));
        scalar(&mut model, "s.mid", None, Some("=s.x + 1"));
        scalar(
            &mut model,
            "s.y",
            None,
            Some("=SUM(INDIRECT(\"d.\" & \"k\"))"),
        );
        let result = ArrayCalculator::new(model).calculate_all().unwrap();
        assert!((value(&result, "s.x") - 6.0).abs() < f64::EPSILON);
        assert!((value(&result, "s.y") - 6.0).abs() < f64::EPSILON);
        assert_eq!(numbers(&result, "d", "m"), vec![8.0, 9.0]);

        // OFFSET onto d.m, which reads the scalar back: a circular reference
        // in Excel, refused here with the order named, never read as empty
        let mut model = ParsedModel::new();
        model.add_table(table("d", &[("a", vec![1.0, 2.0])], &[("m", "=a + s.mid")]));
        scalar(&mut model, "s.x", None, Some("=SUM(OFFSET(d.a, 0, 1))"));
        scalar(&mut model, "s.mid", None, Some("=s.x + 1"));
        let err = ArrayCalculator::new(model).calculate_all().unwrap_err();
        assert!(err.to_string().contains("which is not calculated"), "{err}");

        // A built text reaches a formula scalar too: s.w is 21
        let mut model = ParsedModel::new();
        scalar(&mut model, "s.v", Some(7.0), None);
        scalar(&mut model, "s.w", None, Some("=s.v * 3"));
        scalar(&mut model, "s.x", None, Some("=INDIRECT(\"s.\" & \"w\")"));
        let result = ArrayCalculator::new(model).calculate_all().unwrap();
        assert!((value(&result, "s.x") - 21.0).abs() < f64::EPSILON);
    }

    /// What a formula's tokens say it reaches past its names
    #[test]
    fn the_reach_of_a_formula() {
        use super::{reach_of, Reach};
        let tables = |names: &[&str]| Reach {
            tables: names.iter().map(ToString::to_string).collect(),
            built_text: false,
        };
        assert_eq!(reach_of("=OFFSET(INDEX(d.a, 1), 0, e.b)"), tables(&["d"]));
        assert_eq!(reach_of("=OFFSET(d.a)"), tables(&["d"]));
        // A call inside the first argument has commas of its own: both of
        // IF's tables are in it, and the table after the argument is not
        assert_eq!(
            reach_of("=OFFSET(IF(x, d.a, e.b), 0, f.c)"),
            tables(&["d", "e"])
        );
        assert_eq!(reach_of("=OFFSET(a * 2, 0, 0)"), tables(&[]));
        assert_eq!(reach_of("=OFFSET + INDIRECT"), tables(&[]));
        assert_eq!(reach_of("=INDIRECT(\"d.k\")"), tables(&[]));
        assert_eq!(reach_of("=\"unclosed"), tables(&[]));
        for built in [
            "=INDIRECT(x)",
            "=INDIRECT(\"d.\" & \"k\")",
            "=INDIRECT(\"d.k\"",
        ] {
            assert!(reach_of(built).built_text, "{built}");
        }
    }

    /// The cells a scalar may reach only order it: a failing column it does
    /// not read does not stop it
    #[test]
    fn a_reach_does_not_skip_a_scalar() {
        // d.k fails in its first row (1 / 0); s.x reads only d.a: 1 + 2
        let mut model = ParsedModel::new();
        model.add_table(table(
            "d",
            &[("a", vec![1.0, 2.0])],
            &[("k", "=1 / (a - 1)")],
        ));
        scalar(&mut model, "s.x", None, Some("=SUM(OFFSET(d.a, 0, 0))"));
        let x = ArrayCalculator::new(model).calculate_scalar("s.x");
        assert!(x.is_ok_and(|x| (x - 3.0).abs() < f64::EPSILON));
    }

    /// A built INDIRECT leaves the outputs nothing names as they are: the
    /// cells `forge insights` checks when the model names none
    #[test]
    fn a_reach_hides_no_output() {
        // s.profit is read by nothing, s.lookup's built text may reach it
        let mut model = ParsedModel::new();
        scalar(&mut model, "s.rev", Some(10.0), None);
        scalar(&mut model, "s.cost", Some(4.0), None);
        scalar(&mut model, "s.profit", None, Some("=s.rev - s.cost"));
        scalar(
            &mut model,
            "s.lookup",
            None,
            Some("=INDIRECT(\"s.\" & \"rev\")"),
        );
        let mut ends = ArrayCalculator::new(model).graph_ends();
        ends.sort();
        assert_eq!(ends, ["s.lookup", "s.profit"]);
    }

    /// A name LET binds, written as INDIRECT's text, is no cell's name: no
    /// cycle through `s.x`, whose short name it also is
    #[test]
    fn indirects_text_bound_by_let_names_no_cell() {
        let mut model = ParsedModel::new();
        scalar(&mut model, "s.x", None, Some("=LET(x, 2, x + 1)"));
        scalar(
            &mut model,
            "s.y",
            None,
            Some("=LET(x, 2, ISERROR(INDIRECT(\"x\")) + x)"),
        );
        let calculator = ArrayCalculator::new(model);
        assert_eq!(
            calculator.cell_dependencies(&super::Cell::Scalar("s.y".into())),
            []
        );
    }

    /// What a scalar's reach orders it after: the formula columns of the
    /// table its OFFSET moves across, not other scalars; and for a built
    /// INDIRECT the formula cells, not the data
    #[test]
    fn a_reach_orders_after_formula_cells_only() {
        use super::Cell;
        let mut model = ParsedModel::new();
        model.add_table(table("d", &[("a", vec![1.0])], &[("k", "=a * 2")]));
        scalar(&mut model, "s.v", Some(7.0), None);
        scalar(&mut model, "s.y", None, Some("=1 + 1"));
        scalar(&mut model, "s.x", None, Some("=SUM(OFFSET(d.a, 0, 1))"));
        scalar(&mut model, "s.z", None, Some("=INDIRECT(\"s.\" & \"v\")"));
        let calculator = ArrayCalculator::new(model);
        let k = Cell::Column {
            table: "d".into(),
            column: "k".into(),
        };
        assert_eq!(
            calculator.order_dependencies(&Cell::Scalar("s.x".into())),
            std::slice::from_ref(&k)
        );
        assert_eq!(
            calculator.order_dependencies(&Cell::Scalar("s.z".into())),
            [k, Cell::Scalar("s.y".into())]
        );
    }

    /// Two ways back to a scalar with a reach (a diamond: s.top reads s.m1
    /// and s.m2, each reading s.x) leave every cell on them out of its
    /// order, and the model calculates: s.x is 7 x 3 = 21, s.top (21 + 1) +
    /// (21 + 2) = 45, by hand
    #[test]
    fn two_ways_back_to_a_reach_leave_both_out() {
        use super::Cell;
        let mut model = ParsedModel::new();
        scalar(&mut model, "s.v", Some(7.0), None);
        scalar(&mut model, "s.w", None, Some("=s.v * 3"));
        scalar(&mut model, "s.x", None, Some("=INDIRECT(\"s.\" & \"w\")"));
        scalar(&mut model, "s.m1", None, Some("=s.x + 1"));
        scalar(&mut model, "s.m2", None, Some("=s.x + 2"));
        scalar(&mut model, "s.top", None, Some("=s.m1 + s.m2"));
        let calculator = ArrayCalculator::new(model.clone());
        assert_eq!(
            calculator.order_dependencies(&Cell::Scalar("s.x".into())),
            [Cell::Scalar("s.w".into())]
        );
        let result = ArrayCalculator::new(model).calculate_all().unwrap();
        assert!((value(&result, "s.top") - 45.0).abs() < f64::EPSILON);
    }
}
