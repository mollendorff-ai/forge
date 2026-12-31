//! Text that is text to N, ISNUMBER, ISTEXT, ISNONTEXT and TYPE, a date's
//! shape or not (ADR-054's addendum of 2026-12-13, decision 2).

use super::super::typed::{self, Item, Texts};
use super::super::{EvalContext, Expr, Value};
use crate::core::array_calculator::parser::Reference;

/// The functions that give text, whatever they are given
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

/// The functions that give items of their first argument, an array: text
/// typed in it is text in what they give
const HAND_ON_THE_FIRST: [&str; 4] = ["INDEX", "SORT", "UNIQUE", "FILTER"];

/// Whether `arg`, just evaluated in `ctx`, gives text, whatever its value's
/// shape: text typed in the formula (a text or an array constant), `&` and
/// the functions that give text, and such text handed on by a name `LET` or
/// `LAMBDA` bound to it, by `IF`, `CHOOSE`, `IFS`, `SWITCH`, `IFERROR` or
/// `IFNA`, or as an item
/// of an array by `INDEX`, the lookups, `SORT`, `UNIQUE` and `FILTER`. Its text
/// stays text, a date's shape or not, as in Excel: `N("2024-01-15")` 0,
/// `ISTEXT(DATE(2024,1,15) & "")` TRUE (E-DATE-TYPE-AND-ISNUMBER's blind
/// cases), `LET(x, "2024-01-15", N(x))` 0 (E-N-OF-TEXT-SHAPED-AS-A-DATE).
/// A date from a function, a name of the model or a column is a date.
pub(in crate::core::array_calculator::evaluator) fn typed_text(
    arg: &Expr,
    ctx: &EvalContext,
) -> bool {
    text_at(arg, ctx, ctx.item.get())
}

/// Which items of `value`, that `arg` just evaluated in `ctx` gave, are text
/// ([`typed_text`]): what a name is bound to, or a `LAMBDA`'s call gives, is
/// read after `arg`'s own calls have been. One answer for them all until a
/// call gave each item its own argument.
pub(in crate::core::array_calculator::evaluator) fn typed_texts(
    arg: &Expr,
    value: &Value,
    ctx: &EvalContext,
) -> Texts {
    match value {
        Value::Array(grid) if typed::worked_by_item() => {
            let columns = grid.columns();
            // Only a text item's answer is ever read
            let text = |(at, item): (usize, &Value)| {
                !matches!(item, Value::Text(_))
                    || text_at(arg, ctx, Some((at / columns, at % columns)))
            };
            Texts::new(columns, grid.iter().enumerate().map(text).collect())
        },
        _ => Texts::whole(text_at(arg, ctx, None)),
    }
}

/// [`typed_text`], read at `item` of the array `arg` gave
fn text_at(arg: &Expr, ctx: &EvalContext, item: Option<Item>) -> bool {
    let text_name = |name: &str, item: Option<Item>| ctx.typed_names.is_text(name, item);
    text_in(arg, &text_name, true, item)
}

/// Whether a name is bound to text, read at an item of its array
type TextName<'a> = &'a dyn Fn(&str, Option<Item>) -> bool;

/// The names a `LET` or a `LAMBDA` bound, and whether each is text: read as a
/// whole, and at the item being read
type Bound<'a> = Vec<(&'a str, [bool; 2])>;

/// [`typed_text`], with `text_name` saying which names are bound to text.
///
/// `evaluated` is true when `arg` was just evaluated, so each `IF`, `CHOOSE`,
/// `IFS`, `SWITCH`, `IFERROR`, `IFNA` and `XLOOKUP` in it recorded the argument it gave
/// ([`typed::record_given`]), and each call of a `LAMBDA` whether it gave
/// text ([`typed::record_call`]); false inside a `LAMBDA`'s body read
/// without evaluating it, where such a call gives text only when every
/// result it may give is text.
///
/// `item` is the row and column of the item being read of an array: an `IF`,
/// `IFERROR` or `IFNA` worked item by item gave each its own argument.
fn text_in(arg: &Expr, text_name: TextName, evaluated: bool, item: Option<Item>) -> bool {
    // An array handed on by INDEX, SORT and the like may reorder its items
    let text = |arg: Option<&Expr>| arg.is_some_and(|arg| text_in(arg, text_name, evaluated, None));
    match arg {
        Expr::Text(_) | Expr::Array { .. } => true,
        Expr::BinaryOp { op, .. } => op == "&",
        Expr::Reference(Reference::Scalar(name)) => text_name(name, item),
        Expr::FunctionCall { name, args } => {
            let name = name.to_uppercase();
            match name.as_str() {
                given if GIVE_TEXT.contains(&given) => true,
                first if HAND_ON_THE_FIRST.contains(&first) => text(args.first()),
                "VLOOKUP" | "HLOOKUP" => text(args.get(1)),
                // an item of the return array, or if_not_found
                "XLOOKUP" => {
                    let by_item = item.filter(|_| evaluated);
                    if let Some(given) = by_item.and_then(|item| typed::item_given(args, item)) {
                        return text(args.get(given));
                    }
                    typed::results(&name, args)
                        .iter()
                        .all(|arg| text_in(arg, text_name, false, None))
                        || evaluated
                            && typed::chosen(args)
                                .is_some_and(|given| given.iter().all(|arg| text(Some(arg))))
                },
                "IF" | "CHOOSE" | "IFS" | "SWITCH" | "IFERROR" | "IFNA" => {
                    let by_item = item.filter(|_| evaluated);
                    if let Some(given) = by_item.and_then(|item| typed::item_given(args, item)) {
                        // A column worked row by row recorded each row's
                        return args.get(given).is_some_and(|arg| {
                            typed::call_gave_text(arg, item)
                                .unwrap_or_else(|| text_in(arg, text_name, true, item))
                        });
                    }
                    typed::results(&name, args)
                        .iter()
                        .all(|arg| text_in(arg, text_name, false, None))
                        || evaluated
                            && typed::chosen(args).is_some_and(|given| {
                                given.iter().all(|arg| text_in(arg, text_name, true, item))
                            })
                },
                "LET" => let_text(args, text_name, evaluated, item),
                _ => false,
            }
        },
        Expr::CallResult { callable, args } => evaluated
            .then(|| typed::call_gave_text(callable, item))
            .flatten()
            .unwrap_or_else(|| called_text(callable, args, text_name)),
        _ => false,
    }
}

/// Whether calling `callable` with `args` gives text, read without
/// evaluating the call: a `LAMBDA` written in place gives its body, each
/// parameter text when its argument is.
fn called_text(callable: &Expr, args: &[Expr], outer: TextName) -> bool {
    match callable {
        Expr::FunctionCall { name, args: lambda } if name.eq_ignore_ascii_case("LAMBDA") => {
            lambda.split_last().is_some_and(|(body, params)| {
                let bound: Bound = params
                    .iter()
                    .zip(args)
                    .filter_map(|(param, arg)| match param {
                        Expr::Reference(Reference::Scalar(name)) => {
                            Some((name.as_str(), [text_in(arg, outer, false, None); 2]))
                        },
                        // refused when the LAMBDA is evaluated
                        _ => None,
                    })
                    .collect();
                let text_name =
                    |name: &str, item: Option<Item>| bound_text(&bound, outer, name, item);
                text_in(body, &text_name, false, None)
            })
        },
        // the result of what is no LAMBDA written in place
        _ => false,
    }
}

/// Whether `LET(name1, value1, ..., calculation)` gives text: its
/// calculation does, with each name text when its value was, each value
/// read with the names bound before it. A `LET` that was evaluated
/// (`evaluated`) evaluated each value and its calculation, so the choices
/// their calls recorded are read.
fn let_text(args: &[Expr], outer: TextName, evaluated: bool, item: Option<Item>) -> bool {
    args.split_last().is_some_and(|(calculation, pairs)| {
        let mut bound: Bound = Vec::new();
        for [bound_name, value] in pairs.as_chunks::<2>().0 {
            let read = |item| {
                let text_name =
                    |name: &str, item: Option<Item>| bound_text(&bound, outer, name, item);
                text_in(value, &text_name, evaluated, item)
            };
            let whole = read(None);
            let at_item = item.map_or(whole, |item| read(Some(item)));
            // A name that is no identifier is refused when LET is evaluated
            if let Expr::Reference(Reference::Scalar(name)) = bound_name {
                bound.push((name, [whole, at_item]));
            }
        }
        let text_name = |name: &str, item: Option<Item>| bound_text(&bound, outer, name, item);
        text_in(calculation, &text_name, evaluated, item)
    })
}

/// Whether `name` is bound to text, read at `item`: as the last of `bound`
/// that binds it, or as `outer` says when none does.
fn bound_text(bound: &Bound, outer: TextName, name: &str, item: Option<Item>) -> bool {
    bound
        .iter()
        .rev()
        .find(|(bound_name, _)| *bound_name == name)
        .map_or_else(
            || outer(name, item),
            |&(_, [whole, at_item])| if item.is_some() { at_item } else { whole },
        )
}

