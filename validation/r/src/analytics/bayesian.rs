//! The Bayesian network runner: `forge bayesian` against R's bnlearn.

use serde_json::{json, Value as Json};
use std::fmt::Write;

use super::{
    error, forge_json_with, r_results, skip, string_list, to_json, tolerance, verdict, yaml_f64,
    yaml_f64_list, Env,
};
use crate::types::{AnalyticsTestSpec, TestResult};

/// Translates the spec's network into Forge's `bayesian_network` model.
/// The spec lists a table row by row: one row per state of the node, one
/// column per combination of parent states (first parent fastest).
fn model_of(network: &yaml_serde::Value) -> Result<String, String> {
    let nodes = string_list(network.get("nodes"));
    let cpts = network.get("cpts").ok_or("Network has no 'cpts'")?;
    let mut out = String::from(
        "_forge_version: \"5.0.0\"\n\nbayesian_network:\n  name: \"network\"\n  nodes:\n",
    );
    for node in &nodes {
        let cpt = cpts
            .get(node.as_str())
            .ok_or_else(|| format!("No cpt for {node}"))?;
        let levels = string_list(cpt.get("levels"));
        let probs = cpt
            .get("probs")
            .and_then(yaml_f64_list)
            .ok_or_else(|| format!("No probs for {node}"))?;
        let parents = string_list(cpt.get("parents"));
        let quoted = |l: &[String]| {
            l.iter()
                .map(|x| format!("\"{x}\""))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let _ = write!(
            out,
            "    \"{node}\":\n      type: discrete\n      states: [{}]\n",
            quoted(&levels)
        );
        if parents.is_empty() {
            let _ = writeln!(out, "      prior: {probs:?}");
            continue;
        }
        // One column per combination of parent states, the first parent
        // varying fastest. Forge names a row by the parent states in the
        // order of `parents`, separated by commas.
        let parent_levels: Vec<Vec<String>> = parents
            .iter()
            .map(|p| string_list(cpts.get(p.as_str()).and_then(|c| c.get("levels"))))
            .collect();
        let combinations: usize = parent_levels.iter().map(Vec::len).product();
        if probs.len() != combinations * levels.len() {
            return Err(format!(
                "{node}: {} probabilities, expected {} states x {combinations} parent combinations",
                probs.len(),
                levels.len()
            ));
        }
        let _ = writeln!(out, "      parents: [{}]\n      cpt:", quoted(&parents));
        for c in 0..combinations {
            let mut rest = c;
            let key: Vec<&str> = parent_levels
                .iter()
                .map(|l| {
                    let state = l[rest % l.len()].as_str();
                    rest /= l.len();
                    state
                })
                .collect();
            let row: Vec<f64> = (0..levels.len())
                .map(|state| probs[state * combinations + c])
                .collect();
            let _ = writeln!(out, "        \"{}\": {row:?}", key.join(", "));
        }
    }
    Ok(out)
}

pub(super) fn run(spec: &AnalyticsTestSpec, env: &Env) -> TestResult {
    let Some(network) = spec.raw.get("network") else {
        return error(spec, "Spec has no 'network'".to_string());
    };
    let Some(target) = spec
        .raw
        .get("query")
        .and_then(|q| q.get("target"))
        .and_then(|t| t.as_str())
    else {
        return skip(spec, "No query: marginal probabilities are not compared");
    };
    let model = match model_of(network) {
        Ok(m) => m,
        Err(e) => return error(spec, e),
    };
    let evidence: Vec<(String, String)> = spec
        .raw
        .get("query")
        .and_then(|q| q.get("evidence"))
        .and_then(|e| e.as_mapping())
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| Some((k.as_str()?.to_string(), v.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default();
    let mut extra = vec!["-q".to_string(), target.to_string()];
    for (var, state) in &evidence {
        extra.push("-e".to_string());
        extra.push(format!("{var}={state}"));
    }
    let forge = match forge_json_with(env, "bayesian", &model, &extra) {
        Ok(j) => j,
        Err(e) => return error(spec, format!("{e}\nmodel:\n{model}")),
    };
    let states = forge.get("states").and_then(Json::as_array);
    let probs = forge.get("probabilities").and_then(Json::as_array);
    let (Some(states), Some(probs)) = (states, probs) else {
        return error(
            spec,
            "Forge output has no states and probabilities".to_string(),
        );
    };

    // Reference posterior: from R, or from the spec when --expected-only is set.
    let (reference, source): (Vec<(String, f64)>, &str) = if env.expected_only {
        let posterior = spec
            .raw
            .get("r_expected")
            .and_then(|e| e.get("posterior"))
            .and_then(|p| p.as_mapping());
        let Some(posterior) = posterior else {
            return error(spec, "Spec has no expected posterior".to_string());
        };
        (
            posterior
                .iter()
                .filter_map(|(k, v)| Some((k.as_str()?.to_string(), yaml_f64(v)?)))
                .collect(),
            "spec's expected values, R not run",
        )
    } else {
        let evidence_json: serde_json::Map<String, Json> = evidence
            .iter()
            .map(|(k, v)| (k.clone(), json!(v)))
            .collect();
        let params = json!({
            "network": to_json(network),
            "query": { "target": target, "evidence": evidence_json },
        });
        let r_out = match r_results(env, "bayesian_validator.R", &params) {
            Ok(r) => r,
            Err(e) => return error(spec, e),
        };
        let Some(posterior) = r_out.get("posterior").and_then(Json::as_object) else {
            return error(spec, "R returned no posterior".to_string());
        };
        (
            posterior
                .iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_f64()?)))
                .collect(),
            "R",
        )
    };

    // R estimates the posterior by sampling, so the tolerance is absolute.
    let tol = tolerance(spec, "probability", 0.02);
    let mut problems = Vec::new();
    for (state, expected) in &reference {
        let forge_p = states
            .iter()
            .position(|s| s.as_str() == Some(state))
            .and_then(|i| probs.get(i))
            .and_then(Json::as_f64);
        match forge_p {
            Some(p) if (p - expected).abs() <= tol => {},
            Some(p) => problems.push(format!(
                "P({target}={state}): forge={p:.4}, reference={expected:.4}, tolerance={tol} (absolute)"
            )),
            None => problems.push(format!("state {state} missing from Forge output")),
        }
    }
    verdict(spec, &problems, &format!("Forge matches the {source}"))
}

