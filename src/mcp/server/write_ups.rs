//! `forge_calculate` and `forge_validate` on a write-up (ADR-085).
//!
//! A write-up is `markdown`, or a `file_path` ending `.md`. With a root, the
//! write-up and every model its links name must be inside it. REST reads one
//! here too.

use super::{to_json, ForgeMcpServer};
use crate::path_root::Root;
use crate::receipts::{read_write_up_with, write_filled, Receipt, WriteUp};
use serde_json::json;
use std::path::{Path, PathBuf};

/// A write-up a request names: the text read, and the file it came from.
pub struct Named {
    up: WriteUp,
    file: Option<PathBuf>,
}

impl ForgeMcpServer {
    /// The write-up `file_path` or `markdown` names (see [`write_up_in`]).
    pub(super) fn write_up(
        &self,
        file_path: Option<&str>,
        markdown: Option<&str>,
        model_only: &[(&str, bool)],
    ) -> Result<Option<Named>, String> {
        write_up_in(self.root.as_ref(), file_path, markdown, model_only)
    }
}

/// The write-up `file_path` or `markdown` names, within `root`.
///
/// `None` when the request is for a model. A field of `model_only` that is
/// given is refused with a write-up: its links say their own scenario and
/// plan.
///
/// # Errors
///
/// A field only a model takes, `markdown` with `file_path`, a file that
/// cannot be read, or a path outside `root`.
pub fn write_up_in(
    root: Option<&Root>,
    file_path: Option<&str>,
    markdown: Option<&str>,
    model_only: &[(&str, bool)],
) -> Result<Option<Named>, String> {
    let is_md = file_path.is_some_and(|p| {
        Path::new(p)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("md"))
    });
    if !(is_md || markdown.is_some()) {
        return Ok(None);
    }
    if let Some((field, _)) = model_only.iter().find(|(_, given)| *given) {
        return Err(format!(
            "{field} is for a model: a write-up's links say their own scenario (?scenario=<name>) and plan (?plan)"
        ));
    }
    let (text, folder, file) = match (markdown, file_path) {
        (Some(_), Some(_)) => {
            return Err("markdown is a write-up on its own: give it without file_path".to_string())
        },
        (Some(text), None) => {
            let folder = root.map_or_else(|| PathBuf::from("."), |r| r.dir().to_path_buf());
            (text.to_string(), folder, None)
        },
        (None, path) => {
            let path = path.unwrap_or_default();
            let file = match root {
                Some(root) => root.file(path)?,
                None => PathBuf::from(path),
            };
            let text =
                std::fs::read_to_string(&file).map_err(|e| format!("Cannot read {path}: {e}"))?;
            (text, file.with_file_name(""), Some(file))
        },
    };
    let locate = |model: &Path| {
        root.map_or_else(
            || Ok(model.to_path_buf()),
            |root| root.model(&model.to_string_lossy()),
        )
    };
    Ok(Some(Named {
        up: read_write_up_with(&text, &folder, &locate, false),
        file,
    }))
}

/// What `forge_validate` answers for a write-up: `passed` when every number
/// is what its model gives, and the receipts that are not.
#[must_use]
pub fn validated(named: &Named) -> String {
    let up = &named.up;
    let wrong: Vec<&Receipt> = up.wrong().collect();
    let stale: Vec<&crate::receipts::ModelLink> = up.stale_links().collect();
    to_json(&json!({
        "write_up": true,
        "passed": wrong.is_empty() && stale.is_empty(),
        "stale_links": stale,
        "numbers": up.receipts.len(),
        "models": up.models,
        "not_forges": wrong,
    }))
}

