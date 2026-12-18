//! How the functions that read their arguments each in its own way are
//! written for the workbook: `SWITCH` and `LET`, the criteria of `COUNTIF`
//! and its like, the conditions, `INDEX`, and `MATCH` and the lookups.

use super::forms::{as_text, call};
use super::kinds::{switch_results, Kind, Read, CRITERIA, READ_DATES};
use super::rewrite::Dates;
use crate::core::array_calculator::parser::Expr;
use crate::core::array_calculator::whole_column::is_whole_argument;

impl Dates<'_> {
    /// How a condition is written: a value that may be a date, or text that
    /// may hold one, as its day number, as Forge reads it; anything else as
    /// before, so text the formula makes is not taken for a number
    /// How `upper`, one of `READ_CONDITIONS` or `READ_DATES`, reads `arg`: a
    /// date as its day number, and a date typed in the formula as text to
    /// N and the IS functions, as in Excel (`N("2024-01-15")` is 0)
    pub(super) fn read_of(&self, upper: &str, arg: &Expr) -> Read {
        if READ_DATES.contains(&upper) && self.kind(arg) == Kind::Written {
            Read::Text
        } else {
            self.condition_read(arg)
        }
    }

    pub(super) fn condition_read(&self, arg: &Expr) -> Read {
        if self.kind(arg).may_be_read_as_a_date() || self.may_be_a_date(arg) {
            Read::Number
        } else {
            Read::Text
        }
    }

    /// The arguments of `SWITCH`: the value and the cases read alike, the
    /// results as the reader of the whole reads them.
    pub(super) fn write_switch(
        &mut self,
        args: &[Expr],
        read: Read,
        whole: bool,
    ) -> Result<Vec<Expr>, String> {
        let mut written = Vec::with_capacity(args.len());
        let results = switch_results(args.len());
        let compared: Vec<Kind> = (0..args.len())
            .filter(|i| !results.contains(i))
            .map(|i| self.kind(&args[i]))
            .collect();
        let compare = if compared.contains(&Kind::Mixed) {
            // Text with text; with a number Forge may find a date
            // equal to its day number
            if compared
                .iter()
                .all(|k| matches!(k, Kind::Mixed | Kind::Text | Kind::Written))
            {
                Read::Text
            } else {
                return Err("SWITCH compares text that may be a date with a number".to_string());
            }
        } else if compared.iter().any(|k| k.is_date()) {
            // A date is its day number beside a number, and equal to no
            // plain text, which holds no date, in Forge as in Excel
            if (0..args.len())
                .filter(|i| !results.contains(i))
                .all(|i| match self.kind(&args[i]) {
                    Kind::Text => self.is_plain_text(&args[i]),
                    k => k.is_date() || k == Kind::Number,
                })
            {
                Read::Number
            } else {
                return Err("SWITCH compares a date with values that are not dates".to_string());
            }
        } else {
            Read::Text
        };
        for (i, arg) in args.iter().enumerate() {
            let read = if results.contains(&i) { read } else { compare };
            written.push(self.write(arg, read, whole)?);
        }
        Ok(written)
    }

    /// `LET`: a name bound to a date is the day number, and where the body
    /// reads it as text it is written as text there.
    pub(super) fn write_let(
        &mut self,
        args: &[Expr],
        read: Read,
        whole: bool,
    ) -> Result<Vec<Expr>, String> {
        let mut written = Vec::with_capacity(args.len());
        // A name bound to a date is the day number; where the body
        // reads it as text it is written as text there
        let before = self.locals.len();
        let last = args.len().saturating_sub(1);
        for (i, arg) in args.iter().enumerate() {
            if i < last && i % 2 == 0 {
                written.push(arg.clone());
            } else if i < last {
                let value_kind = self.kind(arg);
                let read = if value_kind.is_date() {
                    Read::Number
                } else {
                    Read::Text
                };
                written.push(self.write(arg, read, whole)?);
                if let Expr::Reference(bound) = &args[i - 1] {
                    let kind = if value_kind.is_date() {
                        Kind::Date
                    } else {
                        value_kind
                    };
                    self.locals.push((Self::word(bound), kind));
                }
            } else {
                written.push(self.write(arg, read, whole)?);
            }
        }
        self.locals.truncate(before);
        Ok(written)
    }

    /// `SUMIF`, `COUNTIFS` and the rest that take a criterion for a range.
    pub(super) fn write_criteria(
        &mut self,
        upper: &str,
        args: &[Expr],
        whole: bool,
    ) -> Result<Vec<Expr>, String> {
        let whole_arg = |i: usize| whole || is_whole_argument(upper, args, i);
        let mut written = Vec::with_capacity(args.len());
        let first = CRITERIA
            .iter()
            .find(|(n, _)| *n == upper)
            .map_or(0, |(_, first)| *first);
        // SUMIF(range, criterion, to add up): the third is added up
        let added_up = if first == 0 { 2 } else { 0 };
        let has_values = !upper.starts_with("COUNT");
        for (i, arg) in args.iter().enumerate() {
            // Ranges are at first, first + 2, ...; a criterion follows each
            let is_criterion = i.checked_sub(first).is_some_and(|k| k % 2 == 1);
            let read = if is_criterion {
                let range = self.kind(&args[i - 1]);
                if range == Kind::Mixed
                    && !Self::plain_text(arg)
                    && !(self.undated_mixed(&args[i - 1]) && Self::compared_with_a_number(arg))
                {
                    return Err(format!(
                        "{upper}: the criterion is for text that may be a date, which Forge compares as a number"
                    ));
                }
                // Over dates or numbers, a criterion's date is its day
                // number: Excel would read `">=2026-02-01"` in the
                // language it runs in
                if matches!(range, Kind::Date | Kind::Number) {
                    if let Some(criterion) = self.criterion(arg, whole_arg(i))? {
                        written.push(criterion);
                        continue;
                    }
                }
                match (self.kind(arg), range) {
                    (Kind::Date, Kind::Date | Kind::Number) => Read::Number,
                    (Kind::Date, Kind::Unknown | Kind::Written) => {
                        return Err(format!(
                            "{upper}: a date is the criterion for values Forge cannot type"
                        ))
                    },
                    // Excel would read the text in the language it runs in
                    (Kind::Mixed, Kind::Date | Kind::Number | Kind::Unknown) => {
                        return Err(format!(
                            "{upper}: text that may be a date is the criterion for dates or numbers"
                        ))
                    },
                    // A date as the criterion for text is that text
                    _ => Read::Text,
                }
            } else if has_values && i == added_up {
                Read::Number
            } else {
                self.handed_on(arg)
            };
            written.push(self.write(arg, read, whole_arg(i))?);
        }
        Ok(written)
    }

    /// `INDEX`, with the date it gives written as text where the reader
    /// wants text.
    pub(super) fn write_index(
        &mut self,
        name: &str,
        upper: &str,
        args: &[Expr],
        read: Read,
        whole: bool,
        kind: Kind,
    ) -> Result<Expr, String> {
        let whole_arg = |i: usize| whole || is_whole_argument(upper, args, i);
        let mut written = Vec::with_capacity(args.len());
        for (i, arg) in args.iter().enumerate() {
            let read = if i == 0 {
                self.handed_on(arg)
            } else {
                Read::Number
            };
            written.push(self.write(arg, read, whole_arg(i))?);
        }
        let result = call(name, written);
        Ok(if kind == Kind::Date && read == Read::Text {
            as_text(&result)
        } else {
            result
        })
    }

    /// `MATCH`, `XMATCH` and `XLOOKUP`: the value is read as the array is.
    pub(super) fn write_match(
        &mut self,
        name: &str,
        upper: &str,
        args: &[Expr],
        read: Read,
        whole: bool,
        kind: Kind,
    ) -> Result<Expr, String> {
        let whole_arg = |i: usize| whole || is_whole_argument(upper, args, i);
        let mut written = Vec::with_capacity(args.len());
        let [value, array, ..] = args else {
            return Err(format!("{upper} needs a value and an array"));
        };
        let value_read = self.looked_up(value, array)?;
        written.push(self.write(value, value_read, whole_arg(0))?);
        let array_read = self.handed_on(array);
        written.push(self.write(array, array_read, whole_arg(1))?);
        if upper == "XLOOKUP" {
            let found = args.get(2).map_or(Kind::Unknown, |a| self.kind(a));
            if found.is_date() && kind != Kind::Date {
                return Err(
                    "XLOOKUP gives a date, or a value that is not a date when none is found"
                        .to_string(),
                );
            }
        }
        // What is found, and what is given when nothing is: dates as
        // day numbers if both are dates, otherwise as they are
        let rest = if kind == Kind::Date {
            Read::Number
        } else {
            Read::Text
        };
        for (i, arg) in args.iter().enumerate().skip(2) {
            written.push(self.write(arg, rest, whole_arg(i))?);
        }
        let result = call(name, written);
        Ok(
            if upper == "XLOOKUP" && kind == Kind::Date && read == Read::Text {
                as_text(&result)
            } else {
                result
            },
        )
    }
}

