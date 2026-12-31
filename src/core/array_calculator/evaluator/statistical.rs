//! Statistical functions: VAR, VARP, STDEV, STDEVP, MODE, PERCENTILE, QUARTILE, CORREL, LARGE, SMALL, RANK

use super::serial::date_serial;
use super::typed;
use super::{
    collect_numbers_and_dates, collect_numeric_values, collect_value_list, evaluate,
    number_or_date, paired_numbers, require_args, require_args_range,
};
use super::{EvalContext, EvalError, Expr, Value};
use crate::core::array_calculator::evaluator::number_or;
use crate::core::precision;
use crate::core::precision::same;
use num_traits::ToPrimitive;

/// Try to evaluate a statistical function. Returns None if function not recognized.
pub fn try_evaluate(
    name: &str,
    args: &[Expr],
    ctx: &EvalContext,
) -> Result<Option<Value>, EvalError> {
    let result = match name {
        "VAR" | "VAR.S" => eval_var_etc(args, ctx)?,
        "VAR.P" | "VARP" => eval_var_p_etc(args, ctx)?,
        "STDEV" | "STDEV.S" => eval_stdev_etc(args, ctx)?,
        "STDEV.P" | "STDEVP" => eval_stdev_p_etc(args, ctx)?,
        "MODE" | "MODE.SNGL" => eval_mode_etc(args, ctx)?,
        "PERCENTILE" | "PERCENTILE.INC" => eval_percentile_etc(name, args, ctx)?,
        "QUARTILE" | "QUARTILE.INC" => eval_quartile_etc(name, args, ctx)?,
        "PERCENTILE.EXC" | "QUARTILE.EXC" => eval_percentile_exc_etc(name, args, ctx)?,
        "GEOMEAN" => eval_geomean(args, ctx)?,
        "CORREL" => eval_correl(name, args, ctx)?,
        "LARGE" => eval_large(name, args, ctx)?,
        "SMALL" => eval_small(name, args, ctx)?,
        "RANK" | "RANK.EQ" => eval_rank_etc(name, args, ctx)?,
        _ => return Ok(None),
    };

    Ok(Some(result))
}

/// Evaluate `VAR` and `VAR.S`.
fn eval_var_etc(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    let values = collect_value_list(args, ctx)?.0;
    if values.len() < 2 {
        return Err(EvalError::new("VAR requires at least 2 values"));
    }
    let mean = values.iter().sum::<f64>() / precision::count(values.len());
    let sum_sq: f64 = values.iter().map(|x| (x - mean).powi(2)).sum();
    Ok(Value::Number(sum_sq / precision::count(values.len() - 1)))
}

/// Evaluate `VAR.P` and `VARP`.
fn eval_var_p_etc(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    let values = collect_value_list(args, ctx)?.0;
    if values.is_empty() {
        return Err(EvalError::new("VARP requires at least 1 value"));
    }
    let mean = values.iter().sum::<f64>() / precision::count(values.len());
    let sum_sq: f64 = values.iter().map(|x| (x - mean).powi(2)).sum();
    Ok(Value::Number(sum_sq / precision::count(values.len())))
}

/// Evaluate `STDEV` and `STDEV.S`.
fn eval_stdev_etc(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    let values = collect_value_list(args, ctx)?.0;
    if values.len() < 2 {
        return Err(EvalError::new("STDEV requires at least 2 values"));
    }
    let mean = values.iter().sum::<f64>() / precision::count(values.len());
    let sum_sq: f64 = values.iter().map(|x| (x - mean).powi(2)).sum();
    let variance = sum_sq / precision::count(values.len() - 1);
    Ok(Value::Number(variance.sqrt()))
}

/// Evaluate `STDEV.P` and `STDEVP`.
fn eval_stdev_p_etc(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    let values = collect_value_list(args, ctx)?.0;
    if values.is_empty() {
        return Err(EvalError::new("STDEVP requires at least 1 value"));
    }
    let mean = values.iter().sum::<f64>() / precision::count(values.len());
    let sum_sq: f64 = values.iter().map(|x| (x - mean).powi(2)).sum();
    let variance = sum_sq / precision::count(values.len());
    Ok(Value::Number(variance.sqrt()))
}

/// The numbers `MODE` counts. Excel's page: text and logical values of an
/// array or reference are ignored (a date is its day number); typed into the
/// list, numeric text counts and other text is `#VALUE!`. A logical value is
/// left out wherever it is: the maintainer's Excel gives #N/A for
/// MODE(TRUE,TRUE,2) (roadmap E-MODE-XNPV-TYPED-LOGICAL).
fn mode_values(args: &[Expr], ctx: &EvalContext) -> Result<Vec<f64>, EvalError> {
    let mut values = Vec::new();
    for arg in args {
        let value = evaluate(arg, ctx)?;
        match &value {
            // Text typed into an array is ignored; a date column's text is its
            // day number
            Value::Array(items) => {
                let literal = typed::is_typed(arg, ctx);
                values.extend(items.iter().filter_map(|item| match item {
                    Value::Number(n) => Some(*n),
                    Value::Text(text) if !literal => date_serial(text),
                    _ => None,
                }));
            },
            Value::Number(n) => values.push(*n),
            Value::Text(text) if date_serial(text).is_some() => values.extend(date_serial(text)),
            Value::Text(text) if typed::is_typed(arg, ctx) => {
                values.push(typed::typed_number(&value).ok_or_else(|| {
                    EvalError::new(format!(
                        "#VALUE!: \"{text}\" typed into the list is not a number"
                    ))
                })?);
            },
            _ => {},
        }
    }
    Ok(values)
}