#[cfg(test)]
mod tests {
    use serde_json::Value as Json;

    use super::super::rig::{outcome, r_answer, records_and_writes, spec, Rig};
    use super::*;

    const NETWORK: &str = r"{nodes: [Rain, Wet], cpts: {Rain: {levels: [yes, no], probs: [0.2, 0.8]}, Wet: {levels: [yes, no], parents: [Rain], probs: [0.9, 0.1, 0.1, 0.9]}}}";
    const FORGE: &str = r#"{"states": ["yes", "no"], "probabilities": [0.5, 0.5]}"#;
    const R: &str = r#"{"posterior": {"yes": 0.51, "no": 0.49}}"#;

    fn rig_of(forge: &str, r: &str) -> Rig {
        let rig = Rig::new(&records_and_writes(forge));
        rig.validator(
            "bayesian_validator.R",
            &format!("echo \"$2\" > \"$RIG/params\"\n{}", r_answer(r)),
        );
        rig
    }

    fn run_with(rig: &Rig, expected_only: bool, body: &str) -> (&'static str, String) {
        let result = run(&spec("bayesian_validator.R", body), &rig.env(expected_only));
        let (kind, text) = outcome(&result);
        (kind, text.to_string())
    }

    fn query(extra: &str) -> String {
        format!("{{network: {NETWORK}, query: {{target: Rain, evidence: {{Wet: yes}}}}{extra}}}")
    }

