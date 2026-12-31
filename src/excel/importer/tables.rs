//! The Excel tables (Ctrl+T) of a workbook, which its formulas name:
//! `SalesTbl[revenue]` (F-IMPORT-STRUCTURED-REFERENCES).

use super::super::workbook_refs::{column_letter, ExcelTable};
use calamine::Xlsx;
use std::collections::HashMap;
use std::io::{Read, Seek};

/// The workbook's Excel tables, by name in lower case: the sheet each is on,
/// its headers with their letters, and the Excel rows of its data. A table the
/// workbook does not describe is left out.
pub(super) fn read<R: Read + Seek>(workbook: &mut Xlsx<R>) -> HashMap<String, ExcelTable> {
    let names: Vec<String> = workbook
        .load_tables()
        .map(|()| workbook.table_names().into_iter().cloned().collect())
        .unwrap_or_default();
    names
        .iter()
        .filter_map(|name| described(workbook, name))
        .collect()
}

/// One table, by its name in lower case, when the workbook describes it
fn described<R: Read + Seek>(workbook: &mut Xlsx<R>, name: &str) -> Option<(String, ExcelTable)> {
    workbook.table_by_name(name).ok().and_then(|table| {
        let data = table.data();
        data.start()
            .zip(data.end())
            .map(|((top, left), (bottom, _))| {
                let columns = table
                    .columns()
                    .iter()
                    .enumerate()
                    .map(|(i, header)| (header.clone(), column_letter(left as usize + i)))
                    .collect();
                (
                    name.to_lowercase(),
                    ExcelTable {
                        sheet: table.sheet_name().to_string(),
                        columns,
                        rows: (top + 1, bottom + 1),
                    },
                )
            })
    })
}

#[cfg(test)]
mod tests {
    //! A workbook with an Excel table, as `forge import` reads it. The sheet
    //! Sales holds `SalesTbl` (A1:D4): units 10, 20 and 5 at prices 2.5, 3 and
    //! 4, revenue = units * price, so 25, 60 and 20, and 105 in all (by hand).

    use crate::cli::{calculate_core, import_core};
    use rust_xlsxwriter::{Formula, Table, Workbook};
    use std::path::Path;

    /// The workbook, with `extra` written on the Summary sheet as
    /// (row, name, formula), and `revenue` the formula of the table's column
    /// for rows 2 to 4 (`{r}` is the row)
    fn workbook(dir: &Path, revenue: &str, extra: &[(u32, &str, &str)]) -> std::path::PathBuf {
        let path = dir.join("sales.xlsx");
        let mut workbook = Workbook::new();
        let sales = workbook.add_worksheet().set_name("Sales").unwrap();
        for (col, header) in ["region", "units", "price", "revenue"].iter().enumerate() {
            sales
                .write_string(0, u16::try_from(col).unwrap(), *header)
                .unwrap();
        }
        for (i, (region, units, price)) in [("N", 10.0, 2.5), ("S", 20.0, 3.0), ("E", 5.0, 4.0)]
            .iter()
            .enumerate()
        {
            let row = u32::try_from(i).unwrap() + 1;
            sales.write_string(row, 0, *region).unwrap();
            sales.write_number(row, 1, *units).unwrap();
            sales.write_number(row, 2, *price).unwrap();
            let formula = revenue.replace("{r}", &(row + 1).to_string());
            sales.write_formula(row, 3, Formula::new(formula)).unwrap();
        }
        sales
            .add_table(
                0,
                0,
                3,
                3,
                &Table::new().set_name("SalesTbl").set_autofilter(false),
            )
            .unwrap();
        let summary = workbook.add_worksheet().set_name("Summary").unwrap();
        summary.write_string(0, 0, "Name").unwrap();
        summary.write_string(0, 1, "Value").unwrap();
        for (row, name, formula) in extra {
            summary.write_string(*row, 0, *name).unwrap();
            summary
                .write_formula(*row, 1, Formula::new(*formula))
                .unwrap();
        }
        workbook.save(&path).unwrap();
        path
    }

    fn imported(xlsx: &Path) -> (std::path::PathBuf, Vec<String>) {
        let out = xlsx.with_extension("yaml");
        let result = import_core(xlsx, &out, false, false).unwrap();
        (out, result.warnings)
    }

