//! Setting a model's inputs: a scenario's override of a scalar, a date, one
//! row of an uncertain column, and the refusal to vary a date.

use super::{parse_row_input_name, row_input_name, Column, ColumnValue, ParsedModel, Variable};

/// The include aliases a name starts with (`@a.@b.rest`), and the rest
fn include_chain(name: &str) -> (Vec<String>, &str) {
    let mut chain = Vec::new();
    let mut rest = name;
    while let Some((alias, inner)) = rest.strip_prefix('@').and_then(|r| r.split_once('.')) {
        chain.push(alias.to_string());
        rest = inner;
    }
    (chain, rest)
}

/// Each chain from `model` down to an include of `file`, into `found`
fn chains_to(
    model: &ParsedModel,
    file: &std::path::Path,
    on: &mut Vec<String>,
    found: &mut Vec<Vec<String>>,
) {
    let mut aliases: Vec<&String> = model.resolved_includes.keys().collect();
    aliases.sort();
    for alias in aliases {
        let included = &model.resolved_includes[alias];
        on.push(alias.clone());
        if included.resolved_path == file {
            found.push(on.clone());
        }
        chains_to(&included.model, file, on, found);
        on.pop();
    }
}

impl ParsedModel {
    /// `set` the input `name`, and the same input at each other include that
    /// reaches its file: a file several includes reach is read at each, and
    /// is one file, so a value set in it holds wherever it is read (roadmap
    /// E-SCENARIO-MISSES-A-SHARED-INCLUDE).
    pub(super) fn set_at_each_copy(
        &mut self,
        name: &str,
        set: impl Fn(&mut Self, &str) -> Result<(), String>,
    ) -> Result<(), String> {
        let (chain, inner) = include_chain(name);
        let mut places = vec![name.to_string()];
        if let Some(file) = self.included(&chain) {
            let mut chains = self.include_chains(&file.resolved_path);
            chains.retain(|other| *other != chain);
            places.extend(chains.iter().map(|c| format!("@{}.{inner}", c.join(".@"))));
        }
        places.iter().try_for_each(|place| set(self, place))
    }

    /// An error if two names of `values` are one input (`x` and `s.x`, or a
    /// file's input through two includes) given two values: neither is the
    /// one meant. A name that is no scalar's is left to be refused as it is
    /// set.
    pub(super) fn refuse_two_values<'a>(
        &self,
        values: impl IntoIterator<Item = (&'a str, f64, bool)>,
    ) -> Result<(), String> {
        let mut given = std::collections::HashMap::new();
        for (name, value, is_date) in values {
            let (chain, inner) = include_chain(name);
            let included = self.included(&chain);
            let model = included.map_or(self, |r| &r.model);
            let Ok(full) = model.resolve_scalar_name(inner) else {
                continue;
            };
            let input = (included.map(|r| &r.resolved_path), full);
            let (first, before) = *given.entry(input).or_insert((name, value));
            if before.partial_cmp(&value) != Some(std::cmp::Ordering::Equal) {
                let shown = |value: f64| {
                    if is_date {
                        crate::core::array_calculator::evaluator::serial_date_text(value)
                    } else {
                        value.to_string()
                    }
                };
                let (before, value) = (shown(before), shown(value));
                return Err(format!(
                    "'{first}' and '{name}' are one input, given two values, {before} and \
                     {value}: keep one of them. A file included under several names is one file \
                     (two regions with values of their own are two files)"
                ));
            }
        }
        Ok(())
    }

    /// Set a scenario's values: each an input's name, its value, and whether
    /// that value is a date's day number.
    ///
    /// # Errors
    ///
    /// Returns an error if a name matches no scalar or several, names an
    /// include the model does not have, is a date given a number or the
    /// reverse, or if two names of one input are given two values.
    pub fn set_scenario_values(&mut self, values: &[(&str, f64, bool)]) -> Result<(), String> {
        self.refuse_two_values(values.iter().copied())?;
        values.iter().try_for_each(|(name, value, is_date)| {
            if *is_date {
                self.override_date(name, *value)
            } else {
                self.override_scalar(name, Some(*value), None)
            }
        })
    }

