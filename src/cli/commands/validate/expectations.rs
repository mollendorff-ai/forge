//! The stored values and the expectations `forge validate` compares with
//! what the model calculates (ADR-074).

use super::super::apply_scenario;
use super::super::names::{expected_name, scalar};
use super::super::results::{ExpectationCheck, ValidationMismatch, ValidationResult};
use super::{meets, STORED_TOLERANCE};
use crate::core::precision::to_15_digits;
use crate::core::ArrayCalculator;
use crate::error::{ForgeError, ForgeResult};
use crate::types::{Expected, ParsedModel};

/// Each stored value that is not what its formula gives. A formula with no
/// stored value has nothing to compare; it is in `uncalculated`.
pub(super) fn stale_values(
    model: &ParsedModel,
    calculated: &ParsedModel,
) -> Vec<ValidationMismatch> {
    model
        .scalars
        .iter()
        .filter_map(|(name, original)| {
            let expected = calculated.scalars.get(name).and_then(|v| v.value);
            let (current_value, expected_value) = original.value.zip(expected)?;
            let diff = (current_value - expected_value).abs();
            (diff > STORED_TOLERANCE).then(|| ValidationMismatch {
                name: name.clone(),
                current_value,
                expected_value,
                diff,
            })
        })
        .collect()
}

/// The expectations of the file as written, against `base` (the model as
/// calculated), then of each scenario that has some, calculated under it, in
/// the order of their names.
pub(super) fn check_expectations(
    model: &ParsedModel,
    base: &ParsedModel,
    result: &mut ValidationResult,
) -> ForgeResult<()> {
    let mut differences = unmet(checks(None, &model.expect, base));
    let mut checked = model.expect.len();
    let mut names: Vec<&String> = model
        .scenarios
        .iter()
        .filter(|(_, s)| !s.expect.is_empty())
        .map(|(name, _)| name)
        .collect();
    names.sort_unstable();
    for name in &names {
        let mut under = model.clone();
        apply_scenario(&mut under, name)?;
        let calculated = ArrayCalculator::new(under).calculate_all().map_err(|e| {
            ForgeError::Validation(format!("Scenario '{name}' does not calculate: {e}"))
        })?;
        let expect = &model.scenarios[*name].expect;
        differences.extend(unmet(checks(Some(name), expect, &calculated)));
        checked += expect.len();
    }
    result.expectations_checked = checked;
    result.base_checked = model.expect.len();
    result.scenarios_checked = names.len();
    result.expectations_met = differences.is_empty();
    result.expectation_differences = differences;
    Ok(())
}

fn unmet(checks: Vec<ExpectationCheck>) -> Vec<ExpectationCheck> {
    checks.into_iter().filter(|c| !c.met).collect()
}

/// Each expectation of `expect` against `calculated`, the model calculated
/// as the file is written or under `scenario`.
pub(in crate::cli::commands) fn checks(
    scenario: Option<&str>,
    expect: &[Expected],
    calculated: &ParsedModel,
) -> Vec<ExpectationCheck> {
    expect
        .iter()
        .map(|e| {
            let found = expected_name(calculated, &e.name).and_then(|full| {
                let value = scalar(calculated, &full).and_then(|v| v.value);
                value
                    .map(|got| (full, got))
                    .ok_or_else(|| "the model gives no number by this name".to_string())
            });
            let (path, got, reason) = match found {
                Ok((full, got)) => (Some(full), Some(got), None),
                Err(why) => (None, None, Some(why)),
            };
            // Compared in full, reported to 15 digits as every result is
            ExpectationCheck {
                scenario: scenario.map(str::to_string),
                name: e.name.clone(),
                path,
                met: got.is_some_and(|g| meets(e.value, g)),
                expected: to_15_digits(e.value),
                formula: e.formula.clone(),
                got: got.map(to_15_digits),
                diff: got.map(|g| to_15_digits((g - e.value).abs())),
                reason,
            }
        })
        .collect()
}
