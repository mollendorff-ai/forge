//! What a scalar formula's value is beside its number (ADR-060's addendum
//! of 2026-12-13): a logical value stays one and text that spells a number
//! stays text, as in a cell of Excel. Its number, in `Variable::value`, is
//! what arithmetic reads: 1 or 0, or the number the text spells.

use super::Variable;
use crate::core::array_calculator::evaluator::Value;
use serde::{Deserialize, Serialize};

/// The kind of a scalar formula's value beside its number
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ScalarKind {
    /// A number, or a date (`Variable::is_date`)
    #[default]
    Number,
    /// TRUE or FALSE, held as 1 or 0
    Logical,
    /// Text that spells a number (`="5"`), held as that number
    Text(String),
}

impl Variable {
    /// The value as a formula reads it: a date as its text, as a cell of a
    /// date column is (ADR-060), a logical value as TRUE or FALSE, text as
    /// its text, and a number as itself.
    #[must_use]
    pub fn as_value(&self) -> Option<Value> {
        if let Some(date) = self.date_text() {
            return Some(Value::Text(date));
        }
        let number = self.value?;
        Some(match &self.kind {
            ScalarKind::Number => Value::Number(number),
            ScalarKind::Logical => Value::Boolean(number != 0.0),
            ScalarKind::Text(text) => Value::Text(text.clone()),
        })
    }

    /// The value as the model shows it where it is not a number: a date's
    /// text, TRUE or FALSE, or the text; `None` for a number.
    #[must_use]
    pub fn shown_text(&self) -> Option<String> {
        match self.as_value()? {
            Value::Number(_) => None,
            other => Some(other.as_text()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ScalarKind, Variable};
    use crate::core::array_calculator::evaluator::Value;

    fn held(value: Option<f64>, kind: ScalarKind) -> Variable {
        let mut v = Variable::new("x".to_string(), value, Some("=x".to_string()));
        v.kind = kind;
        v
    }

    #[test]
    fn each_kind_is_read_and_shown_as_it_is() {
        let yes = held(Some(1.0), ScalarKind::Logical);
        let no = held(Some(0.0), ScalarKind::Logical);
        let five = held(Some(5.0), ScalarKind::Text("5".to_string()));
        let number = held(Some(5.0), ScalarKind::Number);
        assert_eq!(yes.as_value(), Some(Value::Boolean(true)));
        assert_eq!(no.as_value(), Some(Value::Boolean(false)));
        assert_eq!(five.as_value(), Some(Value::Text("5".to_string())));
        assert_eq!(number.as_value(), Some(Value::Number(5.0)));
        assert_eq!(held(None, ScalarKind::Logical).as_value(), None);
        assert_eq!(yes.shown_text().as_deref(), Some("TRUE"));
        assert_eq!(no.shown_text().as_deref(), Some("FALSE"));
        assert_eq!(five.shown_text().as_deref(), Some("5"));
        assert_eq!(number.shown_text(), None);
        let mut date = held(Some(46053.0), ScalarKind::Number);
        date.is_date = true;
        assert_eq!(date.shown_text().as_deref(), Some("2026-01-31"));
    }

    /// A logical value is `true` or `false` in JSON, text a string
    #[test]
    fn json_keeps_the_kind() {
        assert_eq!(
            held(Some(1.0), ScalarKind::Logical).json_value(),
            serde_json::json!(true)
        );
        assert_eq!(
            held(Some(5.0), ScalarKind::Text("5".to_string())).json_value(),
            serde_json::json!("5")
        );
    }
}
