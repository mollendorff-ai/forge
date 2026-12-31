//! Text typed in the formula, and handed on, as N and the IS functions read
//! it: as text, a date's shape or not, in Forge as in Excel
//! (E-EXPORT-DATE-TEXT-HANDED-ON). The exporter's copy of the evaluator's
//! rule (`info/text.rs`, `typed_text`), read without evaluating: a call
//! that may give typed text or something else is typed only when every
//! result it may give is.

use super::excel_date;
use super::forms::call;
use super::kinds::{switch_results, Read, READ_DATES};
use super::rewrite::Dates;
use crate::core::array_calculator::parser::{Expr, Reference};
use crate::core::array_calculator::whole_column::is_whole_argument;

/// The functions that give text, whatever they are given (as `info/text.rs`)
const GIVE_TEXT: [&str; 14] = [
    "CONCAT",
    "CONCATENATE",
    "TEXTJOIN",
    "LEFT",
    "RIGHT",
    "MID",
    "UPPER",
    "LOWER",
    "TRIM",
    "REPT",
    "TEXT",
    "SUBSTITUTE",
    "REPLACE",
    "ADDRESS",
];

/// What the results a part of a formula may give are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Typed {
    /// Every result it may give is text typed in the formula, or text a
    /// function or `&` makes
    pub(super) all: bool,
    /// Some result it may give is text typed in the formula in a date's
    /// shape, which the writer would make a date where a number is read
    pub(super) date: bool,
}

impl Typed {
    const NONE: Self = Self {
        all: false,
        date: false,
    };
    const TEXT: Self = Self {
        all: true,
        date: false,
    };

    fn of_all(results: impl IntoIterator<Item = Self>) -> Self {
        let mut any = false;
        let mut joined = Self::TEXT;
        for typed in results {
            any = true;
            joined.all &= typed.all;
            joined.date |= typed.date;
        }
        if any {
            joined
        } else {
            Self::NONE
        }
    }
}

