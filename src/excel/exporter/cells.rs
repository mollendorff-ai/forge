//! Writing a cell: its value or formula, its number format, the cached
//! result a viewer shows, a table's header and the note a value's metadata
//! becomes.

use super::limits::CHECKED;
use super::ExcelExporter;
use crate::error::{ForgeError, ForgeResult};
use crate::excel::text_results::{self, TextCell, TextResult};
use crate::excel::workbook_refs::dates::excel_serial;
use crate::types::{CellValue, Column, ColumnValue, Metadata, Table};
use rust_xlsxwriter::{Format, Formula, Note, Worksheet};
use std::collections::HashMap;

/// Write a text cell; Excel's limit on a cell's length is the one way it fails
///
/// The writer leaves "" out, which a workbook reads as an empty cell: it is
/// written as the formula `=""`, the text of length 0 in Excel, Gnumeric and
/// `LibreOffice`, whose cached result the sheet's default makes ""
/// (E-EMPTY-TEXT-EXPORTED-AS-NO-CELL).
fn write_text(worksheet: &mut Worksheet, (row, col): (u32, u16), value: &str) -> ForgeResult<()> {
    if value.is_empty() {
        worksheet
            .write_formula(row, col, Formula::new("=\"\""))
            .expect(CHECKED);
        return Ok(());
    }
    worksheet
        .write_string(row, col, value)
        .map(|_| ())
        .map_err(|e| ForgeError::Export(format!("Failed to write text: {e}")))
}

/// A logical value as a cached result holds it
fn logical_text(value: bool) -> String {
    if value { "TRUE" } else { "FALSE" }.to_string()
}

impl ExcelExporter {
    /// The `Name` and `Value` headers of a sheet of scalars.
    pub(super) fn write_name_value_header(worksheet: &mut Worksheet) {
        for (col, header) in [(0, "Name"), (1, "Value")] {
            worksheet.write_string(0, col, header).expect(CHECKED);
        }
    }

    /// Write a scalar's value: a date as a date cell (ADR-060).
    pub(super) fn write_scalar_value(
        worksheet: &mut rust_xlsxwriter::Worksheet,
        row: u32,
        var: &crate::types::Variable,
    ) {
        let Some(value) = var.value else {
            return;
        };
        match Self::scalar_format(var) {
            Some(format) => worksheet.write_number_with_format(row, 1, value, &format),
            None => worksheet.write_number(row, 1, value),
        }
        .expect(CHECKED);
    }

    /// Write a scalar's formula, with its cached value: a date as a date cell.
    pub(super) fn write_scalar_formula(
        worksheet: &mut rust_xlsxwriter::Worksheet,
        row: u32,
        var: &crate::types::Variable,
        translated: &crate::excel::workbook_refs::Translated,
    ) {
        let mut formula = Formula::new(&translated.formula);
        if let Some(value) = var.value {
            formula = formula.set_result(value.to_string());
        }
        let format = Self::scalar_format(var);
        Self::write_formula_cell(worksheet, (row, 1), formula, translated, format.as_ref());
    }

    /// Write a formula's cell. A formula over a range is an array formula of
    /// its one cell: in a plain formula, a spreadsheet reads a range worked
    /// on item by item (`SUM($A$2:$A$4 * 2)`) as the one cell of its row.
    pub(super) fn write_formula_cell(
        worksheet: &mut Worksheet,
        (row, col): (u32, u16),
        formula: Formula,
        translated: &crate::excel::workbook_refs::Translated,
        format: Option<&Format>,
    ) {
        match (format, translated.has_range) {
            (Some(format), true) => {
                worksheet.write_dynamic_formula_with_format(row, col, formula, format)
            },
            (Some(format), false) => worksheet.write_formula_with_format(row, col, formula, format),
            (None, true) => worksheet.write_dynamic_formula(row, col, formula),
            (None, false) => worksheet.write_formula(row, col, formula),
        }
        .expect(CHECKED);
    }

    /// The cell format of a scalar: its `format:` (ADR-061), else a date's
    /// (ADR-060), else none.
    pub(super) fn scalar_format(var: &crate::types::Variable) -> Option<Format> {
        match (&var.metadata.format, var.is_date) {
            (Some(code), _) => Some(Format::new().set_num_format(code)),
            (None, true) => Some(Self::date_format()),
            (None, false) => None,
        }
    }

    /// The format of a date cell: the day number shown as Forge writes dates.
    pub(super) fn date_format() -> Format {
        Format::new().set_num_format("yyyy-mm-dd")
    }

    /// Forge's calculated value as a cached formula result; a date of a
    /// column of dates as its day number, which is what the cell holds.
    pub(super) fn cached_result(
        values: &ColumnValue,
        index: usize,
        is_date: bool,
    ) -> Option<String> {
        if is_date {
            if let ColumnValue::Text(v) | ColumnValue::Date(v) = values {
                return v
                    .get(index)
                    .and_then(|text| excel_serial(text))
                    .map(|serial| format!("{serial:.0}"));
            }
        }
        match values {
            ColumnValue::Number(v) => v.get(index).map(ToString::to_string),
            ColumnValue::Blanks(v) => v.get(index).copied().flatten().map(|n| n.to_string()),
            ColumnValue::Text(v) | ColumnValue::Date(v) => v.get(index).cloned(),
            ColumnValue::TextBlanks(v) => v.get(index).cloned().flatten(),
            ColumnValue::Boolean(v) => v.get(index).map(|b| logical_text(*b)),
            ColumnValue::Mixed(v) => v.get(index).and_then(|cell| match cell {
                CellValue::Number(n) => Some(n.to_string()),
                CellValue::Text(text) => Some(text.clone()),
                CellValue::Boolean(b) => Some(logical_text(*b)),
                CellValue::Empty => None,
            }),
        }
    }