#[cfg(test)]
mod tests {
    use super::{typed, typed_texts, EvalContext, Texts};
    use crate::core::array_calculator::evaluator::error_item::holding;
    use crate::core::array_calculator::evaluator::tests as h;
    use crate::core::array_calculator::{parser::parse, tokenizer::tokenize};

    /// E-N-OF-TEXT-SHAPED-AS-A-DATE: text is 0 to N whatever its shape
    /// (Excel's N page), and the maintainer decided on 2026-12-16 to follow
    /// Excel. His Excel for iPhone, the same day: LET(x,"2024-01-15",N(x))
    /// 0, N(INDEX({"2024-01-15","x"},1)) 0 and N("2024-01-15") 0. Both gave
    /// 45306, the day number, for the first two
    #[test]
    fn n_of_text_shaped_as_a_date_is_the_maintainers_excel() {
        h::is_exactly("LET(x, \"2024-01-15\", N(x))", 0.0);
        h::is_exactly("N(INDEX({\"2024-01-15\",\"x\"}, 1))", 0.0);
        h::is_exactly("N(\"2024-01-15\")", 0.0);
    }

    /// Text handed on is still text, by Excel's N, ISTEXT, ISNUMBER and TYPE
    /// pages (text is 0 to N, TRUE to ISTEXT, FALSE to ISNUMBER, 2 to
    /// TYPE): through IF, CHOOSE, XLOOKUP, a nested LET and a LAMBDA's
    /// parameter. A date that is a date (DATE gives Excel's number) keeps
    /// its day number, 45306 by hand (2024-01-15 less 1899-12-30)
    #[test]
    fn text_handed_on_is_still_text() {
        for formula in [
            "N(IF(TRUE, \"2024-01-15\", 1))",
            "N(CHOOSE(1, \"2024-01-15\"))",
            "N(XLOOKUP(1, {1,2}, {\"2024-01-15\",\"x\"}))",
            "LET(x, LET(y, \"2024-01-15\", y), N(x))",
            "LAMBDA(y, N(y))(\"2024-01-15\")",
            "LET(x, {\"2024-01-15\",\"x\"}, N(INDEX(x, 1)))",
            "TYPE(LET(x, \"2024-01-15\", x)) - 2",
        ] {
            h::is_exactly(formula, 0.0);
        }
        assert!(h::truth("ISTEXT(LET(x, \"2024-01-15\", x))"));
        assert!(!h::truth("ISNUMBER(INDEX({\"2024-01-15\",\"x\"}, 1))"));
        h::is_exactly("LET(x, DATE(2024,1,15), N(x))", 45306.0);
        h::is_exactly("N(IF(TRUE, DATE(2024,1,15), \"x\"))", 45306.0);
        h::is_exactly("LAMBDA(y, N(y))(DATE(2024,1,15))", 45306.0);
        // the LAMBDA's call itself handed to N: Excel's N page gives 0 for
        // the text it gives back, and the date's serial for a date
        h::is_exactly("N(LAMBDA(y, y)(\"2024-01-15\"))", 0.0);
        h::is_exactly("N(LAMBDA(y, y)(DATE(2024,1,15)))", 45306.0);
    }

    /// Text handed on as an item of an array by the lookups and the array
    /// functions is text (Excel's N page: 0), and a date handed on the same
    /// way from DATE is its day number, 45306 by hand
    #[test]
    fn items_of_typed_arrays_are_text() {
        for formula in [
            "N(VLOOKUP(\"2024-01-15\", {\"2024-01-15\";\"x\"}, 1, FALSE))",
            "N(HLOOKUP(\"2024-01-15\", {\"2024-01-15\",\"x\"}, 1, FALSE))",
            "N(XLOOKUP(9, {1,2}, {\"a\",\"b\"}, \"2024-01-15\"))",
            "SUM(N(SORT({\"2024-01-15\";\"x\"})))",
            "SUM(N(UNIQUE({\"2024-01-15\";\"x\"})))",
            "SUM(N(FILTER({\"2024-01-15\";\"x\"}, {TRUE;TRUE})))",
            "N(IFS(FALSE, 1, TRUE, \"2024-01-15\"))",
            "N(SWITCH(2, 1, DATE(2024,1,15), 2, \"2024-01-15\"))",
        ] {
            h::is_exactly(formula, 0.0);
        }
        // not found, XLOOKUP gives its own argument: a date from DATE
        h::is_exactly(
            "N(XLOOKUP(9, {1,2}, {\"a\",\"b\"}, DATE(2024,1,15)))",
            45306.0,
        );
    }

    /// XLOOKUP gives its `if_not_found` only when nothing matches (Excel's
    /// XLOOKUP page): what it gives is text when it came from a text array,
    /// a date when it is the fallback that is one. The code review of this
    /// change found N(XLOOKUP(1, {1,2}, {"2024-01-15","x"}, DATE(2024,1,1)))
    /// 45306, where Excel's N gives 0 for the text matched; 45292 is
    /// 2024-01-01 by hand (45306 less 14)
    #[test]
    fn a_fallback_that_is_a_date_counts_only_when_given() {
        h::is_exactly(
            "N(XLOOKUP(1, {1,2}, {\"2024-01-15\",\"x\"}, DATE(2024,1,1)))",
            0.0,
        );
        h::is_exactly(
            "N(XLOOKUP(9, {1,2}, {\"2024-01-15\",\"x\"}, DATE(2024,1,1)))",
            45292.0,
        );
        assert!(h::truth(
            "ISTEXT(XLOOKUP(1, {1,2}, {\"2024-01-15\",\"x\"}, DATE(2024,1,1)))"
        ));
        h::is_exactly(
            "LET(x, XLOOKUP(1, {1,2}, {\"2024-01-15\",\"x\"}, DATE(2024,1,1)), N(x))",
            0.0,
        );
    }

    /// E-TYPED-TEXT-ITEMS-THROUGH-A-NAME: a name LET or LAMBDA bound to an
    /// array, and the array a LAMBDA's call gives, are text item by item, as
    /// IF and IFERROR gave each (Excel's IF, IFERROR, LET, LAMBDA and N
    /// pages): the text is 0 to N and the date 45292, 2024-01-01 by hand
    /// (45306 less 14). Forge gave 90598 for the first, and 45307 for 1/1
    /// beside a text
    #[test]
    fn typed_text_is_read_item_by_item_through_a_name() {
        const MIXED: &str = "IF({TRUE,FALSE}, \"2024-01-15\", DATE(2024,1,1))";
        for (formula, expected) in [
            (format!("SUM(N(LET(x, {MIXED}, x)))"), 45292.0),
            (format!("LET(x, {MIXED}, SUM(N(x)))"), 45292.0),
            (format!("LET(x, {MIXED}, y, x, SUM(N(IF(TRUE, y, 0))))"), 45292.0),
            (format!("SUM(N(LET(x, {MIXED}, IFERROR(x, 0))))"), 45292.0),
            (format!("LAMBDA(x, SUM(N(x)))({MIXED})"), 45292.0),
            (format!("SUM(N(LAMBDA(x, x)({MIXED})))"), 45292.0),
            (format!("LET(x, LAMBDA({MIXED})(), INDEX(N(x), 1))"), 0.0),
            (format!("LET(x, LAMBDA({MIXED})(), INDEX(N(x), 2))"), 45292.0),
            (format!("LET(x, {MIXED}, SUM(--ISTEXT(x)) * 10 + SUM(--ISNUMBER(x)))"), 11.0),
            // the third of a table of two rows by two is the text: 3 x 45292
            (
                "SUM(N(IF(SEQUENCE(2,2)=3, \"2024-01-15\", DATE(2024,1,1))))".to_string(),
                135_876.0,
            ),
            (
                "SUM(N(LET(x, IF(SEQUENCE(2,2)=3, \"2024-01-15\", DATE(2024,1,1)), x)))"
                    .to_string(),
                135_876.0,
            ),
            // repeated along two rows
            (format!("LET(x, {MIXED}, SUM(N(IFERROR(x, {{0;0}}))))"), 90584.0),
            (
                "SUM(N(LAMBDA(x, IF({TRUE,FALSE}, x, DATE(2024,1,1)))(\"2024-01-15\")))".to_string(),
                45292.0,
            ),
            (
                "SUM(N(LAMBDA(x, IFERROR(x, \"2024-01-15\"))(IF({TRUE,FALSE}, DATE(2024,1,1), 1/0))))"
                    .to_string(),
                45292.0,
            ),
            (
                "SUM(N(LAMBDA(x, IFERROR(1/x, \"2024-01-15\"))({1,0})))".to_string(),
                1.0,
            ),
        ] {
            h::is_exactly(&formula, expected);
        }
    }

