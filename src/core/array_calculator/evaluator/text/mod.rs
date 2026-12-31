//! Text functions: CONCAT, UPPER, LOWER, TRIM, LEN, LEFT, RIGHT, MID, REPT, TEXT, VALUE, FIND, SEARCH, REPLACE, SUBSTITUTE
//!
//! Functions: CONCAT, LEFT, RIGHT, MID, REPT, LEN, UPPER, LOWER, TRIM, CONCATENATE, TEXT, VALUE, FIND, SEARCH, REPLACE, SUBSTITUTE

mod case;
mod concat;
pub mod convert;
mod length;
pub mod number_format;
pub mod possible_date;
mod replace;
mod search;

use super::{number_or, EvalContext, EvalError, Expr, Value};
use num_traits::ToPrimitive;

/// A number of characters or a position given to a text function, made a
/// whole number toward zero as Excel does. Below `least` (0 for a count, 1 for
/// a position) it is #VALUE!, as in Excel.
pub(super) fn whole_arg(
    name: &str,
    what: &str,
    arg: &Expr,
    ctx: &EvalContext,
    default: f64,
    least: f64,
) -> Result<usize, EvalError> {
    let n = number_or(arg, ctx, default)?.trunc();
    if n.is_nan() || n < least {
        return Err(EvalError::new(format!(
            "#VALUE!: {name}: {what} {n} is below {least}"
        )));
    }
    // At most 1e9: past what any text holds, and what a usize holds
    Ok(n.min(1e9).to_usize().unwrap_or(0))
}

/// Try to evaluate a text function. Returns None if function not recognized.
pub fn try_evaluate(
    name: &str,
    args: &[Expr],
    ctx: &EvalContext,
) -> Result<Option<Value>, EvalError> {
    let result = match name {
        // ═══════════════════════════════════════════════════════════════════════════
        // ═══════════════════════════════════════════════════════════════════════════
        "UPPER" => case::eval_upper(args, ctx)?,
        "LOWER" => case::eval_lower(args, ctx)?,
        "TRIM" => case::eval_trim(args, ctx)?,
        "EXACT" => case::eval_exact(args, ctx)?,

        "LEN" => length::eval_len(args, ctx)?,
        "LEFT" => length::eval_left(args, ctx)?,
        "RIGHT" => length::eval_right(args, ctx)?,
        "MID" => length::eval_mid(args, ctx)?,

        "CONCAT" => concat::eval_concat(args, ctx)?,
        "REPT" => concat::eval_rept(args, ctx)?,
        "TEXTJOIN" => concat::eval_textjoin(args, ctx)?,

        // ═══════════════════════════════════════════════════════════════════════════
        // ═══════════════════════════════════════════════════════════════════════════
        "CONCATENATE" => concat::eval_concatenate(args, ctx)?,

        "TEXT" => convert::eval_text(args, ctx)?,

        "VALUE" => convert::eval_value(args, ctx)?,

        "DATEVALUE" => convert::eval_datevalue(args, ctx)?,

        "FIND" => search::eval_find(args, ctx)?,

        "SEARCH" => search::eval_search(args, ctx)?,

        "REPLACE" => replace::eval_replace(args, ctx)?,

        "SUBSTITUTE" => replace::eval_substitute(args, ctx)?,

        _ => return Ok(None),
    };

    Ok(Some(result))
}

#[cfg(test)]
mod tests {
    use super::super::tests::eval;
    use super::*;

    #[test]
    fn test_text_functions() {
        let ctx = EvalContext::new();
        assert_eq!(
            eval("UPPER(\"hello\")", &ctx).unwrap(),
            Value::Text("HELLO".to_string())
        );
        assert_eq!(
            eval("LOWER(\"HELLO\")", &ctx).unwrap(),
            Value::Text("hello".to_string())
        );
        assert_eq!(
            eval("CONCAT(\"a\", \"b\", \"c\")", &ctx).unwrap(),
            Value::Text("abc".to_string())
        );
        assert_eq!(eval("LEN(\"hello\")", &ctx).unwrap(), Value::Number(5.0));
        assert_eq!(
            eval("LEFT(\"hello\", 2)", &ctx).unwrap(),
            Value::Text("he".to_string())
        );
        assert_eq!(
            eval("RIGHT(\"hello\", 2)", &ctx).unwrap(),
            Value::Text("lo".to_string())
        );
        assert_eq!(
            eval("MID(\"hello\", 2, 3)", &ctx).unwrap(),
            Value::Text("ell".to_string())
        );
    }

