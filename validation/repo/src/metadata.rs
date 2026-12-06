//! The files that tell a tool what Forge is, checked against the crate.
//!
//! `CITATION.cff` (GitHub's "Cite this repository"), `.well-known/security.txt`
//! and `server.json` (the MCP Registry's entry) are each held against
//! `Cargo.toml`, `SECURITY.md` and the binary, so they cannot drift.

#[cfg(test)]
mod tests {
    use crate::read;

    /// The value of a top-level `key: "value"` (or TOML `key = "value"`) line.
    fn field(text: &str, key: &str) -> String {
        text.lines()
            .find_map(|l| {
                let rest = l.strip_prefix(key)?;
                rest.strip_prefix(": ").or_else(|| rest.strip_prefix(" = "))
            })
            .unwrap_or_default()
            .trim_matches('"')
            .to_string()
    }

    #[test]
    fn citation_has_the_crates_version_licence_and_addresses() {
        let (cargo, cff) = (read("Cargo.toml"), read("CITATION.cff"));
        let version = field(&cargo, "version");
        assert!(version.starts_with("10."), "Cargo.toml version {version}");
        assert_eq!(field(&cff, "version"), version);
        assert_eq!(field(&cff, "cff-version"), "1.2.0");
        assert_eq!(field(&cff, "repository-code"), field(&cargo, "repository"));
        assert_eq!(field(&cff, "url"), field(&cargo, "homepage"));
        assert_eq!(
            field(&cff, "abstract"),
            field(&cargo, "description").replace(" Release candidate.", "")
        );
        assert_eq!(field(&cargo, "license"), "MIT OR Apache-2.0");
        assert!(cff.contains("  - MIT\n  - Apache-2.0\n"));
    }

    #[test]
    fn security_txt_names_the_address_and_policy_of_security_md() {
        let (txt, policy) = (read(".well-known/security.txt"), read("SECURITY.md"));
        let contact = field(&txt, "Contact");
        assert!(contact.starts_with("mailto:"), "{contact}");
        assert!(policy.contains(&format!("**{}**", &contact["mailto:".len()..])));
        assert!(field(&txt, "Policy").ends_with("/SECURITY.md"));
        assert!(field(&txt, "Expires")
            .parse::<String>()
            .is_ok_and(|e| e.len() == 24));
    }

    #[test]
    fn server_json_names_this_crate_version_and_command() {
        let entry: serde_json::Value = serde_json::from_str(&read("server.json")).unwrap();
        let cargo = read("Cargo.toml");
        let (version, name) = (field(&cargo, "version"), field(&cargo, "name"));
        assert_eq!(entry["version"], version.as_str());
        let package = &entry["packages"][0];
        assert_eq!(package["registryType"], "cargo");
        assert_eq!(package["registryBaseUrl"], "https://crates.io");
        assert_eq!(package["identifier"], name.as_str());
        assert_eq!(package["version"], version.as_str());
        assert_eq!(package["transport"]["type"], "stdio");
        assert_eq!(
            entry["repository"]["url"],
            field(&cargo, "repository").as_str()
        );
        assert_eq!(entry["websiteUrl"], field(&cargo, "homepage").as_str());
        assert!(entry["name"]
            .as_str()
            .is_some_and(|n| n.starts_with("io.github.mollendorff-ai/")));
        let length = entry["description"]
            .as_str()
            .map_or(0, |d| d.chars().count());
        assert!(
            (1..=100).contains(&length),
            "the registry takes 1 to 100 characters, not {length}"
        );
    }

    /// What the entry says to run is a command the binary has, and the
    /// binary speaks MCP as the version the entry names.
    #[test]
    fn server_json_command_is_what_the_binary_serves() {
        let entry: serde_json::Value = serde_json::from_str(&read("server.json")).unwrap();
        let argument = entry["packages"][0]["packageArguments"][0]["value"]
            .as_str()
            .unwrap_or_default();
        assert_eq!(argument, "mcp");
        let help = crate::forge(&[argument, "--help"]);
        assert_eq!(help.code, Some(0), "forge {argument} --help: {}", help.err);
        assert!(help.out.contains("MCP"));
        let version = crate::forge(&["--version"]);
        assert!(version
            .out
            .contains(entry["version"].as_str().unwrap_or_default()));
    }

    /// The Claude Code plugin (ADR-086) is at the crate's version, its skill
    /// is the repository's own, and its server is the command the binary has.
    /// Its folder is `skills/`, which holds the skill and nothing else, so the
    /// plugin directory's checks read two files and not the repository.
    #[test]
    fn plugin_marketplace_names_this_version_skill_and_server() {
        let entry: serde_json::Value =
            serde_json::from_str(&read(".claude-plugin/marketplace.json")).unwrap();
        let manifest: serde_json::Value =
            serde_json::from_str(&read("skills/.claude-plugin/plugin.json")).unwrap();
        let version = field(&read("Cargo.toml"), "version");
        let listed = &entry["plugins"][0];
        assert_eq!(entry["plugins"].as_array().map(Vec::len), Some(1));
        assert_eq!(listed["name"], "forge");
        assert_eq!(listed["version"], version.as_str());
        assert_eq!(listed["source"], "./skills");
        assert_eq!(listed["description"], manifest["description"]);
        assert_eq!(manifest["name"], "forge");
        assert_eq!(manifest["version"], version.as_str());
        let skill = manifest["skills"][0].as_str().unwrap_or_default();
        assert_eq!(skill, "./forge-modelling");
        assert!(crate::root()
            .join("skills")
            .join(skill)
            .join("SKILL.md")
            .is_file());
        assert!(crate::root()
            .join("skills/.claude-plugin/icon.png")
            .is_file());
        assert_eq!(manifest["mcpServers"]["forge"]["command"], "forge");
        assert_eq!(manifest["mcpServers"]["forge"]["args"][0], "mcp");
        assert!(!crate::root().join(".mcp.json").exists());
        // the plugin's folder holds the skill, its manifest and its icon only,
        // as git tracks them (an untracked file of an editor is no part of it)
        let tracked = std::process::Command::new("git")
            .args(["ls-files", "skills"])
            .current_dir(crate::root())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        let files: Vec<&str> = tracked.lines().collect();
        assert!(files.contains(&"skills/.claude-plugin/plugin.json"));
        assert!(files.contains(&"skills/forge-modelling/SKILL.md"));
        assert!(
            files
                .iter()
                .all(|f| f.starts_with("skills/forge-modelling/")
                    || *f == "skills/.claude-plugin/plugin.json"
                    || *f == "skills/.claude-plugin/icon.png"),
            "skills/ holds more than the plugin: {files:?}"
        );
    }
}