    /// Blind cases of E-TYPED-TEXT-ITEMS-THROUGH-A-NAME (ADR-090): written by
    /// a fresh agent on Sonnet from the item and ADR-054 alone (2026-12-31),
    /// as it wrote them: the formula, Excel's answer and how the agent
    /// worked it out. Two more, of a constant with rows and columns, which
    /// Forge refuses (ADR-064), are left out by the maintainer's ruling of
    /// 2026-12-17 and are in the item
    const BLIND_ITEMS_OF_A_NAME: &[(&str, f64, &str)] = &[
        ("SUM(N(LET(x,IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)),x)))", 45292.0, "items {text,45292}; N of text is 0"),
        ("SUM(N(LAMBDA(x,x)(IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)))))", 45292.0, "parameter keeps {text,45292}"),
        ("SUM(N(LET(x,IF({TRUE},\"2024-01-15\",DATE(2024,1,1)),x)))", 0.0, "single text item, N is 0"),
        ("SUM(N(LET(x,IF({FALSE},\"2024-01-15\",DATE(2024,1,1)),x)))", 45292.0, "single number item 45292"),
        ("SUM(N(LET(x,IF({TRUE,TRUE,TRUE},\"2024-01-15\",DATE(2024,1,1)),x)))", 0.0, "all three items text"),
        ("SUM(N(LAMBDA(x,x)(IF({FALSE,FALSE},\"2024-01-15\",DATE(2024,1,1)))))", 90584.0, "all numbers: 2*45292"),
        ("LET(x,IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)),SUM(x+0))", 90598.0, "arithmetic reads text as 45306; 45306+45292"),
        ("LET(x,IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)),SUM(--ISTEXT(x))*10+SUM(--ISNUMBER(x)))", 11.0, "one text, one number; name used twice"),
        ("LET(x,IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)),y,x,SUM(N(y)))", 45292.0, "name bound to another name"),
        ("LET(x,IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)),SUM(N(x))+SUM(x*1))", 135_890.0, "45292 + (45306+45292)"),
        ("LET(x,IF({TRUE;FALSE;TRUE},\"2024-01-15\",DATE(2024,1,1)),SUM(N(x))+ROWS(x)*1000000)", 3_045_292.0, "one column of 3; one number 45292, plus 3 rows"),
        ("LET(x,IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)+{0;1}),SUM(N(x)))", 90585.0, "broadcast 2x2: 45292+45293"),
        ("LAMBDA(x,SUM(N(x))+SUM(x+0))(IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)+{0;1}))", 271_782.0, "N sum 90585 plus x+0 sum 181197"),
        ("LET(x,IFERROR(IF({TRUE,FALSE},NA(),DATE(2024,1,1)),\"2024-01-15\"),SUM(N(x)))", 45292.0, "error replaced by text for item 1"),
        ("LET(x,IFNA(IF({FALSE,TRUE,TRUE},NA(),DATE(2024,1,1)),\"2024-01-15\"),SUM(--ISTEXT(x)))", 2.0, "two NA items become text"),
        ("LAMBDA(x,SUM(N(x)))(IFERROR({1,2}+{0,\"abc\"},\"2024-01-15\"))", 1.0, "items {1, text}; N sum 1"),
        ("LET(x,IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)),LET(x,IF({TRUE,FALSE},DATE(2024,1,1),\"2024-01-15\"),SUM(N(x))+SUM(--ISTEXT(x))))", 45293.0, "inner x {45292,text}: 45292+1"),
        ("LET(x,IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)),LET(x,DATE(2024,1,15),SUM(N(x))))", 45306.0, "shadowed by a real date"),
        ("LET(x,DATE(2024,1,15),SUM(N(LAMBDA(x,x)(IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1))))))", 45292.0, "parameter shadows outer name"),
        ("LET(x,IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)),SUM(N(LAMBDA(x,x)(\"2024-01-15\"))))", 0.0, "parameter bound to scalar text shadows x; N is 0"),
        ("SUM(N(LAMBDA(a,LAMBDA(b,b)(a))(IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)))))", 45292.0, "lambda calls lambda, items carried"),
        ("LET(f,LAMBDA(y,y),g,LAMBDA(z,CHOOSE(1,f)(z)),SUM(N(CHOOSE(1,g)(IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1))))))", 45292.0, "LET-bound lambdas chained"),
        ("SUM(N(LAMBDA(c,IF(c,\"2024-01-15\",DATE(2024,1,1)))({TRUE,FALSE})))", 45292.0, "body holds the IF"),
        ("LET(f,LAMBDA(c,IF(c,\"2024-01-15\",DATE(2024,1,1))),SUM(--ISTEXT(CHOOSE(1,f)({TRUE,FALSE,TRUE}))))", 2.0, "call result has two texts"),
        ("LET(a,LET(b,IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)),b),SUM(N(a)))", 45292.0, "LET inside a LET value"),
        ("LET(x,IF({TRUE,FALSE,FALSE},\"2024-01-15\",IF({FALSE,TRUE,FALSE},\"abc\",DATE(2024,1,1))),SUM(N(x))+SUM(--ISTEXT(x)))", 45294.0, "{date text, abc, 45292}: 45292+2"),
        ("LET(x,IF({TRUE,FALSE,FALSE},\"\",IF({FALSE,TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1))),SUM(--ISNUMBER(x))*100+SUM(--ISTEXT(x)))", 102.0, "empty and date text are text, one number"),
        ("LET(x,IF({TRUE,FALSE},\"abc\",\"2024-01-15\"),SUM(N(x))+SUM(IFERROR(x+0,7)))", 45313.0, "N both 0; abc+0 errors to 7, date text is 45306"),
        ("LET(x,CHOOSE({1,2},\"2024-01-15\",DATE(2024,1,1)),SUM(N(x)))", 45292.0, "CHOOSE array gives {text,45292}"),
        ("LET(x,IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)),SUMPRODUCT(N(x))+COLUMNS(x))", 45294.0, "45292 + 2 columns"),
        ("LET(x,IF({TRUE,FALSE,TRUE,FALSE,TRUE,FALSE,TRUE,FALSE,TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)),SUM(N(x)))", 226_460.0, "5 numbers: 5*45292"),
        ("LET(x,IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)),n,N(x),SUM(n)+SUM(--ISTEXT(n)))", 45292.0, "N result is numbers only, no text"),
        ("LET(x,IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)),y,x+0,SUM(N(y)))", 90598.0, "arithmetic result is numbers: 45306+45292"),
    ];

    #[test]
    fn blind_cases_of_the_items_of_a_name() {
        for (formula, expected, _) in BLIND_ITEMS_OF_A_NAME {
            h::is_exactly(formula, *expected);
        }
    }

    /// An array is read item by item only once a call gave each item its own
    /// argument: until then one answer holds for them all
    #[test]
    fn an_array_has_one_answer_until_a_call_works_by_item() {
        let ctx = EvalContext::new();
        let texts = |formula: &str| {
            typed::forget_every_choice();
            let tokens = tokenize(formula).unwrap();
            let expr = parse(tokens).unwrap();
            let value = holding(&expr, &ctx).unwrap();
            typed_texts(&expr, &value, &ctx)
        };
        assert_eq!(texts("{\"a\";\"b\"}"), Texts::whole(true));
        assert_eq!(texts("SEQUENCE(3)"), Texts::whole(false));
        assert_eq!(
            texts("IF({TRUE,FALSE,TRUE}, \"a\", DATE(2024,1,1))"),
            Texts::new(3, vec![true, false, true])
        );
    }

    /// XLOOKUP gives the item it matched, or `if_not_found` (Excel's
    /// XLOOKUP page): the text matched is 0 to N though the fallback is the
    /// date of the same day, and a text fallback is 0 though the array holds
    /// dates (Excel's N page). Forge gave 45306 for both. The date matched
    /// beside a text fallback is its day number, 45292 for 2024-01-01 by hand
    #[test]
    fn xlookup_hands_on_what_it_gave() {
        for (formula, expected) in [
            (
                "N(XLOOKUP(1, {1,2}, {\"2024-01-15\",\"x\"}, DATE(2024,1,15)))",
                0.0,
            ),
            (
                "N(XLOOKUP(9, SEQUENCE(1, 2), IF({TRUE,TRUE}, DATE(2024,1,1)), \"2024-01-15\"))",
                0.0,
            ),
            (
                "N(XLOOKUP(1, SEQUENCE(1, 2), IF({TRUE,TRUE}, DATE(2024,1,1)), \"2024-01-15\"))",
                45292.0,
            ),
        ] {
            h::is_exactly(formula, expected);
        }
    }

    /// E-IFERROR-HANDS-ON-TYPED-TEXT: IFERROR and IFNA give their value when
    /// it is no error, and their fallback when it is one (Excel's IFERROR
    /// and IFNA pages), so the text they hand on is text: 0 to N and TRUE to
    /// ISTEXT (Excel's N and ISTEXT pages). Forge gave 45306, the day number,
    /// for the first two. A date given as the fallback keeps its day number,
    /// 45292 for 2024-01-01 by hand (45306, 2024-01-15, less 14)
    #[test]
    fn iferror_and_ifna_hand_on_typed_text() {
        for formula in [
            "N(IFERROR(\"2024-01-15\", 0))",
            "N(IFNA(\"2024-01-15\", 0))",
            "N(IFERROR(1/0, \"2024-01-15\"))",
            "N(IFNA(NA(), \"2024-01-15\"))",
            "LET(x, IFERROR(\"2024-01-15\", 0), N(x))",
            // read without evaluating, inside the LET: text typed as the
            // value is never an error, so the value is what it gives
            "N(LET(x, IFERROR(\"2024-01-15\", 0), x))",
            "N(LET(x, IFNA({\"2024-01-15\"}, 0), x))",
        ] {
            h::is_exactly(formula, 0.0);
        }
        assert!(h::truth("ISTEXT(IFERROR(\"2024-01-15\", 0))"));
        assert!(!h::truth("ISNUMBER(IFNA(\"2024-01-15\", 0))"));
        h::is_exactly("N(IFERROR(1/0, DATE(2024,1,1)))", 45292.0);
        h::is_exactly("N(IFNA(NA(), DATE(2024,1,1)))", 45292.0);
        h::is_exactly("N(IFERROR(DATE(2024,1,1), \"2024-01-15\"))", 45292.0);
        // An item that is an error gives the fallback, the date, in its item
        h::is_exactly(
            "INDEX(N(IFERROR(MID(\"2024-01-15x\", 1, {-1, 10}), DATE(2024,1,1))), 1)",
            45292.0,
        );
    }

