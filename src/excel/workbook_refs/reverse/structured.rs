//! An Excel table's structured references (`SalesTbl[revenue]`) and a whole
//! column (`Sales!D:D`), written as the cells they stand for before the
//! formula is read, as the workbook's names are (`expand_names`): a table's
//! column is the range of its data rows, a table's own row the cell beside it.

use super::{read_quoted, ReverseRefs, SheetKind};

/// An Excel table object (Ctrl+T) of the workbook: the sheet it is on, and
/// where its data are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcelTable {
    /// The sheet's name
    pub sheet: String,
    /// Each column's header and its letter, left to right
    pub columns: Vec<(String, String)>,
    /// The Excel rows of the first and the last data row
    pub rows: (u32, u32),
}

/// Which part of a table a structured reference names
#[derive(Debug, PartialEq, Eq)]
enum Part {
    /// The column's data rows: `Table[col]` and `Table[[#Data],[col]]`
    Data,
    /// The cell of the formula's own row: `Table[[#This Row],[col]]` and
    /// `Table[@col]`
    ThisRow,
}

/// The functions that leave out the header's text, so that a whole column is
/// the column's data for them: `COUNTA` and the lookups read it.
const IGNORING_TEXT: [&str; 7] = ["SUM", "AVERAGE", "MIN", "MAX", "COUNT", "PRODUCT", "MEDIAN"];

/// The functions that take a column of a table whole, as an argument of their
/// own: a column anywhere else (`=Tbl[a]`, `=Tbl[a] * Tbl[b]`) is a range
/// where Forge reads a value, so it is left as written
const TAKING_A_COLUMN: [&str; 24] = [
    "SUM",
    "AVERAGE",
    "MIN",
    "MAX",
    "COUNT",
    "COUNTA",
    "PRODUCT",
    "MEDIAN",
    "SUMPRODUCT",
    "STDEV",
    "STDEV.S",
    "STDEV.P",
    "VAR",
    "VAR.S",
    "VAR.P",
    "LARGE",
    "SMALL",
    "COUNTIF",
    "SUMIF",
    "AVERAGEIF",
    "COUNTIFS",
    "SUMIFS",
    "AVERAGEIFS",
    "GEOMEAN",
];

/// What a bracket of a structured reference says: the part and the column's
/// header, or nothing for a form that is not read (`[#All]`, `[#Headers]`,
/// `[#Totals]`, a range of columns).
fn parse_part(inner: &str) -> Option<(Part, String)> {
    let plain = |text: &str| !text.contains(['[', ']', '#', '\'', ',', ':']);
    if let Some(column) = inner.strip_prefix('@') {
        return plain(column).then(|| (Part::ThisRow, column.trim().to_string()));
    }
    if plain(inner) {
        return Some((Part::Data, inner.trim().to_string()));
    }
    let bracketed = inner
        .strip_prefix('[')
        .and_then(|c| c.strip_suffix(']'))
        .filter(|column| plain(column));
    if let Some(column) = bracketed {
        return Some((Part::Data, column.trim().to_string()));
    }
    let (special, column) = inner.split_once("],[")?;
    let (special, column) = (
        special.strip_prefix('[')?,
        column.strip_suffix(']').unwrap_or(column),
    );
    let part = match special.to_lowercase().as_str() {
        "#data" => Part::Data,
        "#this row" => Part::ThisRow,
        _ => return None,
    };
    plain(column).then(|| (part, column.trim().to_string()))
}

/// A sheet's name as a formula writes it before `!`
fn quoted(sheet: &str) -> String {
    if sheet.chars().all(|c| c.is_alphanumeric() || c == '_') {
        sheet.to_string()
    } else {
        format!("'{}'", sheet.replace('\'', "''"))
    }
}