    #[test]
    fn test_trim() {
        let ctx = EvalContext::new();
        assert_eq!(
            eval("TRIM(\"  hello  \")", &ctx).unwrap(),
            Value::Text("hello".to_string())
        );
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // EXTENDED TEXT FUNCTIONS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_text() {
        let ctx = EvalContext::new();
        // Percentage format
        assert_eq!(
            eval("TEXT(0.25, \"0%\")", &ctx).unwrap(),
            Value::Text("25%".to_string())
        );
        // Currency format
        assert_eq!(
            eval("TEXT(1234.5, \"$0.00\")", &ctx).unwrap(),
            Value::Text("$1234.50".to_string())
        );
        // Fixed decimal
        assert_eq!(
            eval("TEXT(3.14159, \"0.00\")", &ctx).unwrap(),
            Value::Text("3.14".to_string())
        );
    }

    #[test]
    fn test_value() {
        let ctx = EvalContext::new();
        assert_eq!(eval("VALUE(\"123\")", &ctx).unwrap(), Value::Number(123.0));
        assert_eq!(
            eval("VALUE(\"  45.67  \")", &ctx).unwrap(),
            Value::Number(45.67)
        );
        assert_eq!(
            eval("VALUE(\"1,234\")", &ctx).unwrap(),
            Value::Number(1234.0)
        );
    }

    #[test]
    fn test_value_error() {
        let ctx = EvalContext::new();
        assert!(eval("VALUE(\"abc\")", &ctx).is_err());
    }

    #[test]
    fn test_find() {
        let ctx = EvalContext::new();
        // Basic find
        assert_eq!(
            eval("FIND(\"l\", \"hello\")", &ctx).unwrap(),
            Value::Number(3.0)
        );
        // With start position
        assert_eq!(
            eval("FIND(\"l\", \"hello\", 4)", &ctx).unwrap(),
            Value::Number(4.0)
        );
    }

    #[test]
    fn test_find_not_found() {
        let ctx = EvalContext::new();
        assert!(eval("FIND(\"x\", \"hello\")", &ctx).is_err());
    }

    #[test]
    fn test_search() {
        let ctx = EvalContext::new();
        // Case insensitive
        assert_eq!(
            eval("SEARCH(\"L\", \"hello\")", &ctx).unwrap(),
            Value::Number(3.0)
        );
        assert_eq!(
            eval("SEARCH(\"HELLO\", \"hello world\")", &ctx).unwrap(),
            Value::Number(1.0)
        );
    }

    #[test]
    fn test_replace() {
        let ctx = EvalContext::new();
        // REPLACE(old_text, start, num_chars, new_text)
        assert_eq!(
            eval("REPLACE(\"hello\", 1, 2, \"XX\")", &ctx).unwrap(),
            Value::Text("XXllo".to_string())
        );
        assert_eq!(
            eval("REPLACE(\"hello\", 3, 2, \"XXX\")", &ctx).unwrap(),
            Value::Text("heXXXo".to_string())
        );
    }

    #[test]
    fn test_substitute() {
        let ctx = EvalContext::new();
        // Replace all occurrences
        assert_eq!(
            eval("SUBSTITUTE(\"hello\", \"l\", \"X\")", &ctx).unwrap(),
            Value::Text("heXXo".to_string())
        );
        // Replace specific occurrence
        assert_eq!(
            eval("SUBSTITUTE(\"hello\", \"l\", \"X\", 1)", &ctx).unwrap(),
            Value::Text("heXlo".to_string())
        );
        assert_eq!(
            eval("SUBSTITUTE(\"hello\", \"l\", \"X\", 2)", &ctx).unwrap(),
            Value::Text("helXo".to_string())
        );
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // EDGE CASE TESTS FOR STRING OPERATIONS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_len_concatenated_strings() {
        // LEN("Hello" & " " & "World") = 11
        let ctx = EvalContext::new();
        assert_eq!(
            eval("LEN(CONCAT(\"Hello\", \" \", \"World\"))", &ctx).unwrap(),
            Value::Number(11.0)
        );
    }

