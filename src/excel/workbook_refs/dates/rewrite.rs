//! The walk over a formula that writes its dates for the workbook: what each
//! part holds (a date, a number, a text), and where a date must become a day
//! number or a day number a date.

use super::super::{Context, WorkbookRefs};
use super::excel_date;
use super::kinds::{
    join, passed_on, switch_results, Kind, Read, ANY_VALUES, CONDITIONS_OF, CRITERIA, GIVE_A_DATE,
    GIVE_TEXT, READ_CONDITIONS, READ_NUMBERS,
};
use crate::core::array_calculator::parser::{Expr, Reference};
use crate::core::array_calculator::whole_column::is_whole_column;

pub(super) struct Dates<'a> {
    pub(super) refs: &'a WorkbookRefs,
    pub(super) ctx: Context<'a>,
    /// Names of an enclosing LET, innermost last
    pub(super) locals: Vec<(String, Kind)>,
}

impl Dates<'_> {
    pub(super) fn word(reference: &Reference) -> String {
        match reference {
            Reference::Scalar(name) => name.clone(),
            Reference::TableColumn { table, column } => format!("{table}.{column}"),
        }
    }

    /// The `table.column` a name is, resolved as `WorkbookRefs::reference`
    /// resolves it; `None` for a scalar or an unknown name.
    pub(super) fn column_of(&self, word: &str) -> Option<String> {
        let known = |table: &str, column: &str| {
            self.refs
                .columns
                .get(table)
                .is_some_and(|c| c.contains_key(column))
                .then(|| format!("{table}.{column}"))
        };
        if word.starts_with('@') && !self.refs.scalars.contains_key(word) {
            if let Some((table, column)) = word.rsplit_once('.') {
                if let Some(found) = known(table, column) {
                    return Some(found);
                }
            }
        }
        match self.ctx {
            Context::Row { table, .. } => {
                if let Some(found) = known(table, word) {
                    return Some(found);
                }
                if matches!(self.refs.resolve_scalar(word, Some(table)), Ok(Some(_))) {
                    return None;
                }
                word.split_once('.').and_then(|(t, c)| known(t, c))
            },
            Context::Scalar { group } => {
                if matches!(self.refs.resolve_scalar(word, group), Ok(Some(_))) {
                    return None;
                }
                word.split_once('.').and_then(|(t, c)| known(t, c))
            },
        }
    }

    pub(super) fn kind_of_name(&self, word: &str) -> Kind {
        if let Some((_, kind)) = self.locals.iter().rev().find(|(name, _)| name == word) {
            return *kind;
        }
        match self.column_of(word) {
            Some(column) if self.refs.date_columns.contains(&column) => Kind::Date,
            Some(column) if self.refs.mixed_columns.contains(&column) => Kind::Mixed,
            Some(column) => match self.refs.text_columns.get(&column) {
                Some(true) => Kind::Text,
                Some(false) => Kind::Number,
                None => Kind::Unknown,
            },
            // A scalar is a number or a date (ADR-060); an unknown name is
            // reported by the translator
            None => {
                let group = match self.ctx {
                    Context::Row { table, .. } => Some(table),
                    Context::Scalar { group } => group,
                };
                let path = match self.refs.resolve_scalar(word, group) {
                    Ok(Some(path)) => path,
                    _ => word.to_string(),
                };
                if self.refs.date_scalars.contains(&path) {
                    Kind::Date
                } else {
                    Kind::Number
                }
            },
        }
    }

    pub(super) fn kind(&self, expr: &Expr) -> Kind {
        match expr {
            Expr::Number(_) | Expr::Boolean(_) | Expr::UnaryOp { .. } => Kind::Number,
            Expr::Text(text) => {
                if excel_date(text).is_some() {
                    Kind::Written
                } else {
                    Kind::Text
                }
            },
            Expr::Reference(reference) => self.kind_of_name(&Self::word(reference)),
            Expr::BinaryOp { op, .. } => {
                if op == "&" {
                    Kind::Text
                } else {
                    Kind::Number
                }
            },
            Expr::FunctionCall { name, args } => self.kind_of_call(&name.to_uppercase(), args),
            Expr::ArrayIndex { .. }
            | Expr::CallResult { .. }
            | Expr::Range { .. }
            | Expr::Array { .. } => Kind::Unknown,
        }
    }

    pub(super) fn kind_of_call(&self, name: &str, args: &[Expr]) -> Kind {
        if name == "DATE" && is_before_march_1900(args) {
            return Kind::Number;
        }
        if GIVE_A_DATE.contains(&name) {
            return Kind::Date;
        }
        if GIVE_TEXT.contains(&name) {
            return Kind::Text;
        }
        if let Some(values) = passed_on(name, args.len()) {
            return join(values.into_iter().map(|i| self.kind(&args[i])));
        }
        match name {
            // The latest, earliest or k-th of dates is a date (ADR-060 addendum);
            // of anything else a number. LARGE, SMALL, MAXIFS and MINIFS take
            // their values from the first argument only.
            "MAX" | "MIN" => self.date_if_all_dates(args),
            "LARGE" | "SMALL" | "MAXIFS" | "MINIFS" => {
                self.date_if_all_dates(&args[..1.min(args.len())])
            },
            "INDEX" => args.first().map_or(Kind::Unknown, |a| self.kind(a)),
            "PREV" => join(args.iter().take(2).map(|a| self.kind(a))),
            "XLOOKUP" => join(args.iter().skip(2).take(2).map(|a| self.kind(a))),
            "SWITCH" => join(
                switch_results(args.len())
                    .into_iter()
                    .map(|i| self.kind(&args[i])),
            ),
            "LET" => {
                // The kind of the body, with the names bound before it
                let mut inner = Dates {
                    refs: self.refs,
                    ctx: self.ctx,
                    locals: self.locals.clone(),
                };
                for pair in args[..args.len().saturating_sub(1)].chunks(2) {
                    if let [Expr::Reference(name), value] = pair {
                        let kind = inner.kind(value);
                        inner.locals.push((Self::word(name), kind));
                    }
                }
                args.last().map_or(Kind::Unknown, |body| inner.kind(body))
            },
            "LAMBDA" | "NA" | "SCENARIO" | "OFFSET" | "INDIRECT" | "VLOOKUP" | "HLOOKUP"
            | "UNIQUE" | "SORT" | "FILTER" | "SEQUENCE" => Kind::Unknown,
            _ => Kind::Number,
        }
    }

    /// A date when every argument is one, a number otherwise.
    fn date_if_all_dates(&self, args: &[Expr]) -> Kind {
        if !args.is_empty() && args.iter().all(|a| self.kind(a).is_date()) {
            Kind::Date
        } else {
            Kind::Number
        }
    }

    /// Whether the value of a part of a formula may be a date: a date, or a
    /// value passed on by `IF` and its like that is a date in some cases.
    pub(super) fn may_be_a_date(&self, expr: &Expr) -> bool {
        if self.kind(expr).is_date() {
            return true;
        }
        let Expr::FunctionCall { name, args } = expr else {
            return false;
        };
        let upper = name.to_uppercase();
        let values: Vec<usize> = match upper.as_str() {
            "PREV" => (0..args.len().min(2)).collect(),
            "LET" => args.len().checked_sub(1).into_iter().collect(),
            "SWITCH" => switch_results(args.len()),
            other => passed_on(other, args.len()).unwrap_or_default(),
        };
        values.into_iter().any(|i| self.may_be_a_date(&args[i]))
    }

    /// Whether a part of a formula has a date in it at all.
    pub(super) fn touches_dates(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Number(_) | Expr::Boolean(_) => false,
            Expr::Text(text) => excel_date(text).is_some(),
            Expr::Array { items, .. } => items.iter().any(|item| self.touches_dates(item)),
            Expr::Reference(reference) => self
                .kind_of_name(&Self::word(reference))
                .may_be_read_as_a_date(),
            Expr::ArrayIndex { array, index } => {
                self.touches_dates(array) || self.touches_dates(index)
            },
            Expr::FunctionCall { name, args } => {
                GIVE_A_DATE.contains(&name.to_uppercase().as_str())
                    || args.iter().any(|a| self.touches_dates(a))
            },
            Expr::CallResult { callable, args } => {
                self.touches_dates(callable) || args.iter().any(|a| self.touches_dates(a))
            },
            Expr::BinaryOp { left, right, .. } => {
                self.touches_dates(left) || self.touches_dates(right)
            },
            Expr::UnaryOp { operand, .. } => self.touches_dates(operand),
            Expr::Range { start, end } => self.touches_dates(start) || self.touches_dates(end),
        }
    }

    /// `expr` as the workbook must hold it for a reader that reads a date as
    /// `read`. `whole` says a column named here is the whole column, not the
    /// cell of the row.
    pub(super) fn write(&mut self, expr: &Expr, read: Read, whole: bool) -> Result<Expr, String> {
        if read == Read::Number && self.kind(expr) == Kind::Mixed {
            return Err(match expr {
                Expr::Reference(reference) => format!(
                    "{} is text in the workbook, and Forge reads its dates as numbers here",
                    Self::word(reference)
                ),
                _ => "text that may be a date is read as a number".to_string(),
            });
        }
        if read == Read::Number && self.is_text_value(expr) {
            // `is_text_value` is true for a call or an `&`, never for a name
            return Err(
                "text is read here as a number; Forge and Excel turn text into numbers differently"
                    .to_string(),
            );
        }
        match expr {
            Expr::Number(_) | Expr::Boolean(_) => Ok(expr.clone()),
            // Excel reads a date written as text in braces as text, Forge as a
            // date (ADR-060), so such a constant is not written as a formula
            Expr::Array { items, .. } => {
                if items
                    .iter()
                    .any(|item| matches!(item, Expr::Text(text) if excel_date(text).is_some()))
                {
                    return Err(
                        "an array constant holds a date as text, which Excel reads as text"
                            .to_string(),
                    );
                }
                Ok(expr.clone())
            },
            Expr::Text(text) => Ok(match (read, as_number(text)) {
                (Read::Number, Some(date)) => date,
                _ => expr.clone(),
            }),
            Expr::Reference(reference) => {
                if read == Read::Text && self.kind_of_name(&Self::word(reference)) == Kind::Date {
                    let is_column = self.column_of(&Self::word(reference)).is_some();
                    if is_column && (whole || matches!(self.ctx, Context::Scalar { .. })) {
                        return Err(format!(
                            "the dates of {} are read as text, a whole column at once",
                            Self::word(reference)
                        ));
                    }
                    return Ok(as_text(expr));
                }
                Ok(expr.clone())
            },
            Expr::UnaryOp { op, operand } => Ok(Expr::UnaryOp {
                op: op.clone(),
                operand: Box::new(self.write(operand, Read::Number, whole)?),
            }),
            Expr::BinaryOp { op, left, right } => {
                if ["<", ">", "<=", ">="].contains(&op.as_str())
                    && [left, right]
                        .iter()
                        .any(|side| matches!(self.kind(side), Kind::Text | Kind::Mixed))
                {
                    // Text is ordered as text in Forge as in Excel
                    // (E-NUMERIC-TEXT-ORDERED-AS-A-NUMBER) where it is plain
                    // and no date; beside it a number or a date is a number
                    let read = |side: &Expr| {
                        match self.kind(side) {
                        Kind::Number | Kind::Date | Kind::Written => Ok(Read::Number),
                        _ if self.is_plain_text(side) => Ok(Read::Text),
                        _ => Err(format!(
                            "{op} compares text Forge may order otherwise than Excel: a date as text, text the formula makes or chooses, or letters beyond plain ASCII"
                        )),
                    }
                    };
                    let (l, r) = (read(left)?, read(right)?);
                    return Ok(binary(
                        op,
                        self.write(left, l, whole)?,
                        self.write(right, r, whole)?,
                    ));
                }
                let read = match op.as_str() {
                    "&" => Read::Text,
                    "=" | "<>" => self.equality(left, right)?,
                    _ => Read::Number,
                };
                Ok(binary(
                    op,
                    self.write(left, read, whole)?,
                    self.write(right, read, whole)?,
                ))
            },
            Expr::FunctionCall { name, args } => self.write_call(name, args, read, whole),
            Expr::ArrayIndex { .. } | Expr::CallResult { .. } | Expr::Range { .. } => {
                if self.touches_dates(expr) {
                    Err("a date inside [ ], a range or a LAMBDA call".to_string())
                } else {
                    Ok(expr.clone())
                }
            },
        }
    }

    /// Whether `expr` is plain text, ASCII letters, digits and spaces,
    /// which Forge orders as Excel does: such text written in the formula, or
    /// a column of it (not a `LET` name, which may stand for anything)
    fn is_plain_text(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Text(text) => text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b' '),
            Expr::Reference(reference) => {
                let word = Self::word(reference);
                !self.locals.iter().any(|(name, _)| *name == word)
                    && self
                        .column_of(&word)
                        .is_some_and(|column| self.refs.plain_text_columns.contains(&column))
            },
            _ => false,
        }
    }

    /// Whether `expr` is text made in the formula that a reader would turn
    /// into a number: a function that gives text, or `&`. Text written in the
    /// formula is what it shows, and `IF` and its like are judged by the
    /// values they pass on.
    pub(super) fn is_text_value(&self, expr: &Expr) -> bool {
        if self.kind(expr) != Kind::Text {
            return false;
        }
        // A column of text is judged by its values (`mixed_columns`): a
        // column of words reads the same in both
        match expr {
            Expr::BinaryOp { op, .. } => op == "&",
            Expr::FunctionCall { name, args } => {
                let upper = name.to_uppercase();
                passed_on(&upper, args.len()).is_none()
                    && !["PREV", "SWITCH", "LET", "XLOOKUP"].contains(&upper.as_str())
            },
            _ => false,
        }
    }

    /// How the formula's own result is written: a text result is text, what
    /// the column holds aside (an imported column of `LEFT(d, 4)` may hold
    /// `2026` as a number). Only what the formula reads is judged.
    pub(super) fn result_read(&self, expr: &Expr, read: Read) -> Read {
        if self.is_text_value(expr) {
            Read::Text
        } else {
            read
        }
    }

    /// How a column handed to a function as it is (the array of `INDEX` or
    /// `MATCH`, the range of a criterion, a column to count) is written: the
    /// cells themselves. Text that may be a date is not read as a number here.
    pub(super) fn handed_on(&self, expr: &Expr) -> Read {
        if matches!(self.kind(expr), Kind::Mixed | Kind::Text) {
            Read::Text
        } else {
            Read::Number
        }
    }

    /// How both sides of `=` or `<>` are read. Forge compares two dates, or a
    /// date and a number, as numbers, and a date with other text as text.
    pub(super) fn equality(&self, left: &Expr, right: &Expr) -> Result<Read, String> {
        let (l, r) = (self.kind(left), self.kind(right));
        if l == Kind::Mixed || r == Kind::Mixed {
            // Text with text in Forge and in the workbook, a date as its
            // text. With a number, Forge finds a date equal to its day
            // number and Excel finds text unequal to any number.
            let other = if l == Kind::Mixed { r } else { l };
            return match other {
                Kind::Number | Kind::Unknown => {
                    Err("text that may be a date is compared with a number".to_string())
                },
                _ => Ok(Read::Text),
            };
        }
        if !l.is_date() && !r.is_date() {
            return Ok(Read::Text);
        }
        let other = if l.is_date() { r } else { l };
        match other {
            // Two dates written in the formula compare as the text they are
            Kind::Written if l == r => Ok(Read::Text),
            Kind::Date | Kind::Written | Kind::Number => Ok(Read::Number),
            // Mixed is settled above: the arm keeps the match whole
            Kind::Text | Kind::Mixed => Ok(Read::Text),
            Kind::Unknown => {
                Err("a date is compared with a value that may be text or a number".to_string())
            },
        }
    }

    /// A value looked up in an array (`MATCH`, `XLOOKUP`): how the value is
    /// read, given what the array holds.
    pub(super) fn looked_up(&self, value: &Expr, array: &Expr) -> Result<Read, String> {
        let (v, a) = (self.kind(value), self.kind(array));
        match (v, a) {
            // Text that may be a date matches a number in Forge (a date is
            // its day number) and never in Excel
            (Kind::Number | Kind::Unknown, Kind::Mixed)
            | (Kind::Mixed, Kind::Number | Kind::Unknown) => Err(
                "text that may be a date is looked up among numbers, or a number in it".to_string(),
            ),
            (Kind::Date | Kind::Written, Kind::Date | Kind::Number) => Ok(Read::Number),
            (Kind::Date | Kind::Written, Kind::Text | Kind::Mixed) | (Kind::Number, _) => {
                Ok(Read::Text)
            },
            (Kind::Text | Kind::Unknown | Kind::Mixed, Kind::Date) => {
                Err("a value that is not a date is looked up in a column of dates".to_string())
            },
            (Kind::Date, _) => Err("a date is looked up in values Forge cannot type".to_string()),
            _ => Ok(Read::Text),
        }
    }

    /// Whether a criterion is text written in the formula that is compared as
    /// text and nothing else: no operator, not a number, not a date.
    pub(super) fn plain_text(criterion: &Expr) -> bool {
        let Expr::Text(text) = criterion else {
            return false;
        };
        let text = text.trim();
        !text.starts_with(['=', '<', '>'])
            && text.parse::<f64>().is_err()
            && crate::core::array_calculator::evaluator::date_serial(text).is_none()
    }

    /// A criterion with a date in it (`"2026-02-28"`, `">=2026-02-01"`,
    /// `">=" & start`), with the date as its day number. `None` for any other
    /// criterion.
    pub(super) fn criterion(&mut self, expr: &Expr, whole: bool) -> Result<Option<Expr>, String> {
        const OPERATORS: [&str; 6] = [">=", "<=", "<>", ">", "<", "="];
        match expr {
            Expr::Text(text) => {
                if let Some(date) = as_number(text) {
                    return Ok(Some(date));
                }
                let found = OPERATORS.iter().find_map(|op| {
                    let date = as_number(text.strip_prefix(op)?.trim())?;
                    Some(binary("&", Expr::Text((*op).to_string()), date))
                });
                Ok(found)
            },
            Expr::BinaryOp { op, left, right } if op == "&" => {
                let is_operator =
                    matches!(&**left, Expr::Text(text) if OPERATORS.contains(&text.trim()));
                if is_operator && self.kind(right).is_date() {
                    let date = self.write(right, Read::Number, whole)?;
                    return Ok(Some(binary("&", (**left).clone(), date)));
                }
                Ok(None)
            },
            _ => Ok(None),
        }
    }

    pub(super) fn write_call(
        &mut self,
        name: &str,
        args: &[Expr],
        read: Read,
        whole: bool,
    ) -> Result<Expr, String> {
        let upper = name.to_uppercase();
        let upper = upper.as_str();
        let whole_arg = |i: usize| whole || is_whole_column(upper, args.len(), i);
        let kind = self.kind_of_call(upper, args);

        // IF and its like pass a value on: every value is written the way the
        // reader of the result reads it.
        if let Some(values) = passed_on(upper, args.len()) {
            let inner = read;
            let written = args
                .iter()
                .enumerate()
                .map(|(i, arg)| {
                    let read = if values.contains(&i) {
                        inner
                    } else if CONDITIONS_OF.contains(&upper) {
                        Read::Number
                    } else {
                        Read::Text
                    };
                    self.write(arg, read, whole)
                })
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(call(name, written));
        }

        let mut written = Vec::with_capacity(args.len());
        match upper {
            "PREV" => {
                let inner = read;
                for (i, arg) in args.iter().enumerate() {
                    let read = if i < 2 { inner } else { Read::Number };
                    written.push(self.write(arg, read, whole)?);
                }
            },
            "SWITCH" => written = self.write_switch(args, read, whole)?,
            "INDEX" => return self.write_index(name, upper, args, read, whole, kind),
            "MATCH" | "XLOOKUP" => {
                return self.write_match(name, upper, args, read, whole, kind);
            },
            "TEXT" => {
                // TEXT formats the day number of a date, in Forge as in Excel
                for (i, arg) in args.iter().enumerate() {
                    let read = if i == 0 { Read::Number } else { Read::Text };
                    written.push(self.write(arg, read, whole)?);
                }
            },
            "LET" => written = self.write_let(args, read, whole)?,
            _ if CRITERIA.iter().any(|(n, _)| *n == upper) => {
                written = self.write_criteria(upper, args, whole)?;
            },
            _ if READ_NUMBERS.contains(&upper) || READ_CONDITIONS.contains(&upper) => {
                for (i, arg) in args.iter().enumerate() {
                    written.push(self.write(arg, Read::Number, whole_arg(i))?);
                }
            },
            _ if ANY_VALUES.contains(&upper) => {
                for (i, arg) in args.iter().enumerate() {
                    let read = self.handed_on(arg);
                    written.push(self.write(arg, read, whole_arg(i))?);
                }
            },
            "SUMPRODUCT" => {
                for (i, arg) in args.iter().enumerate() {
                    if self.kind(arg) == Kind::Date {
                        return Err(
                            "SUMPRODUCT reads a date as 0 in Forge, and as its day number in Excel"
                                .to_string(),
                        );
                    }
                    written.push(self.write(arg, Read::Number, whole_arg(i))?);
                }
            },
            "LAMBDA" => {
                if args.iter().any(|a| self.touches_dates(a)) {
                    return Err("a date inside a LAMBDA".to_string());
                }
                written.extend(args.iter().cloned());
            },
            // What is found is the table's own value: a date in it would be a
            // day number in the workbook and text in Forge, and a date looked
            // up would be compared as one or the other. No rule yet.
            "VLOOKUP" | "HLOOKUP" => {
                if args.iter().any(|a| self.touches_dates(a)) {
                    return Err(format!("a date in {upper}"));
                }
                written.extend(args.iter().cloned());
            },
            _ => {
                // Any other function reads its arguments as Forge holds them:
                // a date as its text, which is what the workbook held for it
                // before dates were written as dates.
                for (i, arg) in args.iter().enumerate() {
                    written.push(self.write(arg, Read::Text, whole_arg(i))?);
                }
            },
        }
        let result = call(name, written);
        // EDATE and its like give a day number in Excel: where the reader
        // wants Forge's text, it is written as text
        Ok(
            if kind.is_date() && GIVE_A_DATE.contains(&upper) && read == Read::Text {
                as_text(&result)
            } else {
                result
            },
        )
    }

    /// The arguments of `SWITCH`: the value and the cases read alike, the
    /// results as the reader of the whole reads them.
    fn write_switch(
        &mut self,
        args: &[Expr],
        read: Read,
        whole: bool,
    ) -> Result<Vec<Expr>, String> {
        let mut written = Vec::with_capacity(args.len());
        let results = switch_results(args.len());
        let compared: Vec<Kind> = (0..args.len())
            .filter(|i| !results.contains(i))
            .map(|i| self.kind(&args[i]))
            .collect();
        let compare = if compared.contains(&Kind::Mixed) {
            // Text with text; with a number Forge may find a date
            // equal to its day number
            if compared
                .iter()
                .all(|k| matches!(k, Kind::Mixed | Kind::Text | Kind::Written))
            {
                Read::Text
            } else {
                return Err("SWITCH compares text that may be a date with a number".to_string());
            }
        } else if compared.iter().any(|k| k.is_date()) {
            // A date is its day number beside a number, and equal to no
            // plain text, which holds no date, in Forge as in Excel
            if (0..args.len())
                .filter(|i| !results.contains(i))
                .all(|i| match self.kind(&args[i]) {
                    Kind::Text => self.is_plain_text(&args[i]),
                    k => k.is_date() || k == Kind::Number,
                })
            {
                Read::Number
            } else {
                return Err("SWITCH compares a date with values that are not dates".to_string());
            }
        } else {
            Read::Text
        };
        for (i, arg) in args.iter().enumerate() {
            let read = if results.contains(&i) { read } else { compare };
            written.push(self.write(arg, read, whole)?);
        }
        Ok(written)
    }

    /// `LET`: a name bound to a date is the day number, and where the body
    /// reads it as text it is written as text there.
    fn write_let(&mut self, args: &[Expr], read: Read, whole: bool) -> Result<Vec<Expr>, String> {
        let mut written = Vec::with_capacity(args.len());
        // A name bound to a date is the day number; where the body
        // reads it as text it is written as text there
        let before = self.locals.len();
        let last = args.len().saturating_sub(1);
        for (i, arg) in args.iter().enumerate() {
            if i < last && i % 2 == 0 {
                written.push(arg.clone());
            } else if i < last {
                let value_kind = self.kind(arg);
                let read = if value_kind.is_date() {
                    Read::Number
                } else {
                    Read::Text
                };
                written.push(self.write(arg, read, whole)?);
                if let Expr::Reference(bound) = &args[i - 1] {
                    let kind = if value_kind.is_date() {
                        Kind::Date
                    } else {
                        value_kind
                    };
                    self.locals.push((Self::word(bound), kind));
                }
            } else {
                written.push(self.write(arg, read, whole)?);
            }
        }
        self.locals.truncate(before);
        Ok(written)
    }

    /// `SUMIF`, `COUNTIFS` and the rest that take a criterion for a range.
    fn write_criteria(
        &mut self,
        upper: &str,
        args: &[Expr],
        whole: bool,
    ) -> Result<Vec<Expr>, String> {
        let whole_arg = |i: usize| whole || is_whole_column(upper, args.len(), i);
        let mut written = Vec::with_capacity(args.len());
        let first = CRITERIA
            .iter()
            .find(|(n, _)| *n == upper)
            .map_or(0, |(_, first)| *first);
        // SUMIF(range, criterion, to add up): the third is added up
        let added_up = if first == 0 { 2 } else { 0 };
        let has_values = !upper.starts_with("COUNT");
        for (i, arg) in args.iter().enumerate() {
            // Ranges are at first, first + 2, ...; a criterion follows each
            let is_criterion = i > first && (i - first) % 2 == 1;
            let read = if is_criterion {
                let range = self.kind(&args[i - 1]);
                if range == Kind::Mixed && !Self::plain_text(arg) {
                    return Err(format!(
                        "{upper}: the criterion is for text that may be a date, which Forge compares as a number"
                    ));
                }
                // Over dates or numbers, a criterion's date is its day
                // number: Excel would read `">=2026-02-01"` in the
                // language it runs in
                if matches!(range, Kind::Date | Kind::Number) {
                    if let Some(criterion) = self.criterion(arg, whole_arg(i))? {
                        written.push(criterion);
                        continue;
                    }
                }
                match (self.kind(arg), range) {
                    (Kind::Date, Kind::Date | Kind::Number) => Read::Number,
                    (Kind::Date, Kind::Unknown | Kind::Written) => {
                        return Err(format!(
                            "{upper}: a date is the criterion for values Forge cannot type"
                        ))
                    },
                    // Excel would read the text in the language it runs in
                    (Kind::Mixed, Kind::Date | Kind::Number | Kind::Unknown) => {
                        return Err(format!(
                            "{upper}: text that may be a date is the criterion for dates or numbers"
                        ))
                    },
                    // A date as the criterion for text is that text
                    _ => Read::Text,
                }
            } else if has_values && i == added_up {
                Read::Number
            } else {
                self.handed_on(arg)
            };
            written.push(self.write(arg, read, whole_arg(i))?);
        }
        Ok(written)
    }

    /// `INDEX`, with the date it gives written as text where the reader
    /// wants text.
    fn write_index(
        &mut self,
        name: &str,
        upper: &str,
        args: &[Expr],
        read: Read,
        whole: bool,
        kind: Kind,
    ) -> Result<Expr, String> {
        let whole_arg = |i: usize| whole || is_whole_column(upper, args.len(), i);
        let mut written = Vec::with_capacity(args.len());
        for (i, arg) in args.iter().enumerate() {
            let read = if i == 0 {
                self.handed_on(arg)
            } else {
                Read::Number
            };
            written.push(self.write(arg, read, whole_arg(i))?);
        }
        let result = call(name, written);
        Ok(if kind == Kind::Date && read == Read::Text {
            as_text(&result)
        } else {
            result
        })
    }

    /// `MATCH`, `XMATCH` and `XLOOKUP`: the value is read as the array is.
    fn write_match(
        &mut self,
        name: &str,
        upper: &str,
        args: &[Expr],
        read: Read,
        whole: bool,
        kind: Kind,
    ) -> Result<Expr, String> {
        let whole_arg = |i: usize| whole || is_whole_column(upper, args.len(), i);
        let mut written = Vec::with_capacity(args.len());
        let [value, array, ..] = args else {
            return Err(format!("{upper} needs a value and an array"));
        };
        let value_read = self.looked_up(value, array)?;
        written.push(self.write(value, value_read, whole_arg(0))?);
        let array_read = self.handed_on(array);
        written.push(self.write(array, array_read, whole_arg(1))?);
        if upper == "XLOOKUP" {
            let found = args.get(2).map_or(Kind::Unknown, |a| self.kind(a));
            if found.is_date() && kind != Kind::Date {
                return Err(
                    "XLOOKUP gives a date, or a value that is not a date when none is found"
                        .to_string(),
                );
            }
        }
        // What is found, and what is given when nothing is: dates as
        // day numbers if both are dates, otherwise as they are
        let rest = if kind == Kind::Date {
            Read::Number
        } else {
            Read::Text
        };
        for (i, arg) in args.iter().enumerate().skip(2) {
            written.push(self.write(arg, rest, whole_arg(i))?);
        }
        let result = call(name, written);
        Ok(
            if upper == "XLOOKUP" && kind == Kind::Date && read == Read::Text {
                as_text(&result)
            } else {
                result
            },
        )
    }
}