/// The function whose parentheses `written` ends inside, in capitals
fn enclosing_function(written: &str) -> Option<String> {
    // Text between double quotes holds no function (`"SUM("`)
    let mut in_text = false;
    let written: String = written
        .chars()
        .filter(|&c| {
            in_text ^= c == '"';
            !in_text && c != '"'
        })
        .collect();
    let mut depth = 0;
    for (at, c) in written.char_indices().rev() {
        match c {
            ')' => depth += 1,
            '(' if depth == 0 => {
                let name: String = written[..at]
                    .chars()
                    .rev()
                    .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '.'))
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                return Some(name.trim_start_matches("_xlfn.").to_uppercase());
            },
            '(' => depth -= 1,
            _ => {},
        }
    }
    None
}

/// The sheet a reference names just before its cells: `Sales!` or `'My Sheet'!`
/// at the end of `written`
fn sheet_before(written: &str) -> Option<String> {
    let before = written.strip_suffix('!')?;
    if before.ends_with('\'') {
        let chars: Vec<char> = before.chars().collect();
        return (0..chars.len())
            .filter(|&start| chars[start] == '\'')
            .find_map(|start| {
                let mut at = start;
                let name = read_quoted(&chars, &mut at, '\'');
                name.ok().filter(|_| at == chars.len())
            });
    }
    let name: String = before
        .chars()
        .rev()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    (!name.is_empty()).then_some(name)
}

impl ReverseRefs {
    /// `formula` with each structured reference and whole column it holds
    /// written as the cells it stands for, when it can be: `at` is the sheet
    /// of the formula and its Excel row, where it is a table's. What cannot be
    /// is left as it is, and the translator refuses it: the second answer is
    /// why the first such reference was left, where that is known, as the
    /// translator would only call its first word an unsupported name.
    pub(super) fn expand_columns(
        &self,
        formula: &str,
        at: Option<(&str, u32)>,
    ) -> (String, Option<String>) {
        let chars: Vec<char> = formula.chars().collect();
        let mut out = String::new();
        let mut why = None;
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == '"' {
                let start = i;
                let _ = read_quoted(&chars, &mut i, c);
                out.extend(&chars[start..i.min(chars.len())]);
                continue;
            }
            let word_start =
                !out.ends_with(|p: char| p.is_alphanumeric() || matches!(p, '_' | '.'));
            if c.is_alphabetic() || c == '_' || c == '$' {
                let start = i;
                while i < chars.len()
                    && (chars[i].is_alphanumeric() || matches!(chars[i], '_' | '.' | '$'))
                {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                if chars.get(i) == Some(&'[') && self.tables.contains_key(&word.to_lowercase()) {
                    if let Some((text, end)) = self.structured(&word, &chars, i, (&out, at)) {
                        out.push_str(&text);
                        i = end;
                        continue;
                    }
                    why = why.or_else(|| unread_part(&chars[i..]));
                }
                if word_start && chars.get(i) == Some(&':') {
                    match self.whole_column(&word, &chars, i, &out, at) {
                        Some(Ok((text, end))) => {
                            out.push_str(&text);
                            i = end;
                            continue;
                        },
                        Some(Err(reason)) => why = why.or(Some(reason)),
                        None => {},
                    }
                }
                out.push_str(&word);
                continue;
            }
            out.push(c);
            i += 1;
        }
        (out, why)
    }

    /// The cells of `Table[...]`, whose `[` is at `chars[open]`, and where it
    /// ends
    fn structured(
        &self,
        table: &str,
        chars: &[char],
        open: usize,
        (written, at): (&str, Option<(&str, u32)>),
    ) -> Option<(String, usize)> {
        let found = &self.tables[&table.to_lowercase()];
        let mut depth = 0;
        let mut end = open;
        for (offset, c) in chars[open..].iter().enumerate() {
            match c {
                '[' => depth += 1,
                ']' => depth -= 1,
                _ => {},
            }
            if depth == 0 {
                end = open + offset;
                break;
            }
        }
        if end == open {
            return None;
        }
        let inner: String = chars[open + 1..end].iter().collect();
        let (part, header) = parse_part(&inner)?;
        let letter = &found
            .columns
            .iter()
            .find(|(name, _)| name.trim().to_lowercase() == header.to_lowercase())?
            .1;
        let cells = match part {
            Part::Data => {
                let function = enclosing_function(written)?;
                if !TAKING_A_COLUMN.contains(&function.as_str()) {
                    return None;
                }
                format!(
                    "{}!{letter}{}:{letter}{}",
                    quoted(&found.sheet),
                    found.rows.0,
                    found.rows.1
                )
            },
            Part::ThisRow => {
                let (sheet, row) = at?;
                if sheet != found.sheet || !(found.rows.0..=found.rows.1).contains(&row) {
                    return None;
                }
                format!("{letter}{row}")
            },
        };
        Some((cells, end + 1))
    }