/// Evaluate `MODE` and `MODE.SNGL`.
fn eval_mode_etc(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    let values = mode_values(args, ctx)?;
    // The most frequent value; the first one met when several tie.
    let mut best: Option<(f64, usize)> = None;
    for &v in &values {
        // Equal means exactly equal, as in Excel.
        let count = values.iter().filter(|&&w| same(w, v)).count();
        if count > 1 && best.is_none_or(|(_, c)| count > c) {
            best = Some((v, count));
        }
    }
    Ok(match best {
        Some((v, _)) => Value::Number(v),
        None => return Err(EvalError::new("MODE: no value occurs twice (#N/A)")),
    })
}

/// Evaluate `PERCENTILE` and `PERCENTILE.INC`.
fn eval_percentile_etc(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 2)?;
    let mut values = collect_numeric_values(&args[..1], ctx)?;
    if values.is_empty() {
        return Err(EvalError::new("PERCENTILE of empty set"));
    }
    let k = evaluate(&args[1], ctx)?
        .as_cell_number()
        .ok_or_else(|| EvalError::new("PERCENTILE k must be a number"))?;
    if !(0.0..=1.0).contains(&k) {
        return Err(EvalError::new("PERCENTILE k must be between 0 and 1"));
    }
    values.sort_by(f64::total_cmp);
    Ok(Value::Number(inclusive(&values, k)))
}

/// Evaluate `QUARTILE` and `QUARTILE.INC`.
fn eval_quartile_etc(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 2)?;
    let mut values = collect_numeric_values(&args[..1], ctx)?;
    if values.is_empty() {
        return Err(EvalError::new("QUARTILE of empty set"));
    }
    let quart = evaluate(&args[1], ctx)?
        .as_cell_number()
        .ok_or_else(|| EvalError::new("QUARTILE quart must be a number"))?
        .trunc();
    if !(0.0..=4.0).contains(&quart) {
        return Err(EvalError::new("QUARTILE quart must be 0, 1, 2, 3, or 4"));
    }
    values.sort_by(f64::total_cmp);
    let k = quart / 4.0;
    Ok(Value::Number(inclusive(&values, k)))
}

/// Evaluate `PERCENTILE.EXC` and `QUARTILE.EXC`.
fn eval_percentile_exc_etc(
    name: &str,
    args: &[Expr],
    ctx: &EvalContext,
) -> Result<Value, EvalError> {
    require_args(name, args, 2)?;
    let mut values = collect_numeric_values(&args[..1], ctx)?;
    if values.is_empty() {
        return Err(EvalError::new(format!("{name} of empty set")));
    }
    let arg = evaluate(&args[1], ctx)?
        .as_cell_number()
        .ok_or_else(|| EvalError::new(format!("{name}: the second argument must be a number")))?;
    // A quartile is the percentile of a quarter, three and no more
    let k = if name == "QUARTILE.EXC" {
        let quart = arg.trunc();
        if !(1.0..=3.0).contains(&quart) {
            return Err(EvalError::new(
                "QUARTILE.EXC quart must be 1, 2 or 3 (#NUM!)",
            ));
        }
        quart / 4.0
    } else {
        arg
    };
    values.sort_by(f64::total_cmp);
    let n = precision::count(values.len());
    // Rank k * (n + 1), counted from 1, so k must leave room for it
    if k < 1.0 / (n + 1.0) || k > n / (n + 1.0) {
        return Err(EvalError::new(format!(
            "{name}: k must be between 1/(n+1) and n/(n+1) for {n} values (#NUM!)"
        )));
    }
    // From 1 to n, so the value below it is at rank - 1 from 0. At
    // k = 1/(n+1) the product can round to just below 1
    // (0.9999999999999999 for 48 values), which is the first value.
    let rank = (k * (n + 1.0)).clamp(1.0, n);
    let lower = rank.floor();
    let frac = rank - lower;
    let below = lower.to_usize().unwrap_or(1);
    let low = values[below - 1];
    Ok(if frac == 0.0 {
        Value::Number(low)
    } else {
        Value::Number(low.mul_add(1.0 - frac, values[below] * frac))
    })
}

/// Evaluate `GEOMEAN`.
fn eval_geomean(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    let values = collect_value_list(args, ctx)?.0;
    if values.is_empty() {
        return Err(EvalError::new("GEOMEAN of empty set"));
    }
    if values.iter().any(|v| *v <= 0.0) {
        return Err(EvalError::new("GEOMEAN needs numbers above 0 (#NUM!)"));
    }
    let mean_ln = values.iter().map(|v| v.ln()).sum::<f64>() / precision::count(values.len());
    Ok(Value::Number(mean_ln.exp()))
}

