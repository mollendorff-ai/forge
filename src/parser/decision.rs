//! A choice between named options (`decision:`, model format 5.7.0,
//! ADR-083): `maximize:` or `minimize:` a scalar's mean, and two to twenty
//! options, each with the inputs it sets in `scalars:`, as a scenario sets
//! them. The schema checks the shape first; these checks say what is wrong
//! in Forge's words for any caller that reads a section the schema has not.

use crate::error::{ForgeError, ForgeResult};
use crate::types::{Decision, DecisionOption};
use indexmap::IndexMap;
use yaml_serde::Value;

/// The fewest and the most options a decision has
const OPTIONS: std::ops::RangeInclusive<usize> = 2..=20;

/// The decision written as `value`, its options in the file's order.
///
/// # Errors
///
/// Returns an error if the objective is not named once, as `maximize:` or
/// `minimize:`, if there are not two to twenty options, or if an option's
/// name, description or inputs are not what they must be.
pub fn parse_decision(value: &Value) -> ForgeResult<Decision> {
    let bad = |why: &str| ForgeError::Parse(format!("'decision' {why} (ADR-083)"));
    let text = |key: &str| value.get(key).and_then(Value::as_str);
    let (objective, minimize) = match (text("maximize"), text("minimize")) {
        (Some(objective), None) => (objective, false),
        (None, Some(objective)) => (objective, true),
        _ => {
            return Err(bad(
                "names its objective once, as `maximize: year.profit` or `minimize: year.cost`",
            ))
        },
    };
    let Some(Value::Mapping(written)) = value.get("options") else {
        return Err(bad("has `options:`, each a name with the inputs it sets"));
    };
    let options = written
        .iter()
        .map(|(name, option)| {
            let name = name
                .as_str()
                .ok_or_else(|| bad("has an option whose name is not text"))?;
            Ok((name.to_string(), parse_option(name, option)?))
        })
        .collect::<ForgeResult<IndexMap<_, _>>>()?;
    if !OPTIONS.contains(&options.len()) {
        return Err(bad(&format!(
            "has {} options, and a decision is between two and twenty",
            options.len()
        )));
    }
    Ok(Decision {
        objective: objective.to_string(),
        minimize,
        options,
    })
}