    /// `D:D`, whose second `:` is at `chars[colon]`, as the data rows of the
    /// table of the sheet it is on, where a function that leaves out the
    /// header's text reads it, and nothing is below the table; nothing for
    /// what is not a whole column, and the reason for one that is left
    fn whole_column(
        &self,
        first: &str,
        chars: &[char],
        colon: usize,
        written: &str,
        at: Option<(&str, u32)>,
    ) -> Option<Result<(String, usize), String>> {
        let a = first.trim_start_matches('$').to_string();
        let mut end = colon + 1;
        while end < chars.len() && (chars[end] == '$' || chars[end].is_ascii_alphabetic()) {
            end += 1;
        }
        let second: String = chars[colon + 1..end].iter().collect();
        let b = second.trim_start_matches('$').to_string();
        // A cell (`D:D2`) or a name that goes on is not a whole column
        if chars
            .get(end)
            .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '('))
        {
            return None;
        }
        let letters = |column: &str| {
            (1..=3).contains(&column.len()) && column.chars().all(|c| c.is_ascii_uppercase())
        };
        if !letters(&a) || !letters(&b) {
            return None;
        }
        let function = enclosing_function(written);
        match function.as_deref() {
            Some(function) if IGNORING_TEXT.contains(&function) => {},
            Some("COUNTA") => {
                return Some(Err(format!(
                    "COUNTA of the whole column {a}:{b} counts any header too"
                )));
            },
            _ => {
                return Some(Err(format!(
                    "the whole column {a}:{b} is read only by SUM, AVERAGE, MIN, MAX, COUNT, \
                     PRODUCT and MEDIAN"
                )));
            },
        }
        let data = self.column_data((&a, &b), written, at);
        Some(
            data.map(|cells| (cells, end))
                .ok_or_else(|| format!("the whole column {a}:{b} is not only a table's data")),
        )
    }

    /// The data rows of the table that the columns `a` to `b` of the sheet
    /// before them hold, where they hold nothing else
    fn column_data(
        &self,
        (a, b): (&str, &str),
        written: &str,
        at: Option<(&str, u32)>,
    ) -> Option<String> {
        let sheet = sheet_before(written).or_else(|| at.map(|(sheet, _)| sheet.to_string()))?;
        // A table object's headers are text, which these functions leave out,
        // and nothing is above it: on any other sheet the header can be a
        // number or a date, and a cell above the table is in the column too
        let covered = |letter: &str| {
            self.tables.values().any(|table| {
                table.sheet == sheet
                    && table.rows.0 == 2
                    && table.columns.iter().any(|(_, at)| at == letter)
            })
        };
        if !covered(a) || !covered(b) {
            return None;
        }
        let SheetKind::Table {
            rows, total: None, ..
        } = self.sheets.get(&sheet)?
        else {
            return None;
        };
        let (top, bottom) = rows.first().zip(rows.last())?;
        Some(format!("{a}{top}:{b}{bottom}"))
    }
}