    fn text(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    /// The Summary sheet above imports with `=SUM(sales.revenue)`, and changing
    /// a unit count changes the total: 105 by hand, and 107.5 with 11 units in
    /// the first row (11 * 2.5 = 27.5, 2.5 more).
    #[test]
    fn a_structured_reference_to_a_column_is_that_column() {
        let dir = tempfile::tempdir().unwrap();
        let xlsx = workbook(
            dir.path(),
            "B{r}*C{r}",
            &[
                (1, "total", "SUM(SalesTbl[revenue])"),
                (2, "units_data", "SUM(SalesTbl[[#Data],[units]])"),
            ],
        );
        let (yaml, warnings) = imported(&xlsx);
        assert_eq!(warnings, Vec::<String>::new());
        let model = text(&yaml);
        assert!(model.contains("formula: =SUM(sales.revenue)"), "{model}");
        assert!(model.contains("formula: =SUM(sales.units)"), "{model}");
        let total = |model: &str| {
            let path = dir.path().join("m.yaml");
            std::fs::write(&path, model).unwrap();
            let result = calculate_core(&path, true, None).unwrap();
            result.scalars["summary.total"].unwrap()
        };
        assert!((total(&model) - 105.0).abs() < 1e-9);
        let changed = model.replacen("  - 10\n", "  - 11\n", 1);
        assert_ne!(changed, model);
        assert!((total(&changed) - 107.5).abs() < 1e-9);
    }

    /// A table's own row, in either spelling, is the cell beside the formula:
    /// the revenue column reads `=units * price`.
    #[test]
    fn a_structured_reference_to_the_own_row_is_the_cell_beside() {
        for formula in [
            "SalesTbl[[#This Row],[units]]*SalesTbl[[#This Row],[price]]",
            "SalesTbl[@units]*SalesTbl[@price]",
        ] {
            let dir = tempfile::tempdir().unwrap();
            let xlsx = workbook(dir.path(), formula, &[]);
            let (yaml, warnings) = imported(&xlsx);
            assert_eq!(warnings, Vec::<String>::new(), "{formula}");
            let model = text(&yaml);
            assert!(
                model.contains("revenue: =units * price"),
                "{formula}: {model}"
            );
        }
    }

    /// A whole column of the table's sheet is the column's data where the
    /// function leaves out the header's text; `COUNTA` counts the header, so
    /// it stays a value, with its warning.
    #[test]
    fn a_whole_column_of_a_table_sheet_is_the_column() {
        let dir = tempfile::tempdir().unwrap();
        let xlsx = workbook(
            dir.path(),
            "B{r}*C{r}",
            &[
                (1, "all_units", "SUM(Sales!B:B)"),
                (2, "regions", "COUNTA(Sales!A:A)"),
            ],
        );
        let (yaml, warnings) = imported(&xlsx);
        let model = text(&yaml);
        assert!(model.contains("formula: =SUM(sales.units)"), "{model}");
        assert!(!model.contains("COUNTA"), "{model}");
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("summary.regions"), "{warnings:?}");
    }

    /// A table the workbook does not describe is left out: a file that is not
    /// a workbook has none.
    #[test]
    fn a_workbook_with_no_table_has_none() {
        let dir = tempfile::tempdir().unwrap();
        let xlsx = dir.path().join("plain.xlsx");
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet().set_name("orders").unwrap();
        sheet.write_string(0, 0, "amount").unwrap();
        sheet.write_number(1, 0, 10.0).unwrap();
        workbook.save(&xlsx).unwrap();
        let (yaml, warnings) = imported(&xlsx);
        assert_eq!(warnings, Vec::<String>::new());
        assert!(text(&yaml).contains("amount"));
    }

    /// What a blind case expects of an imported formula (ADR-090): the Forge
    /// formula and its figure, or that it stays a value with a warning.
    enum Is {
        Formula(&'static str, f64),
        Value,
    }

