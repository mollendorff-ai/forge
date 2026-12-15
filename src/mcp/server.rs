//! Forge MCP Server implementation
//!
//! Provides the MCP server that AI agents use to interact with Forge.
//! Uses the rmcp SDK for Model Context Protocol over stdin/stdout.

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    CacheScope, CallToolRequestParams, CallToolResponse, ListToolsResult, PaginatedRequestParams,
    ProtocolVersion, ResultType, ServerCapabilities, ServerConfig,
};
use rmcp::service::{MaybeSendFuture, RequestContext};
use rmcp::{tool_handler, ErrorData, RoleServer, ServerHandler};

mod analysis_tools;
mod elasticity_tool;
mod model_tools;
mod reference_tools;
mod uncertainty_tools;
pub mod write_ups;

// ═══════════════════════════════════════════════════════════════════════════
// SERVER
// ═══════════════════════════════════════════════════════════════════════════

/// Forge MCP Server
#[derive(Debug, Clone)]
pub struct ForgeMcpServer {
    tool_router: ToolRouter<Self>,
    /// The folder file paths must stay inside (`forge mcp --root`), if any
    root: Option<crate::path_root::Root>,
}

impl ForgeMcpServer {
    #[must_use]
    pub fn new() -> Self {
        Self {
            tool_router: Self::model_tools()
                + Self::analysis_tools()
                + Self::elasticity_tool()
                + Self::uncertainty_tools()
                + Self::reference_tools(),
            root: None,
        }
    }

    /// Refuse any file path outside `root` (T1-MCP-ROOT).
    #[must_use]
    pub fn with_root(mut self, root: crate::path_root::Root) -> Self {
        self.root = Some(root);
        self
    }

    /// A file a tool reads or writes, checked against the root if there is one.
    fn file(&self, path: &str) -> Result<std::path::PathBuf, String> {
        self.root
            .as_ref()
            .map_or_else(|| Ok(path.into()), |root| root.file(path))
    }
}

impl ForgeMcpServer {
    /// The tools, as `tools/list` answers them: name, description and input
    /// schema, from each tool's `#[tool]` attribute and request type
    #[must_use]
    pub fn tools(&self) -> Vec<rmcp::model::Tool> {
        self.tool_router.list_all()
    }

    /// Run the tool `name` with `arguments`, as `tools/call` does: the same
    /// request type, read from the same JSON, and the same method, which calls
    /// the command's core function. The REST API serves every tool through it
    /// (ADR-081). Answers the tool's JSON, or why it failed.
    ///
    /// # Errors
    ///
    /// Returns the tool's message when it fails, `Invalid parameters: ...`
    /// when `arguments` are not its request, and `No tool ...` for a name
    /// that is not one.
    pub fn call(&self, name: &str, arguments: serde_json::Value) -> Result<String, String> {
        /// The tool's request, read from `arguments` as rmcp reads them
        fn args<T: serde::de::DeserializeOwned>(
            arguments: serde_json::Value,
        ) -> Result<Parameters<T>, String> {
            serde_json::from_value(arguments)
                .map(Parameters)
                .map_err(|e| format!("Invalid parameters: {e}"))
        }
        let a = arguments;
        match name {
            "forge_validate" => self.validate(args(a)?),
            "forge_calculate" => self.calculate(args(a)?),
            "forge_edit" => self.edit(args(a)?),
            "forge_audit" => self.audit(args(a)?),
            "forge_export" => self.export(args(a)?),
            "forge_import" => self.import(args(a)?),
            "forge_sensitivity" => self.sensitivity(args(a)?),
            "forge_goal_seek" => self.goal_seek(args(a)?),
            "forge_break_even" => self.break_even(args(a)?),
            "forge_variance" => self.variance(args(a)?),
            "forge_compare" => self.compare(args(a)?),
            "forge_scenarios" => self.scenarios(args(a)?),
            "forge_elasticity" => self.elasticity(args(a)?),
            "forge_tornado" => self.tornado(args(a)?),
            "forge_game" => self.game(args(a)?),
            "forge_insights" => self.insights(args(a)?),
            "forge_simulate" => self.simulate(args(a)?),
            "forge_decision_tree" => self.decision_tree(args(a)?),
            "forge_real_options" => self.real_options(args(a)?),
            "forge_bootstrap" => self.bootstrap(args(a)?),
            "forge_bayesian" => self.bayesian(args(a)?),
            "forge_schema" => Self::schema(args(a)?),
            "forge_functions" => Ok(Self::functions(args(a)?)),
            "forge_templates" => Self::templates(args(a)?),
            "forge_examples" => Self::examples(args(a)?),
            _ => Err(format!("No tool {name}")),
        }
    }
}

