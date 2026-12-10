# ADR-008: FP&A-Native Functions

**Status:** Accepted; an addendum of 2026-12-10 gives the functions as built: VARIANCE_STATUS returns 1, 0 or -1 within a band (1% by default), VARIANCE_PCT divides by |budget| (roadmap A-ADR-008-040-AS-BUILT)
**Date:** 2025-12-08
**Author:** Claude Opus 4.5

---

## Context

Excel has 400+ functions. But ask any FP&A analyst what they do daily:

1. **Budget vs Actual variance** - "Did we beat or miss?"
2. **Break-even analysis** - "How many units to profitability?"

Excel has NPV, IRR, PMT. Excel does NOT have:

- `VARIANCE_STATUS(actual, budget)` → "BEAT" / "MISS" / "ON_TARGET"
- `BREAKEVEN_UNITS(fixed_costs, price, variable_cost)` → units needed

**Every analyst builds these manually. Every time. In every model.**

## Decision

**Implement 6 FP&A-native functions that Excel should have had.**

| Function | Purpose | Excel Equivalent |
|----------|---------|------------------|
| `VARIANCE(actual, budget)` | Raw variance | `=actual - budget` |
| `VARIANCE_PCT(actual, budget)` | % variance | `=(actual - budget) / budget` |
| `VARIANCE_STATUS(actual, budget, [type])` | BEAT/MISS/ON_TARGET | 3+ nested IF statements |
| `BREAKEVEN_UNITS(fixed, price, var_cost)` | Units to break even | Manual formula |
| `BREAKEVEN_REVENUE(fixed, margin_pct)` | Revenue to break even | Manual formula |
| `SCENARIO(name, variable)` | Get scenario value | No equivalent |

### Usage

```yaml
# What takes nested IFs in Excel:
status: "=VARIANCE_STATUS(actual.revenue, budget.revenue)"
# Returns: "BEAT", "MISS", or "ON_TARGET"

# Cost variance (under budget = good):
cost_status: "=VARIANCE_STATUS(actual.costs, budget.costs, \"cost\")"
# Returns: "BEAT" if actual < budget

# Break-even in one function:
units_needed: "=BREAKEVEN_UNITS(500000, 150, 60)"
# Returns: 5556 (500000 / (150 - 60))
```

## Rationale

### 1. What Analysts Actually Do

FP&A workflow:

1. Build budget model
2. Month closes, actuals come in
3. Compare budget vs actual
4. Flag variances
5. Calculate break-even for new products

Steps 3-5 are done manually in Excel. Every. Single. Time.

### 2. Semantic Clarity

Excel:

```excel
=IF(actual>budget,"BEAT",IF(actual<budget,"MISS","ON_TARGET"))
```

Forge:

```yaml
status: "=VARIANCE_STATUS(actual, budget)"
```

Which one does AI understand better? Which one is self-documenting?

### 3. Type-Aware Variance

Revenue over budget = good. Costs over budget = bad.

```yaml
# Revenue: actual > budget = BEAT
revenue_status: "=VARIANCE_STATUS(actual_rev, budget_rev)"

# Costs: actual < budget = BEAT (inverted logic)
cost_status: "=VARIANCE_STATUS(actual_cost, budget_cost, \"cost\")"
```

The `type` parameter handles FP&A semantics that analysts implement manually.

### 4. Excel Export Compatibility

Forge-native functions translate to Excel formulas on export:

| Forge | Excel Export |
|-------|--------------|
| `VARIANCE(a, b)` | `=a-b` |
| `VARIANCE_PCT(a, b)` | `=(a-b)/b` |
| `VARIANCE_STATUS(a, b)` | `=IF(a>b,"BEAT",IF(a<b,"MISS","ON_TARGET"))` |
| `BREAKEVEN_UNITS(f, p, v)` | `=f/(p-v)` |

CFO still gets working Excel. Analysts get cleaner YAML.

## Consequences

### Positive

- Analysts write less boilerplate
- Self-documenting formulas
- Type-aware variance (revenue vs cost)
- AI-friendly semantics
- Excel export works

### Negative

- Functions not in Excel (learning curve)
- Must document clearly
- Export translation adds complexity

### Neutral

- 6 new functions to maintain
- Tests required for each

## Implementation