#[cfg(test)]
mod tests {
    //! The forms of `Dates` in the functions of this module, one formula at a
    //! time (ADR-054), exported from the same table `t` as `rewrite`'s tests.

    use crate::excel::workbook_refs::dates::Holds;
    use crate::excel::workbook_refs::{Context, WorkbookRefs};

    fn export(formula: &str, holds: Holds) -> Result<String, String> {
        let columns = ["d", "e", "v", "name", "m"].map(String::from).to_vec();
        let mut refs = WorkbookRefs::new([("t", columns, 4)], ["r.x"]);
        refs.add_column_types("t", [("v", false), ("name", true)]);
        refs.add_date_columns("t", ["d", "e"]);
        // m holds dates in some rows and other text in others
        refs.add_mixed_columns("t", ["m"]);
        let row = Context::Row { table: "t", row: 2 };
        refs.to_excel_as(formula, row, holds).map(|t| t.formula)
    }

    fn refused(formula: &str, holds: Holds) -> String {
        export(formula, holds).unwrap_err()
    }

    #[test]
    fn a_date_looked_up_or_looked_in_is_typed_or_refused() {
        let not_date = "a value that is not a date is looked up in a column of dates";
        assert_eq!(refused("=MATCH(name, d, 0)", Holds::Other), not_date);
        assert_eq!(refused("=XLOOKUP(name, d, v)", Holds::Other), not_date);
        assert_eq!(
            export("=MATCH(v, d, 0)", Holds::Other).unwrap(),
            "=MATCH(C2, $A$2:$A$5, 0)"
        );
        assert_eq!(
            refused("=XLOOKUP(d)", Holds::Other),
            "XLOOKUP needs a value and an array"
        );
        assert_eq!(
            export("=XLOOKUP(d, d, v, d)", Holds::Other).unwrap(),
            "=XLOOKUP(A2, $A$2:$A$5, $C$2:$C$5, TEXT(YEAR(A2) * 10000 + MONTH(A2) * 100 + \
             DAY(A2), \"0000-00-00\"))"
        );
    }

