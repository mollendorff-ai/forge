//! How deep a formula nests: the levels entered and left as it is read, and
//! the depth of its tree, which a chain of operators makes deeper

use super::{Expr, ParseError, Parser};

/// How deep a formula may nest, the formula itself being the first level.
///
/// Parentheses, function arguments, `[ ]`, a chain of operators (`a + b + c`
/// nests to the left in the tree) and a run of `-` or `^` each count one
/// level. The evaluator and the drop of the tree recurse to the depth of the
/// tree, so without a limit a formula of 10,000 parentheses ends the process
/// with a stack overflow (roadmap T1-DEPTH). No real model comes near 128,
/// and a debug build on a 2 MiB thread, the size of a test thread, overflows
/// between 160 and 192 levels of function calls.
pub const MAX_DEPTH: usize = 128;

impl Parser {
    /// Enter one more level of nesting; the caller gives it back with
    /// `self.depth -= n` when the rule is done.
    pub(super) fn enter(&mut self) -> Result<(), ParseError> {
        if self.depth >= MAX_DEPTH {
            return Err(self.too_deep());
        }
        self.depth += 1;
        self.deepest = self.deepest.max(self.depth);
        Ok(())
    }

    pub(super) fn too_deep(&self) -> ParseError {
        ParseError::new(
            format!(
                "The formula is nested more than {MAX_DEPTH} levels deep (parentheses, \
                 function arguments and chained operators each count one). Split it into \
                 several named values or columns"
            ),
            self.position,
        )
    }

    /// One operator more of a chain (`a + b + c`), whose tree sinks one level
    /// below it: it enters a level, and the tree stays under twice
    /// [`MAX_DEPTH`].
    pub(super) fn link(&mut self, links: &mut usize) -> Result<(), ParseError> {
        if self.deepest >= 2 * MAX_DEPTH {
            return Err(self.too_deep());
        }
        self.enter()?;
        *links += 1;
        self.deepest += 1;
        Ok(())
    }

    /// Start a chain, whose own depth is measured from here; gives what
    /// [`Self::end`] needs back
    pub(super) const fn start(&mut self) -> usize {
        std::mem::replace(&mut self.deepest, self.depth)
    }

    /// Leave a chain of `links` operators, `before` being the deepest level
    /// reached ahead of it
    pub(super) fn end(&mut self, links: usize, before: usize) {
        self.depth -= links;
        self.deepest = self.deepest.max(before);
    }