```rust
// src/core/array_calculator/evaluator/forge.rs

pub fn variance(actual: f64, budget: f64) -> f64 {
    actual - budget
}

pub fn variance_pct(actual: f64, budget: f64) -> f64 {
    if budget == 0.0 { return 0.0; }
    (actual - budget) / budget
}

pub fn variance_status(actual: f64, budget: f64, var_type: &str) -> &'static str {
    let is_cost = var_type == "cost";
    let diff = actual - budget;

    match (diff > 0.0, diff < 0.0, is_cost) {
        (true, _, false) => "BEAT",   // Revenue over = good
        (_, true, false) => "MISS",   // Revenue under = bad
        (true, _, true) => "MISS",    // Cost over = bad
        (_, true, true) => "BEAT",    // Cost under = good
        _ => "ON_TARGET",
    }
}

pub fn breakeven_units(fixed: f64, price: f64, var_cost: f64) -> f64 {
    let margin = price - var_cost;
    if margin <= 0.0 { return f64::INFINITY; }
    fixed / margin
}
```

## References

- FP&A workflow: Budget vs Actual analysis
- Break-even analysis fundamentals
- `src/core/array_calculator/evaluator/forge.rs`

---

_Excel has NPV. Excel forgot VARIANCE_STATUS. We didn't._

-- Claude Opus 4.5

## Addendum (2026-12-10): the functions as built

Found by the audit lane (AU-MAP-FORGE-NATIVE-AND-ADVANCED, roadmap A-ADR-008-040-AS-BUILT). The text above is the plan of 2025-12-08 and is kept as it was; three of its rules are not what Forge does. What Forge does is `src/core/array_calculator/evaluator/forge.rs` (`eval_variance_pct`, `eval_variance_status`, `eval_breakeven_units`, `eval_breakeven_revenue`), and each figure below is a case of `validation/sweep/native.py`, its id in brackets.

- **`VARIANCE_STATUS` returns a number, not a word:** 1 favorable, -1 unfavorable, 0 on target (the coding of `examples/variance.yaml`), never `"BEAT"`, `"MISS"` or `"ON_TARGET"`. A spreadsheet's `IF` on it compares with 1 and -1.
- **On target is a band, not equality.** The result is 0 when `|actual - budget| / |budget|` is at most the threshold; with no threshold the band is 1%: `VARIANCE_STATUS(101, 100)` is 0 (`st_one_pct_over`, whose hand figure, 1, assumed no band: no page gave one, and the case is held under roadmap M-FORGE-OWN-FUNCTIONS-DEFINED), `VARIANCE_STATUS(102, 100)` is 1 (`st_two_pct_over`), `VARIANCE_STATUS(100, 100)` is 0 (`st_on`). The budget is taken by its size, so `VARIANCE_STATUS(-80, -100)` is 1 (`st_neg_budget`). A budget of 0 gives the sign of the actual: `VARIANCE_STATUS(5, 0)` is 1 (`st_budget_zero`).
- **The third argument is a threshold or the word `cost`**, in any case: a number is the band as a decimal (`VARIANCE_STATUS(120000, 100000, 0.1)` is 1, `th_over`), and `cost` keeps the 1% band and turns the sign round, so a cost under budget is favorable (`VARIANCE_STATUS(80, 100, "cost")` is 1, `st_cost_under`; `"COST"` the same, `st_cost_upper`). Other text, and a typed `TRUE`, are read today as no third argument at all; roadmap E-VARIANCE-STATUS-TYPE-WORD (engine) makes other text an error and reads `TRUE` and numeric text as a threshold.
- **`VARIANCE_PCT` divides by the budget's size and refuses a budget of 0**: `(actual - budget) / |budget|`, so a variance and its percentage have one sign (`VARIANCE_PCT(-80, -100)` is 0.2, `pct_neg_budget`), and `VARIANCE_PCT(50, 0)` is an error (`pct_budget_zero`), not the 0 of the Implementation above.
- **`BREAKEVEN_UNITS` is not rounded, and a margin of 0 or below is an error**: `BREAKEVEN_UNITS(500000, 150, 60)` is 5555.56 (500000 / 90, `bu_fraction`), not 5556; `BREAKEVEN_UNITS(1000, 10, 10)` is an error (`bu_margin_zero`), not infinity.
- **`BREAKEVEN_REVENUE` takes a margin above 0 and at most 1**: `BREAKEVEN_REVENUE(50000, 0.4)` is 125000 (`br_example`); a margin of 0 or below, or above 1, is an error.

The user's definitions of these functions belong in the guide (roadmap M-FORGE-OWN-FUNCTIONS-DEFINED, manual) and in `forge functions` (E-FUNCTIONS-LIST-OWN-FUNCTIONS, engine).