impl Default for ForgeMcpServer {
    fn default() -> Self {
        Self::new()
    }
}

/// Serialize a successful result to JSON string, numbers to 15 significant
/// digits (`core::precision`).
pub(super) fn to_json<T: serde::Serialize>(result: &T) -> String {
    serde_json::to_string(&crate::core::precision::Rounded(result)).unwrap_or_default()
}

/// What a client is told when `what` stopped on `panic`: a bug in Forge,
/// which the server has survived (ADR-089), with what the panic said.
#[must_use]
pub fn stopped(what: &str, panic: Box<dyn std::any::Any + Send>) -> String {
    let said = panic.downcast::<String>().map_or_else(
        |panic| {
            panic
                .downcast_ref::<&str>()
                .copied()
                .unwrap_or("a panic")
                .to_string()
        },
        |said| *said,
    );
    format!(
        "{what} stopped on a bug in Forge ({said}). The server goes on serving; please \
         report the request at https://github.com/mollendorff-ai/forge/issues"
    )
}

/// What the server tells the agent it serves.
const INSTRUCTIONS: &str = "Use Forge whenever an answer rests on figures or assumptions: which option pays more (calculate, scenarios, compare), a break-even (break-even, goal-seek), the odds a plan works (simulate), a choice made in turn (decision-tree), a rival's reply (game). Model every part of the question: an input given as a range or as chances is an MC. distribution for simulate, never its likely value; a rival who answers your move is a game; a choice, then chance, then another choice is a decision tree, and the chance at which the choice changes is decision-tree with vary. Do not work it out in your head or a one-off script: write the question as a Forge model (YAML) and let these tools calculate it, so the user gets a model they can read, change and run again. If a forge-modelling skill is among your skills, read it before the first tool: it says what a question needs and what an answer ends with. Forge does the arithmetic; never calculate a result yourself and type it in. In an answer, write each number as a link to its result, [?](model.yaml#name), and let forge_calculate (markdown) fill it in. 25 tools. Core: validate, calculate, edit (change a model's text, comments kept), audit, export, import. Analysis: sensitivity, goal-seek, break-even, variance, compare, elasticity (which input moves the output most per 1%). Engines: simulate (Monte Carlo), scenarios, decision-tree, real-options, tornado, bootstrap, bayesian, game (equilibria and tournaments), insights (what is surprising, with the command that shows it). Discovery: schema, functions, templates (blocks edit's insert adds), examples. 206 Excel-compatible functions. All tools return structured JSON. A first model: read forge_examples name=reference (a short model for each kind of question, with the command that answers it) and forge_schema summary=true, then start from forge_examples name=starter; _forge_version is the model format version (5.1.0 in the starter; games need 5.5.0 or later), not the Forge version; in a group of scalars a formula is {formula: \"=...\"}, in a table a column formula is a bare \"=...\".";