    /// E-LET-CALCULATION-READ-UNEVALUATED: LET gives its calculation
    /// (Excel's LET page), which IF, CHOOSE, IFERROR and IFNA hand on (their
    /// pages), so the text bound to a name is 0 to N (Excel's N page). Forge
    /// gave 45306, the day number. A date given keeps its day number, 45292
    /// for 2024-01-01 by hand (45306, 2024-01-15, less 14)
    #[test]
    fn a_let_calculation_hands_on_typed_text() {
        for formula in [
            "N(LET(x, \"2024-01-15\", IFERROR(x, 0)))",
            "N(LET(x, \"2024-01-15\", IFNA(x, 0)))",
            "N(LET(x, \"2024-01-15\", IF(TRUE, x, 0)))",
            "N(LET(x, \"2024-01-15\", CHOOSE(1, x, 0)))",
            "N(LET(x, \"2024-01-15\", IFS(FALSE, 0, TRUE, x)))",
            "N(LET(x, \"2024-01-15\", SWITCH(1, 1, x, 0)))",
            // the same call as a name's value, which LET evaluated too
            "N(LET(x, IF(TRUE, \"2024-01-15\", 0), x))",
            "N(LET(x, \"2024-01-15\", y, IF(TRUE, x, 0), y))",
        ] {
            h::is_exactly(formula, 0.0);
        }
        h::is_exactly(
            "N(LET(x, \"2024-01-15\", IF(FALSE, x, DATE(2024,1,1))))",
            45292.0,
        );
        assert!(h::truth("ISTEXT(LET(x, \"2024-01-15\", IF(TRUE, x, 0)))"));
    }

    /// E-LAMBDA-BODY-READ-UNEVALUATED: a LAMBDA gives its body (Excel's
    /// LAMBDA page), which IF, CHOOSE, IFERROR and the like hand on (their
    /// pages), so the text passed to a parameter is 0 to N (Excel's N page).
    /// Forge gave 45306, the day number. A date given keeps its day number,
    /// 45292 for 2024-01-01 by hand (45306, 2024-01-15, less 14)
    #[test]
    fn a_lambda_body_hands_on_typed_text() {
        for formula in [
            "N(LET(a, DATE(2024,1,1), LAMBDA(x, IF(TRUE, x, a))(\"2024-01-15\")))",
            "N(LAMBDA(x, IF(TRUE, x, 0))(\"2024-01-15\"))",
            "N(LAMBDA(x, CHOOSE(1, x, 0))(\"2024-01-15\"))",
            "N(LAMBDA(x, IFERROR(x, 0))(\"2024-01-15\"))",
            "N(LAMBDA(x, y, IF(x > 1, y, x))(2, \"2024-01-15\"))",
            // no parameter, a LAMBDA in a LAMBDA, and one that gives another
            "N(LAMBDA(IF(TRUE, \"2024-01-15\", 0))())",
            "N(LAMBDA(x, LAMBDA(y, IF(TRUE, y, 0))(x))(\"2024-01-15\"))",
            "N(LAMBDA(x, LAMBDA(y, IF(y, \"2024-01-15\", 0)))(1)(TRUE))",
            // a LAMBDA that is not written where it is called
            "N(CHOOSE(1, LAMBDA(x, x))(\"2024-01-15\"))",
            "N(LET(f, LAMBDA(x, IF(TRUE, x, 0)), CHOOSE(1, f)(\"2024-01-15\")))",
            // as a name's value, an argument, and the result IF chose
            "LET(y, LAMBDA(x, IF(TRUE, x, 0))(\"2024-01-15\"), N(y))",
            "LAMBDA(y, N(y))(LAMBDA(x, IF(TRUE, x, 0))(\"2024-01-15\"))",
            "N(IF(TRUE, LAMBDA(x, IF(TRUE, x, 0))(\"2024-01-15\"), 0))",
            // a match, beside a fallback that is a LAMBDA's call
            "N(XLOOKUP(1, {1,2}, {\"2024-01-15\",\"x\"}, LAMBDA(x, x)(\"none\")))",
        ] {
            h::is_exactly(formula, 0.0);
        }
        for formula in [
            "N(LAMBDA(x, IF(FALSE, x, DATE(2024,1,1)))(\"2024-01-15\"))",
            "N(CHOOSE(1, LAMBDA(x, x))(DATE(2024,1,1)))",
            "N(IFERROR(LAMBDA(x, 1/x)(0), DATE(2024,1,1)))",
        ] {
            h::is_exactly(formula, 45292.0);
        }
        assert!(h::truth(
            "ISTEXT(LAMBDA(x, IF(TRUE, x, 0))(\"2024-01-15\"))"
        ));
        assert!(!h::truth(
            "ISNUMBER(LAMBDA(x, IF(TRUE, x, 0))(\"2024-01-15\"))"
        ));
    }

    /// A LAMBDA that calls itself is read by the choice of each call, not
    /// the last: the outer call (n = 1) hands on the text the inner (n = 0)
    /// was passed, 0 to N, or the date it gives beside it, 45292 by hand
    #[test]
    fn a_recursive_lambda_hands_on_typed_text() {
        for (inner, expected) in [
            ("IF(TRUE, t, 0)", 0.0),
            ("IF(FALSE, t, DATE(2024,1,1))", 45292.0),
        ] {
            h::is_exactly(
                &format!(
                    "N(LET(f, LAMBDA(self, n, t, IF(n > 0, CHOOSE(1, self)(self, n - 1, t), {inner})), \
                     CHOOSE(1, f)(f, 1, \"2024-01-15\")))"
                ),
                expected,
            );
        }
    }

    /// E-TYPED-TEXT-ITEM-BY-ITEM: IF gives each item of an array of
    /// conditions its own result, and IFERROR its value where it is no error
    /// (Excel's IF and IFERROR pages), so the text one item is handed is 0 to
    /// N (Excel's N page) and the date another is handed keeps its day
    /// number, 45292 for 2024-01-01 by hand (45306 less 14). Forge gave 45306
    /// for each text item. MID("2024-01-15x", 1, 10) is the text 2024-01-15,
    /// and a length of -1 is #VALUE! (Excel's MID page)
    #[test]
    fn typed_text_is_read_item_by_item() {
        for (formula, expected) in [
            (
                "INDEX(N(IF({TRUE,FALSE}, \"2024-01-15\", DATE(2024,1,1))), 1)",
                0.0,
            ),
            (
                "INDEX(N(IF({TRUE,FALSE}, \"2024-01-15\", DATE(2024,1,1))), 2)",
                45292.0,
            ),
            (
                "INDEX(N(IFERROR(MID(\"2024-01-15x\", 1, {10,-1}), DATE(2024,1,1))), 1)",
                0.0,
            ),
            (
                "INDEX(N(IFERROR(MID(\"2024-01-15x\", 1, {10,-1}), DATE(2024,1,1))), 2)",
                45292.0,
            ),
            (
                "INDEX(N(IFNA(IF({TRUE,FALSE}, NA(), \"2024-01-15\"), DATE(2024,1,1))), 2)",
                0.0,
            ),
            // nested, and through a LET
            (
                "SUM(N(IF({TRUE,FALSE}, IF({TRUE,FALSE}, \"2024-01-15\", 1), DATE(2024,1,1))))",
                45292.0,
            ),
            (
                "SUM(N(LET(x, \"2024-01-15\", IF({TRUE,FALSE}, x, DATE(2024,1,1)))))",
                45292.0,
            ),
            (
                "SUM(N(IFERROR(IF({TRUE,FALSE}, \"2024-01-15\", DATE(2024,1,1)), 0)))",
                45292.0,
            ),
            // no else: FALSE, 0 to N
            ("SUM(N(IF({TRUE,FALSE}, \"2024-01-15\")))", 0.0),
            (
                "SUM(--ISTEXT(IF({TRUE,FALSE}, \"2024-01-15\", DATE(2024,1,1))))",
                1.0,
            ),
            (
                "SUM(--ISNUMBER(IF({TRUE,FALSE}, \"2024-01-15\", DATE(2024,1,1))))",
                1.0,
            ),
        ] {
            h::is_exactly(formula, expected);
        }
    }

