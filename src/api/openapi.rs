//! The `OpenAPI` document of the API (ADR-081), made from the tools' schemas
//! and the request types of the five endpoints of their own.

use rmcp::schemars::{self, JsonSchema};
use serde_json::{json, Map, Value};

use super::handlers;
use super::tools::{path_of, served};
use crate::mcp::ForgeMcpServer;

/// The `OpenAPI` 3.1 document of the API.
///
/// It is made from the tools and the request types of the endpoints of their
/// own: each body's schema is the one MCP's `tools/list` gives the tool, or
/// schemars' for the request, so it cannot say something else than what the
/// server reads.
#[must_use]
pub fn openapi(server: &ForgeMcpServer) -> Value {
    let mut schemas = Map::new();
    let mut paths = Map::new();
    let own: [(&str, &str, Value); 5] = [
        (
            "validate",
            "Check each stored value against its formula, and each expectation; `valid` says whether all hold",
            schema::<handlers::ValidateRequest>(),
        ),
        (
            "calculate",
            "Calculate the model's formulas; the file is written unless `dry_run`, and inline content is answered calculated",
            schema::<handlers::CalculateRequest>(),
        ),
        (
            "audit",
            "A variable's dependency tree and its calculated value",
            schema::<handlers::AuditRequest>(),
        ),
        (
            "export",
            "Write the model as an Excel workbook at `excel_path`, or answer it as base64 in `excel_base64` when there is none",
            schema::<handlers::ExportRequest>(),
        ),
        (
            "import",
            "Read an Excel workbook into a model at `yaml_path`",
            schema::<handlers::ImportRequest>(),
        ),
    ];
    for (name, description, body) in own {
        let mut operation = operation(name, description, body, &mut schemas, true);
        // The model could not be read or worked out (ADR-081, addendum of
        // 2026-12-08), or a write-up was refused (ADR-085, addendum of 2026-12-05)
        operation["responses"]["422"] = failure(if name == "validate" || name == "calculate" {
            "The request is not the endpoint's, the model could not be read or worked out, or a write-up was refused: `error` says why, as the MCP tool does"
        } else {
            "The request is not the endpoint's, or the model could not be read or worked out: `error` says why, as the MCP tool does"
        });
        paths.insert(format!("/api/v1/{name}"), json!({ "post": operation }));
    }
    for tool in served(server) {
        let description = tool.description.as_deref().unwrap_or_default();
        let name = tool.name.trim_start_matches("forge_");
        let body = Value::Object((*tool.input_schema).clone());
        let operation = operation(name, description, body, &mut schemas, false);
        paths.insert(path_of(&tool.name), json!({ "post": operation }));
    }
    fixed(&mut paths);
    envelopes(&mut schemas);
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "Forge API",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Forge's REST API (forge serve): every MCP tool at /api/v1/<name>, its body the tool's arguments and its answer the tool's JSON in `data` (ADR-081). Requests name files on the machine running Forge, or send the model as `content`.",
        },
        "paths": paths,
        "components": {
            "schemas": schemas,
            "securitySchemes": {"token": {
                "type": "http",
                "scheme": "bearer",
                "description": "Required on /api/v1/* when the server has a token (FORGE_API_TOKEN, --token)",
            }},
        },
        // A server on this machine may have no token
        "security": [{}, {"token": []}],
    })
}

/// The endpoints that are not tools: the root, health, version and this
/// document
fn fixed(paths: &mut Map<String, Value>) {
    for (path, description) in [
        ("/", "The endpoints"),
        ("/health", "Whether the server is running"),
        ("/version", "The server's version"),
    ] {
        paths.insert(
            path.to_string(),
            json!({"get": {
                "operationId": (if path == "/" { "root" } else { path.trim_start_matches('/') }),
                "description": description,
                "security": [],
                "responses": {"200": answered("The answer, in `data`")},
            }}),
        );
    }
    paths.insert(
        "/api/v1/openapi.json".to_string(),
        json!({"get": {
            "operationId": "openapi",
            "description": "This document",
            "responses": {"200": {
                "description": "The OpenAPI document",
                "content": {"application/json": {"schema": {"type": "object"}}},
            }},
        }}),
    );
}

