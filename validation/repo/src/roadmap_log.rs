//! The logs of finished items, `.asimov/done/<lane>.yaml` (ADR-098).
//!
//! A roadmap holds what is open; at a release the finished items move, word
//! for word, to their lane's log by `scripts/roadmap-archive.py`. The checks
//! read a log like a roadmap: an item id is in one place across roadmaps and
//! logs, and a risk's owner that is done is found in a log too.

use serde_json::Value;
use std::path::Path;

/// A lane's log under `root`, parsed; a lane that has none yet has an empty
/// one.
///
/// # Panics
///
/// Panics, naming the file, if the log cannot be read or is not YAML.
#[must_use]
pub fn log_of(root: &Path, lane: &str) -> Value {
    let path = root.join(".asimov/done").join(format!("{lane}.yaml"));
    if !path.is_file() {
        return serde_json::json!({"done": []});
    }
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    yaml_serde::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// What is wrong with a log: it holds `done:` as a list, and nothing else.
#[must_use]
pub fn log_problems(log: &Value) -> Vec<String> {
    let mut problems = Vec::new();
    if !log["done"].is_array() {
        problems.push("`done:` is not a list".to_string());
    }
    let keys = log.as_object().map_or(0, serde_json::Map::len);
    if keys != 1 {
        problems.push(format!("a log holds `done:` alone, not {keys} keys"));
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lanes::item_ids;
    use crate::{read, root};
    use serde_json::json;
    use std::fs;
    use std::process::Command;

    const ROADMAP: &str = "# a lane\ncurrent: {}\nbacklog:\n  - id: X-OPEN\n    title: \"open\"\ndone:\n  # a note\n  - id: X-ONE\n    title: \"one\"\n    built: \"2026-12-01: a: b\"\n  - id: X-TWO\n    title: \"two\"\n";

    fn script(root: &Path, lane: &str) -> std::process::Output {
        Command::new("python3")
            .arg("-I")
            .arg(crate::root().join("scripts/roadmap-archive.py"))
            .args([lane, "--root"])
            .arg(root)
            .output()
            .expect("python3 runs")
    }

    fn lane_in(roadmap: &str, log: Option<&str>) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".asimov/roadmap")).unwrap();
        fs::write(dir.path().join(".asimov/roadmap/x.yaml"), roadmap).unwrap();
        if let Some(log) = log {
            fs::create_dir_all(dir.path().join(".asimov/done")).unwrap();
            fs::write(dir.path().join(".asimov/done/x.yaml"), log).unwrap();
        }
        dir
    }

    fn file(dir: &tempfile::TempDir, path: &str) -> String {
        fs::read_to_string(dir.path().join(path)).unwrap()
    }

    #[test]
    fn the_script_moves_done_items_word_for_word_and_prints_their_ids() {
        let dir = lane_in(ROADMAP, None);
        let out = script(dir.path(), "x");
        assert_eq!(String::from_utf8_lossy(&out.stdout), "X-ONE\nX-TWO\n");
        let log = file(&dir, ".asimov/done/x.yaml");
        assert_eq!(
            log,
            "done:\n  # a note\n  - id: X-ONE\n    title: \"one\"\n    built: \"2026-12-01: a: b\"\n  - id: X-TWO\n    title: \"two\"\n"
        );
        let road = file(&dir, ".asimov/roadmap/x.yaml");
        assert_eq!(
            road,
            "# a lane\ncurrent: {}\nbacklog:\n  - id: X-OPEN\n    title: \"open\"\ndone: []\n"
        );
        let mut ids = item_ids(&yaml_serde::from_str::<Value>(&road).unwrap());
        ids.extend(item_ids(&log_of(dir.path(), "x")));
        ids.sort();
        assert_eq!(ids, ["X-ONE", "X-OPEN", "X-TWO"]);
        assert_eq!(log_problems(&log_of(dir.path(), "x")), Vec::<String>::new());
    }

    #[test]
    fn a_second_move_appends_to_the_log_and_an_empty_done_moves_nothing() {
        let dir = lane_in(ROADMAP, Some("done:\n  - id: X-OLD\n    title: \"old\"\n"));
        let out = script(dir.path(), "x");
        assert_eq!(String::from_utf8_lossy(&out.stdout), "X-ONE\nX-TWO\n");
        let log = file(&dir, ".asimov/done/x.yaml");
        assert!(
            log.starts_with("done:\n  - id: X-OLD\n    title: \"old\"\n  # a note\n  - id: X-ONE")
        );
        let again = script(dir.path(), "x");
        assert!(again.status.success());
        assert_eq!(String::from_utf8_lossy(&again.stdout), "");
        assert_eq!(file(&dir, ".asimov/done/x.yaml"), log);
    }

    #[test]
    fn the_script_refuses_what_it_cannot_move_and_changes_nothing() {
        for (roadmap, log, said) in [
            ("a:\ndone:\ndone:\n", None, "one `done:`"),
            (
                "done:\n  - id: X-1\nlater:\n  - id: X-2\n",
                None,
                "last list",
            ),
            (
                "done:\n  - id: X-1\n",
                Some("items:\n"),
                "must start with `done:`",
            ),
        ] {
            let dir = lane_in(roadmap, log);
            let out = script(dir.path(), "x");
            assert!(!out.status.success());
            assert!(
                String::from_utf8_lossy(&out.stderr).contains(said),
                "{said}"
            );
            assert_eq!(file(&dir, ".asimov/roadmap/x.yaml"), roadmap);
        }
        let usage = Command::new("python3")
            .args(["-I"])
            .arg(root().join("scripts/roadmap-archive.py"))
            .output()
            .unwrap();
        assert!(
            String::from_utf8_lossy(&usage.stderr).contains("scripts/roadmap-archive.py <lane>")
        );
    }

    #[test]
    fn a_log_of_one_id_in_two_places_is_found_by_the_id_check() {
        let dir = lane_in("done:\n  - id: X-1\n", Some("done:\n  - id: X-1\n"));
        let mut ids = item_ids(
            &yaml_serde::from_str::<Value>(&file(&dir, ".asimov/roadmap/x.yaml")).unwrap(),
        );
        ids.extend(item_ids(&log_of(dir.path(), "x")));
        assert_eq!(crate::lanes::repeated(&ids), ["X-1"]);
    }

    #[test]
    fn a_lane_with_no_log_has_an_empty_one_and_a_bad_log_is_named() {
        let dir = lane_in("done: []\n", None);
        assert_eq!(log_of(dir.path(), "x"), json!({"done": []}));
        assert_eq!(
            log_problems(&json!({"done": [], "extra": 1})),
            ["a log holds `done:` alone, not 2 keys"]
        );
        assert_eq!(
            log_problems(&json!({"done": "x"})),
            ["`done:` is not a list"]
        );
        assert_eq!(log_problems(&json!(null)).len(), 2);
    }

    #[test]
    fn the_logs_of_the_repository_are_lists_of_items() {
        for lane in
            crate::lanes::lane_ids(&yaml_serde::from_str(&read(".asimov/project.yaml")).unwrap())
        {
            assert_eq!(
                log_problems(&log_of(root(), &lane)),
                Vec::<String>::new(),
                "{lane}"
            );
        }
    }

    #[test]
    fn open_items_are_listed_with_their_models_by_the_script_of_ids() {
        let dir = lane_in("backlog:\n  - id: \"X-A\"\n    title: \"a title\"\n    model: \"Sonnet 5.5, low: x\"\n  - id: X-B\n    title: \"b\"\ndone:\n  - id: X-C\n    title: c\n", None);
        let out = Command::new("sh")
            .arg(root().join("scripts/roadmap-ids.sh"))
            .arg("x")
            .env("ROADMAP_ROOT", dir.path())
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "X-A\tSonnet 5.5, low: x\ta title\nX-B\t\tb\n"
        );
    }

    fn log_with(bytes: &[u8]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".asimov/done")).unwrap();
        fs::write(dir.path().join(".asimov/done/x.yaml"), bytes).unwrap();
        dir
    }

    #[test]
    #[should_panic(expected = "x.yaml: stream did not contain valid UTF-8")]
    fn a_log_that_cannot_be_read_is_named_in_the_panic() {
        let dir = log_with(&[0xff, 0xfe]);
        let _ = log_of(dir.path(), "x");
    }

    #[test]
    #[should_panic(expected = "x.yaml: ")]
    fn a_log_that_is_not_yaml_is_named_in_the_panic() {
        let dir = log_with(b"done: [\n");
        let _ = log_of(dir.path(), "x");
    }
}