impl Dates<'_> {
    /// How `upper`, one of `READ_DATES`, reads `arg`: text typed in the
    /// formula and handed on as text (`N(CHOOSE(1, "2024-01-15"))` 0), a
    /// date as its day number. A call that may give either, typed date text
    /// in some cases and a date or a number in others, is refused: N gives
    /// 0 in Forge where the text is given, and a written form would read it
    /// as a date in every case.
    fn read_of(&self, upper: &str, arg: &Expr) -> Result<Read, String> {
        let typed = self.typed(arg, &[]);
        if typed.all {
            Ok(Read::Text)
        } else if typed.date {
            Err(format!(
                "{upper} reads text typed in the formula as text, and here it may be given a date or a number instead"
            ))
        } else {
            Ok(self.condition_read(arg))
        }
    }

    /// The arguments of one of `READ_CONDITIONS` or `READ_DATES`, each read
    /// as the function reads it.
    pub(super) fn write_reads(
        &mut self,
        upper: &str,
        args: &[Expr],
        whole: bool,
    ) -> Result<Vec<Expr>, String> {
        let mut written = Vec::with_capacity(args.len());
        for (i, arg) in args.iter().enumerate() {
            let whole = whole || is_whole_argument(upper, args, i);
            if READ_DATES.contains(&upper) {
                written.push(self.write_read_as_text(upper, arg, whole)?);
            } else {
                let read = self.condition_read(arg);
                written.push(self.write(arg, read, whole)?);
            }
        }
        Ok(written)
    }

    /// The argument of one of `READ_DATES`. `INDEX` of an array constant
    /// of typed text gives that text in Excel as in Forge, so such an array
    /// is written as it is here, and only here: elsewhere Forge may read its
    /// date text as a day number (`{"2024-01-15"} = 45306` is TRUE), and an
    /// array constant that holds one is refused.
    fn write_read_as_text(&mut self, upper: &str, arg: &Expr, whole: bool) -> Result<Expr, String> {
        let read = self.read_of(upper, arg)?;
        if read == Read::Text && self.typed_value(arg).all {
            if let Expr::FunctionCall { name, args } = arg {
                if name.eq_ignore_ascii_case("INDEX") {
                    // INDEX of a text that is no array constant: LibreOffice
                    // 26.2 gives #REF!, and Excel's answer is not known here
                    let mut written = Vec::with_capacity(args.len());
                    for (i, item) in args.iter().enumerate() {
                        if i > 0 {
                            let whole = whole || is_whole_argument("INDEX", args, i);
                            written.push(self.write(item, Read::Number, whole)?);
                        } else if matches!(item, Expr::Array { .. }) {
                            written.push(item.clone());
                        } else {
                            return Err(
                                "INDEX of text that is no array constant, which spreadsheets read their own way"
                                    .to_string(),
                            );
                        }
                    }
                    return Ok(call(name, written));
                }
            }
        }
        self.write(arg, read, whole)
    }

    /// What `expr` gives, with `bound` the names of a `LET` read here,
    /// innermost last, each with what its value gives; a name of a `LET`
    /// being written is in `self.locals`.
    fn typed(&self, expr: &Expr, bound: &[(String, Typed)]) -> Typed {
        let typed = |arg: Option<&Expr>| arg.map_or(Typed::NONE, |arg| self.typed(arg, bound));
        match expr {
            Expr::Text(text) => Typed {
                all: true,
                date: excel_date(text).is_some(),
            },
            Expr::Array { items, .. } => Typed {
                all: true,
                date: items
                    .iter()
                    .any(|item| matches!(item, Expr::Text(text) if excel_date(text).is_some())),
            },
            Expr::BinaryOp { op, .. } if op == "&" => Typed::TEXT,
            Expr::Reference(reference @ Reference::Scalar(_)) => {
                let word = Self::word(reference);
                bound
                    .iter()
                    .rev()
                    .find(|(name, _)| *name == word)
                    .map(|(_, typed)| *typed)
                    .or_else(|| self.typed_local(&word))
                    .unwrap_or(Typed::NONE)
            },
            Expr::FunctionCall { name, args } => {
                let upper = name.to_uppercase();
                match upper.as_str() {
                    given if GIVE_TEXT.contains(&given) => Typed::TEXT,
                    "INDEX" | "SORT" | "UNIQUE" | "FILTER" => typed(args.first()),
                    "VLOOKUP" | "HLOOKUP" => typed(args.get(1)),
                    // the return array, and what is given when nothing is found
                    "XLOOKUP" => Typed::of_all(
                        std::iter::once(typed(args.get(2)))
                            .chain(args.get(3).map(|fallback| self.typed(fallback, bound))),
                    ),
                    "IF" | "CHOOSE" => Typed::of_all(args.iter().skip(1).map(|a| typed(Some(a)))),
                    "IFS" => Typed::of_all(args.iter().skip(1).step_by(2).map(|a| typed(Some(a)))),
                    "SWITCH" => Typed::of_all(
                        switch_results(args.len())
                            .into_iter()
                            .map(|i| typed(args.get(i))),
                    ),
                    // the value, or the fallback where it may be an error
                    "IFERROR" | "IFNA" => match args.first() {
                        Some(value @ (Expr::Text(_) | Expr::Array { .. })) => typed(Some(value)),
                        _ => Typed::of_all(args.iter().map(|a| typed(Some(a)))),
                    },
                    "LET" => self.typed_let(args, bound),
                    _ => Typed::NONE,
                }
            },
            _ => Typed::NONE,
        }
    }

    /// What `LET(name1, value1, ..., calculation)` gives: its calculation,
    /// with each name what its value gives, read with the names before it.
    fn typed_let(&self, args: &[Expr], outer: &[(String, Typed)]) -> Typed {
        let Some((calculation, pairs)) = args.split_last() else {
            return Typed::NONE;
        };
        let mut bound = outer.to_vec();
        for pair in pairs.chunks(2) {
            if let [Expr::Reference(name), value] = pair {
                let typed = self.typed(value, &bound);
                bound.push((Self::word(name), typed));
            }
        }
        self.typed(calculation, &bound)
    }

    /// What a name of a `LET` being written gives: typed text when its
    /// value is (`self.locals` keeps a date's kind for a name bound to date
    /// text, which is a day number in the workbook).
    fn typed_local(&self, word: &str) -> Option<Typed> {
        self.locals
            .iter()
            .rev()
            .find(|(name, ..)| name == word)
            .map(|(.., typed)| *typed)
    }

    /// [`Self::typed`] of a `LET`'s value as it is bound.
    pub(super) fn typed_value(&self, value: &Expr) -> Typed {
        self.typed(value, &[])
    }
}

