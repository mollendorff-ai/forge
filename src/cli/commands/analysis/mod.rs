//! Analysis commands: variance, sensitivity, elasticity, goal-seek and break-even.

mod elasticity;
mod goal_seek;
mod root;
mod sensitivity;
mod variance;

pub use elasticity::{elasticity, elasticity_core};
pub use goal_seek::{break_even, goal_seek, goal_seek_core};
// What forge insights runs (ADR-082): the same bisection, sweep and direction
pub use goal_seek::BREAK_EVEN_TOLERANCE;
pub use root::seek;
pub use sensitivity::{calculate_with_override, parse_range};
pub use sensitivity::{sensitivity, sensitivity_core, sensitivity_in_format};
pub use variance::better_direction;
pub use variance::{pct_is_meaningful, variance, variance_core};
// What the command module's tests use
#[cfg(test)]
pub use variance::{export_variance_to_excel, export_variance_to_yaml, print_variance_table};
