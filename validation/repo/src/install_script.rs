//! `install.sh` downloads the archives the release workflow publishes.
//!
//! And the README's prompt for an AI runs what the script installs. A target or
//! a path renamed on one side and not the other would leave the one-line
//! install failing for everyone who copies it.

/// The one-line install of the README's quick start, for a person to type
pub const INSTALL_LINE: &str = "curl -fsSL https://raw.githubusercontent.com/mollendorff-ai/forge/main/install.sh | sh -s -- --examples";

/// What a text for an agent gives instead: an agent's permission check
/// refuses a download piped into `sh`, so it saves the installer, then runs it
pub const SAVE_INSTALLER: &str = "curl -fsSLo forge-install.sh https://raw.githubusercontent.com/mollendorff-ai/forge/main/install.sh";

/// The second line of an agent's install
pub const RUN_INSTALLER: &str = "sh forge-install.sh --examples";

/// The prompts of a page: the body of each of its `text` code blocks.
#[must_use]
pub fn prompts(doc: &str) -> Vec<&str> {
    doc.split("```text\n")
        .skip(1)
        .map(|p| p.split("```").next().unwrap_or(""))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{read, root};

    #[test]
    fn prompts_are_the_text_blocks() {
        let doc = "intro\n```text\none\n```\nmore\n```text\ntwo\n```\n";
        assert_eq!(prompts(doc), ["one\n", "two\n"]);
        assert_eq!(prompts("no blocks"), [] as [&str; 0]);
    }

    #[test]
    fn install_sh_asks_for_archives_the_release_publishes() {
        let script = read("install.sh");
        let release = read(".github/workflows/release.yml");
        for target in ["unknown-linux-musl", "apple-darwin"] {
            assert!(
                script.contains(&format!("-{target}\"")),
                "install.sh: {target}"
            );
            for arch in ["x86_64", "aarch64"] {
                let full = format!("{arch}-{target}");
                assert!(release.contains(&full), "release.yml publishes no {full}");
            }
        }
        assert!(script.contains("archive=\"forge-$target.tar.gz\""));
        assert!(release.contains("forge-${{ matrix.target }}.tar.gz"));
        assert!(release.contains("checksums.txt"));
    }

    #[test]
    fn the_readme_installs_and_runs_what_exists() {
        let readme = read("README.md");
        let line = INSTALL_LINE;
        // In the quick start, for a person; the prompt for an AI saves the
        // installer and runs it
        assert_eq!(readme.matches(line).count(), 1, "README's quick start");
        assert_eq!(readme.matches(SAVE_INSTALLER).count(), 1);
        assert_eq!(readme.matches(RUN_INSTALLER).count(), 1);
        assert!(readme.contains("I will keep asking you questions"));
        // The prompt runs the bagel example the script copies from examples/
        assert!(readme.contains("forge calculate forge-examples/bagel/bagel.yaml --dry-run"));
        let root = root();
        for file in ["examples/bagel/bagel.yaml", "examples/bagel/costs.yaml"] {
            assert!(root.join(file).exists(), "{file}");
        }
        assert!(read("install.sh").contains("forge-examples"));
    }

    #[test]
    fn the_skill_installs_what_the_readme_installs() {
        let skill = read(crate::skill::SKILL);
        let readme = read("README.md");
        assert_eq!(skill.matches(INSTALL_LINE).count(), 0, "no pipe into sh");
        assert_eq!(skill.matches(SAVE_INSTALLER).count(), 1);
        assert_eq!(skill.matches(RUN_INSTALLER).count(), 1);
        assert!(skill.contains("this one is `mollendorff-ai/forge`"));
        // Where the script puts the binary and the examples
        let script = read("install.sh");
        assert!(script.contains("install_dir=\"${FORGE_INSTALL_DIR:-$HOME/.local/bin}\""));
        assert!(skill.contains("`~/.local/bin/forge`"));
        assert!(script.contains("examples=\"forge-examples\""));
        assert!(skill.contains("`./forge-examples/`"));
        assert!(skill.contains("`forge-examples/bagel/bagel.yaml`"));
        assert!(root().join("examples/bagel/bagel.yaml").exists());
        // The fallback that builds it is the README's
        let cargo = "cargo install mollendorff-forge --version '>=10.0.0-rc.1'";
        assert!(skill.contains(cargo) && readme.contains(cargo), "{cargo}");
    }

    #[test]
    fn every_prompt_in_docs_installs_checks_and_ends_with_the_yaml() {
        let doc = read("docs/PROMPTS.md");
        let line = INSTALL_LINE;
        let prompts = prompts(&doc);
        assert_eq!(prompts.len(), 7, "docs/PROMPTS.md has seven prompts");
        for (i, prompt) in prompts.iter().enumerate() {
            let n = i + 1;
            assert!(
                prompt.contains("mollendorff-ai/forge"),
                "prompt {n} names the repository"
            );
            assert!(
                !prompt.contains(line),
                "prompt {n} pipes a download into sh"
            );
            assert!(
                prompt.contains(SAVE_INSTALLER) && prompt.contains(RUN_INSTALLER),
                "prompt {n} saves install.sh, then runs it"
            );
            assert!(
                prompt.contains("print every YAML file"),
                "prompt {n} ends with the YAML"
            );
            assert!(
                prompt.contains("do not invent any"),
                "prompt {n} says what to do without a sandbox"
            );
            assert!(
                prompt.contains("yourself") || prompt.contains("your own code"),
                "prompt {n} asks for a check"
            );
            assert!(
                prompt.contains("I will keep asking you questions"),
                "prompt {n} says the conversation goes on"
            );
        }
        // Every example file a prompt names exists
        let root = root();
        for file in [
            "examples/household/budget.yaml",
            "examples/household/actual.yaml",
            "examples/bagel/bagel.yaml",
            "examples/bagel/bagel_simulate.yaml",
            "examples/bagel/second_shop.yaml",
            "examples/bagel/wait_option.yaml",
            "examples/bagel/price_war.yaml",
            "examples/games/inspection.yaml",
            "examples/games/axelrod.yaml",
            "examples/starter.yaml",
        ] {
            assert!(root.join(file).exists(), "{file}");
        }
        for (name, path) in [
            (
                "household/budget.yaml",
                "forge-examples/household/budget.yaml",
            ),
            ("bagel_simulate.yaml", "bagel_simulate.yaml"),
            ("second_shop.yaml", "second_shop.yaml"),
            ("wait_option.yaml", "wait_option.yaml"),
            ("price_war.yaml", "bagel/price_war.yaml"),
            ("inspection.yaml", "games/inspection.yaml"),
            ("axelrod.yaml", "games/axelrod.yaml"),
        ] {
            assert!(doc.contains(path), "docs/PROMPTS.md names {name}");
        }
    }
}