    /// An override of `@namespace.name`, made in the included file the
    /// namespace names; `None` when `name` is not an include's.
    pub(super) fn override_in_include(
        &mut self,
        name: &str,
        apply: impl FnOnce(&mut Self, &str) -> Result<(), String>,
    ) -> Option<Result<(), String>> {
        let rest = name.strip_prefix('@')?;
        Some(rest.split_once('.').map_or_else(
            || {
                Err(format!(
                    "Scenario override '{name}' needs a name after the include, as in @costs.flour"
                ))
            },
            |(namespace, inner)| {
                let resolved = self.resolved_includes.get_mut(namespace).ok_or_else(|| {
                    format!(
                        "Scenario override '{name}': the model has no `_includes` entry with `as: {namespace}`"
                    )
                })?;
                apply(&mut resolved.model, inner)
                    .map_err(|e| format!("{e} (in the file included as '{namespace}')"))
            },
        ))
    }

    /// The scalar a name stands for, with its full name
    pub(super) fn scalar_to_override(
        &mut self,
        name: &str,
    ) -> Result<(String, &mut Variable), String> {
        let resolved = self.resolve_scalar_name(name)?;
        // `resolve_scalar_name` only gives the name of a scalar there is
        let missing = format!("Scenario override '{name}' does not name a scalar in the model.");
        self.scalars
            .get_mut(&resolved)
            .map(|scalar| (resolved, scalar))
            .ok_or(missing)
    }

    /// Give a scalar a scenario's value or formula.
    ///
    /// `name` is a full dotted path, a bare name that ends exactly one grouped
    /// scalar, or `@namespace.name` for a scalar of an included file (which is
    /// then calculated with the new value, wherever the model reads it).
    ///
    /// # Errors
    ///
    /// Returns an error if the name matches no scalar, matches several, or
    /// names an include the model does not have.
    pub fn override_scalar(
        &mut self,
        name: &str,
        value: Option<f64>,
        formula: Option<&str>,
    ) -> Result<(), String> {
        self.set_at_each_copy(name, |model, copy| {
            model.override_scalar_here(copy, value, formula)
        })
    }

    /// [`Self::override_scalar`] at the place `name` names alone.
    fn override_scalar_here(
        &mut self,
        name: &str,
        value: Option<f64>,
        formula: Option<&str>,
    ) -> Result<(), String> {
        if let Some(done) = self.override_in_include(name, |model, inner| {
            model.override_scalar_here(inner, value, formula)
        }) {
            return done;
        }
        let (resolved, scalar) = self.scalar_to_override(name)?;
        if scalar.is_date && scalar.formula.is_none() && value.is_some() {
            return Err(format!(
                "'{resolved}' is a date ({}), so it is set to a date, not a number (ADR-060)",
                scalar.date_text().unwrap_or_default()
            ));
        }
        scalar.value = value;
        scalar.formula = formula.map(str::to_string);
        // A number given in place of a formula is a number; a formula is
        // calculated again, and its kind with it
        scalar.kind = super::ScalarKind::Number;
        Ok(())
    }

    /// Give an uncertain input its value for one simulated future: a scalar
    /// (as [`Self::override_scalar`]), or one row of a table column whose
    /// formula is an `MC.*` distribution, named as [`row_input_name`] writes
    /// it (`years.shock (row 2)`). The first row set turns that column from
    /// its formula into a column of numbers; every row of it is then set by
    /// the caller, which draws one value per row.
    ///
    /// # Errors
    ///
    /// Returns an error if the name matches no scalar, no table, no uncertain
    /// column of it or no row of it.
    ///
    /// A file that two includes reach is read at both, and its input is one
    /// input: setting it at one sets it at the other, so that a simulation
    /// draws it once (roadmap F-UNCERTAIN-NESTED-AND-WRAPPED).
    pub fn set_input(&mut self, name: &str, value: f64) -> Result<(), String> {
        self.set_at_each_copy(name, |model, copy| model.set_input_here(copy, value))
    }

    /// The file included by the aliases of `chain`, from this model; `None`
    /// for no aliases or one the model does not have.
    pub(crate) fn included(&self, chain: &[String]) -> Option<&super::ResolvedInclude> {
        let (last, before) = chain.split_last()?;
        before
            .iter()
            .try_fold(self, |model, alias| {
                model.resolved_includes.get(alias).map(|r| &r.model)
            })
            .and_then(|model| model.resolved_includes.get(last))
    }

