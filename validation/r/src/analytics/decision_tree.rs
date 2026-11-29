//! The decision tree runner: `forge decision-tree` against R's data.tree.

use std::fmt::Write;

use serde_json::{json, Value as Json};

use super::{
    check_opt, error, forge_json, json_f64, r_results, to_json, tolerance, verdict, yaml_f64, Env,
};
use crate::types::{AnalyticsTestSpec, TestResult};

/// Lower-case identifier made from a node name, for use as a Forge branch key.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_matches('_').to_string()
}

/// Writes the branches of `node` and appends any child nodes to `nodes`.
fn tree_branches(
    node: &yaml_serde::Value,
    chance: bool,
    indent: &str,
    nodes: &mut String,
    path: &str,
) -> Result<String, String> {
    let children = node
        .get("children")
        .and_then(|c| c.as_sequence())
        .ok_or("node has no children")?;
    let mut out = String::new();
    for child in children {
        let name = child
            .get("name")
            .and_then(|n| n.as_str())
            .ok_or("child has no name")?;
        let key = slug(name);
        let _ = writeln!(out, "{indent}{key}:");
        if chance {
            let p = child
                .get("probability")
                .and_then(yaml_f64)
                .ok_or("chance child needs probability")?;
            let _ = writeln!(out, "{indent}  probability: {p}");
        }
        if let Some(cost) = child.get("cost").and_then(yaml_f64) {
            let _ = writeln!(out, "{indent}  cost: {cost}");
        }
        let kind = child
            .get("type")
            .and_then(|t| t.as_str())
            .unwrap_or("terminal");
        if kind == "terminal" {
            let payoff = child.get("payoff").and_then(yaml_f64).unwrap_or(0.0);
            let _ = writeln!(out, "{indent}  value: {payoff}");
        } else {
            let id = format!("{path}_{key}");
            let _ = writeln!(out, "{indent}  next: {id}");
            let inner = tree_branches(child, kind == "chance", "        ", nodes, &id)?;
            let _ = write!(
                nodes,
                "    {id}:\n      type: {kind}\n      name: \"{}\"\n      branches:\n{inner}",
                name.replace('"', "'")
            );
        }
    }
    Ok(out)
}

pub(super) fn run(spec: &AnalyticsTestSpec, env: &Env) -> TestResult {
    let Some(tree) = spec.raw.get("tree") else {
        return error(spec, "Spec has no 'tree'".to_string());
    };
    let name = tree.get("name").and_then(|n| n.as_str()).unwrap_or("Tree");
    let root_kind = tree
        .get("type")
        .and_then(|t| t.as_str())
        .unwrap_or("decision");
    let mut nodes = String::new();
    let branches = match tree_branches(tree, root_kind == "chance", "        ", &mut nodes, "n") {
        Ok(b) => b,
        Err(e) => return error(spec, e),
    };
    let model = format!(
        "_forge_version: \"5.0.0\"\n\ndecision_tree:\n  name: \"{n}\"\n  root:\n    type: {root_kind}\n    name: \"{n}\"\n    branches:\n{branches}  nodes:\n{nodes}",
        n = name.replace('"', "'")
    );
    let forge = match forge_json(env, "decision-tree", &model) {
        Ok(j) => j,
        Err(e) => return error(spec, format!("{e}\nmodel:\n{model}")),
    };

    // Reference values: from R, or from the spec when --expected-only is set.
    let (ref_emv, ref_choice, source) = if env.expected_only {
        let e = spec.raw.get("r_expected");
        (
            e.and_then(|e| e.get("root_emv")).and_then(yaml_f64),
            e.and_then(|e| e.get("optimal_decision"))
                .and_then(|d| d.as_str())
                .map(String::from),
            "spec's expected values, R not run",
        )
    } else {
        let r = match r_results(
            env,
            "decision_tree_validator.R",
            &json!({ "tree": to_json(tree) }),
        ) {
            Ok(r) => r,
            Err(e) => return error(spec, e),
        };
        (
            json_f64(&r, "root_emv"),
            r.get("optimal_decision")
                .and_then(Json::as_str)
                .map(String::from),
            "R",
        )
    };

    let mut problems = Vec::new();
    check_opt(
        &mut problems,
        "root EMV",
        (json_f64(&forge, "root_expected_value"), ref_emv),
        tolerance(spec, "emv", 0.001),
        " missing",
    );
    if root_kind == "decision" {
        if let Some(choice) = ref_choice {
            let forge_choice = forge
                .get("node_results")
                .and_then(|n| n.get("root"))
                .and_then(|r| r.get("optimal_choice"))
                .and_then(Json::as_str)
                .unwrap_or("");
            if forge_choice != slug(&choice) {
                problems.push(format!(
                    "optimal decision: forge={forge_choice}, reference={choice}"
                ));
            }
        }
    }
    verdict(spec, &problems, &format!("Forge matches the {source}"))
}

