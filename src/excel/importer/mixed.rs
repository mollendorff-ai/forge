//! A sheet column whose cells hold more than one kind of value (ADR-095,
//! F-MIXED-DATA-COLUMN): `n/a`, 100, 200 is imported cell by cell, as a
//! column of model format 5.7.0, where it was bent to the kind of its first
//! cell (the numbers made the text "100" and "200", the text made 0).

use super::sheet::{number_of, Sheet};
use super::ExcelImporter;
use crate::types::{CellValue, ColumnValue};
use calamine::Data;

/// The kind of a logical value
const LOGICAL: u8 = 1;

/// The kind of a cell: a number (a date is one, its day number), a logical
/// value, or a text (an error is its text, as a column of text reads it).
/// `None` for an empty cell.
const fn kind(cell: &Data) -> Option<u8> {
    match cell {
        Data::Empty => None,
        Data::Float(_) | Data::Int(_) | Data::DateTime(_) => Some(0),
        Data::Bool(_) => Some(LOGICAL),
        _ => Some(2),
    }
}

/// A cell of a mixed column: a number as its value, a date as its day
/// number, as Excel holds it and as a column of dates and numbers is
/// imported (a date's text would make a column of dates and a note one that
/// the parser reads as dates, and refuses); an empty cell empty.
fn cell(data: &Data) -> CellValue {
    match data {
        Data::Empty => CellValue::Empty,
        Data::Bool(b) => CellValue::Boolean(*b),
        _ => number_of(data).map_or_else(|| CellValue::Text(data.to_string()), CellValue::Number),
    }
}

impl ExcelImporter {
    /// The column of `data` when its cells hold more than one kind of value,
    /// or logical values and an empty cell, each cell as its kind; `None`
    /// for a column of one kind. A column of logical values has no empty
    /// cell of its own, so TRUE, (empty), FALSE is mixed, its empty cell
    /// empty (E-IMPORTED-BLANK-BOOLEAN-CELL), where it was made FALSE.
    pub(super) fn mixed_column(data: &[Data]) -> Option<ColumnValue> {
        let mut kinds = data.iter().filter_map(kind);
        let first = kinds.next()?;
        let empty_among_logical = first == LOGICAL && data.iter().any(|c| matches!(c, Data::Empty));
        (empty_among_logical || kinds.any(|other| other != first))
            .then(|| ColumnValue::Mixed(data.iter().map(cell).collect()))
    }

