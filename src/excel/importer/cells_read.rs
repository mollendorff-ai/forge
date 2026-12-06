//! Which sheets the other sheets read one cell at a time (roadmap
//! T1-IMPORT-OTHER-LANGUAGES).
//!
//! A sheet of labels and values is a sheet of scalars when `Value` is over
//! its values, but a workbook written in French says `Valeur`, one in Chinese
//! `数值`, and there are as many words as languages. How the other sheets read
//! it says the same in every language: a driver is read one cell at a time
//! (`Hypothèses!$B$3`), a table as a range (`SUM(Ventes!C2:C13)`) or row by
//! row beside its own rows (`Prix!B2` from row 2).
//!
//! A sheet of labels and amounts that no other sheet reads says it the same
//! way, by how its own formulas read its values: a budget's `Left over` is
//! `=SUM(B2:B5)` and its `To save` `=B8*B6`. A table's row formula reads its
//! own row, or a row above it as `PREV` does, never a range of its own
//! column nor two of its rows at once (roadmap E-IMPORT-LABEL-VALUE).

use super::super::workbook_refs::ReverseRefs;
use super::sheet::Sheet;

/// Mark each sheet whose second column, its values beside the labels, the
/// other sheets read only one cell at a time: at least once, never as part
/// of a range of the sheet, and never from the row it reads unless that row
/// is fixed (`B2` from row 2 is how a table reads the row beside its own;
/// `$B$2` is a driver, from any row). Whether it is a sheet of scalars is then
/// decided by its labels, as for any sheet (`Sheet::is_label_sheet`).
pub(super) fn mark(sheets: &mut [Sheet], refs: &ReverseRefs) {
    let reads: Vec<_> = sheets
        .iter()
        .enumerate()
        .flat_map(|(from, sheet)| {
            sheet
                .formula_cells()
                .flat_map(move |(row, formula)| {
                    refs.reads(formula)
                        .into_iter()
                        .map(move |read| (from, row, read))
                })
                .collect::<Vec<_>>()
        })
        .collect();
    for (at, sheet) in sheets.iter_mut().enumerate() {
        let values = sheet.letter(1);
        let mut one_at_a_time = false;
        let mut as_a_table = false;
        for (from, row, read) in &reads {
            if *from == at || read.sheet.as_deref() != Some(sheet.name.as_str()) {
                continue;
            }
            if read.range || (read.row == *row && !read.fixed_row) {
                as_a_table = true;
            } else if read.column == values {
                one_at_a_time = true;
            }
        }
        let (height, _) = sheet.values.get_size();
        let own = reads_as_scalars(sheet, refs, height);
        sheet.read_one_at_a_time = (one_at_a_time || own) && !as_a_table;
    }
}

/// Whether a formula in the sheet's second column, in a row above `below`,
/// reads that column as only scalars are read (a range of it, a cell of it
/// fixed by `$`, or two of its rows at once), and no label is there twice.
/// `layout::tidy` asks it of the rows above a total row: a budget's last
/// row that adds up the amounts above it is one of its scalars.
pub(super) fn reads_as_scalars(sheet: &Sheet, refs: &ReverseRefs, below: usize) -> bool {
    let values = sheet.letter(1);
    let reads = (1..below)
        .filter_map(|row| sheet.formula(row, 1))
        .any(|formula| {
            let own: Vec<_> = refs
                .reads(&formula)
                .into_iter()
                .filter(|read| {
                    read.column == values
                        && read.sheet.as_ref().is_none_or(|name| *name == sheet.name)
                })
                .collect();
            own.iter().any(|read| read.range || read.fixed_row)
                || own.iter().any(|read| read.row != own[0].row)
        });
    reads && unique_labels(sheet)
}

/// Whether no label of the first column is there twice: a column whose
/// values repeat (a month, a region) is a table's.
fn unique_labels(sheet: &Sheet) -> bool {
    let (height, _) = sheet.values.get_size();
    let mut seen = std::collections::HashSet::new();
    (1..height)
        .filter_map(|row| sheet.values.get((row, 0)))
        .filter(|label| !matches!(label, calamine::Data::Empty))
        .all(|label| seen.insert(label.to_string()))
}

