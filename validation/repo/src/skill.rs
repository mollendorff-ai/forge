//! The Agent Skill for modelling with Forge follows the Agent Skills
//! specification, and what it tells an agent to do happens (roadmap
//! A12-FORGE-SKILL).
//!
//! `skills/forge-modelling/SKILL.md` is read by agents that may know nothing
//! else of Forge, so a wrong line in it is a wrong step in every agent that
//! loads it. It is checked in three ways:
//!
//! - **Its format**, as the specification has it (agentskills.io/specification,
//!   read on 2026-11-24 from its source, `docs/specification.mdx` of
//!   agentskills/agentskills at 83021e2, with the reference validator
//!   `skills-ref` beside it): YAML frontmatter with only the six fields the
//!   specification defines; a `name` of 1 to 64 characters, `a-z`, `0-9` and
//!   hyphens, neither first nor last, never two in a row, and the name of its
//!   folder; a `description` of 1 to 1,024 characters and a `compatibility`
//!   of at most 500; `metadata` that maps names to strings; and, as it
//!   recommends, a body under 500 lines and about 5,000 tokens.
//! - **Its commands**, as [`crate::guide`] checks a lesson: its `$ forge`
//!   blocks run in a copy of `examples/`, the model it writes is written
//!   there first, and every line it shows is one the command prints.
//! - **Its MCP table**: each tool, with the arguments the table gives it, is
//!   called on `forge mcp`, in the order of the steps, on the skill's model.
//!
//! Its install line is checked by [`crate::install_script`].

use serde_json::Value;

/// The skill, by its path from the top
pub const SKILL: &str = "skills/forge-modelling/SKILL.md";

/// The skill's reference of the model file, a short model for each kind of
/// question, which an agent reads when it writes one
pub const YAML_REFERENCE: &str = "skills/forge-modelling/references/yaml.md";

/// The frontmatter fields the specification defines
pub const FIELDS: [&str; 6] = [
    "name",
    "description",
    "license",
    "compatibility",
    "metadata",
    "allowed-tools",
];

/// The longest body the specification recommends: under 500 lines, and
/// under about 5,000 tokens, counted as four characters a token.
pub const MOST_LINES: usize = 499;
/// See [`MOST_LINES`]
pub const MOST_CHARACTERS: usize = 20_000;

/// A skill's frontmatter, between its first two `---` lines, and its body.
/// None without frontmatter.
#[must_use]
pub fn split(doc: &str) -> Option<(&str, &str)> {
    let rest = doc.strip_prefix("---\n")?;
    let end = rest.find("\n---\n")?;
    Some((&rest[..end], &rest[end + 5..]))
}

/// What `name` breaks of the specification's rules for a skill in the
/// folder `folder`.
#[must_use]
pub fn name_errors(name: &str, folder: &str) -> Vec<String> {
    let mut errors = Vec::new();
    let length = name.chars().count();
    if !(1..=64).contains(&length) {
        errors.push(format!("name is {length} characters, not 1 to 64"));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        errors.push(format!("name {name} has a character not in a-z, 0-9 or -"));
    }
    if name.starts_with('-') || name.ends_with('-') {
        errors.push(format!("name {name} starts or ends with a hyphen"));
    }
    if name.contains("--") {
        errors.push(format!("name {name} has two hyphens in a row"));
    }
    if name != folder {
        errors.push(format!("name {name} is not its folder's, {folder}"));
    }
    errors
}

/// Whether a field is text of 1 to `most` characters.
fn is_text(field: &Value, most: usize) -> bool {
    field
        .as_str()
        .is_some_and(|text| (1..=most).contains(&text.chars().count()))
}

/// What the skill `doc`, in the folder `folder`, breaks of the
/// specification.
#[must_use]
pub fn spec_errors(doc: &str, folder: &str) -> Vec<String> {
    let Some((front, body)) = split(doc) else {
        return vec!["no frontmatter between two --- lines".to_string()];
    };
    let Ok(Value::Object(fields)) = yaml_serde::from_str::<Value>(front) else {
        return vec!["the frontmatter is not a YAML mapping".to_string()];
    };
    let mut errors: Vec<String> = fields
        .keys()
        .filter(|key| !FIELDS.contains(&key.as_str()))
        .map(|key| format!("{key} is not a field of the specification"))
        .collect();
    match fields.get("name").and_then(Value::as_str) {
        Some(name) => errors.extend(name_errors(name, folder)),
        None => errors.push("no name".to_string()),
    }
    let limits = [
        ("description", 1024, true),
        ("compatibility", 500, false),
        ("license", usize::MAX, false),
        ("allowed-tools", usize::MAX, false),
    ];
    for (field, most, required) in limits {
        match fields.get(field) {
            None if !required => {},
            Some(value) if is_text(value, most) => {},
            _ => errors.push(format!("{field} is not text of 1 to {most} characters")),
        }
    }
    if let Some(metadata) = fields.get("metadata") {
        if !metadata
            .as_object()
            .is_some_and(|map| map.values().all(Value::is_string))
        {
            errors.push("metadata does not map names to strings".to_string());
        }
    }
    let lines = body.lines().count();
    if lines > MOST_LINES {
        errors.push(format!("the body is {lines} lines, not under 500"));
    }
    let characters = body.chars().count();
    if characters > MOST_CHARACTERS {
        errors.push(format!(
            "the body is {characters} characters, about {} tokens, not under 5,000",
            characters / 4
        ));
    }
    errors
}