    #[test]
    fn switch_reads_its_cases_alike() {
        assert_eq!(
            export("=SWITCH(d, d, 1, 2)", Holds::Other).unwrap(),
            "=SWITCH(A2, A2, 1, 2)"
        );
        assert_eq!(
            export("=SWITCH(d, 1, 2, 3)", Holds::Other).unwrap(),
            "=SWITCH(A2, 1, 2, 3)"
        );
        assert_eq!(
            export("=SWITCH(d, \"2026-01-01\", 1, 2)", Holds::Other).unwrap(),
            "=SWITCH(A2, DATE(2026, 1, 1), 1, 2)"
        );
        assert_eq!(
            refused("=SWITCH(name, \"a\", 1, d, 2, 3)", Holds::Other),
            "SWITCH compares a date with values that are not dates"
        );
    }

    #[test]
    fn a_name_bound_to_a_date_is_its_day_number() {
        assert_eq!(
            export("=LET(x, d, x + 1)", Holds::Other).unwrap(),
            "=LET(_xlpm.x_, A2, _xlpm.x_ + 1)"
        );
    }

    /// The body of a `LET` is written as the reader of the whole reads it,
    /// not by what it holds: a date joined to text is Forge's text of the
    /// date (`2024-01-15a`), where `A2 & "a"` would be Excel's day number
    /// (`45306a`)
    /// The range of `SUMIF` and `SUMIFS` is handed on as it is, not read
    /// as numbers: a column of dates in some rows and text in others,
    /// matched against plain text, is written as its range, not refused
    #[test]
    fn a_criterion_range_is_written_as_it_holds() {
        assert_eq!(
            export("=SUMIF(m, \"x\", v)", Holds::Numbers).unwrap(),
            "=SUMIF($E$2:$E$5, \"x\", $C$2:$C$5)"
        );
        assert_eq!(
            export("=SUMIFS(v, m, \"x\")", Holds::Numbers).unwrap(),
            "=SUMIFS($C$2:$C$5, $E$2:$E$5, \"x\")"
        );
    }