    #[test]
    fn test_len_empty_string() {
        // LEN("") = 0
        let ctx = EvalContext::new();
        assert_eq!(eval("LEN(\"\")", &ctx).unwrap(), Value::Number(0.0));
    }

    #[test]
    fn test_len_single_space() {
        // LEN(" ") = 1
        let ctx = EvalContext::new();
        assert_eq!(eval("LEN(\" \")", &ctx).unwrap(), Value::Number(1.0));
    }

    #[test]
    fn test_left_empty_string_with_count() {
        // LEFT("", 5) returns empty string, LEN = 0
        let ctx = EvalContext::new();
        assert_eq!(
            eval("LEN(LEFT(\"\", 5))", &ctx).unwrap(),
            Value::Number(0.0)
        );
    }

    #[test]
    fn test_right_empty_string_with_count() {
        // RIGHT("", 5) returns empty string, LEN = 0
        let ctx = EvalContext::new();
        assert_eq!(
            eval("LEN(RIGHT(\"\", 5))", &ctx).unwrap(),
            Value::Number(0.0)
        );
    }

    #[test]
    fn test_mid_substring_first_two_chars() {
        // MID("test", 1, 2) = "te", LEN = 2
        let ctx = EvalContext::new();
        assert_eq!(
            eval("MID(\"test\", 1, 2)", &ctx).unwrap(),
            Value::Text("te".to_string())
        );
        assert_eq!(
            eval("LEN(MID(\"test\", 1, 2))", &ctx).unwrap(),
            Value::Number(2.0)
        );
    }

    #[test]
    fn test_mid_substring_second_two_chars() {
        // MID("test", 2, 2) = "es", LEN = 2
        let ctx = EvalContext::new();
        assert_eq!(
            eval("MID(\"test\", 2, 2)", &ctx).unwrap(),
            Value::Text("es".to_string())
        );
        assert_eq!(
            eval("LEN(MID(\"test\", 2, 2))", &ctx).unwrap(),
            Value::Number(2.0)
        );
    }

    #[test]
    fn test_trim_with_internal_spaces() {
        // Excel TRIM: removes leading/trailing AND collapses internal spaces to single
        // TRIM("  a  b  ") = "a b" with 3 characters
        let ctx = EvalContext::new();
        assert_eq!(
            eval("TRIM(\"  a  b  \")", &ctx).unwrap(),
            Value::Text("a b".to_string())
        );
        assert_eq!(
            eval("LEN(TRIM(\"  a  b  \"))", &ctx).unwrap(),
            Value::Number(3.0)
        );
    }

    #[test]
    fn test_trim_only_spaces() {
        // TRIM("   ") = "", LEN = 0
        let ctx = EvalContext::new();
        assert_eq!(
            eval("TRIM(\"   \")", &ctx).unwrap(),
            Value::Text(String::new())
        );
        assert_eq!(
            eval("LEN(TRIM(\"   \"))", &ctx).unwrap(),
            Value::Number(0.0)
        );
    }

    #[test]
    fn test_upper_lowercase_abc() {
        // UPPER("abc") = "ABC", LEN = 3
        let ctx = EvalContext::new();
        assert_eq!(
            eval("UPPER(\"abc\")", &ctx).unwrap(),
            Value::Text("ABC".to_string())
        );
        assert_eq!(
            eval("LEN(UPPER(\"abc\"))", &ctx).unwrap(),
            Value::Number(3.0)
        );
    }

    #[test]
    fn test_lower_uppercase_abc() {
        // LOWER("ABC") = "abc", LEN = 3
        let ctx = EvalContext::new();
        assert_eq!(
            eval("LOWER(\"ABC\")", &ctx).unwrap(),
            Value::Text("abc".to_string())
        );
        assert_eq!(
            eval("LEN(LOWER(\"ABC\"))", &ctx).unwrap(),
            Value::Number(3.0)
        );
    }