/// The option `name`, written as `value`: its description and the inputs it
/// sets, each to a number.
fn parse_option(name: &str, value: &Value) -> ForgeResult<DecisionOption> {
    let bad = |why: String| ForgeError::Parse(format!("'decision.options.{name}' {why} (ADR-083)"));
    let description = match value.get("description") {
        None => None,
        Some(Value::String(text)) => Some(text.clone()),
        Some(_) => return Err(bad("has a description that is not text".to_string())),
    };
    let scalars = match value.get("scalars") {
        None => IndexMap::new(),
        Some(Value::Mapping(inputs)) => inputs
            .iter()
            .map(|(input, number)| {
                let input = input
                    .as_str()
                    .ok_or_else(|| bad("sets an input whose name is not text".to_string()))?;
                let number = number
                    .as_f64()
                    .ok_or_else(|| bad(format!("sets '{input}' to something not a number")))?;
                Ok((input.to_string(), number))
            })
            .collect::<ForgeResult<_>>()?,
        Some(_) => {
            return Err(bad(
                "has `scalars:` that is not a mapping of inputs to numbers".to_string(),
            ))
        },
    };
    Ok(DecisionOption {
        description,
        scalars,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(yaml: &str) -> ForgeResult<Decision> {
        parse_decision(&yaml_serde::from_str(yaml).unwrap())
    }

    /// The message of a refusal, asserted to be one
    fn refusal<T: std::fmt::Debug>(result: ForgeResult<T>) -> String {
        assert!(result.is_err(), "{result:?}");
        result.err().map(|e| e.to_string()).unwrap_or_default()
    }

    fn refused(yaml: &str) -> String {
        refusal(read(yaml))
    }

    const TWO: &str = "options:\n  open: {description: As written}\n  \
                       closed: {scalars: {stall.open: 0, '@costs.rent': 1200}}\n";

    #[test]
    fn a_decision_is_read_with_its_options_in_the_files_order() {
        let decision = read(&format!("maximize: season.profit\n{TWO}")).unwrap();
        assert_eq!(decision.objective, "season.profit");
        assert!(!decision.minimize);
        let names: Vec<&str> = decision.options.keys().map(String::as_str).collect();
        assert_eq!(names, ["open", "closed"]);
        assert_eq!(
            decision.options["open"],
            DecisionOption {
                description: Some("As written".to_string()),
                scalars: IndexMap::new(),
            }
        );
        let closed = &decision.options["closed"];
        assert_eq!(closed.description, None);
        assert_eq!(
            closed.scalars.iter().collect::<Vec<_>>(),
            [
                (&"stall.open".to_string(), &0.0),
                (&"@costs.rent".to_string(), &1200.0)
            ]
        );
        let lowest = read(&format!("minimize: season.cost\n{TWO}")).unwrap();
        assert_eq!(lowest.objective, "season.cost");
        assert!(lowest.minimize);
    }

    #[test]
    fn the_objective_is_named_once() {
        for yaml in [
            TWO.to_string(),
            format!("maximize: a\nminimize: b\n{TWO}"),
            format!("maximize: 3\n{TWO}"),
        ] {
            assert_eq!(
                refused(&yaml),
                "Parse error: 'decision' names its objective once, as `maximize: year.profit` \
                 or `minimize: year.cost` (ADR-083)",
                "{yaml}"
            );
        }
    }

    #[test]
    fn a_decision_is_between_two_and_twenty_options() {
        let say = |n: usize| {
            format!(
                "Parse error: 'decision' has {n} options, and a decision is between two and \
                 twenty (ADR-083)"
            )
        };
        assert_eq!(refused("maximize: x\noptions:\n  only: {}\n"), say(1));
        let options =
            |n: usize| (0..n).fold(String::new(), |all, i| all + &format!("  o{i}: {{}}\n"));
        let many = options(21);
        assert_eq!(refused(&format!("maximize: x\noptions:\n{many}")), say(21));
        let twenty = options(20);
        assert_eq!(
            read(&format!("maximize: x\noptions:\n{twenty}"))
                .map(|d| d.options.len())
                .ok(),
            Some(20)
        );
        assert_eq!(
            refused("maximize: x\n"),
            "Parse error: 'decision' has `options:`, each a name with the inputs it sets \
             (ADR-083)"
        );
        assert_eq!(
            refused("maximize: x\noptions: [a, b]\n"),
            "Parse error: 'decision' has `options:`, each a name with the inputs it sets \
             (ADR-083)"
        );
    }

    #[test]
    fn an_option_that_is_not_written_as_one_is_refused_by_name() {
        let cases = [
            (
                "options:\n  1: {}\n  b: {}\n",
                "Parse error: 'decision' has an option whose name is not text (ADR-083)",
            ),
            (
                "options:\n  a: {description: 3}\n  b: {}\n",
                "Parse error: 'decision.options.a' has a description that is not text (ADR-083)",
            ),
            (
                "options:\n  a: {scalars: [1]}\n  b: {}\n",
                "Parse error: 'decision.options.a' has `scalars:` that is not a mapping of \
                 inputs to numbers (ADR-083)",
            ),
            (
                "options:\n  a: {scalars: {1: 2}}\n  b: {}\n",
                "Parse error: 'decision.options.a' sets an input whose name is not text \
                 (ADR-083)",
            ),
            (
                "options:\n  a: {scalars: {stall.open: yes}}\n  b: {}\n",
                "Parse error: 'decision.options.a' sets 'stall.open' to something not a number \
                 (ADR-083)",
            ),
        ];
        for (options, message) in cases {
            assert_eq!(
                refused(&format!("maximize: x\n{options}")),
                message,
                "{options}"
            );
        }
    }

    /// A whole file, read as Forge reads it
    fn model(text: &str) -> ForgeResult<crate::types::ParsedModel> {
        crate::parser::parse_model_text("m.yaml", text, &std::collections::HashMap::new())
    }

    const STALL: &str = "_forge_version: \"5.7.0\"\nstall:\n  open: 1\n  weather:\n    \
                         value: 0.45\n    formula: \"=MC.Discrete({0.3, 0.6}, {0.5, 0.5})\"\n\
                         season:\n  profit: {formula: \"=stall.open * (30000 * stall.weather - \
                         12000)\"}\nmonte_carlo:\n  iterations: 1000\n  outputs:\n    - variable: \
                         season.profit\ndecision:\n  maximize: season.profit\n  options:\n    \
                         open: {}\n    closed: {scalars: {stall.open: 0}}\n";

    #[test]
    fn from_5_7_0_a_decision_is_read_as_one_and_not_as_a_group() {
        let m = model(STALL).unwrap();
        let decision = m.decision.as_ref().map(|d| d.objective.as_str());
        assert_eq!(decision, Some("season.profit"));
        assert!(!m.scalars.keys().any(|k| k.starts_with("decision.")));
    }

    /// `examples/realestate/realestate_flex.yaml` is of format 5.4.0 and has a
    /// group named `decision`: the year the flexible owner sells. It stays a
    /// group, and calculates as before: at plan here, and on each path
    /// against an independent calculation in simulate's
    /// `realestate_flexibility` tests.
    #[test]
    fn before_5_7_0_a_group_named_decision_is_a_group_as_it_was() {
        let path = std::path::Path::new("examples/realestate/realestate_flex.yaml");
        let m = crate::parser::parse_model(path).unwrap();
        assert!(m.decision.is_none());
        assert!(m.scalars.contains_key("decision.sale_year"));
        assert!(m.scalars.contains_key("decision.sold_early"));
        let plan = crate::cli::calculate_plan_core(path, None).unwrap();
        let sale_year = plan.scalars.get("decision.sale_year").copied().flatten();
        assert_eq!(sale_year, Some(10.0));
    }

    #[test]
    fn each_place_a_decision_is_not_one_says_what_to_do() {
        let earlier = STALL.replace("5.7.0", "5.6.0");
        let group = "_forge_version: \"5.7.0\"\ndecision:\n  sale_year: 3\n";
        let unsimulated = STALL
            .split("monte_carlo:")
            .next()
            .map(|head| format!("{head}{}", &STALL[STALL.find("decision:").unwrap_or(0)..]))
            .unwrap_or_default();
        let cases = [
            (
                earlier.as_str(),
                "'decision' is a choice between options, which model format 5.7.0 adds \
                 (ADR-083). Set `_forge_version: \"5.7.0\"` (this file says 5.6.0)",
            ),
            (
                group,
                "From model format 5.7.0 a top-level `decision:` is a choice between options, \
                 with `maximize:` or `minimize:` and `options:` (ADR-083). This file's is a \
                 group: rename it, or keep the file at an earlier format (it says 5.7.0)",
            ),
            (
                unsimulated.as_str(),
                "'decision' is chosen on the simulation's draws, so it needs a `monte_carlo:` \
                 section (ADR-083). A choice under no uncertainty is a comparison of \
                 scenarios: `forge compare`",
            ),
        ];
        for (text, message) in cases {
            let err = refusal(model(text));
            assert!(err.contains(message), "{text}\n{err}");
        }
        // From 5.7.0 a decision with one of its keys misspelt is a decision,
        // and the schema says which key it means
        let misspelt = STALL.replace("maximize:", "maximise:");
        let err = refusal(model(&misspelt));
        assert!(
            err.contains(
                "'decision.maximise': there is no key 'maximise' here. Did you mean 'maximize'?"
            ),
            "{err}"
        );
        // A decision in an included file: the decision is the main model's
        let files =
            std::collections::HashMap::from([("stall.yaml".to_string(), STALL.to_string())]);
        let main =
            "_forge_version: \"5.7.0\"\n_includes:\n  - file: stall.yaml\n    as: stall\nx: 1\n";
        let err = refusal(crate::parser::parse_model_text("m.yaml", main, &files));
        assert!(
            err.contains(
                "'stall.yaml' has a `decision:`, and a decision belongs to the model that is \
                 simulated, not to a file it includes (ADR-083)"
            ),
            "{err}"
        );
        // An option the schema does not know is refused by its key path
        let extra = STALL.replace("closed: {scalars:", "closed: {probability: 0.5, scalars:");
        let err = refusal(model(&extra));
        assert!(err.contains("decision.options.closed"), "{err}");
        assert!(err.contains("probability"), "{err}");
    }
}