    /// The agent's cases on its base workbook (`blind_import.md`: a fresh
    /// Opus agent, given the item and `forge import --help` only): the
    /// Excel formula in `Summary!B`, and what it must import as. The figures
    /// are its hand figures: revenue 25, 60, 20 (105; average 35; minimum 20;
    /// maximum 60; product 30,000; median 25), units 10, 20, 5, prices
    /// 2.5, 3, 4.
    const BASE_CASES: [(&str, &str, Is); 33] = [
        (
            "c1",
            "SUM(SalesTbl[revenue])",
            Is::Formula("=SUM(sales.revenue)", 105.0),
        ),
        (
            "c2_avg",
            "AVERAGE(SalesTbl[revenue])",
            Is::Formula("=AVERAGE(sales.revenue)", 35.0),
        ),
        (
            "c2_low",
            "MIN(SalesTbl[revenue])",
            Is::Formula("=MIN(sales.revenue)", 20.0),
        ),
        (
            "c2_high",
            "MAX(SalesTbl[revenue])",
            Is::Formula("=MAX(sales.revenue)", 60.0),
        ),
        (
            "c3_n",
            "COUNT(SalesTbl[revenue])",
            Is::Formula("=COUNT(sales.revenue)", 3.0),
        ),
        (
            "c3_prod",
            "PRODUCT(SalesTbl[revenue])",
            Is::Formula("=PRODUCT(sales.revenue)", 30_000.0),
        ),
        (
            "c3_mid",
            "MEDIAN(SalesTbl[revenue])",
            Is::Formula("=MEDIAN(sales.revenue)", 25.0),
        ),
        (
            "c4_num",
            "COUNT(SalesTbl[region])",
            Is::Formula("=COUNT(sales.region)", 0.0),
        ),
        (
            "c4_all",
            "COUNTA(SalesTbl[region])",
            Is::Formula("=COUNTA(sales.region)", 3.0),
        ),
        (
            "c7",
            "SUM(SalesTbl[[#Data],[revenue]])",
            Is::Formula("=SUM(sales.revenue)", 105.0),
        ),
        (
            "c8",
            "SUM(salestbl[REVENUE])",
            Is::Formula("=SUM(sales.revenue)", 105.0),
        ),
        ("c11", "SalesTbl[[#Headers],[revenue]]", Is::Value),
        (
            "c13_counta",
            "COUNTA(SalesTbl[[#All],[revenue]])",
            Is::Value,
        ),
        ("c13_rows", "ROWS(SalesTbl[[#All],[revenue]])", Is::Value),
        ("c18", "SUM(OtherTbl[revenue])", Is::Value),
        (
            "c20",
            "SUM(Sales!D:D)",
            Is::Formula("=SUM(sales.revenue)", 105.0),
        ),
        (
            "c21_max",
            "MAX(Sales!D:D)",
            Is::Formula("=MAX(sales.revenue)", 60.0),
        ),
        (
            "c21_min",
            "MIN(Sales!D:D)",
            Is::Formula("=MIN(sales.revenue)", 20.0),
        ),
        (
            "c21_avg",
            "AVERAGE(Sales!D:D)",
            Is::Formula("=AVERAGE(sales.revenue)", 35.0),
        ),
        (
            "c21_n",
            "COUNT(Sales!D:D)",
            Is::Formula("=COUNT(sales.revenue)", 3.0),
        ),
        (
            "c22",
            "SUM(Sales!$D:$D)",
            Is::Formula("=SUM(sales.revenue)", 105.0),
        ),
        ("c23_counta", "COUNTA(Sales!A:A)", Is::Value),
        ("c23_blank", "COUNTBLANK(Sales!D:D)", Is::Value),
        ("c23_rows", "ROWS(Sales!D:D)", Is::Value),
        ("c24_match", "MATCH(60,Sales!D:D,0)", Is::Value),
        ("c24_index", "INDEX(Sales!D:D,2)", Is::Value),
        ("c25", "COUNTIF(Sales!A:A,\"region\")", Is::Value),
        (
            "c29",
            "SUM(SalesTbl[revenue])+10",
            Is::Formula("=SUM(sales.revenue) + 10", 115.0),
        ),
        (
            "c30_check",
            "SUMPRODUCT(SalesTbl[units],SalesTbl[price])",
            Is::Formula("=SUMPRODUCT(sales.units, sales.price)", 105.0),
        ),
        (
            "c30_ratio",
            "ROUND(AVERAGE(SalesTbl[revenue])/MAX(SalesTbl[units]),2)",
            Is::Formula("=ROUND(AVERAGE(sales.revenue) / MAX(sales.units), 2)", 1.75),
        ),
        ("c31_this", "SalesTbl[@revenue]", Is::Value),
        ("c31_col", "SalesTbl[revenue]", Is::Value),
        ("c31_product", "SalesTbl[units]*SalesTbl[price]", Is::Value),
    ];