    #[test]
    fn test_concat_two_strings() {
        // CONCAT("ab", "cd") = "abcd", LEN = 4
        let ctx = EvalContext::new();
        assert_eq!(
            eval("CONCAT(\"ab\", \"cd\")", &ctx).unwrap(),
            Value::Text("abcd".to_string())
        );
        assert_eq!(
            eval("LEN(CONCAT(\"ab\", \"cd\"))", &ctx).unwrap(),
            Value::Number(4.0)
        );
    }

    #[test]
    fn test_rept_single_char_five_times() {
        // REPT("x", 5) = "xxxxx", LEN = 5
        let ctx = EvalContext::new();
        assert_eq!(
            eval("REPT(\"x\", 5)", &ctx).unwrap(),
            Value::Text("xxxxx".to_string())
        );
        assert_eq!(
            eval("LEN(REPT(\"x\", 5))", &ctx).unwrap(),
            Value::Number(5.0)
        );
    }

    #[test]
    fn test_rept_two_char_three_times() {
        // REPT("ab", 3) = "ababab", LEN = 6
        let ctx = EvalContext::new();
        assert_eq!(
            eval("REPT(\"ab\", 3)", &ctx).unwrap(),
            Value::Text("ababab".to_string())
        );
        assert_eq!(
            eval("LEN(REPT(\"ab\", 3))", &ctx).unwrap(),
            Value::Number(6.0)
        );
    }

    #[test]
    fn test_left_hello_three_chars() {
        // LEFT("Hello", 3) = "Hel", LEN = 3
        let ctx = EvalContext::new();
        assert_eq!(
            eval("LEFT(\"Hello\", 3)", &ctx).unwrap(),
            Value::Text("Hel".to_string())
        );
        assert_eq!(
            eval("LEN(LEFT(\"Hello\", 3))", &ctx).unwrap(),
            Value::Number(3.0)
        );
    }

    #[test]
    fn test_right_hello_three_chars() {
        // RIGHT("Hello", 3) = "llo", LEN = 3
        let ctx = EvalContext::new();
        assert_eq!(
            eval("RIGHT(\"Hello\", 3)", &ctx).unwrap(),
            Value::Text("llo".to_string())
        );
        assert_eq!(
            eval("LEN(RIGHT(\"Hello\", 3))", &ctx).unwrap(),
            Value::Number(3.0)
        );
    }

    /// Wrong answers found by sweeping the statistical, lookup, math and text
    /// functions against Gnumeric and `LibreOffice` (`validation/sweep`), each pinned
    /// to what both engines give, or to Excel's documentation where they differ.
    mod sweep {
        use crate::core::array_calculator::evaluator::tests as h;

        #[test]
        fn text_arguments_out_of_range_are_value_errors() {
            h::sweep_fails("LEFT(\"hello\", -1)", "#VALUE!");
            h::sweep_fails("RIGHT(\"hello\", -1)", "#VALUE!");
            h::sweep_fails("MID(\"hello\", 0, 2)", "#VALUE!");
            h::sweep_fails("MID(\"hello\", 1, -1)", "#VALUE!");
            h::sweep_fails("REPT(\"ab\", -1)", "#VALUE!");
            h::sweep_fails("REPLACE(\"hello\", 0, 1, \"Z\")", "#VALUE!");
            h::sweep_fails("SUBSTITUTE(\"hello\", \"l\", \"L\", 0)", "#VALUE!");
            assert_eq!(h::sweep_text("REPLACE(\"hello\", 20, 2, \"Q\")"), "helloQ"); // panicked before
            assert_eq!(h::sweep_text("MID(\"hello\", 2.9, 2.5)"), "el");
        }
    }

    /// A count of characters is cut to a whole number and held to 1e9
    #[test]
    fn a_count_of_characters_is_whole_and_held() {
        use crate::core::array_calculator::evaluator::tests as h;
        assert_eq!(h::text("LEFT(\"abc\", 1E+20)"), "abc");
        assert_eq!(h::text("LEFT(\"abc\", 1.9)"), "a");
        assert_eq!(h::text("MID(\"abc\", 2.9, 1E+20)"), "bc");
    }
}