    #[test]
    fn the_body_of_a_let_is_read_as_the_whole_is() {
        assert_eq!(
            export("=LET(x, 1, d) & \"a\"", Holds::Other).unwrap(),
            "=LET(_xlpm.x_, 1, TEXT(YEAR(A2) * 10000 + MONTH(A2) * 100 + DAY(A2), \"0000-00-00\")) & \"a\""
        );
    }

    #[test]
    fn a_criterion_with_a_date_is_written_as_the_day_number() {
        assert_eq!(
            export("=COUNTIF(d, \"2026-01-01\")", Holds::Other).unwrap(),
            "=COUNTIF($A$2:$A$5, DATE(2026, 1, 1))"
        );
        assert_eq!(
            export("=COUNTIFS(d, \">=\" & e)", Holds::Other).unwrap(),
            "=COUNTIFS($A$2:$A$5, \">=\" & B2)"
        );
        assert_eq!(
            export("=COUNTIF(d, name)", Holds::Other).unwrap(),
            "=COUNTIF($A$2:$A$5, D2)"
        );
    }

    #[test]
    fn a_criterion_is_read_by_what_its_range_holds() {
        assert_eq!(
            refused("=COUNTIF(m, e)", Holds::Other),
            "COUNTIF: the criterion is for text that may be a date, which Forge compares as a number"
        );
        assert_eq!(
            export("=COUNTIF(d, name & \"x\")", Holds::Other).unwrap(),
            "=COUNTIF($A$2:$A$5, D2 & \"x\")"
        );
        assert_eq!(
            export("=COUNTIF(d, e)", Holds::Other).unwrap(),
            "=COUNTIF($A$2:$A$5, B2)"
        );
    }

    #[test]
    fn switch_over_text_that_may_be_a_date_compares_text_with_text() {
        assert_eq!(
            export("=SWITCH(m, \"a\", 1, 2)", Holds::Other).unwrap(),
            "=SWITCH(E2, \"a\", 1, 2)"
        );
        assert_eq!(
            export("=SWITCH(name, \"a\", d, e)", Holds::Dates).unwrap(),
            "=SWITCH(D2, \"a\", A2, B2)"
        );
    }

    #[test]
    fn xlookup_gives_a_date_only_where_what_is_not_found_is_a_date_too() {
        let reason = "XLOOKUP gives a date, or a value that is not a date when none is found";
        assert_eq!(refused("=XLOOKUP(v, v, d, 0)", Holds::Other), reason);
        assert_eq!(refused("=XLOOKUP(d, d, e, 0)", Holds::Other), reason);
        assert_eq!(
            export("=XLOOKUP(d, d, e)", Holds::Dates).unwrap(),
            "=XLOOKUP(A2, $A$2:$A$5, $B$2:$B$5)"
        );
        assert_eq!(
            export("=LEFT(XLOOKUP(d, d, e), 4)", Holds::Other).unwrap(),
            "=LEFT(TEXT(YEAR(XLOOKUP(A2, $A$2:$A$5, $B$2:$B$5)) * 10000 + \
             MONTH(XLOOKUP(A2, $A$2:$A$5, $B$2:$B$5)) * 100 + \
             DAY(XLOOKUP(A2, $A$2:$A$5, $B$2:$B$5)), \"0000-00-00\"), 4)"
        );
    }

