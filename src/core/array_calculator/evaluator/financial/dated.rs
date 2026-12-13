//! XIRR and XNPV: the functions of cash flows on dates (split from the rest
//! of the financial functions to keep each file under 1,500 lines).

use super::{require_sign_change, solve_rate};
use crate::core::array_calculator::evaluator::{
    evaluate, require_args, require_args_range, typed, EvalContext, EvalError, Expr, Value,
};

/// Excel's last date, 9999-12-31, as a day number.
const LAST_DATE: f64 = 2_958_465.0;

/// The cash flows and dates of XNPV and XIRR. A pair whose cash flow is an
/// empty cell is left out with its date, as `LibreOffice` does for both and
/// Gnumeric for XIRR (ADR-059). Each date is a whole day: Excel truncates
/// the time of day, as `LibreOffice` does. With `strict` (XNPV), text typed
/// into either list is #NUM!, as Excel gives, numeric or not; a reference's
/// text is read as it always was (roadmap E-XNPV-TEXT-IS-NUM-ERROR).
fn dated_cash_flows(
    name: &str,
    strict: bool,
    values_arg: &Expr,
    dates_arg: &Expr,
    ctx: &EvalContext,
) -> Result<(Vec<f64>, Vec<f64>), EvalError> {
    let dates = match evaluate(dates_arg, ctx)? {
        Value::Array(arr) => std::sync::Arc::unwrap_or_clone(arr),
        Value::Number(n) => vec![Value::Number(n)],
        _ => return Err(EvalError::new(format!("{name} requires dates"))),
    };
    let values = match evaluate(values_arg, ctx)? {
        Value::Array(arr) => std::sync::Arc::unwrap_or_clone(arr),
        single => vec![single],
    };
    let is_text = |v: &Value| matches!(v, Value::Text(_));
    if strict
        && [(&values, values_arg), (&dates, dates_arg)]
            .iter()
            .any(|(list, arg)| list.iter().any(is_text) && typed::is_typed(arg, ctx))
    {
        return Err(EvalError::new(format!(
            "#NUM!: {name}: a value or a date is text"
        )));
    }
    let (kept_values, kept_dates): (Vec<f64>, Vec<f64>) = if values.len() == dates.len() {
        values
            .iter()
            .zip(&dates)
            .filter(|(v, _)| !matches!(v, Value::Null))
            .filter_map(|(v, d)| Some((v.as_number()?, d.as_number()?.trunc())))
            .unzip()
    } else {
        (
            values.iter().filter_map(Value::as_number).collect(),
            dates
                .iter()
                .filter_map(|d| Some(d.as_number()?.trunc()))
                .collect(),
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
}