#[cfg(test)]
mod tests {
    //! Each formula is exported from a table `t` (d a date column, v
    //! numbers, name text), as `rewrite`'s tests are. Excel's figures: its
    //! N page gives 0 for text and a date's serial number for a date, and
    //! the maintainer's Excel for iPhone (2026-12-16) gives
    //! `LET(x,"2024-01-15",N(x))` 0 and `N(INDEX({"2024-01-15","x"},1))` 0;
    //! `LibreOffice` 26.2 recalculates each live form below to the same
    //! (`validation/gnumeric/tests/functions/information_of_an_array.yaml`).

    use super::{Dates, Typed};
    use crate::core::array_calculator::parser::parse;
    use crate::core::array_calculator::tokenizer::tokenize;
    use crate::excel::workbook_refs::dates::Holds;
    use crate::excel::workbook_refs::{Context, WorkbookRefs};

    fn refs() -> WorkbookRefs {
        let columns = ["d", "v", "name"].map(String::from).to_vec();
        let mut refs = WorkbookRefs::new([("t", columns, 4)], ["r.x"]);
        refs.add_column_types("t", [("v", false), ("name", true)]);
        refs.add_date_columns("t", ["d"]);
        refs
    }

    fn export(formula: &str) -> Result<String, String> {
        let row = Context::Row { table: "t", row: 2 };
        refs()
            .to_excel_as(formula, row, Holds::Numbers)
            .map(|t| t.formula)
    }

    /// What `formula` gives, read without evaluating it
    fn typed(formula: &str) -> (bool, bool) {
        let refs = refs();
        let dates = Dates {
            refs: &refs,
            ctx: Context::Row { table: "t", row: 2 },
            locals: Vec::new(),
        };
        let expr = parse(tokenize(formula).unwrap()).unwrap();
        let Typed { all, date } = dates.typed_value(&expr);
        (all, date)
    }

    /// The three cases of E-EXPORT-DATE-TEXT-HANDED-ON, live and text to N:
    /// before, the first and the last were written `DATE(2024, 1, 15)`,
    /// which `LibreOffice` recalculates to 45306, and the second as a value
    #[test]
    fn date_text_handed_on_is_text_to_n() {
        assert_eq!(
            export("=LET(x, \"2024-01-15\", N(x))").as_deref(),
            Ok(
                "=LET(_xlpm.x_, DATE(2024, 1, 15), N(TEXT(YEAR(_xlpm.x_) * 10000 + \
                MONTH(_xlpm.x_) * 100 + DAY(_xlpm.x_), \"0000-00-00\")))"
            )
        );
        assert_eq!(
            export("=N(INDEX({\"2024-01-15\",\"x\"}, 1))").as_deref(),
            Ok("=N(INDEX({\"2024-01-15\",\"x\"}, 1))")
        );
        assert_eq!(
            export("=N(CHOOSE(1, \"2024-01-15\"))").as_deref(),
            Ok("=N(CHOOSE(1, \"2024-01-15\"))")
        );
        assert_eq!(
            export("=IF(ISTEXT(IF(v > 1, \"2024-01-15\", \"x\")), 1, 0)").as_deref(),
            Ok("=IF(ISTEXT(IF(B2 > 1, \"2024-01-15\", \"x\")), 1, 0)")
        );
        // the name read whole: its value's text
        assert_eq!(
            export("=N(LET(x, \"2024-01-15\", x))").as_deref(),
            Ok(
                "=N(LET(_xlpm.x_, DATE(2024, 1, 15), TEXT(YEAR(_xlpm.x_) * 10000 + \
                MONTH(_xlpm.x_) * 100 + DAY(_xlpm.x_), \"0000-00-00\")))"
            )
        );
    }

