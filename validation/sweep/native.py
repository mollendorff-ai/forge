"""Forge's own functions (VARIANCE, VARIANCE_PCT, VARIANCE_STATUS,
BREAKEVEN_UNITS, BREAKEVEN_REVENUE, PREV, SCENARIO) and LET and LAMBDA, by
hand, each case with its figure derived from the function's definition
(roadmap AU-MAP-FORGE-NATIVE-AND-ADVANCED).

    FORGE=../../target/release/forge python3 -I native.py

No spreadsheet has Forge's own functions, so their judge is their definition,
written before reading Forge's code or tests:

- forge functions: VARIANCE(actual, budget), VARIANCE_PCT(actual, budget),
  VARIANCE_STATUS(actual, budget), BREAKEVEN_UNITS(fixed, price, variable),
  BREAKEVEN_REVENUE(fixed, margin_pct), PREV(value, first_row_value,
  [rows_back]) "value in the row above (row formulas)", SCENARIO(name)
  "scenario lookup", LET(name1, val1, ..., calc), LAMBDA(param1, ...,
  expression).
- examples/variance.yaml: VARIANCE_STATUS(actual, budget, threshold_or_type)
  "returns 1 = favorable, 0 = on target, -1 = unfavorable", "cost" for a cost
  (under budget is favorable).
- ADR-040: VARIANCE = actual - budget; VARIANCE_PCT = (actual - budget) /
  budget; BREAKEVEN_UNITS = fixed / (price - variable); BREAKEVEN_REVENUE =
  fixed / margin_pct, "margin as decimal"; VARIANCE_STATUS(actual, budget,
  threshold) is 1 above budget * (1 + threshold), -1 below budget * (1 -
  threshold), else 0.
- ADR-008: VARIANCE_STATUS(actual, budget, [type]) is "BEAT", "MISS" or
  "ON_TARGET" (Forge gives 1, -1 and 0, as the example says), "cost" turns
  it round; SCENARIO(name, variable) "get scenario value".
- FEATURES.md (forge export): BREAKEVEN_UNITS is written IF((p - v) <= 0,
  NA(), f / (p - v)), so a margin of zero or below is an error; PREV(value,
  first, n) reads n rows up and gives first in the first n rows.
- Excel's LET and LAMBDA pages for LET and LAMBDA: a LET of an even number of
  arguments, or a name used before it has a value, is an error; a LAMBDA
  called with too few or too many arguments is #VALUE!, one never called
  #CALC!; a name LET binds is what the calculation reads, whatever else has
  that name (LibreOffice 26.2: a cell named x holding LET(x, 2, x * 3) is 6).

Two figures were decided after the first run, each with its reason in the
case: VARIANCE_PCT divides by the budget's size, not by the budget as ADR-040
writes it, so a variance and its percentage have one sign (a loss of 80
against a budgeted loss of 100 is 20 better, +20%), the FP&A convention;
and a contribution margin above 1 is refused by BREAKEVEN_REVENUE (judged,
not filed: it needs a negative variable cost).

Scalar cases go through harness.run, so forge export's workbook is also
recalculated by LibreOffice and Gnumeric: they judge the Excel expression
forge export writes (FEATURES.md) against the same hand figure. Gnumeric 1.12
has no LET, and LibreOffice 26.2 gives #NAME? for a LET inside a LET, so
neither judges those. SCENARIO is written as its value, so only Forge is
judged. PREV cases are table columns, compared with Forge's printed columns
and with Gnumeric's recalculation of the exported sheet. Cases Forge refuses
as a whole model run alone. An error on any side is -999999 (harness.py); E
stands for it in a figure.

A difference already filed is held by its roadmap item (HELD) and counted
apart; the script prints each case where Forge, or an engine on forge
export's workbook, differs from the hand figure, with its item.
"""
import csv, os, re, shutil, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import ERR, FORGE, run, same, to_num

E = ERR

# A group of values the cases read, beside the cases' group t
EXTRA = """v:
  base: {value: 10}
  budget: {value: 100}
  zero: {value: 0}
"""