    /// The items of an array IF gave, repeated along another array's rows or
    /// columns by IFERROR, are each read as they were handed (Excel's IF,
    /// IFERROR and N pages; the review's cases). Of a 2 by 2 result, two
    /// texts are 0 and two dates 45292 each: 90584. Forge gave 181196
    #[test]
    fn typed_text_is_read_through_a_broadcast_array() {
        for formula in [
            "SUM(N(IFERROR(IF({TRUE,FALSE}, \"2024-01-15\", DATE(2024,1,1)), {0;0})))",
            "SUM(N(IFERROR(IF({TRUE;FALSE}, \"2024-01-15\", DATE(2024,1,1)), {0,0})))",
            "SUM(N(IFERROR(MID(\"x\", {1;1}, -1), IF({TRUE,FALSE}, \"2024-01-15\", DATE(2024,1,1)))))",
        ] {
            h::is_exactly(formula, 90584.0);
        }
        // by row and column: the first row is the text, the second the date
        let grid = "N(IFERROR(IF({TRUE;FALSE}, \"2024-01-15\", DATE(2024,1,1)), {0,0}))";
        for (at, expected) in [
            ("1, 1", 0.0),
            ("1, 2", 0.0),
            ("2, 1", 45292.0),
            ("2, 2", 45292.0),
        ] {
            h::is_exactly(&format!("INDEX({grid}, {at})"), expected);
        }
        // conditions of two rows and two columns: {TRUE,TRUE} over
        // {FALSE,FALSE}, the text in the first row, the date in the second
        let square = "N(IF(SEQUENCE(2, 2) < 3, \"2024-01-15\", DATE(2024,1,1)))";
        for (at, expected) in [("1, 2", 0.0), ("2, 1", 45292.0), ("2, 2", 45292.0)] {
            h::is_exactly(&format!("INDEX({square}, {at})"), expected);
        }
        // one condition gives no item by item choice: the text is text
        h::is_exactly("SUM(N(IF(TRUE, {\"2024-01-15\",\"x\"}, 0)))", 0.0);
    }

    /// Blind cases of E-IFERROR-HANDS-ON-TYPED-TEXT, written as they were by
    /// a fresh agent on Sonnet from the item and Excel's IFERROR, IFNA, N,
    /// ISTEXT, ISNUMBER, ISNONTEXT, TYPE and DATE pages (2026-12-23): the
    /// formula, Excel's answer (a number, TRUE or FALSE, or an error's
    /// code) and the agent's source
    const BLIND_IFERROR_AND_IFNA: &[(&str, &str, &str)] = &[
        // acceptance cases from the item
        (
            "N(IFERROR(\"2024-01-15\", 0))",
            "0",
            "N page: text gives 0; IFERROR page: returns value when no error",
        ),
        (
            "N(IFNA(\"2024-01-15\", 0))",
            "0",
            "N page + IFNA page: value is not #N/A, so text is passed on",
        ),
        (
            "ISTEXT(IFERROR(\"2024-01-15\", 0))",
            "TRUE",
            "ISTEXT page: IFERROR hands on the text value",
        ),
        (
            "N(IFERROR(1/0, \"2024-01-15\"))",
            "0",
            "IFERROR page: fallback is text; N of text is 0",
        ),
        // fallback as date text, with IFNA
        (
            "N(IFNA(NA(), \"2024-01-15\"))",
            "0",
            "IFNA page: #N/A gives the fallback, text; N gives 0",
        ),
        (
            "ISTEXT(IFNA(NA(), \"2024-01-15\"))",
            "TRUE",
            "IFNA page + ISTEXT page",
        ),
        (
            "ISTEXT(IFERROR(1/0, \"2024-01-15\"))",
            "TRUE",
            "IFERROR page: fallback is text",
        ),
        // other fallbacks
        (
            "N(IFERROR(1/0, DATE(2024,1,15)))",
            "45306",
            "DATE page: DATE(2024,1,15) = 45306, a number; N keeps it",
        ),
        (
            "ISNUMBER(IFERROR(1/0, DATE(2024,1,15)))",
            "TRUE",
            "DATE page: result is a serial number",
        ),
        ("N(IFERROR(1/0, 5))", "5", "N page: a number gives itself"),
        ("N(IFERROR(1/0, TRUE))", "1", "N page: TRUE gives 1"),
        ("TYPE(IFERROR(1/0, TRUE))", "4", "TYPE page: logical is 4"),
        (
            "N(IFERROR(DATE(2024,1,15), 0))",
            "45306",
            "IFERROR page: value is a number, passed on",
        ),
        // TYPE, ISNUMBER, ISNONTEXT on handed-on text
        (
            "TYPE(IFERROR(\"2024-01-15\", 0))",
            "2",
            "TYPE page: text is 2",
        ),
        ("TYPE(IFNA(\"2024-01-15\", 0))", "2", "TYPE page: text is 2"),
        (
            "TYPE(IFERROR(1/0, \"2024-01-15\"))",
            "2",
            "TYPE page: text is 2",
        ),
        (
            "ISNUMBER(IFERROR(\"2024-01-15\", 0))",
            "FALSE",
            "ISNUMBER page: text is not a number",
        ),
        (
            "ISNONTEXT(IFERROR(\"2024-01-15\", 0))",
            "FALSE",
            "ISNONTEXT page: text value gives FALSE",
        ),
        (
            "ISNONTEXT(IFERROR(1/0, 5))",
            "TRUE",
            "ISNONTEXT page: a number is non-text",
        ),
        (
            "TYPE(IFERROR(5, \"2024-01-15\"))",
            "1",
            "TYPE page: value is a number, fallback unused",
        ),
        // arithmetic still coerces date text (contrast with N)
        (
            "IFERROR(\"2024-01-15\", 0) + 0",
            "45306",
            "Excel coerces date-shaped text in arithmetic: \"2024-01-15\"+0 = 45306",
        ),
        // errors that stay errors
        (
            "N(IFNA(1/0, \"2024-01-15\"))",
            "#DIV/0!",
            "IFNA page: only #N/A is caught; #DIV/0! passes through, N of an error is that error",
        ),
        (
            "ISTEXT(IFNA(1/0, \"x\"))",
            "FALSE",
            "IFNA page: result is an error; ISTEXT of an error is FALSE",
        ),
        (
            "N(IFERROR(1/0, 1/0))",
            "#DIV/0!",
            "IFERROR page: fallback is itself an error and is returned",
        ),
        (
            "N(IFNA(NA(), NA()))",
            "#N/A",
            "IFNA page: fallback is an error and is returned",
        ),
        // nesting
        (
            "N(IF(TRUE, IFERROR(\"2024-01-15\", 0), 1))",
            "0",
            "IF hands on the text; N of text is 0",
        ),
        (
            "N(IFERROR(IF(TRUE, \"2024-01-15\", 1), 0))",
            "0",
            "IFERROR page: value is text, not an error, so passed on",
        ),
        (
            "N(IFERROR(IFERROR(1/0, \"2024-01-15\"), 0))",
            "0",
            "Inner fallback is text, not an error, so outer passes it on",
        ),
        (
            "N(IFERROR(IFERROR(1/0, 1/0), \"2024-01-15\"))",
            "0",
            "Inner gives #DIV/0!, so outer fallback (text) applies",
        ),
        // LET
        (
            "LET(x, IFERROR(\"2024-01-15\", 0), N(x))",
            "0",
            "LET page: x is text, N of text is 0",
        ),
        (
            "LET(x, IFNA(NA(), \"2024-01-15\"), ISTEXT(x))",
            "TRUE",
            "LET page + IFNA page: x is text",
        ),
        // not date-shaped text, empty text
        ("N(IFERROR(\"abc\", 0))", "0", "N page: text gives 0"),
        (
            "N(IFERROR(\"45306\", 0))",
            "0",
            "N page: numeric-looking text is still text, so 0",
        ),
        (
            "ISTEXT(IFERROR(\"\", 5))",
            "TRUE",
            "ISTEXT page: \"\" is text; IFERROR does not replace it",
        ),
        ("N(IFERROR(\"\", 5))", "0", "N page: \"\" is text, so 0"),
    ];

    #[test]
    fn blind_cases_of_iferror_and_ifna() {
        answers_as_blind(BLIND_IFERROR_AND_IFNA);
    }

