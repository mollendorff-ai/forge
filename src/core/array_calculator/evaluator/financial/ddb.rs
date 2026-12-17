//! DDB: the declining balance of an asset over a period (split from the
//! rest of the financial functions to keep each file under 1,500 lines).

use crate::core::array_calculator::evaluator::{
    evaluate, number_or, require_args_range, EvalContext, EvalError, Expr, Value,
};

/// Evaluate `DDB`.
pub(super) fn eval_ddb(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args_range(name, args, 4, 5)?;
    let cost = evaluate(&args[0], ctx)?
        .as_cell_number()
        .ok_or_else(|| EvalError::new("DDB requires cost"))?;
    let salvage = evaluate(&args[1], ctx)?
        .as_cell_number()
        .ok_or_else(|| EvalError::new("DDB requires salvage"))?;
    let life = evaluate(&args[2], ctx)?
        .as_cell_number()
        .ok_or_else(|| EvalError::new("DDB requires life"))?;
    let mut period = evaluate(&args[3], ctx)?
        .as_cell_number()
        .ok_or_else(|| EvalError::new("DDB requires period"))?;
    let factor = if args.len() > 4 {
        number_or(&args[4], ctx, 2.0)?
    } else {
        2.0
    };

    if life == 0.0 {
        return Err(EvalError::new("DDB: life cannot be zero"));
    }
    // Excel's DDB page: the arguments must be positive; a factor of 0 (or
    // FALSE, or an empty cell) is #NUM! in Excel, measured, and a cost or a
    // salvage below 0 is refused as both engines refuse it (roadmap
    // E-DDB-VDB-NOT-POSITIVE)
    if factor <= 0.0 || cost < 0.0 || salvage < 0.0 {
        return Err(EvalError::new(format!(
            "#NUM!: DDB needs a factor above 0 and a cost and salvage of 0 or more, got cost {cost}, salvage {salvage}, factor {factor}"
        )));
    }
    // Excel: a period before the first or after the life is #NUM!
    if period <= 0.0 || period > life {
        return Err(EvalError::new(format!(
            "#NUM!: DDB period must be above 0 and at most the life ({life}), got {period}"
        )));
    }

    // A period after 0 but before 1 is the first period, as Gnumeric's
    // `gnumeric_ddb` reads it (LibreOffice's `ScDDB` gives an error), and
    // with a life under 1 that first period takes all down to the salvage
    // (Forge gave 63053.12 for DDB(944326.664492, 910840.7, 21, 0.8, 3),
    // reading 0.8 as it is; Gnumeric gives 33485.96)
    // (a life under 1 means a period under 1: the period is at most the life)
    if life < 1.0 {
        return Ok(Value::Number((cost - salvage).max(0.0)));
    }
    period = period.max(1.0);

    // The closed form VDB uses, as both engines do: a fractional
    // period is read as it is, and once the value is down to the
    // salvage there is nothing more to take (the loop over whole
    // periods gave 1.10 for DDB(202.845, 35.9, 21, 18.7), where both
    // engines give 0)
    Ok(Value::Number(super::super::schedule::declining(
        cost, salvage, life, period, factor,
    )))
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::eval;
    use super::*;

    #[test]
    fn test_ddb_zero_life() {
        let ctx = EvalContext::new();
        let result = eval("DDB(10000, 1000, 0, 1)", &ctx);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("zero"));
    }

    #[test]
    fn test_ddb_with_factor() {
        let ctx = EvalContext::new();
        // DDB with custom factor
        let result = eval("DDB(10000, 1000, 5, 1, 1.5)", &ctx).unwrap();
        assert!(matches!(result, Value::Number(n) if n > 0.0));
    }

    #[test]
    fn test_ddb_below_salvage() {
        let ctx = EvalContext::new();
        // DDB where depreciation would go below salvage
        // High salvage relative to cost
        let result = eval("DDB(10000, 9000, 5, 5)", &ctx).unwrap();
        assert!(matches!(result, Value::Number(n) if n >= 0.0));
    }

    /// A period after 0 and before 1 is the first period, as in Gnumeric's
    /// `gnumeric_ddb` (by hand from its steps: the first period takes cost
    /// times factor over life, at most down to the salvage), and with a life
    /// under 1 it takes all down to the salvage
    #[test]
    fn ddb_reads_a_period_under_one_as_the_first() {
        use super::super::super::tests::{is_exactly, near, number};
        // 944326.664492 / 7 is more than the 33485.964492 above the salvage
        assert!(near(
            number("DDB(944326.664492, 910840.7, 21, 0.8, 3)"),
            33_485.964_492
        ));
        // 1000 * 2 / 10
        is_exactly("DDB(1000, 100, 10, 0.5)", 200.0);
        is_exactly("DDB(1000, 100, 0.5, 0.25)", 900.0);
        is_exactly("DDB(100, 200, 0.5, 0.25)", 0.0);
    }

    /// The edges the checks above leave open, each figure by hand from the
    /// DDB page's rule (a period's depreciation is the book value times
    /// factor over life, at most down to the salvage): a cost or a salvage
    /// of exactly 0 is allowed, and a life of exactly 1 reads a period
    /// under 1 as the first, by the factor and not all down to the salvage
    #[test]
    fn ddb_takes_a_cost_or_salvage_of_zero_and_a_life_of_one() {
        use super::super::super::tests::is_exactly;
        // 1000 * 2 / 5
        is_exactly("DDB(1000, 0, 5, 1)", 400.0);
        // nothing to depreciate
        is_exactly("DDB(0, 0, 5, 1)", 0.0);
        // life 1, factor 0.5: 1000 * 0.5 = 500, under the 900 above the
        // salvage (a life under 1 would take all 900)
        is_exactly("DDB(1000, 100, 1, 0.5, 0.5)", 500.0);
        // a life under 1 takes all down to the salvage
        is_exactly("DDB(1000, 100, 0.8, 0.5, 0.5)", 900.0);
        // a period of exactly 1 is the first period
        is_exactly("DDB(1000, 100, 10, 1)", 200.0);
    }

    /// Excel's DDB page: all five arguments must be positive numbers, and
    /// the maintainer's Excel gives #NUM! for DDB(10000,1000,5,2,0)
    /// (`excel_asked.py` row 71, 2026-12-13); a factor of FALSE or an empty
    /// cell is 0. VDB takes a factor of 0 (row 72: 3600). Forge gave 0, 0,
    /// 0, 0, 0 and 2100. Roadmap E-DDB-VDB-NOT-POSITIVE
    #[test]
    fn ddb_refuses_a_factor_cost_or_salvage_that_is_not_positive() {
        use super::super::super::tests::is_exactly;
        let mut ctx = EvalContext::new();
        let mut table = std::collections::HashMap::new();
        table.insert(
            "ve".to_string(),
            vec![Value::Number(4.0), Value::Null, Value::Number(9.0)],
        );
        ctx.tables.insert(
            "e".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );
        for f in [
            "DDB(10000,1000,5,2,0)",
            "DDB(10000,1000,5,2,-1.5)",
            "DDB(10000,1000,5,2,FALSE)",
            "DDB(10000,1000,5,2,INDEX(e.ve,2))",
            "DDB(-10000,1000,5,2,1.5)",
            "DDB(10000,-1000,5,2,1.5)",
        ] {
            let got = eval(f, &ctx);
            assert!(
                matches!(&got, Err(e) if e.message.contains("#NUM!")),
                "{f}: {got:?}"
            );
        }
        is_exactly("VDB(10000,1000,5,1,3,0,FALSE)", 3600.0);
        is_exactly("VDB(10000,1000,5,1,3,FALSE,FALSE)", 3600.0);
    }

    /// Blind cases written by a fresh agent (another model) from the roadmap items, Excel's documented rules and the maintainer's measurements, never the diff, as it wrote them, each with its source (roadmap E-XIRR-DATE-OF-ZERO, E-XNPV-LOGICAL-IS-NUM-ERROR, E-DDB-VDB-NOT-POSITIVE, E-MODE-XNPV-TYPED-LOGICAL)
    #[test]
    fn blind_cases_of_ddb() {
        let ctx = EvalContext::new();
        let cases: Vec<(&str, Result<f64, &str>, &str)> = vec![
            (
                "DDB(2400,300,10,1)",
                Ok(480.0),
                "Excel DDB page example (2400*2/10)",
            ),
            (
                "DDB(2400,300,10,10)",
                Ok(22.122_547_2),
                "Excel page shows 22.12; Python loop of the formula, period 10",
            ),
            (
                "DDB(10000,1000,5,5)",
                Ok(296.0),
                "Python: periods 4000,2400,1440,864 leave 1296 above salvage, so min(518.4, 296)",
            ),
            (
                "DDB(2400,300,10,2,3)",
                Ok(504.0),
                "derivation: period 1 = 720, period 2 = 1680*3/10 = 504",
            ),
            ("DDB(10000,1000,5,2,0)", Err("#NUM!"), "measured"),
            (
                "DDB(-10000,1000,5,2)",
                Err("#NUM!"),
                "rule 3: negative cost",
            ),
            (
                "DDB(10000,-1,5,2)",
                Err("#NUM!"),
                "rule 3: negative salvage",
            ),
            (
                "DDB(10000,1000,5,2,-1)",
                Err("#NUM!"),
                "rule 3: negative factor",
            ),
            (
                "DDB(10000,1000,5,2,FALSE)",
                Err("#NUM!"),
                "rule 3: FALSE read as 0, same as the measured factor 0",
            ),
            (
                "DDB(10000,1000,5,0)",
                Err("#NUM!"),
                "rule 3: period must be > 0",
            ),
            (
                "DDB(10000,1000,5,6)",
                Err("#NUM!"),
                "rule 3: period above life",
            ),
            (
                "VDB(10000,1000,5,1,3,0,FALSE)",
                Ok(3600.0),
                "Excel measured (VDB takes factor 0)",
            ),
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