    fn raw(text: &str) -> yaml_serde::Value {
        yaml_serde::from_str(text).unwrap_or_default()
    }

    #[test]
    fn a_network_becomes_a_forge_model() {
        assert_eq!(
            model_of(&raw(NETWORK)),
            Ok("_forge_version: \"5.0.0\"\n\nbayesian_network:\n  name: \"network\"\n  nodes:\n    \"Rain\":\n      type: discrete\n      states: [\"yes\", \"no\"]\n      prior: [0.2, 0.8]\n    \"Wet\":\n      type: discrete\n      states: [\"yes\", \"no\"]\n      parents: [\"Rain\"]\n      cpt:\n        \"yes\": [0.9, 0.1]\n        \"no\": [0.1, 0.9]\n".to_string())
        );
    }

    #[test]
    fn a_table_has_a_row_for_each_combination_of_parent_states_the_first_varying_fastest() {
        let network = raw(
            "{nodes: [C], cpts: {A: {levels: [a1, a2]}, B: {levels: [b1, b2, b3]}, C: {levels: [x, y], parents: [A, B], probs: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]}}}",
        );
        let model = model_of(&network).unwrap_or_default();
        assert!(
            model.ends_with(
                "      parents: [\"A\", \"B\"]\n      cpt:\n        \"a1, b1\": [1.0, 7.0]\n        \"a2, b1\": [2.0, 8.0]\n        \"a1, b2\": [3.0, 9.0]\n        \"a2, b2\": [4.0, 10.0]\n        \"a1, b3\": [5.0, 11.0]\n        \"a2, b3\": [6.0, 12.0]\n"
            ),
            "{model}"
        );
    }

    #[test]
    fn a_network_that_cannot_be_written_is_refused() {
        let cases = [
            ("{nodes: [A]}", "Network has no 'cpts'"),
            ("{nodes: [A], cpts: {}}", "No cpt for A"),
            ("{nodes: [A], cpts: {A: {levels: [x]}}}", "No probs for A"),
            (
                "{nodes: [A], cpts: {A: {levels: [x], probs: [a]}}}",
                "No probs for A",
            ),
            (
                "{nodes: [A, B], cpts: {A: {levels: [x, y], probs: [0.5, 0.5]}, B: {levels: [x, y], parents: [A], probs: [1, 2, 3]}}}",
                "B: 3 probabilities, expected 2 states x 2 parent combinations",
            ),
        ];
        for (network, message) in cases {
            assert_eq!(
                model_of(&raw(network)),
                Err(message.to_string()),
                "{network}"
            );
        }
        assert_eq!(
            model_of(&raw("{cpts: {}}")).map(|m| m.ends_with("  nodes:\n")),
            Ok(true)
        );
    }

    #[test]
    fn a_posterior_that_matches_r_passes_and_both_are_given_the_query() {
        let rig = rig_of(FORGE, R);
        assert_eq!(
            run_with(&rig, false, &query("")),
            ("pass", "Forge matches the R".to_string())
        );
        let args = rig.seen("args");
        assert!(args.starts_with("bayesian /"), "{args}");
        assert!(args.ends_with("/out.json -q Rain -e Wet=yes\n"), "{args}");
        assert!(rig.seen("model").contains("bayesian_network:"));
        let params: Json = serde_json::from_str(&rig.seen("params")).unwrap_or_default();
        assert_eq!(
            params["query"],
            serde_json::json!({"target": "Rain", "evidence": {"Wet": "yes"}})
        );
        assert_eq!(
            params["network"]["nodes"],
            serde_json::json!(["Rain", "Wet"])
        );
    }

