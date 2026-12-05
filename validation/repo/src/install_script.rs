//! `install.sh` downloads the archives the release workflow publishes.
//!
//! And the README's prompt for an AI runs what the script installs. A target or
//! a path renamed on one side and not the other would leave the install
//! failing for everyone who copies it. A text for an agent saves the installer
//! and then runs it; only the README's quick start, for a person, pipes it.

/// The one-line install of the README's quick start, for a person to type
pub const INSTALL_LINE: &str = "curl -fsSL https://raw.githubusercontent.com/mollendorff-ai/forge/main/install.sh | sh -s -- --examples";

/// What a text for an agent gives instead: an agent's permission check
/// refuses a download piped into `sh`, so it saves the installer, then runs it
pub const SAVE_INSTALLER: &str = "curl -fsSLo forge-install.sh https://raw.githubusercontent.com/mollendorff-ai/forge/main/install.sh";

/// The second line of an agent's install
pub const RUN_INSTALLER: &str = "sh forge-install.sh --examples";

/// What a pipe into a shell looks like, in any of its spellings
const PIPES: [&str; 5] = ["| sh", "|sh", "| bash", "|bash", "| sudo"];

/// Whether a text for an agent installs Forge as an agent's permission check
/// lets it: no download piped into a shell, and the installer saved once, then
/// run once, in that order.
#[must_use]
pub fn installs_as_an_agent_may(text: &str) -> bool {
    let piped = text
        .lines()
        .any(|line| PIPES.iter().any(|p| line.contains(p)));
    !piped
        && text.matches(SAVE_INSTALLER).count() == 1
        && text.matches(RUN_INSTALLER).count() == 1
        && text.find(SAVE_INSTALLER) < text.find(RUN_INSTALLER)
}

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
    fn an_agent_saves_the_installer_then_runs_it() {
        let good = format!("Install:\n  {SAVE_INSTALLER}\n  {RUN_INSTALLER}\n");
        assert!(installs_as_an_agent_may(&good));
        let piped = format!("{good}  curl -fsSL https://example.com/x.sh | bash\n");
        assert!(!installs_as_an_agent_may(&piped));
        assert!(!installs_as_an_agent_may(&format!(
            "{good}{INSTALL_LINE}\n"
        )));
        let reversed = format!("{RUN_INSTALLER}\n{SAVE_INSTALLER}\n");
        assert!(!installs_as_an_agent_may(&reversed));
        assert!(!installs_as_an_agent_may(&format!("{SAVE_INSTALLER}\n")));
        assert!(!installs_as_an_agent_may(&format!(
            "{good}{RUN_INSTALLER}\n"
        )));
    }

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

    /// A `curl` that answers only the lookups `mode` names, logging each URL
    /// (a redirect only to a lookup that does not follow it, as a network
    /// that refuses the release's page allows):
    /// `latest` the redirect of releases/latest, `download` the one of
    /// releases/latest/download/checksums.txt, `api` GitHub's API. Every
    /// other request fails, as a refused one does, so the install stops at its
    /// first download, which names the release it found.
    const FAKE_CURL: &str = r#"#!/bin/sh
out=""; prev=""; url=""; follows=no; reads=no
for a; do
    [ "$prev" = "-o" ] && out="$a"
    case "$a" in --location | --head) follows=yes ;; --*) ;; -*L* | -*I*) follows=yes ;; '%{redirect_url}') reads=yes ;; esac
    prev="$a"; url="$a"
