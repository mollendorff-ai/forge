//! Writing calculated results back into a model file (ADR-051).
//!
//! A model file holds formulas and their last results, like an Excel cell.
//! `forge calculate` writes each formula scalar's result into its `value:`,
//! and nothing else: the edit is made in the text itself (`in_place`), so
//! comments, quotes, blank lines, key order and inputs stay as typed.

pub mod in_place;

/// Whether a rewritten file is first kept as it was (`model.yaml.bak`).
///
/// The command line keeps it; the MCP and REST servers
/// do not, since their agents committed it with the model (F-MCP-CALC-BAK,
/// ADR-051, addendum of 2026-12-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backup {
    /// `model.yaml.bak` holds the file as it was
    Kept,
    /// No `.bak` is written
    None,
}

use crate::core::precision::to_15_digits;
use crate::error::{ForgeError, ForgeResult};
use crate::types::ParsedModel;
use std::fs;
use std::path::Path;

/// Write the results of formula scalars into the model file.
///
/// Each result is stored rounded to 15 significant digits, as Excel shows it
/// (`core::precision`): `418.33`, not `418.3299999999999`.
///
/// Returns the number of values that changed. Multi-document files are
/// written document by document (ADR-052). The file is rewritten,
/// and with [`Backup::Kept`] a `.yaml.bak` made, only if at least one value
/// changed.
///
/// # Errors
///
/// Returns an error if the file cannot be read or written, or if the results
/// cannot be written without changing anything else in the file (then the
/// file is left as it was).
pub fn write_calculated_results(
    path: &Path,
    result: &ParsedModel,
    backup: Backup,
) -> ForgeResult<usize> {
    write_results_with(path, result, backup, &|path, text| fs::write(path, text))
}

/// [`write_calculated_results`], with the edited text saved by `save`.
fn write_results_with(
    path: &Path,
    result: &ParsedModel,
    backup: Backup,
    save: &dyn Fn(&Path, &str) -> std::io::Result<()>,
) -> ForgeResult<usize> {
    let content = fs::read_to_string(path)?;
    let multi_doc = crate::parser::detect_multi_document(&content);

    // A date is written as a date in a file of model format 5.4.0 or later,
    // and as its day number before that, which has no dates as scalars
    // (ADR-060)
    let dates = content.lines().any(|line| {
        line.trim_start().starts_with("_forge_version")
            && ["5.4.0", "5.5.0", "5.6.0", "5.7.0"]
                .iter()
                .any(|v| line.contains(v))
    });
    let values: Vec<(in_place::ScalarPath, in_place::Written)> = result
        .scalars
        .iter()
        .filter(|(_, var)| var.formula.is_some())
        .filter_map(|(name, var)| {
            let written = match var.date_text() {
                Some(date) if dates => in_place::Written::Date(date),
                _ => in_place::Written::Number(to_15_digits(var.value?)),
            };
            Some((name.split('.').map(str::to_string).collect(), written))
        })
        .collect();

    let edited = if multi_doc {
        in_place::set_values_multi(&content, &values)
    } else {
        in_place::set_values(&content, &values)
    }
    .map_err(|e| {
        ForgeError::Validation(format!(
            "{}: results not written, the file is unchanged: {e}",
            path.display()
        ))
    })?;

    let changed = count_changed(&content, &edited);
    if changed == 0 {
        return Ok(0);
    }

    if backup == Backup::Kept {
        fs::copy(path, path.with_extension("yaml.bak"))?;
    }
    save(path, &edited)?;
    Ok(changed)
}