/// The model a page has the reader write as `file`: its `yaml` block headed
/// `# file`, without the header. None if it has none.
#[must_use]
pub fn written_model(doc: &str, file: &str) -> Option<String> {
    let header = format!("# {file}");
    crate::guide::fenced_blocks(doc)
        .into_iter()
        .find(|(lang, block)| lang == "yaml" && block.first() == Some(&header))
        .map(|(_, block)| block[1..].join("\n") + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_rules::Session;
    use serde_json::json;

    const GOOD: &str = "---\nname: forge-modelling\ndescription: Models.\n---\n\nBody\n";

    #[test]
    fn the_frontmatter_is_between_the_first_two_rules() {
        assert_eq!(
            split(GOOD),
            Some(("name: forge-modelling\ndescription: Models.", "\nBody\n"))
        );
        assert_eq!(split("name: x\n---\n"), None);
        assert_eq!(split("---\nname: x\n"), None);
    }

    #[test]
    fn a_name_follows_the_specifications_rules() {
        assert_eq!(
            name_errors("pdf-processing", "pdf-processing"),
            Vec::<String>::new()
        );
        assert_eq!(name_errors("v2-tools", "v2-tools"), Vec::<String>::new());
        let one = |name: &str| {
            let errors = name_errors(name, name);
            assert_eq!(errors.len(), 1, "{name}: {errors:?}");
            errors[0].clone()
        };
        assert!(one("PDF-Processing").contains("a-z, 0-9 or -"));
        assert!(one("coût").contains("a-z, 0-9 or -"));
        assert!(one("-pdf").contains("starts or ends"));
        assert!(one("pdf-").contains("starts or ends"));
        assert!(one("pdf--processing").contains("two hyphens"));
        assert!(one("").contains("0 characters"));
        assert!(one(&"a".repeat(65)).contains("65 characters"));
        assert_eq!(
            name_errors("pdf", "pdfs"),
            ["name pdf is not its folder's, pdfs"]
        );
    }

    #[test]
    fn a_skill_with_only_the_required_fields_or_all_of_them_follows_it() {
        assert_eq!(spec_errors(GOOD, "forge-modelling"), Vec::<String>::new());
        let all = "---\nname: a\ndescription: d\nlicense: MIT\ncompatibility: c\n\
                   metadata:\n  author: me\n  version: \"1.0\"\nallowed-tools: Bash(forge:*) Read\n---\n";
        assert_eq!(spec_errors(all, "a"), Vec::<String>::new());
    }

    #[test]
    fn each_way_of_breaking_the_specification_is_named() {
        let errors =
            |front: &str, body: &str| spec_errors(&format!("---\n{front}\n---\n{body}"), "a");
        assert_eq!(
            spec_errors("no frontmatter", "a"),
            ["no frontmatter between two --- lines"]
        );
        assert_eq!(
            errors("- a list", ""),
            ["the frontmatter is not a YAML mapping"]
        );
        assert_eq!(
            errors("name: [", ""),
            ["the frontmatter is not a YAML mapping"]
        );
        assert_eq!(
            errors("description: d\nversion: 1", ""),
            ["version is not a field of the specification", "no name"]
        );
        assert_eq!(
            errors("name: a", ""),
            ["description is not text of 1 to 1024 characters"]
        );
        assert_eq!(
            errors(&format!("name: a\ndescription: {}", "d".repeat(1025)), ""),
            ["description is not text of 1 to 1024 characters"]
        );
        assert_eq!(
            errors("name: a\ndescription: 7", ""),
            ["description is not text of 1 to 1024 characters"]
        );
        assert_eq!(
            errors(
                &format!(
                    "name: a\ndescription: d\ncompatibility: {}",
                    "c".repeat(501)
                ),
                ""
            ),
            ["compatibility is not text of 1 to 500 characters"]
        );
        assert_eq!(
            errors("name: a\ndescription: d\nmetadata:\n  version: 1", ""),
            ["metadata does not map names to strings"]
        );
        assert_eq!(
            errors("name: a\ndescription: d\nmetadata: text", ""),
            ["metadata does not map names to strings"]
        );
        assert_eq!(
            errors("name: B\ndescription: d", ""),
            [
                "name B has a character not in a-z, 0-9 or -",
                "name B is not its folder's, a"
            ]
        );
        assert_eq!(
            errors("name: a\ndescription: d", &"line\n".repeat(500)),
            ["the body is 500 lines, not under 500"]
        );
        assert_eq!(
            errors("name: a\ndescription: d", &"line\n".repeat(499)),
            Vec::<String>::new()
        );
        assert_eq!(
            errors("name: a\ndescription: d", &"x".repeat(20_001)),
            ["the body is 20001 characters, about 5000 tokens, not under 5,000"]
        );
    }

    #[test]
    fn the_skill_follows_the_specification() {
        let folder = std::path::Path::new(SKILL)
            .parent()
            .and_then(|dir| dir.file_name())
            .and_then(|name| name.to_str())
            .expect("the skill's folder");
        assert_eq!(folder, "forge-modelling");
        assert_eq!(
            spec_errors(&crate::read(SKILL), folder),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_model_the_page_writes_is_found_by_its_file_name() {
        let doc = "```yaml\n# other.yaml\nx: 1\n```\n```text\n# shop.yaml\n```\n```yaml\n# shop.yaml\na: 1\nb: 2\n```\n";
        assert_eq!(
            written_model(doc, "shop.yaml"),
            Some("a: 1\nb: 2\n".to_string())
        );
        assert_eq!(written_model(doc, "none.yaml"), None);
    }

    #[test]
    fn the_skills_commands_print_what_it_shows() {
        // Its commands, files and links, as a lesson's
        let page = [SKILL.to_string()];
        assert_eq!(
            crate::guide::wrong_pages_of(&page, &crate::read),
            Vec::<String>::new()
        );
        // And how much of it that is: write the model, calculate, validate,
        // edit, see it stale, calculate, set a table's column (a dry run),
        // audit
        let doc = crate::read(SKILL);
        let (_dir, path) = crate::guide::page_folder();
        let mut run = |args: &[String]| crate::forge_in(&path, args);
        let ran = crate::guide::check_commands(SKILL, &doc, &mut run, &path);
        assert!(ran.is_ok(), "{ran:?}");
        let (checked, _) = ran.unwrap_or_default();
        assert_eq!(checked.written, 1);
        assert_eq!(checked.commands, 7);
        assert_eq!(checked.files, 1);
        assert!(checked.lines >= 20, "{checked:?}");
    }

    /// A tool's answer as JSON, after checking it did not fail.
    #[test]
    fn each_model_of_the_yaml_reference_gives_what_it_shows() {
        let page = [YAML_REFERENCE.to_string()];
        assert_eq!(
            crate::guide::wrong_pages_of(&page, &crate::read),
            Vec::<String>::new()
        );
        let doc = crate::read(YAML_REFERENCE);
        let (_dir, path) = crate::guide::page_folder();
        let mut run = |args: &[String]| crate::forge_in(&path, args);
        let ran = crate::guide::check_commands(YAML_REFERENCE, &doc, &mut run, &path);
        assert!(ran.is_ok(), "{ran:?}");
        let (checked, _) = ran.unwrap_or_default();
        assert_eq!(checked.written, 8);
        assert_eq!(checked.commands, 12);
        assert!(checked.lines >= 23, "{checked:?}");
    }

    #[test]
    fn the_skill_sends_an_agent_to_the_yaml_reference() {
        assert!(crate::read(SKILL).contains("(references/yaml.md)"));
    }

    /// The 2 KB summary does not show a tournament's keys, so the pages for
    /// an agent send one writing a game to the section's own view, which
    /// does (M-SCHEMA-SUMMARY-SECTION)
    #[test]
    fn the_pages_for_an_agent_send_a_game_to_its_sections_keys() {
        assert!(
            crate::read(YAML_REFERENCE).contains("Before a game, `forge schema --summary games`")
        );
        assert!(crate::read("docs/guide/ai.md").contains("`forge schema --summary games`"));
        assert!(crate::read("docs/MCP.md").contains("| `section` | string | no |"));
        let games = crate::forge(&["schema", "--summary", "games"]).printed();
        for key in ["tournament", "generations", "payoffs"] {
            assert!(games.contains(key), "{key}: {games}");
        }
        let summary = crate::forge(&["schema", "--summary"]).printed();
        assert!(!summary.contains("generations"), "{summary}");
    }

    /// Haiku 5.5 loaded the skill in two or three runs of five and went to
    /// the tools alone in the others; with its description saying to read it
    /// before the first tool, and what the tools alone leave out, it loaded
    /// it in five of five (M-HAIKU-LOADS-SKILL)
    #[test]
    fn the_description_says_to_read_the_skill_before_the_first_tool() {
        let doc = crate::read(SKILL);
        let front = split(&doc).map(|(front, _)| front).unwrap_or_default();
        let description = front
            .lines()
            .find_map(|line| line.strip_prefix("description: "))
            .unwrap_or_default();
        for said in [
            "Read it before the first forge_* tool call",
            "the chance across a range, the rival's reply, a choice made after a test",
            "how many sales a day to break even",
        ] {
            assert!(description.contains(said), "{said}");
        }
        assert!(description.chars().count() <= 1024);
    }

    /// No Haiku 5.5 run of twenty did step 6; with the skill's first screen
    /// saying what an answer ends with, each run that loaded the skill ended
    /// with the model, the validate verdict and a check (M-HAIKU-LOADS-SKILL)
    #[test]
    fn the_first_screen_says_what_an_answer_ends_with() {
        let doc = crate::read(SKILL);
        let first = doc.split("## 1. Get Forge").next().unwrap_or_default();
        for said in [
            "An answer is finished only by step 6",
            "the model file in full",
            "what `forge validate` said",
            "the result you checked another way",
            "with the command that gave it",
        ] {
            assert!(first.contains(said), "{said}");
        }
        assert!(doc.contains("## 6. Finish"));
    }

    /// Haiku 5.5 left these out of its models (M-AGENT-WEAK-MODEL): step 2
    /// names each before it offers the starter.
    #[test]
    fn the_skills_second_step_names_what_a_model_must_not_leave_out() {
        let doc = crate::read(SKILL);
        let step = doc
            .split("## 2. Write the model")
            .nth(1)
            .unwrap_or_default();
        let step = step.split("## 3.").next().unwrap_or_default();
        let starter = step.find("forge examples starter").unwrap_or(0);
        assert!(starter > 0);
        for asked in [
            "`forge simulate`",
            "`forge game`",
            "`forge decision-tree`",
            "`--vary node.branch`",
            "`forge simulate --seek`",
            "(references/yaml.md) now",
        ] {
            assert!(step.find(asked).is_some_and(|at| at < starter), "{asked}");
        }
    }

    /// Five Haiku 5.5 agents with the MCP server alone each read the
    /// reference first (M-WEAK-SERVER-AGAIN), took one row of its table and
    /// left the question's other part out: the parts come before the table.
    #[test]
    fn the_yaml_reference_names_every_part_of_a_question_before_its_table() {
        let doc = crate::read(YAML_REFERENCE);
        let table = doc.find("## Which model for which question").unwrap_or(0);
        assert!(table > 0);
        for asked in [
            "`forge simulate`",
            "`forge game`",
            "`forge decision-tree`",
            "`--vary node.branch`",
            "`forge simulate --seek`",
        ] {
            assert!(doc.find(asked).is_some_and(|at| at < table), "{asked}");
        }
    }

    /// A Haiku 5.5 agent copied the reference's tree, whose one decision is
    /// the root, and wrote the settlement's later offer as a `value:`
    /// (M-WEAK-SERVER-THIRD): the tree to copy has a choice after its chance.
    #[test]
    fn the_yaml_references_tree_has_a_choice_after_its_chance() {
        let doc = crate::read(YAML_REFERENCE);
        let section = doc
            .split("## Choices made in turn")
            .nth(1)
            .unwrap_or_default();
        let section = section.split("\n## ").next().unwrap_or_default();
        assert_eq!(section.matches("type: decision").count(), 2);
        assert_eq!(section.matches("type: chance").count(), 2);
        assert!(section.contains("At \"second_offer\": choose"));
        assert!(section.contains("other branches share what is left"));
    }

    /// Two Haiku 5.5 agents of three read `forge_examples name=decision-tree`
    /// rather than the reference and wrote the settlement's later offer as a
    /// `value:` (M-WEAK-SERVER-TREE); the third doubted `--vary`, thinking
    /// the other branch kept its probability. The example says both.
    #[test]
    fn the_decision_tree_example_says_every_choice_is_a_decision_node() {
        let served = crate::forge(&["examples", "decision-tree"]).printed();
        let said = served.split("_forge_version").next().unwrap_or_default();
        assert!(said.contains("Every choice is a decision node, a later one too"));
        assert!(said.contains("value: on the chance branch"));
        assert!(said.contains("--vary tech_outcome.success"));
        assert!(said.contains("keep their proportions and share what is left"));
        let help = crate::forge(&["decision-tree", "--help"]).printed();
        assert!(help.contains("other branches share what is left"), "{help}");
    }

    /// The test-market question of `fresh-questions` (F3) as a tree: a test
    /// of accuracy `a` and `b`, the chances after it by the reference's
    /// Bayes' rule, and the test free.
    fn test_market(a: f64, b: f64) -> String {
        let p: f64 = 0.5;
        let good = p.mul_add(a, (1.0 - p) * (1.0 - b));
        let after_good = p * a / good;
        let after_bad = p * (1.0 - a) / (1.0 - good);
        let market = |chance: f64| {
            format!(
                "      branches:\n        success: {{probability: {chance}, value: 3000000}}\n        failure: {{probability: {}, value: -2000000}}\n",
                1.0 - chance
            )
        };
        format!(
            "_forge_version: \"5.1.0\"\ndecision_tree:\n  name: Test first or launch now\n  root:\n    type: decision\n    name: Now\n    branches:\n      launch_now: {{next: market_now}}\n      test_first: {{cost: 0, next: test}}\n      drop: {{value: 0}}\n  nodes:\n    market_now:\n      type: chance\n{}    test:\n      type: chance\n      branches:\n        good: {{probability: {good}, next: after_good}}\n        bad: {{probability: {}, next: after_bad}}\n    after_good:\n      type: decision\n      branches:\n        launch: {{next: market_good}}\n        drop: {{value: 0}}\n    after_bad:\n      type: decision\n      branches:\n        launch: {{next: market_bad}}\n        drop: {{value: 0}}\n    market_good:\n      type: chance\n{}    market_bad:\n      type: chance\n{}",
            market(p),
            1.0 - good,
            market(after_good),
            market(after_bad)
        )
    }

    /// Haiku 5.5 gave the test market's worth as 1,000,000, what knowing for
    /// certain is worth, in every run (M-TEST-WORTH-NOT-PERFECT): the
    /// reference tells the two apart, and its way gives 600,000 and
    /// 1,000,000 on that question. Asked what the test is worth at most, two
    /// runs of three answered with the ceiling or with the gain net of the
    /// test's cost (M-TEST-WORTH-AT-MOST): both texts say which figure
    /// answers it.
    #[test]
    fn the_yaml_reference_tells_a_tests_worth_from_knowing_for_certain() {
        let doc = crate::read(YAML_REFERENCE);
        assert!(doc.contains("| What a test, survey or pilot that can be wrong is worth |"));
        let section = doc
            .split("### A test that can be wrong")
            .nth(1)
            .and_then(|rest| rest.split("\n## ").next())
            .unwrap_or_default();
        for said in [
            "Bayes' rule, never the accuracy itself",
            "`p·a + (1−p)·(1−b)`",
            "`p·a / (p·a + (1−p)·(1−b))`",
            "`p·(1−a) / (p·(1−a) + (1−p)·b)`",
            "the value of its branch with the test's `cost:` set to 0, less the best branch without the test",
            "the most any test could be worth",
            "Asked what a test is worth at most, answer with that difference, the first figure of the answer",
            "its cost is not taken off it",
            "a ceiling for any test: say it after, if at all, never as the answer",
            "Do not work out the tree of a test that is never wrong unless the user asks for it",
            "\"The test is worth at most 600,000: 1,100,000 with it free, less 500,000 without it. It costs 200,000, so testing gains 400,000.\"",
            "Never begin it with the value of knowing for certain.",
        ] {
            assert!(section.contains(said), "{said}");
        }
        let served = crate::forge(&["examples", "decision-tree"]).printed();
        for said in [
            "A test that can be wrong is a chance node",
            "Bayes' rule, never",
            "p*a / g, and\n# after a bad result p*(1-a) / (1-g)",
            "with the test's cost: 0, less the best branch without it",
            "not this test's worth",
            "Asked what a test is worth at most, answer with that difference, first",
            "its cost is not taken off it",
            "never as the answer",
            "Do not work out a test that is never wrong unless asked",
            "The test is worth at most 600,000: 1,100,000 with it\n# free, less 500,000 without it. It costs 200,000, so testing gains 400,000.",
        ] {
            assert!(served.contains(said), "{said}");
        }
        let dir = tempfile::tempdir().expect("a temporary folder");
        for (file, a, b, worth) in [
            ("imperfect.yaml", 0.8, 0.9, "$1,100,000.00"),
            ("certain.yaml", 1.0, 1.0, "$1,500,000.00"),
        ] {
            std::fs::write(dir.path().join(file), test_market(a, b)).expect("a model");
            let out = crate::forge_in(dir.path(), &["decision-tree", file]).printed();
            assert!(out.contains(&format!("test_first {worth}")), "{out}");
            assert!(out.contains("launch_now $500,000.00"), "{out}");
        }
    }

    /// `MC.Lognormal` takes the value's own mean and standard deviation, and
    /// R's `rlnorm` and Excel's `LOGNORM.INV` the logarithm's: the pages'
    /// conversion is the formulas they give, and Forge draws what they say
    /// (M-LOGNORMAL-DOCS).
    #[test]
    fn the_lognormal_conversion_the_pages_give_is_what_forge_draws() {
        let (mu, sigma): (f64, f64) = (4.6, 0.47);
        let mean = (sigma.mul_add(sigma / 2.0, mu)).exp();
        let sd = mean * (sigma * sigma).exp_m1().sqrt();
        assert_eq!(
            format!("{mean:.2} {sd:.2} {:.2}", mu.exp()),
            "111.10 55.24 99.48"
        );
        let (median, v): (f64, f64) = (100.0, 0.5);
        let from_median = median * v.mul_add(v, 1.0).sqrt();
        assert_eq!(
            format!("{from_median:.2} {:.2}", from_median * v),
            "111.80 55.90"
        );
        // docs/FUNCTIONS.md is written by CI from `forge functions --json`, so
        // the conversion is in docs/FEATURES.md, beside the distributions
        for page in [YAML_REFERENCE, "docs/FEATURES.md"] {
            let doc = crate::read(page);
            assert!(doc.contains("`MC.Lognormal(111.1, 55.24)`"), "{page}");
            assert!(doc.contains("logarithm"), "{page}");
        }
        assert!(crate::read("docs/FEATURES.md").contains("`MC.Lognormal(111.8, 55.9)`"));
        assert!(crate::read("docs/FUNCTIONS.md").contains("not its logarithm"));
        for page in [
            "docs/FEATURES.md",
            "docs/FPA-PREDICTION-METHODS.md",
            "docs/MCP.md",
        ] {
            let doc = crate::read(page);
            let row = doc
                .lines()
                .find(|l| l.contains("Lognormal"))
                .unwrap_or_default();
            assert!(
                row.contains("not") && row.contains("logarithm"),
                "{page}: {row}"
            );
        }
        let dir = tempfile::tempdir().expect("a temporary folder");
        std::fs::write(
            dir.path().join("price.yaml"),
            "_forge_version: \"5.1.0\"\nr:\n  price: {formula: \"=MC.Lognormal(111.1, 55.24)\", value: 100}\nmonte_carlo:\n  iterations: 50000\n  seed: 7\n  outputs:\n    - variable: r.price\n",
        )
        .expect("a model");
        let out = crate::forge_in(dir.path(), &["simulate", "price.yaml"]).printed();
        assert!(out.contains("Mean:      111.10"), "{out}");
        assert!(out.contains("Median:    99.48"), "{out}");
    }

    /// The reference's `--vary` block shows each switch's worth and the
    /// choices a step either side, and the text says what they and a tie
    /// region tell (M-TREE-VARY-VALUES): refuse is 39,920 at 62.40% and
    /// 40,080 at 62.60%: (40,080 - 39,920) / 2 = 80 for each 0.1 point.
    #[test]
    fn the_yaml_reference_says_what_a_switchs_values_and_a_tie_tell() {
        let doc = crate::read(YAML_REFERENCE);
        // The $80 from the block's own lines, which the reference's check runs
        let refuse_at = |at: &str| {
            doc.lines()
                .find(|l| l.trim_start().starts_with(&format!("at {at}%:")))
                .and_then(|l| l.rsplit('$').next())
                .and_then(|v| v.replace(',', "").parse::<f64>().ok())
        };
        let (below, above) = (refuse_at("62.40"), refuse_at("62.60"));
        let gain = (above.unwrap_or_default() - below.unwrap_or_default()) / 2.0;
        assert_eq!(gain.to_bits(), 80.0_f64.to_bits(), "{below:?} {above:?}");
        for said in [
            "the two lines under it give each choice a step either side",
            "refusing gains $80 on accepting for each 0.1 point of chance past 62.50%",
            "\"early\" or \"late\" (worth the same) up to 50.00%",
            "in between either is right",
        ] {
            assert!(doc.contains(said), "references/yaml.md says {said}");
        }
    }

    /// A Sonnet 5.5 agent set a chance input with `forge edit --set`, was
    /// refused without seeing it, and worked the case and the break-even out
    /// by hand (M-SKILL-ONE-CASE-OF-AN-UNCERTAIN-INPUT). The skill says a case
    /// is a scenario with `--plan`, and a break-even is `forge break-even`,
    /// and both do what it says. By hand: 250 grooms at 50 a month for 12
    /// months, less 100,000, is 50,000; with the chain taking a fifth of the
    /// revenue, 120,000 - 100,000 = 20,000; the break-even is 100,000 / 600 =
    /// 166.67 grooms a month.
    #[test]
    fn one_case_of_an_uncertain_input_is_a_scenario_at_plan() {
        let skill = crate::read(SKILL);
        for said in [
            "`forge break-even`, never your own arithmetic",
            "`forge calculate model.yaml --plan --scenario chain`",
            "`forge edit --set` refuses an `MC.` input",
            "an aside included (\"you need about 288 grooms a month to break even\"): one with no command that printed it is run first, a break-even with `forge break-even`, never from your own sum",
        ] {
            assert!(skill.contains(said), "SKILL.md says {said}");
        }
        let dir = tempfile::tempdir().expect("a temporary folder");
        std::fs::write(
            dir.path().join("salon.yaml"),
            "_forge_version: \"5.1.0\"\ninputs:\n  grooms: 250\n  price: 50\n  chain_opens: {formula: \"=MC.Discrete({0, 1}, {0.75, 0.25})\", value: 0}\nyear:\n  profit: {formula: \"=12 * inputs.grooms * inputs.price * (1 - 0.2 * inputs.chain_opens) - 100000\"}\nscenarios:\n  chain:\n    scalars:\n      inputs.chain_opens: 1\n",
        )
        .expect("a model");
        let set = crate::forge_in(
            dir.path(),
            &["edit", "salon.yaml", "--set", "inputs.chain_opens=1"],
        );
        assert_ne!(set.code, Some(0), "{}", set.out);
        assert!(set.err.contains("it is a formula"), "{}", set.err);
        let plan = crate::forge_in(dir.path(), &["calculate", "salon.yaml", "--plan"]).printed();
        assert!(plan.contains("year.profit = 50000"), "{plan}");
        let chain = crate::forge_in(
            dir.path(),
            &["calculate", "salon.yaml", "--plan", "--scenario", "chain"],
        )
        .printed();
        assert!(chain.contains("year.profit = 20000"), "{chain}");
        let even = crate::forge_in(
            dir.path(),
            &[
                "break-even",
                "salon.yaml",
                "--plan",
                "--output",
                "year.profit",
                "--vary",
                "inputs.grooms",
            ],
        )
        .printed();
        assert!(even.contains("166.67"), "{even}");
    }

    /// `forge audit` lists the inputs with no `source:` and says when a file
    /// has no `expect:` (F-AUDIT-ASSUMPTIONS). The skill tells an agent to
    /// label each number it makes up and to pin what it checked
    /// (M-SKILL-LABEL-INVENTED-INPUTS): its shop, written as the skill says,
    /// leaves the audit with nothing to list and passes its own `expect:`.
    #[test]
    fn the_skills_labelled_input_and_expect_leave_the_audit_nothing_to_list() {
        let skill = crate::read(SKILL);
        let labelled = "monthly_costs: {value: 3000, source: \"a guess: rent 2,000, power 1,000\", validation_status: ESTIMATED}";
        for said in [
            labelled,
            "`year.profit: 69600`",
            "`_forge_version: \"5.6.0\"`",
            "`forge audit` lists the inputs with no `source:`",
        ] {
            assert!(skill.contains(said), "SKILL.md says {said}");
        }
        let shop = written_model(&skill, "shop.yaml").expect("the skill writes shop.yaml");
        let dir = tempfile::tempdir().expect("a temporary folder");
        std::fs::write(dir.path().join("shop.yaml"), &shop).expect("a model");
        let bare = crate::forge_in(dir.path(), &["audit", "shop.yaml", "year.profit"]).printed();
        assert!(
            bare.contains("Inputs with no source: inputs.monthly_costs (1 of 1)"),
            "{bare}"
        );
        assert!(bare.contains("No expect: in this file"), "{bare}");
        // By hand: (20 × 200 + 40 × 120) × 12 − 3,000 × 12 = 105,600 − 36,000 = 69,600
        let labelled_shop = shop
            .replace("\"5.1.0\"", "\"5.6.0\"")
            .replace("monthly_costs: 3000", labelled)
            + "\nexpect:\n  year.profit: 69600\n";
        std::fs::write(dir.path().join("labelled.yaml"), labelled_shop).expect("a model");
        let _ = crate::forge_in(dir.path(), &["calculate", "labelled.yaml"]).printed();
        let checked = crate::forge_in(dir.path(), &["validate", "labelled.yaml"]).printed();
        assert!(checked.contains("1 expected results match"), "{checked}");
        let audit =
            crate::forge_in(dir.path(), &["audit", "labelled.yaml", "year.profit"]).printed();
        assert!(!audit.contains("Inputs with no source"), "{audit}");
        assert!(!audit.contains("No expect:"), "{audit}");
    }

    /// A Haiku 5.5 agent wrote a game's switchers as `MC.PERT`, was refused
    /// by `forge_game` and held them at their likely value, so its answer had
    /// no chance in it (M-SKILL-GAME-RANGE). The skill's rival bullet and the
    /// reference say what to do, and the reference's model gives the figures
    /// over MCP as its page shows them on the command line.
    #[test]
    fn a_rivals_reply_that_rests_on_a_range_gets_its_threshold_and_chance() {
        let skill = crate::read(SKILL);
        for said in [
            "the game takes it at plan (`forge game --plan`)",
            "`forge break-even --plan` on what the move adds",
            "its chance (`forge simulate`)",
            "Never stop at the plan's equilibrium",
        ] {
            assert!(skill.contains(said), "SKILL.md says {said}");
        }
        let doc = crate::read(YAML_REFERENCE);
        let section = doc
            .split("### A rival's reply that rests on a range")
            .nth(1)
            .unwrap_or_default();
        assert!(section.contains("Do not hold the range at its likely value"));
        assert!(section.contains("with `plan: true`"));
        let (dir, path) = crate::guide::page_folder();
        let model = written_model(section, "rivals_range.yaml").unwrap_or_default();
        std::fs::write(dir.path().join("rivals_range.yaml"), &model).unwrap();
        let mut s = Session::start(&path);
        let file = json!({"file_path": "rivals_range.yaml"});
        let refused = s.call("forge_game", &file);
        assert!(refused.failed && refused.text.contains("plan: true"));
        let game = answer(
            &mut s,
            "forge_game",
            &json!({"file_path": "rivals_range.yaml", "plan": true}),
        );
        let payoff = game[0]["equilibria"][0]["players"]["us"]["payoff"]
            .as_f64()
            .unwrap_or_default();
        assert_eq!(payoff.to_bits(), 8000.0_f64.to_bits());
        let even = answer(
            &mut s,
            "forge_break_even",
            &json!({"file_path": "rivals_range.yaml", "output": "month.cut_pays_alone",
                    "vary": "market.switchers", "plan": true}),
        );
        let at = even["solution"].as_f64().unwrap_or_default();
        assert!((at - 250.0).abs() < 1e-3, "{even}");
        let simulated = answer(&mut s, "forge_simulate", &file);
        let outputs = &simulated["monte_carlo_results"]["outputs"];
        let chance = |name: &str| {
            outputs[name]["thresholds"]["> 0"]
                .as_f64()
                .unwrap_or_default()
        };
        assert!((chance("month.cut_pays_alone") - 0.7188).abs() < 1e-4);
        assert!((chance("month.cut_pays_answering") - 0.875).abs() < 1e-4);
        assert!(section.contains("in 72 futures of 100; answering a cut pays in 88"));
    }

    /// A rival who answers next month is a tournament that goes on, and the
    /// answer is the figure of each plan against the rival, not the ranking
    /// (M-REFERENCE-REPEATED-GAME). The figures are worked out by hand: with
    /// 10,000 both holding, 10,400 cutting first, 7,000 holding while the
    /// rival cuts and 8,000 both cutting, holding for good against
    /// `tit_for_tat` earns 10,000 a round, and cutting for good
    /// `0.2 * 10,400 + 0.8 * 8,000 = 8,480` at a chance of 0.8 that the match
    /// goes on; they are equal at `(10,400 - 10,000) / (10,400 - 8,000) = 1/6`.
    #[test]
    fn a_rival_who_answers_next_month_is_a_tournament_that_goes_on() {
        let doc = crate::read(YAML_REFERENCE);
        let section = doc
            .split("### A rival who answers next month")
            .nth(1)
            .unwrap_or_default();
        assert!(section.contains("`continuation:`"));
        assert!(section.contains("It is not the ranking"));
        assert!(section.contains("holding earns 10,000 a month (`match.hold.rival`)"));
        assert!(section.contains("cutting for good 8,480 (`match.cut.rival`"));
        let (dir, path) = crate::guide::page_folder();
        let model = written_model(section, "rival_next_month.yaml").unwrap_or_default();
        std::fs::write(dir.path().join("rival_next_month.yaml"), &model).unwrap();
        let mut s = Session::start(&path);
        let played = answer(
            &mut s,
            "forge_game",
            &json!({"file_path": "rival_next_month.yaml"}),
        );
        let tournament = played
            .as_array()
            .and_then(|all| all.iter().find(|one| one["kind"] == "tournament"))
            .cloned()
            .unwrap_or_default();
        let against = |plan: &str| {
            tournament["matches"][plan]["rival"]
                .as_f64()
                .unwrap_or_default()
        };
        assert_eq!(against("hold").to_bits(), 10_000.0_f64.to_bits());
        assert!((against("cut") - 8_480.0).abs() < 1e-6, "{tournament}");
        let even = answer(
            &mut s,
            "forge_break_even",
            &json!({"file_path": "rival_next_month.yaml", "output": "month.cut_for_good_gain",
                    "vary": "market.stay", "min": 0, "max": 0.99}),
        );
        let at = even["solution"].as_f64().unwrap_or_default();
        assert!((at - 1.0 / 6.0).abs() < 1e-4, "{even}");
        assert!(section.contains("below a chance of 1/6 (0.1667) that it goes on"));
    }

    /// A session that wrote a game from `price_war.yaml` found the templates
    /// only after its model was written, and met the dynamics' baseline with
    /// no page saying a loss needs one (M-GAME-TEMPLATE-POINTERS): the
    /// reference and the games lesson name both before their first game.
    #[test]
    fn the_game_pages_send_a_reader_to_a_template_first() {
        let lesson = crate::read("docs/guide/06-what-will-they-do.md");
        let reference = crate::read(YAML_REFERENCE);
        let rival = reference
            .split("## A rival's reply\n")
            .nth(1)
            .unwrap_or_default();
        for (page, first_game) in [(lesson.as_str(), "## The game"), (rival, "games:")] {
            let before = page.split(first_game).next().unwrap_or_default();
            assert!(before.len() < page.len(), "{first_game}");
            for said in [
                "`forge templates`",
                "`forge edit model.yaml --insert game_of_two=duel`",
                "`chicken`",
                "`public-goods`",
                "`axelrod`",
                "`hawk-dove`",
            ] {
                assert!(before.contains(said), "{said} before {first_game}");
            }
            assert!(page.contains("a baseline above 2 is enough"));
        }
        let listed = crate::forge(&["templates"]).printed();
        for kind in ["game_of_two", "game_of_many", "tournament", "dynamics"] {
            assert!(listed.contains(kind), "{kind}");
        }
        // The error the pages quote, on a population whose table has a loss
        let (dir, path) = crate::guide::page_folder();
        let model = "_forge_version: \"5.5.0\"\ngames:\n  street:\n    players: [us, them]\n    strategies: [hold, cut]\n    symmetric: true\n    payoffs:\n      hold: {hold: 10, cut: -2}\n      cut: {hold: 12, cut: 4}\n    dynamics:\n      start: {hold: 0.9, cut: 0.1}\n      generations: 20\n";
        std::fs::write(dir.path().join("loss.yaml"), model).unwrap();
        let refused = crate::forge_in(&path, &["game".to_string(), "loss.yaml".to_string()]);
        assert!(
            refused.err.contains("a baseline above 2 is enough"),
            "{}",
            refused.err
        );
    }

    /// A Grok agent wrote `MC.Discrete([0, 50], [0.6, 0.4])` when the
    /// reference named the function and not how its lists are written: the
    /// reference's own `MC.Discrete` is a model Forge accepts, and the same
    /// with square brackets is not.
    #[test]
    fn the_yaml_references_discrete_distribution_is_written_as_forge_reads_it() {
        let doc = crate::read(YAML_REFERENCE);
        let call = doc
            .split("`MC.Discrete(")
            .nth(1)
            .and_then(|rest| rest.split('`').next())
            .unwrap_or_default();
        assert!(call.starts_with('{'), "{call}");
        let dir = tempfile::tempdir().expect("a temporary folder");
        let model = |formula: &str| {
            format!("_forge_version: \"5.1.0\"\nx:\n  exit: {{formula: \"=MC.Discrete({formula}\", value: 0}}\n")
        };
        std::fs::write(dir.path().join("braces.yaml"), model(call)).expect("a model");
        let squared = call.replace('{', "[").replace('}', "]");
        std::fs::write(dir.path().join("squared.yaml"), model(&squared)).expect("a model");
        assert!(crate::forge_in(dir.path(), &["validate", "braces.yaml"]).success());
        let refused = crate::forge_in(dir.path(), &["validate", "squared.yaml"]);
        assert!(!refused.success());
        assert!(
            refused.err.contains("MC.Discrete takes two arrays"),
            "{}",
            refused.err
        );
    }

    /// An agent passed a file of the reference's table to `forge_examples`,
    /// which knows only its own names: the table gives those too.
    #[test]
    fn the_yaml_references_example_names_are_ones_forge_examples_prints() {
        let doc = crate::read(YAML_REFERENCE);
        let section = doc
            .split("## Which model for which question")
            .nth(1)
            .unwrap_or_default();
        let table = section.split("\n## ").next().unwrap_or_default();
        let names: Vec<&str> = table
            .lines()
            .filter_map(|row| row.split(" | ").nth(3))
            .map(|cell| cell.trim_matches('`'))
            .filter(|name| !["forge examples", "---", "none"].contains(name))
            .collect();
        assert_eq!(
            names,
            [
                "starter",
                "breakeven",
                "monte-carlo",
                "scenarios",
                "decision-tree",
                "decision-tree",
                "chicken"
            ]
        );
        let listed = crate::forge(&["examples"]);
        for name in names {
            assert!(listed.out.contains(&format!("  {name} ")), "{name}");
        }
    }

    fn answer(s: &mut Session, tool: &str, arguments: &Value) -> Value {
        let answer = s.call(tool, arguments);
        assert!(!answer.failed, "{tool}: {}", answer.text);
        answer.json()
    }

    #[test]
    fn the_skills_finish_says_what_a_link_can_name_and_how_to_send_it() {
        let doc = crate::read(SKILL);
        for said in [
            "`?plan` for a model with `MC.` inputs",
            "or both (`?scenario=name&plan`)",
            "either the answer's file as `file_path` alone",
            "or its text as `markdown` alone",
            "never both, and no `plan`",
            "It cannot name yet what another command works out",
            "writes nothing: such a file keeps no results",
            "A model without `MC.` inputs holds its results only after this step",
            "`forge_calculate` with `file_path` and without `dry_run`",
        ] {
            assert!(doc.contains(said), "SKILL.md says {said}");
        }
        let (dir, path) = crate::guide::page_folder();
        let mut s = Session::start(&path);
        let model = "examples/bagel/bagel_simulate.yaml";
        // The figures the skill quotes are the example's, at plan and simulated
        let planned = answer(
            &mut s,
            "forge_calculate",
            &json!({"file_path": model, "plan": true}),
        );
        let plan = planned["scalars"]["year.profit"]
            .as_f64()
            .unwrap_or_default();
        assert!(doc.contains(&format!("writes {plan:.2}, the bagel shop's year at plan")));
        let simulated = answer(&mut s, "forge_simulate", &json!({"file_path": model}));
        let chance = simulated["monte_carlo_results"]["outputs"]["year.profit"]["thresholds"]
            ["> 0"]
            .as_f64()
            .unwrap_or_default();
        let typed = format!("makes money in {:.2}% of 5,000 years", chance * 100.0);
        assert!(doc.contains(&typed), "SKILL.md types {typed}");
        // A ?plan link is filled in, as markdown alone or as a file alone
        let at_plan = format!("[?]({model}?plan#year.profit)");
        let want = format!("[{plan:.2}]({model}?plan#year.profit)");
        let filled = answer(&mut s, "forge_calculate", &json!({"markdown": at_plan}));
        assert_eq!(filled["filled"], want.as_str());
        assert_eq!(filled["written"], false);
        let file = dir.path().join("answer.md");
        std::fs::write(&file, &at_plan).unwrap();
        let in_place = answer(
            &mut s,
            "forge_calculate",
            &json!({"file_path": "answer.md"}),
        );
        assert_eq!(in_place["written"], true);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), want);
        // Refused: no ?plan, both at once, and plan beside a write-up
        for (arguments, says) in [
            (
                json!({"markdown": at_plan.replace("?plan", "")}),
                "add ?plan",
            ),
            (
                json!({"markdown": at_plan, "file_path": "answer.md"}),
                "give it without file_path",
            ),
            (
                json!({"markdown": at_plan, "plan": true}),
                "plan is for a model",
            ),
        ] {
            let refused = s.call("forge_calculate", &arguments);
            assert!(
                refused.failed && refused.text.contains(says),
                "{}",
                refused.text
            );
        }
    }

    #[test]
    fn the_skills_mcp_table_is_calls_the_server_answers() {
        let doc = crate::read(SKILL);
        for cell in [
            "`forge_examples` with `name: \"starter\"`",
            "`forge_calculate` with `file_path`, `dry_run: true`",
            "`forge_calculate` with `file_path` |",
            "`forge_validate` with `file_path`: read `passed`",
            "`forge_edit` with `file_path`, `changes: [{\"op\": \"set_value\", \"path\": \"a.b\", \"value\": 1}]`",
            "`forge_audit` with `file_path`, `variable: \"a.b\"`",
            "`forge_simulate` with `file_path`",
        ] {
            assert!(doc.contains(cell), "SKILL.md's MCP table has {cell}");
        }
        let (dir, path) = crate::guide::page_folder();
        let model = written_model(&doc, "shop.yaml").expect("the skill writes shop.yaml");
        let shop = dir.path().join("shop.yaml");
        std::fs::write(&shop, &model).unwrap();
        let file = json!({"file_path": "shop.yaml"});
        let mut s = Session::start(&path);

        let starter = answer(&mut s, "forge_examples", &json!({"name": "starter"}));
        assert!(starter["content"]
            .as_str()
            .unwrap()
            .contains("_forge_version: \"5.1.0\""));
        answer(
            &mut s,
            "forge_calculate",
            &json!({"file_path": "shop.yaml", "dry_run": true}),
        );
        assert_eq!(std::fs::read_to_string(&shop).unwrap(), model);
        // Not calculated yet: the verdict fails, naming the three formulas
        let before = answer(&mut s, "forge_validate", &file);
        assert_eq!(before["passed"], false, "{before}");
        assert_eq!(
            before["uncalculated"],
            json!(["year.revenue", "year.costs", "year.profit"])
        );
        answer(&mut s, "forge_calculate", &file);
        assert_eq!(answer(&mut s, "forge_validate", &file)["passed"], true);
        let change = json!({"op": "set_value", "path": "inputs.monthly_costs", "value": 3500});
        answer(
            &mut s,
            "forge_edit",
            &json!({"file_path": "shop.yaml", "changes": [change]}),
        );
        assert_eq!(answer(&mut s, "forge_validate", &file)["passed"], false);
        answer(&mut s, "forge_calculate", &file);
        let audit = s.call(
            "forge_audit",
            &json!({"file_path": "shop.yaml", "variable": "year.profit"}),
        );
        assert!(
            !audit.failed && audit.text.contains("63600"),
            "{}",
            audit.text
        );
        answer(
            &mut s,
            "forge_simulate",
            &json!({"file_path": "examples/bagel/bagel_simulate.yaml"}),
        );
        assert_eq!(
            s.tools_called(),
            [
                "forge_examples",
                "forge_calculate",
                "forge_validate",
                "forge_calculate",
                "forge_validate",
                "forge_edit",
                "forge_validate",
                "forge_calculate",
                "forge_audit",
                "forge_simulate",
            ]
        );
    }
}