    /// The formula with Forge's result cached in it. A text result that the
    /// writer would read as a number, a boolean or an error (`010`, `TRUE`) is
    /// noted in `text_results`, to be marked as text after the save.
    pub(super) fn with_cached_result(
        formula: Formula,
        column: Option<&Column>,
        (row_idx, is_date): (usize, bool),
        (cell, text_results): (TextCell, &mut Vec<TextResult>),
    ) -> Formula {
        let Some(column) = column else {
            return formula;
        };
        let Some(result) = Self::cached_result(&column.values, row_idx, is_date) else {
            return formula;
        };
        let is_text = match &column.values {
            ColumnValue::Text(_) | ColumnValue::Date(_) => true,
            ColumnValue::Mixed(cells) => matches!(cells.get(row_idx), Some(CellValue::Text(_))),
            _ => false,
        };
        if is_text && !is_date && text_results::looks_like_another_type(&result) {
            text_results.push(TextResult {
                sheet: cell.sheet,
                position: cell.position,
                text: result.clone(),
            });
        }
        formula.set_result(result)
    }

    /// The header row (row 0), with each column's metadata as a note (v4.0),
    /// a formula column's too (ADR-061).
    pub(super) fn write_header(
        worksheet: &mut Worksheet,
        table: &Table,
        column_names: &[String],
    ) -> ForgeResult<()> {
        // The sheet's size was checked: a header fails only for its length
        for (col, col_name) in (0u16..=u16::MAX).zip(column_names) {
            worksheet
                .write_string(0, col, col_name)
                .map_err(|e| ForgeError::Export(format!("Failed to write header: {e}")))?;
            if let Some(note_text) = table
                .metadata(col_name)
                .and_then(Self::format_metadata_note)
            {
                let note = Note::new(note_text).set_author("Forge");
                worksheet
                    .insert_note(0, col, &note)
                    .map_err(|e| ForgeError::Export(format!("Failed to add note: {e}")))?;
            }
        }
        Ok(())
    }