/// The number of lines that differ (each changed or added result is one).
fn count_changed(before: &str, after: &str) -> usize {
    let before: Vec<&str> = before.lines().collect();
    let after: Vec<&str> = after.lines().collect();
    // Lines are only replaced or inserted, in order: walk both.
    let (mut i, mut j, mut changed) = (0, 0, 0);
    while j < after.len() {
        if i < before.len() && before[i] == after[j] {
            i += 1;
        } else {
            changed += 1;
            if i < before.len() && after.len() - j == before.len() - i {
                i += 1; // replaced
            }
        }
        j += 1;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Variable;
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn model_with(scalars: &[(&str, Option<f64>, Option<&str>)]) -> ParsedModel {
        let mut model = ParsedModel::new();
        for (name, value, formula) in scalars {
            model.scalars.insert(
                (*name).to_string(),
                Variable::new((*name).to_string(), *value, formula.map(str::to_string)),
            );
        }
        model
    }

    fn file_with(text: &str) -> NamedTempFile {
        let mut f = NamedTempFile::with_suffix(".yaml").unwrap();
        f.write_all(text.as_bytes()).unwrap();
        f
    }

    #[test]
    fn writes_only_formula_results_and_keeps_comments() {
        let text = "_forge_version: \"5.0.0\"\n# keep me\ninputs:\n  price:\n    value: 16   # typed by hand\n    formula: null\nout:\n  revenue:\n    value: null\n    formula: \"=inputs.price * 100\"\n";
        let f = file_with(text);
        let model = model_with(&[
            ("inputs.price", Some(16.0), None),
            ("out.revenue", Some(1600.0), Some("=inputs.price * 100")),
        ]);
        assert_eq!(
            write_calculated_results(f.path(), &model, Backup::Kept).unwrap(),
            1
        );
        let after = fs::read_to_string(f.path()).unwrap();
        assert_eq!(
            after,
            text.replace("    value: null\n", "    value: 1600\n")
        );
        assert!(f.path().with_extension("yaml.bak").exists());
        let _ = fs::remove_file(f.path().with_extension("yaml.bak"));
    }

    #[test]
    fn without_a_backup_the_file_is_written_and_no_bak() {
        let f = file_with("out:\n  total:\n    formula: \"=1 + 1\"\n    value: 3\n");
        let model = model_with(&[("out.total", Some(2.0), Some("=1 + 1"))]);
        assert_eq!(
            write_calculated_results(f.path(), &model, Backup::None).unwrap(),
            1
        );
        assert!(fs::read_to_string(f.path()).unwrap().contains("value: 2\n"));
        assert!(!f.path().with_extension("yaml.bak").exists());
    }

    #[test]
    fn unchanged_results_leave_the_file_alone() {
        let text = "out:\n  total:\n    formula: \"=1 + 1\"\n    value: 2\n";
        let f = file_with(text);
        let model = model_with(&[("out.total", Some(2.0), Some("=1 + 1"))]);
        assert_eq!(
            write_calculated_results(f.path(), &model, Backup::Kept).unwrap(),
            0
        );
        assert_eq!(fs::read_to_string(f.path()).unwrap(), text);
        assert!(!f.path().with_extension("yaml.bak").exists());
    }

    #[test]
    fn writes_into_the_document_that_has_the_scalar() {
        let text = "---\n_forge_version: \"5.1.0\"\n_name: a\nx:\n  n: 2\n---\n_forge_version: \"5.1.0\"\n_name: b\n# keep\ny:\n  m:\n    formula: \"=x.n * 3\"\n";
        let f = file_with(text);
        let model = model_with(&[
            ("x.n", Some(2.0), None),
            ("y.m", Some(6.0), Some("=x.n * 3")),
        ]);
        assert_eq!(
            write_calculated_results(f.path(), &model, Backup::Kept).unwrap(),
            1
        );
        assert_eq!(
            fs::read_to_string(f.path()).unwrap(),
            format!("{text}    value: 6\n")
        );
        let _ = fs::remove_file(f.path().with_extension("yaml.bak"));
    }

    #[test]
    fn a_date_result_is_a_date_in_format_5_4_and_later() {
        for (version, written) in [
            ("5.1.0", "46326"),
            ("5.4.0", "2026-10-31"),
            ("5.5.0", "2026-10-31"),
            ("5.6.0", "2026-10-31"),
            ("5.7.0", "2026-10-31"),
        ] {
            let text = format!(
                "_forge_version: \"{version}\"\nend:\n  formula: \"=DATE(2026, 10, 31)\"\n"
            );
            let f = file_with(&text);
            let mut model = model_with(&[("end", Some(46326.0), Some("=DATE(2026, 10, 31)"))]);
            model.scalars.get_mut("end").unwrap().is_date = true;
            assert_eq!(
                write_calculated_results(f.path(), &model, Backup::Kept).unwrap(),
                1
            );
            let after = fs::read_to_string(f.path()).unwrap();
            assert!(
                after.contains(&format!("  value: {written}\n")),
                "{version}: {after}"
            );
            let _ = fs::remove_file(f.path().with_extension("yaml.bak"));
        }
    }

    #[test]
    fn counts_replaced_and_inserted_lines() {
        assert_eq!(count_changed("a\nb\nc\n", "a\nB\nc\n"), 1);
        assert_eq!(count_changed("a\nc\n", "a\nb\nc\n"), 1);
        assert_eq!(count_changed("a\nc\ne\n", "a\nb\nc\nd\ne\n"), 2);
        assert_eq!(count_changed("a\n", "a\n"), 0);
    }

    #[test]
    fn a_result_with_no_place_in_the_file_is_refused_and_the_file_kept() {
        let text = "out:\n  total:\n    formula: \"=1 + 1\"\n";
        let f = file_with(text);
        let model = model_with(&[("zz", Some(2.0), Some("=1 + 1"))]);
        let err = write_calculated_results(f.path(), &model, Backup::Kept)
            .unwrap_err()
            .to_string();
        assert_eq!(
            err,
            format!(
                "Validation error: {}: results not written, the file is unchanged: 'zz' was not found in the file",
                f.path().display()
            )
        );
        assert_eq!(fs::read_to_string(f.path()).unwrap(), text);
    }

    #[test]
    fn a_file_that_cannot_be_read_or_saved_is_reported() {
        let model = model_with(&[("out.total", Some(2.0), Some("=1 + 1"))]);
        let gone = tempfile::tempdir().unwrap().path().join("gone.yaml");
        assert_eq!(
            write_calculated_results(&gone, &model, Backup::Kept)
                .unwrap_err()
                .to_string(),
            "IO error: No such file or directory (os error 2)"
        );
        let text = "out:\n  total:\n    formula: \"=1 + 1\"\n";
        let f = file_with(text);
        let refuse = |_: &Path, _: &str| Err(std::io::Error::other("the disk is full"));
        assert_eq!(
            write_results_with(f.path(), &model, Backup::Kept, &refuse)
                .unwrap_err()
                .to_string(),
            "IO error: the disk is full"
        );
        // The backup was made before the save failed, and the file is as it was
        assert_eq!(fs::read_to_string(f.path()).unwrap(), text);
        let _ = fs::remove_file(f.path().with_extension("yaml.bak"));
    }

    #[test]
    fn a_formula_with_no_result_is_not_written() {
        let text = "out:\n  total:\n    formula: \"=1 + 1\"\n";
        let f = file_with(text);
        let model = model_with(&[("out.total", None, Some("=1 + 1"))]);
        assert_eq!(
            write_calculated_results(f.path(), &model, Backup::Kept).unwrap(),
            0
        );
        assert_eq!(fs::read_to_string(f.path()).unwrap(), text);
    }
}