/// The answers' two shapes: `Answer` and `Failure`
fn envelopes(schemas: &mut Map<String, Value>) {
    schemas.insert(
        "Answer".to_string(),
        json!({
            "type": "object",
            "required": ["success", "request_id", "data"],
            "properties": {
                "success": {"const": true},
                "request_id": {"type": "string"},
                "data": {"description": "The answer: for a tool's endpoint, the JSON its MCP tool answers"},
            },
        }),
    );
    schemas.insert(
        "Failure".to_string(),
        json!({
            "type": "object",
            "required": ["success", "request_id", "error"],
            "properties": {
                "success": {"const": false},
                "request_id": {"type": "string"},
                "error": {"type": "string", "description": "Why nothing was done"},
            },
        }),
    );
}

/// The JSON Schema of a request type, as schemars writes it for MCP
fn schema<T: JsonSchema>() -> Value {
    serde_json::to_value(schemars::schema_for!(T)).expect("a schema is JSON")
}

/// An operation whose body is `body`: its `$defs` go into the document's
/// schemas, and its references with them. Each fails with 400 and 422; the
/// body of an endpoint of its own is `required`, a tool's may be left out
fn operation(
    name: &str,
    description: &str,
    mut body: Value,
    schemas: &mut Map<String, Value>,
    required: bool,
) -> Value {
    let object = body
        .as_object_mut()
        .expect("a request's schema is an object");
    object.remove("$schema");
    let mut defs = object.remove("$defs").unwrap_or_default();
    refer_to_components(&mut defs);
    for (key, def) in defs.as_object().into_iter().flatten() {
        schemas.insert(key.clone(), def.clone());
    }
    refer_to_components(&mut body);
    let responses = json!({
        "200": answered("The answer, in `data`"),
        "400": failure("The body is not JSON"),
        "422": failure("The arguments are not the tool's, or the tool failed: `error` says why"),
    });
    json!({
        "operationId": name.replace('-', "_"),
        "description": description,
        "requestBody": {
            "required": required,
            "content": {"application/json": {"schema": body}},
        },
        "responses": responses,
    })
}

/// `#/$defs/X` as `#/components/schemas/X`, everywhere in `value`
fn refer_to_components(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map.iter_mut() {
                if let (true, Value::String(target)) = (key == "$ref", &mut *inner) {
                    *target = target.replace("#/$defs/", "#/components/schemas/");
                }
                refer_to_components(inner);
            }
        },
        Value::Array(items) => items.iter_mut().for_each(refer_to_components),
        _ => {},
    }
}

/// A 200 answer
fn answered(description: &str) -> Value {
    json!({
        "description": description,
        "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Answer"}}},
    })
}

