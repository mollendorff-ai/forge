//! What calculating a model works out before it evaluates anything, kept so
//! that calculating the same model again (a simulation iteration, a
//! sensitivity step) does not work it out again.
//!
//! Everything here depends only on the model's names and formulas, never on
//! its values. Parsed formulas are keyed by their text. The calculation order,
//! the dependencies of each cell and how names resolve are keyed by a
//! fingerprint of every name and formula in the model, so a model with any
//! other name or formula gets its own entry and the same results as a fresh
//! calculation.

use super::order::Cell;
use super::parser::Expr;
use crate::types::ParsedModel;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, Hash, Hasher};
use std::rc::Rc;

/// Every formula cell in calculation order, with the formula cells it reads.
pub(super) type Order = Rc<Vec<(Cell, Vec<Cell>)>>;

/// The order and resolution of one model structure.
#[derive(Debug, Default)]
pub(super) struct Structure {
    /// Every formula cell in calculation order, with the formula cells it reads
    pub order: Option<Order>,
    /// For a section (`None` for row formulas): each short name and the full
    /// name it resolves to there
    pub short_names: BySection<Rc<ShortNames>>,
    /// (formula, section, table) whose names were checked and are not ambiguous
    pub unambiguous: HashSet<(String, Option<String>, Option<String>)>,
    /// What each cell of `order` worked out, by position
    pub steps: Vec<Step>,
    /// The context's names that depend on the structure alone: each table's
    /// column numbers, and the full names of the cells with a formula
    pub context_names: Option<ContextNames>,
}

/// What is kept for each section, and for the formulas of no section (row
/// formulas): read by a section's name without making a key of it, as each
/// formula of each calculation does.
#[derive(Debug)]
pub(super) struct BySection<V> {
    none: Option<V>,
    sections: super::evaluator::NameMap<V>,
}

impl<V> Default for BySection<V> {
    fn default() -> Self {
        Self {
            none: None,
            sections: super::evaluator::NameMap::default(),
        }
    }
}

impl<V> BySection<V> {
    /// What is kept for `section`, or for no section.
    pub(super) fn get(&self, section: Option<&str>) -> Option<&V> {
        section.map_or(self.none.as_ref(), |section| self.sections.get(section))
    }

    /// Keep `value` for `section`, or for no section.
    pub(super) fn insert(&mut self, section: Option<&str>, value: V) {
        match section {
            Some(section) => {
                self.sections.insert(section.to_string(), value);
            },
            None => self.none = Some(value),
        }
    }
}

/// Each table's column numbers ([`super::evaluator::EvalContext::column_numbers`])
/// and the full names of the cells with a formula
/// ([`super::evaluator::EvalContext::formula_names`]), worked out once for a
/// structure (E-MONTE-CARLO-SPEED).
pub(super) type ContextNames = (
    Rc<super::evaluator::NameMap<super::evaluator::NameMap<usize>>>,
    Rc<HashSet<String>>,
);

/// The short names (`price` for `summary.price`) a formula of one section
/// sees, each with the full name it resolves to there.
#[derive(Debug, Default)]
pub(super) struct ShortNames {
    /// Every short name, read when a name is not in the context itself
    pub aliases: Rc<super::evaluator::Aliases>,
    /// The short names that are also a name of their own in the context (a
    /// top-level scalar `price`, read from section `summary` as
    /// `summary.price`): these are laid over the context for the formula
    pub shadowing: Vec<(String, String)>,
}

/// What one formula cell worked out, kept by its position in the order so
/// that a later calculation finds it without looking up the formula's text.
#[derive(Debug, Default, Clone)]
pub(super) struct Step {
    /// The parsed formula
    pub ast: Option<Rc<Expr>>,
    /// Whether its names were checked and are not ambiguous
    pub unambiguous: bool,
}

/// Shared by every calculation of models with the same formulas.
#[derive(Debug, Default)]
pub struct CalcPlan {
    /// Parsed formulas by text (a syntax error is kept as its message)
    asts: RefCell<HashMap<String, Result<Rc<Expr>, String>>>,
    /// Order and name resolution, by model fingerprint
    structures: RefCell<HashMap<u64, Structure>>,
    /// Plans for the included files, by namespace
    includes: RefCell<HashMap<String, Rc<Self>>>,
}