    /// A date, and a name bound to one, are still the day number to N, and
    /// the name bound to typed text is still a date to arithmetic (Excel
    /// reads "2024-01-15" + 1 as 45307, as Forge does)
    #[test]
    fn a_date_is_still_a_number_to_n() {
        assert_eq!(export("=N(d)").as_deref(), Ok("=N(A2)"));
        assert_eq!(
            export("=LET(x, d, N(x))").as_deref(),
            Ok("=LET(_xlpm.x_, A2, N(_xlpm.x_))")
        );
        assert_eq!(
            export("=LET(x, \"2024-01-15\", LET(x, d, N(x)))").as_deref(),
            Ok("=LET(_xlpm.x_, DATE(2024, 1, 15), _xlpm.x_2, A2, N(_xlpm.x_2))")
        );
        assert_eq!(
            export("=LET(x, \"2024-01-15\", x + 1)").as_deref(),
            Ok("=LET(_xlpm.x_, DATE(2024, 1, 15), _xlpm.x_ + 1)")
        );
        // read as a number, the array is still refused
        assert!(export("=INDEX({\"2024-01-15\",\"x\"}, 1) + 1").is_err());
        // INDEX of a column of text, read as text as before
        assert_eq!(
            export("=IF(ISNONTEXT(INDEX(name, 1)), 1, 0)").as_deref(),
            Ok("=IF(ISNONTEXT(INDEX($C$2:$C$5, 1)), 1, 0)")
        );
    }

    /// A date a `LET` names and its calculation chooses is the day number to
    /// N and TYPE, 45306 and 1 in Excel (its N, TYPE and DATE pages); each
    /// was written as the date's text, 0 and 2 (E-EXPORT-DATE-THROUGH-A-CHOICE)
    #[test]
    fn a_date_named_then_chosen_is_a_number_to_n() {
        for (calculation, written) in [
            ("IF(v > 0, x, 0)", "IF(B2 > 0, _xlpm.x_, 0)"),
            ("IFERROR(x, 0)", "IFERROR(_xlpm.x_, 0)"),
            ("CHOOSE(v, 0, x)", "CHOOSE(B2, 0, _xlpm.x_)"),
            ("SWITCH(v, 1, x, 0)", "SWITCH(B2, 1, _xlpm.x_, 0)"),
            // the export writes a LET inside a LET as one
            (
                "LET(y, x, IF(v > 0, y, 0))",
                "_xlpm.y, _xlpm.x_, IF(B2 > 0, _xlpm.y, 0)",
            ),
        ] {
            for (value, cell) in [("DATE(2024, 1, 15)", "DATE(2024, 1, 15)"), ("d", "A2")] {
                for reader in ["N", "TYPE"] {
                    assert_eq!(
                        export(&format!("={reader}(LET(x, {value}, {calculation}))")),
                        Ok(format!("={reader}(LET(_xlpm.x_, {cell}, {written}))")),
                        "{calculation}"
                    );
                }
            }
        }
        // A name bound again hides the date: the text of the column
        assert_eq!(
            export("=N(LET(x, d, x, name, IF(v > 0, x, \"a\")))").as_deref(),
            Ok("=N(LET(_xlpm.x_, A2, _xlpm.x_2, C2, IF(B2 > 0, _xlpm.x_2, \"a\")))")
        );
    }