#[cfg(test)]
mod tests {
    use super::super::rig::{outcome, r_answer, records_and_writes, spec, Rig};
    use super::*;

    const TREE: &str = r#"{name: Launch, type: decision, children: [{name: "Go big", type: chance, cost: 10, children: [{name: Win, probability: 0.6, payoff: 100}, {name: Lose, probability: 0.4, payoff: -20, cost: 5}]}, {name: Pass}]}"#;
    const FORGE: &str =
        r#"{"root_expected_value": 38.0, "node_results": {"root": {"optimal_choice": "go_big"}}}"#;
    const R: &str = r#"{"root_emv": 38.0, "optimal_decision": "Go big"}"#;

    fn rig_of(forge: &str, r: &str) -> Rig {
        let rig = Rig::new(&records_and_writes(forge));
        rig.validator(
            "decision_tree_validator.R",
            &format!("echo \"$2\" > \"$RIG/params\"\n{}", r_answer(r)),
        );
        rig
    }

    fn run_with(rig: &Rig, expected_only: bool, body: &str) -> (&'static str, String) {
        let result = run(
            &spec("decision_tree_validator.R", body),
            &rig.env(expected_only),
        );
        let (kind, text) = outcome(&result);
        (kind, text.to_string())
    }

    fn tree_spec(extra: &str) -> String {
        format!("{{tree: {TREE}{extra}}}")
    }

    #[test]
    fn a_name_becomes_a_lower_case_key() {
        assert_eq!(slug("Go big"), "go_big");
        assert_eq!(slug("  A -- B!  "), "a_b");
        assert_eq!(slug("Café 2"), "caf_2");
    }

    #[test]
    fn a_tree_is_modelled_run_and_compared_with_r() {
        let rig = rig_of(FORGE, R);
        assert_eq!(
            run_with(&rig, false, &tree_spec("")),
            ("pass", "Forge matches the R".to_string())
        );
        assert_eq!(
            rig.seen("model"),
            "_forge_version: \"5.0.0\"\n\ndecision_tree:\n  name: \"Launch\"\n  root:\n    type: decision\n    name: \"Launch\"\n    branches:\n        go_big:\n          cost: 10\n          next: n_go_big\n        pass:\n          value: 0\n  nodes:\n    n_go_big:\n      type: chance\n      name: \"Go big\"\n      branches:\n        win:\n          probability: 0.6\n          value: 100\n        lose:\n          probability: 0.4\n          cost: 5\n          value: -20\n"
        );
        assert!(rig.seen("args").starts_with("decision-tree "));
        let params: Json = serde_json::from_str(&rig.seen("params")).unwrap_or_default();
        assert_eq!(params["tree"]["name"], "Launch");
    }

