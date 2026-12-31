//! XIRR and XNPV: the functions of cash flows on dates (split from the rest
//! of the financial functions to keep each file under 1,500 lines).

use super::{require_sign_change, solve_rate};
use crate::core::array_calculator::evaluator::{
    evaluate, require_args, require_args_range, typed, EvalContext, EvalError, Expr, Value,
};

/// Excel's last date, 9999-12-31, as a day number.
const LAST_DATE: f64 = 2_958_465.0;

/// A date of XNPV or XIRR as a whole day: an empty cell is day 0, as Excel
/// reads an empty cell (ADR-059), not a pair to leave out (roadmap
/// E-XIRR-DATE-OF-ZERO); text that is not a date is no day.
fn day(date: &Value) -> Option<f64> {
    match date {
        Value::Null => Some(0.0),
        other => Some(other.as_number()?.trunc()),
    }
}

/// The cash flows and dates of XNPV and XIRR. A pair whose cash flow is an
/// empty cell is left out with its date, as `LibreOffice` does for both and
/// Gnumeric for XIRR (ADR-059). Each date is a whole day: Excel truncates
/// the time of day, as `LibreOffice` does. With `strict` (XNPV), text or a
/// logical value typed into either list is #NUM!, as Excel gives, numeric or
/// not; a reference's text is read as it always was (roadmap
/// E-XNPV-TEXT-IS-NUM-ERROR, E-XNPV-LOGICAL-IS-NUM-ERROR).
fn dated_cash_flows(
    name: &str,
    strict: bool,
    values_arg: &Expr,
    dates_arg: &Expr,
    ctx: &EvalContext,
) -> Result<(Vec<f64>, Vec<f64>), EvalError> {
    let dates = match evaluate(dates_arg, ctx)? {
        Value::Array(arr) => arr.into_vec(),
        Value::Number(n) => vec![Value::Number(n)],
        // One empty cell is day 0, and one logical value typed into XNPV is
        // #NUM!, as in a list of dates
        Value::Null => vec![Value::Null],
        Value::Boolean(_) if strict && typed::is_typed(dates_arg, ctx) => {
            return Err(EvalError::new(format!(
                "#NUM!: {name}: a date is a logical value"
            )))
        },
        _ => return Err(EvalError::new(format!("{name} requires dates"))),
    };
    let values = match evaluate(values_arg, ctx)? {
        Value::Array(arr) => arr.into_vec(),
        single => vec![single],
    };
    let is_text_or_logical = |v: &Value| matches!(v, Value::Text(_) | Value::Boolean(_));
    if strict
        && [(&values, values_arg), (&dates, dates_arg)]
            .iter()
            .any(|(list, arg)| list.iter().any(is_text_or_logical) && typed::is_typed(arg, ctx))
    {
        return Err(EvalError::new(format!(
            "#NUM!: {name}: a value or a date is text or a logical value"
        )));
    }
    let (kept_values, kept_dates): (Vec<f64>, Vec<f64>) = if values.len() == dates.len() {
        values
            .iter()
            .zip(&dates)
            .filter(|(v, _)| !matches!(v, Value::Null))
            .filter_map(|(v, d)| Some((v.as_number()?, day(d)?)))
            .unzip()
    } else {
        (
            values.iter().filter_map(Value::as_number).collect(),
            dates.iter().filter_map(day).collect(),
        )
    };
    // Day 0 to 2958465 (9999-12-31) are dates; any other number is not one
    // (a length that differs is the caller's #NUM!, and comes first)
    if kept_values.len() == kept_dates.len()
        && kept_dates.iter().any(|d| !(0.0..=LAST_DATE).contains(d))
    {
        return Err(EvalError::new(format!(
            "#VALUE!: {name}: a date is not valid"
        )));
    }
    Ok((kept_values, kept_dates))
}