    /// Forge reads date text in an array constant as the date it is
    /// (ADR-060), and Excel as text, so outside N and the IS functions such
    /// an array is still refused, read as text or not: Forge gives the
    /// first TRUE (2024-01-15 is day 45306: 45292 for 2024-01-01, Excel's
    /// DATE page, and 14 days), Excel FALSE, text being no number; and
    /// IFERROR hands on the date Forge reads (the code review of
    /// E-EXPORT-DATE-TEXT-HANDED-ON found each written live)
    #[test]
    fn an_array_of_date_text_is_refused_outside_n() {
        for formula in [
            "={\"2024-01-15\"} = 45306",
            "=IF(INDEX({\"2024-01-15\"}, 1) = 45306, 1, 0)",
            "=CHOOSE(1, {\"2024-01-15\"}) = 45306",
            "=XLOOKUP(1, {1}, {\"2024-01-15\"}) = 45306",
            "=XMATCH(45306, {\"2024-01-15\"})",
            "=NPV(0.1, {\"2024-01-15\"})",
            "=N(IFERROR(INDEX({\"2024-01-15\", \"x\"}, v), \"q\"))",
            "=N(CHOOSE(1, INDEX({\"2024-01-15\"}, 1)))",
        ] {
            assert_eq!(
                export(formula).unwrap_err(),
                "an array constant holds a date as text, which Excel reads as text",
                "{formula}"
            );
        }
        // INDEX's row read as a number, an array of numbers as before
        assert_eq!(
            export("=N(INDEX({\"2024-01-15\", \"x\"}, v))").as_deref(),
            Ok("=N(INDEX({\"2024-01-15\",\"x\"}, B2))")
        );
        assert!(export("=N(INDEX({\"x\"}, {\"2024-01-15\"}))").is_err());
        // INDEX of typed text that is no array constant: Forge's N gives 0,
        // the form written before, INDEX(DATE(2024, 1, 15), 1), 45306 where
        // it is no error, and LibreOffice 26.2 #REF! for INDEX of a text
        for formula in [
            "=N(INDEX(\"2024-01-15\", 1))",
            "=LET(x, \"2024-01-15\", N(INDEX(x, 1)))",
        ] {
            assert_eq!(
                export(formula).unwrap_err(),
                "INDEX of text that is no array constant, which spreadsheets read their own way",
                "{formula}"
            );
        }
    }

    /// E-IFERROR-HANDS-ON-TYPED-TEXT: IFERROR and IFNA give their value
    /// when it is no error (Excel's IFERROR and IFNA pages), and text typed
    /// in the formula is never one, so N reads the text: 0 (Excel's N page;
    /// `LibreOffice` 26.2 recalculates the live forms to 0,
    /// `validation/gnumeric/tests/functions/information_of_an_array.yaml`).
    /// Before, each was written `DATE(2024, 1, 15)`, which gives 45306
    #[test]
    fn iferror_and_ifna_hand_on_typed_text() {
        assert_eq!(
            export("=N(IFERROR(\"2024-01-15\", 0))").as_deref(),
            Ok("=N(IFERROR(\"2024-01-15\", 0))")
        );
        assert_eq!(
            export("=N(IFNA(\"2024-01-15\", 0))").as_deref(),
            Ok("=N(IFNA(\"2024-01-15\", 0))")
        );
        assert_eq!(
            export("=IF(ISTEXT(IFERROR(\"2024-01-15\", v)), 1, 0)").as_deref(),
            Ok("=IF(ISTEXT(IFERROR(\"2024-01-15\", B2)), 1, 0)")
        );
        // a value that may be an error, and a fallback of date text: N gives
        // 0 or the value's number in Forge, by the row
        for formula in [
            "=N(IFERROR(1 / v, \"2024-01-15\"))",
            "=N(IFNA(INDEX({\"2024-01-15\"}, 1), 0))",
        ] {
            assert_eq!(
                export(formula).unwrap_err(),
                "N reads text typed in the formula as text, and here it may be given a date or a \
                 number instead",
                "{formula}"
            );
        }
    }

    /// Typed date text in some cases and a date or a number in others: N
    /// gives 0 or the number in Forge, by the row, so no one form holds
    #[test]
    fn typed_date_text_or_a_date_is_refused() {
        for formula in [
            "=N(IF(v > 1, \"2024-01-15\", d))",
            "=N(IF(v > 1, \"2024-01-15\", 5))",
            "=TYPE(XLOOKUP(v, v, {\"2024-01-15\"}, 0))",
        ] {
            assert_eq!(
                export(formula).unwrap_err(),
                format!(
                    "{} reads text typed in the formula as text, and here it may be given a \
                     date or a number instead",
                    &formula[1..formula.find('(').unwrap()]
                ),
                "{formula}"
            );
        }
        // typed text that is no date is written as before
        assert_eq!(
            export("=N(IF(v > 1, \"x\", 5))").as_deref(),
            Ok("=N(IF(B2 > 1, \"x\", 5))")
        );
    }