/// Evaluate `CORREL`.
fn eval_correl(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 2)?;
    let (x_vals, y_vals) = paired_numbers(name, &args[0], &args[1], ctx)?;
    if x_vals.len() < 2 {
        return Err(EvalError::new(
            "CORREL requires two arrays of equal length >= 2",
        ));
    }
    let n = precision::count(x_vals.len());
    let x_mean = x_vals.iter().sum::<f64>() / n;
    let y_mean = y_vals.iter().sum::<f64>() / n;
    let mut cov = 0.0;
    let mut var_x = 0.0;
    let mut var_y = 0.0;
    for (x, y) in x_vals.iter().zip(y_vals.iter()) {
        let dx = x - x_mean;
        let dy = y - y_mean;
        cov = dx.mul_add(dy, cov);
        var_x = dx.mul_add(dx, var_x);
        var_y = dy.mul_add(dy, var_y);
    }
    if var_x == 0.0 || var_y == 0.0 {
        return Err(EvalError::new("CORREL: zero variance"));
    }
    Ok(Value::Number(cov / (var_x.sqrt() * var_y.sqrt())))
}

/// Evaluate `LARGE`.
fn eval_large(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 2)?;
    let (mut values, dates) = collect_numbers_and_dates(&args[..1], ctx)?;
    if values.is_empty() {
        return Err(EvalError::new("LARGE: array is empty"));
    }
    // Excel rounds a fractional k up for LARGE (LARGE(x, 1.5) is the
    // second largest; checked in Excel, 2026-11-14) and down for
    // SMALL: LARGE(k) is SMALL(n + 1 - k) with the index cut
    let k = evaluate(&args[1], ctx)?
        .as_cell_number()
        .ok_or_else(|| EvalError::new("LARGE: k must be a number"))?;
    let Some(k) = rank_in(k.ceil(), values.len()) else {
        return Err(EvalError::new(format!(
            "LARGE: k={k} out of range (1..{})",
            values.len()
        )));
    };
    // Sort descending and get k-th largest
    values.sort_by(|a, b| b.total_cmp(a));
    Ok(number_or_date(values[k - 1], dates))
}

/// Evaluate `SMALL`.
fn eval_small(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 2)?;
    let (mut values, dates) = collect_numbers_and_dates(&args[..1], ctx)?;
    if values.is_empty() {
        return Err(EvalError::new("SMALL: array is empty"));
    }
    let k = evaluate(&args[1], ctx)?
        .as_cell_number()
        .ok_or_else(|| EvalError::new("SMALL: k must be a number"))?;
    let Some(k) = rank_in(k.trunc(), values.len()) else {
        return Err(EvalError::new(format!(
            "SMALL: k={k} out of range (1..{})",
            values.len()
        )));
    };
    // Sort ascending and get k-th smallest
    values.sort_by(f64::total_cmp);
    Ok(number_or_date(values[k - 1], dates))
}

/// Evaluate `RANK` and `RANK.EQ`.
fn eval_rank_etc(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args_range(name, args, 2, 3)?;
    let number = evaluate(&args[0], ctx)?
        .as_cell_number()
        .ok_or_else(|| EvalError::new("RANK: number must be a number"))?;
    let values = collect_numeric_values(&args[1..2], ctx)?;
    if values.is_empty() {
        return Err(EvalError::new("RANK: array is empty"));
    }
    // Descending for 0 (the default), ascending for any other whole
    // number: the order is cut to one, as Excel cuts it
    let descending = if args.len() > 2 {
        number_or(&args[2], ctx, 0.0)?.trunc() == 0.0
    } else {
        true
    };

    // 1 + the values above it (below it, in ascending order), as in
    // Excel; the number must be one of the values (#N/A). Sorting with
    // total_cmp put -0 before 0 and ranked 0 one place too high.
    // Found exactly, as an exact lookup finds a number (ADR-065)
    if !values
        .iter()
        .any(|&x| crate::core::precision::same(x, number))
    {
        return Err(EvalError::new("#N/A: RANK: value not found in array"));
    }
    let ahead = values
        .iter()
        .filter(|&&x| if descending { x > number } else { x < number })
        .count();
    Ok(Value::Number(precision::count(ahead + 1)))
}

/// The value at rank `k * (n - 1)` of sorted values, counted from 0, between
/// the two either side of it (PERCENTILE.INC, QUARTILE.INC); `k` is from 0
/// to 1, so the rank is a place in the values.
fn inclusive(sorted: &[f64], k: f64) -> f64 {
    let pos = k * precision::count(sorted.len() - 1);
    let lower = pos.floor();
    let frac = pos - lower;
    let at = lower.to_usize().unwrap_or(0);
    if frac == 0.0 {
        sorted[at]
    } else {
        sorted[at].mul_add(1.0 - frac, sorted[at + 1] * frac)
    }
}

/// `k` as the place of one of `n` values, from 1 to `n` (LARGE, SMALL):
/// `None` for any other number, which is #NUM! in Excel.
fn rank_in(k: f64, n: usize) -> Option<usize> {
    k.to_usize().filter(|k| (1..=n).contains(k))
}

#[cfg(test)]
mod tests {
    // ADR-060 addendum: the k-th largest or smallest of dates is a date
    #[test]
    fn large_and_small_of_dates_are_dates() {
        let ctx = EvalContext::new();
        let dates = "{\"2026-01-05\", \"2029-09-08\", \"2027-06-30\"}";
        assert_eq!(
            eval(&format!("LARGE({dates}, 2)"), &ctx).unwrap(),
            Value::Text("2027-06-30".to_string())
        );
        assert_eq!(
            eval(&format!("SMALL({dates}, 1)"), &ctx).unwrap(),
            Value::Text("2026-01-05".to_string())
        );
        assert_eq!(
            eval("LARGE({5, 9, 7}, 2)", &ctx).unwrap(),
            Value::Number(7.0)
        );
    }