    /// The agent's row form for the revenue column (its case 5)
    const THIS_ROW: &str = "SalesTbl[[#This Row],[units]]*SalesTbl[[#This Row],[price]]";

    #[test]
    fn the_agents_cases_on_its_base_workbook() {
        let dir = tempfile::tempdir().unwrap();
        let extra: Vec<(u32, &str, &str)> = BASE_CASES
            .iter()
            .enumerate()
            .map(|(i, (name, formula, _))| (u32::try_from(i).unwrap() + 1, *name, *formula))
            .collect();
        let xlsx = workbook(dir.path(), THIS_ROW, &extra);
        let (yaml, warnings) = imported(&xlsx);
        let model = crate::parser::parse_model(&yaml).unwrap();
        let calculated = calculate_core(&yaml, true, None).unwrap();
        // Case 5: the revenue column is the row formula, with no warning
        assert_eq!(
            model.tables["sales"]
                .row_formulas
                .get("revenue")
                .map(String::as_str),
            Some("=units * price")
        );
        for (name, formula, expected) in &BASE_CASES {
            let key = format!("summary.{name}");
            let got = model.scalars.get(&key).and_then(|v| v.formula.clone());
            let warned = warnings.iter().any(|w| w.starts_with(&format!("{key}:")));
            match expected {
                Is::Formula(want, figure) => {
                    assert_eq!(got.as_deref(), Some(*want), "{name}: {formula}");
                    assert!(!warned, "{name}: {warnings:?}");
                    let value = calculated.scalars[&key].unwrap();
                    assert!(
                        (value - figure).abs() < 1e-9,
                        "{name}: {value} against {figure}"
                    );
                },
                Is::Value => {
                    assert_eq!(got, None, "{name}: {formula} became {got:?}");
                    assert!(warned, "{name}: {formula} has no warning in {warnings:?}");
                },
            }
        }
    }

    /// A `Sales` sheet like the agent's base workbook, shaped by `layout`: the
    /// table's name, its headers, the row it starts on (0-based) and whether
    /// it has a totals row; `revenue` is the formula of each data row.
    struct Layout {
        table: &'static str,
        headers: [&'static str; 4],
        top: u32,
        totals: bool,
        revenue: &'static str,
    }

    const BASE: Layout = Layout {
        table: "SalesTbl",
        headers: ["region", "units", "price", "revenue"],
        top: 0,
        totals: false,
        revenue: THIS_ROW,
    };

    /// The workbook of `layout`, written by `more` too (to the workbook), with
    /// the Summary rows `(name, formula)` from row 2
    fn variant(
        dir: &Path,
        layout: &Layout,
        summary: &[(&str, &str)],
        more: &dyn Fn(&mut Workbook),
    ) -> std::path::PathBuf {
        let path = dir.join("variant.xlsx");
        let mut workbook = Workbook::new();
        let sales = workbook.add_worksheet().set_name("Sales").unwrap();
        let top = layout.top;
        for (col, header) in layout.headers.iter().enumerate() {
            sales
                .write_string(top, u16::try_from(col).unwrap(), *header)
                .unwrap();
        }
        for (i, (region, units, price)) in [
            ("North", 10.0, 2.5),
            ("South", 20.0, 3.0),
            ("East", 5.0, 4.0),
        ]
        .iter()
        .enumerate()
        {
            let row = top + u32::try_from(i).unwrap() + 1;
            sales.write_string(row, 0, *region).unwrap();
            sales.write_number(row, 1, *units).unwrap();
            sales.write_number(row, 2, *price).unwrap();
            let formula = layout.revenue.replace("{r}", &(row + 1).to_string());
            let cached = (units * price).to_string();
            sales
                .write_formula(row, 3, Formula::new(formula).set_result(cached))
                .unwrap();
        }
        let last = top + 3 + u32::from(layout.totals);
        if layout.totals {
            sales.write_string(last, 0, "Total").unwrap();
            sales
                .write_formula(
                    last,
                    3,
                    Formula::new("SUBTOTAL(109,[revenue])").set_result("105"),
                )
                .unwrap();
        }
        let table = Table::new()
            .set_name(layout.table)
            .set_autofilter(false)
            .set_total_row(layout.totals);
        sales.add_table(top, 0, last, 3, &table).unwrap();
        more(&mut workbook);
        let summary_sheet = workbook.add_worksheet().set_name("Summary").unwrap();
        summary_sheet.write_string(0, 0, "Name").unwrap();
        summary_sheet.write_string(0, 1, "Value").unwrap();
        for (i, (name, formula)) in summary.iter().enumerate() {
            let row = u32::try_from(i).unwrap() + 1;
            summary_sheet.write_string(row, 0, *name).unwrap();
            summary_sheet
                .write_formula(row, 1, Formula::new(*formula))
                .unwrap();
        }
        workbook.save(&path).unwrap();
        path
    }

