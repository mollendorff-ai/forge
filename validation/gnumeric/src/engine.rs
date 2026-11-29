//! Spreadsheet engines that recalculate Forge's exported workbooks.
//!
//! Gnumeric (ssconvert) recalculates every case. `LibreOffice` recalculates the
//! cases whose functions Gnumeric 1.12 cannot read from an xlsx file (`LET`,
//! `UNIQUE`); each such case says why in its `libreoffice` key.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Gnumeric spreadsheet engine for formula recalculation.
pub struct GnumericEngine {
    /// The ssconvert program.
    program: PathBuf,
}

impl GnumericEngine {
    /// Engine name constant.
    pub const NAME: &'static str = "Gnumeric (ssconvert)";

    /// Finds Gnumeric's `program` (ssconvert): `Some` if it answers
    /// `--version`.
    #[must_use]
    pub fn detect(program: &Path) -> Option<Self> {
        Command::new(program)
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success())
            .then(|| Self {
                program: program.to_path_buf(),
            })
    }

    /// Recalculates `xlsx_path` and writes each sheet to a CSV file in
    /// `output_dir`. Returns their paths, in the order of the sheets.
    ///
    /// # Errors
    ///
    /// Returns an error if ssconvert fails to run, exits with a non-zero
    /// status, or writes no CSV file.
    pub fn xlsx_to_csv_all_sheets(
        &self,
        xlsx_path: &Path,
        output_dir: &Path,
    ) -> Result<Vec<PathBuf>, String> {
        // Every sheet (-S), each to its own file: %n is the sheet's number
        let output = Command::new(&self.program)
            .arg("--recalc")
            .arg("-S")
            .arg(xlsx_path)
            .arg(output_dir.join("sheet_%n.csv"))
            .output()
            .map_err(|e| format!("Failed to run ssconvert: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "ssconvert failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        let csv_files: Vec<PathBuf> = (0..usize::MAX)
            .map(|i| output_dir.join(format!("sheet_{i}.csv")))
            .take_while(|path| path.exists())
            .collect();
        if csv_files.is_empty() {
            Err("No CSV files generated".to_string())
        } else {
            Ok(csv_files)
        }
    }
}

/// `LibreOffice` Calc, run headless, for the cases Gnumeric cannot read.
///
/// It runs with a profile of its own that recalculates every formula when an
/// xlsx file is loaded: by default `LibreOffice` shows the results cached in the
/// file, which are Forge's own.
pub struct LibreOfficeEngine {
    /// The soffice program.
    program: PathBuf,
    version: String,
    /// The profile directory (kept for the engine's lifetime)
    profile: tempfile::TempDir,
}

/// Recalculate every formula on load, for xlsx and ODF files.
const RECALC_ON_LOAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<oor:items xmlns:oor="http://openoffice.org/2001/registry" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
<item oor:path="/org.openoffice.Office.Calc/Formula/Load"><prop oor:name="OOXMLRecalcMode" oor:op="fuse"><value>0</value></prop></item>
<item oor:path="/org.openoffice.Office.Calc/Formula/Load"><prop oor:name="ODFRecalcMode" oor:op="fuse"><value>0</value></prop></item>
</oor:items>
"#;

/// The first version with `LET` (24.8).
pub const LIBREOFFICE_MINIMUM: (u32, u32) = (24, 8);

impl LibreOfficeEngine {
    /// Finds `LibreOffice`'s `program` (soffice) and sets up its profile.
    /// `Err` says why it cannot be used: not installed, or older than
    /// [`LIBREOFFICE_MINIMUM`].
    ///
    /// # Errors
    ///
    /// Returns the reason `LibreOffice` cannot be used.
    pub fn detect(program: &Path) -> Result<Self, String> {
        let output = Command::new(program)
            .arg("--version")
            .output()
            .map_err(|e| format!("soffice not found ({e})"))?;
        let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let number = version
            .split_whitespace()
            .nth(1)
            .and_then(|v| {
                let (major, rest) = v.split_once('.')?;
                let minor = rest.split_once('.').map_or(rest, |(minor, _)| minor);
                Some((major.parse::<u32>().ok()?, minor.parse::<u32>().ok()?))
            })
            .ok_or_else(|| format!("cannot read the version of '{version}'"))?;
        if number < LIBREOFFICE_MINIMUM {
            return Err(format!(
                "{version} is older than {}.{}, the first with LET",
                LIBREOFFICE_MINIMUM.0, LIBREOFFICE_MINIMUM.1
            ));
        }
        let profile = tempfile::tempdir()
            .and_then(|profile| {
                let user = profile.path().join("user");
                std::fs::create_dir(&user)
                    .and_then(|()| {
                        std::fs::write(user.join("registrymodifications.xcu"), RECALC_ON_LOAD)
                    })
                    .map(|()| profile)
            })
            .map_err(|e| format!("profile directory: {e}"))?;
        Ok(Self {
            program: program.to_path_buf(),
            version,
            profile,
        })
    }

    /// Returns the engine version string.
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Recalculates `xlsx_path` and writes each sheet to a CSV file in
    /// `output_dir`, the values as numbers. Returns their paths.
    ///
    /// # Errors
    ///
    /// Returns an error if soffice fails or writes no CSV file.
    pub fn xlsx_to_csv_all_sheets(
        &self,
        xlsx_path: &Path,
        output_dir: &Path,
    ) -> Result<Vec<PathBuf>, String> {
        let out = output_dir.join("libreoffice");
        std::fs::create_dir_all(&out).map_err(|e| format!("output directory: {e}"))?;
        // CSV filter options: comma, double quote, UTF-8, from line 1, ...,
        // the last one (-1) writes every sheet to `{stem}-{sheet}.csv`
        let output = Command::new(&self.program)
            .arg(format!(
                "-env:UserInstallation=file://{}",
                self.profile.path().display()
            ))
            .arg("--headless")
            .arg("--convert-to")
            .arg("csv:Text - txt - csv (StarCalc):44,34,76,1,,0,false,true,false,false,false,-1")
            .arg("--outdir")
            .arg(&out)
            .arg(xlsx_path)
            .output()
            .map_err(|e| format!("Failed to run soffice: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "soffice failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        let mut csv_files: Vec<PathBuf> = std::fs::read_dir(&out)
            .map_err(|e| format!("reading {}: {e}", out.display()))?
            .flatten()
            .map(|entry| entry.path())
            .filter(|p| p.extension().is_some_and(|e| e == "csv"))
            .collect();
        csv_files.sort();
        if csv_files.is_empty() {
            Err(format!(
                "soffice wrote no CSV file: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        } else {
            Ok(csv_files)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{script, serial, SOFFICE, SSCONVERT};

    #[test]
    fn gnumeric_is_found_when_ssconvert_answers() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        assert!(GnumericEngine::detect(&script(dir.path(), "ssconvert", SSCONVERT)).is_some());
        assert!(GnumericEngine::detect(&script(dir.path(), "broken", "exit 1")).is_none());
        assert!(GnumericEngine::detect(&dir.path().join("missing")).is_none());
    }

    #[test]
    fn gnumeric_writes_one_csv_file_a_sheet() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let two_sheets = script(
            dir.path(),
            "ssconvert",
            r#"[ "$1" = --version ] && exit 0
cp "$3" "$(echo "$4" | sed 's/%n/0/')"; cp "$3" "$(echo "$4" | sed 's/%n/1/')""#,
        );
        let engine = GnumericEngine::detect(&two_sheets).unwrap();
        let xlsx = dir.path().join("book.xlsx");
        std::fs::write(&xlsx, "test_result,1\n").unwrap();
        assert_eq!(
            engine.xlsx_to_csv_all_sheets(&xlsx, dir.path()),
            Ok(vec![
                dir.path().join("sheet_0.csv"),
                dir.path().join("sheet_1.csv")
            ])
        );
    }

    #[test]
    fn gnumeric_that_fails_or_writes_nothing_is_an_error() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let xlsx = dir.path().join("book.xlsx");
        let engine = |body: &str| GnumericEngine {
            program: script(dir.path(), "ssconvert", body),
        };
        assert_eq!(
            engine("echo broken >&2; exit 1").xlsx_to_csv_all_sheets(&xlsx, dir.path()),
            Err("ssconvert failed: broken\n".to_string())
        );
        assert_eq!(
            engine("exit 0").xlsx_to_csv_all_sheets(&xlsx, dir.path()),
            Err("No CSV files generated".to_string())
        );
        let missing = GnumericEngine {
            program: dir.path().join("missing"),
        };
        assert!(missing
            .xlsx_to_csv_all_sheets(&xlsx, dir.path())
            .is_err_and(|e| e.starts_with("Failed to run ssconvert: ")));
    }

    #[test]
    fn libreoffice_is_found_with_its_version_and_a_profile_that_recalculates() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let engine = LibreOfficeEngine::detect(&script(dir.path(), "soffice", SOFFICE)).unwrap();
        assert_eq!(engine.version(), "LibreOffice 24.8.4.2 480(Build:2)");
        let settings = engine.profile.path().join("user/registrymodifications.xcu");
        assert_eq!(std::fs::read_to_string(settings).unwrap(), RECALC_ON_LOAD);
    }

    #[test]
    fn libreoffice_that_cannot_be_used_says_why() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let detect =
            |body: &str| LibreOfficeEngine::detect(&script(dir.path(), "soffice", body)).err();
        let unread = |version: &str| Some(format!("cannot read the version of '{version}'"));
        assert_eq!(
            detect("echo LibreOffice 24.2.7.2"),
            Some("LibreOffice 24.2.7.2 is older than 24.8, the first with LET".to_string())
        );
        assert_eq!(detect("echo LibreOffice 25.2"), None);
        assert_eq!(detect("echo LibreOffice"), unread("LibreOffice"));
        assert_eq!(detect("echo LibreOffice 24"), unread("LibreOffice 24"));
        assert_eq!(detect("echo LibreOffice x.8"), unread("LibreOffice x.8"));
        assert_eq!(
            detect("echo LibreOffice 24.x.1"),
            unread("LibreOffice 24.x.1")
        );
        assert!(LibreOfficeEngine::detect(&dir.path().join("missing"))
            .is_err_and(|e| e.starts_with("soffice not found (")));
    }

    #[test]
    fn libreoffice_without_a_profile_cannot_be_used() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let soffice = script(dir.path(), "soffice", SOFFICE);
        let before = std::env::temp_dir();
        std::env::set_var("TMPDIR", "/nonexistent/forge-e2e-gnumeric");
        let detected = LibreOfficeEngine::detect(&soffice).err();
        std::env::set_var("TMPDIR", before);
        assert!(detected.is_some_and(|e| e.starts_with("profile directory: ")));
    }

    #[test]
    fn libreoffice_writes_the_csv_files_of_its_sheets() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let engine = LibreOfficeEngine::detect(&script(dir.path(), "soffice", SOFFICE)).unwrap();
        let xlsx = dir.path().join("book.xlsx");
        std::fs::write(&xlsx, "test_result,1\n").unwrap();
        std::fs::create_dir(dir.path().join("libreoffice")).unwrap();
        std::fs::write(dir.path().join("libreoffice/notes.txt"), "").unwrap();
        assert_eq!(
            engine.xlsx_to_csv_all_sheets(&xlsx, dir.path()),
            Ok(vec![dir.path().join("libreoffice/book-Sheet1.csv")])
        );
    }

    #[test]
    fn libreoffice_that_fails_or_writes_nothing_is_an_error() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let xlsx = dir.path().join("book.xlsx");
        std::fs::write(&xlsx, "").unwrap();
        let mut engine =
            LibreOfficeEngine::detect(&script(dir.path(), "soffice", SOFFICE)).unwrap();
        let mut convert = |body: &str| {
            engine.program = script(dir.path(), "soffice", body);
            engine.xlsx_to_csv_all_sheets(&xlsx, dir.path())
        };
        assert_eq!(
            convert("echo broken >&2; exit 1"),
            Err("soffice failed: broken\n".to_string())
        );
        assert_eq!(
            convert("echo 'no input' >&2"),
            Err("soffice wrote no CSV file: no input".to_string())
        );
        assert!(convert(r#"rmdir "$6""#).is_err_and(|e| e.starts_with("reading ")));
        engine.program = dir.path().join("missing");
        assert!(engine
            .xlsx_to_csv_all_sheets(&xlsx, dir.path())
            .is_err_and(|e| e.starts_with("Failed to run soffice: ")));
        assert!(engine
            .xlsx_to_csv_all_sheets(&xlsx, &xlsx)
            .is_err_and(|e| e.starts_with("output directory: ")));
    }
}