    /// The evaluator's rule, part by part (`info/text.rs`, `text_in`)
    /// A date column read as text is refused inside an argument that reads
    /// the whole column (here SUMPRODUCT's), as elsewhere in the rewrite,
    /// through N's argument and INDEX's row too; INDEX's row alone is the
    /// row's cell (the mutants of E-EXPORT-DATE-TEXT-HANDED-ON)
    #[test]
    fn a_whole_column_reaches_through_n_and_index() {
        let whole = "the dates of d are read as text, a whole column at once";
        for formula in [
            "=SUMPRODUCT(--ISTEXT(LEFT(d, 4)))",
            "=SUMPRODUCT(N(INDEX({\"2024-01-15\",\"x\"}, IF(ISTEXT(LEFT(d, 4)), 1, 2))))",
        ] {
            assert_eq!(export(formula).unwrap_err(), whole, "{formula}");
        }
        let text = "TEXT(YEAR(A2) * 10000 + MONTH(A2) * 100 + DAY(A2), \"0000-00-00\")";
        assert_eq!(
            export("=ISTEXT(LEFT(d, 4))"),
            Ok(format!("=ISTEXT(LEFT({text}, 4))"))
        );
        assert_eq!(
            export("=N(INDEX({\"2024-01-15\",\"x\"}, IF(ISTEXT(LEFT(d, 4)), 1, 2)))"),
            Ok(format!(
                "=N(INDEX({{\"2024-01-15\",\"x\"}}, IF(ISTEXT(LEFT({text}, 4)), 1, 2)))"
            ))
        );
    }

    #[test]
    fn what_each_part_gives() {
        for (formula, all, date) in [
            ("\"x\"", true, false),
            ("\"2024-01-15\"", true, true),
            ("{1, \"x\"}", true, false),
            ("{1, \"2024-01-15\"}", true, true),
            ("d & \"\"", true, false),
            ("LEFT(name, 2)", true, false),
            ("TEXTJOIN(\",\", TRUE, d)", true, false),
            ("d", false, false),
            ("x", false, false),
            ("v + 1", false, false),
            ("SUM(v)", false, false),
            ("t.d", false, false),
            ("INDEX({\"2024-01-15\"}, 1)", true, true),
            ("SORT({\"b\", \"a\"})", true, false),
            ("UNIQUE(d)", false, false),
            ("FILTER({\"2024-01-15\"}, {TRUE})", true, true),
            ("VLOOKUP(1, {\"2024-01-15\"}, 1)", true, true),
            ("XLOOKUP(1, v, {\"2024-01-15\"})", true, true),
            ("XLOOKUP(1, v, {\"a\"}, \"none\")", true, false),
            ("XLOOKUP(1, v, {\"a\"}, 0)", false, false),
            ("IF(v > 1, \"a\", \"2024-01-15\")", true, true),
            ("IF(v > 1, \"a\", d)", false, false),
            ("CHOOSE(v, \"2024-01-15\", 5)", false, true),
            ("IFS(v > 1, \"a\", TRUE, \"b\")", true, false),
            ("IFS(v > 1, \"2024-01-15\", TRUE, 1)", false, true),
            ("SWITCH(v, 1, \"a\", \"2024-01-15\")", true, true),
            ("SWITCH(v, \"2024-01-15\", 1, 2)", false, false),
            ("SWITCH(v)", false, false),
            ("IFERROR(\"2024-01-15\", 0)", true, true),
            ("IFNA({\"a\"}, d)", true, false),
            ("IFERROR(v, \"2024-01-15\")", false, true),
            ("IFNA(LEFT(name, 1), \"x\")", true, false),
            ("IFERROR(d, 1)", false, false),
            ("IFERROR()", false, false),
            ("LET(x, \"2024-01-15\", x)", true, true),
            ("LET(x, \"2024-01-15\", y, x, y)", true, true),
            ("LET(x, \"2024-01-15\", LET(x, 1, x))", false, false),
            ("LET(x, d, x & \"\")", true, false),
            // refused when LET is evaluated
            ("LET()", false, false),
            ("LET(1, \"2024-01-15\", 2)", false, false),
        ] {
            assert_eq!(typed(formula), (all, date), "{formula}");
        }
    }
}