    /// Each chain of include aliases by which this model reads `file`, in
    /// alias order: one, or more when several includes reach it.
    pub(crate) fn include_chains(&self, file: &std::path::Path) -> Vec<Vec<String>> {
        let mut found = Vec::new();
        chains_to(self, file, &mut Vec::new(), &mut found);
        found
    }

    /// [`Self::set_input`] at the place `name` names alone.
    fn set_input_here(&mut self, name: &str, value: f64) -> Result<(), String> {
        let Some((table, column, row)) = parse_row_input_name(name) else {
            return self.override_scalar_here(name, Some(value), None);
        };
        if let Some(rest) = table.strip_prefix('@') {
            let (namespace, table) = rest.split_once('.').unwrap_or((rest, ""));
            let resolved = self.resolved_includes.get_mut(namespace).ok_or_else(|| {
                format!("'{name}': the model has no `_includes` entry with `as: {namespace}`")
            })?;
            return resolved
                .model
                .set_input_here(&row_input_name(table, column, row), value)
                .map_err(|e| format!("{e} (in the file included as '{namespace}')"));
        }
        let t = self
            .tables
            .get_mut(table)
            .ok_or_else(|| format!("'{name}': the model has no table '{table}'"))?;
        let rows = t.row_count();
        if row >= rows {
            return Err(format!("'{name}': table '{table}' has {rows} rows"));
        }
        if t.row_formulas.shift_remove(column).is_some() {
            let metadata = t.formula_metadata.shift_remove(column).unwrap_or_default();
            t.add_column(Column::with_metadata(
                column.to_string(),
                ColumnValue::Number(vec![f64::NAN; rows]),
                metadata,
            ));
        }
        match t.columns.get_mut(column).map(|c| &mut c.values) {
            Some(ColumnValue::Number(values)) => {
                values[row] = value;
                Ok(())
            },
            _ => Err(format!(
                "'{name}': '{table}.{column}' is not an uncertain column of the model"
            )),
        }
    }

    /// Set the date input `name` to the date with day number `serial`, as a
    /// scenario does (ADR-060).
    ///
    /// # Errors
    ///
    /// Returns an error if the name matches no scalar, or a scalar that is not
    /// a date.
    pub fn override_date(&mut self, name: &str, serial: f64) -> Result<(), String> {
        self.set_at_each_copy(name, |model, copy| model.override_date_here(copy, serial))
    }

    /// [`Self::override_date`] at the place `name` names alone.
    fn override_date_here(&mut self, name: &str, serial: f64) -> Result<(), String> {
        if let Some(done) =
            self.override_in_include(name, |model, inner| model.override_date_here(inner, serial))
        {
            return done;
        }
        let (resolved, scalar) = self.scalar_to_override(name)?;
        if !scalar.is_date || scalar.formula.is_some() {
            return Err(format!(
                "'{resolved}' is not a date input, so a date cannot be given to it (ADR-060)"
            ));
        }
        scalar.value = Some(serial);
        Ok(())
    }

