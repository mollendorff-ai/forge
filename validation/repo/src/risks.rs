//! The register of known risks (`docs/architecture/16-RISKS.md`) names
//! roadmap items that exist, and none that is done.
//!
//! Each open risk names the lane and item that own it, or says it is
//! accepted. An item is renamed, or done and the row left behind: the
//! release's checklist reads the page (`docs/MAINTAINING.md`, step 4), and
//! this check fails first. A row whose item is done goes to the page's
//! Closed table. A row marked accepted may name a done item, the one that
//! decided it (roadmap A-RISKS-CHECK).

use serde_json::Value;

/// The heading of the table of closed risks, which ends the open ones.
pub const CLOSED: &str = "## Closed";

/// The open risks of the register: the first and third cells (the risk and
/// its owner) of every table row before [`CLOSED`], headers and separator
/// rows left out.
#[must_use]
pub fn open_rows(page: &str) -> Vec<(String, String)> {
    let open = page.split(CLOSED).next().unwrap_or_default();
    open.lines()
        .filter(|line| line.starts_with("| ") && !line.starts_with("| ---"))
        .filter_map(|line| {
            let cells: Vec<&str> = line
                .trim_start_matches("| ")
                .trim_end_matches(" |")
                .split(" | ")
                .collect();
            match cells.as_slice() {
                [risk, _, owner, ..] if *risk != "Risk" => {
                    Some(((*risk).to_string(), (*owner).to_string()))
                },
                _ => None,
            }
        })
        .collect()
}

/// The roadmap item ids an owner names, in order.
///
/// An id is a word of capitals, digits and hyphens, a capital first and a
/// hyphen inside (`E-DEEP-TREE-STACK`, `T1-NO-SKIPPING`). A link's target
/// and an ADR's number are not items.
#[must_use]
pub fn item_ids_in(owner: &str) -> Vec<String> {
    let mut text = String::new();
    let mut rest = owner;
    while let Some(at) = rest.find("](") {
        text.push_str(&rest[..at]);
        rest = rest[at..].split_once(')').map_or("", |(_, after)| after);
    }
    text.push_str(rest);
    text.split(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-'))
        .filter(|word| {
            word.starts_with(|c: char| c.is_ascii_uppercase())
                && word.contains('-')
                && !word.ends_with('-')
                && !word.starts_with("ADR-")
        })
        .map(str::to_string)
        .collect()
}

/// The ids of a lane roadmap's `done` list.
#[must_use]
pub fn done_ids(roadmap: &Value) -> Vec<String> {
    roadmap["done"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item["id"].as_str().map(str::to_string))
        .collect()
}

/// What is wrong with the open rows: an item in no roadmap (`known` holds
/// every id of every roadmap), and an item that is done in a row not
/// marked accepted.
#[must_use]
pub fn row_problems(rows: &[(String, String)], known: &[String], done: &[String]) -> Vec<String> {
    let mut problems = Vec::new();
    for (risk, owner) in rows {
        for id in item_ids_in(owner) {
            if !known.contains(&id) {
                problems.push(format!("{risk}: {id} is in no roadmap"));
            } else if done.contains(&id) && !owner.starts_with("accepted") {
                problems.push(format!("{risk}: {id} is done; move the row to Closed"));
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lanes::{item_ids, lane_ids};
    use crate::read;
    use serde_json::json;

    fn yaml(path: &str) -> Value {
        let parsed = yaml_serde::from_str::<Value>(&read(path));
        assert!(parsed.is_ok(), "{path} is not YAML");
        parsed.unwrap_or_default()
    }

    const PAGE: &str = "\
# 16 - Known risks

| Risk | Effect | Owner | Last read |
| --- | --- | --- | --- |
| A slow import | 30 s | engine, E-IMPORT-QUADRATIC | 2026-12-06 |
| A shortage of runners | No log | accepted, E-QUEUE: re-run ([SESSIONS.md](../SESSIONS.md)) | 2026-12-06 |
| Short | row |

## Closed

| Risk | Closed |
| --- | --- |
| An old one | 2026-12-06, E-OLD-ONE |
";

    fn rows() -> Vec<(String, String)> {
        vec![
            (
                "A slow import".to_string(),
                "engine, E-IMPORT-QUADRATIC".to_string(),
            ),
            (
                "A shortage of runners".to_string(),
                "accepted, E-QUEUE: re-run ([SESSIONS.md](../SESSIONS.md))".to_string(),
            ),
        ]
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn open_rows_are_the_risk_and_owner_of_each_row_before_closed() {
        assert_eq!(open_rows(PAGE), rows());
        assert_eq!(open_rows(""), Vec::<(String, String)>::new());
    }

    #[test]
    fn item_ids_leave_out_links_adrs_and_words_that_are_not_ids() {
        assert_eq!(
            item_ids_in("engine, by ADR-070, T1-NO-SKIPPING; see [08](08-API-SERVER.md) and X-"),
            ids(&["T1-NO-SKIPPING"])
        );
        assert_eq!(
            item_ids_in("accepted ([12](12-SECURITY.md"),
            Vec::<String>::new()
        );
        assert_eq!(
            item_ids_in("features, F-SERVE-SLOW-ENDPOINTS; E-BAYESIAN-COST"),
            ids(&["F-SERVE-SLOW-ENDPOINTS", "E-BAYESIAN-COST"])
        );
    }

    #[test]
    fn done_ids_are_the_done_list_only() {
        let roadmap = json!({
            "backlog": [{"id": "E-2"}],
            "done": [{"id": "E-1"}, {"title": "no id"}],
        });
        assert_eq!(done_ids(&roadmap), ids(&["E-1"]));
        assert_eq!(done_ids(&json!({})), Vec::<String>::new());
    }

    #[test]
    fn an_unknown_item_and_a_done_one_not_accepted_are_named() {
        let known = ids(&["E-IMPORT-QUADRATIC", "E-QUEUE"]);
        assert_eq!(row_problems(&rows(), &known, &[]), Vec::<String>::new());
        let done = ids(&["E-IMPORT-QUADRATIC", "E-QUEUE"]);
        assert_eq!(
            row_problems(&rows(), &known, &done),
            ["A slow import: E-IMPORT-QUADRATIC is done; move the row to Closed"]
        );
        assert_eq!(
            row_problems(&rows(), &ids(&["E-QUEUE"]), &[]),
            ["A slow import: E-IMPORT-QUADRATIC is in no roadmap"]
        );
    }

    #[test]
    fn every_open_risk_names_items_that_exist_and_are_not_done() {
        let lanes = lane_ids(&yaml(".asimov/project.yaml"));
        assert!(!lanes.is_empty(), "no lanes in .asimov/project.yaml");
        let mut known = item_ids(&yaml(".asimov/roadmap.yaml"));
        let mut done = Vec::new();
        for lane in lanes {
            let roadmap = yaml(&format!(".asimov/roadmap/{lane}.yaml"));
            known.extend(item_ids(&roadmap));
            done.extend(done_ids(&roadmap));
            let log = crate::roadmap_log::log_of(crate::root(), &lane);
            known.extend(item_ids(&log));
            done.extend(done_ids(&log));
        }
        let rows = open_rows(&read("docs/architecture/16-RISKS.md"));
        assert!(
            rows.len() > 10,
            "the register has {} open risks",
            rows.len()
        );
        assert_eq!(row_problems(&rows, &known, &done), Vec::<String>::new());
    }
}
