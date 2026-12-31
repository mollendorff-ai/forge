//! A choice between named options (`decision:`, model format 5.7.0,
//! ADR-083): the objective, whether its mean is made highest or lowest, and
//! each option with the inputs it sets.

use super::ParsedModel;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

/// One option of a decision: what it is, and the inputs it sets, as a
/// scenario sets them. None set is the file as written.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DecisionOption {
    /// What the option is, in words
    pub description: Option<String>,
    /// The inputs it sets, by the name a scenario would use, and their values
    pub scalars: IndexMap<String, f64>,
}

/// A decision: the option whose objective has the best mean over the
/// simulation's draws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    /// The scalar whose mean the best option makes highest, or lowest
    pub objective: String,
    /// Whether the best option makes the mean lowest (`minimize:`)
    pub minimize: bool,
    /// The options, two to twenty, in the file's order
    pub options: IndexMap<String, DecisionOption>,
}

impl ParsedModel {
    /// Set input `name` to `value` for an option of the decision: as a
    /// scenario's override, but only an input with a plain value, since a
    /// choice is not knowledge (ADR-083).
    ///
    /// # Errors
    ///
    /// Returns an error if the name matches no scalar or several, names an
    /// include the model does not have, or names a scalar that is uncertain,
    /// calculated or a date.
    pub fn set_choice(&mut self, name: &str, value: f64) -> Result<(), String> {
        self.set_at_each_copy(name, |model, copy| model.set_choice_here(copy, value))
    }

    /// [`Self::set_choice`] at the place `name` names alone.
    fn set_choice_here(&mut self, name: &str, value: f64) -> Result<(), String> {
        // The words of a scenario's override, without the scenario
        let unscenario = |e: String| {
            e.replacen("Ambiguous scenario override", "Ambiguous name", 1)
                .replacen("Scenario override ", "", 1)
        };
        if let Some(done) =
            self.override_in_include(name, |model, inner| model.set_choice_here(inner, value))
        {
            return done.map_err(unscenario);
        }
        let (resolved, scalar) = self.scalar_to_override(name).map_err(unscenario)?;
        if let Some(formula) = &scalar.formula {
            let kind = if formula.trim_start_matches(['=', ' ']).starts_with("MC.") {
                "uncertain"
            } else {
                "calculated"
            };
            return Err(format!(
                "'{resolved}' is {kind} ({formula}): an option sets only an input with a plain \
                 value, since a choice is not knowledge (ADR-083)"
            ));
        }
        if scalar.is_date {
            return Err(format!(
                "'{resolved}' is a date, and an option sets a number (ADR-083)"
            ));
        }
        scalar.value = Some(value);
        Ok(())
    }

    /// The model with the option `name` of its decision chosen.
    ///
    /// # Errors
    ///
    /// Returns an error if the model has no decision or no option of that
    /// name, or an input the option sets cannot be set (see
    /// [`Self::set_choice`]) or is given two values under two names, naming
    /// the option.
    pub fn with_option(&self, name: &str) -> Result<Self, String> {
        let option = self
            .decision
            .as_ref()
            .and_then(|d| d.options.get(name))
            .ok_or_else(|| format!("The decision has no option '{name}'"))?;
        let mut chosen = self.clone();
        self.refuse_two_values(option.scalars.iter().map(|(n, v)| (n.as_str(), *v, false)))
            .and_then(|()| {
                option
                    .scalars
                    .iter()
                    .try_for_each(|(input, value)| chosen.set_choice(input, *value))
            })
            .map_err(|e| format!("Option '{name}' of the decision: {e}"))?;
        Ok(chosen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const STALL: &str = "_forge_version: \"5.7.0\"\n_includes:\n  - file: costs.yaml\n    as: costs\n\
                         stall:\n  open: 1\n  opened: 2026-06-01\n  weather:\n    value: 0.45\n    \
                         formula: \"=MC.Discrete({0.3, 0.6}, {0.5, 0.5})\"\nseason:\n  open: 1\n  \
                         profit: {formula: \"=stall.open * (30000 * stall.weather - 12000) - @costs.rent\"}\n\
                         monte_carlo:\n  iterations: 1000\n  outputs:\n    - variable: season.profit\n\
                         decision:\n  maximize: season.profit\n  options:\n    open: {}\n    \
                         closed: {scalars: {stall.open: 0, '@costs.rent': 0}}\n";

    fn stall() -> ParsedModel {
        let files = HashMap::from([(
            "costs.yaml".to_string(),
            "_forge_version: \"5.1.0\"\nrent: 2000\n".to_string(),
        )]);
        crate::parser::parse_model_text("stall.yaml", STALL, &files).unwrap()
    }

    fn value(model: &ParsedModel, name: &str) -> Option<f64> {
        model.scalars.get(name).and_then(|s| s.value)
    }

    #[test]
    fn an_option_sets_its_inputs_in_a_copy_of_the_model() {
        let model = stall();
        let closed = model.with_option("closed").unwrap();
        assert_eq!(value(&closed, "stall.open"), Some(0.0));
        let rent = closed.resolved_includes["costs"].model.scalars["rent"].value;
        assert_eq!(rent, Some(0.0));
        // The model itself is as written, and the option of none is it
        assert_eq!(value(&model, "stall.open"), Some(1.0));
        let open = model.with_option("open").unwrap();
        assert_eq!(value(&open, "stall.open"), Some(1.0));
        assert_eq!(
            model.with_option("shut").map(|_| ()),
            Err("The decision has no option 'shut'".to_string())
        );
        let mut undecided = model;
        undecided.decision = None;
        assert_eq!(
            undecided.with_option("open").map(|_| ()),
            Err("The decision has no option 'open'".to_string())
        );
    }

    #[test]
    fn an_option_sets_only_an_input_with_a_plain_value() {
        let mut model = stall();
        let cases = [
            (
                "stall.weather",
                "'stall.weather' is uncertain (=MC.Discrete({0.3, 0.6}, {0.5, 0.5})): an option \
                 sets only an input with a plain value, since a choice is not knowledge (ADR-083)",
            ),
            (
                "season.profit",
                "'season.profit' is calculated (=stall.open * (30000 * stall.weather - 12000) - \
                 @costs.rent): an option sets only an input with a plain value, since a choice \
                 is not knowledge (ADR-083)",
            ),
            (
                "stall.opened",
                "'stall.opened' is a date, and an option sets a number (ADR-083)",
            ),
            (
                "stall.wether",
                "'stall.wether' does not name a scalar in the model. Did you mean \
                 'stall.weather'?",
            ),
            (
                "open",
                "Ambiguous name 'open': matches season.open, stall.open. Use the full dotted path.",
            ),
            (
                "@rates.fx",
                "'@rates.fx': the model has no `_includes` entry with `as: rates`",
            ),
        ];
        for (name, message) in cases {
            assert_eq!(
                model.set_choice(name, 0.0),
                Err(message.to_string()),
                "{name}"
            );
        }
        assert_eq!(value(&model, "stall.weather"), Some(0.45));
        // Named through an option, the option is named too
        let decision = model.decision.as_mut().expect("the stall has a decision");
        decision.options["closed"]
            .scalars
            .insert("stall.weather".to_string(), 0.6);
        let err = model.with_option("closed").map(|_| ()).unwrap_err();
        assert!(
            err.starts_with("Option 'closed' of the decision: 'stall.weather' is uncertain"),
            "{err}"
        );
    }
}