impl CalcPlan {
    /// A plan to share between calculations of models with the same formulas.
    #[must_use]
    pub fn new() -> Rc<Self> {
        Rc::new(Self::default())
    }

    /// The parsed formula (without its `=`), parsing it the first time.
    pub(super) fn ast(
        &self,
        formula: &str,
        parse: impl FnOnce() -> Result<Expr, String>,
    ) -> Result<Rc<Expr>, String> {
        if let Some(found) = self.asts.borrow().get(formula) {
            return found.clone();
        }
        let parsed = parse().map(Rc::new);
        self.asts
            .borrow_mut()
            .insert(formula.to_string(), parsed.clone());
        parsed
    }

    /// The plan for an included file.
    pub(super) fn include(&self, namespace: &str) -> Rc<Self> {
        Rc::clone(
            self.includes
                .borrow_mut()
                .entry(namespace.to_string())
                .or_default(),
        )
    }

    /// Run `f` on the structure entry of a model fingerprint.
    pub(super) fn structure<R>(&self, fingerprint: u64, f: impl FnOnce(&mut Structure) -> R) -> R {
        f(self.structures.borrow_mut().entry(fingerprint).or_default())
    }
}

/// A hash of every name and formula of a model (not its values), including
/// which scalars have a formula: what the order and name resolution depend on.
/// A table's columns are taken in their order, which its column numbers
/// depend on ([`Structure::context_names`]), and only that.
pub(super) fn fingerprint(model: &ParsedModel) -> u64 {
    // foldhash's quality hasher, of fixed seed: every name and formula of
    // the model is hashed in each calculation, each draw of a simulation
    let mut hasher = foldhash::quality::FixedState::default().build_hasher();
    for (name, var) in &model.scalars {
        name.hash(&mut hasher);
        var.formula.hash(&mut hasher);
    }
    let mut tables: Vec<&String> = model.tables.keys().collect();
    tables.sort();
    for name in tables {
        let table = &model.tables[name];
        name.hash(&mut hasher);
        // The columns in the order their numbers follow, not the order they
        // were put in the map: a draw's inputs turn uncertain columns into
        // columns of numbers in the order of a map of its own
        table.column_names().hash(&mut hasher);
        for formula in &table.row_formulas {
            formula.hash(&mut hasher);
        }
    }
    if let Some(network) = &model.network {
        network.formulas().hash(&mut hasher);
    }
    for (name, game) in &model.games {
        name.hash(&mut hasher);
        game.formulas().hash(&mut hasher);
        if let crate::games::Game::Tournament(t) = game {
            t.round.hash(&mut hasher);
        }
    }
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::super::ArrayCalculator;
    use super::CalcPlan;
    use crate::types::ParsedModel;

    fn model(text: &str) -> ParsedModel {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.yaml");
        std::fs::write(&path, text).unwrap();
        crate::parser::parse_model(&path).unwrap()
    }

    fn fresh(m: &ParsedModel) -> Result<String, String> {
        ArrayCalculator::new(m.clone())
            .calculate_all()
            .map(|r| format!("{:?} {:?}", r.scalars, r.tables))
            .map_err(|e| e.to_string())
    }

    fn planned(m: &ParsedModel, plan: &std::rc::Rc<CalcPlan>) -> Result<String, String> {
        ArrayCalculator::with_plan(m.clone(), std::rc::Rc::clone(plan))
            .calculate_all()
            .map(|r| format!("{:?} {:?}", r.scalars, r.tables))
            .map_err(|e| e.to_string())
    }

    const BASE: &str = "_forge_version: \"5.1.0\"\nt:\n  x: [1, 2, 3]\n  y: \"=x * rate\"\n  z: \"=y + t.x\"\na:\n  rate: 2\n  total:\n    formula: \"=SUM(t.z) + rate\"\nb:\n  rate: 5\n";

    /// One plan, many models: every result is what a fresh calculation
    /// gives, whether the model differs in values, in a formula, or in names.
    #[test]
    fn a_shared_plan_gives_the_results_of_a_fresh_calculation() {
        let plan = CalcPlan::new();
        let variants = [
            BASE.to_string(),
            BASE.replace("rate: 2", "rate: 7"),
            BASE.replace("=SUM(t.z) + rate", "=MAX(t.z) - rate"),
            BASE.replace("b:\n  rate: 5\n", ""),
            BASE.replace("=x * rate", "=x * a.rate"),
            BASE.to_string(),
        ];
        for text in &variants {
            let m = model(text);
            assert_eq!(planned(&m, &plan), fresh(&m), "{text}");
            assert_eq!(planned(&m, &plan), fresh(&m), "second use: {text}");
        }
        // `rate` in a table formula is ambiguous (a.rate, b.rate): the same
        // error every time, and the variant without b still calculates
        assert!(fresh(&model(BASE)).unwrap_err().contains("ambiguous"));
    }

    /// Two tables with the same names and formulas, in another order: the
    /// column numbers the plan keeps are each one's own. `x` is column A of
    /// the first and column B of the second (`n` before it), so COLUMN(x)
    /// is 1 and 2, by hand (E-MONTE-CARLO-SPEED)
    #[test]
    fn a_shared_plan_keeps_each_orders_column_numbers() {
        let plan = CalcPlan::new();
        let first = model("_forge_version: \"5.1.0\"\nt:\n  x: [5, 6]\n  n: \"=COLUMN(x)\"\n");
        let second = model("_forge_version: \"5.1.0\"\nt:\n  n: \"=COLUMN(x)\"\n  x: [5, 6]\n");
        for (m, column) in [(&first, 1.0), (&second, 2.0)] {
            let calculated = ArrayCalculator::with_plan(m.clone(), std::rc::Rc::clone(&plan))
                .calculate_all()
                .unwrap();
            assert_eq!(
                calculated.tables["t"].columns["n"].values,
                crate::types::ColumnValue::Number(vec![column, column])
            );
            assert_eq!(planned(m, &plan), fresh(m));
        }
    }

    /// Columns put in the map in another order, numbered alike: one
    /// structure, as when a draw sets two uncertain columns' rows in the
    /// order of its own map of inputs (E-MONTE-CARLO-SPEED)
    #[test]
    fn the_order_columns_are_put_in_is_not_a_new_structure() {
        use crate::types::{Column, ColumnValue, Table};
        let with = |first: &str, second: &str| {
            let mut table = Table::new("t".to_string());
            table.add_column(Column::new("x".to_string(), ColumnValue::Number(vec![1.0])));
            table.add_row_formula("a".to_string(), "=MC.Normal(0, 1)".to_string());
            table.add_row_formula("b".to_string(), "=MC.Uniform(0, 1)".to_string());
            for name in [first, second] {
                table.row_formulas.shift_remove(name);
                table.add_column(Column::new(
                    name.to_string(),
                    ColumnValue::Number(vec![0.5]),
                ));
            }
            let mut m = ParsedModel::new();
            m.add_table(table);
            m
        };
        assert_eq!(
            super::fingerprint(&with("a", "b")),
            super::fingerprint(&with("b", "a"))
        );
    }

    #[test]
    fn errors_are_the_same_with_a_plan() {
        let plan = CalcPlan::new();
        for text in [
            "_forge_version: \"5.1.0\"\na:\n  x:\n    formula: \"=y + 1\"\n  y:\n    formula: \"=x + 1\"\n",
            "_forge_version: \"5.1.0\"\na:\n  x:\n    formula: \"=nope * 2\"\n  y:\n    formula: \"=x + 1\"\n",
            "_forge_version: \"5.1.0\"\na:\n  x:\n    formula: \"=(1 + \"\n",
        ] {
            let m = model(text);
            let expected = fresh(&m);
            assert!(expected.is_err(), "{text}");
            assert_eq!(planned(&m, &plan), expected);
            assert_eq!(planned(&m, &plan), expected, "second use");
        }
    }
}
