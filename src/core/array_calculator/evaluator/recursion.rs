//! How deep a `LAMBDA` may call itself.
//!
//! A formula is evaluated by recursion, so a `LAMBDA` that never ends calling
//! itself ran out of stack, which ends the whole process: `forge mcp` and
//! `forge serve` with every other request (E-LAMBDA-RECURSION-ABORTS). A call
//! is now refused past [`MAX_CALLS`], and has the stack its body needs.

use super::{EvalContext, EvalError, Value};

/// How many `LAMBDA` calls may be inside one another. Excel's limit is 1,024
/// divided by the number of parameters and one (Microsoft's announcement of
/// `LAMBDA`), so 512 at most: what Excel answers, Forge does.
const MAX_CALLS: usize = 512;

/// The stack one call has before it: a body is a formula the parser accepted,
/// nested [`crate::core::array_calculator::parser::MAX_DEPTH`] levels at most.
/// One of 120 calls of ABS takes 1.5 MiB in a debug build and 0.4 in a
/// release (measured 2026-12-31).
#[cfg(not(target_family = "wasm"))]
const ONE_CALL: usize = 2 * 1024 * 1024;

/// The stack added when a thread has less than [`ONE_CALL`] left.
#[cfg(not(target_family = "wasm"))]
const ADDED: usize = 8 * 1024 * 1024;

/// Evaluate the body of a `LAMBDA`, whose context is `ctx`, with the stack it
/// needs, or refuse it.
///
/// # Errors
///
/// `#NUM!`, as Excel gives, past [`MAX_CALLS`] calls inside one another, and
/// what `body` gives.
pub(super) fn call(
    ctx: &EvalContext,
    body: impl FnOnce() -> Result<Value, EvalError>,
) -> Result<Value, EvalError> {
    if ctx.calls > MAX_CALLS {
        return Err(too_deep());
    }
    with_stack(body)
}

fn too_deep() -> EvalError {
    EvalError::new(format!(
        "#NUM!: a LAMBDA calls itself too many times: Forge holds {MAX_CALLS} calls inside one \
         another, fewer in a browser. Check that the recursion ends"
    ))
}

#[cfg(not(target_family = "wasm"))]
fn with_stack(body: impl FnOnce() -> Result<Value, EvalError>) -> Result<Value, EvalError> {
    stacker::maybe_grow(ONE_CALL, ADDED, body)
}

/// A module in a browser has one stack of 1 MiB, which cannot grow. It lies
/// at the start of the module's memory and grows down to address 0, so the
/// address of a local is what is left of it.
#[cfg(target_family = "wasm")]
fn with_stack(body: impl FnOnce() -> Result<Value, EvalError>) -> Result<Value, EvalError> {
    const ONE_CALL: usize = 384 * 1024;
    let here = 0_u8;
    if (std::ptr::from_ref(std::hint::black_box(&here)) as usize) < ONE_CALL {
        return Err(too_deep());
    }
    body()
}

#[cfg(test)]
mod tests {
    use super::super::tests as h;
    use super::*;

    /// The sum of 1 to `n`, by a `LAMBDA` that calls itself `n` times more,
    /// its body inside `levels` calls of ABS
    fn sum_to(n: usize, levels: usize) -> String {
        format!(
            "LET(f, LAMBDA(self, n, {}IF(n < 1, 0, n + CHOOSE(1, self)(self, n - 1))){}, \
             CHOOSE(1, f)(f, {n}))",
            "ABS(".repeat(levels),
            ")".repeat(levels)
        )
    }

    /// By hand, the sum of 1 to n is n (n + 1) / 2: 5,050 for 100 and 130,816
    /// for 511, whose last call, for 0, is the 512th. Each on the 2 MiB of a
    /// server's thread, also when the body nests 100 levels more
    #[test]
    fn a_lambda_that_calls_itself_answers() {
        assert!(crate::testing::on_two_mib(|| {
            for (n, levels, sum) in [(0, 0, 0.0), (100, 0, 5050.0), (100, 100, 5050.0)] {
                h::is_exactly(&sum_to(n, levels), sum);
            }
            h::is_exactly(&sum_to(MAX_CALLS - 1, 100), 130_816.0);
        }));
    }

    /// One call more is refused, and so is a recursion that never ends, with
    /// Excel's #NUM! (its LAMBDA page), which a formula can meet
    #[test]
    fn a_recursion_too_deep_is_an_error_that_names_it() {
        assert!(crate::testing::on_two_mib(|| {
            let endless = "LET(f, LAMBDA(self, CHOOSE(1, self)(self)), CHOOSE(1, f)(f))";
            for formula in [sum_to(MAX_CALLS, 0), endless.to_string()] {
                h::fails_with(
                    &formula,
                    "#NUM!: a LAMBDA calls itself too many times: Forge holds 512",
                );
                h::is_exactly(&format!("IFERROR({formula}, 7)"), 7.0);
            }
        }));
    }
}