/// Why a table's reference that starts `chars` (its `[` first) is not read,
/// where it names the header row or the total row
fn unread_part(chars: &[char]) -> Option<String> {
    let mut depth = 0;
    let inner: String = chars
        .iter()
        .take_while(|&&c| {
            depth += i32::from(c == '[') - i32::from(c == ']');
            depth > 0
        })
        .collect::<String>()
        .to_lowercase();
    ["#all", "#headers", "#totals"]
        .iter()
        .any(|part| inner.contains(part))
        .then(|| "a table's [#All], [#Headers] and [#Totals] are not read".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_part_named_inside_the_brackets_is_a_cause() {
        let part = |text: &str| unread_part(&text.chars().collect::<Vec<_>>());
        let cause = "a table's [#All], [#Headers] and [#Totals] are not read";
        assert_eq!(part("[[#All],[Price]]").as_deref(), Some(cause));
        assert_eq!(part("[#Totals]").as_deref(), Some(cause));
        assert_eq!(part("[Nope]&\"#All\""), None);
        assert_eq!(part("[[Nope]]&\"#Headers\""), None);
    }

    fn refs() -> ReverseRefs {
        let mut refs = ReverseRefs::default();
        refs.tables.insert(
            "salestbl".to_string(),
            ExcelTable {
                sheet: "Sales".to_string(),
                columns: [
                    ("region", "A"),
                    ("units", "B"),
                    ("price", "C"),
                    ("Revenue", "D"),
                ]
                .iter()
                .map(|(name, letter)| ((*name).to_string(), (*letter).to_string()))
                .collect(),
                rows: (2, 4),
            },
        );
        refs.sheets.insert(
            "Sales".to_string(),
            SheetKind::Table {
                name: "sales".to_string(),
                columns: std::collections::HashMap::new(),
                include: None,
                rows: vec![2, 3, 4],
                ends: std::collections::HashMap::new(),
                total: None,
                numbered: true,
            },
        );
        refs
    }

    fn expand(formula: &str, at: Option<(&str, u32)>) -> String {
        refs().expand_columns(formula, at).0
    }

    #[test]
    fn a_tables_column_is_the_range_of_its_data_rows() {
        for form in [
            "SalesTbl[revenue]",
            "SalesTbl[[#Data],[revenue]]",
            "salestbl[[revenue]]",
        ] {
            assert_eq!(
                expand(&format!("=SUM({form})"), None),
                "=SUM(Sales!D2:D4)",
                "{form}"
            );
        }
        assert_eq!(
            expand("=SalesTbl[units] * 2 + MAX(SalesTbl[ price ])", None),
            "=SalesTbl[units] * 2 + MAX(Sales!C2:C4)"
        );
    }

    #[test]
    fn a_tables_own_row_is_the_cell_beside_the_formula() {
        for form in ["SalesTbl[[#This Row],[units]]", "SalesTbl[@units]"] {
            assert_eq!(
                expand(&format!("={form} * 2"), Some(("Sales", 3))),
                "=B3 * 2",
                "{form}"
            );
        }
        // Outside the table's rows or its sheet, the row is no one's
        assert_eq!(
            expand("=SalesTbl[@units]", Some(("Sales", 7))),
            "=SalesTbl[@units]"
        );
        assert_eq!(
            expand("=SalesTbl[@units]", Some(("Summary", 3))),
            "=SalesTbl[@units]"
        );
        assert_eq!(expand("=SalesTbl[@units]", None), "=SalesTbl[@units]");
    }

    #[test]
    fn what_is_not_read_stays_as_written() {
        for formula in [
            "=SUM(SalesTbl[[#All],[revenue]])",
            "=SUM(SalesTbl[[#Headers],[revenue]])",
            "=SUM(SalesTbl[nothing])",
            "=SUM(SalesTbl[[units]:[price]])",
            "=SUM(SalesTbl[])",
            "=SUM(SalesTbl[[#Data],[revenue])",
            "=SUM(OtherTbl[revenue])",
            "=\"SalesTbl[revenue]\"",
        ] {
            assert_eq!(expand(formula, None), formula);
        }
    }

    #[test]
    fn a_whole_column_of_a_table_sheet_is_its_data_rows() {
        assert_eq!(expand("=SUM(Sales!D:D)", None), "=SUM(Sales!D2:D4)");
        assert_eq!(
            expand("=SUM(Sales!$D:$D) - 1", None),
            "=SUM(Sales!D2:D4) - 1"
        );
        assert_eq!(
            expand("=MAX(1, AVERAGE(D:D))", Some(("Sales", 2))),
            "=MAX(1, AVERAGE(D2:D4))"
        );
        assert_eq!(expand("=SUM('Sales'!B:B)", None), "=SUM('Sales'!B2:B4)");
    }

    #[test]
    fn a_whole_column_is_left_where_it_is_not_the_columns_data() {
        for (formula, sheet) in [
            // COUNTA reads the header too
            ("=COUNTA(Sales!A:A)", Some(("Sales", 2))),
            // Outside any function
            ("=Sales!D:D", None),
            // A sheet of scalars, an unknown one, or none to say
            ("=SUM(Summary!B:B)", None),
            ("=SUM(Nowhere!B:B)", None),
            ("=SUM(B:B)", None),
            // A cell, not a column
            ("=SUM(Sales!D:D2)", None),
        ] {
            assert_eq!(expand(formula, sheet), formula);
        }
    }

    #[test]
    fn a_form_that_is_not_one_is_read_as_none() {
        assert_eq!(parse_part("units"), Some((Part::Data, "units".to_string())));
        assert_eq!(
            parse_part("[units]"),
            Some((Part::Data, "units".to_string()))
        );
        assert_eq!(
            parse_part("@units"),
            Some((Part::ThisRow, "units".to_string()))
        );
        assert_eq!(
            parse_part("[#This Row],[units]"),
            Some((Part::ThisRow, "units".to_string()))
        );
        assert_eq!(
            parse_part("[#Data],[units]"),
            Some((Part::Data, "units".to_string()))
        );
        // Not a bracketed special, not a plain name, no column after it
        for inner in [
            "x],[y",
            "[#All],[units]",
            "[a,b]",
            "@a,b",
            "[units]:[price]",
        ] {
            assert_eq!(parse_part(inner), None, "{inner}");
        }
    }

    #[test]
    fn a_column_given_to_a_function_that_wants_a_value_is_left_as_written() {
        assert_eq!(
            expand("=ROUND(SalesTbl[revenue], 2)", None),
            "=ROUND(SalesTbl[revenue], 2)"
        );
        assert_eq!(expand("=SalesTbl[revenue]", None), "=SalesTbl[revenue]");
    }

    #[test]
    fn a_range_of_letters_that_is_not_a_whole_column_is_left_as_written() {
        for formula in [
            "=SUM(Sales!D:d)",
            "=SUM(Sales!D:5)",
            "=SUM(Sales!AAAA:AAAA)",
        ] {
            assert_eq!(expand(formula, None), formula);
        }
        // Letters that go on from a digit are no column: `2D:D` is not `D:D`
        assert_eq!(expand("=SUM(2D:D)", Some(("Sales", 2))), "=SUM(2D:D)");
        // A table with no data rows has no column to name
        let mut empty = refs();
        empty.sheets.insert(
            "Sales".to_string(),
            SheetKind::Table {
                name: "sales".to_string(),
                columns: std::collections::HashMap::new(),
                include: None,
                rows: Vec::new(),
                ends: std::collections::HashMap::new(),
                total: None,
                numbered: true,
            },
        );
        assert_eq!(
            empty.expand_columns("=SUM(Sales!D:D)", None).0,
            "=SUM(Sales!D:D)"
        );
    }

    #[test]
    fn a_whole_column_is_read_only_over_an_excel_table_headed_in_row_one() {
        // A sheet that is no Excel table: its header may be a number
        let mut plain = refs();
        plain.tables.clear();
        assert_eq!(
            plain.expand_columns("=SUM(Sales!D:D)", None).0,
            "=SUM(Sales!D:D)"
        );
        // A table under a title: a cell above it is in the column
        let mut lower = refs();
        lower.tables.get_mut("salestbl").unwrap().rows = (4, 6);
        assert_eq!(
            lower.expand_columns("=SUM(Sales!D:D)", None).0,
            "=SUM(Sales!D:D)"
        );
        // A column outside the table
        assert_eq!(expand("=SUM(Sales!E:E)", None), "=SUM(Sales!E:E)");
        // A range with one end outside the table, either end
        for formula in ["=SUM(Sales!D:E)", "=SUM(Sales!E:D)"] {
            assert_eq!(expand(formula, None), formula);
        }
    }

    #[test]
    fn text_with_a_bracket_or_a_function_in_it_is_no_function() {
        assert_eq!(
            expand("=LEN(\"SUM(\" & SalesTbl[region])", None),
            "=LEN(\"SUM(\" & SalesTbl[region])"
        );
        assert_eq!(
            enclosing_function("=1 + SUM(\"a(\", "),
            Some("SUM".to_string())
        );
        // Text that closes before the column: the function around it is SUM
        assert_eq!(
            expand("=SUM(IF(1, \"a\"), SalesTbl[revenue])", None),
            "=SUM(IF(1, \"a\"), Sales!D2:D4)"
        );
    }

    /// What only looks like a whole column is left with no reason of its own
    #[test]
    fn a_range_that_is_no_whole_column_gives_no_reason() {
        for formula in ["=SUM(Sales!D:d)", "=SUM(Sales!D:AAAA)", "=SUM(Sales!D:D2)"] {
            let got = refs().expand_columns(formula, None);
            assert_eq!(got, (formula.to_string(), None));
        }
    }

    #[test]
    fn a_header_is_matched_in_any_case_and_script() {
        let mut accented = refs();
        accented.tables.get_mut("salestbl").unwrap().columns[3].0 = "coût".to_string();
        assert_eq!(
            accented.expand_columns("=SUM(SalesTbl[COÛT])", None).0,
            "=SUM(Sales!D2:D4)"
        );
    }

    #[test]
    fn a_table_with_a_total_row_has_cells_below_its_data() {
        let mut with_total = refs();
        with_total.sheets.insert(
            "Sales".to_string(),
            SheetKind::Table {
                name: "sales".to_string(),
                columns: std::collections::HashMap::new(),
                include: None,
                rows: vec![2, 3, 4],
                ends: std::collections::HashMap::new(),
                total: Some((5, "total".to_string())),
                numbered: true,
            },
        );
        assert_eq!(
            with_total.expand_columns("=SUM(Sales!D:D)", None).0,
            "=SUM(Sales!D:D)"
        );
    }

    #[test]
    fn a_sheet_is_quoted_as_a_formula_writes_it() {
        assert_eq!(quoted("Sales"), "Sales");
        assert_eq!(quoted("Q1 sales"), "'Q1 sales'");
        assert_eq!(quoted("It's"), "'It''s'");
        assert_eq!(sheet_before("=SUM(Sales!"), Some("Sales".to_string()));
        assert_eq!(
            sheet_before("=SUM('Q1 sales'!"),
            Some("Q1 sales".to_string())
        );
        assert_eq!(sheet_before("=SUM("), None);
        assert_eq!(sheet_before("=SUM(!"), None);
        assert_eq!(sheet_before("=1+'a'+'b c'!"), Some("b c".to_string()));
        assert_eq!(sheet_before("=1+'a'+'b c"), None);
        assert_eq!(sheet_before("='It''s'!"), Some("It's".to_string()));
        assert_eq!(
            enclosing_function("=1 + SUM(2, MAX(3), "),
            Some("SUM".to_string())
        );
        assert_eq!(enclosing_function("=_xlfn.sum("), Some("SUM".to_string()));
        assert_eq!(enclosing_function("=1 + (2 + "), Some(String::new()));
        assert_eq!(enclosing_function("=1 + 2"), None);
    }
}