    #[test]
    fn a_let_name_that_is_not_a_word_is_left_to_the_translator() {
        assert_eq!(
            refused("=LET(1, d, d)", Holds::Dates),
            "LET: a name must be a single word"
        );
    }

    /// Excel compares text such as "inf" or "nan" as text, not as a number
    /// (a hand reading of the COUNTIF page: only a number is compared as one)
    #[test]
    fn a_criterion_is_numeric_only_for_a_number_written_as_one() {
        use super::Dates;
        use crate::core::array_calculator::parser::Expr;
        let text = |t: &str| Expr::Text(t.to_string());
        for (criterion, numeric) in [
            (">3", true),
            (">=1.5", true),
            ("<=-2", true),
            ("< .5", true),
            (">inf", false),
            (">nan", false),
            ("<infinity", false),
            (">x", false),
            ("3", false),
        ] {
            assert_eq!(
                Dates::compared_with_a_number(&text(criterion)),
                numeric,
                "{criterion}"
            );
        }
        assert!(!Dates::compared_with_a_number(&Expr::Number(3.0)));
    }

    /// A condition reads a date as its day number, in Forge as in Excel
    /// (ADR-054, decision 1, and its addendum of 2026-12-13): IF's and IFS's
    /// conditions and the arguments of AND, OR, XOR and NOT are the date
    /// cell, not its text, which Excel's IF reads as #VALUE!. Forge gives
    /// IF(d, 1, 2) 1 for a date, and Excel IF(A2, 1, 2) 1 for the day number
    /// a date cell holds (IF's page: a number other than 0 is TRUE). A date
    /// written in the formula is DATE(...), and a whole column of dates is
    /// its range. Text that may be a date (m) is text in the workbook, where
    /// IF gives #VALUE! and AND leaves it out, so it is written as values
    #[test]
    fn a_condition_reads_a_date_as_its_day_number() {
        for (formula, excel) in [
            ("=IF(d, 1, 2)", "=IF(A2, 1, 2)"),
            ("=IFS(d, 1, TRUE, 2)", "=IFS(A2, 1, TRUE, 2)"),
            ("=IF(AND(d, TRUE), 1, 0)", "=IF(AND(A2, TRUE), 1, 0)"),
            ("=IF(OR(d, e), 1, 0)", "=IF(OR(A2, B2), 1, 0)"),
            ("=IF(XOR(d, e), 1, 0)", "=IF(XOR(A2, B2), 1, 0)"),
            ("=IF(NOT(d), 1, 0)", "=IF(NOT(A2), 1, 0)"),
            ("=IF(\"2026-01-31\", 1, 2)", "=IF(DATE(2026, 1, 31), 1, 2)"),
            (
                "=IF(AND(\"2026-01-31\"), 1, 0)",
                "=IF(AND(DATE(2026, 1, 31)), 1, 0)",
            ),
            // A condition that is no date is written as before, text the
            // formula makes too
            ("=IF(name = \"x\", 1, 2)", "=IF(D2 = \"x\", 1, 2)"),
            ("=IF(LEFT(name, 4), 1, 2)", "=IF(LEFT(D2, 4), 1, 2)"),
            // An expression in AND is the row's (the maintainer's ruling of
            // 2026-12-17); a bare name is the whole column
            ("=IF(AND(name & \"\"), 1, 2)", "=IF(AND(D2 & \"\"), 1, 2)"),
            ("=IF(AND(v), 1, 0)", "=IF(AND($C$2:$C$5), 1, 0)"),
            (
                "=IF(LEFT(d, 4), 1, 2)",
                "=IF(LEFT(TEXT(YEAR(A2) * 10000 + MONTH(A2) * 100 + DAY(A2), \"0000-00-00\"), 4), 1, 2)",
            ),
            ("=IF(IF(v > 1, d, e), 1, 2)", "=IF(IF(C2 > 1, A2, B2), 1, 2)"),
            // CHOOSE's index is no condition: read as before
            ("=YEAR(CHOOSE(v, d, e))", "=YEAR(CHOOSE(C2, A2, B2))"),
            ("=IF(AND(v, \"x\"), 1, 0)", "=IF(AND(C2, \"x\"), 1, 0)"),
        ] {
            assert_eq!(
                export(formula, Holds::Numbers).as_deref(),
                Ok(excel),
                "{formula}"
            );
        }
        for formula in [
            "=IF(m, 1, 2)",
            "=IF(AND(m, TRUE), 1, 0)",
            "=IFS(m, 1, TRUE, 2)",
        ] {
            assert!(export(formula, Holds::Numbers).is_err(), "{formula}");
        }
        let mut refs = WorkbookRefs::new([("t", vec!["d".to_string()], 4)], ["r.x"]);
        refs.add_date_columns("t", ["d"]);
        let scalar = Context::Scalar { group: Some("r") };
        assert_eq!(
            refs.to_excel_as("=IF(AND(t.d), 1, 0)", scalar, Holds::Numbers)
                .map(|t| t.formula),
            Ok("=IF(AND('t'!$A$2:$A$5), 1, 0)".to_string())
        );
    }