    /// Blind cases of E-LET-CALCULATION-READ-UNEVALUATED, written as they
    /// were by a fresh agent on Haiku from the item and Excel's LET, IF,
    /// IFS, CHOOSE, SWITCH, IFERROR, IFNA, N, ISTEXT, ISNUMBER, ISNONTEXT
    /// and DATE pages (2026-12-24): the formula, Excel's answer and the
    /// agent's source
    const BLIND_LET_CALCULATION: &[(&str, &str, &str)] = &[
        ("N(LET(x,\"\",IFERROR(x,0)))", "0", "empty text passes through IFERROR and N of text is 0"),
        ("N(LET(x,\"2024-01-15\",IFERROR(x,0)))", "0", "the item's own example: LET gives its calculation, IFERROR passes the text on, N of text is 0"),
        ("ISTEXT(LET(x,\"2024-01-15\",IFERROR(x,1)))", "TRUE", "date-shaped text passes through IFERROR unchanged and stays text"),
        ("ISNUMBER(LET(x,\"2024-01-15\",IFERROR(x,1)))", "FALSE", "the text is not a number"),
        ("ISNONTEXT(LET(x,\"2024-01-15\",IFERROR(x,1)))", "FALSE", "ISNONTEXT is the negation of ISTEXT"),
        ("N(LET(x,DATE(2024,1,1),IFERROR(x,0)))", "45292", "a real date from DATE keeps its serial number"),
        ("ISTEXT(LET(x,DATE(2024,1,1),IF(TRUE,x,0)))", "FALSE", "a date from DATE is not text"),
        ("N(LET(x,\"2024-01-15\",IF(TRUE,x,0)))", "0", "IF's TRUE branch hands on the text"),
        ("N(LET(x,\"2024-01-15\",IF(FALSE,0,x)))", "0", "IF's FALSE branch hands on the text"),
        ("N(LET(x,\"2024-01-15\",IF(FALSE,x)))", "0", "IF with no else gives FALSE on a FALSE condition, and N(FALSE) is 0"),
        ("N(LET(x,\"2024-01-15\",CHOOSE(1,x,0)))", "0", "CHOOSE hands on the text from its first choice"),
        ("N(LET(x,\"2024-01-15\",CHOOSE(2,0,x)))", "0", "CHOOSE hands on the text from its second choice"),
        ("N(LET(x,\"2024-01-15\",IFS(TRUE,x)))", "0", "IFS gives the text from its first true condition"),
        ("N(LET(x,\"2024-01-15\",SWITCH(1,1,x,0)))", "0", "SWITCH gives the text from its matching result"),
        ("N(LET(x,\"2024-01-15\",IFNA(x,0)))", "0", "IFNA passes a non-error value on"),
        ("N(LET(x,\"2024-01-15\",IFNA(1/0,x)))", "#DIV/0!", "IFNA catches only #N/A, so #DIV/0! passes through and N of an error is that error"),
        ("N(LET(x,\"2024-01-15\",IFERROR(NA(),x)))", "0", "IFERROR catches #N/A and gives the text, which N reads as 0"),
        ("N(LET(x,\"2024-01-15\",IFERROR(1/0,x)))", "0", "IFERROR catches #DIV/0! and gives the text, which N reads as 0"),
        ("N(LET(x,NA(),IFNA(x,\"2024-01-15\")))", "0", "IFNA catches #N/A and gives the text, which N reads as 0"),
        ("N(LET(x,1/0,IF(TRUE,x,\"2024-01-15\")))", "#DIV/0!", "an error bound to a name passes through IF unchanged"),
        ("N(LET(x,DATE(2024,1,1),LET(x,\"2024-01-15\",IFERROR(x,0))))", "0", "the inner LET rebinds x to text, so the outer date is shadowed"),
        ("N(LET(x,\"2024-01-15\",LET(x,DATE(2024,1,1),IFERROR(x,0))))", "45292", "the inner LET shadows x with a date, so the outer text is ignored"),
        ("N(LET(a,\"2024-01-15\",b,DATE(2024,1,1),IF(FALSE,a,b)))", "45292", "several names: IF picks the date name b"),
        ("N(LET(a,\"2024-01-15\",b,DATE(2024,1,1),IFERROR(IF(TRUE,a,b),0)))", "0", "several names: IF picks the text name a"),
        ("N(LET(y,\"2024-01-15\",z,y,IFERROR(z,0)))", "0", "a chained name keeps the text through its binding"),
        ("N(LET(x,IF(TRUE,\"2024-01-15\"),IFERROR(x,0)))", "0", "a name bound to an IF call that gives text"),
        ("N(LET(x,IF(TRUE,DATE(2024,1,15)),IFERROR(x,0)))", "45306", "a name bound to an IF call that gives a date: 45292 + 14 = 45306"),
        ("N(LET(x,IF(FALSE,\"2024-01-15\"),IFERROR(x,0)))", "0", "IF with no else on FALSE gives FALSE, and N(FALSE) is 0"),
        ("ISTEXT(LET(x,IF(FALSE,\"2024-01-15\"),IFERROR(x,0)))", "FALSE", "the value is boolean FALSE, not text"),
        ("N(LET(x,TRUE,IFERROR(x,0)))", "1", "a boolean through IFERROR; N(TRUE) is 1"),
        ("N(LET(x,\"2024-01-15\",IFERROR(x+0,0)))", "45306", "contrast: arithmetic coerces ISO yyyy-mm-dd text to a serial, so x+0 is 45306, not text (source: Excel's text-to-number coercion)"),
    ];

    #[test]
    fn blind_cases_of_a_let_calculation() {
        answers_as_blind(BLIND_LET_CALCULATION);
    }

    /// Blind cases of E-TYPED-TEXT-ITEM-BY-ITEM, written as they were by a
    /// fresh agent on Haiku from the item and Excel's IF, IFERROR, IFNA, N,
    /// ISTEXT, ISNUMBER, ISNONTEXT, MID, DATE, SUM and INDEX pages
    /// (2026-12-24): the formula, Excel's answer and the agent's source
    const BLIND_ITEM_BY_ITEM: &[(&str, &str, &str)] = &[
        ("SUM(N(IF({TRUE,TRUE},\"2024-01-15\")))", "0", "both items text, N(text)=0 (Excel N doc), sum 0"),
        ("SUM(--ISTEXT(IF({TRUE,TRUE},\"2024-01-15\")))", "2", "both items are text, ISTEXT TRUE on each, hand count 2"),
        ("SUM(--ISNUMBER(IF({FALSE,FALSE},DATE(2024,1,1))))", "0", "no else so FALSE items (IF doc), logical FALSE is not a number"),
        ("SUM(N(IF({TRUE,TRUE,TRUE},DATE(2024,1,1))))", "135876", "three items of DATE(2024,1,1)=45292, 3×45292 by hand"),
        ("SUM(--ISTEXT(IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1))))", "1", "item 1 text, item 2 is DATE serial 45292, one text"),
        ("SUM(--ISNUMBER(IF({TRUE,FALSE},DATE(2024,1,1))))", "1", "item 1 is 45292 (number), item 2 is FALSE from the omitted else (IF doc)"),
        ("SUM(--ISNONTEXT(IF({TRUE,FALSE},\"2024-01-15\")))", "1", "item 1 text (not nontext), item 2 FALSE (nontext), count 1"),
        ("INDEX(N(IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1))),2)", "45292", "same array as the brief's example, item 2 is the DATE serial; N keeps numbers (N doc)"),
        ("INDEX(N(IF({FALSE,TRUE},\"2024-01-15\",DATE(2024,1,15))),1)", "45306", "item 1 takes the else DATE(2024,1,15)=45306, which N keeps"),
        ("INDEX(N(IF({TRUE,FALSE},DATE(2024,1,15),\"2024-01-15\")),2)", "0", "item 2 takes the text else, N(text)=0"),
        ("SUM(N(IF({FALSE;TRUE},DATE(2024,1,1),\"2024-01-15\")))", "45292", "column array: item 1 text→0, item 2 DATE serial 45292, sum 45292"),
        ("SUM(--ISTEXT(IF({TRUE;FALSE;TRUE},\"2024-01-15\",DATE(2024,1,1))))", "2", "column array: items 1 and 3 are text, item 2 is a number, count 2"),
        ("SUM(N(IF({TRUE,FALSE,TRUE},IF({TRUE,TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)),DATE(2024,1,15))))", "90598", "nested IF: items {0, 45306, 45292}, sum 90598 by hand"),
        ("SUM(--ISTEXT(IF({TRUE,FALSE},IF({FALSE,TRUE},\"a\",DATE(2024,1,1)),\"2024-01-15\")))", "1", "inner item 1 is DATE serial (not text), outer item 2 is text, count 1"),
        ("SUM(--ISTEXT(IFERROR(1/{1,0},\"2024-01-15\")))", "1", "1/{1,0} = {1,#DIV/0!}, IFERROR (doc) gives {1,\"2024-01-15\"}, one text"),
        ("SUM(--ISNUMBER(IFERROR(1/{1,0},\"2024-01-15\")))", "1", "same array: item 1 is 1 (number), item 2 text, count 1"),
        ("INDEX(N(IFERROR(1/{1,0},DATE(2024,1,1))),2)", "45292", "item 2 of 1/{1,0} is an error, so IFERROR gives DATE(2024,1,1)=45292"),
        ("SUM(N(IFNA(IF({TRUE,FALSE},NA(),DATE(2024,1,15)),\"2024-01-15\")))", "45306", "IF gives {#N/A,45306}; IFNA (doc) gives {\"2024-01-15\",45306}; N sums to 45306"),
        ("SUM(N(IF({TRUE,FALSE},IFERROR(1/{0,1},\"2024-01-15\"),DATE(2024,1,15))))", "45306", "IFERROR gives {\"2024-01-15\",1}; outer item 1 text→0, item 2 takes 45306"),
        ("SUM(N(IF({TRUE,FALSE},TRUE,\"2024-01-15\")))", "1", "item 1 is TRUE, N(TRUE)=1 (N doc); item 2 is text→0"),
        ("SUM(--ISNONTEXT(IF({TRUE,FALSE},TRUE,DATE(2024,1,1))))", "2", "items TRUE and 45292 are both nontext, count 2"),
        ("SUM(--ISNUMBER(N(IF({TRUE,FALSE},\"2024-01-15\",DATE(2024,1,1)))))", "2", "N returns {0,45292}, both numbers, count 2"),
    ];