    /// The cells of a mixed column that hold an error (`#N/A`), imported as
    /// its text since a Forge cell holds no error: warned about, by name.
    pub(super) fn warn_errors(
        sheet: &Sheet,
        col: usize,
        (table_name, col_name): (&str, &str),
        data: &[Data],
        warnings: &mut Vec<String>,
    ) {
        let errors: Vec<String> = data
            .iter()
            .enumerate()
            .filter(|(_, cell)| matches!(cell, Data::Error(_)))
            .map(|(i, cell)| format!("{}{} ({cell})", sheet.letter(col), sheet.excel_row(i + 1)))
            .collect();
        if errors.is_empty() {
            return;
        }
        let shown = errors.iter().take(5).cloned().collect::<Vec<_>>();
        let more = errors.len() - shown.len();
        warnings.push(format!(
            "{table_name}.{col_name}: holds an error in {}, imported as its text, since a cell \
             of a model holds no error: {}{}",
            if errors.len() == 1 {
                "1 cell"
            } else {
                "several cells"
            },
            shown.join(", "),
            if more > 0 {
                format!(" and {more} more")
            } else {
                String::new()
            }
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{calculate_core, export_core, import_core};
    use calamine::{CellErrorType, ExcelDateTime, ExcelDateTimeType};
    use rust_xlsxwriter::{Format, Formula, Workbook};

    /// The sheet `t` of a workbook saved in `dir`, its column `v` written by
    /// `write`, imported; the model's text and the warnings
    fn imported(
        dir: &std::path::Path,
        write: impl FnOnce(&mut rust_xlsxwriter::Worksheet),
    ) -> (std::path::PathBuf, String, Vec<String>) {
        let xlsx = dir.join("t.xlsx");
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet().set_name("t").unwrap();
        sheet.write_string(0, 0, "v").unwrap();
        write(sheet);
        workbook.save(&xlsx).unwrap();
        let out = dir.join("t.yaml");
        let warnings = import_core(&xlsx, &out, false, false).unwrap().warnings;
        let yaml = std::fs::read_to_string(&out).unwrap();
        (out, yaml, warnings)
    }

    /// `name: formula` scalars added to the model at `path`, calculated
    fn scalars(path: &std::path::Path, formulas: &[(&str, &str)]) -> Vec<Option<f64>> {
        let yaml = std::fs::read_to_string(path).unwrap();
        let lines = formulas
            .iter()
            .map(|(name, formula)| format!("  {name}:\n    formula: \"{formula}\"\n"))
            .collect::<Vec<String>>()
            .concat();
        std::fs::write(path, format!("{yaml}\ns:\n{lines}")).unwrap();
        let result = calculate_core(path, true, None).unwrap();
        formulas
            .iter()
            .map(|(name, _)| result.scalars[&format!("s.{name}")])
            .collect()
    }

    /// The case F-MIXED-DATA-COLUMN reports, end to end: a sheet column
    /// n/a, 100, 200 is imported as that column, where its numbers were made
    /// the text "100" and "200". Excel's SUM page leaves text out: by hand
    /// 100 + 200 = 300; COUNT counts the 2 numbers and COUNTA the 3 cells.
    /// `forge export` gives it back cell for cell, and an import of that
    /// workbook the same column.
    #[test]
    fn a_column_of_a_note_and_numbers_comes_in_and_goes_out_cell_by_cell() {
        let dir = tempfile::tempdir().unwrap();
        let (out, yaml, warnings) = imported(dir.path(), |sheet| {
            sheet.write_string(1, 0, "n/a").unwrap();
            sheet.write_number(2, 0, 100.0).unwrap();
            sheet.write_number(3, 0, 200.0).unwrap();
        });
        assert_eq!(warnings, Vec::<String>::new());
        assert!(yaml.starts_with("_forge_version: \"5.7.0\""), "{yaml}");
        assert!(yaml.contains("  v:\n  - n/a\n  - 100\n  - 200\n"), "{yaml}");
        assert_eq!(
            scalars(
                &out,
                &[
                    ("total", "=SUM(t.v)"),
                    ("count", "=COUNT(t.v)"),
                    ("counta", "=COUNTA(t.v)")
                ]
            ),
            [Some(300.0), Some(2.0), Some(3.0)]
        );

        let back = dir.path().join("back.xlsx");
        export_core(&out, &back).unwrap();
        let mut book: calamine::Xlsx<_> = calamine::open_workbook(&back).unwrap();
        let range = calamine::Reader::worksheet_range(&mut book, "t").unwrap();
        assert_eq!(
            range.get_value((1, 0)),
            Some(&Data::String("n/a".to_string()))
        );
        assert_eq!(range.get_value((2, 0)), Some(&Data::Float(100.0)));
        assert_eq!(range.get_value((3, 0)), Some(&Data::Float(200.0)));
        let again = dir.path().join("again.yaml");
        import_core(&back, &again, false, false).unwrap();
        let model = crate::parser::parse_model(&again).unwrap();
        assert_eq!(
            model.tables["t"].columns["v"].values,
            ColumnValue::Mixed(vec![
                CellValue::Text("n/a".to_string()),
                CellValue::Number(100.0),
                CellValue::Number(200.0),
            ])
        );
    }

    /// A note among numbers was imported as 0, with a warning: COUNT 3 and
    /// AVERAGE 100. Excel's COUNT and AVERAGE pages leave text out: 2 and
    /// (100 + 200) / 2 = 150 by hand. A logical value among numbers was
    /// imported as FALSE and the numbers as FALSE; Excel's SUM leaves TRUE
    /// out of a range: 5.
    #[test]
    fn a_note_or_a_logical_value_among_numbers_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let (out, _, warnings) = imported(dir.path(), |sheet| {
            sheet.write_number(1, 0, 100.0).unwrap();
            sheet.write_string(2, 0, "n/a").unwrap();
            sheet.write_number(3, 0, 200.0).unwrap();
            sheet.write_string(0, 1, "b").unwrap();
            sheet.write_boolean(1, 1, true).unwrap();
            sheet.write_number(2, 1, 5.0).unwrap();
        });
        assert_eq!(warnings, Vec::<String>::new());
        assert_eq!(
            scalars(
                &out,
                &[
                    ("count", "=COUNT(t.v)"),
                    ("average", "=AVERAGE(t.v)"),
                    ("logical", "=SUM(t.b)"),
                ]
            ),
            [Some(2.0), Some(150.0), Some(5.0)]
        );
    }

    /// An empty cell is null, a date and a time their day numbers, an
    /// error its text with a warning that names the cell (a cached NaN, which
    /// only a workbook an older Forge exported holds, is Excel's #NUM!)
    #[test]
    fn each_cell_is_its_kind() {
        let dir = tempfile::tempdir().unwrap();
        let (_, yaml, warnings) = imported(dir.path(), |sheet| {
            let date = Format::new().set_num_format("yyyy-mm-dd");
            sheet.write_string(1, 0, "n/a").unwrap();
            sheet
                .write_number_with_format(3, 0, 46_037.0, &date)
                .unwrap();
            sheet
                .write_number_with_format(4, 0, 46_037.5, &date)
                .unwrap();
            sheet
                .write_formula(5, 0, Formula::new("=1E308 * 10").set_result("NaN"))
                .unwrap();
        });
        assert!(
            yaml.contains("  - n/a\n  - null\n  - 46037\n  - 46037.5\n  - '#NUM!'\n"),
            "{yaml}"
        );
        assert!(
            warnings.contains(
                &"t.v: holds an error in 1 cell, imported as its text, since a cell of a model \
                  holds no error: A6 (#NUM!)"
                    .to_string()
            ),
            "{warnings:?}"
        );
    }

    /// Found by the review: dates with a note, and a note that starts with
    /// =, gave a file that `forge calculate` refused (the dates as text made
    /// a column of dates, and =... was no cell). Each calculates: the dates
    /// are day numbers, as Excel holds them, so COUNT 2 and MIN 46037 (Excel's
    /// COUNT and MIN pages: the note is left out; 2026-01-15 is day 46037),
    /// and the note is text, so SUM 300.
    #[test]
    fn dates_with_a_note_and_a_note_that_starts_with_equals_calculate() {
        let dir = tempfile::tempdir().unwrap();
        let (out, yaml, _) = imported(dir.path(), |sheet| {
            let date = Format::new().set_num_format("yyyy-mm-dd");
            sheet
                .write_number_with_format(1, 0, 46_037.0, &date)
                .unwrap();
            sheet
                .write_number_with_format(2, 0, 46_068.0, &date)
                .unwrap();
            sheet.write_string(3, 0, "TBD").unwrap();
            sheet.write_string(0, 1, "n").unwrap();
            sheet.write_number(1, 1, 100.0).unwrap();
            sheet.write_string(2, 1, "=see note").unwrap();
            sheet.write_number(3, 1, 200.0).unwrap();
        });
        assert!(yaml.contains("- =see note"), "{yaml}");
        assert_eq!(
            scalars(
                &out,
                &[
                    ("count", "=COUNT(t.v)"),
                    ("first", "=MIN(t.v)"),
                    ("total", "=SUM(t.n)"),
                ]
            ),
            [Some(2.0), Some(46_037.0), Some(300.0)]
        );
    }

    /// E-IMPORTED-BLANK-BOOLEAN-CELL, written first and seen to fail: a
    /// sheet column TRUE, (empty), FALSE was imported as TRUE, FALSE, FALSE.
    /// By hand from Excel's pages: ISBLANK of the empty cell is TRUE (1),
    /// COUNTA counts the 2 cells that hold a value, COUNTIF(..., FALSE) the 1
    /// cell that holds FALSE. `forge export` leaves the cell empty.
    #[test]
    fn an_empty_cell_among_logical_values_stays_empty() {
        let dir = tempfile::tempdir().unwrap();
        let (out, yaml, warnings) = imported(dir.path(), |sheet| {
            sheet.write_boolean(1, 0, true).unwrap();
            sheet.write_boolean(3, 0, false).unwrap();
        });
        assert_eq!(warnings, Vec::<String>::new());
        assert!(yaml.starts_with("_forge_version: \"5.7.0\""), "{yaml}");
        assert!(
            yaml.contains("  v:\n  - true\n  - null\n  - false\n"),
            "{yaml}"
        );
        assert_eq!(
            scalars(
                &out,
                &[
                    ("blank", "=IF(ISBLANK(INDEX(t.v, 2)), 1, 0)"),
                    ("counta", "=COUNTA(t.v)"),
                    ("of_false", "=COUNTIF(t.v, FALSE)"),
                ]
            ),
            [Some(1.0), Some(2.0), Some(1.0)]
        );

        let back = dir.path().join("back.xlsx");
        export_core(&out, &back).unwrap();
        let mut book: calamine::Xlsx<_> = calamine::open_workbook(&back).unwrap();
        let range = calamine::Reader::worksheet_range(&mut book, "t").unwrap();
        assert_eq!(range.get_value((1, 0)), Some(&Data::Bool(true)));
        assert_eq!(range.get_value((2, 0)), Some(&Data::Empty));
        assert_eq!(range.get_value((3, 0)), Some(&Data::Bool(false)));
    }

    #[test]
    fn a_column_of_one_kind_is_not_mixed_and_each_cell_keeps_its_kind() {
        let mixed = ExcelImporter::mixed_column;
        assert_eq!(mixed(&[Data::Empty, Data::Float(1.0), Data::Int(2)]), None);
        assert_eq!(mixed(&[]), None);
        // A logical value is a kind of its own, not a text: TRUE and a note
        // are a mixed column (the mutant that read it as text left it Text)
        assert_eq!(
            mixed(&[Data::Bool(true), Data::String("x".into())]),
            Some(ColumnValue::Mixed(vec![
                CellValue::Boolean(true),
                CellValue::Text("x".to_string()),
            ]))
        );
        let day = Data::DateTime(ExcelDateTime::new(
            46_037.0,
            ExcelDateTimeType::DateTime,
            false,
        ));
        assert_eq!(
            mixed(&[
                Data::Error(CellErrorType::NA),
                Data::Bool(false),
                Data::Empty,
                day,
                Data::Int(3),
            ]),
            Some(ColumnValue::Mixed(vec![
                CellValue::Text("#N/A".to_string()),
                CellValue::Boolean(false),
                CellValue::Empty,
                CellValue::Number(46_037.0),
                CellValue::Number(3.0),
            ]))
        );
    }

    #[test]
    fn errors_are_named_one_or_many() {
        let dir = tempfile::tempdir().unwrap();
        let (_, _, warnings) = imported(dir.path(), |sheet| {
            sheet.write_string(1, 0, "x").unwrap();
            for row in 2..=8 {
                sheet
                    .write_formula(row, 0, Formula::new("=1E308 * 10").set_result("NaN"))
                    .unwrap();
            }
            sheet.write_number(9, 0, 1.0).unwrap();
        });
        let errors = warnings.iter().find(|w| w.contains("holds an error"));
        assert!(
            errors.is_some_and(|w| w.contains("in several cells, imported as its text")
                && w.ends_with("A7 (#NUM!) and 2 more")),
            "{warnings:?}"
        );
    }
}
