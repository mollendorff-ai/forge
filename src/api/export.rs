//! `POST /api/v1/export`: a model as an Excel workbook.
//!
//! It takes what `forge_export` takes: the model as a file (`yaml_path`) or
//! as text (`content`, with `includes`), and writes the workbook at
//! `excel_path` or, with none, answers it as base64 in `excel_base64`, so a
//! client with no folder shared with the server can export too (ADR-081,
//! addendum of 2026-12-05). A request that names both files is answered as
//! before.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};

use crate::cli::commands::results::ExportBufferResult;
use crate::cli::{export_buffer_core, export_core};
use crate::inline_model::resolve_model_input;

use super::handlers::ApiResponse;
use super::server::AppState;
use super::tools::{failed, Arguments};

/// Export request
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportRequest {
    /// The model to export (or `content`, or `file_path`)
    pub yaml_path: Option<String>,
    /// The model to export, as the other endpoints name it: `yaml_path`
    pub file_path: Option<String>,
    /// The model as YAML text, instead of `yaml_path`
    pub content: Option<String>,
    /// Text for each `_includes` entry of inline content, keyed by its `as` name
    pub includes: Option<HashMap<String, String>>,
    /// The workbook to write. Without it, the workbook is answered as base64
    /// in `excel_base64`
    pub excel_path: Option<String>,
}

/// Export response
#[derive(Serialize, Default)]
pub struct ExportResponse {
    pub exported: bool,
    /// The model's path: empty for inline content
    pub yaml_path: String,
    /// The workbook's path: empty when it is answered inline
    pub excel_path: String,
    pub message: String,
    /// The workbook and its counts, when no `excel_path` was given
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub workbook: Option<ExportBufferResult>,
}

/// POST /api/v1/export - Export YAML to Excel
pub async fn export(
    State(state): State<Arc<AppState>>,
    Arguments(req): Arguments<ExportRequest>,
) -> Response {
    super::tools::off_response(Box::new(move || export_now(&state, &req))).await
}

/// What `export` answers, worked out on a blocking thread
fn export_now(state: &AppState, req: &ExportRequest) -> Response {
    let yaml_path = req.model().ok().flatten().unwrap_or_default().to_string();
    let excel_path = req.excel_path.clone().unwrap_or_default();
    match exported(state, req) {
        Ok(workbook) => Json(ApiResponse::ok(ExportResponse {
            exported: true,
            yaml_path,
            excel_path,
            message: "Export completed".to_string(),
            workbook,
        }))
        .into_response(),
        Err(error) => failed(StatusCode::UNPROCESSABLE_ENTITY, &error),
    }
}

impl ExportRequest {
    /// The model's path, named `yaml_path` or `file_path`, or none
    fn model(&self) -> Result<Option<&str>, String> {
        match (&self.yaml_path, &self.file_path) {
            (Some(_), Some(_)) => Err("Provide either yaml_path or file_path, not both".into()),
            (path, other) => Ok(path.as_deref().or(other.as_deref())),
        }
    }
}

