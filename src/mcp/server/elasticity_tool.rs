//! The tool that ranks a model's inputs by their elasticity.

use super::{to_json, ForgeMcpServer};
use crate::inline_model::resolve_model_input;
use crate::mcp::types::ElasticityRequest;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};

#[tool_router(router = elasticity_tool, vis = "pub(super)")]
impl ForgeMcpServer {
    #[tool(
        name = "forge_elasticity",
        description = "Rank an output's inputs by elasticity: the % it moves for 1% more of each, at the file's values."
    )]
    pub(super) fn elasticity(
        &self,
        Parameters(req): Parameters<ElasticityRequest>,
    ) -> Result<String, String> {
        let (path, _tmpdir) = resolve_model_input(
            self.root.as_ref(),
            req.file_path.as_deref(),
            req.content.as_deref(),
            req.includes.as_ref(),
        )?;
        crate::cli::elasticity_core(&path, &req.output_var, req.plan)
            .map(|r| to_json(&r))
            .map_err(|e| format!("Elasticity analysis failed: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::server::tests::{close, err_text, json, ok_text};

    const MODEL: &str = "_forge_version: \"5.4.0\"\nprice: {value: 100}\nvolume: {value: 1000}\nfixed_cost: {value: 50000}\nprofit: {formula: \"=1000 * price + 100 * volume - fixed_cost\"}\n";

    fn request(content: Option<&str>, output_var: &str) -> Parameters<ElasticityRequest> {
        Parameters(ElasticityRequest {
            file_path: None,
            content: content.map(str::to_string),
            includes: None,
            output_var: output_var.to_string(),
            plan: false,
        })
    }

    /// The linear spec of the R comparison (`elasticity_rankings`): 2/3, 2/3
    /// and -1/3 by hand (coefficient * value / 150000), as the tool answers
    /// it inline, and through `call` as the REST route does.
    #[test]
    fn the_tool_ranks_the_inputs_of_an_inline_model() {
        let server = ForgeMcpServer::new();
        let direct = json(&ok_text(server.elasticity(request(Some(MODEL), "profit"))));
        let called = json(&ok_text(server.call(
            "forge_elasticity",
            serde_json::json!({"content": MODEL, "output_var": "profit"}),
        )));
        assert_eq!(direct, called);
        assert_eq!(direct["output"], "profit");
        let rows = direct["rows"].as_array().unwrap();
        let names: Vec<&str> = rows.iter().map(|r| r["input"].as_str().unwrap()).collect();
        assert_eq!(names, ["price", "volume", "fixed_cost"]);
        for (row, want) in rows.iter().zip([2.0 / 3.0, 2.0 / 3.0, -1.0 / 3.0]) {
            assert!(
                close(row["elasticity"].as_f64().unwrap(), want, 1e-9),
                "{row}"
            );
        }
    }

    #[test]
    fn the_tool_asks_for_a_model_when_it_gets_none() {
        let message = err_text(ForgeMcpServer::new().elasticity(request(None, "profit")));
        assert!(message.contains("file_path"), "{message}");
    }

    #[test]
    fn the_tool_reads_a_file_and_says_why_it_fails() {
        let server = ForgeMcpServer::new();
        let answer = json(&ok_text(server.elasticity(Parameters(ElasticityRequest {
            file_path: Some("examples/bagel/bagel.yaml".to_string()),
            content: None,
            includes: None,
            output_var: "year.profit".to_string(),
            plan: false,
        }))));
        assert_eq!(answer["output"], "year.profit");
        let message = err_text(server.elasticity(request(Some(MODEL), "nope")));
        assert!(
            message.starts_with("Elasticity analysis failed: "),
            "{message}"
        );
        assert!(message.contains("nope"), "{message}");
    }
}