    /// What a Summary scalar imported as: its formula, or `None` for a value
    fn formula_of(yaml: &Path, name: &str) -> Option<String> {
        let model = crate::parser::parse_model(yaml).unwrap();
        model.scalars[&format!("summary.{name}")].formula.clone()
    }

    /// Cases 9 and 10: the reference names the column the header becomes
    /// (`Revenue` is `revenue`, `unit price` is `unit_price`), 105 and 3.1666.
    #[test]
    fn a_header_in_capitals_or_with_a_space_is_the_column_the_import_names() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout {
            headers: ["region", "units", "unit price", "Revenue"],
            revenue: "SalesTbl[[#This Row],[units]]*SalesTbl[[#This Row],[unit price]]",
            ..BASE
        };
        let xlsx = variant(
            dir.path(),
            &layout,
            &[
                ("total", "SUM(SalesTbl[revenue])"),
                ("avg", "AVERAGE(SalesTbl[unit price])"),
            ],
            &|_| {},
        );
        let (yaml, warnings) = imported(&xlsx);
        assert_eq!(warnings, Vec::<String>::new());
        let model = crate::parser::parse_model(&yaml).unwrap();
        let table = &model.tables["sales"];
        let columns: Vec<&String> = table
            .columns
            .keys()
            .chain(table.row_formulas.keys())
            .collect();
        let revenue = columns
            .iter()
            .find(|c| c.to_lowercase() == "revenue")
            .unwrap();
        let price = columns
            .iter()
            .find(|c| c.to_lowercase().contains("price"))
            .unwrap();
        assert_eq!(
            formula_of(&yaml, "total"),
            Some(format!("=SUM(sales.{revenue})"))
        );
        assert_eq!(
            formula_of(&yaml, "avg"),
            Some(format!("=AVERAGE(sales.{price})"))
        );
        let calculated = calculate_core(&yaml, true, None).unwrap();
        assert!((calculated.scalars["summary.total"].unwrap() - 105.0).abs() < 1e-9);
        assert!((calculated.scalars["summary.avg"].unwrap() - 19.0 / 6.0).abs() < 1e-9);
    }

    /// The agent's rule for every case: the import never gives a formula whose
    /// figure differs from Excel's. The scalar `name` is a formula that
    /// calculates to `figure`, or a value with its warning.
    fn never_wrong(yaml: &Path, warnings: &[String], name: &str, figure: f64) {
        if let Some(formula) = formula_of(yaml, name) {
            let calculated = calculate_core(yaml, true, None).unwrap();
            let got = calculated.scalars[&format!("summary.{name}")].unwrap();
            assert!(
                (got - figure).abs() < 1e-9,
                "{name}: {formula} is {got}, Excel's is {figure}"
            );
        } else {
            let key = format!("summary.{name}:");
            assert!(
                warnings.iter().any(|w| w.starts_with(&key)),
                "{name}: {warnings:?}"
            );
        }
    }

    /// Case 14: a table with a totals row. `Table[col]` is the data rows (105,
    /// not 210); the agent expected `=SUM(sales.revenue)` with the totals row
    /// out of the table (its question 4). The importer reads the totals row of
    /// an Excel table as a row of the table, so the column is not the data rows
    /// and the formula stays a value with its warning: a figure of 210 would be
    /// wrong, and none is given. `[#Totals]` stays a value (case 15).
    #[test]
    fn a_totals_row_is_not_in_the_column() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout {
            totals: true,
            ..BASE
        };
        let xlsx = variant(
            dir.path(),
            &layout,
            &[
                ("total", "SUM(SalesTbl[revenue])"),
                ("totals", "SalesTbl[[#Totals],[revenue]]"),
                ("whole", "SUM(Sales!D:D)"),
            ],
            &|_| {},
        );
        let (yaml, warnings) = imported(&xlsx);
        never_wrong(&yaml, &warnings, "total", 105.0);
        assert_eq!(formula_of(&yaml, "totals"), None);
        assert!(
            warnings.iter().any(|w| w.starts_with("summary.totals:")),
            "{warnings:?}"
        );
        // D:D is the data and the totals row: 210 in Excel
        never_wrong(&yaml, &warnings, "whole", 210.0);
    }

