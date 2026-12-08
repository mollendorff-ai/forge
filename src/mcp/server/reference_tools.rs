//! The tools that describe Forge itself: the model schema, the functions
//! and the bundled examples. They read no model, so they do not use the
//! server's folder.

use super::{to_json, ForgeMcpServer};
use crate::mcp::types::{ExamplesRequest, FunctionsRequest, SchemaRequest, TemplatesRequest};

use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};

use crate::cli::{examples_core, functions_core, schema_core, schema_summary_core, templates_core};

#[tool_router(router = reference_tools, vis = "pub(super)")]
impl ForgeMcpServer {
    #[tool(
        name = "forge_schema",
        description = "JSON Schema of the model formats; summary: true gives a 2 KB view of one (sections, keys, how a formula is written): read it before a first model; with section (games), that section's keys and theirs. New models: _forge_version \"5.1.0\" (5.5.0 for games); inputs plain numbers, formula scalars {formula: \"=...\"}. With no summary, version omitted lists the formats."
    )]
    pub(super) fn schema(Parameters(req): Parameters<SchemaRequest>) -> Result<String, String> {
        let version = req.version.as_deref();
        if req.summary || req.section.is_some() {
            schema_summary_core(version, req.section.as_deref())
        } else {
            schema_core(version)
        }
        .map_err(|e| format!("Schema error: {e}"))
    }

    #[tool(
        name = "forge_functions",
        description = "List all 204 supported Excel-compatible functions with descriptions and syntax. Organized by category (Financial, Statistical, Math, Lookup, etc.)."
    )]
    pub(super) fn functions(Parameters(_req): Parameters<FunctionsRequest>) -> String {
        to_json(&functions_core())
    }

    #[tool(
        name = "forge_templates",
        description = "The blocks forge_edit's insert adds: a game of two players, a game of many players alike, a tournament, a population whose strategies spread. Without a name, lists them; with one, its YAML. Each is valid in format 5.5.0 or later (insert raises an earlier model to it). Insert with forge_edit: {op: insert, path: <template>, new_name: <the game's name>}."
    )]
    pub(super) fn templates(
        Parameters(req): Parameters<TemplatesRequest>,
    ) -> Result<String, String> {
        templates_core(req.name.as_deref())
            .map(|r| to_json(&r))
            .map_err(|e| format!("Templates error: {e}"))
    }

    #[tool(
        name = "forge_examples",
        description = "Runnable YAML examples of every Forge capability: no name lists them, a name gives its YAML. `reference`: a short model of each kind of question, to read before a first model; `starter`: a first model."
    )]
    pub(super) fn examples(Parameters(req): Parameters<ExamplesRequest>) -> Result<String, String> {
        examples_core(req.name.as_deref())
            .map(|r| to_json(&r))
            .map_err(|e| format!("Examples error: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::server::tests::{close, example, json, ok_text};
    use crate::mcp::types::{CalculateRequest, ValidateRequest};
    use rmcp::handler::server::wrapper::Parameters;

    #[test]
    fn test_call_schema_v5() {
        let text = ok_text(ForgeMcpServer::schema(Parameters(SchemaRequest {
            version: Some("v5".into()),
            summary: false,
            section: None,
        })));
        assert!(text.contains("$schema"));
    }

    #[test]
    fn test_call_schema_summary() {
        let text = ok_text(ForgeMcpServer::schema(Parameters(SchemaRequest {
            version: Some("v5.7".into()),
            summary: true,
            section: None,
        })));
        assert!(text.starts_with("Model format 5.7.0: "), "{text}");
        assert!(text.len() < 4096);
        assert!(ForgeMcpServer::schema(Parameters(SchemaRequest {
            version: Some("v99".into()),
            summary: true,
            section: None,
        }))
        .is_err());
    }

    #[test]
    fn test_call_schema_summary_of_a_section() {
        let text = ok_text(ForgeMcpServer::schema(Parameters(SchemaRequest {
            version: None,
            summary: true,
            section: Some("games".into()),
        })));
        assert!(text.starts_with("games: "), "{text}");
        assert!(text.contains("game_of_many"), "{text}");
        let err = ForgeMcpServer::schema(Parameters(SchemaRequest {
            version: None,
            summary: true,
            section: Some("nope".into()),
        }));
        assert!(err.is_err_and(|e| e.contains("no section 'nope'")));
        let implied = ok_text(ForgeMcpServer::schema(Parameters(SchemaRequest {
            version: None,
            summary: false,
            section: Some("decision".into()),
        })));
        assert!(implied.starts_with("decision: "), "{implied}");
    }

    #[test]
    fn test_call_schema_v1() {
        assert!(ForgeMcpServer::schema(Parameters(SchemaRequest {
            version: Some("v1".into()),
            summary: false,
            section: None,
        }))
        .is_ok());
    }

    #[test]
    fn test_call_schema_list() {
        let text = ok_text(ForgeMcpServer::schema(Parameters(SchemaRequest {
            version: None,
            summary: false,
            section: None,
        })));
        assert!(text.contains("available_versions"));
    }

    #[test]
    fn test_call_schema_invalid() {
        assert!(ForgeMcpServer::schema(Parameters(SchemaRequest {
            version: Some("v99".into()),
            summary: false,
            section: None,
        }))
        .is_err());
    }

    #[test]
    fn test_call_functions() {
        let text = ForgeMcpServer::functions(Parameters(FunctionsRequest {}));
        let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert!(
            parsed.get("edition").is_none(),
            "there is no enterprise edition"
        );
        assert_eq!(parsed["total"].as_u64().unwrap(), 204);
    }

    #[test]
    fn test_call_templates() {
        let all = json(&ok_text(ForgeMcpServer::templates(Parameters(
            TemplatesRequest { name: None },
        ))));
        assert_eq!(all.as_array().unwrap().len(), 4);
        let one = json(&ok_text(ForgeMcpServer::templates(Parameters(
            TemplatesRequest {
                name: Some("tournament".into()),
            },
        ))));
        assert_eq!(one["default"], "new_tournament");
        assert!(one["yaml"].as_str().unwrap().contains("tournament:"));
        assert_eq!(
            ForgeMcpServer::templates(Parameters(TemplatesRequest {
                    name: Some("nothing".into()),
                }))
                .unwrap_err(),
            "Templates error: Validation error: Unknown template 'nothing'. Available: game_of_two, game_of_many, tournament, dynamics"
        );
    }

    #[test]
    fn test_call_examples_list() {
        let text = ok_text(ForgeMcpServer::examples(Parameters(ExamplesRequest {
            name: None,
        })));
        let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert!(parsed.as_array().is_some_and(|a| a.len() >= 9));
    }

    #[test]
    fn test_call_examples_specific() {
        let text = ok_text(ForgeMcpServer::examples(Parameters(ExamplesRequest {
            name: Some("monte-carlo".into()),
        })));
        let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed["name"], "monte-carlo");
        assert!(parsed["content"]
            .as_str()
            .is_some_and(|c| c.contains("monte_carlo")));
    }

    /// An agent with the server alone reads the skill's reference over the tool
    #[test]
    fn forge_examples_serves_the_reference_and_the_instructions_say_to_read_it() {
        let text = ok_text(ForgeMcpServer::examples(Parameters(ExamplesRequest {
            name: Some("reference".into()),
        })));
        let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
        let file = std::fs::read_to_string("skills/forge-modelling/references/yaml.md").unwrap();
        assert_eq!(parsed["content"], file.as_str());
        let info = rmcp::ServerHandler::get_info(&ForgeMcpServer::new());
        let instructions = info.instructions.unwrap_or_default();
        assert!(
            instructions.contains("forge_examples name=reference"),
            "{instructions}"
        );
    }

    #[test]
    fn test_call_examples_unknown() {
        assert!(ForgeMcpServer::examples(Parameters(ExamplesRequest {
            name: Some("nonexistent".into()),
        }))
        .is_err());
    }

    // ─────────────────────────────────────────────────────────────────────────
    // The discovery tools run no model; what they say is checked against the
    // models that use it (T1-INTERFACE-PARITY): the schema the tool serves
    // accepts examples/bagel, the function list has the functions it calls, and
    // the example the tool serves for a first model calculates to its numbers.
    // ─────────────────────────────────────────────────────────────────────────

    /// Model format 5.4.0, the format of examples/bagel/bagel.yaml, as the tool
    /// serves it: the plan fits it and a probability that is not a number does not.
    #[test]
    fn the_schema_the_tool_serves_accepts_the_bagel_plan() {
        let text = ok_text(ForgeMcpServer::schema(Parameters(SchemaRequest {
            version: Some("v5.4".into()),
            summary: false,
            section: None,
        })));
        let validator = jsonschema::validator_for(&json(&text)).unwrap();
        let plan = example("bagel", "bagel.yaml");
        assert!(plan.contains("_forge_version: \"5.4.0\""));
        let mut model =
            serde_json::to_value(yaml_serde::from_str::<yaml_serde::Value>(&plan).unwrap())
                .unwrap();
        assert!(validator.is_valid(&model));
        model["scenarios"]["base"]["probability"] = "half".into();
        assert!(!validator.is_valid(&model));
    }

    /// The model formats the tool lists include the one bagel is written in.
    #[test]
    fn the_formats_the_tool_lists_include_the_bagel_plans() {
        let text = ok_text(ForgeMcpServer::schema(Parameters(SchemaRequest {
            version: None,
            summary: false,
            section: None,
        })));
        let versions = json(&text)["available_versions"].clone();
        assert!(versions
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["version"] == "v5.4.0"));
    }

    /// SUM, MIN and NPV are what the bagel plan calls (`year.profit`,
    /// `year.worst_month_profit`, `year.npv_first_year`).
    #[test]
    fn the_function_list_has_the_functions_the_bagel_plan_calls() {
        let listing = json(&ForgeMcpServer::functions(Parameters(FunctionsRequest {})));
        let names: Vec<&str> = listing["categories"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|c| c["functions"].as_array().unwrap())
            .map(|f| f["name"].as_str().unwrap())
            .collect();
        assert_eq!(names.len(), 204);
        let plan = example("bagel", "bagel.yaml");
        for function in ["SUM", "MIN", "NPV"] {
            assert!(names.contains(&function), "{function}");
            assert!(plan.contains(&format!("{function}(")), "{function}");
        }
    }

    /// `starter`, the first model the tool offers, with the numbers of its own
    /// arithmetic: 40 x 120 - 3,000; 20 x 200 + 40 x 120 + 80 x 30; the largest
    /// of 200, 120 and 30 units. Its content is the model, as inline content.
    #[test]
    fn the_starter_example_the_tool_serves_calculates() {
        let server = ForgeMcpServer::new();
        let example = json(&ok_text(ForgeMcpServer::examples(Parameters(
            ExamplesRequest {
                name: Some("starter".into()),
            },
        ))));
        assert_eq!(example["command"], "forge calculate");
        let result = json(&ok_text(server.calculate(Parameters(CalculateRequest {
            markdown: None,
            file_path: None,
            content: example["content"].as_str().map(Into::into),
            includes: None,
            dry_run: true,
            scenario: None,
            plan: false,
        }))));
        let scalar = |name: &str| result["scalars"][name].as_f64().unwrap();
        assert!(close(scalar("plan.profit"), 1800.0, 1e-9));
        assert!(close(scalar("totals.revenue"), 11_200.0, 1e-9));
        assert!(close(scalar("totals.best_seller_units"), 200.0, 1e-9));
        let valid = json(&ok_text(server.validate(Parameters(ValidateRequest {
            markdown: None,
            file_path: None,
            content: example["content"].as_str().map(Into::into),
            includes: None,
        }))));
        assert_eq!(valid["mismatches"], serde_json::json!([]));
    }
}
