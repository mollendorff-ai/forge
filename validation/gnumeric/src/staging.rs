//! The model a case is run in: its formula, beside the tables and includes of
//! the spec it came from, in a temporary folder of its own.

use std::fmt::Write;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::types::{extract_table_data_yaml, TestSpec};

/// A scalar `name` of the `assumptions` group that calculates `formula`.
#[must_use]
pub fn scalar(name: &str, formula: &str) -> String {
    let escaped = formula.replace('"', "\\\"");
    format!("  {name}:\n    value: null\n    formula: \"{escaped}\"\n")
}

/// Copies the spec's included files into `dir`, the folder of the generated
/// model, and returns its `_includes:` section naming those copies.
fn includes_for(spec: &TestSpec, source: &Path, dir: &Path) -> io::Result<String> {
    let mut block = String::new();
    for include in &spec.includes {
        let file = source.with_file_name(&include.file);
        let name = file.file_name().ok_or_else(|| {
            io::Error::other(format!("include without a file name: {}", file.display()))
        })?;
        fs::copy(&file, dir.join(name)).map_err(|e| {
            io::Error::other(format!("Failed to copy include {}: {e}", file.display()))
        })?;
        if block.is_empty() {
            block.push_str("_includes:\n");
        }
        let _ = writeln!(
            block,
            "  - file: {}\n    as: {}",
            name.to_string_lossy(),
            include.namespace
        );
    }
    Ok(block)
}

/// Writes a model as `name` in a new temporary folder.
///
/// The model is the version, the includes and tables of the spec `source`
/// (copies of the included files beside it), then an `assumptions` group of
/// `scalars`. Returns the folder and the model's path.
///
/// # Errors
///
/// Returns an error if the folder cannot be made, an include copied, or the
/// model written.
pub fn stage(
    source: &Path,
    forge_version: &str,
    scalars: &str,
    name: &str,
) -> Result<(tempfile::TempDir, PathBuf), String> {
    let spec = fs::read_to_string(source)
        .ok()
        .and_then(|content| yaml_serde::from_str::<TestSpec>(&content).ok());
    tempfile::tempdir()
        .and_then(|dir| {
            let (includes, tables) = match &spec {
                Some(spec) => (
                    includes_for(spec, source, dir.path())?,
                    extract_table_data_yaml(spec),
                ),
                None => (String::new(), String::new()),
            };
            let path = dir.path().join(name);
            fs::write(
                &path,
                format!(
                    "_forge_version: \"{forge_version}\"\n{includes}{tables}assumptions:\n{scalars}"
                ),
            )
            .map(|()| (dir, path))
        })
        .map_err(|e| format!("Failed to stage the model: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::serial;

    #[test]
    fn a_scalar_quotes_its_formula() {
        assert_eq!(
            scalar("test_0", r#"=LEN("ab")"#),
            "  test_0:\n    value: null\n    formula: \"=LEN(\\\"ab\\\")\"\n"
        );
    }

    #[test]
    fn a_model_carries_the_tables_and_includes_of_its_spec() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let spec = dir.path().join("spec.yaml");
        fs::write(
            &spec,
            "_forge_version: \"5.0.0\"\n_includes:\n  - file: rates.yaml\n    as: r\n  - file: more.yaml\n    as: m\nt:\n  v: [1, 2]\n",
        )
        .unwrap();
        fs::write(dir.path().join("rates.yaml"), "rate: 0.1\n").unwrap();
        fs::write(dir.path().join("more.yaml"), "more: 2\n").unwrap();
        let (staged, path) =
            stage(&spec, "5.0.0", &scalar("test_result", "=1"), "test.yaml").unwrap();
        assert_eq!(path, staged.path().join("test.yaml"));
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "_forge_version: \"5.0.0\"\n_includes:\n  - file: rates.yaml\n    as: r\n  - file: more.yaml\n    as: m\nt:\n  v: [1, 2]\nassumptions:\n  test_result:\n    value: null\n    formula: \"=1\"\n"
        );
        assert_eq!(
            fs::read_to_string(staged.path().join("rates.yaml")).unwrap(),
            "rate: 0.1\n"
        );
    }

    #[test]
    fn a_spec_that_cannot_be_read_gives_a_model_of_the_formula_alone() {
        let _serial = serial();
        let (_staged, path) = stage(Path::new("missing.yaml"), "1.0.0", "", "m.yaml").unwrap();
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            "_forge_version: \"1.0.0\"\nassumptions:\n"
        );
    }

    #[test]
    fn an_include_that_cannot_be_copied_is_an_error() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let spec = dir.path().join("spec.yaml");
        let with_include = |file: &str| {
            fs::write(
                &spec,
                format!("_forge_version: \"5.0.0\"\n_includes:\n  - file: \"{file}\"\n    as: r\n"),
            )
            .unwrap();
            stage(&spec, "5.0.0", "", "m.yaml").map(|_| ())
        };
        assert!(
            with_include("absent.yaml").is_err_and(|e| e.starts_with(&format!(
                "Failed to stage the model: Failed to copy include {}: ",
                dir.path().join("absent.yaml").display()
            )))
        );
        assert_eq!(
            with_include(".."),
            Err(format!(
                "Failed to stage the model: include without a file name: {}",
                dir.path().join("..").display()
            ))
        );
    }

    #[test]
    fn a_model_with_nowhere_to_go_is_an_error() {
        let _serial = serial();
        let before = std::env::temp_dir();
        std::env::set_var("TMPDIR", "/nonexistent/forge-e2e-gnumeric");
        let staged = stage(Path::new("missing.yaml"), "1.0.0", "", "m.yaml").map(|_| ());
        std::env::set_var("TMPDIR", before);
        assert!(staged.is_err_and(|e| e.starts_with("Failed to stage the model: ")));
    }
}