    /// Case 17: the table is named `Orders`, on the sheet `Sales`: the column
    /// is `sales.revenue`, not `orders.revenue`.
    #[test]
    fn a_table_named_other_than_its_sheet_is_its_sheets_table() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout {
            table: "Orders",
            revenue: "B{r}*C{r}",
            ..BASE
        };
        let xlsx = variant(
            dir.path(),
            &layout,
            &[("total", "SUM(Orders[revenue])")],
            &|_| {},
        );
        let (yaml, _) = imported(&xlsx);
        assert_eq!(
            formula_of(&yaml, "total").as_deref(),
            Some("=SUM(sales.revenue)")
        );
    }

    /// Case 26: a cell below the table that is not the table's is in `D:D` for
    /// Excel (105 + 999 = 1104). The agent expected a value with a warning;
    /// the importer reads the cell as a row of the sheet's table, so
    /// `=SUM(sales.revenue)` is 1104 as well, and the rule that holds is that
    /// the figure is never different.
    #[test]
    fn a_whole_column_with_a_stray_cell_below_the_table_never_gives_another_figure() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout {
            revenue: "B{r}*C{r}",
            ..BASE
        };
        let xlsx = variant(
            dir.path(),
            &layout,
            &[("total", "SUM(Sales!D:D)")],
            &|workbook| {
                let sales = workbook.worksheet_from_name("Sales").unwrap();
                sales.write_number(9, 3, 999.0).unwrap();
            },
        );
        let (yaml, warnings) = imported(&xlsx);
        never_wrong(&yaml, &warnings, "total", 1104.0);
    }

    /// Case 27: a total of the column in a row formula of the table's sheet,
    /// 25 / 105, 60 / 105 and 20 / 105 by hand, which sum to 1.
    #[test]
    fn a_whole_column_in_a_row_formula_of_the_table_sheet() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout {
            revenue: "B{r}*C{r}",
            ..BASE
        };
        let xlsx = variant(
            dir.path(),
            &layout,
            &[
                ("check", "SUM(Sales!E2:E4)"),
                ("largest", "MAX(Sales!E2:E4)"),
                ("smallest", "MIN(Sales!E2:E4)"),
            ],
            &|workbook| {
                let sales = workbook.worksheet_from_name("Sales").unwrap();
                sales.write_string(0, 4, "share").unwrap();
                for row in 1..=3_u32 {
                    let formula = format!("D{0}/SUM(D:D)", row + 1);
                    sales.write_formula(row, 4, Formula::new(formula)).unwrap();
                }
            },
        );
        let (yaml, warnings) = imported(&xlsx);
        let model = crate::parser::parse_model(&yaml).unwrap();
        let share = model.tables["sales"].row_formulas.get("share");
        assert!(share.is_some(), "{warnings:?}\n{}", text(&yaml));
        let calculated = calculate_core(&yaml, true, None).unwrap();
        for (name, want) in [
            ("check", 1.0),
            ("largest", 60.0 / 105.0),
            ("smallest", 20.0 / 105.0),
        ] {
            let got = calculated.scalars[&format!("summary.{name}")].unwrap();
            assert!((got - want).abs() < 1e-9, "{name}: {got} against {want}");
        }
    }

    /// Cases 12 and 32: a reference wider than the data column that the
    /// function reads the same (`[#All]` and a header ignored by SUM), or wider
    /// in columns (44.5): the agent allowed the equivalent formula or the
    /// value with its warning (its question 3), never another figure.
    #[test]
    fn a_wider_reference_never_gives_another_figure() {
        let dir = tempfile::tempdir().unwrap();
        let xlsx = variant(
            dir.path(),
            &BASE,
            &[
                ("all", "SUM(SalesTbl[[#All],[revenue]])"),
                ("two", "SUM(SalesTbl[[units]:[price]])"),
            ],
            &|_| {},
        );
        let (yaml, warnings) = imported(&xlsx);
        never_wrong(&yaml, &warnings, "all", 105.0);
        never_wrong(&yaml, &warnings, "two", 44.5);
    }

    /// A reference that stays a value says why. Excel's COUNTA counts a
    /// header's text, so a whole column is not the table's data to it, and a
    /// table's header and total rows are not read: neither is a missing name.
    #[test]
    fn a_table_reference_kept_as_a_value_names_its_cause() {
        let dir = tempfile::tempdir().unwrap();
        let xlsx = variant(
            dir.path(),
            &BASE,
            &[
                ("counta", "COUNTA(Sales!A:A)"),
                ("all", "SUM(SalesTbl[#All])"),
                ("headers", "COUNTA(SalesTbl[[#Headers],[revenue]])"),
                ("totals", "SUM(SalesTbl[#Totals])"),
                ("looked", "COUNTBLANK(Sales!D:D)"),
                ("beyond", "SUM(Sales!Z:Z)"),
            ],
            &|_| {},
        );
        let (_, warnings) = imported(&xlsx);
        for (cell, reason) in [
            ("counta", "COUNTA of the whole column A:A counts its header too"),
            ("all", "a table's [#All], [#Headers] and [#Totals] are not read"),
            ("headers", "a table's [#All], [#Headers] and [#Totals] are not read"),
            ("totals", "a table's [#All], [#Headers] and [#Totals] are not read"),
            (
                "looked",
                "the whole column D:D is read only by SUM, AVERAGE, MIN, MAX, COUNT, PRODUCT and MEDIAN",
            ),
            ("beyond", "the whole column Z:Z holds more than a table's data"),
        ] {
            let want = format!("summary.{cell}: imported as a value ({reason}): ");
            assert!(
                warnings.iter().any(|w| w.starts_with(&want)),
                "{want}\n{warnings:#?}"
            );
        }
    }

    /// Case 16: two tables on two sheets in one formula, 105 - 70 = 35.
    #[test]
    fn two_tables_resolve_each_to_its_own_sheet() {
        let dir = tempfile::tempdir().unwrap();
        let xlsx = variant(
            dir.path(),
            &BASE,
            &[("profit", "SUM(SalesTbl[revenue])-SUM(CostsTbl[cost])")],
            &|workbook| {
                let costs = workbook.add_worksheet().set_name("Costs").unwrap();
                costs.write_string(0, 0, "item").unwrap();
                costs.write_string(0, 1, "cost").unwrap();
                for (row, (item, cost)) in [("rent", 40.0), ("wages", 30.0)].iter().enumerate() {
                    let row = u32::try_from(row).unwrap() + 1;
                    costs.write_string(row, 0, *item).unwrap();
                    costs.write_number(row, 1, *cost).unwrap();
                }
                let table = Table::new().set_name("CostsTbl").set_autofilter(false);
                costs.add_table(0, 0, 2, 1, &table).unwrap();
            },
        );
        let (yaml, warnings) = imported(&xlsx);
        assert_eq!(warnings, Vec::<String>::new());
        assert_eq!(
            formula_of(&yaml, "profit").as_deref(),
            Some("=SUM(sales.revenue) - SUM(costs.cost)")
        );
        let calculated = calculate_core(&yaml, true, None).unwrap();
        assert!((calculated.scalars["summary.profit"].unwrap() - 35.0).abs() < 1e-9);
    }

    /// Case 19: a table under a title, `SalesTbl` at A3:D6: the formula is
    /// 105, or a value with its warning, never a figure from the title row.
    #[test]
    fn a_table_under_a_title_never_gives_another_figure() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout {
            top: 2,
            revenue: "B{r}*C{r}",
            ..BASE
        };
        let xlsx = variant(
            dir.path(),
            &layout,
            &[("total", "SUM(SalesTbl[revenue])")],
            &|workbook| {
                let sales = workbook.worksheet_from_name("Sales").unwrap();
                sales.write_string(0, 0, "Sales 2026").unwrap();
            },
        );
        let (yaml, warnings) = imported(&xlsx);
        never_wrong(&yaml, &warnings, "total", 105.0);
    }

    /// A table that does not start in column A: its letters come from the
    /// table's own first column (`C` to `F`), as calamine gives it. The figure
    /// is 105, or a value with its warning, never another one.
    #[test]
    fn a_table_that_starts_in_another_column_never_gives_another_figure() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("offset.xlsx");
        let mut workbook = Workbook::new();
        let sales = workbook.add_worksheet().set_name("Sales").unwrap();
        for (col, header) in ["region", "units", "price", "revenue"].iter().enumerate() {
            sales
                .write_string(0, u16::try_from(col).unwrap() + 2, *header)
                .unwrap();
        }
        for (i, (region, units, price)) in [("N", 10.0, 2.5), ("S", 20.0, 3.0), ("E", 5.0, 4.0)]
            .iter()
            .enumerate()
        {
            let row = u32::try_from(i).unwrap() + 1;
            sales.write_string(row, 2, *region).unwrap();
            sales.write_number(row, 3, *units).unwrap();
            sales.write_number(row, 4, *price).unwrap();
            sales.write_number(row, 5, units * price).unwrap();
        }
        let table = Table::new().set_name("SalesTbl").set_autofilter(false);
        sales.add_table(0, 2, 3, 5, &table).unwrap();
        let summary = workbook.add_worksheet().set_name("Summary").unwrap();
        summary.write_string(0, 0, "Name").unwrap();
        summary.write_string(0, 1, "Value").unwrap();
        summary.write_string(1, 0, "total").unwrap();
        summary
            .write_formula(1, 1, Formula::new("SUM(SalesTbl[revenue])"))
            .unwrap();
        workbook.save(&path).unwrap();
        let (yaml, warnings) = imported(&path);
        never_wrong(&yaml, &warnings, "total", 105.0);
    }

    /// The same workbook read from its bytes, as Forge Studio's page does:
    /// the tables are read from a workbook in memory as from a file.
    #[test]
    fn a_workbook_read_from_its_bytes_has_its_tables_too() {
        let dir = tempfile::tempdir().unwrap();
        let xlsx = workbook(
            dir.path(),
            "B{r}*C{r}",
            &[(1, "total", "SUM(SalesTbl[revenue])")],
        );
        let (model, warnings) =
            crate::excel::ExcelImporter::from_bytes(std::fs::read(&xlsx).unwrap())
                .import_with_warnings()
                .unwrap();
        assert_eq!(warnings, Vec::<String>::new());
        assert_eq!(
            model.scalars["summary.total"].formula.as_deref(),
            Some("=SUM(sales.revenue)")
        );
    }

    /// A table of two columns, a label and an amount, looks like a sheet of
    /// scalars until something reads its second column as a range: the reads
    /// of `SalesTbl[amount]` (12 + 8 + 5 = 25 by hand) are what make it a
    /// table, so the importer must read them before it decides.
    #[test]
    fn a_structured_reference_makes_a_two_column_sheet_a_table() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("two.xlsx");
        let mut workbook = Workbook::new();
        let sales = workbook.add_worksheet().set_name("Sales").unwrap();
        sales.write_string(0, 0, "item").unwrap();
        sales.write_string(0, 1, "amount").unwrap();
        for (i, (item, amount)) in [("rent", 12.0), ("wages", 8.0), ("tax", 5.0)]
            .iter()
            .enumerate()
        {
            let row = u32::try_from(i).unwrap() + 1;
            sales.write_string(row, 0, *item).unwrap();
            sales.write_number(row, 1, *amount).unwrap();
        }
        let table = Table::new().set_name("SalesTbl").set_autofilter(false);
        sales.add_table(0, 0, 3, 1, &table).unwrap();
        let summary = workbook.add_worksheet().set_name("Summary").unwrap();
        summary.write_string(0, 0, "Name").unwrap();
        summary.write_string(0, 1, "Value").unwrap();
        summary.write_string(1, 0, "total").unwrap();
        summary
            .write_formula(1, 1, Formula::new("SUM(SalesTbl[amount])"))
            .unwrap();
        // A cell of the same sheet read singly, which alone would make it a
        // sheet of scalars
        summary.write_string(2, 0, "first").unwrap();
        summary
            .write_formula(2, 1, Formula::new("Sales!B2"))
            .unwrap();
        workbook.save(&path).unwrap();
        let (yaml, _) = imported(&path);
        assert_eq!(
            formula_of(&yaml, "total").as_deref(),
            Some("=SUM(sales.amount)")
        );
        let calculated = calculate_core(&yaml, true, None).unwrap();
        assert!((calculated.scalars["summary.total"].unwrap() - 25.0).abs() < 1e-9);
    }
}
