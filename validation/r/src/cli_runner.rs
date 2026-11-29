//! Finds the Forge binary the analytics runners run.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Finds the forge binary: `FORGE_BIN` if it names a file, this repository's
/// release build, or `forge` on the `PATH`.
#[must_use]
pub fn find_forge_binary() -> Option<PathBuf> {
    find_forge(
        std::env::var_os("FORGE_BIN").map(PathBuf::from),
        Path::new("../../target/release/forge"),
        Path::new("forge"),
    )
}

/// The first of the three that exists: the path `from_env` names, the
/// `release` build, and `on_path`, which is found by running it.
fn find_forge(from_env: Option<PathBuf>, release: &Path, on_path: &Path) -> Option<PathBuf> {
    from_env
        .filter(|path| path.exists())
        .or_else(|| release.exists().then(|| release.to_path_buf()))
        .or_else(|| {
            Command::new(on_path)
                .arg("--version")
                .output()
                .is_ok()
                .then(|| on_path.to_path_buf())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forge_is_where_the_environment_says_when_that_file_exists() {
        let _serial = crate::testing::serial();
        let dir = tempfile::tempdir().unwrap();
        let (env, release) = (
            dir.path().join("env-forge"),
            dir.path().join("release-forge"),
        );
        std::fs::write(&env, "").unwrap();
        std::fs::write(&release, "").unwrap();
        assert_eq!(
            find_forge(Some(env.clone()), &release, Path::new("/no/forge")),
            Some(env)
        );
    }

    #[test]
    fn forge_is_the_release_build_when_the_environment_names_no_file() {
        let _serial = crate::testing::serial();
        let dir = tempfile::tempdir().unwrap();
        let release = dir.path().join("release-forge");
        std::fs::write(&release, "").unwrap();
        let missing = Some(dir.path().join("missing"));
        assert_eq!(
            find_forge(missing, &release, Path::new("/no/forge")),
            Some(release.clone())
        );
        assert_eq!(
            find_forge(None, &release, Path::new("/no/forge")),
            Some(release)
        );
    }

    #[test]
    fn forge_is_the_one_on_the_path_when_it_runs_and_there_is_none_when_it_does_not() {
        let nowhere = Path::new("/no/release/forge");
        // `sh` stands in for a forge that runs
        assert_eq!(
            find_forge(None, nowhere, Path::new("sh")),
            Some(PathBuf::from("sh"))
        );
        assert_eq!(find_forge(None, nowhere, Path::new("/no/forge")), None);
    }

    #[test]
    fn the_forge_found_is_the_one_the_environment_names() {
        let _serial = crate::testing::serial();
        let dir = tempfile::tempdir().unwrap();
        let forge = dir.path().join("forge");
        std::fs::write(&forge, "").unwrap();
        std::env::set_var("FORGE_BIN", &forge);
        let found = find_forge_binary();
        std::env::remove_var("FORGE_BIN");
        assert_eq!(found, Some(forge));
    }
}