# (id, Forge's formula, the hand figure, its derivation)
CASES = [
    # ── VARIANCE = actual - budget ───────────────────────────────────────────
    ("var_over", "=VARIANCE(120000, 100000)", 20000, "ADR-040's example"),
    ("var_under", "=VARIANCE(95000, 100000)", -5000, "ADR-040's example"),
    ("var_zero", "=VARIANCE(0, 0)", 0, "0 - 0"),
    ("var_negative", "=VARIANCE(-5, -10)", 5, "-5 - -10"),
    ("var_fraction", "=VARIANCE(0.3, 0.1)", 0.19999999999999998, "0.3 - 0.1 in doubles"),
    ("var_refs", "=VARIANCE(v.base, v.budget)", -90, "10 - 100"),
    ("var_bool", "=VARIANCE(TRUE, 0)", 1, "TRUE - 0 is 1 in Excel's arithmetic, as the exported a - b"),
    ("var_numtext", "=VARIANCE(\"5\", 3)", 2, "\"5\" - 3 is 2 in Excel's arithmetic, as the exported a - b"),
    ("var_text", "=VARIANCE(\"x\", 3)", E, "\"x\" - 3 is #VALUE!"),
    ("var_one_arg", "=VARIANCE(5)", E, "two arguments are required"),
    ("var_three_args", "=VARIANCE(5, 3, 1)", E, "two arguments"),
    ("var_error", "=VARIANCE(1/0, 3)", E, "an error passes through"),
    # ── VARIANCE_PCT = (actual - budget) / |budget| ──────────────────────────
    ("pct_over", "=VARIANCE_PCT(120000, 100000)", 0.2, "ADR-040's example"),
    ("pct_under", "=VARIANCE_PCT(95000, 100000)", -0.05, "ADR-040's example"),
    ("pct_on", "=VARIANCE_PCT(100, 100)", 0, "0 / 100"),
    ("pct_actual_zero", "=VARIANCE_PCT(0, 100)", -1, "-100 / 100"),
    ("pct_budget_zero", "=VARIANCE_PCT(50, 0)", E, "50 / 0 is #DIV/0!"),
    ("pct_both_zero", "=VARIANCE_PCT(0, 0)", E, "0 / 0 is #DIV/0!"),
    ("pct_budget_zero_ref", "=VARIANCE_PCT(v.base, v.zero)", E, "10 / 0 is #DIV/0!"),
    ("pct_neg_budget", "=VARIANCE_PCT(-80, -100)", 0.2, "20 / |-100|: 20 better than a budgeted loss of 100 is +20%, the variance's sign (ADR-040's / budget gives -0.2)"),
    ("pct_opposite_sides", "=VARIANCE_PCT(50, -100)", 1.5, "150 / |-100|"),
    ("pct_double", "=VARIANCE_PCT(200, 100)", 1, "100 / 100"),
    ("pct_text", "=VARIANCE_PCT(\"x\", 100)", E, "#VALUE!"),
    # ── VARIANCE_STATUS: 1 favorable, -1 unfavorable, 0 on target ────────────
    ("st_beat", "=VARIANCE_STATUS(120, 100)", 1, "examples/variance.yaml: over budget is favorable"),
    ("st_miss", "=VARIANCE_STATUS(80, 100)", -1, "under budget is unfavorable"),
    ("st_on", "=VARIANCE_STATUS(100, 100)", 0, "on budget"),
    ("st_cost_under", "=VARIANCE_STATUS(80, 100, \"cost\")", 1, "a cost under budget is favorable"),
    ("st_cost_over", "=VARIANCE_STATUS(120, 100, \"cost\")", -1, "a cost over budget is unfavorable"),
    ("st_cost_on", "=VARIANCE_STATUS(100, 100, \"cost\")", 0, "on budget"),
    ("st_cost_upper", "=VARIANCE_STATUS(80, 100, \"COST\")", 1, "Excel compares text without case"),
    ("st_neg_budget", "=VARIANCE_STATUS(-80, -100)", 1, "-80 is over a budget of -100"),
    ("st_half_pct_over", "=VARIANCE_STATUS(100.5, 100)", 1, "100.5 is over 100: no document gives a band"),
    ("st_one_pct_over", "=VARIANCE_STATUS(101, 100)", 1, "101 is over 100"),
    ("st_half_pct_under", "=VARIANCE_STATUS(99.5, 100)", -1, "99.5 is under 100"),
    ("st_cost_half_pct_over", "=VARIANCE_STATUS(100.5, 100, \"cost\")", -1, "a cost of 100.5 is over 100"),
    ("st_two_pct_over", "=VARIANCE_STATUS(102, 100)", 1, "102 is over 100"),
    ("st_budget_zero", "=VARIANCE_STATUS(5, 0)", 1, "5 is over 0"),
    ("st_budget_zero_under", "=VARIANCE_STATUS(-5, 0)", -1, "-5 is under 0"),
    ("st_fraction_equal", "=VARIANCE_STATUS(0.1 + 0.2, 0.3)", 0, "Excel's > and < call 0.30000000000000004 and 0.3 equal (15 digits)"),
    ("st_one_arg", "=VARIANCE_STATUS(5)", E, "two arguments at least"),
    ("st_four_args", "=VARIANCE_STATUS(80, 100, 0.1, \"cost\")", E, "three arguments at most"),
    ("st_text", "=VARIANCE_STATUS(\"x\", 100)", E, "#VALUE!"),
    ("st_type_costs", "=VARIANCE_STATUS(80, 100, \"costs\")", E, "the type is \"cost\" or none; any other text in Excel's arithmetic is #VALUE!"),
    ("st_type_expense", "=VARIANCE_STATUS(80, 100, \"expense\")", E, "the same"),
    ("st_type_empty", "=VARIANCE_STATUS(80, 100, \"\")", E, "the same"),
    ("st_type_numtext", "=VARIANCE_STATUS(80, 100, \"0.5\")", 0, "\"0.5\" typed is 0.5 in Excel's arithmetic: 80 is within 50% of 100"),
    ("st_type_true", "=VARIANCE_STATUS(80, 100, TRUE)", 0, "TRUE typed is 1: 80 is within 100% of 100"),
    # ── VARIANCE_STATUS with a threshold (ADR-040) ───────────────────────────
    ("th_over", "=VARIANCE_STATUS(120000, 100000, 0.1)", 1, "ADR-040's example"),
    ("th_under", "=VARIANCE_STATUS(85000, 100000, 0.1)", -1, "ADR-040's example"),
    ("th_within", "=VARIANCE_STATUS(105000, 100000, 0.1)", 0, "ADR-040's example"),
    ("th_at_upper", "=VARIANCE_STATUS(110, 100, 0.1)", 0, "110 is not above 100 * 1.1 = 110: within"),
    ("th_at_lower", "=VARIANCE_STATUS(90, 100, 0.1)", 0, "90 is not below 100 * 0.9 = 90: within"),
    ("th_past_upper", "=VARIANCE_STATUS(111, 100, 0.1)", 1, "111 > 110"),
    ("th_past_lower", "=VARIANCE_STATUS(89, 100, 0.1)", -1, "89 < 90"),
    ("th_zero_threshold_on", "=VARIANCE_STATUS(100, 100, 0)", 0, "neither above nor below"),
    ("th_zero_threshold_up", "=VARIANCE_STATUS(100.5, 100, 0)", 1, "above 100"),
    ("th_neg_budget_within", "=VARIANCE_STATUS(-105, -100, 0.1)", 0, "5 off a budget of 100 in size is within 10%; ADR-040's formula as written gives 1 (-105 > -110)"),
    ("th_neg_budget_far", "=VARIANCE_STATUS(-150, -100, 0.1)", -1, "50 worse than a budget of -100: unfavorable"),
    # ── BREAKEVEN_UNITS = fixed / (price - variable), error when the margin <= 0
    ("bu_example", "=BREAKEVEN_UNITS(50000, 100, 60)", 1250, "ADR-040's example"),
    ("bu_fraction", "=BREAKEVEN_UNITS(500000, 150, 60)", 5555.555555555556, "500000 / 90 (ADR-008 says 5556, rounded up)"),
    ("bu_fixed_zero", "=BREAKEVEN_UNITS(0, 10, 5)", 0, "0 / 5"),
    ("bu_margin_zero", "=BREAKEVEN_UNITS(1000, 10, 10)", E, "margin 0: IF((p - v) <= 0, NA(), ...)"),
    ("bu_margin_negative", "=BREAKEVEN_UNITS(1000, 5, 10)", E, "margin -5: #N/A"),
    ("bu_margin_tiny", "=BREAKEVEN_UNITS(1, 1, 0.999)", 1000.0000000000009, "1 / (1 - 0.999) in doubles"),
    ("bu_fixed_negative", "=BREAKEVEN_UNITS(-1000, 10, 5)", -200, "-1000 / 5 by the formula"),
    ("bu_variable_zero", "=BREAKEVEN_UNITS(1000, 3, 0)", 333.3333333333333, "1000 / 3"),
    ("bu_variable_negative", "=BREAKEVEN_UNITS(1000, 4, -1)", 200, "1000 / 5 by the formula"),
    ("bu_two_args", "=BREAKEVEN_UNITS(1000, 3)", E, "three arguments"),
    ("bu_text", "=BREAKEVEN_UNITS(1000, \"x\", 1)", E, "#VALUE!"),
    # ── BREAKEVEN_REVENUE = fixed / margin_pct ───────────────────────────────
    ("br_example", "=BREAKEVEN_REVENUE(50000, 0.4)", 125000, "ADR-040's example"),
    ("br_whole_margin", "=BREAKEVEN_REVENUE(50000, 1)", 50000, "50000 / 1"),
    ("br_fixed_zero", "=BREAKEVEN_REVENUE(0, 0.4)", 0, "0 / 0.4"),
    ("br_margin_zero", "=BREAKEVEN_REVENUE(50000, 0)", E, "50000 / 0, no break-even"),
    ("br_margin_negative", "=BREAKEVEN_REVENUE(50000, -0.2)", E, "a negative margin has no break-even (as BREAKEVEN_UNITS' margin <= 0); the formula alone gives -250000"),
    ("br_margin_over_one", "=BREAKEVEN_REVENUE(50000, 1.25)", 40000, "50000 / 1.25 by the formula"),
    ("br_percent_typed", "=BREAKEVEN_REVENUE(50000, 40%)", 125000, "40% is 0.4"),
    ("br_one_arg", "=BREAKEVEN_REVENUE(50000)", E, "two arguments"),
    # ── LET (Excel's LET page) ───────────────────────────────────────────────
    ("rate", "=0.05", 0.05, "a scalar a LET below hides"),
    ("let_one", "=LET(x, 2, x * 3)", 6, "2 * 3"),
    ("let_two", "=LET(x, 2, y, x + 1, x * y)", 6, "2 * 3, y reads x"),
    ("let_shadow", "=LET(rate, 0.1, rate * 100)", 10, "the LET name hides t.rate"),
    ("let_scalar", "=LET(x, v.base, x + 1)", 11, "10 + 1"),
    ("let_nested_shadow", "=LET(x, 1, LET(x, 2, x) + x)", 3, "inner x is 2, outer 1"),
    ("let_array", "=LET(a, {1, 2, 3}, SUM(a))", 6, "1 + 2 + 3"),
    ("let_even_args", "=LET(x, 2, y, 3)", E, "no calculation: an error"),
    ("let_forward", "=LET(x, y + 1, y, 2, x)", E, "y used before it has a value: #NAME?"),
    ("let_used_twice", "=LET(x, 3, x * x + x)", 12, "9 + 3"),
    ("let_text", "=LET(s, \"ab\", LEN(s) + 1)", 3, "LEN(\"ab\") + 1"),
    # ── LAMBDA (Excel's LAMBDA page) ─────────────────────────────────────────
    ("lam_one", "=LAMBDA(x, x * 2)(3)", 6, "3 * 2"),
    ("lam_two", "=LAMBDA(p, r, p * (1 + r))(1000, 0.05)", 1050, "FEATURES.md's example"),
    ("lam_too_few", "=LAMBDA(x, y, x + y)(1)", E, "#VALUE!"),
    ("lam_too_many", "=LAMBDA(x, x)(1, 2)", E, "#VALUE!"),
    ("lam_in_let", "=LET(f, LAMBDA(x, x + 1), f(2))", 3, "2 + 1"),
    ("lam_shadow", "=LAMBDA(rate, rate * 10)(2)", 20, "the parameter hides t.rate"),
    ("lam_reads_scalar", "=LAMBDA(x, x + v.base)(1)", 11, "1 + 10"),
    ("lam_array", "=LAMBDA(a, SUM(a))({4, 5})", 9, "4 + 5"),
]
NO_GNUMERIC = {c[0] for c in CASES if c[0].startswith(("let_", "lam_"))}  # Gnumeric 1.12 has no LET
NO_LIBREOFFICE = {"let_nested_shadow"}  # LibreOffice 26.2: #NAME? for any LET inside a LET

