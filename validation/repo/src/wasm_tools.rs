//! forge-wasm's README has a row for each of its tools.
//!
//! `docs/EMBEDDING.md` sends a reader to the table of `forge-wasm/README.md`
//! for the tools of the WebAssembly module and their arguments, so each name
//! of `TOOLS` in `forge-wasm/src/lib.rs` is in the table's first column
//! (roadmap F-WASM-README-INSIGHTS).

/// The names in `pub const TOOLS: [&str; N] = [...]`, in their order.
#[must_use]
pub fn tools_in(lib: &str) -> Vec<String> {
    let after = lib
        .split_once("pub const TOOLS")
        .map_or("", |(_, rest)| rest);
    let list = after
        .split_once("= [")
        .and_then(|(_, rest)| rest.split_once("];"))
        .map_or("", |(list, _)| list);
    list.split(',')
        .map(|item| item.trim().trim_matches('"').to_string())
        .filter(|name| !name.is_empty())
        .collect()
}

/// Every name in backticks in the first column of the README's tables.
#[must_use]
pub fn rows_in(readme: &str) -> Vec<String> {
    readme
        .lines()
        .filter_map(|line| line.strip_prefix("| "))
        .filter_map(|row| row.split_once(" |"))
        .flat_map(|(first, _)| first.split('`').skip(1).step_by(2).map(str::to_string))
        .collect()
}

/// The tools that have no row.
#[must_use]
pub fn without_a_row(tools: &[String], rows: &[String]) -> Vec<String> {
    tools
        .iter()
        .filter(|t| !rows.contains(t))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read;

    #[test]
    fn every_tool_of_the_module_has_a_row_in_its_readme() {
        let tools = tools_in(&read("forge-wasm/src/lib.rs"));
        assert!(tools.len() > 20, "{tools:?}");
        assert!(tools.contains(&"insights".to_string()));
        let rows = rows_in(&read("forge-wasm/README.md"));
        assert_eq!(without_a_row(&tools, &rows), Vec::<String>::new());
    }

    #[test]
    fn a_tool_with_no_row_is_named() {
        let lib = "/// x\npub const TOOLS: [&str; 3] = [\n    \"validate\",\n    \"insights\",\n    \"functions\",\n];\n";
        let readme = "| Tool | Arguments |\n| --- | --- |\n| `validate` | `expectations` |\n| `functions`, `templates` (`name`) | none |\n";
        let tools = tools_in(lib);
        assert_eq!(tools, ["validate", "insights", "functions"]);
        let rows = rows_in(readme);
        assert_eq!(rows, ["validate", "functions", "templates", "name"]);
        assert_eq!(without_a_row(&tools, &rows), ["insights"]);
    }

    #[test]
    fn a_file_with_no_list_has_no_tools() {
        assert_eq!(tools_in("no list here"), Vec::<String>::new());
        assert_eq!(tools_in("pub const TOOLS: [&str; 0]"), Vec::<String>::new());
    }
}
