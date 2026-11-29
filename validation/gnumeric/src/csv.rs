//! The values a spreadsheet engine wrote to CSV files, read back by label.

use std::fs;
use std::path::PathBuf;

/// The number a CSV cell or a calculated YAML value shows.
///
/// A date shown as `2026-10-31` or `2026/10/31` (a date cell, a date scalar
/// of Forge ADR-060) is Excel's day number, the days since 1899-12-30.
#[must_use]
pub fn cell_number(text: &str) -> Option<f64> {
    if let Ok(n) = text.parse::<f64>() {
        return Some(n);
    }
    // Gnumeric's CSV shows a date cell as 2026/10/31
    let parts: Vec<&str> = text.split(['-', '/']).collect();
    let [y, m, d] = parts[..] else {
        return None;
    };
    if y.len() != 4 || m.len() != 2 || d.len() != 2 {
        return None;
    }
    let (y, m, d): (i32, i32, i32) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Days from 1970-01-01 of a civil date (H. Hinnant's algorithm)
    let days_from_epoch = |y: i32, m: i32, d: i32| {
        let y = if m <= 2 { y - 1 } else { y };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    };
    Some(f64::from(
        days_from_epoch(y, m, d) - days_from_epoch(1899, 12, 30),
    ))
}

/// A CSV cell without its quotes.
fn unquoted(cell: &str) -> &str {
    cell.trim_matches('"').trim()
}

/// The first two cells of a CSV line, unquoted, if it has two.
fn label_and_value(line: &str) -> Option<(&str, &str)> {
    let (label, rest) = line.split_once(',')?;
    let value = rest.split_once(',').map_or(rest, |(value, _)| value);
    Some((unquoted(label), unquoted(value)))
}

/// The value of a cell that should hold a number.
fn number(cell: &str) -> Result<f64, String> {
    cell_number(cell).ok_or_else(|| format!("the recalculated cell is not a number: {cell}"))
}

/// The values of the cases of a batch, out of the CSV sheets an engine wrote.
///
/// They are the rows `test_<i>` (or `assumptions.test_<i>`), for `i` below
/// `count`. A file that cannot be read is passed over, and so is a byte that
/// is not UTF-8; a row that is missing is an error for its case.
#[must_use]
pub fn batch_results(csv_files: &[PathBuf], count: usize) -> Vec<Result<f64, String>> {
    let mut results = vec![Err("Missing result in CSV output".to_string()); count];
    for bytes in csv_files.iter().filter_map(|p| fs::read(p).ok()) {
        for (label, cell) in String::from_utf8_lossy(&bytes)
            .lines()
            .filter_map(label_and_value)
        {
            let index = label
                .strip_prefix("assumptions.test_")
                .or_else(|| label.strip_prefix("test_"))
                .and_then(|i| i.parse::<usize>().ok())
                .filter(|&i| i < count);
            if let Some(i) = index {
                results[i] = number(cell);
            }
        }
    }
    results
}

/// Finds the labelled `test_result` value in the CSV sheets.
///
/// Only the cell next to the `test_result` label counts. A cell that
/// happens to hold the expected number (a table value, say) is not a result.
///
/// # Errors
///
/// Returns an error if a file cannot be read, no row is labelled
/// `test_result`, or its cell is not a number.
pub fn single_result(csv_files: &[PathBuf]) -> Result<f64, String> {
    for csv_path in csv_files {
        let content =
            fs::read_to_string(csv_path).map_err(|e| format!("Failed to read CSV: {e}"))?;
        let found = content
            .lines()
            .filter_map(label_and_value)
            .find(|(label, _)| *label == "test_result" || *label == "result");
        if let Some((_, cell)) = found {
            return number(cell);
        }
    }
    Err("Could not find a labelled test_result row in any sheet".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_cell_is_its_day_number() {
        assert_eq!(cell_number("2026-10-31"), Some(46326.0));
        assert_eq!(cell_number("1900-03-01"), Some(61.0));
        assert_eq!(cell_number("2024-02-29"), Some(45351.0));
        assert_eq!(cell_number("2026/10/31"), Some(46326.0));
        assert_eq!(cell_number("12.5"), Some(12.5));
        assert_eq!(cell_number("2026-10"), None);
        assert_eq!(cell_number("2026-"), None);
        assert_eq!(cell_number("n/a"), None);
        assert_eq!(cell_number("2026-10-31-1"), None);
        assert_eq!(cell_number("26-10-31"), None);
        assert_eq!(cell_number("2026-1-31"), None);
        assert_eq!(cell_number("2026-10-1"), None);
        assert_eq!(cell_number("20x6-10-31"), None);
        assert_eq!(cell_number("2026-1x-31"), None);
        assert_eq!(cell_number("2026-10-3x"), None);
        assert_eq!(cell_number("2026-13-01"), None);
        assert_eq!(cell_number("2026-00-01"), None);
        assert_eq!(cell_number("2026-10-32"), None);
        assert_eq!(cell_number("2026-10-00"), None);
    }

    fn sheets(contents: &[&str]) -> (tempfile::TempDir, Vec<PathBuf>) {
        let dir = tempfile::tempdir().unwrap();
        let files = contents
            .iter()
            .enumerate()
            .map(|(i, content)| {
                let path = dir.path().join(format!("sheet_{i}.csv"));
                fs::write(&path, content).unwrap();
                path
            })
            .collect();
        (dir, files)
    }

    #[test]
    fn a_batch_is_read_by_the_labels_of_its_rows() {
        let _serial = crate::testing::serial();
        let (dir, mut files) = sheets(&[
            "name,value\nalone\n\"test_0\",\"1.5\",extra\ntest_x,3\ntest_9,4\n",
            "assumptions.test_1,2026/10/31\nassumptions.test_2,#VALUE!\n",
        ]);
        files.push(dir.path().join("missing.csv"));
        let mixed = dir.path().join("mixed.csv");
        fs::write(&mixed, b"caf\xe9,1\ntest_3,9\n").unwrap();
        files.push(mixed);
        assert_eq!(
            batch_results(&files, 4),
            vec![
                Ok(1.5),
                Ok(46326.0),
                Err("the recalculated cell is not a number: #VALUE!".to_string()),
                Ok(9.0),
            ]
        );
    }

    #[test]
    fn a_single_result_is_the_cell_beside_its_label() {
        let _serial = crate::testing::serial();
        let (dir, files) = sheets(&["values,42\n", "x\nresult,7\ntest_result,8\n"]);
        assert_eq!(single_result(&files), Ok(7.0));
        let (_kept, unlabelled) = sheets(&["values,42\n"]);
        assert_eq!(
            single_result(&unlabelled),
            Err("Could not find a labelled test_result row in any sheet".to_string())
        );
        let (_also_kept, not_a_number) = sheets(&["test_result,#DIV/0!\n"]);
        assert_eq!(
            single_result(&not_a_number),
            Err("the recalculated cell is not a number: #DIV/0!".to_string())
        );
        assert!(single_result(&[dir.path().join("missing.csv")])
            .is_err_and(|e| e.starts_with("Failed to read CSV: ")));
    }
}