# ── SCENARIO: a model of its own with a scenarios: section ─────────────────
SC_EXTRA = """v:
  base: {value: 10}
  double: {formula: "=v.base * 2"}
  other: {value: 7}
scenarios:
  high:
    probability: 0.5
    scalars:
      v.base: 30
  low:
    probability: 0.5
    scalars:
      v.base: 1
"""
SC_CASES = [
    ("sc_high", "=SCENARIO(\"high\", \"v.base\")", 30, "ADR-008: the scenario's value of the scalar"),
    ("sc_low", "=SCENARIO(\"low\", \"v.base\")", 1, "the same"),
    ("sc_not_set", "=SCENARIO(\"high\", \"v.other\")", 7, "the scenario leaves v.other as the model has it"),
    ("sc_formula", "=SCENARIO(\"high\", \"v.double\")", 60, "v.double under high is 30 * 2"),
    ("sc_unknown_scenario", "=SCENARIO(\"nowhere\", \"v.base\")", E, "no such scenario"),
    ("sc_unknown_name", "=SCENARIO(\"high\", \"v.nothing\")", E, "no such scalar"),
    ("sc_one_arg", "=SCENARIO(\"high\")", E, "ADR-008's SCENARIO(name, variable); forge functions shows SCENARIO(name)"),
    ("sc_arith", "=SCENARIO(\"high\", \"v.base\") - SCENARIO(\"low\", \"v.base\")", 29, "30 - 1"),
]