    /// Each column's `format:`, as the cell format its cells are written
    /// with (ADR-061).
    pub(super) fn column_formats<'t>(
        table: &Table,
        column_names: &'t [String],
    ) -> HashMap<&'t str, Format> {
        column_names
            .iter()
            .filter_map(|name| {
                let code = table.format_of(name)?;
                Some((name.as_str(), Format::new().set_num_format(code)))
            })
            .collect()
    }

    /// Write a single cell value based on column type; `is_date` says the
    /// column is written as dates, and `format` is its `format:` (ADR-061).
    pub(super) fn write_cell_value(
        worksheet: &mut Worksheet,
        cell: (u32, u16),
        values: &ColumnValue,
        index: usize,
        (is_date, format): (bool, Option<&Format>),
    ) -> ForgeResult<()> {
        let (row, col) = cell;
        let number = |worksheet: &mut Worksheet, value: f64| {
            match format {
                Some(format) => worksheet.write_number_with_format(row, col, value, format),
                None => worksheet.write_number(row, col, value),
            }
            .expect(CHECKED);
        };
        match values {
            ColumnValue::Number(nums) => {
                if let Some(&value) = nums.get(index) {
                    number(worksheet, value);
                }
            },
            // An empty cell is left empty (ADR-059)
            ColumnValue::Blanks(nums) => {
                if let Some(Some(value)) = nums.get(index) {
                    number(worksheet, *value);
                }
            },
            // A column of dates is written as dates: the day number, shown
            // as Forge writes it (ADR-054). Any other text is text.
            ColumnValue::Text(texts) | ColumnValue::Date(texts) => {
                if let Some(value) = texts.get(index) {
                    if is_date {
                        if let Some(serial) = excel_serial(value) {
                            let date_format = Self::date_format();
                            worksheet
                                .write_number_with_format(
                                    row,
                                    col,
                                    serial,
                                    format.unwrap_or(&date_format),
                                )
                                .expect(CHECKED);
                        }
                    } else {
                        write_text(worksheet, (row, col), value)?;
                    }
                }
            },
            // An empty cell is left empty, as in a column of numbers
            ColumnValue::TextBlanks(texts) => {
                if let Some(Some(value)) = texts.get(index) {
                    write_text(worksheet, (row, col), value)?;
                }
            },
            ColumnValue::Boolean(bools) => {
                if let Some(&value) = bools.get(index) {
                    worksheet.write_boolean(row, col, value).expect(CHECKED);
                }
            },
            // Each row as the kind of value it holds (E-MIXED-FORMULA-COLUMN),
            // a date Excel can hold as a date, as a column of dates writes it
            ColumnValue::Mixed(cells) => match cells.get(index) {
                Some(CellValue::Number(value)) => number(worksheet, *value),
                Some(CellValue::Text(value)) => match excel_serial(value) {
                    Some(serial) => {
                        let date_format = Self::date_format();
                        worksheet
                            .write_number_with_format(
                                row,
                                col,
                                serial,
                                format.unwrap_or(&date_format),
                            )
                            .expect(CHECKED);
                    },
                    None => {
                        write_text(worksheet, (row, col), value)?;
                    },
                },
                Some(CellValue::Boolean(value)) => {
                    worksheet.write_boolean(row, col, *value).expect(CHECKED);
                },
                // An empty cell is left empty (ADR-095)
                Some(CellValue::Empty) | None => {},
            },
        }
        Ok(())
    }

    /// Format metadata fields as a note text for Excel cell comments (v4.0)
    /// Returns None if metadata is empty
    pub(super) fn format_metadata_note(metadata: &Metadata) -> Option<String> {
        if metadata.is_empty() {
            return None;
        }

        let mut parts = Vec::new();

        if let Some(unit) = &metadata.unit {
            parts.push(format!("Unit: {unit}"));
        }
        if let Some(notes) = &metadata.notes {
            parts.push(format!("Notes: {notes}"));
        }
        if let Some(source) = &metadata.source {
            parts.push(format!("Source: {source}"));
        }
        if let Some(status) = &metadata.validation_status {
            parts.push(format!("Status: {status}"));
        }
        if let Some(updated) = &metadata.last_updated {
            parts.push(format!("Updated: {updated}"));
        }

        if parts.is_empty() {
            None
        } else {
            Some(parts.join("\n"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Metadata;

    #[test]
    fn test_format_metadata_note_empty() {
        let metadata = Metadata::default();
        assert!(ExcelExporter::format_metadata_note(&metadata).is_none());
    }

    #[test]
    fn test_format_metadata_note_with_unit() {
        let metadata = Metadata {
            unit: Some("CAD".to_string()),
            ..Default::default()
        };
        let note = ExcelExporter::format_metadata_note(&metadata).unwrap();
        assert!(note.contains("Unit: CAD"));
    }

    #[test]
    fn test_format_metadata_note_with_notes() {
        let metadata = Metadata {
            notes: Some("Revenue projection".to_string()),
            ..Default::default()
        };
        let note = ExcelExporter::format_metadata_note(&metadata).unwrap();
        assert!(note.contains("Notes: Revenue projection"));
    }

    #[test]
    fn test_format_metadata_note_with_source() {
        let metadata = Metadata {
            source: Some("data.yaml".to_string()),
            ..Default::default()
        };
        let note = ExcelExporter::format_metadata_note(&metadata).unwrap();
        assert!(note.contains("Source: data.yaml"));
    }

    #[test]
    fn test_format_metadata_note_with_validation_status() {
        let metadata = Metadata {
            validation_status: Some("VALIDATED".to_string()),
            ..Default::default()
        };
        let note = ExcelExporter::format_metadata_note(&metadata).unwrap();
        assert!(note.contains("Status: VALIDATED"));
    }

    #[test]
    fn test_format_metadata_note_with_last_updated() {
        let metadata = Metadata {
            last_updated: Some("2025-01-01".to_string()),
            ..Default::default()
        };
        let note = ExcelExporter::format_metadata_note(&metadata).unwrap();
        assert!(note.contains("Updated: 2025-01-01"));
    }

    #[test]
    fn test_format_metadata_note_multiple_fields() {
        let metadata = Metadata {
            unit: Some("CAD".to_string()),
            notes: Some("Important".to_string()),
            source: Some("finance.yaml".to_string()),
            validation_status: Some("PROJECTED".to_string()),
            last_updated: Some("2025-11-26".to_string()),
            better: None,
            format: None,
        };
        let note = ExcelExporter::format_metadata_note(&metadata).unwrap();
        assert!(note.contains("Unit: CAD"));
        assert!(note.contains("Notes: Important"));
        assert!(note.contains("Source: finance.yaml"));
        assert!(note.contains("Status: PROJECTED"));
        assert!(note.contains("Updated: 2025-11-26"));
        // Check newlines
        assert!(note.contains('\n'));
    }

    mod cached_text {
        //! A formula that gives text keeps that text in the workbook (roadmap
        //! T3-CACHED-TEXT).
        //!
        //! The workbook writer typed a cached result by reading it, so `010` was
        //! stored as the number 10 and `TRUE` as a boolean. A viewer that does not
        //! recalculate (Quick Look, iOS Files) then showed 10 and TRUE for the text
        //! `010` and `TRUE`.

        use crate::cli::export_core;
        use calamine::{open_workbook, Data, Reader, Xlsx};

        const MODEL: &str = r#"_forge_version: "5.1.0"
t:
  n: [1, 25, 40]
  padded: "=TEXT(n, \"000\")"
  word: "=IF(n > 20, \"TRUE\", \"FALSE\")"
  exponent: "=\"1e\" & n"
  plain: "=IF(n > 20, \"high\", \"low\")"
  flag: "=n > 20"
  double: "=n * 2"
"#;

        fn cells(column: u32) -> Vec<Data> {
            let dir = tempfile::tempdir().unwrap();
            let model = dir.path().join("m.yaml");
            std::fs::write(&model, MODEL).unwrap();
            let xlsx = dir.path().join("m.xlsx");
            export_core(&model, &xlsx).unwrap();
            let mut book: Xlsx<_> = open_workbook(&xlsx).unwrap();
            let range = book.worksheet_range("t").unwrap();
            (1..=3)
                .map(|row| range.get_value((row, column)).cloned().unwrap())
                .collect()
        }

        fn text(values: &[&str]) -> Vec<Data> {
            values.iter().map(|v| Data::String((*v).into())).collect()
        }

        #[test]
        fn text_that_looks_like_a_number_is_cached_as_text() {
            assert_eq!(cells(1), text(&["001", "025", "040"]));
            assert_eq!(cells(3), text(&["1e1", "1e25", "1e40"]));
        }

        #[test]
        fn the_words_true_and_false_are_cached_as_text() {
            assert_eq!(cells(2), text(&["FALSE", "TRUE", "TRUE"]));
        }

        #[test]
        fn other_results_keep_their_type() {
            assert_eq!(cells(4), text(&["low", "high", "high"]));
            assert_eq!(
                cells(5),
                [Data::Bool(false), Data::Bool(true), Data::Bool(true)]
            );
            assert_eq!(
                cells(6),
                [Data::Float(2.0), Data::Float(50.0), Data::Float(80.0)]
            );
        }

        #[test]
        fn the_formulas_are_still_there() {
            let dir = tempfile::tempdir().unwrap();
            let model = dir.path().join("m.yaml");
            std::fs::write(&model, MODEL).unwrap();
            let xlsx = dir.path().join("m.xlsx");
            export_core(&model, &xlsx).unwrap();
            let mut book: Xlsx<_> = open_workbook(&xlsx).unwrap();
            let formulas = book.worksheet_formula("t").unwrap();
            assert!(formulas
                .get_value((1, 1))
                .is_some_and(|f| f.contains("TEXT(")));
        }
    }

    mod mixed_column {
        //! A formula column of text in some rows and numbers or logical values
        //! in others (E-MIXED-FORMULA-COLUMN): each row is cached as the kind
        //! it holds, text that reads as a number marked as text. A formula
        //! that reads a column of words and numbers as numbers is written
        //! live, as Forge and Excel read it alike (`SUM(t.m)`, 1 + 2 = 3 by
        //! hand, and in Gnumeric 1.12 from the workbook); so is one over text
        //! with a digit (`"010"`), which Forge leaves out of a range as Excel
        //! does (E-RANGE-NUMERIC-TEXT): `SUM(t.w)` is 1 + 2 = 3 in both.

        use crate::cli::export_core;
        use calamine::{open_workbook, Data, Reader, Xlsx};

        const MODEL: &str = r#"_forge_version: "5.1.0"
t:
  n: [4, 1, 2]
  m: '=IF(n > 3, "big", n)'
  w: '=IF(n > 3, "010", n)'
  b: '=IF(n > 3, TRUE, n)'
r:
  total: {formula: '=SUM(t.m)'}
  total_w: {formula: '=SUM(t.w)'}
"#;

        #[test]
        fn each_row_is_cached_as_its_kind() {
            let dir = tempfile::tempdir().unwrap();
            let model = dir.path().join("m.yaml");
            std::fs::write(&model, MODEL).unwrap();
            let xlsx = dir.path().join("m.xlsx");
            let warnings = export_core(&model, &xlsx).unwrap().warnings;
            assert!(warnings.is_empty(), "{warnings:?}");
            let mut book: Xlsx<_> = open_workbook(&xlsx).unwrap();
            let range = book.worksheet_range("t").unwrap();
            let column = |c: u32| -> Vec<Option<Data>> {
                (1..=3)
                    .map(|row| range.get_value((row, c)).cloned())
                    .collect()
            };
            let text = |t: &str| Some(Data::String(t.to_string()));
            let rest = [Some(Data::Float(1.0)), Some(Data::Float(2.0))];
            assert_eq!(column(1), [text("big"), rest[0].clone(), rest[1].clone()]);
            assert_eq!(column(2), [text("010"), rest[0].clone(), rest[1].clone()]);
            assert_eq!(
                column(3),
                [Some(Data::Bool(true)), rest[0].clone(), rest[1].clone()]
            );
            let values = book.worksheet_range("r").unwrap();
            assert_eq!(values.get_value((1, 1)), Some(&Data::Float(3.0)));
            let formulas = book.worksheet_formula("r").unwrap();
            assert_eq!(
                formulas.get_value((1, 1)).map(String::as_str),
                Some("SUM('t'!$B$2:$B$4)")
            );
        }
    }

    /// E-EMPTY-TEXT-EXPORTED-AS-NO-CELL: a text cell that holds "" was
    /// written as no cell, which a workbook reads as empty (ISBLANK TRUE in
    /// Gnumeric 1.12 and `LibreOffice`), where Forge, as Excel's ISBLANK page
    /// says of a cell that holds text, reads text. It is written as the
    /// formula `=""`, which Excel, Gnumeric and `LibreOffice` read as text of
    /// length 0; an empty shared string is read as no cell by `LibreOffice`
    /// 24.2 (2026-12-10). A formula row that gives "" caches "", not the
    /// writer's 0.
    mod empty_text {
        use crate::cli::export_core;
        use std::io::Read;

        const MODEL: &str = r#"_forge_version: "5.3.0"
g:
  n: [4, 1, 2]
  t: ["", "x", "y"]
  k: '=IF(n > 3, "", n)'
"#;

        /// The `<c>` element of `cell` in the first sheet's XML
        fn element(xml: &str, cell: &str) -> Option<String> {
            let start = xml.find(&format!("<c r=\"{cell}\""))?;
            let end = start + xml[start..].find("</c>")? + 4;
            Some(xml[start..end].to_string())
        }

        #[test]
        fn an_empty_text_is_written_as_text() {
            let dir = tempfile::tempdir().unwrap();
            let model = dir.path().join("m.yaml");
            std::fs::write(&model, MODEL).unwrap();
            let xlsx = dir.path().join("m.xlsx");
            let warnings = export_core(&model, &xlsx).unwrap().warnings;
            assert_eq!(warnings, Vec::<String>::new());
            let mut archive = zip::ZipArchive::new(std::fs::File::open(&xlsx).unwrap()).unwrap();
            let mut xml = String::new();
            archive
                .by_name("xl/worksheets/sheet1.xml")
                .unwrap()
                .read_to_string(&mut xml)
                .unwrap();
            assert_eq!(
                element(&xml, "B2").as_deref(),
                Some(r#"<c r="B2" t="str"><f>""</f><v></v></c>"#)
            );
            assert_eq!(
                element(&xml, "C2").as_deref(),
                Some(r#"<c r="C2" t="str"><f>IF(A2 &gt; 3, "", A2)</f><v></v></c>"#)
            );
            // the helper finds no cell, and no cell's end
            assert_eq!(element("", "B2"), None);
            assert_eq!(element("<c r=\"B2\">", "B2"), None);
            // the other rows as before
            assert_eq!(
                element(&xml, "B3").as_deref(),
                Some(r#"<c r="B3" t="s"><v>3</v></c>"#)
            );
        }
    }

    mod text_numbers {
        //! Text that looks like a number, in the workbook (roadmap T1-TEXT-NUMBERS,
        //! ADR-054 decision 6).
        //!
        //! Measured on `s: ["5", "apple", "2", "x"]` with the formulas written live,
        //! as Forge 10.0.0-rc.12 writes them: `SUM(t.s)` is 7 in Forge and 0 in
        //! Gnumeric and `LibreOffice`, `COUNTIF(t.s, ">3")` 1 and 0, and
        //! `IFERROR(IF(s > 3, 1, 0), -1)` was 1, -1, 0, -1 in Forge and 1 in every
        //! row in both (any text is greater than any number there); Forge orders
        //! text so too now (E-NUMERIC-TEXT-ORDERED-AS-A-NUMBER), and the formula
        //! is written live.

        use crate::cli::export_core;
        use calamine::{open_workbook, Data, Reader, Xlsx};

        const MODEL: &str = r#"_forge_version: "5.1.0"
t:
  s: ["5", "apple", "2", "x"]
  region: ["north", "south", "east", "west"]
  n: [1, 2, 3, 4]
  twice: "=IFERROR(s * 2, -1)"
  above: "=IFERROR(IF(s > 3, 1, 0), -1)"
  is_five: "=IF(s = \"5\", 1, 0)"
  size: "=LEN(s)"
  label: "=region & \"-\" & s"
r:
  total: {formula: "=SUM(t.s)"}
  over_three: {formula: "=COUNTIF(t.s, \">3\")"}
  apples: {formula: "=COUNTIF(t.s, \"apple\")"}
  filled: {formula: "=COUNTA(t.s)"}
  words: {formula: "=SUMPRODUCT(t.region, t.n)"}
"#;

        /// A formula column of numbers and text is written live when compared
        /// with text where its every text is plain (ASCII letters, digits and
        /// spaces), and as values where one is not: by Excel's order of kinds
        /// `code > "a"` is 0, 1, 0 for 1, "ab", 3 in Forge and in the workbook,
        /// while "a-b" is ordered by Excel's collation, which ignores the hyphen
        #[test]
        fn a_mixed_column_is_compared_live_only_where_its_text_is_plain() {
            let dir = tempfile::tempdir().unwrap();
            let model = dir.path().join("m.yaml");
            std::fs::write(
                &model,
                "_forge_version: \"5.1.0\"\nt:\n  n: [1, 2, 3]\n  code: '=IF(n = 2, \"ab\", n)'\n  odd: '=IF(n = 2, \"a-b\", n)'\n  c1: '=IF(code > \"a\", 1, 0)'\n  c2: '=IF(odd > \"a\", 1, 0)'\n",
            )
            .unwrap();
            let xlsx = dir.path().join("m.xlsx");
            let warnings = export_core(&model, &xlsx).unwrap().warnings;
            let names: Vec<&str> = warnings
                .iter()
                .filter_map(|w| w.split_once(':').map(|(name, _)| name.trim()))
                .collect();
            assert_eq!(names, ["t.c2"], "{warnings:?}");
            let mut workbook: Xlsx<_> = open_workbook(&xlsx).unwrap();
            let t = workbook.worksheet_formula("t").unwrap();
            assert_eq!(t.get_value((1, 3)).unwrap(), "IF(B2 > \"a\", 1, 0)");
        }

        #[test]
        fn text_with_digits_read_as_a_number_is_written_as_values() {
            let dir = tempfile::tempdir().unwrap();
            let model = dir.path().join("m.yaml");
            std::fs::write(&model, MODEL).unwrap();
            let xlsx = dir.path().join("m.xlsx");
            let warnings = export_core(&model, &xlsx).unwrap().warnings;
            let names: Vec<&str> = warnings
                .iter()
                .filter_map(|w| w.split_once(':').map(|(name, _)| name.trim()))
                .collect();
            // SUM and COUNTIF's comparison with a number leave the text out
            // in Forge as in Excel (E-RANGE-NUMERIC-TEXT), so they are live
            assert_eq!(names, ["t.twice"], "{warnings:?}");

            let mut workbook: Xlsx<_> = open_workbook(&xlsx).unwrap();
            let t = workbook.worksheet_formula("t").unwrap();
            let r = workbook.worksheet_formula("r").unwrap();
            let values = workbook.worksheet_range("r").unwrap();
            // Read as text: the same in both, so live (columns F is_five, G size,
            // H label; r rows 4 to 6)
            assert_eq!(
                t.get_value((1, 4)).unwrap(),
                "IFERROR(IF(A2 > 3, 1, 0), -1)"
            );
            assert_eq!(t.get_value((1, 5)).unwrap(), "IF(A2 = \"5\", 1, 0)");
            assert_eq!(t.get_value((1, 6)).unwrap(), "LEN(A2)");
            assert_eq!(t.get_value((1, 7)).unwrap(), "B2 & \"-\" & A2");
            assert_eq!(
                r.get_value((3, 1)).unwrap(),
                "COUNTIF('t'!$A$2:$A$5, \"apple\")"
            );
            assert_eq!(r.get_value((4, 1)).unwrap(), "COUNTA('t'!$A$2:$A$5)");
            // Words read as numbers are nothing in both
            assert_eq!(
                r.get_value((5, 1)).unwrap(),
                "SUMPRODUCT('t'!$B$2:$B$5, 't'!$C$2:$C$5)"
            );
            // Live, cached with Forge's 0 and 0, what Gnumeric and
            // `LibreOffice` give: text in a range is no number (Excel's SUM
            // and COUNTIF pages)
            assert_eq!(r.get_value((1, 1)).unwrap(), "SUM('t'!$A$2:$A$5)");
            assert_eq!(
                r.get_value((2, 1)).unwrap(),
                "COUNTIF('t'!$A$2:$A$5, \">3\")"
            );
            assert_eq!(values.get_value((1, 1)), Some(&Data::Float(0.0)));
            assert_eq!(values.get_value((2, 1)), Some(&Data::Float(0.0)));
        }

        /// A column of numbers and text with digits and no date (`5`, `"x3"`,
        /// `2`) is left out as text is in Excel's SUM page, so `SUM` of it is
        /// written live, not as values (E-RANGE-NUMERIC-TEXT)
        #[test]
        fn a_column_of_numbers_and_text_with_no_date_is_written_live() {
            let dir = tempfile::tempdir().unwrap();
            let model = dir.path().join("m.yaml");
            std::fs::write(
                &model,
                "_forge_version: \"5.7.0\"\nt:\n  u: [5, \"x3\", 2]\nr:\n  total: {formula: \"=SUM(t.u)\"}\n",
            )
            .unwrap();
            let xlsx = dir.path().join("m.xlsx");
            let warnings = export_core(&model, &xlsx).unwrap().warnings;
            assert!(warnings.is_empty(), "{warnings:?}");
            let mut workbook: Xlsx<_> = open_workbook(&xlsx).unwrap();
            let r = workbook.worksheet_formula("r").unwrap();
            assert_eq!(
                r.get_value((1, 1)),
                Some(&"SUM('t'!$A$2:$A$4)".to_string()),
                "{r:?}"
            );
        }

        /// A date written as text is a number in Forge's range and text in
        /// Excel's (ADR-054), so an aggregate over a column that holds one is
        /// still written as values, and so is a criterion that equals a
        /// number, which Excel may read against numeric text otherwise
        #[test]
        fn a_column_with_a_date_as_text_or_an_equality_stays_values() {
            let dir = tempfile::tempdir().unwrap();
            let model = dir.path().join("m.yaml");
            std::fs::write(
                &model,
                "_forge_version: \"5.1.0\"\nt:\n  d: [\"n/a\", \"2026-01-15\", \"3\"]\n  s: [\"5\", \"x\", \"2\"]\nr:\n  total: {formula: \"=SUM(t.d)\"}\n  fives: {formula: \"=COUNTIF(t.s, 5)\"}\n  most: {formula: \"=MAX(t.s)\"}\n",
            )
            .unwrap();
            let xlsx = dir.path().join("m.xlsx");
            let warnings = export_core(&model, &xlsx).unwrap().warnings;
            let names: Vec<&str> = warnings
                .iter()
                .filter_map(|w| w.split_once(':').map(|(name, _)| name.trim()))
                .collect();
            assert_eq!(names, ["r.total", "r.fives"], "{warnings:?}");
            let mut workbook: Xlsx<_> = open_workbook(&xlsx).unwrap();
            let r = workbook.worksheet_formula("r").unwrap();
            assert_eq!(r.get_value((3, 1)).unwrap(), "MAX('t'!$B$2:$B$4)");
        }
    }

    #[test]
    fn a_cached_result_is_what_the_column_holds_at_that_row() {
        let numbers = ColumnValue::Number(vec![1.5, 2.0]);
        let blanks = ColumnValue::Blanks(vec![Some(3.0), None]);
        let text = ColumnValue::Text(vec!["a".to_string()]);
        let dates = ColumnValue::Date(vec!["2026-10-31".to_string(), "soon".to_string()]);
        let bools = ColumnValue::Boolean(vec![true, false]);
        let mixed = ColumnValue::Mixed(vec![
            CellValue::Text("big".to_string()),
            CellValue::Number(2.5),
            CellValue::Boolean(false),
        ]);
        let cached = |values: &ColumnValue, index, is_date| {
            ExcelExporter::cached_result(values, index, is_date)
        };
        assert_eq!(cached(&numbers, 0, false).as_deref(), Some("1.5"));
        assert_eq!(cached(&numbers, 2, false), None);
        assert_eq!(cached(&blanks, 0, false).as_deref(), Some("3"));
        assert_eq!(cached(&blanks, 1, false), None);
        assert_eq!(cached(&text, 0, false).as_deref(), Some("a"));
        assert_eq!(cached(&text, 1, false), None);
        assert_eq!(cached(&bools, 0, false).as_deref(), Some("TRUE"));
        assert_eq!(cached(&bools, 1, false).as_deref(), Some("FALSE"));
        // A date of a column of dates is its day number, and text that is no date has none
        assert_eq!(cached(&dates, 0, true).as_deref(), Some("46326"));
        assert_eq!(cached(&dates, 1, true), None);
        assert_eq!(cached(&dates, 0, false).as_deref(), Some("2026-10-31"));
        // A column that is not text is read as itself, dates or not
        assert_eq!(cached(&numbers, 0, true).as_deref(), Some("1.5"));
        // A column of more than one kind, each row as it is
        assert_eq!(cached(&mixed, 0, false).as_deref(), Some("big"));
        assert_eq!(cached(&mixed, 1, false).as_deref(), Some("2.5"));
        assert_eq!(cached(&mixed, 2, false).as_deref(), Some("FALSE"));
        assert_eq!(cached(&mixed, 3, false), None);
        // An empty cell of data among them (ADR-095) has none
        let with_empty = ColumnValue::Mixed(vec![CellValue::Empty, CellValue::Number(1.0)]);
        assert_eq!(cached(&with_empty, 0, false), None);
        // Text with an empty cell: the text, and none for the empty cell
        let blank_text = ColumnValue::TextBlanks(vec![Some("a".to_string()), None]);
        assert_eq!(cached(&blank_text, 0, false).as_deref(), Some("a"));
        assert_eq!(cached(&blank_text, 1, false), None);
    }

    /// E-IMPORTED-BLANK-TEXT-CELL: an empty cell among text is left empty,
    /// and the column counts as text with a digit only for a text that has one
    #[test]
    fn an_empty_cell_among_text_is_left_empty() {
        let column =
            ColumnValue::TextBlanks(vec![Some("a".to_string()), None, Some("b".to_string())]);
        let range = read_back(|sheet| {
            for row in 0..3 {
                ExcelExporter::write_cell_value(
                    sheet,
                    (row, 0),
                    &column,
                    row as usize,
                    (false, None),
                )
                .unwrap();
            }
        });
        assert_eq!(
            (0..3)
                .map(|row| range.get_value((row, 0)).cloned())
                .collect::<Vec<_>>(),
            [
                Some(calamine::Data::String("a".to_string())),
                Some(calamine::Data::Empty),
                Some(calamine::Data::String("b".to_string()))
            ]
        );
        let mut table = crate::types::Table::new("t".to_string());
        table.add_column(Column::new("words".to_string(), column));
        let codes = ColumnValue::TextBlanks(vec![None, Some("a1".to_string())]);
        table.add_column(Column::new("codes".to_string(), codes));
        assert_eq!(
            ExcelExporter::mixed_columns(&table).collect::<Vec<_>>(),
            ["codes"]
        );
        // Plain text around an empty cell is ordered as Excel orders it
        let dashed = ColumnValue::TextBlanks(vec![Some("a-b".to_string()), None]);
        table.add_column(Column::new("dashed".to_string(), dashed));
        assert_eq!(
            ExcelExporter::plain_text_columns(&table).collect::<Vec<_>>(),
            ["words", "codes"]
        );
        assert_eq!(
            ExcelExporter::column_types(&table).collect::<Vec<_>>(),
            [("words", true), ("codes", true), ("dashed", true)]
        );
    }

    /// E-RANGE-NUMERIC-TEXT: a column of mixed kinds counts as text with a
    /// digit only for a text cell that has one, and as undated only when none
    /// of its texts reads as a date
    #[test]
    fn a_mixed_column_is_judged_by_its_text_cells() {
        use crate::types::CellValue::{Boolean, Empty, Number, Text};
        let mixed = |cells| ColumnValue::Mixed(cells);
        let mut table = crate::types::Table::new("t".to_string());
        let columns = [
            ("coded", mixed(vec![Number(5.0), Text("x3".to_string())])),
            ("words", mixed(vec![Number(5.0), Text("x".to_string())])),
            ("numbers", mixed(vec![Number(5.0), Boolean(true), Empty])),
            (
                "dated",
                mixed(vec![Number(5.0), Text("2026-01-15".to_string())]),
            ),
            (
                "both",
                mixed(vec![Text("x3".to_string()), Text("2026-01-15".to_string())]),
            ),
        ];
        for (name, values) in columns {
            table.add_column(Column::new(name.to_string(), values));
        }
        assert_eq!(
            ExcelExporter::mixed_columns(&table).collect::<Vec<_>>(),
            ["coded", "dated", "both"]
        );
        assert_eq!(
            ExcelExporter::undated_mixed_columns(&table).collect::<Vec<_>>(),
            ["coded"]
        );
    }

    /// E-EXPORT-ROW-FORMULA-OVER-A-RANGE: a row formula over a range is an
    /// array formula of its one cell, as a scalar's is. As a plain formula a
    /// spreadsheet read the range in `SUM($A$2:$A$4 * 2)` as the row's cell
    /// (6, 2 and 4 in `LibreOffice` and Gnumeric, 12 in Forge), as Excel's
    /// page on the implicit intersection operator says it does
    mod over_a_range {
        use crate::cli::{calculate_core, export_core, import_core};
        use calamine::Reader;
        use std::io::Read;

        const MODEL: &str = r#"_forge_version: "5.4.0"
r:
  n: [3, 1, 2]
  t: ["a", "bbbb", "cc"]
  twice: "=SUM(n * 2)"
  above_one: "=SUM(IF(n > 1, n, 0))"
  longest: "=MAX(LEN(t))"
  share: "=n / SUM(n * 1)"
  own: "=n * 2"
  code: '=TEXTJOIN("", TRUE, REPT("0", n * 0 + 1))'
  since: "=DATE(2024, 1, SUM(n * 2))"
  rounded: {formula: "=SUM(n * 2) / 7", format: "0.00"}
"#;

        /// The start of the formula cell `cell` in the first sheet of `xlsx`,
        /// up to its formula
        fn written(xml: &str, cell: &str) -> String {
            let start = xml.find(&format!("<c r=\"{cell}\"")).unwrap();
            let formula = start + xml[start..].find("<f").unwrap();
            let end = formula + xml[formula..].find('>').unwrap() + 1;
            xml[start..end].to_string()
        }

        #[test]
        fn a_row_formula_over_a_range_is_an_array_formula() {
            let dir = tempfile::tempdir().unwrap();
            let (model, xlsx) = (dir.path().join("m.yaml"), dir.path().join("m.xlsx"));
            std::fs::write(&model, MODEL).unwrap();
            assert_eq!(export_core(&model, &xlsx).unwrap().warnings, [""; 0]);
            let mut archive = zip::ZipArchive::new(std::fs::File::open(&xlsx).unwrap()).unwrap();
            let mut xml = String::new();
            archive
                .by_name("xl/worksheets/sheet1.xml")
                .unwrap()
                .read_to_string(&mut xml)
                .unwrap();
            for (cell, start) in [
                ("C2", r#"<c r="C2" cm="1"><f t="array" ref="C2">"#),
                ("C4", r#"<c r="C4" cm="1"><f t="array" ref="C4">"#),
                ("D3", r#"<c r="D3" cm="1"><f t="array" ref="D3">"#),
                ("E3", r#"<c r="E3" cm="1"><f t="array" ref="E3">"#),
                ("F3", r#"<c r="F3" cm="1"><f t="array" ref="F3">"#),
                // no range, so a plain formula
                ("G3", r#"<c r="G3"><f>"#),
                // text that looks like a number stays text, a date and a
                // format keep their style
                ("H3", r#"<c r="H3" cm="1" t="str"><f t="array" ref="H3">"#),
                ("I3", r#"<c r="I3" s="1" cm="1"><f t="array" ref="I3">"#),
                ("J3", r#"<c r="J3" s="2" cm="1"><f t="array" ref="J3">"#),
            ] {
                assert_eq!(written(&xml, cell), start);
            }

            // Forge's results are cached: 2 x (3 + 1 + 2) in each row, 3 + 2,
            // 4 letters, and 3, 1 and 2 sixths
            let mut book: calamine::Xlsx<_> = calamine::open_workbook(&xlsx).unwrap();
            let range = book.worksheet_range("r").unwrap();
            for (row, sixths) in [(1, 3.0), (2, 1.0), (3, 2.0)] {
                let cells: Vec<calamine::Data> = (2..6)
                    .map(|col| range.get_value((row, col)).unwrap().clone())
                    .collect();
                assert_eq!(
                    cells,
                    [12.0, 5.0, 4.0, sixths / 6.0].map(calamine::Data::Float)
                );
                assert_eq!(range.get_value((row, 7)).unwrap().to_string(), "000");
            }

            // Imported back, each column is the one formula it was
            let back = dir.path().join("back.yaml");
            let imported = import_core(&xlsx, &back, false, false).unwrap();
            assert_eq!(imported.warnings, [""; 0]);
            let yaml = std::fs::read_to_string(&back).unwrap();
            for formula in [
                "twice: =SUM(n * 2)",
                "above_one: =SUM(IF(n > 1, n, 0))",
                "longest: =MAX(LEN(t))",
                "share: =n / SUM(n * 1)",
                "own: =n * 2",
            ] {
                assert!(yaml.contains(formula), "{formula} in {yaml}");
            }
            let again = calculate_core(&back, true, None).unwrap();
            assert_eq!(again.tables["r"].values["twice"], [12.0; 3]);
        }
    }

    /// The cells of a sheet that `fill` wrote, read back from the saved workbook
    fn read_back(fill: impl FnOnce(&mut Worksheet)) -> calamine::Range<calamine::Data> {
        use calamine::Reader;
        let mut workbook = rust_xlsxwriter::Workbook::new();
        fill(workbook.add_worksheet());
        let bytes = workbook.save_to_buffer().unwrap();
        let mut book = calamine::Xlsx::new(std::io::Cursor::new(bytes)).unwrap();
        book.worksheet_range("Sheet1").unwrap()
    }

    #[test]
    fn a_formula_keeps_no_result_when_the_column_has_none_at_that_row() {
        let column = Column::new("a".to_string(), ColumnValue::Number(vec![1.0]));
        let mut text_results = Vec::new();
        let range = read_back(|sheet| {
            for (index, (column, row)) in [(Some(&column), 0), (Some(&column), 5), (None, 0)]
                .into_iter()
                .enumerate()
            {
                let formula = ExcelExporter::with_cached_result(
                    Formula::new("=A2"),
                    column,
                    (row, false),
                    (
                        TextCell {
                            sheet: 0,
                            position: (0, 0),
                        },
                        &mut text_results,
                    ),
                );
                sheet
                    .write_formula(u32::try_from(index).unwrap(), 0, formula)
                    .unwrap();
            }
        });
        // The result is cached for the first, and the others keep the writer's 0
        let cached: Vec<Option<&calamine::Data>> =
            (0..3).map(|row| range.get_value((row, 0))).collect();
        assert_eq!(
            cached,
            [
                Some(&calamine::Data::Float(1.0)),
                Some(&calamine::Data::Float(0.0)),
                Some(&calamine::Data::Float(0.0))
            ]
        );
        assert!(text_results.is_empty());
    }

    /// A text past Excel's 32,767 characters in a column of more than one
    /// kind is refused with the writer's reason, as in a column of text
    #[test]
    fn a_mixed_columns_text_too_long_for_excel_is_refused() {
        let mixed = ColumnValue::Mixed(vec![
            CellValue::Text("x".repeat(33_000)),
            CellValue::Number(1.0),
        ]);
        let mut workbook = rust_xlsxwriter::Workbook::new();
        let sheet = workbook.add_worksheet();
        let error = ExcelExporter::write_cell_value(sheet, (0, 0), &mixed, 0, (false, None))
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(error.contains("Failed to write text"), "{error}");
        // and among text with an empty cell
        let blank_text = ColumnValue::TextBlanks(vec![Some("x".repeat(33_000)), None]);
        let error = ExcelExporter::write_cell_value(sheet, (0, 0), &blank_text, 0, (false, None))
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(error.contains("Failed to write text"), "{error}");
    }

    #[test]
    fn a_cell_is_written_only_where_the_column_has_a_value() {
        let write = |sheet: &mut Worksheet, values: &ColumnValue, index, is_date| {
            ExcelExporter::write_cell_value(sheet, (0, 0), values, index, (is_date, None)).unwrap();
        };
        let blanks = ColumnValue::Blanks(vec![Some(3.0), None]);
        let dates = ColumnValue::Date(vec!["2026-10-31".to_string(), "soon".to_string()]);
        let bools = ColumnValue::Boolean(vec![true]);
        let numbers = ColumnValue::Number(vec![1.0]);
        let mixed = ColumnValue::Mixed(vec![
            CellValue::Text("big".to_string()),
            CellValue::Number(2.5),
            CellValue::Boolean(true),
        ]);
        // A cell past the end of its column is empty, and so are a blank and text that is no date
        let range = read_back(|sheet| {
            write(sheet, &mixed, 3, false);
            write(sheet, &blanks, 1, false);
            write(sheet, &dates, 1, true);
            write(sheet, &dates, 2, true);
            write(sheet, &bools, 1, false);
            write(sheet, &numbers, 1, false);
        });
        assert!(range.is_empty());
        let value = |values: &ColumnValue, is_date| {
            read_back(|sheet| write(sheet, values, 0, is_date))
                .get_value((0, 0))
                .cloned()
        };
        assert_eq!(value(&blanks, false), Some(calamine::Data::Float(3.0)));
        assert_eq!(value(&bools, false), Some(calamine::Data::Bool(true)));
        assert_eq!(value(&dates, true).unwrap().to_string(), "46326");
        // A column of more than one kind: each row as the kind it holds
        let range = read_back(|sheet| {
            for row in 0..3 {
                ExcelExporter::write_cell_value(
                    sheet,
                    (row, 0),
                    &mixed,
                    row as usize,
                    (false, None),
                )
                .unwrap();
            }
        });
        assert_eq!(
            (0..3)
                .map(|row| range.get_value((row, 0)).cloned())
                .collect::<Vec<_>>(),
            [
                Some(calamine::Data::String("big".to_string())),
                Some(calamine::Data::Float(2.5)),
                Some(calamine::Data::Bool(true)),
            ]
        );
    }

    #[test]
    fn a_header_note_that_is_too_long_is_refused() {
        let mut table = Table::new("t".to_string());
        table.add_column(Column::with_metadata(
            "a".to_string(),
            ColumnValue::Number(vec![1.0]),
            Metadata {
                notes: Some("x".repeat(33_000)),
                ..Metadata::default()
            },
        ));
        let names = vec!["a".to_string()];
        let err = ExcelExporter::write_header(&mut Worksheet::new(), &table, &names)
            .unwrap_err()
            .to_string();
        assert_eq!(
            err,
            "Excel export error: Failed to add note: String exceeds Excel's limit of 32,767 characters."
        );
    }
}