/// A failure's answer
fn failure(description: &str) -> Value {
    json!({
        "description": description,
        "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Failure"}}},
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::server::{build_router, ApiConfig};
    use crate::api::tools::OWN;
    use axum::body::Body;
    use axum::http::{header, Method, Request, StatusCode};
    use tower::ServiceExt;

    /// The document the server answers at `/api/v1/openapi.json`
    async fn served_document() -> (StatusCode, Value) {
        let router = build_router(&ApiConfig::default()).expect("the default starts");
        let response = router
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/v1/openapi.json")
                    .header(header::HOST, "localhost")
                    .body(Body::empty())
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

    /// Each reference of `value` names a schema the document has
    fn references_resolve(value: &Value, document: &Value, count: &mut usize) {
        match value {
            Value::Object(map) => {
                if let Some(Value::String(target)) = map.get("$ref") {
                    *count += 1;
                    assert!(
                        document.pointer(target.trim_start_matches('#')).is_some(),
                        "{target}"
                    );
                }
                map.values()
                    .for_each(|v| references_resolve(v, document, count));
            },
            Value::Array(items) => items
                .iter()
                .for_each(|v| references_resolve(v, document, count)),
            _ => {},
        }
    }

    #[tokio::test]
    async fn the_document_describes_every_endpoint_from_its_schema() {
        let server = ForgeMcpServer::new();
        let document = openapi(&server);
        assert_eq!(document["openapi"], "3.1.0");
        let paths = document["paths"].as_object().expect("paths");
        // Every tool, the root, health, version and the document itself
        assert_eq!(paths.len(), server.tools().len() + 4);
        let mut ids: Vec<&str> = paths
            .values()
            .flat_map(|ops| ops.as_object().expect("operations").values())
            .map(|op| op["operationId"].as_str().expect("an id"))
            .collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "operation ids are unique");
        // Each tool's body is the schema MCP lists for it, its $defs moved
        let edit = &paths["/api/v1/edit"]["post"];
        assert_eq!(edit["operationId"], "edit");
        let body = &edit["requestBody"]["content"]["application/json"]["schema"];
        assert_eq!(
            body["properties"]["changes"]["items"]["$ref"],
            "#/components/schemas/Change"
        );
        assert!(body.get("$defs").is_none() && body.get("$schema").is_none());
        let tool = server
            .tools()
            .into_iter()
            .find(|t| t.name == "forge_goal_seek")
            .expect("goal seek");
        let goal = &paths["/api/v1/goal-seek"]["post"];
        assert_eq!(
            goal["description"],
            tool.description.as_deref().unwrap_or_default()
        );
        let mut listed = Value::Object((*tool.input_schema).clone());
        listed.as_object_mut().expect("an object").remove("$schema");
        assert_eq!(
            goal["requestBody"]["content"]["application/json"]["schema"],
            listed
        );
        assert_eq!(
            goal["responses"]["422"]["content"]["application/json"]["schema"]["$ref"],
            "#/components/schemas/Failure"
        );
        // An endpoint of its own: its request type's schema, its body required
        let audit = &paths["/api/v1/audit"]["post"];
        assert_eq!(audit["requestBody"]["required"], true);
        let fields = &audit["requestBody"]["content"]["application/json"]["schema"]["properties"];
        assert!(
            fields["variable"].is_object() && fields["file_path"].is_object(),
            "{fields}"
        );
        // Each fails as its tool does (ADR-081, addendum of 2026-12-08), and
        // validate and calculate refuse a write-up too
        for refuses in OWN {
            let responses = &paths[&format!("/api/v1/{refuses}")]["post"]["responses"];
            for status in ["400", "422"] {
                assert_eq!(
                    responses[status]["content"]["application/json"]["schema"]["$ref"],
                    "#/components/schemas/Failure",
                    "{refuses}"
                );
            }
            let says = responses["422"]["description"].as_str().unwrap_or_default();
            assert_eq!(
                says.contains("write-up"),
                refuses == "validate" || refuses == "calculate",
                "{refuses}: {says}"
            );
        }
        // Export takes the model inline, and says it answers it as base64
        let export = &paths["/api/v1/export"]["post"];
        let fields = &export["requestBody"]["content"]["application/json"]["schema"];
        assert!(fields["properties"]["content"].is_object(), "{fields}");
        // ... names the model file_path too, and lists every field it reads
        assert!(fields["properties"]["file_path"].is_object(), "{fields}");
        assert_eq!(fields["additionalProperties"], false, "{fields}");
        assert_eq!(fields.get("required"), None, "{fields}");
        assert!(export["description"]
            .as_str()
            .is_some_and(|d| d.contains("excel_base64")));
        assert!(fields["properties"]["excel_path"]["description"]
            .as_str()
            .is_some_and(|d| d.contains("excel_base64")));
        // Every reference resolves, and every schema is JSON Schema 2020-12
        let mut refs = 0;
        references_resolve(&document, &document, &mut refs);
        assert!(refs > 20, "{refs}");
        for schema in document["components"]["schemas"]
            .as_object()
            .expect("schemas")
            .values()
        {
            assert!(jsonschema::draft202012::meta::is_valid(schema), "{schema}");
        }
        for op in paths
            .values()
            .flat_map(|ops| ops.as_object().expect("operations").values())
        {
            let body = &op["requestBody"]["content"]["application/json"]["schema"];
            assert!(
                body.is_null() || jsonschema::draft202012::meta::is_valid(body),
                "{body}"
            );
        }
        // The server answers it as it is
        let (status, answer) = served_document().await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(answer, document);
    }

    /// Case 22: the document gives each of the five 400 and 422 as Failure
    #[tokio::test]
    async fn blind_case_the_document_gives_the_five_their_failures() {
        let (_, document) = served_document().await;
        let mut wrong = Vec::new();
        for path in OWN {
            let responses = &document["paths"][format!("/api/v1/{path}")]["post"]["responses"];
            for code in ["200", "400", "422"] {
                let text = responses[code].to_string();
                wrong.extend(
                    (responses.get(code).is_none() || (code != "200" && !text.contains("Failure")))
                        .then_some(format!("22 {path} {code}: {responses}")),
                );
            }
            let named = responses["422"]["description"]
                .as_str()
                .unwrap_or_default()
                .to_lowercase();
            wrong.extend(
                (["validate", "calculate"].contains(&path) && !named.contains("write-up"))
                    .then_some(format!("22 {path} 422 names no write-up: {named}")),
            );
        }
        let mut count = 0;
        references_resolve(&document, &document, &mut count);
        assert!(count > 20, "{count}");
        assert_eq!(wrong, Vec::<String>::new());
    }
}
