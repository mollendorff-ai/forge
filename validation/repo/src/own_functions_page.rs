//! The rules `docs/FEATURES.md` gives for Forge's own functions are what
//! Forge calculates (roadmap M-FORGE-OWN-FUNCTIONS-DEFINED).
//!
//! Its table under "Forge's own functions in a cell" has a formula and its
//! result in each row; each formula is calculated and compared, so the page
//! fails when `VARIANCE_STATUS`'s 1% band or another rule changes.

/// The `(formula, result)` rows of the page's table.
#[must_use]
pub fn rows(page: &str) -> Vec<(String, String)> {
    let section = page
        .split("### Forge's own functions in a cell")
        .nth(1)
        .unwrap_or_default();
    let section = section.split("\n---").next().unwrap_or_default();
    section
        .lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            let formula = cells.get(1)?.strip_prefix("`=")?.strip_suffix('`')?;
            Some((format!("={formula}"), (*cells.get(2)?).to_string()))
        })
        .collect()
}

/// What `forge calculate` gives the formula: the scalar's value, or `error`.
///
/// # Panics
///
/// Panics if the model cannot be written in `dir`.
#[must_use]
pub fn calculated(formula: &str, dir: &std::path::Path) -> String {
    let path = dir.join("cell.yaml");
    let model =
        format!("_forge_version: \"5.0.0\"\ncell:\n  value: null\n  formula: '{formula}'\n");
    std::fs::write(&path, model).expect("the model is written");
    let ran = crate::forge(&["calculate", path.to_str().expect("UTF-8"), "--dry-run"]);
    if !ran.success() {
        return "error".to_string();
    }
    ran.out
        .lines()
        .find_map(|l| l.trim().strip_prefix("cell = "))
        .unwrap_or_default()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_rules_are_what_forge_calculates() {
        let page = crate::read("docs/FEATURES.md");
        let rows = rows(&page);
        assert!(rows.len() >= 20, "only {} rows found", rows.len());
        let dir = tempfile::tempdir().unwrap();
        for (formula, shown) in rows {
            assert_eq!(calculated(&formula, dir.path()), shown, "{formula}");
        }
    }

    #[test]
    fn rows_are_read_from_a_table_and_a_missing_section_has_none() {
        let page = "### Forge's own functions in a cell\n\n| a | b |\n| `=X(1)` | 2 |\n| text | 3 |\n| `=W(1)`\n| `=V(1) | 5 |\n\n---\n| `=Y(1)` | 4 |\n";
        assert_eq!(rows(page), [("=X(1)".to_string(), "2".to_string())]);
        assert_eq!(rows("nothing"), Vec::<(String, String)>::new());
    }

    #[test]
    fn a_formula_that_fails_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(calculated("=1 +", dir.path()), "error");
    }
}