    /// An error if `name` is a date scalar: the commands that set an input to
    /// numbers of their own (sensitivity, goal-seek, break-even, tornado,
    /// simulate) do not vary a date (ADR-060).
    ///
    /// # Errors
    ///
    /// Returns the message, naming the scalar and the command.
    pub fn refuse_date_input(&self, name: &str, command: &str) -> Result<(), String> {
        if let Some((alias, inner)) = name.strip_prefix('@').and_then(|r| r.split_once('.')) {
            return self.resolved_includes.get(alias).map_or(Ok(()), |file| {
                file.model
                    .refuse_date_input(inner, command)
                    .map_err(|e| format!("{e} (in the file included as '{alias}')"))
            });
        }
        let found = self.scalars.get(name).or_else(|| {
            self.resolve_scalar_name(name)
                .ok()
                .and_then(|n| self.scalars.get(&n))
        });
        match found {
            Some(scalar) if scalar.is_date => Err(format!(
                "'{name}' is a date ({}), and {command} varies numbers: varying a date is not \
                 supported (ADR-060)",
                scalar.date_text().unwrap_or_default()
            )),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Column, ColumnValue, Include, Metadata, ResolvedInclude, Table, Variable};

    #[test]
    fn an_override_of_an_include_is_made_there_or_refused_with_its_name() {
        let mut inner = ParsedModel::new();
        inner
            .scalars
            .insert("a.n".into(), Variable::new("a.n".into(), Some(1.0), None));
        let mut day = Variable::new("a.d".into(), Some(46_000.0), None);
        day.is_date = true;
        inner.scalars.insert("a.d".into(), day);
        let mut model = ParsedModel::new();
        let include = Include::new("i.yaml".to_string(), "i".to_string());
        let resolved_path = std::path::PathBuf::from("i.yaml");
        model.resolved_includes.insert(
            "i".into(),
            ResolvedInclude {
                include,
                resolved_path,
                model: inner,
            },
        );
        model.override_scalar("@i.a.n", Some(5.0), None).unwrap();
        model.override_date("@i.a.d", 46_100.0).unwrap();
        let held = &model.resolved_includes["i"].model.scalars;
        assert_eq!(held["a.n"].value, Some(5.0));
        assert_eq!(held["a.d"].value, Some(46_100.0));
        let suffix = "(in the file included as 'i')";
        assert!(model
            .override_date("@i.a.n", 1.0)
            .unwrap_err()
            .ends_with(suffix));
        assert!(model
            .override_scalar("@i.a.d", Some(1.0), None)
            .unwrap_err()
            .ends_with(suffix));
        for err in [
            model.override_scalar("@i", Some(1.0), None).unwrap_err(),
            model.override_date("@i", 1.0).unwrap_err(),
        ] {
            assert!(
                err.contains("needs a name after the include, as in @costs.flour"),
                "{err}"
            );
        }
        let err = model.override_date("@x.a.d", 1.0).unwrap_err();
        assert!(err.contains("no `_includes` entry with `as: x`"), "{err}");
        assert!(model
            .override_date("ghost", 1.0)
            .unwrap_err()
            .contains("ghost"));
        // A bare name finds the date it ends
        let mut when = Variable::new("g.when".into(), Some(1.0), None);
        when.is_date = true;
        model.scalars.insert("g.when".into(), when);
        let err = model.refuse_date_input("when", "tornado").unwrap_err();
        assert!(err.contains("'when' is a date"), "{err}");
    }

    mod uncertain_rows {
        //! One row of a table column whose formula is an `MC.*` distribution is
        //! an input of its own, set for each simulated future by `set_input`.

        use super::*;

        fn model() -> ParsedModel {
            let mut table = Table::new("t".to_string());
            table.add_column(Column::new(
                "n".to_string(),
                ColumnValue::Number(vec![1.0, 2.0, 3.0]),
            ));
            table.add_row_formula("shock".to_string(), "=MC.Normal(0, 1)".to_string());
            table.formula_metadata.insert(
                "shock".to_string(),
                Metadata {
                    unit: Some("%".to_string()),
                    ..Metadata::default()
                },
            );
            table.add_column(Column::new(
                "label".to_string(),
                ColumnValue::Text(vec!["a".into(), "b".into(), "c".into()]),
            ));
            let mut model = ParsedModel::new();
            model.add_table(table);
            model.add_scalar(
                "a.x".to_string(),
                Variable::new("a.x".to_string(), Some(1.0), None),
            );
            model
        }

        #[test]
        fn a_name_is_written_and_read_back() {
            assert_eq!(row_input_name("t", "shock", 1), "t.shock (row 2)");
            assert_eq!(
                parse_row_input_name("t.shock (row 2)"),
                Some(("t", "shock", 1))
            );
            assert_eq!(
                parse_row_input_name("@ns.t.shock (row 11)"),
                Some(("@ns.t", "shock", 10))
            );
            for not_a_row in [
                "a.x",
                "f(x)",
                "t.shock (row 0)",
                "t.shock (row x)",
                "shock (row 1)",
            ] {
                assert_eq!(parse_row_input_name(not_a_row), None, "{not_a_row}");
            }
        }

        #[test]
        fn each_row_is_set_and_the_column_becomes_numbers() {
            let mut model = model();
            for (row, value) in [0.5, -0.25, 2.0].into_iter().enumerate() {
                model
                    .set_input(&row_input_name("t", "shock", row), value)
                    .unwrap();
            }
            let table = &model.tables["t"];
            assert!(!table.row_formulas.contains_key("shock"));
            let values = table.columns["shock"].values.numbers().unwrap();
            assert_eq!(values.as_ref(), [0.5, -0.25, 2.0]);
            // The column keeps its place and its unit
            let names: Vec<&str> = table.column_names().iter().map(|n| n.as_str()).collect();
            assert_eq!(names, ["n", "shock", "label"]);
            assert_eq!(table.columns["shock"].metadata.unit.as_deref(), Some("%"));
        }

        #[test]
        fn a_scalar_is_set_as_an_override() {
            let mut model = model();
            model.set_input("a.x", 7.0).unwrap();
            assert_eq!(model.scalars["a.x"].value, Some(7.0));
        }

        #[test]
        fn a_name_that_matches_nothing_is_refused() {
            let mut model = model();
            let cases = [
                ("u.shock (row 1)", "has no table 'u'"),
                ("t.shock (row 4)", "table 't' has 3 rows"),
                ("t.label (row 1)", "'t.label' is not an uncertain column"),
                (
                    "t.nothing (row 1)",
                    "'t.nothing' is not an uncertain column",
                ),
                (
                    "@rates.t.shock (row 1)",
                    "no `_includes` entry with `as: rates`",
                ),
            ];
            for (name, want) in cases {
                let err = model.set_input(name, 1.0).unwrap_err();
                assert!(err.contains(want), "{name}: {err}");
            }
        }

        #[test]
        fn a_row_of_an_included_file_is_set_there() {
            let mut model = ParsedModel::new();
            model.resolved_includes.insert(
                "rates".to_string(),
                ResolvedInclude {
                    include: Include::new("rates.yaml".to_string(), "rates".to_string()),
                    resolved_path: std::path::PathBuf::from("rates.yaml"),
                    model: self::model(),
                },
            );
            model.set_input("@rates.t.shock (row 3)", 4.0).unwrap();
            let included = &model.resolved_includes["rates"].model.tables["t"];
            let values = included.columns["shock"].values.numbers().unwrap();
            assert!(values[0].is_nan());
            assert!((values[2] - 4.0).abs() <= 0.0);
            let err = model.set_input("@rates.u.shock (row 1)", 1.0).unwrap_err();
            assert!(err.ends_with("(in the file included as 'rates')"), "{err}");
            // A table must follow the include's name
            let err = model.set_input("@rates.shock (row 1)", 1.0).unwrap_err();
            assert!(err.contains("has no table ''"), "{err}");
        }

        /// A date in an included file is refused as one in the model is
        /// (roadmap T1-VARY-INCLUDED); a number there, or an include that is
        /// not there, is not this check's to refuse.
        #[test]
        fn a_date_in_an_included_file_is_refused() {
            let mut included = self::model();
            let mut day = Variable::new("a.closing".to_string(), Some(46_000.0), None);
            day.is_date = true;
            included.scalars.insert("a.closing".to_string(), day);
            let mut model = ParsedModel::new();
            model.resolved_includes.insert(
                "deal".to_string(),
                ResolvedInclude {
                    include: Include::new("deal.yaml".to_string(), "deal".to_string()),
                    resolved_path: std::path::PathBuf::from("deal.yaml"),
                    model: included,
                },
            );
            let err = model
                .refuse_date_input("@deal.a.closing", "tornado")
                .unwrap_err();
            assert!(err.contains("'a.closing' is a date"), "{err}");
            assert!(err.ends_with("(in the file included as 'deal')"), "{err}");
            assert!(model.refuse_date_input("@deal.a.x", "tornado").is_ok());
            assert!(model
                .refuse_date_input("@other.a.closing", "tornado")
                .is_ok());
        }
    }

    mod shared_file {
        //! A file two includes reach is one file: a scenario, a date and a
        //! decision's option set its input wherever it is read (roadmap
        //! E-SCENARIO-MISSES-A-SHARED-INCLUDE). The figures are by hand.

        use crate::cli::commands::{calculate_core, compare_core, scenarios_core, validate_core};
        use crate::cli::{simulate_core, SimulateOptions};
        use std::path::{Path, PathBuf};

        const V: &str = "_forge_version: \"5.7.0\"\n";
        const COSTS: &str = "_includes:\n  - {file: rates.yaml, as: rates}\n\
                             cost: {flour: {formula: \"=10 * @rates.fx.usd\"}}\n";
        const BOTH: &str = "_includes:\n  - {file: rates.yaml, as: rates}\n  \
                            - {file: costs.yaml, as: costs}\n";
        /// 30 * usd - 10 * usd: 40 at 2, 60 at 3
        const PROFIT: &str = "r:\n  price: {formula: \"=30 * @rates.fx.usd\"}\n  \
                              profit: {formula: \"=price - @costs.cost.flour\"}\n";

        /// `rates.yaml` with this rate, `costs.yaml` that reads it, and the
        /// model that reads both
        fn write(dir: &Path, rate: &str, model: &str) -> PathBuf {
            let path = dir.join("m.yaml");
            for (file, text) in [
                (dir.join("rates.yaml"), format!("fx: {{usd: {rate}}}\n")),
                (dir.join("costs.yaml"), COSTS.to_string()),
                (path.clone(), format!("{BOTH}{model}")),
            ] {
                std::fs::write(file, format!("{V}{text}")).unwrap();
            }
            path
        }

        fn is(got: f64, by_hand: f64) {
            assert!((got - by_hand).abs() < 1e-9, "{got}, by hand {by_hand}");
        }

        #[test]
        fn a_scenario_sets_a_shared_files_input_for_each_file_that_reads_it() {
            let dir = tempfile::tempdir().unwrap();
            let scenario = "scenarios:\n  dear:\n    probability: 1\n    \
                            scalars: {\"@rates.fx.usd\": 3}\n    expect: {r.profit: 60}\n";
            let path = write(dir.path(), "2", &format!("{PROFIT}{scenario}"));
            let plain = calculate_core(&path, true, None).unwrap();
            is(plain.scalars["r.profit"].unwrap(), 40.0);
            let dear = calculate_core(&path, true, Some("dear")).unwrap();
            is(dear.scalars["r.profit"].unwrap(), 60.0);
            is(dear.scalars["@costs.cost.flour"].unwrap(), 30.0);
            let weighed = scenarios_core(&path, None, false).unwrap();
            is(weighed.scenarios[0].scalars["r.profit"], 60.0);
            let compared = compare_core(&path, &["dear".to_string()], false).unwrap();
            assert!(serde_json::to_string(&compared).unwrap().contains("60.0"));
            let checked = validate_core(&path).unwrap();
            assert_eq!(checked.expectations_checked, 1);
            assert!(
                checked.expectations_met,
                "{:?}",
                checked.expectation_differences
            );
        }

        /// Named through the file that reads it, the input is the same one
        #[test]
        fn a_shared_input_is_one_input_by_whichever_include_names_it() {
            let dir = tempfile::tempdir().unwrap();
            let scenario = "scenarios:\n  dear: {\"@costs.@rates.usd\": 3}\n";
            let path = write(dir.path(), "2", &format!("{PROFIT}{scenario}"));
            let dear = calculate_core(&path, true, Some("dear")).unwrap();
            is(dear.scalars["r.profit"].unwrap(), 60.0);
        }

        /// One file under two names in one model is one file as well, as it
        /// is to a tornado and a simulation: 30 * 3 - 10 * 3 = 60 with the
        /// rate named by either
        #[test]
        fn a_file_included_twice_by_one_model_is_one_file() {
            for name in ["a", "b"] {
                let dir = tempfile::tempdir().unwrap();
                let path = write(dir.path(), "2", "");
                let model = format!(
                    "_includes:\n  - {{file: rates.yaml, as: a}}\n  \
                     - {{file: rates.yaml, as: b}}\n\
                     r: {{profit: {{formula: \"=30 * @a.fx.usd - 10 * @b.fx.usd\"}}}}\n\
                     scenarios:\n  dear: {{\"@{name}.fx.usd\": 3}}\n"
                );
                std::fs::write(&path, format!("{V}{model}")).unwrap();
                let dear = calculate_core(&path, true, Some("dear")).unwrap();
                is(dear.scalars["r.profit"].unwrap(), 60.0);
            }
        }

        /// The model reads the rate and, through mid.yaml alone, the costs
        /// that read it too: 30 * 3 - 10 * 3 = 60
        #[test]
        fn a_shared_file_reached_through_a_third_is_changed_too() {
            let dir = tempfile::tempdir().unwrap();
            let path = write(dir.path(), "2", "");
            let mid = "_includes:\n  - {file: costs.yaml, as: costs}\n\
                       m: {flour: {formula: \"=@costs.cost.flour\"}}\n";
            std::fs::write(dir.path().join("mid.yaml"), format!("{V}{mid}")).unwrap();
            let model = "_includes:\n  - {file: mid.yaml, as: mid}\n  \
                         - {file: rates.yaml, as: rates}\n\
                         r: {profit: {formula: \"=30 * @rates.fx.usd - @mid.m.flour\"}}\n\
                         scenarios:\n  dear: {\"@rates.fx.usd\": 3}\n";
            std::fs::write(&path, format!("{V}{model}")).unwrap();
            let dear = calculate_core(&path, true, Some("dear")).unwrap();
            is(dear.scalars["r.profit"].unwrap(), 60.0);
        }

        /// The day after the shared date, less the date: 1 whatever the date
        #[test]
        fn a_shared_date_is_set_in_each_file_that_reads_it() {
            let dir = tempfile::tempdir().unwrap();
            let model = "r: {gap: {formula: \"=@costs.next.day - @rates.fx.usd\"}}\n\
                         scenarios:\n  late:\n    probability: 1\n    \
                         scalars: {\"@rates.fx.usd\": 2024-06-30}\n";
            let path = write(dir.path(), "2024-01-01", model);
            let costs = COSTS.replace(
                "cost: {flour: {formula: \"=10 * @rates.fx.usd\"}}",
                "next: {day: {formula: \"=@rates.fx.usd + 1\"}}",
            );
            std::fs::write(dir.path().join("costs.yaml"), format!("{V}{costs}")).unwrap();
            let late = calculate_core(&path, true, Some("late")).unwrap();
            is(late.scalars["r.gap"].unwrap(), 1.0);
            let weighed = scenarios_core(&path, None, false).unwrap();
            is(weighed.scenarios[0].scalars["r.gap"], 1.0);
        }

        /// A date is no value for a rate, whichever command applies it
        #[test]
        fn a_date_given_to_a_shared_number_is_refused() {
            let dir = tempfile::tempdir().unwrap();
            let scenario = "scenarios:\n  late:\n    probability: 1\n    \
                            scalars: {\"@rates.fx.usd\": 2024-06-30}\n";
            let path = write(dir.path(), "2", &format!("{PROFIT}{scenario}"));
            for err in [
                calculate_core(&path, true, Some("late")).unwrap_err(),
                scenarios_core(&path, None, false).unwrap_err(),
            ] {
                let err = err.to_string();
                assert!(err.contains("'fx.usd' is not a date input"), "{err}");
            }
        }

        /// units * (30 * usd - 4 * 10 * usd) + 13, units 1 on average:
        /// 13 - 20 = -7 at 2, 13 - 30 = -17 at 3
        #[test]
        fn a_decisions_option_sets_a_shared_files_input_for_each_file() {
            let dir = tempfile::tempdir().unwrap();
            let model = "d:\n  units: {formula: \"=MC.Uniform(0.9, 1.1)\"}\n  profit: \
                         {formula: \"=units * (30 * @rates.fx.usd - 4 * @costs.cost.flour) + 13\"}\n\
                         monte_carlo:\n  iterations: 1000\n  seed: 7\n  \
                         sampling: latin_hypercube\n  outputs:\n    - variable: d.profit\n\
                         decision:\n  maximize: d.profit\n  options:\n    now: {}\n    \
                         dear: {scalars: {\"@rates.fx.usd\": 3}}\n";
            let path = write(dir.path(), "2", model);
            let options = SimulateOptions {
                decision: true,
                ..SimulateOptions::default()
            };
            let decided = simulate_core(&path, options).unwrap().decision.unwrap();
            assert_eq!(decided.best, "now");
            assert!((decided.options[0].mean + 7.0).abs() < 0.01);
            assert!((decided.options[1].mean + 17.0).abs() < 0.01);
        }

        #[test]
        fn a_scenario_fixes_a_shared_uncertain_input_in_every_draw() {
            let dir = tempfile::tempdir().unwrap();
            let model = format!(
                "{PROFIT}scenarios:\n  dear: {{\"@rates.fx.usd\": 3}}\nmonte_carlo:\n  \
                 iterations: 100\n  seed: 1\n  outputs:\n    - variable: r.profit\n"
            );
            let path = write(dir.path(), "{formula: \"=MC.Uniform(1, 5)\"}", &model);
            let options = SimulateOptions {
                scenario: Some("dear"),
                ..SimulateOptions::default()
            };
            let result = simulate_core(&path, options).unwrap();
            let draws = &result.outputs["r.profit"].samples;
            assert_eq!(draws.len(), 100);
            for draw in draws {
                is(*draw, 60.0);
            }
        }

        /// Two names of one input: one value is no conflict, two are refused,
        /// since neither is the one meant
        #[test]
        fn one_input_given_two_values_is_refused_by_both_its_names() {
            let dir = tempfile::tempdir().unwrap();
            let with = |a: &str, b: &str, second: u8| {
                let model = format!(
                    "{PROFIT}scenarios:\n  dear:\n    probability: 1\n    \
                     scalars: {{{a}: 3, {b}: {second}}}\n\
                     s: {{x: 1}}\nmonte_carlo:\n  iterations: 100\n  outputs:\n    \
                     - variable: r.profit\ndecision:\n  maximize: r.profit\n  options:\n    \
                     now: {{}}\n    dear: {{scalars: {{{a}: 3, {b}: {second}}}}}\n"
                );
                write(dir.path(), "2", &model)
            };
            // 0 and -0 are one number, and a date is named as a date
            let zeros = format!("{PROFIT}s: {{x: 1}}\nscenarios:\n  z: {{x: 0.0, s.x: -0.0}}\n");
            let path = write(dir.path(), "2", &zeros);
            assert!(calculate_core(&path, true, Some("z")).is_ok());
            let days = format!(
                "{PROFIT}s: {{d: 2024-01-01}}\nscenarios:\n  late:\n    scalars: \
                 {{d: 2024-06-30, s.d: 2024-07-01}}\n"
            );
            let path = write(dir.path(), "2", &days);
            let err = calculate_core(&path, true, Some("late")).unwrap_err();
            let err = err.to_string();
            assert!(err.contains("2024-06-30 and 2024-07-01"), "{err}");
            let (near, far) = ("\"@rates.fx.usd\"", "\"@costs.@rates.fx.usd\"");
            let decide = SimulateOptions {
                decision: true,
                ..SimulateOptions::default()
            };
            let path = with(near, far, 3);
            let same = calculate_core(&path, true, Some("dear")).unwrap();
            is(same.scalars["r.profit"].unwrap(), 60.0);
            let decided = simulate_core(&path, decide).unwrap().decision.unwrap();
            is(decided.options[1].mean, 60.0);
            for (a, b) in [(near, far), ("s.x", "x")] {
                let path = with(a, b, 4);
                let (a, b) = (a.trim_matches('"'), b.trim_matches('"'));
                for err in [
                    calculate_core(&path, true, Some("dear")).unwrap_err(),
                    scenarios_core(&path, None, false).unwrap_err(),
                    simulate_core(&path, decide).unwrap_err(),
                ] {
                    let err = err.to_string();
                    assert!(err.contains("are one input, given two values"), "{err}");
                    assert!(err.contains(&format!("'{a}'")), "{err}");
                    assert!(err.contains(&format!("'{b}'")), "{err}");
                    assert!(err.contains('3') && err.contains('4'), "{err}");
                    assert!(err.contains("dear"), "{err}");
                }
            }
        }
    }
}
