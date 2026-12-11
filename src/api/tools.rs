//! Every MCP tool over REST (ADR-081); the document of the API is `openapi`.
//!
//! An MCP tool that has no endpoint of its own is served at
//! `POST /api/v1/<name>` (`forge_goal_seek` at `/api/v1/goal-seek`): the body
//! is the tool's arguments, as `tools/call` takes them, and the answer is the
//! tool's JSON in `data`. The endpoint runs the tool itself
//! ([`ForgeMcpServer::call`]), so the two surfaces share the request type, the
//! method and the command's core function. The routes and the document are
//! made from the tool list, so a new tool gets both with nothing else to
//! write.

use std::sync::Arc;

use axum::{
    body::Bytes,
    extract::{FromRequest, Request},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use uuid::Uuid;

use super::handlers::ApiResponse;
use super::server::AppState;
use crate::mcp::ForgeMcpServer;

/// The endpoints written before every tool had one, which keep their own
/// requests and answers (ADR-081, decision 4)
pub const OWN: [&str; 5] = ["validate", "calculate", "audit", "export", "import"];

/// The path of a tool's endpoint: `forge_goal_seek` is `/api/v1/goal-seek`
#[must_use]
pub fn path_of(tool: &str) -> String {
    format!(
        "/api/v1/{}",
        tool.trim_start_matches("forge_").replace('_', "-")
    )
}

/// The tools served through [`ForgeMcpServer::call`]: all of them but those
/// whose path is one of [`OWN`]
#[must_use]
pub fn served(server: &ForgeMcpServer) -> Vec<rmcp::model::Tool> {
    let own: Vec<String> = OWN.iter().map(|name| format!("/api/v1/{name}")).collect();
    server
        .tools()
        .into_iter()
        .filter(|tool| !own.contains(&path_of(&tool.name)))
        .collect()
}

/// A route for each served tool, each running it on `server`
pub fn routes(server: &ForgeMcpServer) -> Router<Arc<AppState>> {
    let shared = Arc::new(server.clone());
    served(server)
        .into_iter()
        .fold(Router::new(), |router, tool| {
            let server = Arc::clone(&shared);
            let name = tool.name.to_string();
            router.route(
                &path_of(&name),
                post(move |body: Bytes| answer(server, name, body)),
            )
        })
}

/// What a served tool answers: `{success: true, request_id, data}` with the
/// tool's JSON; a body that is not JSON is 400, and a tool that fails, or
/// arguments that are not its request, 422 with the tool's message
async fn answer(server: Arc<ForgeMcpServer>, name: String, body: Bytes) -> Response {
    let arguments = match arguments(&body) {
        Ok(arguments) => arguments,
        Err(refused) => return refused.into_response(),
    };
    // A tool reads files and calculates: it runs off the server's threads
    let outcome = off_thread(Box::new(move || server.call(&name, arguments))).await;
    match outcome {
        Ok(text) => {
            let data: Value = serde_json::from_str(&text)
                .expect("every tool answers JSON (the parity test reads each one)");
            Json(ApiResponse::ok(data)).into_response()
        },
        Err(message) => failed(StatusCode::UNPROCESSABLE_ENTITY, &message),
    }
}

/// Why a body was refused: the status, and what `error` says
struct Refusal(StatusCode, String);

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        failed(self.0, &self.1)
    }
}

/// A body's JSON, whatever its `Content-Type` says.
///
/// `curl -d` sends `application/x-www-form-urlencoded`. No body is no
/// arguments, as for a tool that takes none, and a body that is not JSON
/// is 400.
fn arguments(body: &Bytes) -> Result<Value, Refusal> {
    if body.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_slice(body).map_err(|_| {
        Refusal(
            StatusCode::BAD_REQUEST,
            "The body is not JSON: send the tool's arguments as an object".to_string(),
        )
    })
}

/// The request of an endpoint of its own, read as a tool's arguments are.
///
/// Validate, calculate, audit, export and import read their body with or
/// without `Content-Type: application/json`, and refuse it as
/// `{success: false, error}`: 400 when it is not JSON, 422 when it is not
/// the request, with the message MCP gives for arguments that are not a
/// tool's (ADR-081, addendum of 2026-12-08).
pub struct Arguments<T>(pub T);

impl<T: DeserializeOwned> FromRequest<Arc<AppState>> for Arguments<T> {
    type Rejection = Response;

    async fn from_request(request: Request, state: &Arc<AppState>) -> Result<Self, Response> {
        let value = read(request, state)
            .await
            .map_err(IntoResponse::into_response)?;
        serde_json::from_value(value)
            .map(Self)
            .map_err(|e| invalid(&e))
    }
}

/// A request's body as JSON: one that cannot be read (over 2 MB, or cut
/// off) is refused with axum's status and message in the same shape, and
/// the rest as [`arguments`]
async fn read(request: Request, state: &Arc<AppState>) -> Result<Value, Refusal> {
    let body = Bytes::from_request(request, state)
        .await
        .map_err(|rejection| Refusal(rejection.status(), rejection.body_text()))?;
    arguments(&body)
}

/// JSON that is not an endpoint's request: 422, as MCP says it
fn invalid(error: &serde_json::Error) -> Response {
    failed(
        StatusCode::UNPROCESSABLE_ENTITY,
        &format!("Invalid parameters: {error}"),
    )
}