    /// N, ISNUMBER, ISTEXT, ISNONTEXT and TYPE read a date as the number it
    /// is in Excel and a date typed in the formula as text, in Forge as in
    /// the workbook (the maintainer's Excel, 2026-12-13: ISNUMBER of a date
    /// TRUE, TYPE 1; Excel's N page: N("2024-01-15") 0). Gnumeric 1.12
    /// recalculates the same (`information_of_an_array.yaml`)
    #[test]
    fn a_date_is_a_number_to_n_and_the_is_functions_and_typed_text_is_text() {
        for (formula, excel) in [
            ("=N(d)", "=N(A2)"),
            ("=IF(ISTEXT(d), 1, 0)", "=IF(ISTEXT(A2), 1, 0)"),
            ("=TYPE(d)", "=TYPE(A2)"),
            ("=N(\"2024-01-15\")", "=N(\"2024-01-15\")"),
            ("=TYPE(\"2024-01-15\")", "=TYPE(\"2024-01-15\")"),
            ("=N(v)", "=N(C2)"),
            ("=IF(ISNONTEXT(name), 1, 0)", "=IF(ISNONTEXT(D2), 1, 0)"),
        ] {
            assert_eq!(
                export(formula, Holds::Numbers),
                Ok(excel.to_string()),
                "{formula}"
            );
        }
        // a column of dates and other text is read as Forge reads it: refused
        assert!(export("=N(m)", Holds::Numbers).is_err());
    }

    /// SWITCH compares a date with plain text live: Forge finds the date's
    /// text unequal to text that holds no date, and Excel finds its day
    /// number unequal to any text (SWITCH's page compares as `=` does), so
    /// SWITCH(d, "x", 1, 2) is 2 in both. Text the formula makes may be a
    /// date, which Forge would find equal and Excel not: still refused
    #[test]
    fn switch_compares_a_date_with_plain_text() {
        assert_eq!(
            export("=SWITCH(d, \"x\", 1, 2)", Holds::Numbers).as_deref(),
            Ok("=SWITCH(A2, \"x\", 1, 2)")
        );
        assert_eq!(
            export("=SWITCH(d, 45306, 1, \"x\", 2, 3)", Holds::Numbers).as_deref(),
            Ok("=SWITCH(A2, 45306, 1, \"x\", 2, 3)")
        );
        for formula in [
            "=SWITCH(d, \"x-é\", 1, 2)",
            "=SWITCH(d, LEFT(name, 10), 1, 2)",
        ] {
            assert_eq!(
                export(formula, Holds::Numbers).unwrap_err(),
                "SWITCH compares a date with values that are not dates",
                "{formula}"
            );
        }
    }
}