/// The export itself: the workbook written at `excel_path` (`None`), or
/// made in memory when there is none; or why not, as `forge_export` says it
fn exported(state: &AppState, req: &ExportRequest) -> Result<Option<ExportBufferResult>, String> {
    let (model, _tmp) = resolve_model_input(
        state.root.as_ref(),
        req.model()?,
        req.content.as_deref(),
        req.includes.as_ref(),
    )?;
    match &req.excel_path {
        Some(excel_path) => {
            let excel_path = state.root.as_ref().map_or_else(
                || Ok(PathBuf::from(excel_path)),
                |root| root.file(excel_path),
            )?;
            export_core(&model, &excel_path).map(|_| None)
        },
        None => export_buffer_core(&model).map(Some),
    }
    .map_err(|e| format!("Export failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::STANDARD, Engine as _};

    fn state(root: Option<&std::path::Path>) -> State<Arc<AppState>> {
        State(Arc::new(AppState {
            version: "5.0.0".to_string(),
            token: None,
            loopback_only: true,
            root: root.map(|dir| crate::path_root::Root::new(dir).unwrap()),
        }))
    }

    /// The answer's `data`
    async fn data_of(response: impl IntoResponse) -> serde_json::Value {
        let bytes = axum::body::to_bytes(response.into_response().into_body(), usize::MAX)
            .await
            .unwrap_or_default();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
        assert_eq!(json["success"], true, "{json}");
        json["data"].clone()
    }

    /// A failure's status and `error`, which says why
    async fn refused(response: Response) -> (StatusCode, String) {
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap_or_default();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
        assert_eq!(json["success"], false, "{json}");
        (
            status,
            json["error"].as_str().unwrap_or_default().to_string(),
        )
    }

    fn request(body: serde_json::Value) -> Arguments<ExportRequest> {
        Arguments(serde_json::from_value(body).unwrap())
    }

    /// Inline content with no `excel_path` answers the workbook as base64:
    /// the bytes `forge_export` answers for the same model, which open as a
    /// workbook
    #[tokio::test]
    async fn inline_content_is_answered_as_a_workbook_in_base64() {
        let content = std::fs::read_to_string("test-data/budget.yaml").unwrap_or_default();
        let data = data_of(
            export(
                state(None),
                request(serde_json::json!({ "content": content })),
            )
            .await,
        )
        .await;
        assert_eq!(data["exported"], true, "{data}");
        assert_eq!(data["yaml_path"], "");
        assert_eq!(data["excel_path"], "");
        assert_eq!(data["message"], "Export completed");
        let bytes = STANDARD
            .decode(data["excel_base64"].as_str().unwrap_or_default())
            .unwrap_or_default();
        assert_eq!(data["byte_count"], bytes.len());
        assert!(bytes.starts_with(b"PK"), "an .xlsx is a zip");
        assert!(data["scalar_count"].as_u64() > Some(0), "{data}");
        assert!(data["warnings"].is_array());

        let tool = crate::mcp::ForgeMcpServer::new()
            .call("forge_export", serde_json::json!({ "content": content }))
            .unwrap_or_default();
        let tool: serde_json::Value = serde_json::from_str(&tool).unwrap_or_default();
        // Not the two byte counts against each other: the workbook holds the
        // time it was written (docProps/core.xml), so two exports a second
        // apart compress to sizes a byte apart (F-EXPORT-TEST-CLOCK)
        let tool_bytes = STANDARD
            .decode(tool["excel_base64"].as_str().unwrap_or_default())
            .unwrap_or_default();
        assert_eq!(tool["byte_count"], tool_bytes.len());
        assert!(tool_bytes.starts_with(b"PK"), "an .xlsx is a zip");
        assert_eq!(tool["scalar_count"], data["scalar_count"]);
    }

    /// A model on disk with no `excel_path` is answered inline too, and
    /// writes nothing
    #[tokio::test]
    async fn a_file_with_no_workbook_path_is_answered_inline() {
        let data = data_of(
            export(
                state(None),
                request(serde_json::json!({ "yaml_path": "test-data/budget.yaml" })),
            )
            .await,
        )
        .await;
        assert_eq!(data["exported"], true, "{data}");
        assert_eq!(data["yaml_path"], "test-data/budget.yaml");
        assert!(data["excel_base64"].as_str().is_some_and(|b| !b.is_empty()));
    }

    /// Content with `excel_path` writes the workbook, and the answer has no
    /// base64 in it
    #[tokio::test]
    async fn inline_content_with_a_workbook_path_writes_it() {
        let dir = tempfile::TempDir::new().unwrap();
        let excel = dir.path().join("out.xlsx").to_string_lossy().to_string();
        let content = std::fs::read_to_string("test-data/budget.yaml").unwrap_or_default();
        let data = data_of(
            export(
                state(None),
                request(serde_json::json!({ "content": content, "excel_path": excel })),
            )
            .await,
        )
        .await;
        assert_eq!(data["exported"], true, "{data}");
        assert_eq!(data["excel_path"], excel);
        assert_eq!(data.get("excel_base64"), None);
        assert!(dir.path().join("out.xlsx").exists());
    }

    /// Neither or both of `yaml_path` and `content`, or content that is not
    /// a model, is 422 with what `forge_export` says (ADR-081, addendum of
    /// 2026-12-08); the model may be named `file_path`, as the other endpoints
    /// name it, but not twice, and a field export does not know is refused
    #[tokio::test]
    async fn a_request_with_no_model_or_a_bad_one_says_why() {
        for body in [
            serde_json::json!({}),
            serde_json::json!({ "yaml_path": "a.yaml", "content": "x: 1" }),
            serde_json::json!({ "content": "a: [unclosed" }),
        ] {
            let tool = crate::mcp::ForgeMcpServer::new()
                .call("forge_export", body.clone())
                .unwrap_err();
            let (status, error) = refused(export(state(None), request(body)).await).await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
            assert_eq!(error, tool);
        }
        // `file_path`, as the other endpoints name the model, is `yaml_path`;
        // a field export does not know is refused, not passed over
        let named: Result<ExportRequest, _> =
            serde_json::from_value(serde_json::json!({ "file_path": "m.yaml" }));
        assert_eq!(
            named.as_ref().ok().map(ExportRequest::model),
            Some(Ok(Some("m.yaml")))
        );
        let (status, error) = refused(
            export(
                state(None),
                request(serde_json::json!({ "yaml_path": "a.yaml", "file_path": "b.yaml" })),
            )
            .await,
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error, "Provide either yaml_path or file_path, not both");
        let unknown: Result<ExportRequest, _> =
            serde_json::from_value(serde_json::json!({ "output_path": "out.xlsx" }));
        assert!(unknown.is_err_and(|e| e.to_string().starts_with("unknown field `output_path`")));
    }

    /// With `--root`, inline content may still be exported, but its workbook
    /// may not be written outside the root
    #[tokio::test]
    async fn inline_content_under_a_root_writes_only_inside_it() {
        let root = tempfile::TempDir::new().unwrap();
        let outside = tempfile::TempDir::new().unwrap();
        let content = std::fs::read_to_string("test-data/budget.yaml").unwrap_or_default();
        let outside_xlsx = outside
            .path()
            .join("out.xlsx")
            .to_string_lossy()
            .to_string();
        let (status, error) = refused(
            export(
                state(Some(root.path())),
                request(serde_json::json!({ "content": content, "excel_path": outside_xlsx })),
            )
            .await,
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(error.contains("--root"), "{error}");
        assert!(!outside.path().join("out.xlsx").exists());

        let inline = data_of(
            export(
                state(Some(root.path())),
                request(serde_json::json!({ "content": content })),
            )
            .await,
        )
        .await;
        assert_eq!(inline["exported"], true, "{inline}");
    }
}