/// What `forge_calculate` answers for a write-up: its text with Forge's
/// numbers (`filled`), each number that changed, and whether the file was
/// written. Nothing is written when a receipt names nothing.
///
/// # Errors
///
/// A receipt that names nothing Forge can give, or a file that cannot be
/// written.
pub fn calculated(named: &Named, dry_run: bool) -> Result<String, String> {
    let up = &named.up;
    let refused: Vec<String> = up
        .refused()
        .map(|r| {
            format!(
                "line {} {}: {}",
                r.line,
                r.link,
                r.reason.as_deref().unwrap_or_default()
            )
        })
        .collect();
    if !refused.is_empty() {
        return Err(format!(
            "Calculation failed: {} of {} receipts name nothing Forge can give: {}",
            refused.len(),
            up.receipts.len(),
            refused.join("; ")
        ));
    }
    let changed: Vec<&Receipt> = up.wrong().collect();
    let written = named
        .file
        .as_ref()
        .filter(|_| !dry_run && (!changed.is_empty() || up.stale_links().next().is_some()))
        .map_or(Ok(false), |file| {
            write_filled(file, &up.filled).map(|()| true)
        });
    written.map(|written| {
        to_json(&json!({
            "filled": up.filled,
            "numbers": up.receipts.len(),
            "models": up.models,
            "changed": changed,
            "written": written,
            "links": up.links,
        }))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::server::tests::json;
    use crate::path_root::Root;
    use serde_json::json as args;

    const MODEL: &str = "_forge_version: \"5.4.0\"\nplan:\n  price: 40\n  units: 1234\n  revenue:\n    formula: \"=plan.price * plan.units\"\n";

    /// A folder with the model, and a server whose root it is.
    fn rooted() -> (tempfile::TempDir, ForgeMcpServer) {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(dir.path().join("m.yaml"), MODEL).expect("model written");
        let root = Root::new(dir.path()).expect("root");
        (dir, ForgeMcpServer::new().with_root(root))
    }

    fn call(
        server: &ForgeMcpServer,
        tool: &str,
        arguments: serde_json::Value,
    ) -> serde_json::Value {
        json(&server.call(tool, arguments).unwrap_or_default())
    }

    #[test]
    fn an_agent_writes_prose_and_forge_fills_in_the_numbers() {
        let (_dir, server) = rooted();
        let answer = "Revenue is [?](m.yaml#revenue) at [?](m.yaml#price) each.";
        let filled = call(&server, "forge_calculate", args!({"markdown": answer}));
        assert_eq!(
            filled["filled"],
            "Revenue is [49,360.00](m.yaml#revenue) at [40.00](m.yaml#price) each."
        );
        assert_eq!(filled["numbers"], 2);
        assert_eq!(filled["models"], 1);
        assert_eq!(filled["changed"][0]["forge"], "49,360.00");
        assert_eq!(filled["written"], false);
        let link = filled["links"][0]["link"].as_str().unwrap_or_default();
        assert!(
            link.starts_with(
                "[Open m.yaml in Forge Studio](https://forge.mollendorff.ai/#name=m.yaml&gzip="
            ),
            "{link}"
        );
        assert!(
            !filled["filled"]
                .as_str()
                .unwrap_or_default()
                .contains("Forge Studio"),
            "a link is the writer's choice"
        );
        let checked = call(
            &server,
            "forge_validate",
            args!({"markdown": filled["filled"]}),
        );
        assert_eq!(checked["passed"], true, "{checked}");
        let stale = call(&server, "forge_validate", args!({"markdown": answer}));
        assert_eq!(stale["passed"], false);
        assert_eq!(stale["write_up"], true);
        assert_eq!(stale["not_forges"][1]["written"], "?");
    }

    #[test]
    fn a_write_up_file_is_filled_in_unless_dry_run() {
        let (dir, server) = rooted();
        let memo = dir.path().join("memo.md");
        std::fs::write(&memo, "[1](m.yaml#price)\n").expect("memo written");
        let dry = call(
            &server,
            "forge_calculate",
            args!({"file_path": "memo.md", "dry_run": true}),
        );
        assert_eq!(dry["written"], false);
        assert_eq!(dry["filled"], "[40](m.yaml#price)\n");
        let wrote = call(&server, "forge_calculate", args!({"file_path": "memo.md"}));
        assert_eq!(wrote["written"], true);
        assert_eq!(
            std::fs::read_to_string(&memo).unwrap_or_default(),
            "[40](m.yaml#price)\n"
        );
        let again = call(&server, "forge_calculate", args!({"file_path": "memo.md"}));
        assert_eq!(again["written"], false, "nothing changed");
        // A Studio link that is not the model as it is: rewritten, though no
        // number changed
        let stale = "[40](m.yaml#price)\n[m](https://forge.mollendorff.ai/#name=m.yaml&yaml=old)\n";
        std::fs::write(&memo, stale).expect("memo written");
        let checked = call(&server, "forge_validate", args!({"file_path": "memo.md"}));
        assert_eq!(checked["passed"], false);
        assert_eq!(checked["stale_links"][0]["in_text"][0], 2);
        let relinked = call(&server, "forge_calculate", args!({"file_path": "memo.md"}));
        assert_eq!(relinked["written"], true);
        assert!(std::fs::read_to_string(&memo)
            .unwrap_or_default()
            .contains("[Open m.yaml in Forge Studio]"));
        let checked = call(&server, "forge_validate", args!({"file_path": "memo.md"}));
        assert_eq!(checked["passed"], true);
    }

    #[test]
    fn without_a_root_paths_are_read_from_the_working_folder() {
        let server = ForgeMcpServer::new();
        let answer = "[?](examples/bagel/bagel.yaml#year.profit)";
        let filled = call(&server, "forge_calculate", args!({"markdown": answer}));
        assert_eq!(
            filled["filled"],
            "[786.32](examples/bagel/bagel.yaml#year.profit)"
        );
        let dir = tempfile::tempdir().expect("temp dir");
        let memo = dir.path().join("memo.md");
        std::fs::write(&memo, "[1](nowhere.yaml#x)").expect("memo written");
        let path = memo.to_string_lossy().to_string();
        let refused = server.call("forge_calculate", args!({"file_path": path}));
        assert!(
            refused.as_ref().is_err_and(|e| e.starts_with("Calculation failed: 1 of 1 receipts name nothing Forge can give: line 1 nowhere.yaml#x: nowhere.yaml: ")),
            "{refused:?}"
        );
    }

    #[test]
    fn what_a_write_up_may_not_be() {
        let (dir, server) = rooted();
        let both = server.call(
            "forge_validate",
            args!({"markdown": "x", "file_path": "m.yaml"}),
        );
        assert!(both.is_err_and(|e| e.starts_with("markdown is a write-up on its own")));
        for (tool, field, value) in [
            ("forge_calculate", "content", args!(MODEL)),
            ("forge_validate", "includes", args!({"a": "x"})),
            ("forge_calculate", "scenario", args!("slow")),
            ("forge_calculate", "plan", args!(true)),
        ] {
            let mut request = args!({"markdown": "x"});
            request[field] = value;
            let refused = server.call(tool, request);
            assert!(
                refused
                    .as_ref()
                    .is_err_and(|e| e.starts_with(&format!("{field} is for a model: "))),
                "{tool} {field}: {refused:?}"
            );
        }
        let md_scenario = server.call(
            "forge_calculate",
            args!({"file_path": "memo.md", "scenario": "s"}),
        );
        assert!(md_scenario.is_err_and(|e| e.starts_with("scenario is for a model")));
        let missing = server.call("forge_validate", args!({"file_path": "gone.md"}));
        assert!(missing.is_err_and(|e| e.starts_with("Cannot read gone.md: ")));
        let outside = server.call("forge_validate", args!({"file_path": "/etc/memo.md"}));
        assert!(outside.is_err(), "a write-up outside the root");
        // A model outside the root is refused, and not read
        let other = tempfile::tempdir().expect("temp dir");
        std::fs::write(other.path().join("m.yaml"), MODEL).expect("model written");
        let far = format!("[40]({}#price)", other.path().join("m.yaml").display());
        let checked = call(&server, "forge_validate", args!({"markdown": far}));
        assert_eq!(checked["passed"], false);
        let why = checked["not_forges"][0]["reason"]
            .as_str()
            .unwrap_or_default();
        assert!(why.contains("outside"), "{why}");
        // A model's own file still works as before
        let model = call(&server, "forge_validate", args!({"file_path": "m.yaml"}));
        assert!(model.get("write_up").is_none(), "{model}");
        drop(dir);
    }
}