#[cfg(test)]
mod tests {
    use super::super::ExcelImporter;
    use crate::types::{ColumnValue, ParsedModel};
    use rust_xlsxwriter::{Formula, Workbook, Worksheet};

    fn import(mut book: Workbook) -> (ParsedModel, Vec<String>) {
        let bytes = book.save_to_buffer().unwrap();
        ExcelImporter::from_bytes(bytes)
            .import_with_warnings()
            .unwrap()
    }

    /// A sheet of drivers: a header of three words, then a label, a number
    /// and a unit on each row
    fn drivers(sheet: &mut Worksheet, header: [&str; 3], rows: &[(&str, f64, &str)]) {
        for (col, text) in (0..).zip(header) {
            sheet.write_string(0, col, text).unwrap();
        }
        for (row, (label, value, unit)) in (1..).zip(rows) {
            sheet.write_string(row, 0, *label).unwrap();
            sheet.write_number(row, 1, *value).unwrap();
            sheet.write_string(row, 2, *unit).unwrap();
        }
    }

    /// A table of three months whose two columns read the drivers' cells (`#`
    /// in `sales` is the row's own number)
    fn months(
        sheet: &mut Worksheet,
        header: [&str; 3],
        volume: &str,
        sales: &str,
        results: (f64, f64),
    ) {
        for (col, text) in (0..).zip(header) {
            sheet.write_string(0, col, text).unwrap();
        }
        for row in 1..=3 {
            sheet.write_number(row, 0, f64::from(row)).unwrap();
            let v = Formula::new(volume).set_result(results.0.to_string());
            sheet.write_formula(row, 1, v).unwrap();
            let s = Formula::new(sales.replace('#', &(row + 1).to_string()))
                .set_result(results.1.to_string());
            sheet.write_formula(row, 2, s).unwrap();
        }
    }

    fn formula(model: &ParsedModel, table: &str, column: &str) -> String {
        model.tables[table].row_formulas[column].clone()
    }

    /// A French workbook: `Hypothèse`, `Valeur`, `Unité` over the drivers,
    /// read cell by cell by the months
    #[test]
    fn a_french_drivers_sheet_is_a_sheet_of_scalars() {
        let mut book = Workbook::new();
        let hyp = book.add_worksheet().set_name("Hypothèses").unwrap();
        drivers(
            hyp,
            ["Hypothèse", "Valeur", "Unité"],
            &[
                ("Prix unitaire", 12.5, "€"),
                ("Volume mensuel", 400.0, "unités"),
            ],
        );
        let ventes = book.add_worksheet().set_name("Ventes").unwrap();
        months(
            ventes,
            ["Mois", "Volume", "Chiffre d'affaires"],
            "=Hypothèses!$B$3",
            "=B#*Hypothèses!$B$2",
            (400.0, 5000.0),
        );
        let (model, warnings) = import(book);

        let price = &model.scalars["hypothèses.prix_unitaire"];
        assert_eq!(price.value, Some(12.5));
        assert_eq!(
            model.scalars["hypothèses.volume_mensuel"].value,
            Some(400.0)
        );
        assert!(!model.tables.contains_key("hypothèses"));
        assert_eq!(
            formula(&model, "ventes", "volume"),
            "=hypothèses.volume_mensuel"
        );
        assert_eq!(
            formula(&model, "ventes", "chiffre_d_affaires"),
            "=volume * hypothèses.prix_unitaire"
        );
        // No formula came in as a value, and the unit's column, headed in
        // French, is kept with the units
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(price.metadata.unit.as_deref(), Some("€"));
        assert_eq!(
            model.scalars["hypothèses.volume_mensuel"]
                .metadata
                .unit
                .as_deref(),
            Some("unités")
        );
    }