    /// A chain of `operand`s with any of `ops` between them, which groups
    /// left to right
    pub(super) fn chain(
        &mut self,
        ops: &[&str],
        operand: fn(&mut Self) -> Result<Expr, ParseError>,
    ) -> Result<Expr, ParseError> {
        let before = self.start();
        let mut left = operand(self)?;
        let mut links = 0;
        while let Some(op) = self.match_any_operator(ops) {
            self.link(&mut links)?;
            let under_left = self.start();
            let right = operand(self)?;
            // The right operand is one level below its operator, whatever
            // the links ahead of it
            self.deepest = under_left.max(self.deepest + 1 - links);
            left = Expr::BinaryOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        self.end(links, before);
        Ok(left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::array_calculator::parser::parse;
    use crate::core::array_calculator::tokenizer::tokenize;

    // Nesting limit (roadmap T1-DEPTH): the formula itself is the first level

    fn parse_formula(formula: &str) -> Result<Expr, ParseError> {
        let tokens = tokenize(formula).map_err(|e| ParseError::new(e.message, e.position))?;
        parse(tokens)
    }

    fn refused(formula: &str) -> bool {
        match parse_formula(formula) {
            Ok(_) => false,
            Err(e) => {
                assert!(
                    e.message
                        .contains(&format!("nested more than {MAX_DEPTH} levels")),
                    "{}",
                    e.message
                );
                true
            },
        }
    }

    /// The largest `n` the formula built by `build` accepts, found by
    /// trying one past it
    fn at_the_limit(build: impl Fn(usize) -> String, n: usize) {
        assert!(!refused(&build(n)), "{n} should be accepted");
        let one_more = n + 1;
        assert!(refused(&build(one_more)), "{one_more} should be refused");
    }

    fn depth_of(expr: &Expr) -> usize {
        1 + match expr {
            Expr::Number(_) | Expr::Text(_) | Expr::Boolean(_) | Expr::Reference(_) => 0,
            Expr::Array { items, .. } => items.iter().map(depth_of).max().unwrap_or(0),
            Expr::ArrayIndex { array, index } => depth_of(array).max(depth_of(index)),
            Expr::FunctionCall { args, .. } => args.iter().map(depth_of).max().unwrap_or(0),
            Expr::CallResult { callable, args } => {
                depth_of(callable).max(args.iter().map(depth_of).max().unwrap_or(0))
            },
            Expr::BinaryOp { left, right, .. } => depth_of(left).max(depth_of(right)),
            Expr::UnaryOp { operand, .. } => depth_of(operand),
            Expr::Range { start, end } => depth_of(start).max(depth_of(end)),
        }
    }

    #[test]
    fn parentheses_stop_at_the_limit() {
        at_the_limit(
            |n| format!("{}1{}", "(".repeat(n), ")".repeat(n)),
            MAX_DEPTH - 1,
        );
        // The parentheses add no node: the tree is the number alone
        let expr = parse_formula(&format!(
            "{}1{}",
            "(".repeat(MAX_DEPTH - 1),
            ")".repeat(MAX_DEPTH - 1)
        ))
        .unwrap();
        assert_eq!(expr, Expr::Number(1.0));
    }

    #[test]
    fn function_arguments_stop_at_the_limit() {
        at_the_limit(
            |n| format!("{}1{}", "ABS(".repeat(n), ")".repeat(n)),
            MAX_DEPTH - 1,
        );
    }

    #[test]
    fn a_run_of_plus_signs_stops_at_the_limit() {
        at_the_limit(|n| format!("{}1", "+".repeat(n)), MAX_DEPTH - 1);
        // Each sign gives its level back when its term is done
        let many = format!("SUM(1{})", ", +1".repeat(MAX_DEPTH * 2));
        assert!(parse_formula(&many).is_ok());
    }

    #[test]
    fn a_run_of_minus_signs_stops_at_the_limit() {
        at_the_limit(|n| format!("{}1", "-".repeat(n)), MAX_DEPTH - 1);
    }

    #[test]
    fn a_run_of_percent_signs_stops_at_the_limit() {
        at_the_limit(|n| format!("1{}", "%".repeat(n)), MAX_DEPTH - 1);
    }

    #[test]
    fn a_run_of_powers_stops_at_the_limit() {
        at_the_limit(|n| vec!["2"; n].join("^"), MAX_DEPTH);
    }

    #[test]
    fn a_chain_of_each_operator_stops_at_the_limit() {
        for op in ["+", "*", "&", "="] {
            at_the_limit(|n| vec!["1"; n].join(op), MAX_DEPTH);
        }
    }

    #[test]
    fn a_chain_of_indexes_stops_at_the_limit() {
        at_the_limit(|n| format!("a{}", "[0]".repeat(n)), MAX_DEPTH - 1);
    }

    #[test]
    fn a_chain_of_calls_of_a_result_stops_at_the_limit() {
        at_the_limit(
            |n| format!("LAMBDA(q, q){}", "(1)".repeat(n)),
            MAX_DEPTH - 1,
        );
    }

    #[test]
    fn a_chain_of_ranges_stops_at_the_limit() {
        at_the_limit(|n| vec!["a"; n].join(":"), MAX_DEPTH);
    }

    #[test]
    fn the_error_gives_the_limit_and_what_to_do() {
        let message = parse_formula(&"-".repeat(1_000)).unwrap_err().message;
        assert_eq!(
            message,
            "The formula is nested more than 128 levels deep (parentheses, function \
             arguments and chained operators each count one). Split it into several \
             named values or columns"
        );
    }

    #[test]
    fn a_hundred_thousand_levels_are_refused_not_built() {
        for formula in [
            format!("{}1{}", "(".repeat(100_000), ")".repeat(100_000)),
            format!("{}1{}", "ABS(".repeat(100_000), ")".repeat(100_000)),
            format!("{}1", "-".repeat(100_000)),
            vec!["2"; 100_000].join("^"),
            vec!["1"; 100_000].join("+"),
        ] {
            assert!(refused(&formula));
        }
    }

    /// The depth counted as a formula is read is that of its tree, or one
    /// more, wherever the deepest operand is: at the start of a chain, or to
    /// the right of its operators, one level below the last of them
    #[test]
    fn the_depth_counted_is_the_depth_of_the_tree() {
        let one = "1".to_string();
        let abs = |levels: usize| format!("{}1{}", "ABS(".repeat(levels), ")".repeat(levels));
        let right_of = |links: usize| format!("1{}+{}", "+1".repeat(links), abs(20));
        for formula in [
            one.clone(),
            format!("1{}", "+1".repeat(40)),
            right_of(0),
            right_of(20),
            right_of(60),
            format!("{}{}", abs(20), "+1".repeat(20)),
            (0..30).fold(one.clone(), |inner, _| format!("1+ABS({inner})")),
            (0..15).fold(one, |inner, _| format!("1+1+1+ABS({inner})")),
        ] {
            let mut parser = Parser::new(tokenize(&formula).unwrap());
            let depth = depth_of(&parser.expression().unwrap());
            let counted = parser.deepest;
            assert!(
                (depth..=depth + 1).contains(&counted),
                "{formula}: {counted}, not {depth}"
            );
        }
    }

    #[test]
    fn levels_are_given_back_when_a_rule_is_done() {
        // A thousand siblings, none inside another, however deep the sum of them
        let siblings = vec!["(1)"; 1_000].join(", ");
        assert!(parse_formula(&format!("SUM({siblings})")).is_ok());
        let indexes = vec!["a[0]"; 1_000].join(", ");
        assert!(parse_formula(&format!("SUM({indexes})")).is_ok());
        let powers = vec!["2^3"; 1_000].join(", ");
        assert!(parse_formula(&format!("SUM({powers})")).is_ok());
        let signs = vec!["--1"; 1_000].join(", ");
        assert!(parse_formula(&format!("SUM({signs})")).is_ok());
        let calls = vec!["LAMBDA(q, q)(1)(2)"; 1_000].join(", ");
        assert!(parse_formula(&format!("SUM({calls})")).is_ok());
        let ranges = vec!["a:b:c"; 1_000].join(", ");
        assert!(parse_formula(&format!("SUM({ranges})")).is_ok());
        let sums = vec!["1+2+3"; 1_000].join(", ");
        assert!(parse_formula(&format!("SUM({sums})")).is_ok());
    }

    #[test]
    fn the_tree_stays_under_twice_the_limit() {
        // The worst case: a chain as long as is allowed inside parentheses,
        // as the first operand of another as long as is allowed. The first
        // operand ends at the bottom of the second chain's left side.
        let inner = (1..=MAX_DEPTH)
            .map(|n| vec!["1"; n].join("+"))
            .take_while(|chain| !refused(&format!("({chain})+1")))
            .last()
            .unwrap();
        let outer = (1..=MAX_DEPTH)
            .map(|n| format!("({inner}){}", "+1".repeat(n)))
            .take_while(|formula| !refused(formula))
            .last()
            .unwrap();
        let depth = depth_of(&parse_formula(&outer).unwrap());
        assert!(depth > MAX_DEPTH, "{depth}: the case is not the worst one");
        assert!(depth <= 2 * MAX_DEPTH, "{depth}");
        // A longer chain at each level outwards, the first operand of the
        // next: 1 + 2 + 3 + ... links, 1,275 for 50 levels
        let nested = |levels: usize| {
            (1..=levels).fold("1".to_string(), |inner, links| {
                format!("({inner}){}", "+1".repeat(links))
            })
        };
        assert!(!refused(&nested(20)) && refused(&nested(50)));
        let deepest = (1..50)
            .map(nested)
            .take_while(|f| !refused(f))
            .last()
            .unwrap();
        assert!(depth_of(&parse_formula(&deepest).unwrap()) <= 2 * MAX_DEPTH);
        // An index after it is one level more each, up to the same limit
        let indexed = |n: usize| format!("({deepest}){}", "[0]".repeat(n));
        assert!(!refused(&indexed(0)) && refused(&indexed(MAX_DEPTH - 2)));
        // Side by side, chains are no deeper than one
        let siblings = vec![nested(20); 100].join(", ");
        assert!(!refused(&format!("SUM({siblings})")));
    }

    /// `depth_of` counts the levels of each kind of node, so the limit tests
    /// above count what they mean to.
    #[test]
    fn the_depth_of_each_kind_of_node() {
        for (formula, depth) in [
            ("1", 1),
            ("{1, 2, 3}", 2),
            ("a[0]", 2),
            ("a[b[0]]", 3),
            ("SUM(1, 2)", 2),
            ("LAMBDA(q, q)(1)", 3),
            ("1 + -2", 3),
            ("t.a:t.b", 2),
        ] {
            assert_eq!(
                depth_of(&parse_formula(formula).unwrap()),
                depth,
                "{formula}"
            );
        }
    }

    #[test]
    fn links_with_nothing_inside_stop_at_the_limit() {
        at_the_limit(|n| format!("LAMBDA(q, q){}", "()".repeat(n)), MAX_DEPTH - 1);
        at_the_limit(|n| format!("a{}", "[0]".repeat(n)), MAX_DEPTH - 1);
        at_the_limit(|n| vec!["a"; n + 1].join(":"), MAX_DEPTH - 1);
    }
}