# ── Cases Forge refuses as a whole model, each run alone ──────────────────
# (id, the model after _forge_version, the value to read, the hand figure,
# its derivation); a figure of E is an error or a refusal
ALONE = [
    ("let_own_name", "t:\n  x: {formula: \"=LET(x, 2, x * 3)\"}\n", "t.x", 6,
     "the LET's x is 2 and the formula reads nothing else (LibreOffice 26.2: a cell named x holding LET(x, 2, x * 3) is 6)"),
    ("lam_own_name", "t:\n  x: {formula: \"=LAMBDA(x, x * 3)(2)\"}\n", "t.x", 6, "the parameter x is 2"),
    ("lam_own_name_column", "d:\n  a: [1, 2]\n  x: \"=LAMBDA(x, x * 3)(a)\"\n", "x", [3, 6], "the parameter x is a of the row"),
    ("lam_uncalled", "t:\n  r: {formula: \"=LAMBDA(n, n + 1)\"}\n", "t.r", E, "#CALC!"),
    ("lam_uncalled_iferror", "t:\n  r: {formula: \"=IFERROR(LAMBDA(n, n + 1), 9)\"}\n", "t.r", 9, "IFERROR of #CALC! is 9"),
    ("prev_in_scalar", "d:\n  a: [1, 2]\nt:\n  r: {formula: \"=PREV(d.a, 0)\"}\n", "t.r", E, "a row formula's function in a scalar"),
    ("prev_one_arg", "d:\n  a: [1, 2]\n  bad: \"=PREV(a)\"\n", "bad", E, "first_row_value is not optional in forge functions"),
    ("prev_back_zero", "d:\n  a: [1, 2]\n  bad: \"=PREV(a, 0, 0)\"\n", "bad", E, "0 rows back is the row itself, not a row above"),
    ("prev_back_negative", "d:\n  a: [1, 2]\n  bad: \"=PREV(a, 0, -1)\"\n", "bad", E, "a row below is not a row above"),
]