    /// RANK finds the number in the list as an exact lookup does, as
    /// `LibreOffice` 26.2 does (not checked in Excel; ADR-065)
    #[test]
    fn rank_finds_the_number_exactly() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[
            ("v", h::numbers(&[0.3, 0.3])),
            ("z", h::numbers(&[0.0, 5.0])),
        ]);
        h::fails_in("RANK(0.1 + 0.2, t.v)", &ctx, "#N/A");
        h::fails_in("RANK(1E-12, t.z)", &ctx, "#N/A");
        h::is_exactly_in("RANK(0, t.z)", &ctx, 2.0);
    }
    use super::super::tests::eval;
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn test_variance() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "data".to_string(),
            vec![
                Value::Number(2.0),
                Value::Number(4.0),
                Value::Number(4.0),
                Value::Number(4.0),
                Value::Number(5.0),
                Value::Number(5.0),
                Value::Number(7.0),
                Value::Number(9.0),
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        // Sample variance
        let var_result = eval("VAR(t.data)", &ctx).unwrap();
        assert!(matches!(var_result, Value::Number(n) if (n - 4.571).abs() < 0.01));
    }

    #[test]
    fn test_stdev() {
        let ctx = EvalContext::new();
        let stdev_result = eval("STDEV(2, 4, 4, 4, 5, 5, 7, 9)", &ctx).unwrap();
        assert!(matches!(stdev_result, Value::Number(n) if (n - 2.138).abs() < 0.01));
    }

    #[test]
    fn test_percentile() {
        // 50th percentile of [1, 2, 3, 4, 5] is 3
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "data".to_string(),
            vec![
                Value::Number(1.0),
                Value::Number(2.0),
                Value::Number(3.0),
                Value::Number(4.0),
                Value::Number(5.0),
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        assert_eq!(
            eval("PERCENTILE(t.data, 0.5)", &ctx).unwrap(),
            Value::Number(3.0)
        );
    }

    #[test]
    fn test_quartile() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "data".to_string(),
            vec![
                Value::Number(1.0),
                Value::Number(2.0),
                Value::Number(3.0),
                Value::Number(4.0),
                Value::Number(5.0),
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        assert_eq!(
            eval("QUARTILE(t.data, 2)", &ctx).unwrap(),
            Value::Number(3.0)
        ); // Q2 = median
    }

    #[test]
    fn test_varp_alias() {
        let ctx = EvalContext::new();
        // VARP should work same as VAR.P
        let varp_result = eval("VARP(2, 4, 4, 4, 5, 5, 7, 9)", &ctx).unwrap();
        assert!(matches!(varp_result, Value::Number(n) if (n - 4.0).abs() < 0.01));
    }

    #[test]
    fn test_stdevp_alias() {
        let ctx = EvalContext::new();
        // STDEVP should work same as STDEV.P
        let stdevp_result = eval("STDEVP(2, 4, 4, 4, 5, 5, 7, 9)", &ctx).unwrap();
        assert!(matches!(stdevp_result, Value::Number(n) if (n - 2.0).abs() < 0.01));
    }

    #[test]
    fn test_mode() {
        let ctx = EvalContext::new();
        assert_eq!(
            eval("MODE(2, 4, 4, 4, 5, 5, 7, 9)", &ctx).unwrap(),
            Value::Number(4.0)
        );
        // A tie goes to the value met first, as in Excel.
        assert_eq!(eval("MODE(5, 1, 1, 5)", &ctx).unwrap(), Value::Number(5.0));
        assert_eq!(
            eval("MODE.SNGL(3, 3, 1)", &ctx).unwrap(),
            Value::Number(3.0)
        );
        // No value twice: an error, as Excel's #N/A.
        assert!(eval("MODE(1, 2, 3)", &ctx)
            .unwrap_err()
            .to_string()
            .contains("#N/A"));
    }

    // Excel's MODE page: text that cannot be translated into a number is an
    // error; a logical value or numeric text typed in counts; a reference's
    // text and logical values are ignored (roadmap E-MODE-TYPED-TEXT)
    #[test]
    fn mode_reads_a_typed_value_as_the_other_aggregates_do() {
        let ctx = EvalContext::new();
        for f in ["MODE(\"a\", 1, 1)", "MODE.SNGL(\"a\", 1, 1)"] {
            let got = eval(f, &ctx);
            assert!(
                matches!(&got, Err(e) if e.to_string().contains("#VALUE!")),
                "{f}: {got:?}"
            );
        }
        assert_eq!(eval("MODE(\"2\", 1, 2)", &ctx).unwrap(), Value::Number(2.0));
    }

    /// The maintainer's Excel for iPhone, 2026-12-16: MODE(TRUE,TRUE,2) is
    /// #N/A, so a logical value typed into the list is not counted (Forge
    /// gave 1, reading TRUE as 1). With TRUE left out, MODE(TRUE,1,2) has no
    /// value twice, #N/A, and MODE(TRUE,2,2) is 2. Roadmap
    /// E-MODE-XNPV-TYPED-LOGICAL
    #[test]
    fn mode_leaves_a_typed_logical_value_out() {
        let ctx = EvalContext::new();
        for f in [
            "MODE(TRUE,TRUE,2)",
            "MODE.SNGL(TRUE,TRUE,2)",
            "MODE(TRUE, 1, 2)",
            "MODE(FALSE, 0, 2)",
        ] {
            let got = eval(f, &ctx);
            assert!(
                matches!(&got, Err(e) if e.to_string().contains("#N/A")),
                "{f}: {got:?}"
            );
        }
        assert_eq!(eval("MODE(TRUE, 2, 2)", &ctx).unwrap(), Value::Number(2.0));
    }

    #[test]
    fn mode_of_a_column_with_text_still_leaves_the_text_out() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "data".to_string(),
            vec![
                Value::Text("a".to_string()),
                Value::Number(1.0),
                Value::Number(1.0),
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );
        assert_eq!(eval("MODE(t.data)", &ctx).unwrap(), Value::Number(1.0));
    }

    #[test]
    fn test_large() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "data".to_string(),
            vec![
                Value::Number(3.0),
                Value::Number(1.0),
                Value::Number(4.0),
                Value::Number(1.0),
                Value::Number(5.0),
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        // LARGE(data, 1) = 5 (largest)
        assert_eq!(eval("LARGE(t.data, 1)", &ctx).unwrap(), Value::Number(5.0));
        // LARGE(data, 2) = 4 (second largest)
        assert_eq!(eval("LARGE(t.data, 2)", &ctx).unwrap(), Value::Number(4.0));
    }

    #[test]
    fn test_small() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "data".to_string(),
            vec![
                Value::Number(3.0),
                Value::Number(1.0),
                Value::Number(4.0),
                Value::Number(1.0),
                Value::Number(5.0),
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        // SMALL(data, 1) = 1 (smallest)
        assert_eq!(eval("SMALL(t.data, 1)", &ctx).unwrap(), Value::Number(1.0));
        // SMALL(data, 2) = 1 (second smallest, also 1)
        assert_eq!(eval("SMALL(t.data, 2)", &ctx).unwrap(), Value::Number(1.0));
        // SMALL(data, 3) = 3 (third smallest)
        assert_eq!(eval("SMALL(t.data, 3)", &ctx).unwrap(), Value::Number(3.0));
    }

    #[test]
    fn test_rank() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "data".to_string(),
            vec![
                Value::Number(3.0),
                Value::Number(1.0),
                Value::Number(4.0),
                Value::Number(5.0),
                Value::Number(2.0),
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        // RANK(5, data) = 1 (largest, descending default)
        assert_eq!(eval("RANK(5, t.data)", &ctx).unwrap(), Value::Number(1.0));
        // RANK(1, data) = 5 (smallest, descending)
        assert_eq!(eval("RANK(1, t.data)", &ctx).unwrap(), Value::Number(5.0));
        // RANK(1, data, 1) = 1 (smallest, ascending)
        assert_eq!(
            eval("RANK(1, t.data, 1)", &ctx).unwrap(),
            Value::Number(1.0)
        );
    }

    /// Tests of the functions added in 10.1: schedules, conveniences, percentiles.
    /// Their expected values were computed outside Forge (R, Python, by hand); the
    /// Gnumeric suite (`statistics_finance_batch.yaml`) checks the same functions
    /// against two spreadsheet engines.
    mod batch_10_1 {
        use crate::core::array_calculator::evaluator::tests as h;

        #[test]
        fn geomean_percentile_and_quartile_exclusive() {
            let ctx = h::table(&[("v", h::numbers(&[3.5, 1.2, 9.9, 4.4, 7.7, 2.1, 8.8, 6.6]))]);
            // exp(mean(log(v))) and quantile(v, p, type = 6) in R
            assert!(h::near(h::number_in("GEOMEAN(0.5, 2, 8)", &ctx), 2.0));
            assert!(h::near(
                h::number_in("PERCENTILE.EXC(t.v, 0.3)", &ctx),
                3.08
            ));
            assert!(h::near(h::number_in("QUARTILE.EXC(t.v, 1)", &ctx), 2.45));
            assert!(h::near(
                h::number_in("PERCENTILE.INC(t.v, 0.3)", &ctx),
                3.59
            ));
            assert!(h::near(h::number_in("QUARTILE.INC(t.v, 2)", &ctx), 5.5));
            assert!(h::error_in("GEOMEAN(1, 0, 2)", &ctx).contains("#NUM!"));
            // With 8 values k has to lie between 1/9 and 8/9
            assert!(h::error_in("PERCENTILE.EXC(t.v, 0.05)", &ctx).contains("#NUM!"));
            assert!(h::error_in("PERCENTILE.EXC(t.v, 0.95)", &ctx).contains("#NUM!"));
            assert!(h::error_in("QUARTILE.EXC(t.v, 0)", &ctx).contains("#NUM!"));
            assert!(h::error_in("QUARTILE.EXC(t.v, 4)", &ctx).contains("#NUM!"));
        }
    }

    /// The five answers Excel gave differently from Forge when 40 formulas were
    /// checked in Excel on 2026-11-14
    /// (`validation/gnumeric/tests/edge/edge_excel_checks.yaml`), and what
    /// follows from each rule.
    mod checked_in_excel {
        use crate::core::array_calculator::evaluator::tests as h;

        #[test]
        fn large_rounds_k_up_and_small_down() {
            // Excel: LARGE(.., 1.5) is 5 and SMALL(.., 1.5) is 1
            h::is_exactly("LARGE({5,1,3,3,8}, 1.5)", 5.0);
            h::is_exactly("SMALL({5,1,3,3,8}, 1.5)", 1.0);
            // Both engines: 1.2 is rounded up too, and 0.5 is the largest
            h::is_exactly("LARGE({5,1,3,3,8}, 1.2)", 5.0);
            h::is_exactly("LARGE({5,1,3,3,8}, 0.5)", 8.0);
            h::fails("LARGE({5,1,3,3,8}, 5.5)");
            h::fails("LARGE({5,1,3,3,8}, 0)");
        }
    }

    /// Fixes for what the generated cases found (ADR-062) that the engines cannot
    /// check: answers Forge gives on its own, with the reason, and the exact
    /// values where every engine loses digits.
    mod generated_cases {
        use crate::core::array_calculator::evaluator::tests as h;
        use crate::core::array_calculator::evaluator::{EvalContext, Value};

        #[test]
        fn rank_counts_the_values_above_exactly() {
            let mut ctx = EvalContext::new();
            let v: Vec<Value> = [629.65, 1.005, 1e-12, -0.0, 0.0, -0.93]
                .iter()
                .map(|n| Value::Number(*n))
                .collect();
            ctx.tables.insert(
                "t".to_string(),
                std::iter::once(("v".to_string(), v.into())).collect(),
            );
            assert_eq!(
                h::eval("RANK.EQ(0, t.v)", &ctx).unwrap(),
                Value::Number(4.0)
            );
            assert_eq!(
                h::eval("RANK.EQ(0, t.v, 1)", &ctx).unwrap(),
                Value::Number(2.0)
            );
        }
    }

    /// Each k is cut (SMALL), rounded up (LARGE) or cut to a quarter
    /// (QUARTILE) as Excel does, and one no place holds is out of range,
    /// named as it was written.
    #[test]
    fn a_k_is_a_place_in_the_values_or_none() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[("v", h::numbers(&[1.0, 2.0, 3.0, 4.0, 5.0]))]);
        h::is_exactly_in("LARGE(t.v, 0.5)", &ctx, 5.0);
        h::is_exactly_in("SMALL(t.v, 3.9)", &ctx, 3.0);
        assert!(h::error_in("LARGE(t.v, -0.5)", &ctx).contains("k=-0.5 out of range"));
        assert!(h::error_in("SMALL(t.v, 0.5)", &ctx).contains("k=0.5 out of range"));
        assert!(h::error_in("SMALL(t.v, 1E+20)", &ctx).contains("out of range (1..5)"));
        assert!(h::error_in("LARGE(t.v, 6)", &ctx).contains("out of range (1..5)"));
        h::is_exactly_in("QUARTILE(t.v, 4.9)", &ctx, 5.0);
        h::is_exactly_in("QUARTILE(t.v, -0.5)", &ctx, 1.0);
        assert!(h::error_in("QUARTILE(t.v, 1E+20)", &ctx).contains("0, 1, 2, 3, or 4"));
        assert!(h::error_in("QUARTILE(t.v, -1)", &ctx).contains("0, 1, 2, 3, or 4"));
        h::is_exactly_in("PERCENTILE(t.v, 0.25)", &ctx, 2.0);
        assert!(h::near(h::number_in("PERCENTILE(t.v, 0.3)", &ctx), 2.2));
        // The order is cut too: 0.5 is 0, descending; -1 ascending
        h::is_exactly_in("RANK(4, t.v, 0.5)", &ctx, 2.0);
        h::is_exactly_in("RANK(4, t.v, -1)", &ctx, 4.0);
    }

    /// k = 1/(n+1) is the first value, as Excel gives, but k * (n + 1)
    /// rounds to 0.9999999999999999 for 48 values: the rank was cut to 0 and
    /// the value below it read at 0 - 1, which crashed.
    #[test]
    fn percentile_exc_at_its_lowest_k_is_the_first_value() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("PERCENTILE.EXC(SEQUENCE(48), 1/49)", 1.0);
        h::is_exactly("PERCENTILE.EXC(SEQUENCE(48), 48/49)", 48.0);
        h::is_exactly("PERCENTILE.EXC(SEQUENCE(5), 1/6)", 1.0);
        h::is_exactly("PERCENTILE.EXC(SEQUENCE(5), 5/6)", 5.0);
    }

    /// Text where a number goes, or an argument that is an error, is an error
    #[test]
    fn an_argument_that_is_no_number_fails() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[("v", h::numbers(&[1.0, 2.0, 3.0]))]);
        assert!(
            h::error_in("LARGE(t.v, \"x\")", &ctx).contains("k must be a number"),
            "LARGE(t.v, \"x\")"
        );
        assert!(
            h::error_in("SMALL(t.v, \"x\")", &ctx).contains("k must be a number"),
            "SMALL(t.v, \"x\")"
        );
        assert!(
            h::error_in("RANK(2, t.v, 1/0)", &ctx).contains(""),
            "RANK(2, t.v, 1/0)"
        );
    }

    /// An error in an argument is passed on, and text where a number is
    /// needed is refused
    #[test]
    fn each_argument_is_checked() {
        use super::super::tests::each_argument;
        let flows = "{1, 2, 3, 5}";
        for name in ["VAR", "VAR.P", "STDEV", "STDEV.P", "MODE", "GEOMEAN"] {
            each_argument(name, &[("{1, 2, 2, 5}", None)]);
        }
        each_argument(
            "PERCENTILE",
            &[
                (flows, None),
                ("0.3", Some("PERCENTILE k must be a number")),
            ],
        );
        each_argument(
            "QUARTILE",
            &[
                (flows, None),
                ("1", Some("QUARTILE quart must be a number")),
            ],
        );
        each_argument(
            "PERCENTILE.EXC",
            &[
                (flows, None),
                (
                    "0.3",
                    Some("PERCENTILE.EXC: the second argument must be a number"),
                ),
            ],
        );
        each_argument("CORREL", &[(flows, None), ("{2, 4, 5, 9}", None)]);
        each_argument(
            "LARGE",
            &[(flows, None), ("2", Some("LARGE: k must be a number"))],
        );
        each_argument(
            "SMALL",
            &[(flows, None), ("2", Some("SMALL: k must be a number"))],
        );
        each_argument(
            "RANK",
            &[
                ("2", Some("RANK: number must be a number")),
                (flows, None),
                ("0", None),
            ],
        );
    }

    /// No numbers to take a percentile, quartile, rank or correlation of,
    /// and a percentile outside 0 to 1, are refused
    #[test]
    fn statistics_of_nothing_are_refused() {
        use super::super::tests::fails_with;
        let none = "{\"a\", \"b\"}";
        fails_with(
            &format!("PERCENTILE({none}, 0.5)"),
            "PERCENTILE of empty set",
        );
        fails_with(&format!("QUARTILE({none}, 1)"), "QUARTILE of empty set");
        fails_with(
            &format!("PERCENTILE.EXC({none}, 0.5)"),
            "PERCENTILE.EXC of empty set",
        );
        fails_with(&format!("LARGE({none}, 1)"), "LARGE: array is empty");
        fails_with(&format!("SMALL({none}, 1)"), "SMALL: array is empty");
        fails_with(&format!("RANK(1, {none})"), "RANK: array is empty");
        fails_with(
            "PERCENTILE({1, 2}, 1.5)",
            "PERCENTILE k must be between 0 and 1",
        );
        fails_with(
            "CORREL({1}, {2})",
            "CORREL requires two arrays of equal length >= 2",
        );
        fails_with("CORREL({1, 1}, {1, 2})", "CORREL: zero variance");
    }

    /// The percentile or quartile of one value is that value (`LibreOffice`
    /// 24.2: PERCENTILE({5}; 0.3) and QUARTILE({5}; 1) are 5)
    #[test]
    fn one_value_is_every_percentile() {
        use super::super::tests::is_exactly;
        is_exactly("PERCENTILE({5}, 0.3)", 5.0);
        is_exactly("QUARTILE({5}, 1)", 5.0);
    }

    /// A function that gives NaN is #NUM!, whose argument no formula can
    /// make one: the correlation of values whose squares overflow is infinity
    /// over infinity
    #[test]
    fn a_function_with_no_result_is_num() {
        use super::super::tests::fails_with;
        fails_with(
            "CORREL({1E308, -1E308, 5}, {1E308, -1E308, 7})",
            "#NUM!: CORREL has no result for these arguments",
        );
    }

    /// Blind cases written by a fresh agent from Excel's MODE page alone, as it wrote them (roadmap E-MODE-TYPED-TEXT).
    #[test]
    fn blind_cases_of_mode() {
        let ctx = EvalContext::new();
        let cases: Vec<(&str, Result<f64, &str>)> = vec![
            ("MODE({\"a\",\"b\"})", Err("#N/A")),
            ("MODE(5)", Err("#N/A")),
            ("MODE(1,2,3)", Err("#N/A")),
            ("MODE(1,2,2,3)", Ok(2.0)),
            ("MODE(0,0,-1)", Ok(0.0)),
            ("MODE(-1.5,-1.5,2,2,2)", Ok(2.0)),
            ("MODE({1,2,3,3,2})", Ok(2.0)),
            ("MODE.SNGL({3,1,1,3})", Ok(3.0)),
            ("MODE({1,TRUE,TRUE,1})", Ok(1.0)),
            ("MODE({TRUE,TRUE,1,2})", Err("#N/A")),
            ("MODE({\"2\",\"2\",1,1})", Ok(1.0)),
            ("MODE(\"2\",\"2\",1)", Ok(2.0)),
            ("MODE(1,1,\"abc\")", Err("#VALUE!")),
            (
                "MODE(9.99999999999999E+307,9.99999999999999E+307,1)",
                Ok(9.999_999_999_999_99e307),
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
                        .is_some_and(|g| (g - w).abs() <= w.abs().mul_add(1e-12, 0.0)),
                    "{formula}: {got:?} want {w}"
                ),
                Err(code) => assert!(
                    got.as_ref().err().is_some_and(|e| e.contains(code)),
                    "{formula}: {got:?} want {code}"
                ),
            }
        }
    }

    /// A date column is its day numbers, and an array's numeric text is left
    /// out as Excel's page says: 2023-01-01 is 44927
    #[test]
    fn mode_of_a_date_column_and_of_an_array_with_numeric_text() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "d".to_string(),
            ["2023-01-01", "2023-01-02", "2023-01-02"]
                .iter()
                .map(|d| Value::Text((*d).to_string()))
                .collect::<Vec<_>>(),
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );
        assert_eq!(eval("MODE(t.d)", &ctx).unwrap(), Value::Number(44928.0));
        assert_eq!(
            eval("MODE(\"2023-01-01\", \"2023-01-01\", 1)", &ctx).unwrap(),
            Value::Number(44927.0)
        );
        assert!(eval("MODE({\"2\", \"2\"})", &ctx).is_err());
    }

    /// An error argument is that error (Excel's MODE page: arguments that are
    /// error values cause errors); `1/0` is #DIV/0!, as the blind case
    /// `MODE(1,1,#DIV/0!)` means, which Forge cannot write
    #[test]
    fn mode_of_an_error_argument_is_that_error() {
        let got = eval("MODE(1, 1, 1/0)", &EvalContext::new());
        assert!(
            matches!(&got, Err(e) if e.to_string().contains("Division by zero")),
            "{got:?}"
        );
    }

    /// A single cell of a reference is no typed value: its date counts as its
    /// day number, its text and its logical value are left out (Excel's MODE
    /// page: 'if an array or reference argument contains text, logical
    /// values ... those values are ignored'); 2023-01-01 is 44927
    #[test]
    fn mode_of_single_cells_of_a_reference() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert("d".to_string(), vec![Value::Text("2023-01-01".to_string())]);
        table.insert("s".to_string(), vec![Value::Text("a".to_string())]);
        table.insert("b".to_string(), vec![Value::Boolean(true)]);
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );
        assert_eq!(
            eval("MODE(t.d[0], t.d[0], 1)", &ctx).unwrap(),
            Value::Number(44927.0)
        );
        assert_eq!(
            eval("MODE(t.s[0], 1, 1)", &ctx).unwrap(),
            Value::Number(1.0)
        );
        // TRUE left out leaves 1 and 2, with no value twice
        assert!(eval("MODE(t.b[0], 1, 2)", &ctx)
            .unwrap_err()
            .to_string()
            .contains("#N/A"));
    }

    /// Text typed into an array, a date among it, is ignored (Excel's MODE page)
    #[test]
    fn mode_ignores_dates_typed_as_text_inside_an_array() {
        let got = eval(
            "MODE({\"2023-01-01\", \"2023-01-01\", 1, 1})",
            &EvalContext::new(),
        );
        assert_eq!(got.unwrap(), Value::Number(1.0));
    }

    /// The blind case `MODE(1,1,#DIV/0!)` (Excel: an error argument is that
    /// error, #DIV/0!) is written with an error literal. The maintainer ruled
    /// on 2026-12-13 that error literals are outside Forge's formula
    /// language, so Forge refuses the formula, and the refusal is asserted.
    /// The error argument itself is `mode_of_an_error_argument_is_that_error`.
    #[test]
    fn the_blind_case_with_an_error_literal_is_refused() {
        let got = eval("MODE(1,1,#DIV/0!)", &EvalContext::new());
        assert!(
            matches!(&got, Err(e) if e.to_string().contains("is not written in a Forge formula")),
            "{got:?}"
        );
    }

    /// Blind cases written by a fresh agent (another model) from the roadmap items, Excel's documented rules and the maintainer's measurements, never the diff, as it wrote them, each with its source (roadmap E-XIRR-DATE-OF-ZERO, E-XNPV-LOGICAL-IS-NUM-ERROR, E-DDB-VDB-NOT-POSITIVE, E-MODE-XNPV-TYPED-LOGICAL)
    #[test]
    fn blind_cases_of_mode_and_logical_values() {
        let ctx = EvalContext::new();
        let cases: Vec<(&str, Result<f64, &str>, &str)> = vec![
            ("MODE({1,2,2,3})", Ok(2.0), "definition"),
            ("MODE(1,2,3)", Err("#N/A"), "rule 4: no repeated number"),
            (
                "MODE(3,1,1,3)",
                Ok(3.0),
                "rule 4: tie goes to the first met (3 is met first)",
            ),
            (
                "MODE.SNGL(-1,-1,0)",
                Ok(-1.0),
                "definition, negative numbers",
            ),
            (
                "MODE(TRUE,TRUE,2)",
                Err("#N/A"),
                "Excel measured: typed logicals not counted",
            ),
            (
                "MODE(TRUE,1,1)",
                Ok(1.0),
                "rule 4: the logical is ignored, 1 repeats",
            ),
            (
                "MODE(\"2\",2,3)",
                Ok(2.0),
                "rule 4: typed numeric text counts as 2",
            ),
            (
                "MODE(\"a\",1,1)",
                Err("#VALUE!"),
                "rule 4: typed non-numeric text",
            ),
            (
                "MODE({TRUE,TRUE,2})",
                Err("#N/A"),
                "rule 4: logicals in an array constant ignored",
            ),
            (
                "MODE({\"a\",\"a\",1,1})",
                Ok(1.0),
                "rule 4: text in an array constant ignored",
            ),
            ("MODE(5,5,5)", Ok(5.0), "definition, one value repeated"),
        ];
        for (formula, want, source) in cases {
            let got = eval(formula, &ctx)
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
