//! The forms of a formula's parts: a call or an operation built for the
//! workbook, a date written as `DATE(...)` or as its text, and the same read
//! back by `forge import` (ADR-054).

use super::excel_date;
use crate::core::array_calculator::parser::Expr;

/// Whether `DATE(args)`, its arguments numbers written in the formula, is a
/// day before 1900-03-01: a number in Forge, as in Excel (`DATE(1900, 1, 1)`
/// is 1), not a date Forge holds as text. A `DATE` that reads anything else
/// is taken to be a date, as its value is known only once calculated.
pub(super) fn is_before_march_1900(args: &[Expr]) -> bool {
    fn is_constant(expr: &Expr) -> bool {
        match expr {
            Expr::Number(_) => true,
            Expr::UnaryOp { operand, .. } => is_constant(operand),
            Expr::BinaryOp { op, left, right } => {
                op != "&" && is_constant(left) && is_constant(right)
            },
            _ => false,
        }
    }
    use crate::core::array_calculator::evaluator::{evaluate, EvalContext, Value};
    args.iter().all(is_constant)
        && matches!(
            evaluate(&call("DATE", args.to_vec()), &EvalContext::new()),
            Ok(Value::Number(_))
        )
}

pub(super) fn call(name: &str, args: Vec<Expr>) -> Expr {
    Expr::FunctionCall {
        name: name.to_string(),
        args,
    }
}

pub(super) fn binary(op: &str, left: Expr, right: Expr) -> Expr {
    Expr::BinaryOp {
        op: op.to_string(),
        left: Box::new(left),
        right: Box::new(right),
    }
}

/// The date text Forge holds, from the day number the workbook holds.
pub(super) fn as_text(date: &Expr) -> Expr {
    let part = |function: &str, times: f64| {
        binary("*", call(function, vec![date.clone()]), Expr::Number(times))
    };
    call(
        "TEXT",
        vec![
            binary(
                "+",
                binary("+", part("YEAR", 10000.0), part("MONTH", 100.0)),
                call("DAY", vec![date.clone()]),
            ),
            Expr::Text("0000-00-00".to_string()),
        ],
    )
}

/// `"2026-01-31"` as `DATE(2026, 1, 31)`.
pub(super) fn as_number(text: &str) -> Option<Expr> {
    let (year, month, day) = excel_date(text)?;
    Some(call(
        "DATE",
        vec![
            Expr::Number(f64::from(year)),
            Expr::Number(f64::from(month)),
            Expr::Number(f64::from(day)),
        ],
    ))
}

/// `expr` with every part replaced by what `change` gives for it, parts
/// before the whole.
pub(super) fn map(expr: &Expr, change: &impl Fn(Expr) -> Expr) -> Expr {
    let all = |items: &[Expr]| items.iter().map(|e| map(e, change)).collect::<Vec<_>>();
    let inner = match expr {
        Expr::Number(_)
        | Expr::Text(_)
        | Expr::Boolean(_)
        | Expr::Array { .. }
        | Expr::Reference(_) => expr.clone(),
        Expr::ArrayIndex { array, index } => Expr::ArrayIndex {
            array: Box::new(map(array, change)),
            index: Box::new(map(index, change)),
        },
        Expr::FunctionCall { name, args } => Expr::FunctionCall {
            name: name.clone(),
            args: all(args),
        },
        Expr::CallResult { callable, args } => Expr::CallResult {
            callable: Box::new(map(callable, change)),
            args: all(args),
        },
        Expr::BinaryOp { op, left, right } => Expr::BinaryOp {
            op: op.clone(),
            left: Box::new(map(left, change)),
            right: Box::new(map(right, change)),
        },
        Expr::UnaryOp { op, operand } => Expr::UnaryOp {
            op: op.clone(),
            operand: Box::new(map(operand, change)),
        },
        Expr::Range { start, end } => Expr::Range {
            start: Box::new(map(start, change)),
            end: Box::new(map(end, change)),
        },
    };
    change(inner)
}

pub(super) fn is_call<'e>(expr: &'e Expr, function: &str) -> Option<&'e [Expr]> {
    match expr {
        Expr::FunctionCall { name, args } if name.eq_ignore_ascii_case(function) => Some(args),
        _ => None,
    }
}