done
echo "$url" >>"$FAKE_LOG"
# A redirect is answered only to a lookup that reads it without following it
[ "$reads$follows" = yesno ] || case "$url" in https://github.com/*/releases/latest*) exit 22 ;; esac
tag=v10.0.0-rc.99
case "$url" in
https://api.github.com/*) case "$FAKE_MODE" in api) printf '{"url":"x","tag_name":"%s","name":"y"}' "$tag" >"$out"; exit 0 ;; esac ;;
*/releases/latest) case "$FAKE_MODE" in latest) printf 'https://github.com/r/releases/tag/%s' "$tag"; exit 0 ;; esac ;;
*/releases/latest/download/checksums.txt) case "$FAKE_MODE" in download) printf 'https://github.com/r/releases/download/%s/checksums.txt' "$tag"; exit 0 ;; esac ;;
esac
exit 22
"#;

    /// What install.sh prints, and the URLs it asked for, with the fake curl
    /// first on PATH
    fn install_with(mode: &str) -> (String, String) {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("a folder");
        let bin = dir.path().join("bin");
        let curl = bin.join("curl");
        let log = dir.path().join("log");
        std::fs::create_dir(&bin).expect("its bin");
        std::fs::write(&curl, FAKE_CURL).expect("the fake curl");
        std::fs::set_permissions(&curl, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        let path = format!(
            "{}:{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let out = std::process::Command::new("sh")
            .arg(root().join("install.sh"))
            .env("PATH", path)
            .env("FAKE_MODE", mode)
            .env("FAKE_LOG", &log)
            .env("FORGE_INSTALL_DIR", dir.path().join("install"))
            .env_remove("FORGE_VERSION")
            .output()
            .expect("sh runs install.sh");
        assert_eq!(out.status.code(), Some(1), "{mode}: no download succeeds");
        let printed = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (printed, std::fs::read_to_string(log).unwrap_or_default())
    }

    #[test]
    fn install_sh_finds_the_latest_release_where_its_page_is_refused() {
        let base = "https://github.com/mollendorff-ai/forge/releases";
        for (mode, lookups) in [("latest", 1), ("download", 2), ("api", 3)] {
            let (printed, asked) = install_with(mode);
            assert!(
                printed.contains("Forge v10.0.0-rc.99 for "),
                "{mode}: {printed}"
            );
            assert!(
                printed.contains(&format!(
                    "could not download {base}/download/v10.0.0-rc.99/forge-"
                )),
                "{mode}: {printed}"
            );
            // The lookups stop at the first that answers
            assert_eq!(asked.lines().count(), lookups + 1, "{mode}: {asked}");
        }
        // Nothing answers: the error names no release to install instead
        let (printed, asked) = install_with("none");
        assert_eq!(asked.lines().count(), 3, "{asked}");
        assert!(
            printed.contains("could not find the latest release"),
            "{printed}"
        );
        assert!(printed.contains(&format!("set FORGE_VERSION to its tag, from {base}")));
        assert!(!printed.contains("rc."), "{printed}");
    }

    /// A `curl` that serves a made-up release from `$FAKE_RELEASE`: its one
    /// archive under whatever name is asked, and a checksums.txt for that name.
    const FAKE_CURL_RELEASE: &str = r#"#!/bin/sh
out=""; prev=""; url=""
for a; do
    [ "$prev" = "-o" ] && out="$a"
    prev="$a"; url="$a"
done
case "$url" in
*/checksums.txt) printf '%s  %s\n' "$( (sha256sum "$FAKE_RELEASE/archive" || shasum -a 256 "$FAKE_RELEASE/archive") 2>/dev/null | cut -d ' ' -f 1)" "$(cat "$FAKE_RELEASE/name")" >"$out" ;;
*) printf '%s' "${url##*/}" >"$FAKE_RELEASE/name"; cp "$FAKE_RELEASE/archive" "$out" ;;
esac
"#;

    #[test]
    fn install_sh_prints_the_line_that_puts_forge_on_the_path() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("a folder");
        let (bin, release, install) = (
            dir.path().join("bin"),
            dir.path().join("release"),
            dir.path().join("install"),
        );
        for folder in [&bin, &release] {
            std::fs::create_dir(folder).expect("a folder");
        }
        let curl = bin.join("curl");
        std::fs::write(&curl, FAKE_CURL_RELEASE).expect("the fake curl");
        std::fs::set_permissions(&curl, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        // A made-up release for this system: a forge that says its version
        let made = dir.path().join("made");
        std::fs::create_dir(&made).expect("a folder");
        let forge = made.join("forge");
        std::fs::write(&forge, "#!/bin/sh\necho forge 0.0.0\n").expect("the fake forge");
        let tar = std::process::Command::new("tar")
            .args(["-czf"])
            .arg(release.join("archive"))
            .arg("-C")
            .arg(&made)
            .arg("forge")
            .status()
            .expect("tar runs");
        assert!(tar.success());
        let run = |path: String| {
            let out = std::process::Command::new("sh")
                .arg(root().join("install.sh"))
                .env("PATH", path)
                .env("FAKE_RELEASE", &release)
                .env("FORGE_VERSION", "v0.0.0")
                .env("FORGE_INSTALL_DIR", &install)
                .output()
                .expect("sh runs install.sh");
            assert_eq!(out.status.code(), Some(0), "{out:?}");
            String::from_utf8_lossy(&out.stdout).into_owned()
        };
        let system = std::env::var("PATH").unwrap_or_default();
        // Off the PATH: the line to copy, and the full path to run at once
        let off = run(format!("{}:{system}", bin.display()));
        let shown = install.display();
        assert!(
            off.contains(&format!("export PATH=\"{shown}:$PATH\"")),
            "{off}"
        );
        assert!(off.contains(&format!("Run it as {shown}/forge")), "{off}");
        assert!(off.contains(&format!("Try: {shown}/forge --help")), "{off}");
        // On it: nothing to add, and `forge` is the command
        let on = run(format!("{}:{shown}:{system}", bin.display()));
        assert!(!on.contains("export PATH"), "{on}");
        assert!(on.contains("Try: forge --help"), "{on}");
    }

    #[test]
    fn the_readme_installs_and_runs_what_exists() {
        let readme = read("README.md");
        // The prompt for an AI is the README's first plaintext block: it saves
        // the installer and runs it. The quick start, for a person, pipes it
        let ai = readme
            .split("```plaintext\n")
            .nth(1)
            .and_then(|block| block.split("```").next())
            .unwrap_or_default();
        assert!(ai.starts_with("Try Forge"), "the prompt for an AI");
        assert!(installs_as_an_agent_may(ai));
        assert_eq!(readme.matches(INSTALL_LINE).count(), 1, "the quick start");
        let quick_start = readme.split("## Quick start").nth(1).unwrap_or_default();
        assert!(quick_start.contains(INSTALL_LINE));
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
        assert!(installs_as_an_agent_may(&skill));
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
        let prompts = prompts(&doc);
        assert_eq!(prompts.len(), 7, "docs/PROMPTS.md has seven prompts");
        for (i, prompt) in prompts.iter().enumerate() {
            let n = i + 1;
            assert!(
                prompt.contains("mollendorff-ai/forge"),
                "prompt {n} names the repository"
            );
            assert!(
                installs_as_an_agent_may(prompt),
                "prompt {n} saves install.sh, then runs it, and pipes nothing into sh"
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