# ── PREV: table columns (FEATURES.md) ──────────────────────────────────────
PREV_MODEL = """_forge_version: "5.4.0"
d:
  a: [10, 20, 30, 40, 50]
  s: ["p", "q", "r", "s", "t"]
  first: "=PREV(a, 0)"
  default_expr: "=PREV(a, a * 100)"
  back2: "=PREV(a, -1, 2)"
  back_all: "=PREV(a, -1, 5)"
  back_past: "=PREV(a, -1, 9)"
  growth: "=PREV(growth * 1.1, 100)"
  running: "=PREV(running, 0) + a"
  change: "=a / PREV(a, a) - 1"
  expr: "=PREV(a * 2, 7)"
  text: "=IF(PREV(s, \\"-\\") = \\"q\\", 1, 0)"
  back1: "=PREV(a, 0, 1)"
"""
PREV_EXPECTED = {
    "first": ([0, 10, 20, 30, 40], "a in the row above, 0 in the first"),
    "default_expr": ([1000, 10, 20, 30, 40], "first is a * 100 of the first row, 1000"),
    "back2": ([-1, -1, 10, 20, 30], "two rows up, -1 in the first two"),
    "back_all": ([-1, -1, -1, -1, -1], "five rows up of five rows: first everywhere"),
    "back_past": ([-1, -1, -1, -1, -1], "nine rows up: first everywhere"),
    "growth": ([100, 110, 121, 133.1, 146.41], "100, then 1.1 times the row above"),
    "running": ([10, 30, 60, 100, 150], "a running total"),
    "change": ([0, 1, 0.5, 1 / 3, 0.25], "a / a above - 1, 0 in the first"),
    "expr": ([7, 20, 40, 60, 80], "a * 2 of the row above"),
    "text": ([0, 0, 1, 0, 0], "s above is q in the third row only"),
    "back1": ([0, 10, 20, 30, 40], "rows_back 1 is the row above"),
}