/// Whether `DATE(args)`, its arguments numbers written in the formula, is a
/// day before 1900-03-01: a number in Forge, as in Excel (`DATE(1900, 1, 1)`
/// is 1), not a date Forge holds as text. A `DATE` that reads anything else
/// is taken to be a date, as its value is known only once calculated.
fn is_before_march_1900(args: &[Expr]) -> bool {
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
    //! The refusals and the forms of `Dates`, one formula at a time (ADR-054):
    //! each formula is exported from a table `t` (d and e dates, v numbers,
    //! name text) and the result, or the reason for the refusal, is asserted.

    use super::{date_of_numbers, date_of_text, upper_names};
    use crate::core::array_calculator::parser::{parse, Expr};
    use crate::core::array_calculator::tokenizer::tokenize;
    use crate::excel::workbook_refs::dates::Holds;
    use crate::excel::workbook_refs::{Context, WorkbookRefs};

    fn export(formula: &str, holds: Holds) -> Result<String, String> {
        let columns = ["d", "e", "v", "name", "m"].map(String::from).to_vec();
        let mut refs = WorkbookRefs::new([("t", columns, 4)], ["r.x"]);
        refs.add_column_types("t", [("v", false), ("name", true)]);
        refs.add_date_columns("t", ["d", "e"]);
        // m holds dates in some rows and other text in others
        refs.add_mixed_columns("t", ["m"]);
        let row = Context::Row { table: "t", row: 2 };
        refs.to_excel_as(formula, row, holds).map(|t| t.formula)
    }

    fn refused(formula: &str, holds: Holds) -> String {
        export(formula, holds).unwrap_err()
    }

    #[test]
    fn a_date_in_a_range_or_a_lambda_call_is_refused() {
        let reason = "a date inside [ ], a range or a LAMBDA call";
        assert_eq!(refused("=SUM(d:e)", Holds::Other), reason);
        assert_eq!(refused("=LAMBDA(x, x + d)(1)", Holds::Other), reason);
    }

    #[test]
    fn an_array_constant_of_dates_is_refused() {
        assert_eq!(
            refused("=SUM({\"2026-01-31\", \"2026-02-01\"})", Holds::Other),
            "an array constant holds a date as text, which Excel reads as text"
        );
    }

    #[test]
    fn a_date_looked_up_or_looked_in_is_typed_or_refused() {
        let not_date = "a value that is not a date is looked up in a column of dates";
        assert_eq!(refused("=MATCH(name, d, 0)", Holds::Other), not_date);
        assert_eq!(refused("=XLOOKUP(name, d, v)", Holds::Other), not_date);
        assert_eq!(
            export("=MATCH(v, d, 0)", Holds::Other).unwrap(),
            "=MATCH(C2, $A$2:$A$5, 0)"
        );
        assert_eq!(
            refused("=XLOOKUP(d)", Holds::Other),
            "XLOOKUP needs a value and an array"
        );
        assert_eq!(
            export("=XLOOKUP(d, d, v, d)", Holds::Other).unwrap(),
            "=XLOOKUP(A2, $A$2:$A$5, $C$2:$C$5, TEXT(YEAR(A2) * 10000 + MONTH(A2) * 100 + \
             DAY(A2), \"0000-00-00\"))"
        );
    }

    #[test]
    fn switch_reads_its_cases_alike() {
        assert_eq!(
            export("=SWITCH(d, d, 1, 2)", Holds::Other).unwrap(),
            "=SWITCH(A2, A2, 1, 2)"
        );
        assert_eq!(
            export("=SWITCH(d, 1, 2, 3)", Holds::Other).unwrap(),
            "=SWITCH(A2, 1, 2, 3)"
        );
        assert_eq!(
            export("=SWITCH(d, \"2026-01-01\", 1, 2)", Holds::Other).unwrap(),
            "=SWITCH(A2, DATE(2026, 1, 1), 1, 2)"
        );
        assert_eq!(
            refused("=SWITCH(name, \"a\", 1, d, 2, 3)", Holds::Other),
            "SWITCH compares a date with values that are not dates"
        );
    }

    #[test]
    fn a_name_bound_to_a_date_is_its_day_number() {
        assert_eq!(
            export("=LET(x, d, x + 1)", Holds::Other).unwrap(),
            "=LET(_xlpm.x_, A2, _xlpm.x_ + 1)"
        );
    }

    #[test]
    fn a_criterion_with_a_date_is_written_as_the_day_number() {
        assert_eq!(
            export("=COUNTIF(d, \"2026-01-01\")", Holds::Other).unwrap(),
            "=COUNTIF($A$2:$A$5, DATE(2026, 1, 1))"
        );
        assert_eq!(
            export("=COUNTIFS(d, \">=\" & e)", Holds::Other).unwrap(),
            "=COUNTIFS($A$2:$A$5, \">=\" & B2)"
        );
        assert_eq!(
            export("=COUNTIF(d, name)", Holds::Other).unwrap(),
            "=COUNTIF($A$2:$A$5, D2)"
        );
    }

    fn parsed(formula: &str) -> Expr {
        parse(tokenize(formula).unwrap()).unwrap()
    }

    #[test]
    fn text_read_as_a_number_is_refused_with_its_reason() {
        assert_eq!(
            refused("=LEFT(name, 1) * 2 + d", Holds::Other),
            "text is read here as a number; Forge and Excel turn text into numbers differently"
        );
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

    #[test]
    fn the_largest_of_dates_is_a_date() {
        assert_eq!(
            export("=LARGE(d, 1)", Holds::Dates).unwrap(),
            "=LARGE(A2, 1)"
        );
        assert_eq!(
            refused("=LARGE(d, 1)", Holds::Other),
            "its values are dates in some rows and not in others"
        );
    }

    #[test]
    fn an_array_constant_of_numbers_is_kept_as_it_is() {
        assert_eq!(
            export("=SUM({1,2}) + d", Holds::Other).unwrap(),
            "=SUM({1,2}) + A2"
        );
    }

    #[test]
    fn a_date_set_against_a_value_that_cannot_be_typed_is_refused() {
        assert_eq!(
            refused("=IF(d = {1,2}[1], 1, 0)", Holds::Other),
            "a date is compared with a value that may be text or a number"
        );
        assert_eq!(
            refused("=MATCH(d, INDEX({1,2}, 1), 0)", Holds::Other),
            "a date is looked up in values Forge cannot type"
        );
        assert_eq!(
            refused("=COUNTIF({1,2}[1], e)", Holds::Other),
            "COUNTIF: a date is the criterion for values Forge cannot type"
        );
    }

    #[test]
    fn a_criterion_is_read_by_what_its_range_holds() {
        assert_eq!(
            refused("=COUNTIF(m, e)", Holds::Other),
            "COUNTIF: the criterion is for text that may be a date, which Forge compares as a number"
        );
        assert_eq!(
            export("=COUNTIF(d, name & \"x\")", Holds::Other).unwrap(),
            "=COUNTIF($A$2:$A$5, D2 & \"x\")"
        );
        assert_eq!(
            export("=COUNTIF(d, e)", Holds::Other).unwrap(),
            "=COUNTIF($A$2:$A$5, B2)"
        );
    }

    #[test]
    fn a_lambda_with_a_date_in_it_is_refused() {
        assert_eq!(
            refused("=LAMBDA(x, x + d)", Holds::Other),
            "a date inside a LAMBDA"
        );
    }

    #[test]
    fn switch_over_text_that_may_be_a_date_compares_text_with_text() {
        assert_eq!(
            export("=SWITCH(m, \"a\", 1, 2)", Holds::Other).unwrap(),
            "=SWITCH(E2, \"a\", 1, 2)"
        );
        assert_eq!(
            export("=SWITCH(name, \"a\", d, e)", Holds::Dates).unwrap(),
            "=SWITCH(D2, \"a\", A2, B2)"
        );
    }

    #[test]
    fn xlookup_gives_a_date_only_where_what_is_not_found_is_a_date_too() {
        let reason = "XLOOKUP gives a date, or a value that is not a date when none is found";
        assert_eq!(refused("=XLOOKUP(v, v, d, 0)", Holds::Other), reason);
        assert_eq!(refused("=XLOOKUP(d, d, e, 0)", Holds::Other), reason);
        assert_eq!(
            export("=XLOOKUP(d, d, e)", Holds::Dates).unwrap(),
            "=XLOOKUP(A2, $A$2:$A$5, $B$2:$B$5)"
        );
        assert_eq!(
            export("=LEFT(XLOOKUP(d, d, e), 4)", Holds::Other).unwrap(),
            "=LEFT(TEXT(YEAR(XLOOKUP(A2, $A$2:$A$5, $B$2:$B$5)) * 10000 + \
             MONTH(XLOOKUP(A2, $A$2:$A$5, $B$2:$B$5)) * 100 + \
             DAY(XLOOKUP(A2, $A$2:$A$5, $B$2:$B$5)), \"0000-00-00\"), 4)"
        );
    }

    #[test]
    fn a_let_name_that_is_not_a_word_is_left_to_the_translator() {
        assert_eq!(
            refused("=LET(1, d, d)", Holds::Dates),
            "LET: a name must be a single word"
        );
    }

    #[test]
    fn a_date_column_of_an_included_file_is_a_date() {
        let columns = ["d", "v"].map(String::from).to_vec();
        let mut refs = WorkbookRefs::new([("t", columns.clone(), 4)], ["r.x"]);
        refs.add_include_tables("ns", [("t".to_string(), columns, 4)]);
        refs.add_date_columns("@ns.t", ["d"]);
        let row = Context::Row { table: "t", row: 2 };
        let formula = refs
            .to_excel_as("=@ns.t.d + 1", row, Holds::Other)
            .unwrap()
            .formula;
        assert_eq!(formula, "='ns.t'!A2 + 1");
    }

    #[test]
    fn a_refusal_inside_a_call_comes_out_of_it() {
        let range = "a date inside [ ], a range or a LAMBDA call";
        for formula in [
            "=-(d:e)",
            "=COUNTIF(d, \">=\" & EDATE(d:e, 1))",
            "=COUNTIF(d, name & d:e)",
            "=PREV(d:e, 0)",
            "=IF(1, d:e, 2)",
            "=SWITCH(d, d, d:e, 2)",
            "=LET(x, d:e, x)",
            "=LET(x, 1, d:e)",
            "=MATCH(EDATE(d:e, 1), d, 0)",
            "=MATCH(v, d:e, 0)",
            "=XLOOKUP(d, d, v, d:e)",
            "=SUM(v:d)",
            "=COUNTA(d:e)",
            "=COUNTIF(d:e, 1)",
            "=SUMIF(v, 1, d:e)",
            "=INDEX(d:e, 1)",
        ] {
            assert_eq!(refused(formula, Holds::Other), range, "{formula}");
        }
    }

    #[test]
    fn a_date_is_compared_with_text_or_a_number_by_what_the_other_side_is() {
        assert_eq!(
            export("=IF(name = m, 1, 0)", Holds::Other).unwrap(),
            "=IF(D2 = E2, 1, 0)"
        );
        assert_eq!(
            export("=IF(v = d, 1, 0)", Holds::Other).unwrap(),
            "=IF(C2 = A2, 1, 0)"
        );
    }

    #[test]
    fn a_value_passed_on_may_be_a_date() {
        let reason = "its values are dates in some rows and not in others";
        assert_eq!(refused("=PREV(d, 0)", Holds::Other), reason);
        assert_eq!(refused("=LET(x, d, x)", Holds::Other), reason);
    }

    #[test]
    fn an_unknown_column_of_an_included_table_is_left_to_the_translator() {
        let columns = ["d", "v"].map(String::from).to_vec();
        let mut refs = WorkbookRefs::new([("t", columns.clone(), 4)], ["r.x"]);
        refs.add_include_tables("ns", [("t".to_string(), columns, 4)]);
        refs.add_date_columns("@ns.t", ["d"]);
        let row = Context::Row { table: "t", row: 2 };
        let error = refs
            .to_excel_as("=@ns.t.q + d", row, Holds::Other)
            .unwrap_err();
        assert_eq!(error, "unknown name '@ns.t.q'");
        let error = refs.to_excel_as("=@zz + d", row, Holds::Other).unwrap_err();
        assert_eq!(error, "unknown name '@zz'");
    }

    /// A condition reads a date as its day number, in Forge as in Excel
    /// (ADR-054, decision 1, and its addendum of 2026-12-13): IF's and IFS's
    /// conditions and the arguments of AND, OR, XOR and NOT are the date
    /// cell, not its text, which Excel's IF reads as #VALUE!. Forge gives
    /// IF(d, 1, 2) 1 for a date, and Excel IF(A2, 1, 2) 1 for the day number
    /// a date cell holds (IF's page: a number other than 0 is TRUE). A date
    /// written in the formula is DATE(...), and a whole column of dates is
    /// its range. Text that may be a date (m) is text in the workbook, where
    /// IF gives #VALUE! and AND leaves it out, so it is written as values
    #[test]
    fn a_condition_reads_a_date_as_its_day_number() {
        for (formula, excel) in [
            ("=IF(d, 1, 2)", "=IF(A2, 1, 2)"),
            ("=IFS(d, 1, TRUE, 2)", "=IFS(A2, 1, TRUE, 2)"),
            ("=IF(AND(d, TRUE), 1, 0)", "=IF(AND(A2, TRUE), 1, 0)"),
            ("=IF(OR(d, e), 1, 0)", "=IF(OR(A2, B2), 1, 0)"),
            ("=IF(XOR(d, e), 1, 0)", "=IF(XOR(A2, B2), 1, 0)"),
            ("=IF(NOT(d), 1, 0)", "=IF(NOT(A2), 1, 0)"),
            ("=IF(\"2026-01-31\", 1, 2)", "=IF(DATE(2026, 1, 31), 1, 2)"),
            (
                "=IF(AND(\"2026-01-31\"), 1, 0)",
                "=IF(AND(DATE(2026, 1, 31)), 1, 0)",
            ),
            // A condition that is no date is written as before
            ("=IF(name = \"x\", 1, 2)", "=IF(D2 = \"x\", 1, 2)"),
            ("=IF(AND(v, \"x\"), 1, 0)", "=IF(AND(C2, \"x\"), 1, 0)"),
        ] {
            assert_eq!(
                export(formula, Holds::Numbers).as_deref(),
                Ok(excel),
                "{formula}"
            );
        }
        for formula in [
            "=IF(m, 1, 2)",
            "=IF(AND(m, TRUE), 1, 0)",
            "=IFS(m, 1, TRUE, 2)",
        ] {
            assert!(export(formula, Holds::Numbers).is_err(), "{formula}");
        }
        let mut refs = WorkbookRefs::new([("t", vec!["d".to_string()], 4)], ["r.x"]);
        refs.add_date_columns("t", ["d"]);
        let scalar = Context::Scalar { group: Some("r") };
        assert_eq!(
            refs.to_excel_as("=IF(AND(t.d), 1, 0)", scalar, Holds::Numbers)
                .map(|t| t.formula),
            Ok("=IF(AND('t'!$A$2:$A$5), 1, 0)".to_string())
        );
    }

    /// DATE of a day before 1900-03-01 is a number in Forge, as in Excel
    /// (DATE(1900, 1, 1) is 1: Excel's DATE page, years from 1900 on, and day
    /// 1 is 1900-01-01), not a date Forge holds as text. Where text is read
    /// it is that number, so it is written as the call: ISNUMBER(DATE(1900,
    /// 1, 1)) is TRUE in Forge and in the workbook, where the text of the
    /// date gave FALSE. A DATE from 1900-03-01 on is a date, read as its text
    #[test]
    fn a_date_before_march_1900_is_the_number_it_is() {
        for (formula, excel) in [
            (
                "=IF(ISNUMBER(DATE(1900, 1, 1)), 1, 0)",
                "=IF(ISNUMBER(DATE(1900, 1, 1)), 1, 0)",
            ),
            ("=LEN(DATE(1900, 2, 28))", "=LEN(DATE(1900, 2, 28))"),
            ("=LEN(DATE(0, 1, -1 + 2))", "=LEN(DATE(0, 1, -1 + 2))"),
        ] {
            assert_eq!(
                export(formula, Holds::Numbers).as_deref(),
                Ok(excel),
                "{formula}"
            );
        }
        for formula in [
            "=LEN(DATE(1900, 3, 1))",
            "=LEN(DATE(1900, 1, v))",
            "=LEN(DATE(1900, 1, 1 / 0))",
        ] {
            let written = export(formula, Holds::Numbers).unwrap_or_default();
            assert!(
                written.starts_with("=LEN(TEXT(YEAR(DATE("),
                "{formula}: {written}"
            );
        }
    }

    /// `forge import` reads a condition over a date cell as Forge writes it:
    /// `IF(A2, 1, 2)` is `IF(d, 1, 2)`, the same answer in both, and so is
    /// `NOT`, `AND` and a `DATE` before 1900-03-01 read as text, which is the
    /// number in both (ADR-054, decision 8)
    #[test]
    fn import_reads_a_date_as_a_condition() {
        let mut refs = WorkbookRefs::new([("t", vec!["d".to_string()], 4)], ["r.x"]);
        refs.add_date_columns("t", ["d"]);
        let row = Context::Row { table: "t", row: 2 };
        for (excel, forge) in [
            ("=IF(d, 1, 2)", "=IF(d, 1, 2)"),
            ("=IF(AND(d, NOT(d)), 1, 2)", "=IF(AND(d, NOT(d)), 1, 2)"),
            ("=IFS(d, 1, TRUE, 2)", "=IFS(d, 1, TRUE, 2)"),
            (
                "=IF(ISNUMBER(DATE(1900, 1, 1)), 1, 0)",
                "=IF(ISNUMBER(DATE(1900, 1, 1)), 1, 0)",
            ),
        ] {
            assert_eq!(
                refs.read_dates(excel, row, Holds::Numbers).as_deref(),
                Ok(forge),
                "{excel}"
            );
        }
    }

    /// SWITCH compares a date with plain text live: Forge finds the date's
    /// text unequal to text that holds no date, and Excel finds its day
    /// number unequal to any text (SWITCH's page compares as `=` does), so
    /// SWITCH(d, "x", 1, 2) is 2 in both. Text the formula makes may be a
    /// date, which Forge would find equal and Excel not: still refused
    #[test]
    fn switch_compares_a_date_with_plain_text() {
        assert_eq!(
            export("=SWITCH(d, \"x\", 1, 2)", Holds::Numbers).as_deref(),
            Ok("=SWITCH(A2, \"x\", 1, 2)")
        );
        assert_eq!(
            export("=SWITCH(d, 45306, 1, \"x\", 2, 3)", Holds::Numbers).as_deref(),
            Ok("=SWITCH(A2, 45306, 1, \"x\", 2, 3)")
        );
        for formula in [
            "=SWITCH(d, \"x-é\", 1, 2)",
            "=SWITCH(d, LEFT(name, 10), 1, 2)",
        ] {
            assert_eq!(
                export(formula, Holds::Numbers).unwrap_err(),
                "SWITCH compares a date with values that are not dates",
                "{formula}"
            );
        }
    }
}
