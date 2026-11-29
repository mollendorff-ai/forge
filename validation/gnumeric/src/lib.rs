//! forge-e2e-gnumeric: E2E validation of forge against Gnumeric.
//!
//! Validates Excel-compatible functions by comparing forge output
//! against Gnumeric (via ssconvert) at runtime.

pub mod cli;
pub mod csv;
pub mod engine;
pub mod runner;
pub mod staging;
pub mod types;
pub mod verdict;

/// What the tests share: stand-ins for Forge, ssconvert and soffice.
#[cfg(test)]
pub(crate) mod testing {
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::sync::{LockResult, Mutex, MutexGuard};

    static SERIAL: Mutex<()> = Mutex::new(());

    /// A test that writes a stand-in program and runs it, runs any process,
    /// or makes a temporary folder holds this while it does. A process
    /// another thread starts while a program is open for writing keeps it
    /// open until it execs, and running the program then fails with "text
    /// file busy"; a test that sets `TMPDIR` breaks every other one making a
    /// temporary folder meanwhile.
    pub fn serial() -> LockResult<MutexGuard<'static, ()>> {
        SERIAL.lock()
    }

    /// Writes the shell script `body` as the executable `name` in `dir`.
    pub fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// A stand-in for Forge that answers each formula `=X` with X.
    ///
    /// `calculate` replaces each `value: null` and `formula: "=X"` with
    /// `value: X`; `export` writes the workbook as the CSV lines `name,X`
    /// (which the stand-in ssconvert copies) and prints `- name: written as
    /// a value` for a value whose text is `asvalue`; `import` writes the
    /// lines back as a short-form model.
    pub const FORGE: &str = r#"case "$1" in
calculate) sed -i -e '/value: null/d' -e 's/formula: "=\(.*\)"/value: \1/' "$2" ;;
export)
  awk '/^  test_/ {k=$1; sub(/:$/, "", k)} /^    value: / {print k "," $2}' "$2" > "$3"
  grep -q 'value: asvalue' "$2" && echo "  - assumptions.test_0: written as a value (no Excel function)"
  echo "Exported" ;;
import) { echo assumptions:; sed 's/^\(.*\),\(.*\)$/  \1: \2/' "$2"; } > "$3" ;;
esac"#;

    /// A stand-in for ssconvert: its version, or the workbook copied as the
    /// CSV file of the first sheet.
    pub const SSCONVERT: &str = r#"[ "$1" = --version ] && { echo "ssconvert version '1.12.57'" >&2; exit 0; }
cp "$3" "$(echo "$4" | sed 's/%n/0/')""#;

    /// A stand-in for soffice: its version, or the workbook copied as the CSV
    /// file of one sheet in the folder given by `--outdir`.
    pub const SOFFICE: &str = r#"[ "$1" = --version ] && { echo "LibreOffice 24.8.4.2 480(Build:2)"; exit 0; }
cp "$7" "$6/$(basename "$7" .xlsx)-Sheet1.csv""#;
}