    #[test]
    fn the_specs_expected_values_stand_in_for_r_when_it_is_not_run() {
        let rig = Rig::new(&records_and_writes(FORGE));
        let expected = ", r_expected: {root_emv: 38, optimal_decision: Go big}";
        assert_eq!(
            run_with(&rig, true, &tree_spec(expected)),
            (
                "pass",
                "Forge matches the spec's expected values, R not run".to_string()
            )
        );
        assert_eq!(
            run_with(&rig, true, &tree_spec("")),
            ("fail", "root EMV missing".to_string())
        );
    }

    #[test]
    fn a_value_or_a_decision_that_differs_fails() {
        let forge = r#"{"root_expected_value": 40.0, "node_results": {"root": {"optimal_choice": "pass"}}}"#;
        let rig = rig_of(forge, R);
        assert_eq!(
            run_with(&rig, false, &tree_spec(", tolerance: {emv: 0.01}")),
            (
                "fail",
                "root EMV: forge=40.000000, R=38.000000, tolerance=1.0%; optimal decision: forge=pass, reference=Go big".to_string()
            )
        );
        drop(rig);
        let rig = rig_of(r#"{"root_expected_value": 38.0}"#, R);
        assert_eq!(
            run_with(&rig, false, &tree_spec("")),
            (
                "fail",
                "optimal decision: forge=, reference=Go big".to_string()
            )
        );
        drop(rig);
        let rig = rig_of(FORGE, r#"{"root_emv": 38.0}"#);
        assert_eq!(
            run_with(&rig, false, &tree_spec("")),
            ("pass", "Forge matches the R".to_string())
        );
    }

    #[test]
    fn a_chance_root_has_no_decision_to_compare() {
        let rig = rig_of(
            r#"{"root_expected_value": 2.5}"#,
            r#"{"root_emv": 2.5, "optimal_decision": "x"}"#,
        );
        let body = r#"{tree: {name: 'Say "hi"', type: chance, children: [{name: A, probability: 0.5, payoff: 1}, {name: B, probability: 0.5, payoff: 4}]}}"#;
        assert_eq!(
            run_with(&rig, false, body),
            ("pass", "Forge matches the R".to_string())
        );
        assert_eq!(
            rig.seen("model"),
            "_forge_version: \"5.0.0\"\n\ndecision_tree:\n  name: \"Say 'hi'\"\n  root:\n    type: chance\n    name: \"Say 'hi'\"\n    branches:\n        a:\n          probability: 0.5\n          value: 1\n        b:\n          probability: 0.5\n          value: 4\n  nodes:\n"
        );
    }

    #[test]
    fn a_tree_that_cannot_be_written_is_an_error() {
        let rig = rig_of(FORGE, R);
        let cases = [
            ("{seed: 1}", "Spec has no 'tree'"),
            ("{tree: {name: T}}", "node has no children"),
            ("{tree: {children: [{payoff: 1}]}}", "child has no name"),
            (
                "{tree: {type: chance, children: [{name: A, payoff: 1}]}}",
                "chance child needs probability",
            ),
            (
                "{tree: {children: [{name: A, type: decision}]}}",
                "node has no children",
            ),
        ];
        for (body, message) in cases {
            assert_eq!(
                run_with(&rig, false, body),
                ("error", message.to_string()),
                "{body}"
            );
        }
    }

    #[test]
    fn a_failing_forge_or_r_is_an_error() {
        let broken = Rig::new("echo no >&2; exit 1");
        let (kind, text) = run_with(&broken, false, &tree_spec(""));
        assert_eq!(kind, "error");
        assert!(
            text.starts_with("forge decision-tree failed: no\n\nmodel:\n_forge_version: "),
            "{text}"
        );
        drop(broken);
        let no_r = Rig::new(&records_and_writes(FORGE));
        let (kind, text) = run_with(&no_r, false, &tree_spec(""));
        assert_eq!(kind, "error");
        assert!(
            text.starts_with("R validator failed: R validator not found: "),
            "{text}"
        );
    }
}