#[tool_handler(router = self.tool_router)]
impl ServerHandler for ForgeMcpServer {
    /// A panic in a call ends that call alone: the server answers it with an
    /// error and goes on (ADR-089). The engine catches nothing; this is the
    /// server's edge.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        use futures_util::FutureExt;
        let name = request.name.to_string();
        let call = ToolCallContext::new(self, request, context);
        std::panic::AssertUnwindSafe(self.tool_router.call(call))
            .catch_unwind()
            .await
            .unwrap_or_else(|panic| Err(ErrorData::internal_error(stopped(&name, panic), None)))
    }

    /// The tools, as `#[tool_handler]` would list them, but as a future that
    /// is ready at once: the list awaits nothing. A client from protocol
    /// 2026-07-28 on is told it may keep the list (no expiry, the same for
    /// every client), as rmcp does.
    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> impl std::future::Future<Output = Result<ListToolsResult, ErrorData>> + MaybeSendFuture + '_
    {
        let cache_hints = context
            .protocol_version()
            .is_some_and(|version| version >= ProtocolVersion::V_2026_07_28);
        std::future::ready(Ok(ListToolsResult {
            result_type: Some(ResultType::COMPLETE),
            tools: self.tool_router.list_all(),
            meta: None,
            next_cursor: None,
            ttl_ms: cache_hints.then_some(0),
            cache_scope: cache_hints.then_some(CacheScope::Public),
        }))
    }

    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_instructions(self.root.as_ref().map_or_else(
                || INSTRUCTIONS.to_string(),
                |root| {
                    format!(
                        "{INSTRUCTIONS} Files: only inside {}; a relative path is relative to it.",
                        root.dir().display()
                    )
                },
            ))
            .with_server_info(rmcp::model::Implementation::new(
                "forge",
                env!("CARGO_PKG_VERSION"),
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_server_is_the_new_one_without_a_root() {
        assert!(ForgeMcpServer::default().root.is_none());
    }

    /// Helper: get Ok text or panic with the error string
    pub fn ok_text(result: Result<String, String>) -> String {
        result.expect("expected Ok result")
    }

    /// Helper: get Err text or panic
    pub fn err_text(result: Result<String, String>) -> String {
        result.expect_err("expected Err result")
    }

    /// Minimal valid YAML model for inline content tests
    pub const INLINE_YAML: &str = r#"
_forge_version: "5.0.0"
scalars:
  revenue:
    value: 100000
  costs:
    value: 60000
  profit:
    value: 0
    formula: "=revenue - costs"
"#;

    /// A file of an example (`dir`/`file` under examples/), as the text a client
    /// sends as inline content.
    pub fn example(dir: &str, file: &str) -> String {
        std::fs::read_to_string(format!("examples/{dir}/{file}")).expect("an example file")
    }

    /// How a request names a model of an example: its `file_path`, or its
    /// `content` and the `includes` map with the text of each file it includes,
    /// directly or through another included file (`namespace`, `file`).
    pub type Source = (
        Option<String>,
        Option<String>,
        Option<std::collections::HashMap<String, String>>,
    );

    /// The model `dir`/`file` named by its path, or sent as text.
    pub fn example_source(
        inline: bool,
        dir: &str,
        file: &str,
        includes: &[(&str, &str)],
    ) -> Source {
        if inline {
            (
                None,
                Some(example(dir, file)),
                Some(
                    includes
                        .iter()
                        .map(|(namespace, included)| {
                            (namespace.to_string(), example(dir, included))
                        })
                        .collect(),
                ),
            )
        } else {
            (Some(format!("examples/{dir}/{file}")), None, None)
        }
    }

    /// The bagel model `file`, by path or as text.
    pub fn bagel_source(inline: bool, file: &str, includes: &[(&str, &str)]) -> Source {
        example_source(inline, "bagel", file, includes)
    }

    /// A tool's answer as JSON.
    pub fn json(text: &str) -> serde_json::Value {
        serde_json::from_str(text).expect("JSON")
    }

    /// Whether two numbers differ by at most `tolerance`.
    pub fn close(a: f64, b: f64, tolerance: f64) -> bool {
        (a - b).abs() <= tolerance
    }

    #[test]
    fn test_server_get_info() {
        let server = ForgeMcpServer::new();
        let info = server.get_info();
        assert_eq!(info.server_info.name, "forge");
        assert!(info.instructions.is_some());
        assert!(info.capabilities.tools.is_some());
    }

    /// The instructions every client shows the agent begin with when to use
    /// the tools (F-MCP-WHEN: with only what the tools are, five agents of
    /// five answered in their head), and name every tool, as many as there are.
    #[test]
    fn the_instructions_say_when_and_name_every_tool() {
        let server = ForgeMcpServer::new();
        let text = server.get_info().instructions.unwrap_or_default();
        assert!(
            text.starts_with("Use Forge whenever an answer rests on figures or assumptions"),
            "{text}"
        );
        assert!(text.contains("never calculate a result yourself"), "{text}");
        // What a model must not leave out (F-MCP-WHEN-PARTS: weak agents held
        // a range at its likely value, and left out the rival and the tree)
        assert!(
            text.contains("Model every part of the question: an input given as a range or as chances is an MC. distribution for simulate, never its likely value; a rival who answers your move is a game;"),
            "{text}"
        );
        assert!(text.contains("is decision-tree with vary."), "{text}");
        let tools = server.tool_router.list_all();
        // The list of tools is what follows the count, a word of its own
        let count = format!(". {} tools. ", tools.len());
        let list = text.split_once(count.as_str()).map_or("", |(_, list)| list);
        assert!(!list.is_empty(), "no '{count}' in {text}");
        let missing: Vec<String> = tools
            .iter()
            .map(|t| t.name.trim_start_matches("forge_").replace('_', "-"))
            .filter(|name| !list.contains(name.as_str()))
            .collect();
        assert_eq!(missing, Vec::<String>::new());
    }

    /// F-MCP-POINTS-TO-SKILL: the instructions are what an agent reads before
    /// any tool, so they send it to the skill where it has one
    #[test]
    fn the_instructions_point_to_the_forge_modelling_skill() {
        let text = ForgeMcpServer::new().get_info().instructions;
        let text = text.unwrap_or_default();
        assert!(
            text.contains(
                "If a forge-modelling skill is among your skills, read it before the first tool"
            ),
            "{text}"
        );
    }

    #[test]
    fn test_tool_count() {
        let server = ForgeMcpServer::new();
        let tools = server.tool_router.list_all();
        let count = tools.len();
        assert_eq!(count, 25, "Expected 25 tools, got {count}");
    }

    /// The list every client reads at the start of a session (T3-MCP-TOKENS):
    /// 27,661 bytes when it was shortened (30,262 before); about 27,990 with
    /// `forge_insights`, whose room came from `forge_game`'s description. A description
    /// longer than the ceiling says again what another part of the list
    /// already says: the schema's own docs, or a tool's.
    #[test]
    fn the_tool_list_stays_short() {
        let server = ForgeMcpServer::new();
        let list = serde_json::to_string(&server.tool_router.list_all()).expect("JSON");
        assert!(list.len() < 28_000, "{} bytes", list.len());
        // No field's doc repeats the long sentence of the shared ones
        assert!(!list.contains("directly or through another included file"));
    }

    /// Every tool is run by `call` from its JSON arguments, as `tools/call`
    /// runs it; arguments that are not its request, and a name that is no
    /// tool, say so
    #[test]
    fn every_tool_is_called_by_its_name() {
        let server = ForgeMcpServer::new();
        for tool in server.tools() {
            let refused = server.call(&tool.name, serde_json::json!("not arguments"));
            assert!(
                refused
                    .as_ref()
                    .is_err_and(|e| e.starts_with("Invalid parameters: ")),
                "{}: {refused:?}",
                tool.name
            );
        }
        assert_eq!(
            server.call("forge_nothing", serde_json::json!({})),
            Err("No tool forge_nothing".to_string())
        );
        // The tools the REST API has its own endpoints for, called here
        let starter = format!("{}/examples/starter.yaml", env!("CARGO_MANIFEST_DIR"));
        let file = serde_json::json!({"file_path": starter});
        assert!(server.call("forge_validate", file).is_ok());
        assert!(server
            .call(
                "forge_calculate",
                serde_json::json!({"file_path": starter, "dry_run": true})
            )
            .is_ok());
        assert!(server
            .call(
                "forge_audit",
                serde_json::json!({"file_path": starter, "variable": "plan.profit"})
            )
            .is_ok());
        assert!(server
            .call(
                "forge_export",
                serde_json::json!({"yaml_path": "nowhere.yaml"})
            )
            .is_err());
        assert!(server
            .call(
                "forge_import",
                serde_json::json!({"excel_path": "nowhere.xlsx", "yaml_path": "nowhere.yaml"})
            )
            .is_err());
    }

    /// `forge_goal_seek` and `forge_break_even` answer the cases of the
    /// audit lane as the commands do (the shared root finder): a root on
    /// `min`, the plan price between a quadratic's roots, a root below 0 for
    /// a positive input and a negative value. Figures by hand: the profit is
    /// 5,000 - fixed (12.5 - 7.5, times 1,000 units); -50 p^2 + 1,300 p - 7,500
    /// has its lower root at (1300 - sqrt(190000)) / 100 = 8.64110105645933
    #[test]
    fn the_seek_tools_find_roots_on_a_bound_between_roots_and_below_zero() {
        let line = "_forge_version: \"5.1.0\"\na:\n  units: 1000\n  price: 12.5\n  vc: 7.5\n  fixed: 10000\nr:\n  profit: {formula: \"=a.units * (a.price - a.vc) - a.fixed\"}\n";
        let quad = "_forge_version: \"5.1.0\"\na:\n  price: 10\nr:\n  demand: {formula: \"=1000 - 50 * a.price\"}\n  profit: {formula: \"=(a.price - 6) * r.demand - 1500\"}\n";
        let server = ForgeMcpServer::new();
        let solution = |tool: &str, args: serde_json::Value| {
            let said = server.call(tool, args);
            assert!(said.is_ok(), "{tool}: {said:?}");
            let answer = json(&said.unwrap_or_default());
            (
                answer["solution"].as_f64().unwrap_or(f64::NAN),
                answer["converged"].as_bool(),
            )
        };
        let cases = [
            (
                "forge_break_even",
                serde_json::json!({"content": line, "output": "r.profit", "vary": "a.fixed", "min": 5000, "max": 6000}),
                5000.0,
            ),
            (
                "forge_goal_seek",
                serde_json::json!({"content": line, "target": "r.profit", "value": 1000, "vary": "a.fixed", "min": 4000, "max": 6000}),
                4000.0,
            ),
            (
                "forge_break_even",
                serde_json::json!({"content": quad, "output": "r.profit", "vary": "a.price"}),
                8.641_101_056_459_33,
            ),
            (
                "forge_goal_seek",
                serde_json::json!({"content": line, "target": "r.profit", "value": 6000, "vary": "a.fixed"}),
                -1000.0,
            ),
            (
                "forge_goal_seek",
                serde_json::json!({"content": line, "target": "r.profit", "value": -500, "vary": "a.fixed"}),
                5500.0,
            ),
        ];
        for (tool, args, want) in cases {
            let (got, converged) = solution(tool, args.clone());
            assert!(
                converged == Some(true) && (got - want).abs() < 1e-3,
                "{tool} {args}: {got}, by hand {want}"
            );
        }
    }

    #[test]
    fn test_tool_names() {
        let server = ForgeMcpServer::new();
        let tools = server.tool_router.list_all();
        let names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();

        // Core tools
        assert!(names.contains(&"forge_validate"));
        assert!(names.contains(&"forge_calculate"));
        assert!(names.contains(&"forge_edit"));
        assert!(names.contains(&"forge_audit"));
        assert!(names.contains(&"forge_export"));
        assert!(names.contains(&"forge_import"));
        // Financial analysis tools
        assert!(names.contains(&"forge_sensitivity"));
        assert!(names.contains(&"forge_goal_seek"));
        assert!(names.contains(&"forge_break_even"));
        assert!(names.contains(&"forge_variance"));
        assert!(names.contains(&"forge_compare"));
        // Analysis engine tools
        assert!(names.contains(&"forge_simulate"));
        assert!(names.contains(&"forge_scenarios"));
        assert!(names.contains(&"forge_decision_tree"));
        assert!(names.contains(&"forge_real_options"));
        assert!(names.contains(&"forge_tornado"));
        assert!(names.contains(&"forge_bootstrap"));
        assert!(names.contains(&"forge_bayesian"));
        assert!(names.contains(&"forge_game"));
        assert!(names.contains(&"forge_insights"));
        // Discovery tools
        assert!(names.contains(&"forge_schema"));
        assert!(names.contains(&"forge_functions"));
        assert!(names.contains(&"forge_templates"));
        assert!(names.contains(&"forge_examples"));
    }

    #[test]
    fn test_tool_schemas_are_objects() {
        let server = ForgeMcpServer::new();
        let tools = server.tool_router.list_all();

        for tool in &tools {
            assert_eq!(
                tool.input_schema.get("type").and_then(|v| v.as_str()),
                Some("object"),
                "Tool {} schema missing type: object",
                tool.name
            );
        }
    }
}

#[cfg(all(test, unix))] // the tests use symbolic links
mod root_tests {
    //! `forge mcp --root DIR` (T1-MCP-ROOT): a path outside DIR is refused, for
    //! reading and for writing, through `..`, a symbolic link or an included file.
    //! Without a root nothing changes.
    use crate::mcp::types::{ExportRequest, ImportRequest, ValidateRequest, VarianceRequest};

    use super::*;
    use crate::path_root::Root;
    use rmcp::handler::server::wrapper::Parameters;
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::{Path, PathBuf};
    use tempfile::TempDir;

    const MODEL: &str = "_forge_version: \"5.1.0\"\na:\n  x: 2\n  y: {formula: \"=a.x * 3\"}\n";

    /// `models/` is the root; `secret/` is beside it, outside.
    struct Folders {
        _base: TempDir,
        root: PathBuf,
        secret: PathBuf,
    }

    fn folders() -> Folders {
        let base = TempDir::new().unwrap();
        let root = base.path().join("models");
        let secret = base.path().join("secret");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&secret).unwrap();
        fs::write(root.join("m.yaml"), MODEL).unwrap();
        fs::write(secret.join("s.yaml"), MODEL).unwrap();
        // A link to a file outside, and a link to the folder outside
        symlink(secret.join("s.yaml"), root.join("link.yaml")).unwrap();
        symlink(&secret, root.join("out")).unwrap();
        // A model inside that includes a file outside
        fs::write(
            root.join("inc.yaml"),
            format!("{MODEL}_includes:\n  - file: ../secret/s.yaml\n    as: s\n"),
        )
        .unwrap();
        Folders {
            root,
            secret,
            _base: base,
        }
    }

    fn server(f: &Folders) -> ForgeMcpServer {
        ForgeMcpServer::new().with_root(Root::new(&f.root).unwrap())
    }

    fn s(path: &Path) -> String {
        path.to_str().unwrap().to_string()
    }

    fn validate(server: &ForgeMcpServer, path: &str) -> Result<String, String> {
        server.validate(Parameters(ValidateRequest {
            markdown: None,
            file_path: Some(path.to_string()),
            content: None,
            includes: None,
        }))
    }

    fn export(server: &ForgeMcpServer, yaml: &str, excel: &str) -> Result<String, String> {
        server.export(Parameters(ExportRequest {
            yaml_path: Some(yaml.to_string()),
            content: None,
            includes: None,
            excel_path: Some(excel.to_string()),
        }))
    }

    fn refused(result: Result<String, String>) -> String {
        let err = result.expect_err("a path outside the root must be refused");
        assert!(err.contains("outside"), "says why: {err}");
        err
    }

    #[test]
    fn a_model_inside_the_root_is_read_by_full_or_relative_path() {
        let f = folders();
        let server = server(&f);
        validate(&server, &s(&f.root.join("m.yaml"))).unwrap();
        validate(&server, "m.yaml").unwrap();
    }

    #[test]
    fn a_model_outside_the_root_is_refused() {
        let f = folders();
        let err = refused(validate(&server(&f), &s(&f.secret.join("s.yaml"))));
        assert!(err.contains("--root"), "names the setting: {err}");
    }

    #[test]
    fn dot_dot_cannot_leave_the_root() {
        let f = folders();
        let server = server(&f);
        refused(validate(&server, "../secret/s.yaml"));
        refused(validate(&server, &s(&f.root.join("../secret/s.yaml"))));
        // Through a folder that does not exist, too
        refused(validate(&server, "missing/../../secret/s.yaml"));
    }

    #[test]
    fn a_symbolic_link_cannot_leave_the_root() {
        let f = folders();
        let server = server(&f);
        refused(validate(&server, "link.yaml"));
        refused(validate(&server, "out/s.yaml"));
    }

    #[test]
    fn an_included_file_outside_the_root_is_refused() {
        let f = folders();
        let err = refused(validate(&server(&f), "inc.yaml"));
        assert!(err.contains("s.yaml"), "names the included file: {err}");
    }

    #[test]
    fn export_cannot_write_outside_the_root() {
        let f = folders();
        let server = server(&f);
        refused(export(&server, "m.yaml", &s(&f.secret.join("x.xlsx"))));
        refused(export(&server, "m.yaml", "../secret/x.xlsx"));
        refused(export(&server, "m.yaml", "out/x.xlsx"));
        assert!(!f.secret.join("x.xlsx").exists(), "nothing written outside");
        export(&server, "m.yaml", "m.xlsx").unwrap();
        assert!(f.root.join("m.xlsx").exists(), "relative to the root");
    }

    #[test]
    fn a_link_where_the_file_will_be_written_cannot_leave_the_root() {
        let f = folders();
        // A link that points outside to a file that does not exist yet
        symlink(f.secret.join("new.xlsx"), f.root.join("dangling.xlsx")).unwrap();
        refused(export(&server(&f), "m.yaml", "dangling.xlsx"));
        assert!(!f.secret.join("new.xlsx").exists());
    }

    #[test]
    fn import_cannot_read_or_write_outside_the_root() {
        let f = folders();
        let server = server(&f);
        export(&server, "m.yaml", "m.xlsx").unwrap();
        fs::copy(f.root.join("m.xlsx"), f.secret.join("m.xlsx")).unwrap();
        let import = |excel: &str, yaml: &str| {
            server.import(Parameters(ImportRequest {
                excel_path: excel.to_string(),
                yaml_path: yaml.to_string(),
            }))
        };
        refused(import(&s(&f.secret.join("m.xlsx")), "back.yaml"));
        refused(import("m.xlsx", &s(&f.secret.join("back.yaml"))));
        assert!(
            !f.secret.join("back.yaml").exists(),
            "nothing written outside"
        );
        import("m.xlsx", "back.yaml").unwrap();
        assert!(f.root.join("back.yaml").exists());
    }

    #[test]
    fn both_files_of_a_variance_are_checked() {
        let f = folders();
        let result = server(&f).variance(Parameters(VarianceRequest {
            budget_path: Some("m.yaml".into()),
            budget_content: None,
            actual_path: Some(s(&f.secret.join("s.yaml"))),
            actual_content: None,
            includes: None,
            threshold: None,
        }));
        refused(result);
    }

    #[test]
    fn inline_content_still_works_with_a_root() {
        let f = folders();
        server(&f)
            .validate(Parameters(ValidateRequest {
                markdown: None,
                file_path: None,
                content: Some(MODEL.into()),
                includes: None,
            }))
            .unwrap();
    }

    #[test]
    fn without_a_root_nothing_changes() {
        let f = folders();
        validate(&ForgeMcpServer::new(), &s(&f.secret.join("s.yaml"))).unwrap();
    }

    #[test]
    fn the_server_tells_the_agent_where_files_must_be() {
        let f = folders();
        let info = server(&f).get_info();
        let text = info.instructions.unwrap_or_default();
        let root = f.root.canonicalize().unwrap();
        assert!(text.contains(&s(&root)), "{text}");
    }

    #[test]
    fn a_root_that_is_not_a_folder_is_refused_at_start() {
        let f = folders();
        assert!(Root::new(&f.root.join("m.yaml")).is_err());
        assert!(Root::new(&f.root.join("missing")).is_err());
    }

    #[test]
    fn an_include_of_an_include_outside_the_root_is_refused() {
        let f = folders();
        fs::write(
            f.root.join("outer.yaml"),
            format!("{MODEL}_includes:\n  - file: inc.yaml\n    as: inner\n"),
        )
        .unwrap();
        refused(validate(&server(&f), "outer.yaml"));
    }

    #[test]
    fn a_document_of_a_multi_document_model_cannot_include_outside() {
        let f = folders();
        let second = "_forge_version: \"5.1.0\"\n_includes:\n  - file: ../secret/s.yaml\n    as: s\nb:\n  z: 1\n";
        fs::write(
            f.root.join("multi.yaml"),
            format!("---\n{MODEL}---\n{second}"),
        )
        .unwrap();
        refused(validate(&server(&f), "multi.yaml"));
    }

    /// A tool that panics, the way a bug in the engine would, fails its call
    /// with an error that says so, and the server answers the next call
    /// (ADR-089). Before, the panic ended the task and the client waited
    /// for an answer that never came.
    #[test]
    fn a_tool_that_panics_fails_its_call_and_the_server_answers_the_next() {
        let mut server = ForgeMcpServer::new();
        server
            .tool_router
            .add_route(rmcp::handler::server::router::tool::ToolRoute::new_dyn(
                rmcp::model::Tool::new("forge_boom", "Panics", serde_json::Map::new()),
                |_call| {
                    panic!(
                        "the engine met a bug in {}",
                        std::hint::black_box("model.yaml")
                    )
                },
            ));
        let mut session = crate::mcp::Session::start_with(server);
        let answer: serde_json::Value =
            serde_json::from_str(&session.call(1, "forge_boom", &serde_json::json!({}))).unwrap();
        assert_eq!(
            answer["error"]["message"],
            "forge_boom stopped on a bug in Forge (the engine met a bug in model.yaml). The \
             server goes on serving; please report the request at \
             https://github.com/mollendorff-ai/forge/issues",
            "{answer}"
        );
        let next: serde_json::Value =
            serde_json::from_str(&session.call(2, "forge_functions", &serde_json::json!({})))
                .unwrap();
        assert!(next["result"].is_object(), "{next}");
        assert!(session.is_serving());
    }
}