    /// The same in Chinese: `项目`, `数值`, `单位`, the drivers `单价` and `月销量`
    #[test]
    fn a_chinese_drivers_sheet_is_a_sheet_of_scalars() {
        let mut book = Workbook::new();
        let assumptions = book.add_worksheet().set_name("假设").unwrap();
        drivers(
            assumptions,
            ["项目", "数值", "单位"],
            &[("单价", 12.5, "元"), ("月销量", 400.0, "件")],
        );
        let sales = book.add_worksheet().set_name("销售").unwrap();
        months(
            sales,
            ["月份", "销量", "收入"],
            "=假设!$B$3",
            "=B#*假设!$B$2",
            (400.0, 5000.0),
        );
        let (model, warnings) = import(book);

        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            model.scalars["假设.单价"].metadata.unit.as_deref(),
            Some("元")
        );
        assert_eq!(model.scalars["假设.单价"].value, Some(12.5));
        assert_eq!(model.scalars["假设.月销量"].value, Some(400.0));
        assert_eq!(formula(&model, "销售", "销量"), "=假设.月销量");
        assert_eq!(formula(&model, "销售", "收入"), "=销量 * 假设.单价");
    }

    /// Read as a range (a lookup, or a sum beside a cell read alone), or row
    /// by row beside a table's own rows, or by no other sheet, a sheet of labels and numbers headed `Prix`
    /// stays a table, as it was
    #[test]
    fn a_sheet_read_as_a_range_beside_its_rows_or_not_at_all_stays_a_table() {
        let cases: [(&str, &str, f64); 5] = [
            ("=VLOOKUP(\"b\", Tarifs!$A$2:$B$4, 2, FALSE)", "=A#", 2.0),
            // A range wins over a cell read alone
            ("=Tarifs!$B$3 + SUM(Tarifs!B2:B4)", "=A#", 8.0),
            ("=Tarifs!B#", "=A#", 1.0),
            ("=1", "=A#", 1.0),
            // Its own cells, and another column of it, say nothing
            ("=Tarifs!$A$2", "=A#", 0.0),
        ];
        for (read, other, result) in cases {
            let mut book = Workbook::new();
            let tarifs = book.add_worksheet().set_name("Tarifs").unwrap();
            drivers(
                tarifs,
                ["Article", "Prix", "Note"],
                &[("a", 1.0, ""), ("b", 2.0, ""), ("c", 3.0, "")],
            );
            let own = Formula::new("=$B$2*2").set_result("2");
            tarifs.write_formula(1, 3, own).unwrap();
            let lignes = book.add_worksheet().set_name("Lignes").unwrap();
            months(lignes, ["n", "lu", "autre"], read, other, (result, 0.0));
            let (model, _) = import(book);
            assert!(model.tables.contains_key("tarifs"), "{read}");
            assert!(model.scalars.is_empty(), "{read}");
            assert_eq!(
                model.tables["tarifs"].columns["Prix"].values,
                ColumnValue::Number(vec![1.0, 2.0, 3.0])
            );
        }
    }

    /// A budget as people write it (roadmap E-IMPORT-LABEL-VALUE): `Item`,
    /// `Amount`, five amounts, a blank row, then three formulas.
    fn budget(sheet: &mut Worksheet, labels: [&str; 8], formulas: [&str; 3]) {
        sheet.write_string(0, 0, "Item").unwrap();
        sheet.write_string(0, 1, "Amount").unwrap();
        let amounts = [3000.0, -1200.0, -400.0, -150.0, 0.2];
        for (row, (label, amount)) in (1..).zip(labels.iter().zip(amounts)) {
            sheet.write_string(row, 0, *label).unwrap();
            sheet.write_number(row, 1, amount).unwrap();
        }
        for (row, (label, formula)) in (7..).zip(labels[5..].iter().zip(formulas)) {
            sheet.write_string(row, 0, *label).unwrap();
            sheet.write_formula(row, 1, formula).unwrap();
        }
    }

    const LABELS: [&str; 8] = [
        "Salary",
        "Rent",
        "Food",
        "Transport",
        "Savings rate",
        "Left over",
        "To save",
        "Spend",
    ];

    #[test]
    fn a_budget_of_labels_and_amounts_is_a_sheet_of_scalars() {
        let mut book = Workbook::new();
        let sheet = book.add_worksheet().set_name("Budget").unwrap();
        budget(sheet, LABELS, ["=SUM(B2:B5)", "=B8*B6", "=B8-B9"]);
        let (model, warnings) = import(book);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(model.tables.is_empty());
        let scalar = |path: &str| model.scalars[path].formula.clone();
        assert_eq!(model.scalars["budget.savings_rate"].value, Some(0.2));
        assert_eq!(
            scalar("budget.left_over").as_deref(),
            Some("=SUM(budget.salary, budget.rent, budget.food, budget.transport)")
        );
        assert_eq!(
            scalar("budget.to_save").as_deref(),
            Some("=budget.left_over * budget.savings_rate")
        );
        assert_eq!(
            scalar("budget.spend").as_deref(),
            Some("=budget.left_over - budget.to_save")
        );
        // Calculated, the values Excel gives
        let calculated = crate::core::ArrayCalculator::new(model)
            .calculate_all()
            .unwrap_or_default();
        let value = |path: &str| calculated.scalars.get(path).and_then(|s| s.value);
        assert_eq!(value("budget.left_over"), Some(1250.0));
        assert_eq!(value("budget.to_save"), Some(250.0));
        assert_eq!(value("budget.spend"), Some(1000.0));
    }

    /// The same sheet whose formulas read their values as a table's row
    /// formulas could (the row's own, the row above), or whose labels
    /// repeat, stays a table; reading a cell fixed by `$`, or two rows, it
    /// is a sheet of scalars
    #[test]
    fn how_its_own_formulas_read_it_tells_a_budget_from_a_table() {
        let mut repeated = LABELS;
        repeated[1] = "Salary";
        for (labels, formulas, scalars) in [
            (LABELS, ["=1", "=B8*2", "=B10"], false),
            (repeated, ["=SUM(B2:B5)", "=B8*B6", "=B8-B9"], false),
            (LABELS, ["=1", "=$B$2", "=B8"], true),
            (LABELS, ["=1", "=B8", "=B9+B8"], true),
            (LABELS, ["=1", "='Budget'!$B$2", "=B8"], true),
            (LABELS, ["=1", "=Other!$B$2", "=B8"], false),
        ] {
            let mut book = Workbook::new();
            let sheet = book.add_worksheet().set_name("Budget").unwrap();
            budget(sheet, labels, formulas);
            book.add_worksheet()
                .set_name("Other")
                .unwrap()
                .write_number(1, 1, 1.0)
                .unwrap();
            let (model, _) = import(book);
            assert_eq!(
                model.tables.contains_key("budget"),
                !scalars,
                "{formulas:?}"
            );
        }
    }

    /// A sum of the amounts as the last row is a scalar of the budget, not a
    /// table's total; a range over a heading with no amount is not listed,
    /// since Excel's `AVERAGE` leaves an empty cell out and Forge's list
    /// would not
    #[test]
    fn a_budgets_last_sum_is_kept_and_a_range_lists_only_numbers() {
        let mut book = Workbook::new();
        let sheet = book.add_worksheet().set_name("Budget").unwrap();
        let rows: [(&str, Option<f64>, Option<&str>); 7] = [
            ("Income", Some(3000.0), None),
            ("Expenses", None, None),
            ("Rent", Some(1200.0), None),
            ("Food", Some(400.0), None),
            ("Rent share", None, Some("=B4/B2")),
            ("Average", None, Some("=AVERAGE(B2:B5)")),
            ("Spent", None, Some("=SUM(B4:B5)")),
        ];
        sheet.write_string(0, 0, "Item").unwrap();
        sheet.write_string(0, 1, "Amount").unwrap();
        for (row, (label, amount, formula)) in (1..).zip(rows) {
            sheet.write_string(row, 0, label).unwrap();
            if let Some(amount) = amount {
                sheet.write_number(row, 1, amount).unwrap();
            }
            if let Some(formula) = formula {
                sheet.write_formula(row, 1, formula).unwrap();
            }
        }
        let (model, warnings) = import(book);
        assert!(model.tables.is_empty());
        assert_eq!(
            model.scalars["budget.spent"].formula.as_deref(),
            Some("=SUM(budget.rent, budget.food)")
        );
        assert_eq!(model.scalars["budget.average"].formula, None);
        assert_eq!(
            warnings,
            [
                "budget.average: imported as a value (a range over row 3, which does not hold a \
              number): =AVERAGE(B2:B5)"
            ]
        );
    }
}
