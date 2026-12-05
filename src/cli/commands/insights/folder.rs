//! The models of a folder (ADR-082, decision 1): each YAML file in it that no
//! other file of the folder includes, in name order. An included file that
//! names outputs of its own (a tornado, a simulation's outputs, a game) is a
//! model too: `examples/bagel/bagel.yaml` is included by the price war, and
//! has the tornado the year's profit is checked from. So in `examples/bagel`
//! every file is a model except `costs.yaml` and `costs_risk.yaml`.

use crate::error::{ForgeError, ForgeResult};
use crate::parser;
use crate::types::ParsedModel;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// A file of the folder, and its model or why it could not be read.
pub(super) type Read = (PathBuf, ForgeResult<ParsedModel>);

/// The models of `dir`, each read.
///
/// # Errors
///
/// Returns an error if the folder cannot be listed.
pub(super) fn models(dir: &Path) -> ForgeResult<Vec<Read>> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(ForgeError::Io)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && matches!(
                    path.extension().and_then(std::ffi::OsStr::to_str),
                    Some("yaml" | "yml")
                )
        })
        .collect();
    files.sort();
    let read: Vec<Read> = files
        .into_iter()
        .map(|file| {
            let model = parser::parse_model(&file);
            (file, model)
        })
        .collect();
    let included: BTreeSet<PathBuf> = read
        .iter()
        .filter_map(|(_, model)| model.as_ref().ok())
        .flat_map(|model| model.resolved_includes.values())
        .map(|include| canonical(&include.resolved_path))
        .collect();
    Ok(read
        .into_iter()
        .filter(|(file, model)| {
            !included.contains(&canonical(file)) || model.as_ref().is_ok_and(names_outputs)
        })
        .collect())
}

/// The path with `..` and links resolved, so that two names of one file
/// compare equal; as it is when it cannot be.
fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// Whether a model names outputs of its own.
fn names_outputs(model: &ParsedModel) -> bool {
    !model.games.is_empty()
        || model
            .analyses
            .iter()
            .any(|a| a == "tornado" || a == "monte_carlo")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bagel_file_is_a_model_except_the_two_cost_files() {
        let found = models(Path::new("examples/bagel"));
        assert!(found.is_ok(), "{found:?}");
        let names: Vec<String> = found
            .unwrap_or_default()
            .iter()
            .map(|(file, _)| file.display().to_string())
            .collect();
        let expected: Vec<String> = [
            "actual",
            "bagel",
            "bagel_mini",
            "bagel_mini_simulate",
            "bagel_simulate",
            "first_month",
            "price_war",
            "second_shop",
            "slow_week",
            "street_fund",
            "wait_option",
        ]
        .iter()
        .map(|name| format!("examples/bagel/{name}.yaml"))
        .collect();
        assert_eq!(names, expected);
        assert!(models(Path::new("examples/bagel/none")).is_err());
    }

    #[test]
    fn an_included_file_with_a_simulation_or_a_game_is_a_model_and_one_without_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let files = [
            (
                "main.yml",
                "_forge_version: \"5.5.0\"
_includes:
  - {file: sim.yaml, as: sim}
  - {file: game.yaml, as: game}
  - {file: plain.yaml, as: plain}
x: {formula: \"=@sim.a.x + @plain.k\"}
",
            ),
            (
                "sim.yaml",
                "_forge_version: \"5.1.0\"
a:
  x: {value: 1, formula: \"=MC.Uniform(0, 2)\"}
monte_carlo:
  iterations: 100
  outputs:
    - variable: a.x
",
            ),
            (
                "game.yaml",
                "_forge_version: \"5.5.0\"
games:
  g:
    players: [me, you]
    strategies: [a, b]
    symmetric: true
    payoffs:
      a: {a: 1, b: 0}
      b: {a: 0, b: 1}
",
            ),
            ("plain.yaml", "_forge_version: \"5.1.0\"\nk: 2\n"),
            ("notes.txt", "not a model"),
        ];
        for (name, text) in files {
            std::fs::write(dir.path().join(name), text).unwrap();
        }
        let found = models(dir.path()).unwrap_or_default();
        let names: Vec<String> = found
            .iter()
            .map(|(file, _)| file.display().to_string())
            .collect();
        let expected: Vec<String> = ["game.yaml", "main.yml", "sim.yaml"]
            .iter()
            .map(|name| dir.path().join(name).display().to_string())
            .collect();
        assert_eq!(names, expected);
        assert_eq!(canonical(Path::new("no/such")), Path::new("no/such"));
    }
}