/// Evaluate `XIRR`.
pub(super) fn eval_xirr(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args_range(name, args, 2, 3)?;
    let (values, dates) = dated_cash_flows("XIRR", false, &args[0], &args[1], ctx)?;
    if values.len() != dates.len() || values.is_empty() {
        return Err(EvalError::new(
            "XIRR: values and dates must have same length",
        ));
    }
    require_sign_change("XIRR", &values)?;
    let guess = if args.len() > 2 {
        evaluate(&args[2], ctx)?
            .as_cell_number()
            .ok_or_else(|| EvalError::new("XIRR guess must be a number"))?
    } else {
        0.1
    };
    let base_date = dates[0];
    let year_fracs: Vec<f64> = dates.iter().map(|d| (d - base_date) / 365.0).collect();
    let scale: f64 = values.iter().map(|v| v.abs()).sum();
    let rate = solve_rate("XIRR", guess, scale, &|rate| {
        values
            .iter()
            .zip(&year_fracs)
            .map(|(cf, t)| cf / (1.0 + rate).powf(*t))
            .sum()
    })?;
    Ok(Value::Number(rate))
}

/// Evaluate `XNPV`.
pub(super) fn eval_xnpv(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 3)?;
    let rate = evaluate(&args[0], ctx)?
        .as_cell_number()
        .ok_or_else(|| EvalError::new("XNPV requires rate"))?;
    let (values, dates) = dated_cash_flows("XNPV", true, &args[1], &args[2], ctx)?;
    if values.len() != dates.len() || values.is_empty() {
        return Err(EvalError::new(
            "#NUM!: XNPV: values and dates must have same length",
        ));
    }
    // Excel gives an error for a date before the first (measured on iOS
    // 2026-11-19); for the same flows XIRR gives its rate, so it has no check.
    if dates.iter().any(|d| *d < dates[0]) {
        return Err(EvalError::new(
            "#NUM!: XNPV: a date comes before the first date",
        ));
    }
    let base_date = dates[0];
    let mut npv = 0.0;
    for (i, cf) in values.iter().enumerate() {
        let t = (dates[i] - base_date) / 365.0;
        npv += cf / (1.0 + rate).powf(t);
    }
    Ok(Value::Number(npv))
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::eval;
    use super::*;

    use super::super::super::tests::number_in as eval_number;

    // Excel, measured on iOS 2026-11-19: XNPV with a date before the first is an
    // error, while XIRR with the same flows gives its rate (0.23587), unlike what
    // Microsoft's documentation says. 44197 is 2021-01-01, 43831 is 2020-01-01.
    #[test]
    fn test_xnpv_with_a_date_before_the_first_is_num_error() {
        let ctx = EvalContext::new();
        let err = eval("XNPV(0.1, {-100,-50,200}, {44197,43831,44562})", &ctx).unwrap_err();
        assert!(err.message.starts_with("#NUM!"), "{}", err.message);
        assert!(err.message.contains("XNPV"), "{}", err.message);
    }

    #[test]
    fn test_xnpv_with_dates_in_order_or_equal_to_the_first_calculates() {
        let ctx = EvalContext::new();
        let in_order = eval_number("XNPV(0.1, {-50,-100,200}, {43831,44197,44562})", &ctx);
        assert!((in_order - 24.360_745_394_926).abs() < 1e-9, "{in_order}");
        let same_day = eval_number("XNPV(0.1, {-50,-100,200}, {43831,43831,44562})", &ctx);
        assert!(same_day.is_finite(), "{same_day}");
    }

    #[test]
    fn test_xirr_with_a_date_before_the_first_calculates_as_excel_does() {
        let ctx = EvalContext::new();
        let rate = eval_number("XIRR({-100,-50,200}, {44197,43831,44562})", &ctx);
        assert!((rate - 0.235_869_752_954_134).abs() < 1e-9, "{rate}");
    }

    #[test]
    fn test_xirr_without_sign_change_is_error() {
        let ctx = EvalContext::new();
        let err = eval("XIRR(100, 45000)", &ctx).unwrap_err();
        assert!(
            err.message.contains("positive and one negative"),
            "{}",
            err.message
        );
    }

    /// An error in any argument is passed on, and text where a number is
    /// needed is refused
    #[test]
    fn each_argument_is_checked() {
        use super::super::super::tests::each_argument;
        let (flows, dates) = ("{-100, 200}", "{44197, 44562}");
        each_argument(
            "XIRR",
            &[
                (flows, None),
                (dates, Some("XIRR requires dates")),
                ("0.1", Some("XIRR guess must be a number")),
            ],
        );
        each_argument(
            "XNPV",
            &[
                ("0.1", Some("XNPV requires rate")),
                (flows, None),
                (dates, Some("XNPV requires dates")),
            ],
        );
    }

    /// A flow or a date that is not a number is left out with its pair when
    /// the two lists are as long as each other, and on its own when they are
    /// not; what is left must pair up. 44197 is 2021-01-01 and 44562 is
    /// 2022-01-01, a year of 365 days, so 100 that becomes 200 is 100%.
    #[test]
    fn flows_and_dates_that_are_not_numbers() {
        use super::super::super::tests::{fails_with, is_exactly};
        is_exactly("XIRR({-100, \"a\", 200}, {44197, 44300, 44562})", 1.0);
        is_exactly("XIRR({-100, 50, 200}, {44197, \"x\", 44562})", 1.0);
        is_exactly("XIRR({-100, \"a\", 200}, {44197, 44562})", 1.0);
        is_exactly("XIRR({-100, 200}, {44197, \"x\", 44562})", 1.0);
        fails_with(
            "XIRR({-100, 200}, {44197, 44300, 44562})",
            "XIRR: values and dates must have same length",
        );
        fails_with(
            "XNPV(0.1, {-100, 200}, {44197, 44300, 44562})",
            "XNPV: values and dates must have same length",
        );
        fails_with(
            "XIRR({-100, 50, -100}, {44197, 44300, 44562})",
            "XIRR did not converge",
        );
    }

    /// A date's time of day is dropped, as Excel and `LibreOffice` do: the
    /// fractional dates give what their whole days give (`LibreOffice` 24.2,
    /// 2026-12-07: 123.673485967771 and 0.188443), on both ways the flows
    /// and dates are paired
    #[test]
    fn a_date_is_a_whole_day() {
        let ctx = EvalContext::new();
        let dates = "{45292.7, 45658.2, 46023.9}";
        let whole = "{45292, 45658, 46023}";
        for (flows, days) in [
            ("{-1000, 600, 700}", dates),
            ("{-1000, 600, 700, \"a\"}", dates),
        ] {
            let npv = eval(&format!("XNPV(0.1, {flows}, {days})"), &ctx);
            if flows.contains('a') {
                assert!(
                    matches!(&npv, Err(e) if e.message.contains("#NUM!")),
                    "{npv:?}"
                );
            } else {
                let npv = eval_number(&format!("XNPV(0.1, {flows}, {days})"), &ctx);
                assert!((npv - 123.673_485_967_771).abs() < 1e-9, "{npv}");
            }
            let rate = eval_number(&format!("XIRR({flows}, {days})"), &ctx);
            assert!((rate - 0.188_443).abs() < 1e-6, "{rate}");
            let same = eval_number(&format!("XIRR({flows}, {whole})"), &ctx);
            assert_eq!(rate.to_bits(), same.to_bits());
        }
        // A second flow later on the first day is on the first day, not
        // before it
        let same_day = eval_number("XNPV(0.1, {-1, 2}, {45292.7, 45292.2})", &ctx);
        assert!((same_day - 1.0).abs() < 1e-12, "{same_day}");
    }

    /// Excel for iPhone (the maintainer's, 2026-12-12, `excel_asked.py` rows 50
    /// to 52) gives #NUM! for text among the values or dates of XNPV, numeric
    /// or not; XIRR reads numeric text, and flows of one sign calculate
    /// (rows 48, 49, 53). Roadmap E-XNPV-TEXT-IS-NUM-ERROR
    #[test]
    fn xnpv_with_text_among_its_values_or_dates_is_num_error() {
        let ctx = EvalContext::new();
        for f in [
            "XNPV(0.1,{-1000,\"600\"},{45000,45182})",
            "XNPV(0.1,{-1000,600},{45000,\"2023-09-13\"})",
            "XNPV(0.1,{-1000,\"a\",600},{45000,45100,45182})",
            "XNPV(0.1,\"600\",45000)",
        ] {
            let got = eval(f, &ctx);
            assert!(
                matches!(&got, Err(e) if e.message.contains("#NUM!")),
                "{f}: {got:?}"
            );
        }
        let flows = eval_number("XNPV(0.1,{100,100},{45000,45365})", &ctx);
        assert!((flows - 190.909_090_909_091).abs() < 1e-9, "{flows}");
        let one = eval_number("XNPV(0.1,100,45000)", &ctx);
        assert!((one - 100.0).abs() < 1e-12, "{one}");
        // A reference's text is read as before: the date column of a model
        let mut ctx = EvalContext::new();
        let mut table = std::collections::HashMap::new();
        table.insert(
            "v".to_string(),
            vec![Value::Number(-1000.0), Value::Number(600.0)],
        );
        table.insert(
            "d".to_string(),
            vec![
                Value::Text("2023-01-01".into()),
                Value::Text("2023-07-02".into()),
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );
        let npv = eval_number("XNPV(0.1, t.v, t.d)", &ctx);
        assert!(
            (npv - (-1000.0 + 600.0 / 1.1_f64.powf(182.0 / 365.0))).abs() < 1e-9,
            "{npv}"
        );
        let ctx = EvalContext::new();
        let xirr = eval_number("XIRR({-1000,\"1100\"},{45000,45365})", &ctx);
        assert!((xirr - 0.1).abs() < 1e-9, "{xirr}");
    }

    /// Blind cases written by a fresh agent from Excel's XNPV page and the measured text rule, as it wrote them; the last is the page's example, 2 decimals (roadmap E-XNPV-TEXT-IS-NUM-ERROR).
    #[test]
    fn blind_cases_of_xnpv() {
        let ctx = EvalContext::new();
        let cases: Vec<(&str, Result<f64, &str>)> = vec![
            ("XNPV(0.1,{100},{40000})", Ok(100.0)),
            ("XNPV(0.25,{-100,250},{40000,40365})", Ok(100.0)),
            ("XNPV(0,{-100,50,70},{40000,40100,40500})", Ok(20.0)),
            ("XNPV(-0.5,{0,100},{40000,40365})", Ok(200.0)),
            ("XNPV(0.25,{-100,-125},{40000,40365})", Ok(-200.0)),
            ("XNPV(0.25,{0,125},{40000.9,40365.7})", Ok(100.0)),
            ("XNPV(0.1,{1,2,3},{40000,40100})", Err("#NUM!")),
            ("XNPV(0.1,{-100,50},{40000,39999})", Err("#NUM!")),
            ("XNPV(0.1,{-100,\"a\"},{40000,40100})", Err("#NUM!")),
            ("XNPV(0.1,{-100,50},{40000,\"a\"})", Err("#NUM!")),
            ("XNPV(0,{1,2},{40000,2958466})", Err("#VALUE!")),
            ("XNPV(0,{1,2},{1,2958465})", Ok(3.0)),
            (
                "XNPV(0.09,{-10000,2750,4250,3250,2750},{39448,39508,39751,39859,39904})",
                Ok(2086.65),
            ),
        ];
        for (formula, want) in cases {
            let got = eval(formula, &ctx)
                .map(|v| v.as_number())
                .map_err(|e| e.to_string());
            match want {
                Ok(w) => assert!(
                    got.clone()
                        .ok()
                        .flatten()
                        .is_some_and(|g| (g - w).abs() <= w.abs().mul_add(1e-12, 0.005)),
                    "{formula}: {got:?} want {w}"
                ),
                Err(code) => assert!(
                    got.as_ref().err().is_some_and(|e| e.contains(code)),
                    "{formula}: {got:?} want {code}"
                ),
            }
        }
    }

    /// Excel's XNPV and XIRR pages: 'If any number in dates is not a valid
    /// date, XNPV returns the #VALUE! error value' (the XIRR page says the
    /// same). Day 0 to 2958465 (9999-12-31) are valid; a time of day is
    /// dropped first. Roadmap E-XNPV-TEXT-IS-NUM-ERROR
    #[test]
    fn a_date_that_is_not_valid_is_value_error() {
        let ctx = EvalContext::new();
        for f in [
            "XNPV(0,{1,2},{40000,2958466})",
            "XNPV(0,{1,2},{40000,-1})",
            "XIRR({-100,200},{40000,2958466})",
            "XIRR({-100,200},{-1,40365})",
        ] {
            let got = eval(f, &ctx);
            assert!(
                matches!(&got, Err(e) if e.message.contains("#VALUE!")),
                "{f}: {got:?}"
            );
        }
        // A length that differs is that error, whatever the dates
        let short = eval("XNPV(0.1,{1,2,3},{40000,2958466})", &ctx);
        assert!(
            matches!(&short, Err(e) if e.message.contains("#NUM!")),
            "{short:?}"
        );
        let last = eval_number("XNPV(0,{1,2},{40000,2958465.9})", &ctx);
        assert!((last - 3.0).abs() < 1e-12, "{last}");
        let first = eval_number("XNPV(0,{1,2},{0,40000})", &ctx);
        assert!((first - 3.0).abs() < 1e-12, "{first}");
    }

    /// An empty cell among XIRR's dates is day 0, as Excel reads an empty
    /// cell (ADR-059), not a pair to leave out. The audit's case
    /// (`validation/sweep/excelin.py`): flows -100, 30, 40, 50, 20 on days 4,
    /// (empty), 9, 2, 7. With the empty day 0 the sum of
    /// `cf / (1 + r)^((d - 4) / 365)` is
    /// `-100 + 30 x^(4/365) + 40 x^(-5/365) + 50 x^(2/365) + 20 x^(-3/365)`,
    /// with `x = 1 + r`: 40 at r = 0, and its least over r above -1 is
    /// 39.5647 at r = 2959 (Python, on 40,000 rates from just above -1 to
    /// 1E300), so there is no root and Excel's answer is `#NUM!`, as
    /// `LibreOffice`'s and Gnumeric's are. Forge left the pair out and found the
    /// root of the four flows left, 25753403127471000. The maintainer's Excel
    /// gives `#NUM!` for the same flows with the 0 typed
    /// (`excel_asked.py` row 73). Roadmap E-XIRR-DATE-OF-ZERO
    #[test]
    fn xirr_reads_an_empty_date_as_day_zero() {
        let mut ctx = EvalContext::new();
        let mut table = std::collections::HashMap::new();
        table.insert(
            "cf".to_string(),
            [-100.0, 30.0, 40.0, 50.0, 20.0]
                .into_iter()
                .map(Value::Number)
                .collect::<Vec<_>>(),
        );
        table.insert(
            "ve".to_string(),
            vec![
                Value::Number(4.0),
                Value::Null,
                Value::Number(9.0),
                Value::Number(2.0),
                Value::Number(7.0),
            ],
        );
        ctx.tables.insert(
            "e".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );
        for f in [
            "XIRR(e.cf, e.ve, 0.1)",
            "XIRR(e.cf, e.ve)",
            "XIRR({-100,30,40,50,20},{45306,0,45473,45536,45672})",
        ] {
            let got = eval(f, &ctx);
            assert!(
                matches!(&got, Err(e) if e.message.contains("#NUM!")),
                "{f}: {got:?}"
            );
        }
        // XNPV reads the same day 0: at a rate of 0 the answer is the plain
        // sum, -1 + 2 = 1 by hand, where leaving the pair out gave 2; and an
        // empty day after the first is before it, #NUM!
        let mut table = std::collections::HashMap::new();
        table.insert(
            "first".to_string(),
            vec![Value::Null, Value::Number(45000.0)],
        );
        table.insert(
            "later".to_string(),
            vec![Value::Number(45000.0), Value::Null],
        );
        table.insert("flag".to_string(), vec![Value::Boolean(true), Value::Null]);
        ctx.tables.insert(
            "z".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );
        let npv = eval_number("XNPV(0, {-1, 2}, z.first)", &ctx);
        assert!((npv - 1.0).abs() < 1e-12, "{npv}");
        let one = eval_number("XNPV(0.1, 100, INDEX(z.first, 1))", &ctx);
        assert!((one - 100.0).abs() < 1e-12, "{one}");
        let typed = eval("XNPV(0.1, -100, TRUE)", &ctx);
        assert!(
            matches!(&typed, Err(e) if e.message.contains("#NUM!")),
            "{typed:?}"
        );
        // Only XNPV's typed logical date is #NUM!; XIRR's, and a logical
        // value from a reference, are no date, as before
        for f in ["XIRR(-100, TRUE)", "XNPV(0.1, 100, INDEX(z.flag, 1))"] {
            let got = eval(f, &ctx);
            assert!(
                matches!(&got, Err(e) if e.message.contains("requires dates")
                    && !e.message.contains("#NUM!")),
                "{f}: {got:?}"
            );
        }
        let later = eval("XNPV(0, {-1, 2}, z.later)", &ctx);
        assert!(
            matches!(&later, Err(e) if e.message.contains("#NUM!")),
            "{later:?}"
        );
    }

    /// Excel for iPhone (the maintainer's): a logical value typed among
    /// XNPV's values or dates is #NUM!, as text is.
    /// XNPV(0.1,{-100,TRUE,40},{45306,45366,45473}) (2026-12-13,
    /// `excel_asked.py` row 76), XNPV(0.1,{-1000,TRUE},{45000,45182}) and
    /// XNPV(0.1,{-1000,600},{45000,TRUE}) (2026-12-16). Roadmap
    /// E-XNPV-LOGICAL-IS-NUM-ERROR and E-MODE-XNPV-TYPED-LOGICAL
    #[test]
    fn xnpv_with_a_logical_value_among_its_values_or_dates_is_num_error() {
        let ctx = EvalContext::new();
        for f in [
            "XNPV(0.1,{-100,TRUE,40},{45306,45366,45473})",
            "XNPV(0.1,{-1000,TRUE},{45000,45182})",
            "XNPV(0.1,{-1000,600},{45000,TRUE})",
            "XNPV(0.1,{-1000,FALSE,600},{45000,45100,45182})",
        ] {
            let got = eval(f, &ctx);
            assert!(
                matches!(&got, Err(e) if e.message.contains("#NUM!")),
                "{f}: {got:?}"
            );
        }
    }

    /// Blind cases written by a fresh agent (another model) from the roadmap items, Excel's documented rules and the maintainer's measurements, never the diff, as it wrote them, each with its source (roadmap E-XIRR-DATE-OF-ZERO, E-XNPV-LOGICAL-IS-NUM-ERROR, E-DDB-VDB-NOT-POSITIVE, E-MODE-XNPV-TYPED-LOGICAL)
    #[test]
    fn blind_cases_of_xirr() {
        let mut ctx = EvalContext::new();
        let mut table = std::collections::HashMap::new();
        table.insert(
            "a".to_string(),
            vec![Value::Number(-1000.0), Value::Number(1100.0)],
        );
        table.insert("b".to_string(), vec![Value::Number(45000.0), Value::Null]);
        table.insert(
            "x".to_string(),
            vec![Value::Number(-1000.0), Value::Null, Value::Number(1100.0)],
        );
        table.insert(
            "y".to_string(),
            vec![
                Value::Number(45000.0),
                Value::Number(45100.0),
                Value::Number(45365.0),
            ],
        );
        ctx.tables.insert(
            "c".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );
        let cases: Vec<(&str, Result<f64, &str>, &str)> = vec![
            (
                "XIRR({-100,-50,200},{44197,43831,44562})",
                Ok(0.235_869_752_954_134),
                "Excel measured (date before first calculates normally)",
            ),
            (
                "XIRR({-100,30,40,50,20},{45306,0,45473,45536,45672})",
                Err("#NUM!"),
                "Excel measured",
            ),
            (
                "XIRR({-1000,1100},{45000,45365})",
                Ok(0.1),
                "derivation: 365 days, 1100/1000 = 1.1^1",
            ),
            (
                "XIRR({-1000,1210},{45000,45730})",
                Ok(0.1),
                "derivation: 730 days = 2 years, 1.21^(1/2)-1",
            ),
            (
                "XIRR({-1000,1100},{45000.9,45365.2})",
                Ok(0.1),
                "rule 1: dates truncated to 45000 and 45365",
            ),
            (
                "XIRR({-100,110},{45000,2958466})",
                Err("#VALUE!"),
                "rule 1: date above 2958465",
            ),
            (
                "XIRR({-100,110},{-1,45000})",
                Err("#VALUE!"),
                "rule 1: date below 0",
            ),
            (
                "XIRR({100,200},{45000,45365})",
                Err("#NUM!"),
                "rule 1: no sign change, no rate gives 0",
            ),
            (
                "XIRR({-100,110},{2958465,2958465})",
                Err("#NUM!"),
                "derivation: all days equal gives -100+110 = 10 for every r, never 0",
            ),
            (
                "XIRR(c.a,c.b)",
                Ok(-0.000_772_772_715_661),
                "rule 1: empty date read as day 0; Python: (1000/1100)^(365/45000)-1",
            ),
            (
                "XIRR(c.x,c.y)",
                Ok(0.1),
                "rule 1: pair with empty value left out with its date",
            ),
        ];
        check_blind(&ctx, &cases);
    }

    /// The blind cases of XNPV, by the same agent, as it wrote them
    #[test]
    fn blind_cases_of_xnpv_and_logical_values() {
        let ctx = EvalContext::new();
        let cases: Vec<(&str, Result<f64, &str>, &str)> = vec![
            (
                "XNPV(0.1,{-1000,1100},{45000,45365})",
                Ok(0.0),
                "derivation: -1000+1100/1.1 = 0, Python gave -1.1e-13",
            ),
            (
                "XNPV(0.1,{100,110},{45000,45365})",
                Ok(200.0),
                "derivation: 100+110/1.1",
            ),
            (
                "XNPV(0,{-100,50,60},{45000,45100,45200})",
                Ok(10.0),
                "derivation: rate 0, plain sum",
            ),
            (
                "XNPV(0.1,{-100,50,60},{45000,45100,45200})",
                Ok(5.658_211_499_566_42),
                "Python: -100+50/1.1^(100/365)+60/1.1^(200/365)",
            ),
            (
                "XNPV(0.1,{-100,TRUE,40},{45306,45366,45473})",
                Err("#NUM!"),
                "Excel measured",
            ),
            (
                "XNPV(0.1,{-1000,TRUE},{45000,45182})",
                Err("#NUM!"),
                "Excel measured",
            ),
            (
                "XNPV(0.1,{-1000,600},{45000,TRUE})",
                Err("#NUM!"),
                "Excel measured",
            ),
            (
                "XNPV(0.1,{-1000,\"a\"},{45000,45182})",
                Err("#NUM!"),
                "rule 2: text in array",
            ),
            (
                "XNPV(0.1,{-100,50},{45000,44999})",
                Err("#NUM!"),
                "rule 2: date before first",
            ),
            (
                "XNPV(0.1,{-100,50,60},{45000,45100})",
                Err("#NUM!"),
                "rule 2: length mismatch",
            ),
        ];
        check_blind(&ctx, &cases);
    }

    /// Each blind case gives its figure, within 1E-9 relative, or its error
    fn check_blind(ctx: &EvalContext, cases: &[(&str, Result<f64, &str>, &str)]) {
        for (formula, want, source) in cases {
            let got = eval(formula, ctx)
                .map(|v| v.as_number())
                .map_err(|e| e.to_string());
            match want {
                Ok(w) => assert!(
                    got.clone()
                        .ok()
                        .flatten()
                        .is_some_and(|g| (g - w).abs() <= w.abs().max(1.0) * 1e-9),
                    "{formula} ({source}): {got:?} want {w}"
                ),
                Err(code) => assert!(
                    got.as_ref().err().is_some_and(|e| e.contains(code)),
                    "{formula} ({source}): {got:?} want {code}"
                ),
            }
        }
    }
}