/// The date in `TEXT(YEAR(d)*10000+MONTH(d)*100+DAY(d), "0000-00-00")`, the
/// text of a date as [`as_text`] writes it.
pub(super) fn date_of_text(expr: &Expr) -> Option<Expr> {
    let [number, Expr::Text(format)] = is_call(expr, "TEXT")? else {
        return None;
    };
    if format != "0000-00-00" {
        return None;
    }
    let part = |expr: &Expr, function: &str, times: f64| -> Option<Expr> {
        let Expr::BinaryOp { op, left, right } = expr else {
            return None;
        };
        let [date] = is_call(left, function)? else {
            return None;
        };
        (op == "*" && **right == Expr::Number(times)).then(|| date.clone())
    };
    let Expr::BinaryOp { op, left, right } = number else {
        return None;
    };
    let Expr::BinaryOp {
        op: inner_op,
        left: year,
        right: month,
    } = &**left
    else {
        return None;
    };
    let [day] = is_call(right, "DAY")? else {
        return None;
    };
    let year = part(year, "YEAR", 10000.0)?;
    let month = part(month, "MONTH", 100.0)?;
    (op == "+" && inner_op == "+" && year == month && year == *day).then_some(year)
}

/// The date in `DATE(2026, 1, 31)`, as Forge writes it: `"2026-01-31"`.
pub(super) fn date_of_numbers(expr: &Expr) -> Option<Expr> {
    let [Expr::Number(year), Expr::Number(month), Expr::Number(day)] = is_call(expr, "DATE")?
    else {
        return None;
    };
    let whole = |n: &f64| n.fract() == 0.0 && (0.0..10000.0).contains(n);
    if !(whole(year) && whole(month) && whole(day)) {
        return None;
    }
    let text = format!("{year:04.0}-{month:02.0}-{day:02.0}");
    excel_date(&text).map(|_| Expr::Text(text))
}

pub(super) fn upper_names(expr: &Expr) -> Expr {
    map(expr, &|e| match e {
        Expr::FunctionCall { name, args } => Expr::FunctionCall {
            name: name.to_uppercase(),
            args,
        },
        other => other,
    })
}

#[cfg(test)]
mod tests {
    use super::{date_of_numbers, date_of_text, upper_names};
    use crate::core::array_calculator::parser::{parse, Expr};
    use crate::core::array_calculator::tokenizer::tokenize;

    fn parsed(formula: &str) -> Expr {
        parse(tokenize(formula).unwrap()).unwrap()
    }

    #[test]
    fn the_text_of_a_date_is_read_back_only_in_its_exact_shape() {
        let good = "TEXT(YEAR(d) * 10000 + MONTH(d) * 100 + DAY(d), \"0000-00-00\")";
        assert_eq!(date_of_text(&parsed(good)), Some(parsed("d")));
        for bad in [
            "d",
            "TEXT(1, \"0000-00-00\")",
            "TEXT(d)",
            "TEXT(YEAR(d) + DAY(d), \"0000-00-00\")",
            "TEXT(YEAR(d, e) * 10000 + MONTH(d) * 100 + DAY(d), \"0000-00-00\")",
            "TEXT(YEAR(d) * 10000 + MONTH(d) * 100 + DAY(d, e), \"0000-00-00\")",
            "TEXT(d, \"0000-00-00\")",
            "TEXT(YEAR(d) * 10000 + MONTH(d) * 100 + DAY(d), \"yyyy\")",
            "TEXT(YEAR(d) * 10000 + MONTH(d) * 100 + 5, \"0000-00-00\")",
            "TEXT(1 + MONTH(d) * 100 + DAY(d), \"0000-00-00\")",
            "TEXT(YEAR(d) * 10000 + 5 + DAY(d), \"0000-00-00\")",
            "TEXT(YEAR(d) + MONTH(d) * 100 + DAY(d), \"0000-00-00\")",
            "TEXT(MONTH(d) * 10000 + MONTH(d) * 100 + DAY(d), \"0000-00-00\")",
            "TEXT(YEAR(d) * 10000 + MONTH(d) * 100 - DAY(d), \"0000-00-00\")",
            "TEXT(YEAR(d) * 10000 + MONTH(e) * 100 + DAY(d), \"0000-00-00\")",
        ] {
            assert_eq!(date_of_text(&parsed(bad)), None, "{bad}");
        }
    }

    #[test]
    fn a_date_of_numbers_is_read_back_only_when_it_is_a_date() {
        assert_eq!(
            date_of_numbers(&parsed("DATE(2026, 1, 31)")),
            Some(Expr::Text("2026-01-31".to_string()))
        );
        for bad in [
            "DATE(2026, 1)",
            "DATE(d, 1, 31)",
            "DATE(2026.5, 1, 31)",
            "DATE(10000, 1, 31)",
            "DATE(2026, 2, 30)",
            "DATE(1899, 1, 1)",
        ] {
            assert_eq!(date_of_numbers(&parsed(bad)), None, "{bad}");
        }
    }

    #[test]
    fn upper_names_reaches_every_kind_of_expression() {
        let lower = parsed("-sum(a[1], f(2)(3), b:c)");
        let upper = parsed("-SUM(a[1], F(2)(3), b:c)");
        assert_eq!(upper_names(&lower), upper);
    }
}
