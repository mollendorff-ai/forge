//! How deep a `LAMBDA` may call itself.
//!
//! A formula is evaluated by recursion, so a `LAMBDA` that never ends calling
//! itself ran out of stack, which ends the whole process: `forge mcp` and
//! `forge serve` with every other request (E-LAMBDA-RECURSION-ABORTS). A call
//! is now refused past [`MAX_CALLS`], and has the stack its body needs.

use std::cell::Cell;
use std::rc::Rc;

use super::{EvalError, Value};

/// How many `LAMBDA` calls may be inside one another. Excel's limit is 1,024
/// divided by the number of parameters and one (Microsoft's announcement of
/// `LAMBDA`), so 512 at most: what Excel answers, Forge does.
const MAX_CALLS: usize = 512;

/// The stack one call has before it: a body is a formula the parser accepted,
/// nested [`crate::core::array_calculator::parser::MAX_DEPTH`] levels at most.
/// One of 120 calls of ABS takes 1.5 MiB in a debug build and 0.4 in a
/// release, and one of 126 of SWITCH over an array 2 (measured 2026-12-31):
/// 4 MiB.
#[cfg(not(target_family = "wasm"))]
const ONE_CALL: usize = 4_194_304;

/// The stack added when a thread has less than [`ONE_CALL`] left: 16 MiB.
#[cfg(not(target_family = "wasm"))]
const ADDED: usize = 16_777_216;

/// The `LAMBDA` calls a place of a formula is inside of.
#[derive(Debug, Clone, Default)]
pub struct Calls {
    /// How many
    inside: usize,
    /// Whether one inside the outermost was refused. The whole recursion is
    /// then: a body that calls itself twice and reads an error as an answer
    /// (`IFERROR`, a `LET` name) would meet the limit 2^512 times over.
    refused: Rc<Cell<bool>>,
}

impl Calls {
    /// One more call, inside these
    pub(super) const fn enter(&mut self) {
        self.inside += 1;
    }

    fn refuse(&self) -> EvalError {
        self.refused.set(true);
        too_deep()
    }
}

/// Evaluate the body of a `LAMBDA`, which `calls` counts, with the stack it
/// needs, or refuse it.
///
/// # Errors
///
/// `#NUM!`, as Excel gives, past [`MAX_CALLS`] calls inside one another, for
/// each of them, and what `body` gives.
pub(super) fn call(
    calls: &Calls,
    body: impl FnOnce() -> Result<Value, EvalError>,
) -> Result<Value, EvalError> {
    if calls.inside == 1 {
        calls.refused.set(false);
    }
    // A module in a browser has one stack of 1 MiB, which cannot grow. It
    // lies at the start of the module's memory and grows down to address 0,
    // so the address of a local is what is left of it. It has a name: a
    // literal's own address (`&0_u8`) is in the module's constants, which
    // the stack never nears.
    #[cfg(target_family = "wasm")]
    let here = 0_u8;
    #[cfg(target_family = "wasm")]
    let left = std::ptr::from_ref(std::hint::black_box(&here)) as usize;
    // Elsewhere it grows
    #[cfg(not(target_family = "wasm"))]
    let left = usize::MAX;
    if calls.refused.get() || calls.inside > MAX_CALLS || !holds_one_call(left) {
        return Err(calls.refuse());
    }
    #[cfg(target_family = "wasm")]
    let given = body();
    #[cfg(not(target_family = "wasm"))]
    let given = stacker::maybe_grow(ONE_CALL, ADDED, body);
    if calls.refused.get() {
        return Err(too_deep());
    }
    given
}

fn too_deep() -> EvalError {
    EvalError::new(format!(
        "#NUM!: a LAMBDA calls itself too many times: Forge holds {MAX_CALLS} calls inside one \
         another, fewer in a browser. Check that the recursion ends"
    ))
}

/// Whether a stack with `left` bytes, which cannot grow, has the room one
/// call needs in a browser's module: 384 KiB
const fn holds_one_call(left: usize) -> bool {
    left >= 393_216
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

    /// A browser's module refuses a call with less than 384 KiB of its 1 MiB
    /// stack left (384 x 1,024 is 393,216)
    #[test]
    fn a_stack_that_cannot_grow_holds_a_call_or_not() {
        assert!(holds_one_call(1024 * 1024) && holds_one_call(384 * 1024));
        assert!(!holds_one_call(384 * 1024 - 1) && !holds_one_call(0));
    }

    /// A body that calls itself twice and holds what each call gives, in a
    /// LET name, an argument or an IFERROR, met the limit 2^512 times over: a
    /// Fibonacci with no answer for 1 never ended. The whole recursion is the
    /// error, whatever its body does with it, and the next one starts afresh
    /// (55 is the tenth Fibonacci number)
    #[test]
    fn a_recursion_too_deep_ends_at_once_however_its_body_reads_it() {
        assert!(crate::testing::on_two_mib(|| {
            let me = "CHOOSE(1, self)(self, ";
            let fib = |base: &str, body: &str| {
                format!("LET(f, LAMBDA(self, n, IF({base}, n, {body})), CHOOSE(1, f)(f, 10))")
            };
            let named = format!("LET(a, {me}n - 1), b, {me}n - 2), a + b)");
            for body in [
                named.clone(),
                format!("{me}{me}n - 1))"),
                format!("IFERROR({me}n - 1), 0) + IFERROR({me}n - 1), 0)"),
            ] {
                let endless = fib("FALSE", &body);
                h::fails_with(&endless, "#NUM!: a LAMBDA calls itself too many times");
                h::is_exactly(
                    &format!("IFERROR({endless}, 0) + {}", fib("n < 2", &named)),
                    55.0,
                );
            }
        }));
    }

    /// A LAMBDA holds the names of the place it is written in, one of them a
    /// LAMBDA that holds its own, and so on: 500 calls that write ten each
    /// make a chain of 5,000, and its end ran out of stack
    #[test]
    fn a_long_chain_of_lambdas_is_let_go() {
        assert!(crate::testing::on_two_mib(|| {
            let ten = "acc, LAMBDA(x, acc), ".repeat(10);
            h::is_exactly(
                &format!(
                    "LET(z, LET(f, LAMBDA(self, n, acc, LET({ten}IF(n < 1, acc, \
                     CHOOSE(1, self)(self, n - 1, acc)))), CHOOSE(1, f)(f, 500, 0)), 2)"
                ),
                2.0,
            );
        }));
    }
}
