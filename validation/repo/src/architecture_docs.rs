//! The architecture pages in `docs/architecture` cannot point at what is gone.
//!
//! Every link and anchor in them resolves, every repository path named by the
//! pages that describe today's code exists, every ADR is in the index, and
//! every module of `src/lib.rs` is in the module map (roadmap T1-CLAIMS).
//! Every ADR states its status, and the index gives the same one: the index
//! once said ADR-076's step 4 was not built when the ADR said it was, and
//! ADR-083 said its steps 4 to 6 were not built when the index said they were.
//! The index gives each ADR the title of its first heading.
//!
//! The ADRs are records of a decision at their date, so a path an ADR names
//! is not checked; their links are.

use std::path::Path;

/// The folders a repository path named in a page starts with.
const TOP: [&str; 10] = [
    "src/",
    "forge-wasm/",
    "studio/",
    "validation/",
    "schema/",
    "examples/",
    "editors/",
    "scripts/",
    "test-data/",
    ".github/",
];

/// `doc` without its fenced code blocks (diagrams, YAML, shell).
#[must_use]
pub fn prose(doc: &str) -> String {
    let mut out = String::new();
    let mut fenced = false;
    for line in doc.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if !fenced {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The targets of the Markdown links `[text](target)` in `doc`'s prose,
/// outside code spans, that are files of this repository (no scheme), each
/// with its `#anchor` if it has one.
#[must_use]
pub fn local_links(doc: &str) -> Vec<String> {
    let text: String = prose(doc).split('`').step_by(2).collect();
    let mut links = Vec::new();
    for (at, _) in text.match_indices("](") {
        let rest = &text[at + 2..];
        let Some(end) = rest.find(')') else {
            continue;
        };
        let target = &rest[..end];
        if !target.is_empty() && !target.contains(':') {
            links.push(target.to_string());
        }
    }
    links
}

/// The anchor GitHub gives a heading: lower case, letters, digits, `-` and
/// `_` kept, each space a `-`, everything else dropped.
#[must_use]
pub fn slug(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

/// The anchors of `doc`'s headings.
#[must_use]
pub fn anchors(doc: &str) -> Vec<String> {
    prose(doc)
        .lines()
        .filter_map(|line| {
            let text = line.trim_start_matches('#');
            (text.len() < line.len() && text.starts_with(' ')).then(|| slug(text))
        })
        .collect()
}

/// The repository paths `doc` names in code spans (`src/core/mod.rs`),
/// each once. A span with a placeholder (`<family>`, `*`, `5.N.0`) or a
/// space is not a path.
#[must_use]
pub fn named_paths(doc: &str) -> Vec<String> {
    let text = prose(doc);
    let mut paths: Vec<String> = Vec::new();
    for span in text.split('`').skip(1).step_by(2) {
        let placeholder = span.contains(|c: char| c.is_whitespace() || "*<>{}".contains(c))
            || span.contains("N.0");
        if !placeholder
            && TOP.iter().any(|top| span.starts_with(top))
            && !paths.iter().any(|p| p == span)
        {
            paths.push(span.to_string());
        }
    }
    paths
}

/// What is wrong with the link `target` in the page at `page`: `None` when
/// its file exists and, if it names an anchor in a Markdown file, that file
/// has the heading.
#[must_use]
pub fn broken_link(page: &Path, target: &str) -> Option<String> {
    let (file, anchor) = target
        .split_once('#')
        .map_or((target, None), |(file, anchor)| (file, Some(anchor)));
    let dir = page.parent().unwrap_or(page);
    let path = if file.is_empty() {
        page.to_path_buf()
    } else {
        dir.join(file)
    };
    if !path.exists() {
        return Some(format!("{target}: no such file"));
    }
    let anchor = anchor?;
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    if anchors(&text).iter().any(|a| a == anchor) {
        None
    } else {
        Some(format!("{target}: no heading with that anchor"))
    }
}

/// The statuses an ADR can have, the longer first where one ends another.
pub const STATUSES: [&str; 7] = [
    "Proposed",
    "Partly superseded",
    "Superseded",
    "Not implemented",
    "Implemented",
    "Accepted",
    "Restored",
];

/// An ADR's status as it writes it, without bold: the text after
/// `**Status:**` (or `**Status**:`), or the first line under a `## Status` heading.
#[must_use]
pub fn adr_status(doc: &str) -> Option<String> {
    let mut lines = doc.lines();
    while let Some(line) = lines.next() {
        if let Some(rest) = line
            .strip_prefix("**Status:**")
            .or_else(|| line.strip_prefix("**Status**:"))
        {
            return Some(rest.replace("**", "").trim().to_string());
        }
        if line.trim() == "## Status" {
            let first = lines.by_ref().find(|l| !l.trim().is_empty())?;
            return Some(first.replace("**", "").trim().to_string());
        }
    }
    None
}

/// The status a status text starts with, one of [`STATUSES`].
#[must_use]
pub fn status_word(status: &str) -> Option<&'static str> {
    STATUSES
        .into_iter()
        .find(|word| status.to_lowercase().starts_with(&word.to_lowercase()))
}

/// The rows of the ADR index: each ADR's file and the status the index gives.
#[must_use]
pub fn index_statuses(index: &str) -> Vec<(String, String)> {
    index
        .lines()
        .filter_map(|line| {
            let (_, link) = line.strip_prefix("| [ADR-")?.split_once("](")?;
            let (file, _) = link.split_once(')')?;
            let row = line.trim_end().trim_end_matches('|').trim_end();
            let status = row.rsplit(" | ").next().unwrap_or(row).trim();
            Some((file.to_string(), status.to_string()))
        })
        .collect()
}

/// What is wrong with the index's status of the ADR `file`, if anything.
///
/// `own` is the ADR's own status. `None` when both start with the same status,
/// and the index says something is "not yet" built exactly when the ADR does.
#[must_use]
pub fn status_mismatch(file: &str, index: &str, own: &str) -> Option<String> {
    let Some(word) = status_word(own) else {
        return Some(format!(
            "{file}: the ADR's status is none of {STATUSES:?}: {own}"
        ));
    };
    if status_word(index) != Some(word) {
        return Some(format!(
            "{file}: the index says \"{index}\", the ADR \"{own}\""
        ));
    }
    let not_yet = |s: &str| s.to_lowercase().contains("not yet");
    match (not_yet(index), not_yet(own)) {
        (true, false) => Some(format!(
            "the index says \"{index}\", but the ADR has nothing not yet built: \"{own}\""
        )),
        (false, true) => Some(format!(
            "{file}: the ADR says \"{own}\", but the index has nothing not yet built: \"{index}\""
        )),
        _ => None,
    }
}

/// An ADR's title: its first heading, after `# ADR-NNN: `.
#[must_use]
pub fn adr_title(doc: &str) -> Option<&str> {
    let heading = doc.lines().next()?.strip_prefix("# ADR-")?;
    Some(heading.split_once(": ")?.1.trim())
}

/// What is wrong with the index's title of the ADR `file`, whose own title is
/// `own`: `None` when they are the same, word for word.
#[must_use]
pub fn title_mismatch(file: &str, index: &str, own: &str) -> Option<String> {
    (index != own).then(|| format!("{file}: the index says \"{index}\", the ADR \"{own}\""))
}

/// The rows of the ADR index: each ADR's file and the title the index gives.
#[must_use]
pub fn index_titles(index: &str) -> Vec<(String, String)> {
    index
        .lines()
        .filter_map(|line| {
            let (_, link) = line.strip_prefix("| [ADR-")?.split_once("](")?;
            let (file, rest) = link.split_once(") | ")?;
            let (title, _) = rest.split_once(" | ")?;
            Some((file.to_string(), title.trim().to_string()))
        })
        .collect()
}

/// The modules a crate's `lib.rs` declares (`pub mod name;`) that `text`
/// does not name as a file in a code span (`` `name.rs` ``), in order.
#[must_use]
pub fn modules_not_named(lib: &str, text: &str) -> Vec<String> {
    lib.lines()
        .filter_map(|line| line.strip_prefix("pub mod ")?.strip_suffix(';'))
        .filter(|module| !text.contains(&format!("`{module}.rs`")))
        .map(str::to_string)
        .collect()
}

/// The part of page 07 that lists `validation/repo`'s checks: from its
/// sentence naming the crate to the next heading.
#[must_use]
pub fn repo_checks_section(page: &str) -> &str {
    let after = page
        .split_once("(crate `mollendorff-forge-repo`)")
        .map_or("", |(_, rest)| rest);
    after.split("\n## ").next().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{read, root};

    /// The Markdown files of `docs/architecture`, by name.
    fn pages() -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(root().join("docs/architecture"))
            .expect("docs/architecture")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .filter(|name| {
                Path::new(name)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
            })
            .collect();
        names.sort();
        names
    }

    /// The pages that describe the code as it is today: the numbered pages
    /// and the index, not the ADRs.
    fn current_pages() -> Vec<String> {
        pages()
            .into_iter()
            .filter(|name| !name.starts_with("ADR-"))
            .collect()
    }

    #[test]
    fn prose_leaves_out_fenced_blocks() {
        let doc = "a\n```mermaid\nb[\"x\"](y)\n```\nc\n";
        assert_eq!(prose(doc), "a\nc\n");
    }

    #[test]
    fn links_are_local_targets_outside_code_blocks() {
        let doc = "[a](01-X.md#part) [b](https://example.com) [c](../../README.md)\n\
                   `#,##0;[Red](#,##0)` [empty]() a ](without an end\n\
                   ```text\n[d](gone.md)\n```\n";
        assert_eq!(local_links(doc), ["01-X.md#part", "../../README.md"]);
    }

    #[test]
    fn slugs_are_githubs() {
        assert_eq!(slug("01 - Components"), "01---components");
        assert_eq!(
            slug(" PREV: columns that read the row above"),
            "prev-columns-that-read-the-row-above"
        );
        assert_eq!(slug("Add a `forge` command"), "add-a-forge-command");
        assert_eq!(slug("Coûts_unitaires"), "coûts_unitaires");
    }

    #[test]
    fn anchors_are_headings_outside_code_blocks() {
        let doc = "# Title\n## Two words\n#not a heading\n```\n# comment\n```\n";
        assert_eq!(anchors(doc), ["title", "two-words"]);
    }

    #[test]
    fn named_paths_are_concrete_repository_paths() {
        let doc = "`src/lib.rs`, `src/lib.rs` again, `src/mcp/server/*_tools.rs`, \
                   `evaluator/<family>`, `schema/forge-v5.N.0.schema.json`, `cargo test`, \
                   `core::precision`, `.github/workflows/ci.yml`\n```\n`src/gone.rs`\n```\n";
        assert_eq!(named_paths(doc), ["src/lib.rs", ".github/workflows/ci.yml"]);
    }

    #[test]
    fn a_link_is_broken_by_a_missing_file_or_anchor() {
        let page = root().join("docs/architecture/README.md");
        assert_eq!(broken_link(&page, "00-OVERVIEW.md"), None);
        assert_eq!(broken_link(&page, "00-OVERVIEW.md#principles"), None);
        assert_eq!(broken_link(&page, "#pages"), None);
        assert_eq!(broken_link(&page, "../../src/"), None);
        assert_eq!(
            broken_link(&page, "99-GONE.md"),
            Some("99-GONE.md: no such file".to_string())
        );
        assert_eq!(
            broken_link(&page, "00-OVERVIEW.md#gone"),
            Some("00-OVERVIEW.md#gone: no heading with that anchor".to_string())
        );
    }

    /// The broken links of the architecture page `name`, given its text
    fn broken_in(name: &str, text: &str) -> Vec<String> {
        let page = root().join("docs/architecture").join(name);
        local_links(text)
            .iter()
            .filter_map(|target| broken_link(&page, target).map(|why| format!("{name}: {why}")))
            .collect()
    }

    /// How many paths the page `name` names, given its text, and those that
    /// do not exist
    fn missing_in(name: &str, text: &str) -> (usize, Vec<String>) {
        let named = named_paths(text);
        let missing = named
            .iter()
            .filter(|path| !root().join(path).exists())
            .map(|path| format!("{name}: {path}"))
            .collect();
        (named.len(), missing)
    }

    #[test]
    fn every_link_in_the_architecture_pages_resolves() {
        let broken: Vec<String> = pages()
            .iter()
            .flat_map(|name| broken_in(name, &read(&format!("docs/architecture/{name}"))))
            .collect();
        assert!(broken.is_empty(), "broken links: {broken:#?}");
    }

    #[test]
    fn a_broken_link_is_named_with_its_page() {
        assert_eq!(
            broken_in("README.md", "[gone](99-GONE.md) and [here](00-OVERVIEW.md)"),
            ["README.md: 99-GONE.md: no such file"]
        );
    }

    #[test]
    fn every_path_the_current_pages_name_exists() {
        let mut named = 0;
        let mut missing = Vec::new();
        for name in current_pages() {
            let (count, gone) = missing_in(&name, &read(&format!("docs/architecture/{name}")));
            named += count;
            missing.extend(gone);
        }
        assert!(named > 100, "the pages name the code they describe");
        assert!(missing.is_empty(), "paths that do not exist: {missing:#?}");
    }

    #[test]
    fn a_path_that_does_not_exist_is_named_with_its_page() {
        assert_eq!(
            missing_in("x.md", "`src/lib.rs` and `src/gone_for_good.rs`"),
            (2, vec!["x.md: src/gone_for_good.rs".to_string()])
        );
    }

    #[test]
    fn every_adr_is_in_the_index() {
        let index = read("docs/architecture/README.md");
        let missing: Vec<String> = pages()
            .into_iter()
            .filter(|name| name.starts_with("ADR-") && !index.contains(&format!("]({name})")))
            .collect();
        assert!(
            missing.is_empty(),
            "ADRs missing from the index: {missing:?}"
        );
    }

    #[test]
    fn every_module_of_the_crate_is_in_the_module_map() {
        let map = read("docs/architecture/01-COMPONENT-ARCHITECTURE.md");
        let missing: Vec<String> = read("src/lib.rs")
            .lines()
            .filter_map(|line| line.strip_prefix("pub mod "))
            .map(|rest| rest.trim_end_matches(';').to_string())
            .filter(|module| !map.contains(&format!("| `{module}` |")))
            .collect();
        assert!(
            missing.is_empty(),
            "modules missing from the module map in 01-COMPONENT-ARCHITECTURE.md: {missing:?}"
        );
    }

    #[test]
    fn a_module_is_named_by_its_file_in_a_code_span() {
        let lib = "//! doc\npub mod lanes;\npub mod risks;\nmod private;\npub mod inline {\n";
        assert_eq!(
            modules_not_named(lib, "| `lanes.rs` | ... |\n| risks | ... |"),
            ["risks"]
        );
        assert_eq!(
            modules_not_named(lib, "`lanes.rs`, `risks.rs`"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn the_repo_checks_section_runs_to_the_next_heading() {
        let page =
            "intro `x.rs`\n(crate `mollendorff-forge-repo`) checks:\n| `a.rs` |\n## Next\n`b.rs`";
        assert_eq!(repo_checks_section(page), " checks:\n| `a.rs` |");
        assert_eq!(repo_checks_section("no crate named"), "");
    }

    #[test]
    fn every_check_of_validation_repo_is_in_page_07s_table() {
        let page = read("docs/architecture/07-TESTING-ARCHITECTURE.md");
        let section = repo_checks_section(&page);
        assert!(
            section.contains("`lanes.rs`"),
            "page 07 has no table of validation/repo's checks"
        );
        assert_eq!(
            modules_not_named(&read("validation/repo/src/lib.rs"), section),
            Vec::<String>::new(),
            "modules of validation/repo missing from 07-TESTING-ARCHITECTURE.md's table"
        );
    }

    #[test]
    fn an_adr_states_its_status_in_either_form() {
        assert_eq!(
            adr_status("# ADR\n\n**Status:** **Accepted** - v1\n").as_deref(),
            Some("Accepted - v1")
        );
        assert_eq!(
            adr_status("# ADR\n## Status\n\n**Superseded** (by 2)\n").as_deref(),
            Some("Superseded (by 2)")
        );
        assert_eq!(
            adr_status("**Status**: Accepted (updated)\n").as_deref(),
            Some("Accepted (updated)")
        );
        assert_eq!(adr_status("# ADR\n## Status\n\n"), None);
        assert_eq!(adr_status("# ADR\n"), None);
    }

    #[test]
    fn a_status_starts_with_one_of_the_statuses() {
        assert_eq!(
            status_word("Partly superseded (see)"),
            Some("Partly superseded")
        );
        assert_eq!(status_word("superseded by ADR-072"), Some("Superseded"));
        assert_eq!(status_word("Accepted by merging"), Some("Accepted"));
        assert_eq!(status_word("Proposed"), Some("Proposed"));
        assert_eq!(status_word("Draft"), None);
    }

    #[test]
    fn the_index_gives_each_adr_its_file_and_status() {
        let index = "| ADR | Title | Status |\n|-----|\n| [ADR-001](ADR-001-NO-GRPC.md) | No gRPC | Accepted |\n| [ADR-2](x.md) | A | B | Superseded; by 3 |\n| [ADR-3] | no link |\n| [ADR-4](open | A |\n";
        assert_eq!(
            index_statuses(index),
            [
                ("ADR-001-NO-GRPC.md".to_string(), "Accepted".to_string()),
                ("x.md".to_string(), "Superseded; by 3".to_string()),
            ]
        );
    }

    #[test]
    fn the_index_and_the_adr_disagree_on_a_status_or_on_what_is_not_built() {
        assert_eq!(
            status_mismatch("x.md", "Accepted; built", "Accepted (2026-11-22)"),
            None
        );
        assert_eq!(
            status_mismatch(
                "x.md",
                "Accepted; step 4 not yet",
                "Accepted; step 4 not yet built"
            ),
            None
        );
        assert!(status_mismatch("x.md", "Accepted", "Draft")
            .unwrap()
            .contains("none of"));
        assert!(status_mismatch("x.md", "Partly superseded", "Accepted")
            .unwrap()
            .contains("x.md: the index says \"Partly superseded\""));
        assert!(status_mismatch(
            "x.md",
            "Accepted; step 4 not yet",
            "Accepted. Steps 1 to 4 built"
        )
        .unwrap()
        .contains("nothing not yet built"));
        assert!(status_mismatch(
            "x.md",
            "Accepted; steps 1 to 6 built",
            "Accepted; steps 4 to 6 not yet built"
        )
        .unwrap()
        .contains("x.md: the ADR says \"Accepted; steps 4 to 6 not yet built\""));
    }

    #[test]
    fn an_adr_title_is_its_first_heading_after_the_number() {
        assert_eq!(
            adr_title("# ADR-001: HTTP REST Over gRPC\n**Status:**"),
            Some("HTTP REST Over gRPC")
        );
        assert_eq!(adr_title("# Forge architecture\n"), None);
        assert_eq!(adr_title("# ADR-001 without a colon\n"), None);
        assert_eq!(adr_title(""), None);
    }

    #[test]
    fn the_index_and_the_adr_disagree_on_a_title() {
        assert_eq!(title_mismatch("x.md", "No LSP", "No LSP"), None);
        assert_eq!(
            title_mismatch("x.md", "No LSP", "No Language Server Protocol").as_deref(),
            Some("x.md: the index says \"No LSP\", the ADR \"No Language Server Protocol\"")
        );
    }

    #[test]
    fn the_index_gives_each_adr_its_title() {
        let index = "| ADR | Title | Status |\n| [ADR-001](ADR-001-NO-GRPC.md) | HTTP REST Over gRPC | Accepted |\n| [ADR-3] | no link |\n| [ADR-4](open | A |\n| [ADR-5](x.md) | no status |\n";
        assert_eq!(
            index_titles(index),
            [(
                "ADR-001-NO-GRPC.md".to_string(),
                "HTTP REST Over gRPC".to_string()
            )]
        );
    }

    #[test]
    fn every_adr_has_the_title_the_index_gives() {
        let index = read("docs/architecture/README.md");
        let rows = index_titles(&index);
        assert!(rows.len() >= 70, "only {} ADRs in the index", rows.len());
        let wrong: Vec<String> = rows
            .iter()
            .filter_map(|(file, title)| {
                let doc = read(&format!("docs/architecture/{file}"));
                let own = adr_title(&doc).unwrap_or_default();
                title_mismatch(file, title, own)
            })
            .collect();
        assert_eq!(wrong, Vec::<String>::new());
    }

    #[test]
    fn every_adr_states_the_status_the_index_gives() {
        let index = read("docs/architecture/README.md");
        let rows = index_statuses(&index);
        let count = rows.len();
        assert!(count >= 70, "only {count} ADRs in the index");
        let wrong: Vec<String> = rows
            .iter()
            .filter_map(|(file, status)| {
                let doc = read(&format!("docs/architecture/{file}"));
                let own = adr_status(&doc).unwrap_or_default();
                status_mismatch(file, status, &own)
            })
            .collect();
        assert_eq!(wrong, Vec::<String>::new());
    }
}
