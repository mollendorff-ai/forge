//! The examples as data, for the tools (MCP, REST and the browser module).
//!
//! The list is the catalog of `forge examples`, then `reference`: the skill's
//! short models of each kind of question, each with the command that answers
//! it (`skills/forge-modelling/references/yaml.md`, which `validation/repo`
//! runs), so that an agent with the server alone reads what an agent with the
//! skill does (ADR-087).

use super::catalog::EXAMPLES;
use crate::error::{ForgeError, ForgeResult};

/// The skill's reference of short models, as the file is.
const REFERENCE: &str = include_str!("../../../../skills/forge-modelling/references/yaml.md");

/// What the reference is, in the list and beside its text.
const REFERENCE_DESCRIPTION: &str = "Read before a first model: a short model for each kind of question (a budget, a break-even, odds, a decision, a game), the command that answers it, and the example nearest to it";

/// Return examples as structured JSON (no printing).
///
/// If `name` is `Some`, returns the specific example's content; `reference`
/// is the skill's reference of short models, as Markdown.
/// If `name` is `None`, returns the list of all available examples.
///
/// # Errors
///
/// Returns an error if the requested example name is not found.
pub fn examples_core(name: Option<&str>) -> ForgeResult<serde_json::Value> {
    if name == Some("reference") {
        return Ok(serde_json::json!({
            "name": "reference",
            "description": REFERENCE_DESCRIPTION,
            "content": REFERENCE
        }));
    }
    if let Some(name) = name {
        let example = EXAMPLES.iter().find(|e| e.name == name).ok_or_else(|| {
            ForgeError::Validation(format!(
                "Unknown example '{name}'. Available: reference, {}",
                EXAMPLES
                    .iter()
                    .map(|e| e.name)
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        })?;
        Ok(serde_json::json!({
            "name": example.name,
            "description": example.description,
            "command": example.command,
            "content": example.content
        }))
    } else {
        let mut list = vec![serde_json::json!({
            "name": "reference",
            "description": REFERENCE_DESCRIPTION
        })];
        list.extend(EXAMPLES.iter().map(|e| {
            serde_json::json!({
                "name": e.name,
                "description": e.description,
                "command": e.command
            })
        }));
        Ok(serde_json::json!(list))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(path: &str) -> String {
        std::fs::read_to_string(path).unwrap_or_default()
    }

    /// What the tools serve is the skill's file, byte for byte.
    #[test]
    fn the_reference_is_the_skills_file() {
        let served = examples_core(Some("reference")).unwrap_or_default();
        assert_eq!(served["name"], "reference");
        let file = text("skills/forge-modelling/references/yaml.md");
        assert!(file.len() > 5_000, "{} bytes", file.len());
        assert_eq!(served["content"], file.as_str());
        assert_eq!(served["description"], REFERENCE_DESCRIPTION);
        assert!(served.get("command").is_none());
    }

    #[test]
    fn the_list_starts_with_the_reference_and_has_each_example() {
        let list = examples_core(None).unwrap_or_default();
        let listed = list.as_array().cloned().unwrap_or_default();
        assert_eq!(listed.len(), EXAMPLES.len() + 1);
        assert_eq!(listed[0]["name"], "reference");
        assert!(listed[0].get("content").is_none());
        for (entry, example) in listed[1..].iter().zip(EXAMPLES) {
            assert_eq!(entry["name"], example.name);
            assert_eq!(entry["command"], example.command);
        }
    }

    /// An example added to examples/questions/ and left out of the catalog
    /// fails here, and each is served as the file is.
    #[test]
    fn every_model_of_the_questions_is_an_example_as_the_file_is() {
        let mut files: Vec<String> = std::fs::read_dir("examples/questions")
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| {
                std::path::Path::new(name)
                    .extension()
                    .is_some_and(|e| e == "yaml")
            })
            .collect();
        files.sort();
        assert_eq!(files.len(), 7, "{files:?}");
        for file in files {
            let content = text(&format!("examples/questions/{file}"));
            let name = file.trim_end_matches(".yaml").replace('_', "-");
            let served = examples_core(Some(&name)).unwrap_or_default();
            assert_eq!(served["content"], content.as_str(), "{name}");
        }
    }

    #[test]
    fn an_unknown_name_lists_the_reference_first() {
        let refused = examples_core(Some("nothing")).unwrap_err().to_string();
        assert!(
            refused.contains("Unknown example 'nothing'. Available: reference, starter,"),
            "{refused}"
        );
    }
}
