//! `OFFSET` written for Excel, where it means what it means in Forge
//! (E-OFFSET-ONE-VALUE): its reference is a column of a table of the model,
//! read whole in a row formula too, and the export lays the table out as
//! Forge's OFFSET counts it, a header in row 1, the rows from row 2, the
//! columns in model order from A and nothing else on the sheet. So
//! `OFFSET(t.b, 1, 0)` is Excel's `OFFSET('t'!$B$2:$B$4, 1, 0)`. Any other
//! reference (a scalar, an expression, INDEX, INDIRECT, an included file's
//! table, which Forge moves only down) has no Excel equivalent, and the
//! formula is written as its value.

use super::{matching_paren, sheet_prefix, split_arguments, Call, Context, Locals, WorkbookRefs};
use crate::core::array_calculator::tokenizer::Token;

/// Why an OFFSET is written as its value
const NOT_A_COLUMN: &str = "OFFSET of what is not a table column has no Excel equivalent";

impl WorkbookRefs {
    /// Translate `OFFSET(...)` whose name is `tokens[at]`: its Excel text,
    /// and the index of the token after its `)`.
    pub(super) fn translate_offset(
        &self,
        tokens: &[Token],
        at: usize,
        ctx: Context<'_>,
        (calls, locals): (&[Call], &Locals),
        has_range: &mut bool,
    ) -> Result<(String, usize), String> {
        // From OFFSET's name: the scan counts parentheses only
        let close = matching_paren(tokens, at).ok_or("OFFSET: missing )")?;
        let args = split_arguments(&tokens[at + 2..close]);
        let range = match args.first() {
            Some([Token::Identifier(word)]) if locals.get(word).is_none() => {
                self.offset_range(word, ctx)
            },
            _ => None,
        }
        .ok_or(NOT_A_COLUMN)?;
        *has_range = true;
        let mut text = format!("OFFSET({range}");
        for arg in args.iter().skip(1) {
            text.push_str(", ");
            text.push_str(&self.translate(arg, ctx, calls, locals, has_range)?);
        }
        text.push(')');
        Ok((text, close + 1))
    }

    /// The whole range of the table column `word` names, as Forge reads the
    /// name: a column of the row formula's table, else `table.column` of a
    /// table of the model, unless a scalar has that name.
    fn offset_range(&self, word: &str, ctx: Context<'_>) -> Option<String> {
        if let Context::Row { table, .. } = ctx {
            if let Some(letter) = self.columns.get(table).and_then(|c| c.get(word)) {
                return Some(self.column_range("", table, letter));
            }
        }
        // A scalar's name comes first; an included file's table
        // (`@costs.prices.flour`) splits to no table of the model
        if self.scalars.contains_key(word) {
            return None;
        }
        let (table, column) = word.split_once('.')?;
        let letter = self.columns.get(table)?.get(column)?;
        Some(self.column_range(&sheet_prefix(self.sheet_of(table)), table, letter))
    }
}

#[cfg(test)]
mod tests {
    use super::super::Context;
    use super::*;

    /// Table `t` (x, y, z in columns A to C, 3 rows) and `u` (p, q), and a
    /// scalar `s.n`
    fn refs() -> WorkbookRefs {
        let t = ["x", "y", "z"].map(String::from).to_vec();
        let u = ["p", "q"].map(String::from).to_vec();
        WorkbookRefs::new([("t", t, 3), ("u", u, 3)], ["s.n"])
    }

    fn row(formula: &str) -> Result<String, String> {
        refs()
            .to_excel(formula, Context::Row { table: "t", row: 2 })
            .map(|t| t.formula)
    }

    fn scalar(formula: &str) -> Result<String, String> {
        refs()
            .to_excel(formula, Context::Scalar { group: Some("s") })
            .map(|t| t.formula)
    }

    /// OFFSET's reference is the column's whole range, in a row formula too,
    /// and its other arguments are written as any are
    #[test]
    fn offset_of_a_table_column_is_excels_own() {
        assert_eq!(
            row("=OFFSET(y, x - 1, 0, 1, 1)").unwrap(),
            "=OFFSET($B$2:$B$4, A2 - 1, 0, 1, 1)"
        );
        assert_eq!(
            row("=SUM(OFFSET(u.q, 1, -1))").unwrap(),
            "=SUM(OFFSET('u'!$B$2:$B$4, 1, -1))"
        );
        assert_eq!(
            scalar("=SUM(OFFSET(t.x, 0, 1, 2)) + s.n").unwrap(),
            "=SUM(OFFSET('t'!$A$2:$A$4, 0, 1, 2)) + $B$2"
        );
        assert_eq!(
            scalar("=OFFSET(t.z, 1, 0, 1, 1) * 2").unwrap(),
            "=OFFSET('t'!$C$2:$C$4, 1, 0, 1, 1) * 2"
        );
    }

    /// A scalar named as a table's column is the scalar, as Forge reads the
    /// name first: written as its value
    #[test]
    fn a_scalar_named_as_a_column_is_no_range() {
        let t = ["x"].map(String::from).to_vec();
        let refs = WorkbookRefs::new([("t", t, 3)], ["t.x"]);
        let written = refs.to_excel("=OFFSET(t.x, 1, 0)", Context::Scalar { group: None });
        assert!(written.is_err_and(|e| e.contains(NOT_A_COLUMN)));
    }

    /// What Forge reads as no table column, or moves only down, is written
    /// as its value
    #[test]
    fn offset_of_anything_else_has_no_excel_equivalent() {
        for formula in [
            "=OFFSET(s.n, 0, 0)",
            "=OFFSET(n, 0, 0)",
            "=OFFSET(t.x * 2, 0, 0)",
            "=OFFSET(INDEX(t.x, 1), 1, 0)",
            "=OFFSET(t.nope, 1, 0)",
            "=OFFSET(nope.x, 1, 0)",
            "=OFFSET(nope, 1, 0)",
            "=OFFSET(@inc.t.x, 1, 0)",
            "=OFFSET()",
        ] {
            assert!(
                scalar(formula).is_err_and(|e| e.contains(NOT_A_COLUMN)),
                "{formula}"
            );
        }
        assert!(row("=LET(x, 1, OFFSET(x, 0, 0))").is_err(), "a LET name");
        assert!(row("=OFFSET(x, NOW(), 0)").is_err(), "an argument refused");
        assert!(row("=OFFSET(x, 1, 0").is_err(), "no )");
    }
}