/// Run `work` on a blocking thread. A panic there goes on as the same panic,
/// its message whole, to the server's `CatchPanicLayer` (ADR-089).
///
/// One type of work, not a generic one, so the coverage of its one copy is
/// that of every call.
async fn off_thread(
    work: Box<dyn FnOnce() -> Result<String, String> + Send>,
) -> Result<String, String> {
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|failure| std::panic::resume_unwind(failure.into_panic()))
}

/// Run `work`, an endpoint's answer, on a blocking thread, as [`off_thread`]
/// runs a tool: a calculation holds one of the runtime's few worker threads
/// no longer, so `/health` answers while the slow ones run. A panic goes on
/// as the same panic, to the server's `CatchPanicLayer`.
pub(super) async fn off_response(work: Box<dyn FnOnce() -> Response + Send>) -> Response {
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|failure| std::panic::resume_unwind(failure.into_panic()))
}

/// An answer that says why nothing was done
pub(super) fn failed(status: StatusCode, error: &str) -> Response {
    (
        status,
        Json(json!({
            "success": false,
            "request_id": Uuid::new_v4().to_string(),
            "error": error,
        })),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::server::{build_router, ApiConfig};
    use axum::body::Body;
    use axum::http::{header, Method, Request};
    use tower::ServiceExt;

    /// An example model's full path
    fn example(name: &str) -> String {
        format!("{}/examples/{name}", env!("CARGO_MANIFEST_DIR"))
    }

    /// What `router` answers to `method path` with `body`: its status and JSON
    async fn send(router: &Router, method: Method, path: &str, body: &str) -> (StatusCode, Value) {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(path)
                    .header(header::HOST, "localhost")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(body.to_string()))
                    .expect("a request"),
            )
            .await
            .expect("the router answers");
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("a body");
        (status, serde_json::from_slice(&bytes).unwrap_or_default())
    }

    /// Arguments for each served tool, for a run that succeeds
    fn arguments() -> Vec<(&'static str, Value)> {
        let starter = example("starter.yaml");
        vec![
            (
                "forge_edit",
                json!({"file_path": starter, "dry_run": true,
                "changes": [{"op": "set_value", "path": "plan.price", "value": 45}]}),
            ),
            (
                "forge_sensitivity",
                json!({"file_path": starter, "vary": "plan.price",
                "range": "30,50,10", "output": "plan.profit"}),
            ),
            (
                "forge_goal_seek",
                json!({"file_path": starter, "target": "plan.profit",
                "value": 0, "vary": "plan.price"}),
            ),
            (
                "forge_break_even",
                json!({"file_path": starter, "output": "plan.profit",
                "vary": "plan.price"}),
            ),
            (
                "forge_variance",
                json!({"budget_path": example("variance.yaml"),
                "actual_path": example("variance.yaml")}),
            ),
            (
                "forge_compare",
                json!({"file_path": example("scenarios.yaml"),
                "scenarios": ["base_case", "bull_case"]}),
            ),
            (
                "forge_scenarios",
                json!({"file_path": example("scenarios.yaml")}),
            ),
            (
                "forge_elasticity",
                json!({"file_path": example("tornado.yaml"), "output_var": "valuation.npv"}),
            ),
            (
                "forge_tornado",
                json!({"file_path": example("tornado.yaml")}),
            ),
            (
                "forge_game",
                json!({"file_path": example("games/stag-hunt.yaml")}),
            ),
            (
                "forge_insights",
                json!({"file_path": example("bagel/bagel.yaml")}),
            ),
            (
                "forge_simulate",
                json!({"file_path": example("monte-carlo.yaml"),
                "iterations": 200, "seed": 7}),
            ),
            (
                "forge_decision_tree",
                json!({"file_path": example("decision-tree.yaml")}),
            ),
            (
                "forge_real_options",
                json!({"file_path": example("real-options.yaml")}),
            ),
            (
                "forge_bootstrap",
                json!({"file_path": example("bootstrap.yaml"),
                "iterations": 200, "seed": 7}),
            ),
            (
                "forge_bayesian",
                json!({"file_path": example("bayesian.yaml")}),
            ),
            ("forge_schema", json!({})),
            ("forge_functions", json!({})),
            ("forge_templates", json!({})),
            ("forge_examples", json!({"name": "starter"})),
        ]
    }

    /// `value` without the time a run took, which differs from run to run
    fn untimed(mut value: Value) -> Value {
        if let Some(map) = value.as_object_mut() {
            map.remove("execution_time_ms");
            for inner in map.values_mut() {
                *inner = untimed(inner.take());
            }
        }
        value
    }

    /// Each served tool's endpoint answers what its MCP tool answers, its
    /// JSON in `data` (a failure's message is `a_failure_says_why...`)
    #[tokio::test]
    async fn every_tool_has_an_endpoint_that_answers_what_the_tool_answers() {
        let server = ForgeMcpServer::new();
        let router = build_router(&ApiConfig::default()).expect("the default starts");
        let tools: Vec<String> = served(&server).iter().map(|t| t.name.to_string()).collect();
        let named: Vec<String> = arguments().iter().map(|(n, _)| (*n).to_string()).collect();
        let (mut a, mut b) = (tools.clone(), named);
        a.sort();
        b.sort();
        assert_eq!(
            a, b,
            "every served tool, and only those, has arguments here"
        );
        // The five endpoints of their own are not served again
        assert_eq!(tools.len() + OWN.len(), server.tools().len());
        // Every one of these runs succeeds, and the endpoint answers the same
        for (name, args) in arguments() {
            let tool = server.call(name, args.clone());
            assert!(tool.is_ok(), "{name}: {tool:?}");
            let text = tool.unwrap_or_default();
            let (status, body) =
                send(&router, Method::POST, &path_of(name), &args.to_string()).await;
            assert_eq!(status, StatusCode::OK, "{name}: {body}");
            assert_eq!(body["success"], true);
            assert_eq!(
                untimed(body["data"].clone()),
                untimed(serde_json::from_str::<Value>(&text).unwrap_or_default()),
                "{name}"
            );
        }
    }

    /// `plan` over REST (ADR-076, addendum of 2026-11-26): a served tool
    /// takes it as its MCP tool does, and the audit's own endpoint too; on a
    /// launch whose price is uncertain and planned at 20, 20 x 100
    #[tokio::test]
    async fn the_what_if_endpoints_take_plan() {
        let router = build_router(&ApiConfig::default()).expect("the default starts");
        let launch = crate::cli::commands::LAUNCH;
        let body = |plan: bool, extra: Value| {
            let mut body = json!({"content": launch, "plan": plan});
            body.as_object_mut()
                .expect("an object")
                .extend(extra.as_object().cloned().unwrap_or_default());
            body.to_string()
        };
        let tornado = |plan| body(plan, json!({}));
        let (status, answer) = send(&router, Method::POST, "/api/v1/tornado", &tornado(true)).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        assert_eq!(answer["data"]["base_value"], 2000.0, "{answer}");
        let (status, refused) =
            send(&router, Method::POST, "/api/v1/tornado", &tornado(false)).await;
        assert_ne!(status, StatusCode::OK, "{refused}");
        assert!(refused.to_string().contains("plan: true"), "{refused}");

        let street = |plan: bool| {
            json!({"content": "_forge_version: \"5.5.0\"\ns:\n  value: 0.3\n  formula: \"=MC.PERT(0.1, 0.3, 0.5)\"\ngames:\n  g:\n    players: [me, you]\n    strategies: [a, b]\n    symmetric: true\n    payoffs:\n      a: {a: =1 - s, b: 0}\n      b: {a: 0, b: 0.5}\n", "plan": plan})
            .to_string()
        };
        let (status, answer) = send(&router, Method::POST, "/api/v1/game", &street(true)).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        assert_eq!(answer["data"][0]["kind"], "table", "{answer}");
        let (status, refused) = send(&router, Method::POST, "/api/v1/game", &street(false)).await;
        assert_ne!(status, StatusCode::OK, "{refused}");
        assert!(refused.to_string().contains("plan: true"), "{refused}");

        let audit = |plan| body(plan, json!({"variable": "outputs.profit"}));
        let (_, answer) = send(&router, Method::POST, "/api/v1/audit", &audit(true)).await;
        let result = &answer["data"]["result"];
        assert_eq!(result["calculated_value"], 2000.0, "{answer}");
        assert!(
            result.get("calculation_error").is_none_or(Value::is_null),
            "{answer}"
        );
        let (_, answer) = send(&router, Method::POST, "/api/v1/audit", &audit(false)).await;
        let error = answer["data"]["result"]["calculation_error"].to_string();
        assert!(error.contains("plan: true"), "{answer}");
    }

    #[tokio::test]
    async fn a_failure_says_why_with_its_status() {
        let router = build_router(&ApiConfig::default()).expect("the default starts");
        // A model that is not there: the tool's message
        let (status, body) = send(
            &router,
            Method::POST,
            "/api/v1/goal-seek",
            r#"{"file_path": "nowhere.yaml", "target": "a", "value": 0, "vary": "b"}"#,
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body["success"], false);
        assert!(
            body["error"]
                .as_str()
                .unwrap_or_default()
                .starts_with("Goal seek failed: "),
            "{body}"
        );
        assert!(body["request_id"].is_string());
        // Arguments that are not the tool's
        let (status, body) = send(
            &router,
            Method::POST,
            "/api/v1/goal-seek",
            r#"{"target": 1}"#,
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(
            body["error"]
                .as_str()
                .unwrap_or_default()
                .starts_with("Invalid parameters: "),
            "{body}"
        );
        // A body that is not JSON
        let (status, body) = send(&router, Method::POST, "/api/v1/schema", "version: v5").await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            body["error"],
            "The body is not JSON: send the tool's arguments as an object"
        );
        // No body: no arguments
        let (status, body) = send(&router, Method::POST, "/api/v1/functions", "").await;
        assert_eq!(status, StatusCode::OK);
        assert!(body["data"]["categories"].is_array(), "{body}");
    }

    /// The endpoints of their own fail as their tools do (ADR-081, addendum
    /// of 2026-12-08): 422 with the message MCP's tool fails with, where
    /// they answered 200 with `success: true` and a flag false
    #[tokio::test]
    async fn an_endpoint_of_its_own_fails_with_its_tools_message() {
        let router = build_router(&ApiConfig::default()).expect("the default starts");
        let server = ForgeMcpServer::new();
        for (path, tool, body) in [
            (
                "validate",
                "forge_validate",
                json!({"file_path": "nowhere.yaml"}),
            ),
            (
                "calculate",
                "forge_calculate",
                json!({"file_path": "nowhere.yaml"}),
            ),
            (
                "audit",
                "forge_audit",
                json!({"file_path": "nowhere.yaml", "variable": "a.b"}),
            ),
            (
                "export",
                "forge_export",
                json!({"yaml_path": "nowhere.yaml", "excel_path": "nowhere.xlsx"}),
            ),
            (
                "import",
                "forge_import",
                json!({"excel_path": "nowhere.xlsx", "yaml_path": "nowhere.yaml"}),
            ),
        ] {
            let said = server.call(tool, body.clone()).expect_err("the tool fails");
            let (status, answer) = send(
                &router,
                Method::POST,
                &format!("/api/v1/{path}"),
                &body.to_string(),
            )
            .await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{path}: {answer}");
            assert_eq!(answer["success"], false, "{path}");
            assert_eq!(answer["error"], said, "{path}");
            assert!(answer["request_id"].is_string(), "{path}");
        }
    }

    /// The endpoints of their own read their body as the tools' endpoints do:
    /// with no `Content-Type`, as `curl -d` sends it; a body that is not JSON
    /// is 400, and JSON that is not the request 422, each `{success: false}`
    #[tokio::test]
    async fn an_endpoint_of_its_own_reads_its_body_as_a_tools() {
        let router = build_router(&ApiConfig::default()).expect("the default starts");
        let starter = example("starter.yaml");
        let plain = Request::builder()
            .method(Method::POST)
            .uri("/api/v1/validate")
            .header(header::HOST, "localhost")
            .body(Body::from(json!({ "file_path": starter }).to_string()))
            .expect("a request");
        let response = router.clone().oneshot(plain).await.expect("an answer");
        assert_eq!(response.status(), StatusCode::OK);
        for path in OWN {
            let path = format!("/api/v1/{path}");
            let (status, answer) = send(&router, Method::POST, &path, "file_path: m.yaml").await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{path}");
            assert_eq!(
                answer["error"],
                "The body is not JSON: send the tool's arguments as an object"
            );
            let (status, answer) = send(&router, Method::POST, &path, r#"{"content": 1}"#).await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{path}");
            assert!(
                answer["error"]
                    .as_str()
                    .is_some_and(|e| e.starts_with("Invalid parameters: ")),
                "{path}: {answer}"
            );
        }
    }

    /// A body is parsed into JSON values and then a request's own type, never
    /// a type the body names. What a hostile body can do is bounded and held
    /// here: 2 MB at most (`a_body_over_the_limit_is_answered_in_the_envelope`),
    /// and nesting of 128 levels or more (`serde_json`'s limit) is refused
    /// with 400, not a stack overflow, on an endpoint of its own and a tool's
    /// alike
    #[tokio::test]
    async fn a_body_nested_past_the_limit_is_refused_not_followed() {
        let router = build_router(&ApiConfig::default()).expect("the default starts");
        let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
        for path in ["/api/v1/validate", "/api/v1/functions"] {
            let (status, answer) = send(&router, Method::POST, path, &deep).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{path}");
            assert_eq!(
                answer["error"],
                "The body is not JSON: send the tool's arguments as an object"
            );
        }
        let just_inside = format!("{}{}", "[".repeat(127), "]".repeat(127));
        let (status, answer) = send(&router, Method::POST, "/api/v1/validate", &just_inside).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{answer}");
        assert!(
            answer["error"]
                .as_str()
                .is_some_and(|e| e.starts_with("Invalid parameters: ")),
            "{answer}"
        );
    }

    #[tokio::test]
    async fn the_token_and_the_root_hold_for_every_tool() {
        let folder = tempfile::tempdir().expect("a folder");
        let config = ApiConfig {
            token: Some("secret".to_string()),
            root: Some(folder.path().to_path_buf()),
            ..ApiConfig::default()
        };
        let router = build_router(&config).expect("a token and a root start");
        let body = json!({"file_path": example("starter.yaml"), "target": "plan.profit",
            "value": 0, "vary": "plan.price"})
        .to_string();
        let (status, _) = send(&router, Method::POST, "/api/v1/goal-seek", &body).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let response = router
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/goal-seek")
                    .header(header::HOST, "localhost")
                    .header(header::AUTHORIZATION, "Bearer secret")
                    .body(Body::from(body))
                    .expect("a request"),
            )
            .await
            .expect("the router answers");
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("a body");
        let body: Value = serde_json::from_slice(&bytes).unwrap_or_default();
        assert!(
            body["error"]
                .as_str()
                .unwrap_or_default()
                .contains("outside"),
            "{body}"
        );
    }

    #[tokio::test]
    async fn the_root_and_the_version_list_every_endpoint() {
        let router = build_router(&ApiConfig::default()).expect("the default starts");
        let (_, root) = send(&router, Method::GET, "/", "").await;
        let endpoints = root["data"]["endpoints"].as_array().expect("endpoints");
        let goal = endpoints
            .iter()
            .find(|e| e["path"] == "/api/v1/goal-seek")
            .expect("goal seek");
        assert_eq!(goal["method"], "POST");
        assert!(
            !goal["description"]
                .as_str()
                .unwrap_or_default()
                .ends_with('.'),
            "{goal}"
        );
        assert!(endpoints
            .iter()
            .any(|e| e["path"] == "/api/v1/openapi.json"));
        let (_, version) = send(&router, Method::GET, "/version", "").await;
        let features = version["data"]["features"].as_array().expect("features");
        assert_eq!(features.len(), ForgeMcpServer::new().tools().len());
        assert!(features.iter().any(|f| f == "decision-tree"));
    }

    /// A tool that panics on its blocking thread panics on with its own
    /// message, which the server's layer then answers (ADR-089), not with a
    /// second panic that wraps it
    #[tokio::test]
    async fn a_panic_off_the_thread_goes_on_with_its_own_message() {
        use futures_util::FutureExt;
        let ok = off_thread(Box::new(|| Ok("{}".to_string()))).await;
        assert_eq!(ok, Ok("{}".to_string()));
        let panic = std::panic::AssertUnwindSafe(off_thread(Box::new(|| {
            panic!("the engine met a bug in {}", std::hint::black_box("m"))
        })))
        .catch_unwind()
        .await
        .expect_err("it panics");
        assert_eq!(
            panic.downcast_ref::<String>().map(String::as_str),
            Some("the engine met a bug in m")
        );
    }

    /// An endpoint that panics on its blocking thread goes on with its own
    /// message, as a tool does
    #[tokio::test]
    async fn an_endpoint_that_panics_off_the_thread_goes_on_with_its_own_message() {
        use futures_util::FutureExt;
        let ok = off_response(Box::new(|| StatusCode::NO_CONTENT.into_response())).await;
        assert_eq!(ok.status(), StatusCode::NO_CONTENT);
        let panic = std::panic::AssertUnwindSafe(off_response(Box::new(|| {
            panic!("the engine met a bug in {}", std::hint::black_box("m"))
        })))
        .catch_unwind()
        .await
        .expect_err("it panics");
        assert_eq!(
            panic.downcast_ref::<String>().map(String::as_str),
            Some("the engine met a bug in m")
        );
    }

    // Blind cases: written by a fresh agent (Sonnet 5.5) on 2026-12-08 from
    // the roadmap item, ADR-081's decision and its addendum of 2026-12-08 and
    // `forge serve --help` alone, numbered as it numbered them. Field names it
    // marked as guesses are kept as it wrote them; its placeholder fixtures
    // are filled (A a copy of starter.yaml, C a stored value out of date).
    // The maintainer ruled on 2026-12-08 on the cases that failed: export
    // reads file_path as yaml_path and refuses a field it does not know, so
    // case 6's message is that refusal; import's fields are excel_path and
    // yaml_path, which its cases 7, 9, 11 and 19 now send; a failure is answered in
    // the envelope with the token too (case 20); and serde_json refuses
    // nesting from 128 levels, so case 18's deepest accepted body is 127.

    /// What `router` answers to a POST of `body` to `path`, with `content_type`
    /// (none if `None`) and `extra` headers: its status and JSON
    async fn raw(
        router: &Router,
        path: &str,
        content_type: Option<&str>,
        extra: &[(header::HeaderName, &str)],
        body: String,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(Method::POST)
            .uri(path)
            .header(header::HOST, "localhost");
        if let Some(kind) = content_type {
            request = request.header(header::CONTENT_TYPE, kind);
        }
        for (name, value) in extra {
            request = request.header(name, *value);
        }
        let response = router
            .clone()
            .oneshot(request.body(Body::from(body)).expect("a request"))
            .await
            .expect("the router answers");
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("a body");
        (status, serde_json::from_slice(&bytes).unwrap_or_default())
    }

    /// The fixtures: A a model that passes, B not YAML, C a stored value out
    /// of date, D a file that is not there
    struct Fixtures {
        dir: tempfile::TempDir,
        ok: String,
        broken: String,
        stale: String,
        nope: String,
    }

    fn fixtures() -> Fixtures {
        let dir = tempfile::tempdir().expect("a folder");
        let at = |name: &str| dir.path().join(name).display().to_string();
        let (ok, broken, stale, nope) = (
            at("ok.yaml"),
            at("broken.yaml"),
            at("stale.yaml"),
            at("nope.yaml"),
        );
        std::fs::copy(example("starter.yaml"), &ok).expect("a copy");
        std::fs::write(&broken, "this: is: [not valid yaml").expect("a file");
        std::fs::write(
            &stale,
            "_forge_version: \"5.0.0\"\ninputs:\n  a:\n    value: 2\n    formula: null\n\
             outputs:\n  b:\n    value: 5\n    formula: \"=a * 2\"\n",
        )
        .expect("a file");
        std::fs::write(dir.path().join("broken.xlsx"), "not a workbook").expect("a file");
        Fixtures {
            dir,
            ok,
            broken,
            stale,
            nope,
        }
    }

    impl Fixtures {
        fn at(&self, name: &str) -> String {
            self.dir.path().join(name).display().to_string()
        }

        /// Case 11's body for each endpoint, for a run that succeeds
        fn good(&self) -> Vec<(&'static str, Value)> {
            vec![
                ("validate", json!({"file_path": self.ok})),
                ("calculate", json!({"file_path": self.ok})),
                (
                    "audit",
                    json!({"file_path": self.ok, "variable": "plan.profit"}),
                ),
                (
                    "export",
                    json!({"file_path": self.ok, "excel_path": self.at("out.xlsx")}),
                ),
                (
                    "import",
                    json!({"excel_path": self.at("out.xlsx"), "yaml_path": self.at("back.yaml")}),
                ),
            ]
        }
    }

    /// A failure in the envelope: `{success: false, request_id, error}`, no `data`
    fn is_failure(answer: &Value) -> bool {
        answer["success"] == false
            && answer["request_id"]
                .as_str()
                .is_some_and(|id| !id.is_empty())
            && answer["error"].is_string()
            && answer.get("data").is_none()
    }

    fn error_of(answer: &Value) -> &str {
        answer["error"].as_str().unwrap_or_default()
    }

    /// Cases 1 to 5: bodies that are not the request
    #[tokio::test]
    async fn blind_cases_of_bodies_that_are_not_the_request() {
        let router = build_router(&ApiConfig::default()).expect("the default starts");
        let mut wrong = Vec::new();
        for path in OWN {
            let path = format!("/api/v1/{path}");
            // 1. No body, no Content-Type; 2. {}: 422 (the message is uncertain)
            for (body, kind) in [("", None), ("{}", Some("application/json"))] {
                let (status, answer) = raw(&router, &path, kind, &[], body.to_string()).await;
                wrong.extend(
                    (status != StatusCode::UNPROCESSABLE_ENTITY || !is_failure(&answer))
                        .then_some(format!("1/2 {path} {body:?}: {status} {answer}")),
                );
            }
            // 3. Not JSON: 400
            let (status, answer) = raw(
                &router,
                &path,
                Some("application/json"),
                &[],
                "this is not json".into(),
            )
            .await;
            wrong.extend(
                (status != StatusCode::BAD_REQUEST || !is_failure(&answer))
                    .then_some(format!("3 {path}: {status} {answer}")),
            );
        }
        // 4 and 5. JSON of the wrong shape: 422 'Invalid parameters'
        for (path, body) in [
            ("audit", "[1,2,3]"),
            ("validate", "\"a string\""),
            ("validate", "42"),
            ("validate", r#"{"file_path": 123}"#),
        ] {
            let (status, answer) =
                send(&router, Method::POST, &format!("/api/v1/{path}"), body).await;
            wrong.extend(
                (status != StatusCode::UNPROCESSABLE_ENTITY
                    || !is_failure(&answer)
                    || !error_of(&answer).starts_with("Invalid parameters"))
                .then_some(format!("4/5 {path} {body}: {status} {answer}")),
            );
        }
        // 4. null: 400 or 422
        let (status, answer) = send(&router, Method::POST, "/api/v1/validate", "null").await;
        wrong.extend(
            (![StatusCode::BAD_REQUEST, StatusCode::UNPROCESSABLE_ENTITY].contains(&status)
                || !is_failure(&answer))
            .then_some(format!("4 null: {status} {answer}")),
        );
        assert_eq!(wrong, Vec::<String>::new());
    }

    /// Cases 6 to 9 and 24: requests the tool fails are 422
    #[tokio::test]
    async fn blind_cases_of_requests_the_tool_fails() {
        let router = build_router(&ApiConfig::default()).expect("the default starts");
        let f = fixtures();
        let mut wrong = Vec::new();
        // 6. The item's case: output_path for excel_path
        let out = f.at("out.xlsx");
        let (status, answer) = send(
            &router,
            Method::POST,
            "/api/v1/export",
            &json!({"file_path": f.ok, "output_path": out}).to_string(),
        )
        .await;
        wrong.extend(
            (status != StatusCode::UNPROCESSABLE_ENTITY
                || !is_failure(&answer)
                || !error_of(&answer).contains("unknown field `output_path`")
                || std::path::Path::new(&out).exists())
            .then_some(format!("6: {status} {answer}")),
        );
        let (status, answer) = send(
            &router,
            Method::POST,
            "/api/v1/export",
            &json!({"excel_path": out}).to_string(),
        )
        .await;
        wrong.extend(
            (status != StatusCode::UNPROCESSABLE_ENTITY || !is_failure(&answer))
                .then_some(format!("6 without a model: {status} {answer}")),
        );
        // 7 and 24. A missing file: 422, none of the old answer's keys
        for (path, body) in [
            ("validate", json!({"file_path": f.nope})),
            ("calculate", json!({"file_path": f.nope})),
            ("audit", json!({"file_path": f.nope, "variable": "x"})),
            (
                "export",
                json!({"file_path": f.nope, "excel_path": f.at("x.xlsx")}),
            ),
            (
                "import",
                json!({"excel_path": f.at("nope.xlsx"), "yaml_path": f.at("b.yaml")}),
            ),
        ] {
            let (status, answer) = send(
                &router,
                Method::POST,
                &format!("/api/v1/{path}"),
                &body.to_string(),
            )
            .await;
            wrong.extend(
                (status != StatusCode::UNPROCESSABLE_ENTITY || !is_failure(&answer))
                    .then_some(format!("7 {path}: {status} {answer}")),
            );
        }
        // 8 and 9. A file that is not a model: the tool's prefix
        for (path, body, prefix) in [
            (
                "validate",
                json!({"file_path": f.broken}),
                "Validation failed:",
            ),
            (
                "calculate",
                json!({"file_path": f.broken}),
                "Calculation failed:",
            ),
            (
                "audit",
                json!({"file_path": f.broken, "variable": "x"}),
                "Audit failed:",
            ),
            (
                "export",
                json!({"file_path": f.broken, "excel_path": f.at("x.xlsx")}),
                "Export failed:",
            ),
            (
                "import",
                json!({"excel_path": f.at("broken.xlsx"), "yaml_path": f.at("b.yaml")}),
                "Import failed:",
            ),
        ] {
            let (status, answer) = send(
                &router,
                Method::POST,
                &format!("/api/v1/{path}"),
                &body.to_string(),
            )
            .await;
            wrong.extend(
                (status != StatusCode::UNPROCESSABLE_ENTITY
                    || !is_failure(&answer)
                    || !error_of(&answer).starts_with(prefix))
                .then_some(format!("8/9 {path}: {status} {answer}")),
            );
        }
        assert_eq!(wrong, Vec::<String>::new());
    }

    /// Case 25: the tools' endpoints already answer a missing file so
    #[tokio::test]
    async fn blind_case_a_tools_endpoint_fails_the_same_way() {
        let router = build_router(&ApiConfig::default()).expect("the default starts");
        let f = fixtures();
        let mut wrong = Vec::new();
        let (status, answer) = send(
            &router,
            Method::POST,
            "/api/v1/goal-seek",
            &json!({"file_path": f.nope, "target": "a", "value": 0, "vary": "b"}).to_string(),
        )
        .await;
        wrong.extend(
            (status != StatusCode::UNPROCESSABLE_ENTITY || answer["success"] != false)
                .then_some(format!("25: {status} {answer}")),
        );
        assert_eq!(wrong, Vec::<String>::new());
    }

    /// Cases 10 to 16: answers, whatever the Content-Type
    #[tokio::test]
    async fn blind_cases_of_answers() {
        let router = build_router(&ApiConfig::default()).expect("the default starts");
        let f = fixtures();
        let mut wrong = Vec::new();
        // 10. A model that reads but does not pass is an answer
        let (status, answer) = send(
            &router,
            Method::POST,
            "/api/v1/validate",
            &json!({"file_path": f.stale}).to_string(),
        )
        .await;
        wrong.extend(
            (status != StatusCode::OK
                || answer["success"] != true
                || answer["data"]["valid"] != false
                || answer["data"]["message"].as_str().is_none_or(str::is_empty)
                || answer["data"].get("result").is_none()
                || answer.get("error").is_some())
            .then_some(format!("10: {status} {answer}")),
        );
        // 12. A dry run leaves the file as it was
        let before = std::fs::read(&f.ok).expect("the model");
        let (status, answer) = send(
            &router,
            Method::POST,
            "/api/v1/calculate",
            &json!({"file_path": f.ok, "dry_run": true}).to_string(),
        )
        .await;
        wrong.extend(
            (status != StatusCode::OK
                || answer["data"]["calculated"] != true
                || std::fs::read(&f.ok).ok() != Some(before))
            .then_some(format!("12: {status} {answer}")),
        );
        // 11 and 13. Each endpoint's run, with JSON, with no Content-Type and
        // with curl -d's form type
        let flags = [
            ("validate", "valid"),
            ("calculate", "calculated"),
            ("audit", "audited"),
            ("export", "exported"),
            ("import", "imported"),
        ];
        for kind in [
            Some("application/json"),
            None,
            Some("application/x-www-form-urlencoded"),
        ] {
            for ((path, body), (_, flag)) in f.good().into_iter().zip(flags) {
                let (status, answer) = raw(
                    &router,
                    &format!("/api/v1/{path}"),
                    kind,
                    &[],
                    body.to_string(),
                )
                .await;
                wrong.extend(
                    (status != StatusCode::OK
                        || answer["success"] != true
                        || answer["data"][flag] != true)
                        .then_some(format!("11/13 {path} {kind:?}: {status} {answer}")),
                );
            }
        }
        wrong.extend(
            (!std::path::Path::new(&f.at("out.xlsx")).exists())
                .then_some("11: export wrote no workbook".to_string()),
        );
        // 14 and 16. text/plain and application/xml are read as JSON
        let ok = json!({"file_path": f.ok}).to_string();
        for kind in ["text/plain", "application/xml"] {
            let (status, answer) =
                raw(&router, "/api/v1/validate", Some(kind), &[], ok.clone()).await;
            wrong.extend(
                (status != StatusCode::OK || answer["data"]["valid"] != true)
                    .then_some(format!("14/16 {kind}: {status} {answer}")),
            );
        }
        // 14. ... but not from an origin that is not listed
        let (status, answer) = raw(
            &router,
            "/api/v1/validate",
            Some("text/plain"),
            &[(header::ORIGIN, "http://evil.example")],
            ok,
        )
        .await;
        wrong.extend(
            (status != StatusCode::FORBIDDEN)
                .then_some(format!("14 evil origin: {status} {answer}")),
        );
        // 15. text/plain that is not JSON: 400
        let (status, answer) = raw(
            &router,
            "/api/v1/validate",
            Some("text/plain"),
            &[],
            "not json".into(),
        )
        .await;
        wrong.extend(
            (status != StatusCode::BAD_REQUEST || !is_failure(&answer))
                .then_some(format!("15: {status} {answer}")),
        );
        assert_eq!(wrong, Vec::<String>::new());
    }

    /// Cases 17, 18 and 23: the body's size and depth, and request ids
    #[tokio::test]
    async fn blind_cases_of_size_depth_and_ids() {
        let router = build_router(&ApiConfig::default()).expect("the default starts");
        let mut wrong = Vec::new();
        // 17. Just over 2 MB: 413 in the envelope
        let big = json!({"file_path": "a".repeat(2_100_000)}).to_string();
        for path in OWN {
            for kind in [Some("application/json"), Some("text/plain"), None] {
                let (status, answer) =
                    raw(&router, &format!("/api/v1/{path}"), kind, &[], big.clone()).await;
                wrong.extend(
                    (status != StatusCode::PAYLOAD_TOO_LARGE || !is_failure(&answer))
                        .then_some(format!("17 {path} {kind:?}: {status} {answer}")),
                );
            }
        }
        // 18. 200 levels: refused, and the server goes on
        let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
        let (status, answer) = send(&router, Method::POST, "/api/v1/validate", &deep).await;
        wrong.extend(
            (![StatusCode::BAD_REQUEST, StatusCode::UNPROCESSABLE_ENTITY].contains(&status)
                || !is_failure(&answer))
            .then_some(format!("18 deep: {status} {answer}")),
        );
        let (status, _) = send(&router, Method::GET, "/health", "").await;
        wrong.extend((status != StatusCode::OK).then_some(format!("18 health: {status}")));
        // 18. 127 levels: not refused for depth, but for its shape
        let inside = format!("{}{}", "[".repeat(127), "]".repeat(127));
        let (status, answer) = send(&router, Method::POST, "/api/v1/validate", &inside).await;
        wrong.extend(
            (status != StatusCode::UNPROCESSABLE_ENTITY
                || !error_of(&answer).starts_with("Invalid parameters"))
            .then_some(format!("18 127 levels: {status} {answer}")),
        );
        // 23. Two requests, two ids
        let (_, first) = send(&router, Method::POST, "/api/v1/validate", "{}").await;
        let (_, second) = send(&router, Method::POST, "/api/v1/validate", "{}").await;
        wrong.extend(
            (first["request_id"] == second["request_id"])
                .then_some(format!("23: {first} {second}")),
        );
        assert_eq!(wrong, Vec::<String>::new());
    }

    /// Cases 19 and 20: the root and the token
    #[tokio::test]
    async fn blind_cases_of_the_root_and_the_token() {
        let f = fixtures();
        let mut wrong = Vec::new();
        let rooted = build_router(&ApiConfig {
            root: Some(f.dir.path().to_path_buf()),
            ..ApiConfig::default()
        })
        .expect("a root starts");
        // 19. A path outside the root: 422
        for (path, body) in [
            ("validate", json!({"file_path": "/etc/passwd"})),
            ("calculate", json!({"file_path": "/etc/passwd"})),
            (
                "audit",
                json!({"file_path": "/etc/passwd", "variable": "x"}),
            ),
            (
                "export",
                json!({"file_path": "/etc/passwd", "excel_path": f.at("x.xlsx")}),
            ),
            (
                "import",
                json!({"excel_path": "/etc/passwd", "yaml_path": "b.yaml"}),
            ),
        ] {
            let (status, answer) = send(
                &rooted,
                Method::POST,
                &format!("/api/v1/{path}"),
                &body.to_string(),
            )
            .await;
            wrong.extend(
                (status != StatusCode::UNPROCESSABLE_ENTITY || !is_failure(&answer))
                    .then_some(format!("19 {path}: {status} {answer}")),
            );
        }
        // 20. No token: 401 (a guess; 403 allowed); with it, the answer
        let guarded = build_router(&ApiConfig {
            token: Some("T".to_string()),
            ..ApiConfig::default()
        })
        .expect("a token starts");
        let ok = json!({"file_path": f.ok}).to_string();
        let (status, answer) = send(&guarded, Method::POST, "/api/v1/validate", &ok).await;
        wrong.extend(
            (![StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN].contains(&status)
                || answer["success"] != false)
                .then_some(format!("20 no token: {status} {answer}")),
        );
        let (status, answer) = raw(
            &guarded,
            "/api/v1/validate",
            Some("application/json"),
            &[(header::AUTHORIZATION, "Bearer T")],
            ok,
        )
        .await;
        wrong.extend(
            (status != StatusCode::OK || answer["data"]["valid"] != true)
                .then_some(format!("20 with the token: {status} {answer}")),
        );
        assert_eq!(wrong, Vec::<String>::new());
    }
}