    #[test]
    fn evidence_that_is_not_a_pair_of_names_is_left_out() {
        let rig = rig_of(FORGE, R);
        let body = format!(
            "{{network: {NETWORK}, query: {{target: Rain, evidence: {{Wet: yes, Other: 3, 7: no}}}}}}"
        );
        run_with(&rig, false, &body);
        assert!(rig.seen("args").ends_with("-q Rain -e Wet=yes\n"));
        let none = format!("{{network: {NETWORK}, query: {{target: Rain}}}}");
        run_with(&rig, false, &none);
        assert!(rig.seen("args").ends_with("/out.json -q Rain\n"));
        let params: Json = serde_json::from_str(&rig.seen("params")).unwrap_or_default();
        assert_eq!(params["query"]["evidence"], serde_json::json!({}));
    }

    #[test]
    fn the_specs_expected_posterior_stands_in_for_r_when_it_is_not_run() {
        let rig = Rig::new(&records_and_writes(FORGE));
        let expected = ", r_expected: {posterior: {yes: 0.5, no: 0.5, extra: x, 3: 0.1}}";
        assert_eq!(
            run_with(&rig, true, &query(expected)),
            (
                "pass",
                "Forge matches the spec's expected values, R not run".to_string()
            )
        );
        assert_eq!(
            run_with(&rig, true, &query("")),
            ("error", "Spec has no expected posterior".to_string())
        );
    }

    #[test]
    fn a_probability_that_differs_or_a_state_forge_lacks_fails() {
        let rig = rig_of(
            FORGE,
            r#"{"posterior": {"yes": 0.9, "no": 0.5, "maybe": 0.0, "bad": "x"}}"#,
        );
        assert_eq!(
            run_with(&rig, false, &query("")),
            (
                "fail",
                "state maybe missing from Forge output; P(Rain=yes): forge=0.5000, reference=0.9000, tolerance=0.02 (absolute)".to_string()
            )
        );
        assert_eq!(
            run_with(&rig, false, &query(", tolerance: {probability: 0.5}")),
            ("fail", "state maybe missing from Forge output".to_string())
        );
        drop(rig);
        let short = rig_of(r#"{"states": ["yes", "no"], "probabilities": [0.5]}"#, R);
        assert_eq!(
            run_with(&short, false, &query("")),
            ("fail", "state no missing from Forge output".to_string())
        );
    }

    #[test]
    fn what_the_spec_or_the_tools_lack_is_a_skip_or_an_error() {
        let rig = rig_of(FORGE, R);
        assert_eq!(
            run_with(&rig, false, "{seed: 1}"),
            ("error", "Spec has no 'network'".to_string())
        );
        assert_eq!(
            run_with(&rig, false, &format!("{{network: {NETWORK}}}")),
            (
                "skip",
                "No query: marginal probabilities are not compared".to_string()
            )
        );
        assert_eq!(
            run_with(&rig, false, "{network: {nodes: [A]}, query: {target: A}}"),
            ("error", "Network has no 'cpts'".to_string())
        );
        drop(rig);
        let no_states = rig_of(r#"{"states": ["yes"]}"#, R);
        assert_eq!(
            run_with(&no_states, false, &query("")),
            (
                "error",
                "Forge output has no states and probabilities".to_string()
            )
        );
        drop(no_states);
        let no_posterior = rig_of(FORGE, "{}");
        assert_eq!(
            run_with(&no_posterior, false, &query("")),
            ("error", "R returned no posterior".to_string())
        );
    }

    #[test]
    fn a_failing_forge_or_r_is_an_error() {
        let broken = Rig::new("echo no >&2; exit 1");
        let (kind, text) = run_with(&broken, false, &query(""));
        assert_eq!(kind, "error");
        assert!(
            text.starts_with("forge bayesian failed: no\n\nmodel:\n_forge_version: "),
            "{text}"
        );
        drop(broken);
        let no_r = Rig::new(&records_and_writes(FORGE));
        let (kind, text) = run_with(&no_r, false, &query(""));
        assert_eq!(kind, "error");
        assert!(
            text.starts_with("R validator failed: R validator not found: "),
            "{text}"
        );
    }
}