    #[test]
    fn blind_cases_of_typed_text_item_by_item() {
        answers_as_blind(BLIND_ITEM_BY_ITEM);
    }

    /// Blind cases of E-LAMBDA-BODY-READ-UNEVALUATED, written as they were
    /// by a fresh agent on Sonnet from the item and Excel's LAMBDA, LET, IF,
    /// IFS, CHOOSE, SWITCH, IFERROR, IFNA, XLOOKUP, N, ISTEXT, ISNUMBER,
    /// ISNONTEXT, TYPE and DATE pages (2026-12-27): the formula, Excel's
    /// answer and the agent's source. One more, on which the maintainer ruled,
    /// is `date_text_looked_up_finds_its_day_number`
    const BLIND_LAMBDA_BODY: &[(&str, &str, &str)] = &[
        ("N(LAMBDA(x, IF(TRUE, x, DATE(2024,1,1)))(\"\"))", "0", "N: text, including empty text, gives 0"),
        ("ISTEXT(LAMBDA(x, IF(TRUE, x, DATE(2024,1,1)))(\"\"))", "TRUE", "ISTEXT: empty text is text"),
        ("N(LAMBDA(x, IF(TRUE, x, DATE(2024,1,1)))(\"hello\"))", "0", "N: text gives 0"),
        ("N(LAMBDA(x, IF(TRUE, x, DATE(2024,1,1)))(0))", "0", "N: number gives itself"),
        ("N(LAMBDA(x, IF(TRUE, x, DATE(2024,1,1)))(-7))", "-7", "N: number gives itself"),
        ("N(LAMBDA(x, IF(TRUE, x, \"2024-01-15\"))(TRUE))", "1", "N: TRUE gives 1"),
        ("N(LAMBDA(x, IF(TRUE, x, DATE(2024,1,1)))(1/0))", "#DIV/0!", "N: an error gives that error"),
        ("N(LAMBDA(x, IFERROR(x, DATE(2024,1,1)))(1/0))", "45292", "IFERROR takes the fallback; serial of 2024-01-01"),
        ("N(IFERROR(LAMBDA(x, IF(TRUE, x, DATE(2024,1,1)))(1/0), \"2024-01-15\"))", "0", "IFERROR outside gives the text; N of text is 0"),
        ("N(LAMBDA(x, IFNA(x, \"2024-01-15\"))(DATE(2024,1,1)))", "45292", "IFNA keeps a non-error date"),
        ("N(LAMBDA(x, IFNA(x, DATE(2024,1,15)))(NA()))", "45306", "IFNA takes the fallback on #N/A"),
        ("N(LAMBDA(\"2024-01-15\")())", "0", "LAMBDA with no parameter gives text"),
        ("N(LET(d, DATE(2024,1,15), LAMBDA(IF(TRUE, d, \"x\"))()))", "45306", "No-parameter LAMBDA hands on an outer date"),
        ("N(LAMBDA(x, LAMBDA(y, IF(TRUE, y, x))(x))(\"2024-01-15\"))", "0", "Nested LAMBDAs hand on the text"),
        ("N(LAMBDA(x, LAMBDA(y, IF(y, x, DATE(2024,1,1))))(\"2024-01-15\")(TRUE))", "0", "Returned LAMBDA closes over text x"),
        ("N(LAMBDA(x, LAMBDA(y, IF(y, x, DATE(2024,1,1))))(\"2024-01-15\")(FALSE))", "45292", "Returned LAMBDA takes the date branch"),
        ("N(LET(x, DATE(2024,1,1), LAMBDA(x, IF(TRUE, x, 0))(\"2024-01-15\")))", "0", "Parameter shadows LET date with text"),
        ("N(LET(x, \"2024-01-15\", LAMBDA(x, IF(TRUE, x, 0))(DATE(2024,1,1))))", "45292", "Parameter shadows LET text with date"),
        ("N(LAMBDA(x, LAMBDA(x, IF(TRUE, x))(\"2024-01-15\"))(DATE(2024,1,1)))", "0", "Inner parameter shadows outer date"),
        ("N(LAMBDA(x, LAMBDA(x, IF(TRUE, x))(DATE(2024,1,15)))(\"2024-01-01\"))", "45306", "Inner parameter shadows outer text"),
        ("N(LET(v, LAMBDA(x, IF(TRUE, x, DATE(2024,1,1)))(\"2024-01-15\"), LAMBDA(y, IF(TRUE, y))(v)))", "0", "LAMBDA result bound to a name, passed on"),
        ("LET(f, LAMBDA(x, IF(TRUE, x, 0)), N(CHOOSE(1,f)(\"2024-01-15\")) + N(CHOOSE(1,f)(DATE(2024,1,15))))", "45306", "0 for the text call + 45306 for the date call"),
        ("LET(f, LAMBDA(x, IF(TRUE, x, 0)), TYPE(CHOOSE(1,f)(\"2024-01-15\"))*10 + TYPE(CHOOSE(1,f)(DATE(2024,1,15))))", "21", "TYPE: text 2, number 1; 2*10+1"),
        ("LET(f, LAMBDA(self, n, v, IF(n=0, v, CHOOSE(1,self)(self, n-1, v))), N(CHOOSE(1,f)(f, 3, \"2024-01-15\")))", "0", "Recursion hands on text unchanged"),
        ("LET(f, LAMBDA(self, n, v, w, IF(n=0, v, CHOOSE(1,self)(self, n-1, w, v))), N(CHOOSE(1,f)(f, 3, \"2024-01-15\", DATE(2024,1,1))))", "45292", "Three swaps leave the date in v"),
        ("N(LAMBDA(k, x, IFS(k=1, x, TRUE, DATE(2024,1,1)))(1, \"2024-01-15\"))", "0", "IFS gives the text"),
        ("N(LAMBDA(k, x, CHOOSE(k, x, DATE(2024,3,15)))(2, \"2024-01-15\"))", "45366", "CHOOSE gives date: 45292+31+29+14"),
        ("ISNONTEXT(LAMBDA(k, x, SWITCH(k, 1, x, DATE(2024,1,1)))(1, \"2024-01-15\"))", "FALSE", "SWITCH gives the text; ISNONTEXT of text is FALSE"),
        ("ISNUMBER(LAMBDA(k, x, SWITCH(k, 1, x, DATE(2024,1,1)))(2, \"2024-01-15\"))", "TRUE", "SWITCH default is a date, a number"),
        ("N(LAMBDA(x, x & \"\")(DATE(2024,1,15)))", "0", "& gives text \"45306\"; N of text is 0"),
        ("N(LAMBDA(x, TEXT(x, \"yyyy-mm-dd\"))(DATE(2024,1,15)))", "0", "TEXT gives text; N of text is 0"),
        ("N(LAMBDA(x, IF(TRUE, x) + 0)(\"2024-01-15\"))", "45306", "Arithmetic coerces date text to its serial"),
        ("N(XLOOKUP(\"a\", {\"a\",\"b\"}, {\"2024-01-15\",\"x\"}, DATE(2024,1,1)))", "0", "XLOOKUP matches a text item"),
        ("N(XLOOKUP(\"z\", {\"a\",\"b\"}, {\"2024-01-15\",\"x\"}, DATE(2024,1,1)))", "45292", "XLOOKUP if_not_found is a date"),
        ("N(XLOOKUP(\"z\", {\"a\",\"b\"}, {45306,1}, \"2024-01-15\"))", "0", "XLOOKUP if_not_found is text"),
        ("N(XLOOKUP(\"a\", {\"a\",\"b\"}, {\"2024-01-15\",\"x\"}, DATE(2024,1,15)))", "0", "Matched text, same day as the date fallback"),
        ("N(XLOOKUP(\"a\", {\"a\",\"b\"}, {45306,1}, \"2024-01-15\"))", "45306", "Matched number, same day as the text fallback"),
        ("N(LAMBDA(k, x, XLOOKUP(k, {\"a\"}, {\"b\"}, x))(\"z\", \"2024-01-15\"))", "0", "XLOOKUP in LAMBDA hands on text fallback"),
        ("N(LAMBDA(k, x, XLOOKUP(k, {\"a\"}, {\"2024-01-15\"}, x))(\"z\", DATE(2024,1,1)))", "45292", "XLOOKUP in LAMBDA hands on date fallback"),
    ];

    /// The blind case of E-LAMBDA-BODY-READ-UNEVALUATED where Forge differs
    /// from Excel on purpose: Excel finds no number for a text, so its
    /// XLOOKUP gives the fallback, 45306 to N (the agent's figure). Ruled by
    /// the maintainer on 2026-12-31: date text looked up finds its day
    /// number, as `=` compares a date (ADR-054, decision 1). So the text
    /// "hit" is found, 0 to N, and a day later is not: the fallback, 45306
    #[test]
    fn date_text_looked_up_finds_its_day_number() {
        for (looked_up, expected) in [("2024-01-15", 0.0), ("2024-01-16", 45306.0)] {
            h::is_exactly(
                &format!("N(XLOOKUP(\"{looked_up}\", {{45306}}, {{\"hit\"}}, DATE(2024,1,15)))"),
                expected,
            );
        }
    }