# A difference already filed, by its roadmap item (lane: id)
HELD = {
    **{c: "manual: M-FORGE-OWN-FUNCTIONS-DEFINED (a 1% band no page gives)" for c in
       ("st_half_pct_over", "st_one_pct_over", "st_half_pct_under", "st_cost_half_pct_over")},
    **{c: "engine: E-VARIANCE-STATUS-TYPE-WORD" for c in
       ("st_type_costs", "st_type_expense", "st_type_empty", "st_type_numtext", "st_type_true")},
    "lam_in_let": "features: F-LET-LAMBDA-CALLED-BY-NAME",
    "sc_not_set": "features: F-SCENARIO-OF-ANY-SCALAR",
    "sc_formula": "features: F-SCENARIO-OF-ANY-SCALAR",
    "let_own_name": "engine: E-LET-NAME-TAKEN-FOR-A-SCALAR",
    "lam_own_name": "engine: E-LET-NAME-TAKEN-FOR-A-SCALAR",
    "lam_own_name_column": "engine: E-LET-NAME-TAKEN-FOR-A-SCALAR",
}
# Differences judged and not filed, with the reason
JUDGED = {
    "br_margin_over_one": "a margin above 1 needs a negative variable cost; refused with its reason ('between 0 and 1')",
    "lam_uncalled_iferror": "Forge refuses a formula whose value is a function ('result is not a number'), as it refuses the bare LAMBDA; Excel would give #CALC! to IFERROR",
}


class Tally:
    def __init__(self): self.agree, self.held, self.judged, self.new = 0, 0, 0, 0

    def case(self, cid, sides, want, what):
        off = [(who, x) for who, x in sides if not same_any(x, want)]
        if not off:
            self.agree += 1
            return
        note = "NEW"
        if cid in HELD: self.held += 1; note = "held by " + HELD[cid]
        elif cid in JUDGED: self.judged += 1; note = "judged: " + JUDGED[cid]
        else: self.new += 1
        print(f"  {cid}: {what}; hand {want}; " + ", ".join(f"{who} {x}" for who, x in off) + f"  [{note}]")


def same_any(got, want):
    if isinstance(want, list):
        return isinstance(got, list) and len(got) == len(want) and all(same(a, b) for a, b in zip(got, want))
    return same(got, want)


def scalars(t):
    res = run("native", [(c[0], c[1]) for c in CASES], "work", EXTRA)
    want = {c[0]: c for c in CASES}
    for n, f, lo, gn in res:
        _, formula, w, why = want[n]
        sides = [("Forge", f)]
        if n not in NO_LIBREOFFICE: sides.append(("LibreOffice", lo))
        if n not in NO_GNUMERIC: sides.append(("Gnumeric", gn))
        t.case(n, sides, w, f"{formula} ({why})")
    return len(res)


def scenarios(t):
    res = run("native_sc", [(c[0], c[1]) for c in SC_CASES], "work", SC_EXTRA)
    want = {c[0]: c for c in SC_CASES}
    for n, f, _lo, _gn in res:
        _, formula, w, why = want[n]
        t.case(n, [("Forge", f)], w, f"{formula} ({why})")
    return len(res)


def calculate(path):
    out = subprocess.run([FORGE, "calculate", path, "--dry-run"], capture_output=True, text=True)
    vals = {}
    for line in out.stdout.splitlines():
        m = re.match(r"\s+([\w.]+) = (.*)$", line)
        if not m: continue
        v = m.group(2)
        vals[m.group(1)] = [to_num(x) for x in v[1:-1].split(", ")] if v.startswith("[") else to_num(v)
    return out, vals


def alone(t):
    for cid, model, name, w, why in ALONE:
        p = os.path.join("work", f"native_{cid}.yaml")
        open(p, "w").write('_forge_version: "5.4.0"\n' + model)
        out, vals = calculate(p)
        got = E if out.returncode else vals.get(name)
        what = model.strip().splitlines()[-1].strip()
        if out.returncode:
            what += " -- " + (out.stderr.strip() or out.stdout.strip()).splitlines()[-1]
        t.case(cid, [("Forge", got)], w, f"{what} ({why})")
    return len(ALONE)


def prev(t):
    y = os.path.join("work", "native_prev.yaml")
    open(y, "w").write(PREV_MODEL)
    out, cols = calculate(y)
    if not cols:
        print(out.stdout[-2000:], out.stderr[-2000:]); raise SystemExit("forge failed")
    x = os.path.join("work", "native_prev.xlsx")
    r = subprocess.run([FORGE, "export", y, x], capture_output=True, text=True)
    if r.returncode: print(r.stdout, r.stderr); raise SystemExit("export failed")
    gn_dir = os.path.join("work", "gn_native_prev"); shutil.rmtree(gn_dir, ignore_errors=True); os.makedirs(gn_dir)
    subprocess.run(["ssconvert", "-S", "--recalc", x, os.path.join(gn_dir, "%s.csv")], capture_output=True)
    sheet = []
    for f in sorted(os.listdir(gn_dir)):
        rows = list(csv.reader(open(os.path.join(gn_dir, f))))
        if rows and "first" in rows[0]: sheet = rows
    gn = {h: [to_num(r[i]) for r in sheet[1:]] for i, h in enumerate(sheet[0])} if sheet else {}
    for name, (w, why) in PREV_EXPECTED.items():
        t.case(name, [("Forge", cols.get(name)), ("Gnumeric", gn.get(name))], w, f"PREV column {name} ({why})")
    return len(PREV_EXPECTED)


if __name__ == "__main__":
    os.chdir(os.path.dirname(os.path.abspath(__file__)))
    os.makedirs("work", exist_ok=True)
    t = Tally()
    n = scalars(t) + scenarios(t) + alone(t) + prev(t)
    print(f"\n== {n} cases: {t.agree} agree with the hand figure on every side judged; "
          f"{t.held} held by a filed item, {t.judged} judged and not filed, {t.new} new")
    # --fail: exit 1 when a difference of Forge's is held by no item
    sys.exit(1 if t.new and "--fail" in sys.argv[1:] else 0)