    #[test]
    fn blind_cases_of_a_lambda_body() {
        answers_as_blind(BLIND_LAMBDA_BODY);
    }

    /// Each blind case: a formula, Excel's answer (a number, TRUE or FALSE,
    /// or an error's code) and its source
    fn answers_as_blind(cases: &[(&str, &str, &str)]) {
        for (formula, expected, source) in cases {
            match *expected {
                "TRUE" | "FALSE" => {
                    assert_eq!(
                        h::truth(formula),
                        *expected == "TRUE",
                        "{formula} ({source})"
                    );
                },
                // Forge's "Division by zero" is #DIV/0!, as the blind cases
                // of error_item.rs read it
                "#DIV/0!" => h::fails_with(formula, "Division by zero"),
                code if code.starts_with('#') => h::fails_with(formula, code),
                number => h::is_exactly(formula, number.parse().unwrap()),
            }
        }
    }

    /// Shapes no evaluation reaches, as it refuses them first: a LET with no
    /// arguments, a LAMBDA or LET whose name is no identifier, an INDEX of
    /// nothing; each read without its value is no typed text, or as written
    #[test]
    fn shapes_refused_before_they_are_read() {
        use super::text_in;
        use crate::core::array_calculator::parser::parse;
        use crate::core::array_calculator::tokenizer::tokenize;
        let read = |formula: &str| {
            let tokens = tokenize(formula).unwrap_or_default();
            let expr = parse(tokens).unwrap_or(super::Expr::Number(0.0));
            text_in(&expr, &|_, _| false, false, None)
        };
        assert!(!read("LET()"));
        assert!(!read("INDEX()"));
        assert!(read("LET(1, 2, \"x\")"));
        assert!(read("LAMBDA(1, \"x\")(2)"));
        assert!(!read("LAMBDA()(2)"));
        // a call of what is no LAMBDA written in place
        assert!(!read("(\"x\")(2)"));
        // nor of a function that is no LAMBDA, whose last argument is text
        assert!(!read("IF(TRUE, \"x\", \"y\")(2)"));
        // a LAMBDA's parameter is what it is given, not a name outside
        assert!(read("LAMBDA(y, y)(\"x\")"));
        assert!(!read("LAMBDA(y, y)(DATE(2024,1,15))"));
        // read without evaluating it, IF gives text only when both may
        assert!(read("IF(TRUE, \"a\", \"b\")"));
        assert!(!read("IF(TRUE, \"a\", DATE(2024,1,15))"));
        // and XLOOKUP when its result and its fallback both are, whatever it
        // looks up and where
        assert!(read("XLOOKUP(1, t.k, \"a\", \"b\")"));
        assert!(!read("XLOOKUP(\"k\", t.k, DATE(2024,1,15), \"b\")"));
        assert!(!read("1 + 2"));
        // a value read with the names bound before it, and a name bound by
        // none read as the outer context says (here: no text)
        assert!(read("LET(x, \"a\", y, x, y)"));
        assert!(!read("LAMBDA(y, z)(\"x\")"));
    }

    /// The blind cases of E-N-OF-TEXT-SHAPED-AS-A-DATE: a formula, Excel's
    /// answer (TRUE 1, FALSE 0) and the agent's source for it
    const BLIND_TEXT_AND_DATES: [(&str, f64, &str); 40] = [
        (
            "N(\"2024-01-15\")",
            0.0,
            "maintainer's Excel measurement; N page: text gives 0",
        ),
        (
            "N(DATE(2024,1,15))",
            45306.0,
            "N page: a date gives its serial; 2024-01-01 is 45292, plus 14 days = 45306",
        ),
        (
            "LET(x,\"2024-01-15\",N(x))",
            0.0,
            "maintainer's Excel measurement",
        ),
        (
            "LET(x,DATE(2024,1,15),N(x))",
            45306.0,
            "a real date keeps its serial through LET",
        ),
        (
            "LET(a,\"2024-01-15\",b,a,N(b))",
            0.0,
            "nested LET hands text on as text",
        ),
        (
            "LET(a,DATE(2024,1,15),b,a,N(b))",
            45306.0,
            "nested LET hands the date on as a date",
        ),
        (
            "LET(a,DATE(2024,1,15),b,a&\"\",N(b))",
            0.0,
            "& makes text",
        ),
        (
            "N(INDEX({\"2024-01-15\",\"x\"},1))",
            0.0,
            "maintainer's Excel measurement",
        ),
        (
            "N(IF(TRUE,\"2024-01-15\",0))",
            0.0,
            "IF hands text on as text",
        ),
        (
            "N(IF(TRUE,DATE(2024,1,15),0))",
            45306.0,
            "IF hands a date on as a date",
        ),
        (
            "N(CHOOSE(1,\"2024-01-15\",\"x\"))",
            0.0,
            "CHOOSE hands text on as text",
        ),
        (
            "N(CHOOSE(2,\"x\",DATE(2024,1,15)))",
            45306.0,
            "CHOOSE hands the date on as a date",
        ),
        (
            "N(XLOOKUP(\"a\",{\"a\",\"b\"},{\"2024-01-15\",\"x\"}))",
            0.0,
            "XLOOKUP returns text unchanged",
        ),
        (
            "LAMBDA(y,N(y))(\"2024-01-15\")",
            0.0,
            "text through a LAMBDA parameter stays text",
        ),
        (
            "LAMBDA(y,N(y))(DATE(2024,1,15))",
            45306.0,
            "a date through a LAMBDA parameter stays a date",
        ),
        (
            "N(INDEX(SORT({\"2024-01-15\";\"2024-01-16\"}),1))",
            0.0,
            "SORT of text stays text",
        ),
        (
            "N(INDEX(UNIQUE({\"2024-01-15\";\"2024-01-15\"}),1))",
            0.0,
            "UNIQUE of text stays text",
        ),
        (
            "N(INDEX(FILTER({\"2024-01-15\";\"x\"},{TRUE;FALSE}),1))",
            0.0,
            "FILTER of text stays text",
        ),
        ("N(\"2024-01-1\"&\"5\")", 0.0, "& builds text"),
        (
            "N(LEFT(\"2024-01-15\",10))",
            0.0,
            "a text function returns text",
        ),
        (
            "N(TEXT(DATE(2024,1,15),\"yyyy-mm-dd\"))",
            0.0,
            "TEXT returns text",
        ),
        (
            "N(DATE(2024,1,15)&\"\")",
            0.0,
            "a date joined with & becomes text",
        ),
        (
            "N(EDATE(DATE(2024,1,15),1))",
            45337.0,
            "Feb 15 2024 = 45306 + 31 days of January",
        ),
        (
            "N(EOMONTH(DATE(2024,1,15),0))",
            45322.0,
            "Jan 31 2024 = 45292 + 30",
        ),
        ("ISNUMBER(DATE(2024,1,15))", 1.0, "a date is a number"),
        ("ISNUMBER(\"2024-01-15\")", 0.0, "text"),
        (
            "ISNUMBER(LET(x,\"2024-01-15\",x))",
            0.0,
            "text through LET",
        ),
        ("ISTEXT(DATE(2024,1,15))", 0.0, "a date is not text"),
        ("ISTEXT(\"2024-01-15\")", 1.0, "text"),
        ("ISTEXT(DATE(2024,1,15)&\"\")", 1.0, "& makes text"),
        (
            "ISTEXT(EDATE(DATE(2024,1,15),1))",
            0.0,
            "EDATE returns a date",
        ),
        ("TYPE(DATE(2024,1,15))", 1.0, "TYPE page: number is 1"),
        ("TYPE(\"2024-01-15\")", 2.0, "TYPE page: text is 2"),
        (
            "TYPE(INDEX({\"2024-01-15\",\"x\"},1))",
            2.0,
            "text through INDEX",
        ),
        ("TYPE(TRUE)", 4.0, "TYPE page: logical is 4"),
        ("N(TRUE)", 1.0, "N page"),
        ("N(FALSE)", 0.0, "N page"),
        (
            "N(INDEX({TRUE,2},1))",
            1.0,
            "N page, boolean from an array constant",
        ),
        ("N(1.5)", 1.5, "N page: a number is itself"),
        (
            "YEAR(\"2024-01-15\")",
            2024.0,
            "contrast: YEAR coerces date-shaped text (like DATEVALUE). UNSURE only on ISO format; I believe Excel accepts it",
        ),
    ];

    /// Blind cases of E-N-OF-TEXT-SHAPED-AS-A-DATE, written as they were by
    /// a fresh agent on Sonnet 5.5 from Excel's N, ISNUMBER, ISTEXT and TYPE
    /// pages, the maintainer's measurements and hand counts (2026-12-16);
    /// TRUE and FALSE are read as 1 and 0. Each source is the agent's
    #[test]
    fn blind_cases_of_text_and_dates() {
        // An IS function's answer is a logical value, TRUE read as 1
        for (formula, expected, source) in BLIND_TEXT_AND_DATES {
            if formula.starts_with("IS") {
                assert_eq!(h::truth(formula), expected > 0.5, "{formula} ({source})");
            } else {
                h::is_exactly(formula, expected);
            }
        }
    }
}
