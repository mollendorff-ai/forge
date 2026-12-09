"""forge scenarios, forge variance and forge break-even, each case with its
figure worked by hand or by R (roadmap AU-MAP-SCENARIOS-VARIANCE-BREAKEVEN);
forge goal-seek, simulate --seek, compare, insights and audit
(AU-MAP-SEEK-COMPARE-INSIGHTS-AUDIT), the same way, each section's rule
written above its cases.

    FORGE=../../target/release/forge python3 -I analyses.py

The cases were written from each command's --help and docs/FEATURES.md alone,
before reading the code: no spreadsheet has these commands, so their judge is
what Forge says they do, worked out on models small enough to solve on paper.
Each case runs through the command line (the -o YAML report, or the printed
root) and through the MCP tool of the same name (forge mcp over stdio).

scenarios: the expected value of an output is the probability-weighted mean
of its value in each scenario (not the output of the mean inputs), ranges are
its lowest and highest, P(>0) the total probability of the scenarios where it
is above zero; a scenario without a probability is left out and named; the
probabilities must lie in [0, 1] and sum to 1; --scenario shows one but the
expected values still cover all; --plan puts each MC.* input at its value:, or
else its distribution's likeliest value (the midpoint of a uniform, as MCP.md
says), and a scenario's own number wins; without --plan an uncertain model is
refused unless the scenario sets every uncertain input.

variance: variance = actual - budget, its percentage of the size of the budget
(so it has the variance's sign), n/m when the budget is 0 or the two lie on
opposite sides of 0, always an alert when it changed; which way is better by
better:, then the group, then a word of the last segment, then the group's
default, else no direction; an alert is a percentage at least the threshold; a
scalar missing or empty in one file is under not_compared.

break-even: the input at which the output is 0, by the closed form or R's
uniroot (tol 1e-12), judged to a relative 1e-6. Where the output never equals
0 in the range (a step that jumps over it), no number is an answer.

Prints each case where Forge does not give the figure written here, with the
roadmap item that holds it, or NEW.
"""
import json, math, os, re, shutil, subprocess, sys, tempfile
import yaml

FORGE = os.path.abspath(os.environ["FORGE"]) if "FORGE" in os.environ else "forge"
REFUSED = "refused"   # the command exits non-zero, the tool answers isError
NONE = "no root"      # the command refuses (exit 1), the tool says converged: false or refuses
FOUND_OFF = "said found, not within tolerance"  # exit 0 with an Error: line: no answer, and not said so

V = '_forge_version: "5.6.0"\n'

# ── scenarios ─────────────────────────────────────────────────────────────────
# s1: profit = units * (price - unit_cost) - fixed; margin = profit / (units * price).
# base units 1000: profit 1000, margin 0.1. bull units 1500, price 11: 1500 * 5 - 3000
# = 4500, margin 4500 / 16500 = 0.272727. bear units 500: -1000, margin -0.2.
# E[profit] = 0.5 * 1000 + 0.3 * 4500 + 0.2 * -1000 = 1650 (R: weighted.mean).
# E[margin] = 0.05 + 0.3 * 3 / 11 - 0.04 = 0.0918181818181818, not 1650 / (1050 * 10.3).
MODEL = V + """assumptions:
  units: {units}
  price: {price}
  unit_cost: {unit_cost}
  fixed: 3000
result:
  profit:
    formula: "=assumptions.units * (assumptions.price - assumptions.unit_cost) - assumptions.fixed"
  margin:
    formula: "=result.profit / (assumptions.units * assumptions.price)"
scenarios:
{scenarios}"""
CERTAIN = dict(units=1000, price=10, unit_cost=6)
S1 = """  base: {probability: 0.5, scalars: {units: 1000}}
  bull: {probability: 0.3, scalars: {units: 1500, price: 11}}
  bear: {probability: 0.2, scalars: {units: 500}}
  choice: {description: "a choice", scalars: {units: 2000}}
"""
FILES = {
    "s1.yaml": MODEL.format(scenarios=S1, **CERTAIN),
    # bear at 750 units: profit 750 * 4 - 3000 = 0, not above zero, so P(>0) = 0.8.
    # E[profit] = 500 + 1350 + 0 = 1850.
    "s_zero.yaml": MODEL.format(scenarios=S1.replace("units: 500", "units: 750"), **CERTAIN),
    "s_sum_low.yaml": MODEL.format(scenarios=S1.replace("0.2,", "0.1,"), **CERTAIN),          # 0.9
    "s_negative.yaml": MODEL.format(scenarios=S1.replace("0.5,", "0.6,").replace("0.2,", "-0.1,")
                                    .replace("0.3,", "0.5,"), **CERTAIN),                     # 0.6 0.5 -0.1
    "s_above_one.yaml": MODEL.format(scenarios="  a: {probability: 1.2, scalars: {units: 1000}}\n"
                                     "  b: {probability: -0.2, scalars: {units: 500}}\n", **CERTAIN),
    # One scenario at probability 1: its own figures. units 1200: 1200 * 4 - 3000 = 1800.
    "s_one.yaml": MODEL.format(scenarios="  only: {probability: 1, scalars: {units: 1200}}\n", **CERTAIN),
    # A scenario at probability 0 weighs nothing: E[profit] = 0.5 * 1000 + 0.5 * 4500 = 2750.
    "s_zero_p.yaml": MODEL.format(scenarios="  base: {probability: 0.5, scalars: {units: 1000}}\n"
                                  "  bull: {probability: 0.5, scalars: {units: 1500, price: 11}}\n"
                                  "  never: {probability: 0, scalars: {units: 1}}\n", **CERTAIN),
    # The scenarios of s1 on uncertain inputs. --plan: units at its mode 1000 (Triangular),
    # price at 10 (PERT's mode), unit_cost at 6 (Normal's mode): the figures of s1.
    "s_plan.yaml": MODEL.format(scenarios=S1, units='{formula: "=MC.Triangular(500, 1000, 2500)"}',
                                price='{formula: "=MC.PERT(8, 10, 15)"}', unit_cost='{formula: "=MC.Normal(6, 1)"}'),
    # Only units uncertain, and every weighed scenario sets it: no --plan needed. The
    # choice sets it too. Figures of s1.
    "s_all_set.yaml": MODEL.format(scenarios=S1, units='{formula: "=MC.Triangular(500, 1000, 2500)"}',
                                   price=10, unit_cost=6),
    # units' value: is its plan figure, before the distribution's mode: 1200 * 4 - 3000 = 1800.
    "s_value_wins.yaml": MODEL.format(scenarios="  only: {probability: 1}\n",
                                      units='{value: 1200, formula: "=MC.Triangular(500, 1000, 2500)"}',
                                      price=10, unit_cost=6),
    # Each distribution's likeliest value, read through a formula that copies it.
    # Lognormal(mean 100, sd 50): s2 = ln(1 + 0.25), mu = ln(100) - s2 / 2, mode exp(mu - s2)
    # = 71.5541752799933 (R). Discrete({0, 0.3}, {0.9, 0.1}): 0, nine times in ten.
    # Uniform(2, 4): 3, the midpoint (MCP.md's make_certain).
    "s_modes.yaml": V + """d:
  ln: {formula: "=MC.Lognormal(100, 50)"}
  di: {formula: "=MC.Discrete({0, 0.3}, {0.9, 0.1})"}
  un: {formula: "=MC.Uniform(2, 4)"}
out:
  ln_plan: {formula: "=d.ln * 1"}
  di_plan: {formula: "=d.di * 1"}
  un_plan: {formula: "=d.un * 1"}
scenarios:
  only: {probability: 1}
""",
    # A scenario's scalar reaches a table column. v = q * price over q = 1, 2, 3: total 6 * price.
    # E[total] = 0.25 * 60 + 0.75 * 120 = 105.
    "s_table.yaml": V + """assumptions:
  price: 10
t:
  q: [1, 2, 3]
  v: "=q * assumptions.price"
result:
  total: {formula: "=SUM(t.v)"}
scenarios:
  low: {probability: 0.25, scalars: {price: 10}}
  high: {probability: 0.75, scalars: {price: 20}}
""",
    # A scenario sets an included scalar. base: 1000 * (10 - 6) - 3000 = 1000; dear: unit
    # cost 7, 1000 * 3 - 3000 = 0. E = 500; P(>0) = 0.5 (dear is 0, not above).
    "costs.yaml": V + "c:\n  unit_cost: 6\n",
    "s_include.yaml": V + """_includes:
  - file: costs.yaml
    as: costs
a:
  units: 1000
  price: 10
  fixed: 3000
r:
  profit: {formula: "=a.units * (a.price - @costs.c.unit_cost) - a.fixed"}
scenarios:
  base: {probability: 0.5}
  dear: {probability: 0.5, scalars: {"@costs.c.unit_cost": 7}}
""",
}

EV, PP, RG = "expected_values", "probability_positive", "ranges"
SCENARIOS = [
    # (case, file, --scenario, --plan, path in the answer, figure)
    ("s1_e_profit", "s1.yaml", None, False, (EV, "result.profit"), 1650),
    ("s1_e_margin", "s1.yaml", None, False, (EV, "result.margin"), 0.0918181818181818),
    ("s1_e_units", "s1.yaml", None, False, (EV, "assumptions.units"), 1050),
    ("s1_e_price", "s1.yaml", None, False, (EV, "assumptions.price"), 10.3),
    ("s1_low", "s1.yaml", None, False, (RG, "result.profit", 0), -1000),
    ("s1_high", "s1.yaml", None, False, (RG, "result.profit", 1), 4500),
    ("s1_margin_high", "s1.yaml", None, False, (RG, "result.margin", 1), 3 / 11),
    ("s1_p_positive", "s1.yaml", None, False, (PP, "result.profit"), 0.8),
    ("s1_unweighted", "s1.yaml", None, False, ("unweighted",), ["choice"]),
    ("s1_bull_only_e", "s1.yaml", "bull", False, (EV, "result.profit"), 1650),
    ("s_zero_p_positive", "s_zero.yaml", None, False, (PP, "result.profit"), 0.8),
    ("s_zero_e", "s_zero.yaml", None, False, (EV, "result.profit"), 1850),
    ("s_zero_low", "s_zero.yaml", None, False, (RG, "result.profit", 0), 0),
    ("s_sum_low", "s_sum_low.yaml", None, False, (EV, "result.profit"), REFUSED),
    ("s_negative", "s_negative.yaml", None, False, (EV, "result.profit"), REFUSED),
    ("s_above_one", "s_above_one.yaml", None, False, (EV, "result.profit"), REFUSED),
    ("s_one", "s_one.yaml", None, False, (EV, "result.profit"), 1800),
    ("s_zero_p_e", "s_zero_p.yaml", None, False, (EV, "result.profit"), 2750),
    ("s_plan_refused", "s_plan.yaml", None, False, (EV, "result.profit"), REFUSED),
    ("s_plan_e", "s_plan.yaml", None, True, (EV, "result.profit"), 1650),
    ("s_plan_margin", "s_plan.yaml", None, True, (EV, "result.margin"), 0.0918181818181818),
    ("s_all_set_e", "s_all_set.yaml", None, False, (EV, "result.profit"), 1650),
    ("s_value_wins", "s_value_wins.yaml", None, True, (EV, "result.profit"), 1800),
    ("s_mode_lognormal", "s_modes.yaml", None, True, (EV, "out.ln_plan"), 71.5541752799933),
    ("s_mode_discrete", "s_modes.yaml", None, True, (EV, "out.di_plan"), 0),
    ("s_mode_uniform", "s_modes.yaml", None, True, (EV, "out.un_plan"), 3),
    ("s_table_e", "s_table.yaml", None, False, (EV, "result.total"), 105),
    ("s_include_e", "s_include.yaml", None, False, (EV, "r.profit"), 500),
    ("s_include_p", "s_include.yaml", None, False, (PP, "r.profit"), 0.5),
    ("s_unknown_scenario", "s1.yaml", "boom", False, (EV, "result.profit"), REFUSED),
]

# ── variance ──────────────────────────────────────────────────────────────────
# (name, budget, actual, variance, percentage or NM, favorable (None: no direction),
#  alert at 10, alert at 12.5). A value of None is a scalar left out of that file.
NM = "n/m"
LINES = [
    ("revenue.sales", 1000, 1100, 100, 10, True, True, False),             # at the threshold: an alert
    ("revenue.services", 1000, 1099.99, 99.99, 9.999, True, False, False),
    ("revenue.licences", 1000, 1100.01, 100.01, 10.001, True, True, False),
    ("costs.rent", 500, 450, -50, -10, True, True, False),
    ("costs.utilities", 300, 330, 30, 10, False, True, False),
    ("costs.rebate", -100, -50, 50, 50, False, True, True),               # a credit that shrank
    ("results.profit", -200, -100, 100, 50, True, True, True),            # % of the size of the budget
    ("results.net_income", -200, -300, -100, -50, False, True, True),
    ("results.ebit", 786, -28314, -29100, NM, False, True, True),         # sides of 0: n/m, an alert
    ("assumptions.widgets", 0, 5, 5, NM, None, True, True),               # budget 0: n/m, an alert
    ("assumptions.gadgets", 0, 0, 0, NM, None, False, False),             # no change: on target
    ("revenue.refunds_received", 100, 0, -100, -100, False, True, True),  # step 4: revenue, higher
    ("income.salary", 4000, 4200, 200, 5, True, False, False),            # step 2: earned, higher
    ("income.tax", 1000, 1100, 100, 10, False, True, False),              # step 3: tax, lower
    ("income.side_work", 300, 240, -60, -20, False, True, True),          # step 4: income, higher
    ("fixed_costs.insurance", 1200, 1260, 60, 5, False, False, False),    # a word of the group
    ("assumptions.costume_sales", 80, 100, 20, 25, True, True, True),     # costume is not cost
    ("assumptions.interesting_ratio", 2, 3, 1, 50, None, True, True),     # interesting is not interest
    ("assumptions.unit_cost", 8, 9, 1, 12.5, False, True, True),          # 1/8 exact: at 12.5 an alert
    ("assumptions.staff_hours", 32, 34, 2, 6.25, False, False, False),    # better: lower, actual only
]
# results.gross_margin = revenue.sales - costs.rent - costs.utilities, calculated in each:
# 1000 - 500 - 300 = 200 against 1100 - 450 - 330 = 320: +120, +60%, a margin, higher.
CALCULATED = ("results.gross_margin", 200, 320, 120, 60, True, True, True)
NOT_COMPARED = ["assumptions.only_budget", "assumptions.empty_actual"]


def variance_files():
    def write(side):
        groups = {}
        for name, b, a, *_ in LINES:
            g, s = name.split(".")
            v = b if side == 0 else a
            if name == "assumptions.staff_hours" and side == 1:
                v = {"value": v, "better": "lower"}
            groups.setdefault(g, {})[s] = v
        groups["results"]["gross_margin"] = {"formula": "=revenue.sales - costs.rent - costs.utilities"}
        if side == 0:
            groups["assumptions"]["only_budget"] = 5
        groups["assumptions"]["empty_actual"] = 5 if side == 0 else {"value": None}
        return V + yaml.safe_dump(groups, sort_keys=False)
    FILES["v_budget.yaml"] = write(0)
    FILES["v_actual.yaml"] = write(1)
    # A pair with no line at 10% or more, for --fail-on-alert's exit 0.
    FILES["v_calm_b.yaml"] = V + "revenue:\n  sales: 1000\n"
    FILES["v_calm_a.yaml"] = V + "revenue:\n  sales: 1050\n"


# ── break-even ────────────────────────────────────────────────────────────────
FILES.update({
    # Linear: profit = units * (12.5 - 7.3) - 10000. units = 10000 / 5.2 = 1923.07692307692;
    # price = 7.3 + 10000 / 1000 = 17.3; vc = 12.5 - 10 = 2.5; fixed = 1000 * 5.2 = 5200.
    "be_linear.yaml": V + """a:
  units: 1000
  price: 12.5
  vc: 7.3
  fixed: 10000
r:
  profit: {formula: "=a.units * (a.price - a.vc) - a.fixed"}
  revenue: {formula: "=a.units * a.price"}
""",
    # The same with a margin of 5 exactly: fixed = 5000 and units = 2000 break even.
    "be_exact.yaml": V + """a:
  units: 1000
  price: 12.5
  vc: 7.5
  fixed: 10000
r:
  profit: {formula: "=a.units * (a.price - a.vc) - a.fixed"}
""",
    # Non-monotonic: demand 1000 - 50 * price, profit = (price - 6) * demand - 1500
    # = -50 p^2 + 1300 p - 7500; roots (1300 -+ sqrt(190000)) / 100 = 8.64110105645933 and
    # 17.3588989435405 (R uniroot on [0, 13] and [13, 30]). At 0 and 30 it is -7500 and
    # -13500: no sign change between them.
    "be_quad.yaml": V + """a:
  price: 10
r:
  demand: {formula: "=1000 - 50 * a.price"}
  profit: {formula: "=(a.price - 6) * r.demand - 1500"}
""",
    # Stepped: a machine of 1000 for each 300 units, 4 a unit: profit = 4u - 1000 * ceil(u / 300).
    # Zero at 250, 500, 750, 1000, 1250; at 300, 600, 900 and 1200 it jumps from +200, +400,
    # +600, +800 to below 0 without passing 0. On [1, 290] the root is 250 (4u = 1000); on
    # [260, 450] the output is 40 at 260 and -200 at 450 and never 0 (R's uniroot returns the
    # jump, 300, where the output is 200).
    "be_step.yaml": V + """a:
  units: 100
r:
  profit: {formula: "=4 * a.units - 1000 * CEILING(a.units / 300, 1)"}
""",
    # A step with no zero: -500 below 1000 units, 500 from 1000.
    "be_if.yaml": V + """a:
  units: 100
r:
  profit: {formula: "=IF(a.units >= 1000, 500, -500)"}
""",
    # Uncertain price, mode 12: at plan, units = 10000 / (12 - 7) = 2000.
    "be_plan.yaml": V + """a:
  units: 1000
  price: {formula: "=MC.Triangular(10, 12, 20)"}
  vc: 7
  fixed: 10000
r:
  profit: {formula: "=a.units * (a.price - a.vc) - a.fixed"}
""",
    # units in two groups: the bare name is ambiguous.
    "be_ambiguous.yaml": V + """a:
  units: 1000
  price: 12.5
b:
  units: 10
r:
  profit: {formula: "=a.units * a.price - 20000 + b.units"}
""",
})
LINEAR_UNITS = 10000 / 5.2
QUAD = (8.64110105645933, 17.3588989435405)
BREAK_EVEN = [
    # (case, file, output, vary, min, max, plan, acceptable answers)
    ("be_linear_units", "be_linear.yaml", "r.profit", "a.units", None, None, False, [LINEAR_UNITS]),
    ("be_linear_units_bounds", "be_linear.yaml", "r.profit", "a.units", 0, 5000, False, [LINEAR_UNITS]),
    ("be_linear_bare", "be_linear.yaml", "profit", "units", None, None, False, [LINEAR_UNITS]),
    ("be_linear_price", "be_linear.yaml", "r.profit", "a.price", None, None, False, [17.3]),
    ("be_linear_vc", "be_linear.yaml", "r.profit", "a.vc", None, None, False, [2.5]),
    ("be_linear_fixed", "be_linear.yaml", "r.profit", "a.fixed", None, None, False, [5200]),
    ("be_linear_root_at_min", "be_linear.yaml", "r.profit", "a.fixed", 5200, 6000, False, [5200]),
    ("be_linear_root_at_max", "be_linear.yaml", "r.profit", "a.fixed", 4000, 5200, False, [5200]),
    ("be_linear_no_root", "be_linear.yaml", "r.profit", "a.units", 2000, 3000, False, [NONE]),
    ("be_vary_formula", "be_linear.yaml", "r.profit", "r.revenue", None, None, False, [REFUSED]),
    ("be_unknown_output", "be_linear.yaml", "r.nothing", "a.units", None, None, False, [REFUSED]),
    ("be_quad_lower", "be_quad.yaml", "r.profit", "a.price", 0, 13, False, [QUAD[0]]),
    ("be_quad_upper", "be_quad.yaml", "r.profit", "a.price", 13, 30, False, [QUAD[1]]),
    ("be_quad_no_sign_change", "be_quad.yaml", "r.profit", "a.price", 0, 30, False, [*QUAD, NONE]),
    ("be_quad_unbounded", "be_quad.yaml", "r.profit", "a.price", None, None, False, [*QUAD]),
    ("be_step_first", "be_step.yaml", "r.profit", "a.units", 1, 290, False, [250]),
    ("be_step_wide", "be_step.yaml", "r.profit", "a.units", 1, 2000, False, [250, 500, 750, 1000, 1250]),
    ("be_step_jump_only", "be_step.yaml", "r.profit", "a.units", 260, 450, False, [NONE]),
    ("be_if_jump", "be_if.yaml", "r.profit", "a.units", 1, 2000, False, [NONE]),
    ("be_plan_refused", "be_plan.yaml", "r.profit", "a.units", None, None, False, [REFUSED]),
    ("be_plan", "be_plan.yaml", "r.profit", "a.units", None, None, True, [2000]),
    ("be_ambiguous", "be_ambiguous.yaml", "r.profit", "units", None, None, False, [REFUSED]),
    ("be_min_above_max", "be_linear.yaml", "r.profit", "a.fixed", 6000, 4000, False, [REFUSED]),
    # The same model with a margin of 5: profit is 0 on the bound itself (as be_linear's is at
    # fixed 5,200: 12.5 - 7.3 is the double nearest 5.2, and 1000 times it rounds to 5200).
    ("be_exact_root_at_min", "be_exact.yaml", "r.profit", "a.fixed", 5000, 6000, False, [5000]),
    ("be_exact_root_at_max", "be_exact.yaml", "r.profit", "a.fixed", 4000, 5000, False, [5000]),
    ("be_exact_units_at_min", "be_exact.yaml", "r.profit", "a.units", 2000, 3000, False, [2000]),
    # A negative bound, as a user types it (--min -5000): fixed 5200 breaks even.
    ("be_negative_min", "be_linear.yaml", "r.profit", "a.fixed", -5000, 6000, False, [5200]),
]


# ── goal-seek ─────────────────────────────────────────────────────────────────
# goal-seek's --help: the input at which the target reaches --value, by bisection
# between --min and --max, or from near the input widening up to 1,000 times; the
# output within --tolerance (0.0001) of the value. Judged to a relative 1e-6.
FILES.update({
    # profit = units * (price - vc) - fixed = 1000 at plan; margin = profit / (units * price).
    # profit 5000: price 6 + 8000 / 1000 = 14, units 8000 / 4 = 2000, fixed 4000 - 5000 = -1000.
    # margin 0.2: 1 - 9 / price = 0.2, price 11.25.
    "gs.yaml": V + """a:
  price: 10
  units: 1000
  vc: 6
  fixed: 3000
r:
  profit: {formula: "=a.units * (a.price - a.vc) - a.fixed"}
  margin: {formula: "=r.profit / (a.units * a.price)"}
""",
    # The quadratic of be_quad from price 12 (900 there): profit 500 at -50 p^2 + 1300 p - 8000
    # = 0, p = (1300 -+ 300) / 100 = 10 and 16; its highest is 950 at 13, so 2000 is never met.
    "gs_quad.yaml": FILES["be_quad.yaml"].replace("price: 10", "price: 12"),
    # IRR: -1000 + 600 / (1 + r) + 600 / (1 + r)^2 = 0 at r = 0.130662386291807 (closed form
    # with x = 1 / (1 + r): 600 x^2 + 600 x - 1000 = 0; R's uniroot the same).
    "gs_irr.yaml": V + """a:
  rate: 0.1
r:
  npv: {formula: "=-1000 + 600 / (1 + a.rate) + 600 / (1 + a.rate) ^ 2"}
""",
    # Flat from 50 to 100: v = MAX(0, u - 100) - MAX(0, 50 - u), u - 50 below 50, u - 100
    # above 100. v = 50 at u = 150; v = 0 anywhere from 50 to 100, and -50 at 0, 200 at 300.
    "gs_flat.yaml": V + """a:
  u: 300
r:
  v: {formula: "=MAX(0, a.u - 100) - MAX(0, 50 - a.u)"}
""",
})
FILES["gs_round.yaml"] = V + """a:
  price: 10
r:
  profit: {formula: "=1000 * (ROUND(a.price, 0) - 6) - 3000"}
"""
IRR = 0.130662386291807
# Each case's output as a function of the input it varies, written from its model, so that an
# answer is judged as --help defines it: the output within the tolerance of the target.
_profit = lambda price=10, units=1000, fixed=3000: units * (price - 6) - fixed
OUTPUT = {
    "gs_price": lambda x: _profit(price=x), "gs_bare_names": lambda x: _profit(price=x),
    "gs_bounded": lambda x: _profit(price=x), "gs_root_at_min": lambda x: _profit(price=x),
    "gs_root_at_max": lambda x: _profit(price=x), "gs_already_there": lambda x: _profit(price=x),
    "gs_units": lambda x: _profit(units=x), "gs_fixed_negative": lambda x: _profit(fixed=x),
    "gs_negative_value": lambda x: _profit(fixed=x), "gs_negative_min": lambda x: _profit(fixed=x),
    "gs_margin": lambda x: _profit(price=x) / (1000 * x),
    "gs_tolerance_10": lambda x: 1000 * (math.floor(x + 0.5) - 6) - 3000,
    **{c: (lambda x: -50 * x * x + 1300 * x - 7500) for c in ("gs_quad_lower", "gs_quad_upper", "gs_quad_unbounded")},
    "gs_irr": lambda r: -1000 + 600 / (1 + r) + 600 / (1 + r) ** 2,
    "gs_irr_bounded": lambda r: -1000 + 600 / (1 + r) + 600 / (1 + r) ** 2,
    **{c: (lambda u: max(0, u - 100) - max(0, 50 - u)) for c in ("gs_flat_slope", "gs_flat_region", "gs_flat_region_at_min")},
    "gs_plan": lambda u: u * 5 - 10000,
    "gs_included_input": lambda c: 1000 * (10 - c) - 3000,
}
WITHIN = "within"   # ("within", lo, hi): any answer in [lo, hi]
GOAL_SEEK = [
    # (case, file, target, value, vary, min, max, tolerance, plan, acceptable answers)
    ("gs_price", "gs.yaml", "r.profit", 5000, "a.price", None, None, None, False, [14]),
    ("gs_units", "gs.yaml", "r.profit", 5000, "a.units", None, None, None, False, [2000]),
    ("gs_fixed_negative", "gs.yaml", "r.profit", 5000, "a.fixed", None, None, None, False, [-1000]),
    # A negative number for --value or --min, as a user types it: profit -500 at fixed 4500.
    ("gs_negative_value", "gs.yaml", "r.profit", -500, "a.fixed", None, None, None, False, [4500]),
    ("gs_negative_min", "gs.yaml", "r.profit", 5000, "a.fixed", -10000, 3000, None, False, [-1000]),
    ("gs_already_there", "gs.yaml", "r.profit", 1000, "a.price", None, None, None, False, [10]),
    # margin = 1 - 9 / price, 0.2 at 11.25; the margin within the tolerance 0.0001 of 0.2 puts
    # the price anywhere from 9 / 0.8001 to 9 / 0.7999: the tolerance is on the output.
    ("gs_margin", "gs.yaml", "r.margin", 0.2, "a.price", None, None, None, False, [(WITHIN, 9 / 0.8001, 9 / 0.7999)]),
    ("gs_bare_names", "gs.yaml", "profit", 5000, "price", None, None, None, False, [14]),
    ("gs_bounded", "gs.yaml", "r.profit", 5000, "a.price", 0, 20, None, False, [14]),
    ("gs_root_at_min", "gs.yaml", "r.profit", 5000, "a.price", 14, 20, None, False, [14]),
    ("gs_root_at_max", "gs.yaml", "r.profit", 5000, "a.price", 10, 14, None, False, [14]),
    ("gs_no_root_in_bounds", "gs.yaml", "r.profit", 5000, "a.price", 0, 11, None, False, [NONE]),
    # profit = 1000 * (ROUND(price, 0) - 6) - 3000 steps by 1000: 5000 for a price from 13.5 to
    # 14.5. A target of 5005 is met within --tolerance 10 there, and never within 0.0001.
    ("gs_tolerance_10", "gs_round.yaml", "r.profit", 5005, "a.price", 10, 20, 10, False, [(WITHIN, 13.5, 14.5)]),
    ("gs_tolerance_default", "gs_round.yaml", "r.profit", 5005, "a.price", 10, 20, None, False, [NONE]),
    ("gs_vary_formula", "gs.yaml", "r.profit", 5000, "r.margin", None, None, None, False, [REFUSED]),
    ("gs_unknown_target", "gs.yaml", "r.nothing", 5000, "a.price", None, None, None, False, [REFUSED]),
    ("gs_min_above_max", "gs.yaml", "r.profit", 5000, "a.price", 20, 0, None, False, [REFUSED]),
    ("gs_quad_lower", "gs_quad.yaml", "r.profit", 500, "a.price", 0, 13, None, False, [10]),
    ("gs_quad_upper", "gs_quad.yaml", "r.profit", 500, "a.price", 13, 30, None, False, [16]),
    ("gs_quad_unbounded", "gs_quad.yaml", "r.profit", 500, "a.price", None, None, None, False, [10, 16]),
    ("gs_quad_never", "gs_quad.yaml", "r.profit", 2000, "a.price", 0, 30, None, False, [NONE]),
    ("gs_irr", "gs_irr.yaml", "r.npv", 0, "a.rate", None, None, None, False, [IRR]),
    ("gs_irr_bounded", "gs_irr.yaml", "r.npv", 0, "a.rate", 0, 1, None, False, [IRR]),
    ("gs_flat_slope", "gs_flat.yaml", "r.v", 50, "a.u", None, None, None, False, [150]),
    ("gs_flat_region", "gs_flat.yaml", "r.v", 0, "a.u", 0, 300, None, False, [(WITHIN, 50, 100)]),
    # The lower bound inside the flat region is itself an answer.
    ("gs_flat_region_at_min", "gs_flat.yaml", "r.v", 0, "a.u", 60, 300, None, False, [(WITHIN, 60, 100)]),
    # be_plan's model, price at its mode 12: units * 5 - 10000 = 5000 at units 3000.
    ("gs_plan", "be_plan.yaml", "r.profit", 5000, "a.units", None, None, None, True, [3000]),
    ("gs_plan_refused", "be_plan.yaml", "r.profit", 5000, "a.units", None, None, None, False, [REFUSED]),
    # s_include's profit = 1000 * (10 - unit_cost) - 3000, from the included costs.yaml: 0 at 7.
    ("gs_included_input", "s_include.yaml", "r.profit", 0, "@costs.c.unit_cost", None, None, None, False, [7]),
]

# ── simulate --seek ───────────────────────────────────────────────────────────
# --help and FEATURES.md "Seeking a probability": the value of --vary at which the output
# meets the threshold with the probability asked, found by bisection to a millionth of the
# range, every simulation on the same draws. With x the draws of a.x (n = 1000, from the
# workbook of a plain run with the same seed) and y = x - c: P(y > 0) = #(x > c) / n is
# 0.8 for c from the 200th to the 201st lowest x, and P(y < 0) = 0.5 for c from the 500th to
# the 501st. As a check of the sampler, the 0.8 answer lies near 100 + 20 qnorm(0.2) =
# 83.1675753285417 (R; Python's NormalDist the same): within 4 standard errors of a 20th
# percentile of 1,000 draws, 4 * sqrt(0.2 * 0.8 / 1000) / dnorm(qnorm(0.2)) * 20 = 3.61.
FILES["sk.yaml"] = V + """a:
  x: {formula: "=MC.Normal(100, 20)"}
  c: 50
r:
  y: {formula: "=a.x - a.c"}
monte_carlo:
  iterations: 1000
  seed: 7
  outputs:
    - variable: r.y
"""
QNORM_80 = 83.1675753285417
SEEK = [
    # (case, goal, vary, min, max, answer: ("order", k, k + 1) | ("near", x, by) | NONE | REFUSED)
    ("sk_80", "P(r.y > 0) = 0.8", "a.c", 0, 200, ("order", 200, 201)),
    ("sk_80_percent", "P(r.y > 0) = 80%", "a.c", 0, 200, ("order", 200, 201)),
    ("sk_below_half", "P(r.y < 0) = 0.5", "a.c", 0, 200, ("order", 500, 501)),
    ("sk_qnorm", "P(r.y > 0) = 0.8", "a.c", 0, 200, ("near", QNORM_80, 3.61)),
    ("sk_not_crossed", "P(r.y > 0) = 0.8", "a.c", 150, 200, NONE),
    ("sk_unknown_output", "P(r.nothing > 0) = 0.8", "a.c", 0, 200, REFUSED),
    ("sk_vary_uncertain", "P(r.y > 0) = 0.8", "a.x", 0, 200, REFUSED),
    ("sk_probability_above_1", "P(r.y > 0) = 1.5", "a.c", 0, 200, REFUSED),
]

# ── compare ───────────────────────────────────────────────────────────────────
# compare's --help: each scenario's overrides applied, every scalar side by side; csv and
# json to 15 significant digits. cmp.yaml: profit = 1000 * (price - 6) - 3000, a column
# v = q * price over q = 1, 2, 3 and total = SUM(v) = 6 * price, cost = 1000 * the included
# unit_cost, third = price / 3.
#   same (vc 6, as written): price 10, profit 1000, total 60, cost 6000, third 3.33333333333333
#   up (price 12):           price 12, profit 3000, total 72, cost 6000, third 4
#   dear (unit_cost 7):      price 10, profit 1000, total 60, cost 7000, @costs.c.unit_cost 7
FILES["cmp.yaml"] = V + """_includes:
  - file: costs.yaml
    as: costs
a:
  price: 10
  units: 1000
  vc: 6
  fixed: 3000
t:
  q: [1, 2, 3]
  v: "=q * a.price"
r:
  profit: {formula: "=a.units * (a.price - a.vc) - a.fixed"}
  total: {formula: "=SUM(t.v)"}
  cost: {formula: "=a.units * @costs.c.unit_cost"}
  third: {formula: "=a.price / 3"}
scenarios:
  same: {a.vc: 6}
  up: {a.price: 12}
  dear: {"@costs.c.unit_cost": 7}
"""
COMPARE = [
    # (case, scenarios, variable, scenario, figure); the case "unknown" names a scenario
    # the file has not
    ("cmp_up_price", ["same", "up"], "a.price", "up", 12),
    ("cmp_up_profit", ["same", "up"], "r.profit", "up", 3000),
    ("cmp_same_profit", ["same", "up"], "r.profit", "same", 1000),
    ("cmp_up_total", ["same", "up"], "r.total", "up", 72),
    ("cmp_same_third", ["same", "up"], "r.third", "same", 10 / 3),
    ("cmp_up_vc_unchanged", ["same", "up"], "a.vc", "up", 6),
    ("cmp_dear_cost", ["same", "dear"], "r.cost", "dear", 7000),
    ("cmp_dear_profit", ["same", "dear"], "r.profit", "dear", 1000),
    ("cmp_dear_included_row", ["same", "dear"], "@costs.c.unit_cost", "dear", 7),
    ("cmp_unknown", ["same", "boom"], "r.profit", "same", REFUSED),
]

# ── insights ──────────────────────────────────────────────────────────────────
# insights' --help, each model built so its findings are known:
# - ins_be: profit = 1000 * (price - 6) - 3800 = 200 at plan reaches 0 at price 9.8 (2%),
#   vc 6.2 (3.33%), units 950 (5%), fixed 4000 (5.26%): one finding, those four nearest first.
# - ins_far: fixed 1000, profit 3000: 0 at price 7 (30%), vc 9 (50%), units 250 (75%), fixed
#   4000 (300%): none within 10%.
# - ins_turn: p swept from half to one and a half times 10, in whole numbers since 10 is one
#   (5, 6, ... 15).
#   profit = (p - 11)^2 + 50, higher is better, is lowest at 11, inside the sweep and 1 from
#   the plan, within a quarter of its width (2.5): a finding. profit_far = (p - 14)^2 + 50 is
#   lowest at 14, 4 from the plan: none. Neither reaches 0.
# - ins_mean: y = 2 * MC.Triangular(0, 10, 100): plan 20 (the mode), mean 2 * 110 / 3 =
#   73.3: the mean is not the plan, naming a.x. ins_mean_sym: y = 2 * MC.Normal(100, 10):
#   plan 200, mean 200: none.
# - ins_sign: out = 100 + xa - 0.5 xb, xa and xb Normal(0, 10) with rank correlation 0.9.
#   xb alone lowers out (108.5 at xb -17 and 91.5 at 17, the ends of its sweep), but with a
#   rank correlation of 0.9 (Pearson 2 sin(0.9 pi / 6) = 0.908 for normal inputs),
#   cov(out, xb) = 90.8 - 50 > 0: its sign is borrowed. cov(out, xa) = 100 - 45.4 > 0, its
#   own sign: none for xa.
# - ins_games: a prisoner's dilemma, whose one equilibrium (defect, defect) is beaten for
#   both by (cooperate, cooperate); a battle of the sexes, with two pure equilibria.
FILES.update({
    "ins_be.yaml": V + """a:
  price: 10
  units: 1000
  vc: 6
  fixed: 3800
r:
  profit: {formula: "=a.units * (a.price - a.vc) - a.fixed"}
""",
    "ins_far.yaml": V + """a:
  price: 10
  units: 1000
  vc: 6
  fixed: 1000
r:
  profit: {formula: "=a.units * (a.price - a.vc) - a.fixed"}
""",
    "ins_turn.yaml": V + """a:
  p: 10
r:
  profit: {formula: "=(a.p - 11) ^ 2 + 50"}
  profit_far: {formula: "=(a.p - 14) ^ 2 + 50"}
""",
    "ins_mean.yaml": V + """a:
  x: {formula: "=MC.Triangular(0, 10, 100)"}
r:
  y: {formula: "=2 * a.x"}
monte_carlo:
  iterations: 4000
  seed: 3
  outputs:
    - variable: r.y
""",
    "ins_mean_sym.yaml": V + """a:
  x: {formula: "=MC.Normal(100, 10)"}
r:
  y: {formula: "=2 * a.x"}
monte_carlo:
  iterations: 4000
  seed: 3
  outputs:
    - variable: r.y
""",
    "ins_sign.yaml": V + """a:
  xa: {formula: "=MC.Normal(0, 10)"}
  xb: {formula: "=MC.Normal(0, 10)"}
r:
  out: {formula: "=100 + a.xa - 0.5 * a.xb"}
monte_carlo:
  iterations: 4000
  seed: 3
  correlations:
    - variables: [xa, xb]
      coefficient: 0.9
  outputs:
    - variable: r.out
""",
    "ins_games.yaml": '_forge_version: "5.7.0"\n' + """games:
  dilemma:
    players: [me, you]
    strategies: [cooperate, defect]
    symmetric: true
    payoffs:
      cooperate: {cooperate: 3, defect: 0}
      defect: {cooperate: 5, defect: 1}
  sexes:
    players: [ann, bob]
    strategies: [opera, match]
    payoffs:
      opera: {opera: [2, 1], match: [0, 0]}
      match: {opera: [0, 0], match: [1, 2]}
""",
})
INSIGHTS = [
    # (case, file, check's word, output, what the finding says, or None for no finding)
    ("ins_be", "ins_be.yaml", "break_even", "r.profit", {"inputs": ["a.price", "a.vc", "a.units", "a.fixed"]}),
    ("ins_far", "ins_far.yaml", "break_even", "r.profit", None),
    ("ins_turn", "ins_turn.yaml", "turning", "r.profit", {"kind": "lowest", "at": 11, "value": 50}),
    ("ins_turn_far", "ins_turn.yaml", "turning", "r.profit_far", None),
    ("ins_mean", "ins_mean.yaml", "mean", "r.y", {"plan": 20, "lopsided": ["a.x"]}),
    ("ins_mean_sym", "ins_mean_sym.yaml", "mean", "r.y", None),
    ("ins_sign_xb", "ins_sign.yaml", "sign", "r.out", {"input": "a.xb", "alone": [108.5, 91.5]}),
    ("ins_sign_xa", "ins_sign.yaml", "sign", "r.out", None),
    ("ins_games_dilemma", "ins_games.yaml", "equilibri", "dilemma",
     {"kind": "left_together", "equilibria": [(["defect", "defect"], [1, 1])],
      "better": (["cooperate", "cooperate"], [3, 3])}),
    # Two pure equilibria and a mixed one. Each mixes so the other is indifferent: with ann at
    # opera p, bob gets p from opera and 2 (1 - p) from match, so p = 2/3; with bob at opera q,
    # ann gets 2q and 1 - q, so q = 1/3. Ann gets 2q = 2/3, bob p = 2/3.
    ("ins_games_sexes", "ins_games.yaml", "equilibri", "sexes",
     {"kind": "several", "equilibria": [(["opera", "opera"], [2, 1]), (["match", "match"], [1, 2]),
                                        (None, [2 / 3, 2 / 3])]}),
]
# The break-evens of ins_be, as fractions of the plan figure moved (to a relative 1e-6).
INSIGHTS_MOVED = {"a.price": 0.02, "a.vc": 0.2 / 6, "a.units": 0.05, "a.fixed": 200 / 3800}

# ── audit ─────────────────────────────────────────────────────────────────────
# FEATURES.md "Audit Trail": what a scalar or a column is calculated from, all the way
# down, with values; in a scalar formula a bare name is a scalar of the formula's own group
# first, in a row formula a column of its own table; function names are not dependencies;
# an included value shows its file; a value in the file that differs from the calculated one
# is stale. au.yaml: y = 2 * 3 = 6, z = y + x = 8, w = rate * 100 with h's own rate 0.2 = 20,
# s = SUM(v) = 2 + 4 + 6 = 12, t.u = t.x + 1 = 11, 21, 31 (t's own x, not g.x).
FILES.update({
    "au.yaml": V + """g:
  x: 2
  rate: 0.1
t:
  q: [1, 2, 3]
  x: [10, 20, 30]
  v: "=q * g.x"
  u: "=x + 1"
h:
  rate: 0.2
  y: {formula: "=g.x * 3"}
  z: {formula: "=h.y + g.x"}
  w: {formula: "=rate * 100"}
  s: {formula: "=SUM(t.v)"}
""",
    "au_stale.yaml": V + """g:
  x: 2
h:
  y: {formula: "=g.x * 3", value: 99}
""",
})
AUDIT = [
    # (case, file, variable, value, {dependency: value} at the first level, {child: value} under
    #  the first dependency, or REFUSED)
    ("au_chain", "au.yaml", "h.z", 8, {"h.y": 6, "g.x": 2}, {"g.x": 2}),
    ("au_own_group", "au.yaml", "h.w", 20, {"h.rate": 0.2}, {}),
    ("au_own_column", "au.yaml", "t.u", [11, 21, 31], {"t.x": [10, 20, 30]}, {}),
    ("au_sum_column", "au.yaml", "h.s", 12, {"t.v": [2, 4, 6]}, {"t.q": [1, 2, 3], "g.x": 2}),
    ("au_included", "s_include.yaml", "r.profit", 1000,
     {"a.units": 1000, "a.price": 10, "@costs.c.unit_cost": 6, "a.fixed": 3000}, None),
    ("au_unknown", "au.yaml", "h.nothing", REFUSED, None, None),
    # The file's 99 is stale: the calculated 6 is shown, and the audit says so.
    ("au_stale", "au_stale.yaml", "h.y", 6, {"g.x": 2}, {}),
]


# ── running ───────────────────────────────────────────────────────────────────
class Mcp:
    def __init__(self, cwd):
        self.p = subprocess.Popen([FORGE, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.DEVNULL, text=True, cwd=cwd)
        self.n = 0
        self.rpc("initialize", {"protocolVersion": "2024-11-05", "capabilities": {},
                                "clientInfo": {"name": "sweep", "version": "1"}})
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")

    def rpc(self, method, params):
        self.n += 1
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params}) + "\n")
        self.p.stdin.flush()
        return json.loads(self.p.stdout.readline())

    def tool(self, name, args):
        """The tool's JSON answer, or REFUSED with its text."""
        r = self.rpc("tools/call", {"name": name, "arguments": args})["result"]
        text = r["content"][0]["text"]
        return (REFUSED, text) if r.get("isError") else (json.loads(text), text)


def cli(cwd, *args):
    r = subprocess.run([FORGE, *map(str, args)], cwd=cwd, capture_output=True, text=True)
    return r.returncode, r.stdout + r.stderr


def same(a, b, rel=1e-9):
    if isinstance(a, (str, list, dict, tuple)) or isinstance(b, (str, list, dict, tuple)) or a is None or b is None:
        return a == b
    return abs(a - b) <= rel * max(1.0, abs(a), abs(b))


def dig(d, path):
    for k in path:
        if isinstance(d, dict) and k in d:
            d = d[k]
        elif isinstance(d, list) and isinstance(k, int) and k < len(d):
            d = d[k]
        else:
            return "missing"
    return d


def run_scenarios(cwd, mcp):
    rows = []
    for cid, f, only, plan, path, want in SCENARIOS:
        args = ["scenarios", f, "-o", "out.yaml"] + (["--scenario", only] if only else []) + (["--plan"] if plan else [])
        code, text = cli(cwd, *args)
        got_cli = REFUSED if code else dig(yaml.safe_load(open(os.path.join(cwd, "out.yaml"))), path)
        t = {"file_path": f, "plan": plan} | ({"scenario_filter": only} if only else {})
        ans, _ = mcp.tool("forge_scenarios", t)
        got_mcp = REFUSED if ans == REFUSED else dig(ans, path)
        rows.append((cid, want, got_cli, got_mcp, text if code and want != REFUSED else ""))
    return rows


def run_variance(cwd, mcp):
    rows = []
    for threshold in (10, 12.5):
        code, text = cli(cwd, "variance", "v_budget.yaml", "v_actual.yaml", "--threshold", threshold, "-o", "v.yaml")
        report = yaml.safe_load(open(os.path.join(cwd, "v.yaml"))) if code == 0 else {}
        rep, meta = report.get("variances", {}), report.get("metadata", {})
        ans, _ = mcp.tool("forge_variance", {"budget_path": "v_budget.yaml", "actual_path": "v_actual.yaml",
                                             "threshold": threshold})
        by = {r["name"]: r for r in ans["results"]} if ans != REFUSED else {}
        for name, b, a, var, pct, fav, alert10, alert125 in LINES + [CALCULATED]:
            want = {"variance": var, "variance_pct": pct, "is_favorable": fav,
                    "exceeds_threshold": alert10 if threshold == 10 else alert125}
            if threshold != 10:
                want = {"exceeds_threshold": want["exceeds_threshold"]}
            for field, w in want.items():
                def got(r):
                    if r is None:
                        return "missing"
                    if field == "variance_pct" and not r.get("pct_meaningful", True):
                        return NM
                    return r.get(field, "missing")
                rows.append((f"v{threshold:g}_{name}_{field}", w, got(rep.get(name)), got(by.get(name)), ""))
        if threshold == 10:
            for name in NOT_COMPARED:
                in_cli = (name in report["not_compared"]) if "not_compared" in report else "not in the YAML report"
                rows.append((f"v_not_compared_{name}", True, in_cli,
                             name in ans.get("not_compared", []) if ans != REFUSED else REFUSED, ""))
            counts = {"favorable": 0, "unfavorable": 0, "no_direction": 0, "on_target": 0, "alert": 0}
            for name, b, a, var, pct, fav, alert10, _ in LINES + [CALCULATED]:
                k = "on_target" if var == 0 else "no_direction" if fav is None else "favorable" if fav else "unfavorable"
                counts[k] += 1
                counts["alert"] += alert10
            for k, w in counts.items():
                rows.append((f"v_count_{k}", w, meta.get(f"{k}_count", "not in the YAML report"),
                             ans.get(f"{k}_count") if ans != REFUSED else REFUSED, ""))
    code, _ = cli(cwd, "variance", "v_budget.yaml", "v_actual.yaml", "--fail-on-alert")
    rows.append(("v_fail_on_alert_exit", 1, code, 1, ""))           # the CLI's alone
    code, _ = cli(cwd, "variance", "v_calm_b.yaml", "v_calm_a.yaml", "--fail-on-alert")
    rows.append(("v_fail_on_alert_calm_exit", 0, code, 0, ""))
    return rows


def run_break_even(cwd, mcp):
    rows = []
    for cid, f, out, vary, lo, hi, plan, want in BREAK_EVEN:
        args = ["break-even", f, "--output-var", out, "--vary", vary]
        args += (["--min", lo] if lo is not None else []) + (["--max", hi] if hi is not None else [])
        args += ["--plan"] if plan else []
        code, text = cli(cwd, *args)
        # "a.fixed = 5,000.00 → ..." or, when the figure is not exact to two places,
        # "a.units = 1,923.08 (1923.07693196926) → ..."
        m = re.search(r" = (-?[\d,.]+)(?: \((-?[\d.e+-]+)\))? →", text)
        if code:
            got_cli = REFUSED
        elif m and "Within tolerance" in text:
            got_cli = float(m.group(2) or m.group(1).replace(",", ""))
        else:
            got_cli = FOUND_OFF
        t = {"file_path": f, "output": out, "vary": vary, "plan": plan}
        t |= ({"min": lo} if lo is not None else {}) | ({"max": hi} if hi is not None else {})
        ans, mtext = mcp.tool("forge_break_even", t)
        got_mcp = REFUSED if ans == REFUSED else ans["solution"] if ans.get("converged") else NONE

        def ok(g, cli_side):
            # No root: the command refuses, the tool refuses or says converged: false.
            none = g == REFUSED or (not cli_side and g == NONE)
            return any(same(g, w, 1e-6) or (w == NONE and none) for w in want)
        shown = [w if isinstance(w, str) else round(w, 9) for w in want]
        rows.append((cid, shown if len(want) > 1 else shown[0], got_cli, got_mcp,
                     "" if ok(got_cli, True) and ok(got_mcp, False) else text.strip().splitlines()[-1],
                     ok(got_cli, True), ok(got_mcp, False)))
    return rows


def number(g):
    return isinstance(g, (int, float)) and not isinstance(g, bool)


def accepts(g, want, rel=1e-6, slack=0.0, f=None, value=None, tol=None):
    """Whether an answer is one of the acceptable ones: near a figure (to rel, or within
    slack), inside a (WITHIN, lo, hi) range (give or take slack), or NONE. With f, a number
    must also give an output within tol of value, the definition of goal-seek's answer: the
    figure then only says which root."""
    for w in want:
        if isinstance(w, tuple) and w[0] == WITHIN:
            hit = number(g) and w[1] - slack <= g <= w[2] + slack
        elif w == NONE:
            hit = g == NONE
        elif isinstance(w, str) or not number(g):
            hit = g == w
        else:
            hit = same(g, w, rel) or abs(g - w) <= slack
            if f is not None:
                hit = same(g, w, 1e-3)   # the root meant; its precision is the output's
        if hit and f is not None and number(g):
            hit = abs(f(g) - value) <= tol * (1 + 1e-9)
        if hit:
            return True
    return False


def shown(want):
    out = [w if isinstance(w, (str, tuple)) else round(w, 9) for w in want]
    return out if len(out) > 1 else out[0]


def run_goal_seek(cwd, mcp):
    rows = []
    for cid, f, target, value, vary, lo, hi, tol, plan, want in GOAL_SEEK:
        args = ["goal-seek", f, "--target", target, "--value", value, "--vary", vary]
        args += (["--min", lo] if lo is not None else []) + (["--max", hi] if hi is not None else [])
        args += (["--tolerance", tol] if tol is not None else []) + (["--plan"] if plan else [])
        code, text = cli(cwd, *args)
        m = re.search(r" = (-?[\d,.]+)(?: \((-?[\d.e+-]+)\))? →", text)
        if code:
            # No root: the command's own refusal, not the parser's
            got_cli = NONE if "No solution found" in text else REFUSED
        elif m and "Within tolerance" in text:
            got_cli = float(m.group(2) or m.group(1).replace(",", ""))
        else:
            got_cli = FOUND_OFF
        t = {"file_path": f, "target": target, "value": value, "vary": vary, "plan": plan}
        t |= ({"min": lo} if lo is not None else {}) | ({"max": hi} if hi is not None else {})
        t |= {"tolerance": tol} if tol is not None else {}
        ans, mtext = mcp.tool("forge_goal_seek", t)
        if ans == REFUSED:
            got_mcp = NONE if "No solution found" in mtext else REFUSED
        else:
            got_mcp = ans["solution"] if ans.get("converged") else NONE
        judge_by = dict(f=OUTPUT[cid], value=value, tol=tol or 0.0001) if cid in OUTPUT else {}
        slack = 0.0001 if any(isinstance(w, tuple) for w in want) else 0.0
        ok_cli = accepts(got_cli, want, slack=slack, **judge_by)
        ok_mcp = accepts(got_mcp, want, slack=slack, **judge_by)
        note = "" if ok_cli and ok_mcp else text.strip().splitlines()[-1] if text.strip() else ""
        rows.append((cid, shown(want), got_cli, got_mcp, note, ok_cli, ok_mcp))
    return rows


def seek_draws(cwd):
    """The draws of a.x in sk.yaml, from the workbook of a plain run with its seed."""
    import openpyxl
    code, text = cli(cwd, "simulate", "sk.yaml", "-o", "sk.xlsx")
    if code:
        raise SystemExit("simulate sk.yaml failed: " + text)
    ws = openpyxl.load_workbook(os.path.join(cwd, "sk.xlsx"))["Input_Samples"]
    col = [c.value for c in ws[1]].index("a.x")
    return sorted(r[col] for r in ws.iter_rows(min_row=2, values_only=True))


def run_seek(cwd, mcp):
    xs = seek_draws(cwd)
    rows = []
    for cid, goal, vary, lo, hi, answer in SEEK:
        slack = 1e-6 * (hi - lo) * 2   # bisection to a millionth of the range, either side
        if isinstance(answer, tuple) and answer[0] == "order":
            want = [(WITHIN, xs[answer[1] - 1], xs[answer[2] - 1])]
        elif isinstance(answer, tuple):
            want = [(WITHIN, answer[1] - answer[2], answer[1] + answer[2])]
        else:
            want = [answer]
        code, text = cli(cwd, "simulate", "sk.yaml", "--seek", goal, "--vary", vary, "--min", lo, "--max", hi)
        m = re.search(rf"^\s*{re.escape(vary)} = (-?[\d,.]+)\s*$", text, re.M)
        if code:
            got_cli = NONE if "not crossed" in text else REFUSED
        else:
            got_cli = float(m.group(1).replace(",", "")) if m else "no value printed"
        ans, mtext = mcp.tool("forge_simulate", {"file_path": "sk.yaml", "seek": goal, "vary": vary,
                                                 "min": lo, "max": hi})
        if ans == REFUSED:
            got_mcp = NONE if "not crossed" in mtext else REFUSED
        else:
            got_mcp = ans.get("value", "no value") if isinstance(ans, dict) else "no value"
        # The command prints the value to two places.
        ok_cli, ok_mcp = accepts(got_cli, want, slack=slack + 0.005), accepts(got_mcp, want, slack=slack)
        note = "" if ok_cli and ok_mcp else text.strip().splitlines()[-1] if text.strip() else ""
        rows.append((cid, shown(want), got_cli, got_mcp, note, ok_cli, ok_mcp))
        if cid == "sk_not_crossed":
            # "it says what the probability is at each end": the share of draws above each
            at_lo = sum(x > lo for x in xs) / len(xs) * 100
            at_hi = sum(x > hi for x in xs) / len(xs) * 100
            said = f"is {at_lo:.2f}% at {lo} and {at_hi:.2f}% at {hi}"
            rows.append(("sk_not_crossed_ends", said, said in text, said in mtext, "",
                         said in text, said in mtext))
    return rows


def cli_out(cwd, *args):
    """The exit code and standard output alone."""
    r = subprocess.run([FORGE, *map(str, args)], cwd=cwd, capture_output=True, text=True)
    return r.returncode, r.stdout, r.stderr


def run_compare(cwd, mcp):
    rows = []
    for cid, scen, var, which, want in COMPARE:
        code, out, err = cli_out(cwd, "compare", "cmp.yaml", "--scenarios", ",".join(scen), "--format", "json")
        got_cli = REFUSED if code else dig(json.loads(out), ("values", var, which))
        ans, _ = mcp.tool("forge_compare", {"file_path": "cmp.yaml", "scenarios": scen})
        got_mcp = REFUSED if ans == REFUSED else dig(ans, ("values", var, which))
        rows.append((cid, want, got_cli, got_mcp, "" if code == 0 or want == REFUSED else err.strip()[-160:]))
    # csv prints 15 significant digits: price / 3 is 3.33333333333333. The tool has no csv.
    code, out, _ = cli_out(cwd, "compare", "cmp.yaml", "--scenarios", "same,up", "--format", "csv")
    line = next((l for l in out.splitlines() if l.startswith("r.third,")), "")
    got = line.split(",")[1] if line else "missing"
    rows.append(("cmp_csv_digits", "3.33333333333333", got, "n/a", "", got == "3.33333333333333", True))
    return rows


def finding_of(answer, word, output, subject=None):
    """The finding of a check about an output (and, for a check about an input, that input)."""
    for f in answer.get("findings", []) if isinstance(answer, dict) else []:
        if word in f.get("check", "") and f.get("output") == output and (subject is None or f.get("input") == subject):
            return f
    return None


def equilibria(fig):
    return [(e["plays"], e["payoffs"]) for e in fig.get("equilibria", [])]


def insight_ok(f, want):
    """Whether a finding says what the case worked out: None for no finding."""
    if want is None or f is None:
        return want is None and f is None
    fig = f.get("figures", {})
    checks = []
    if "inputs" in want:
        checks.append([i["input"] for i in fig.get("inputs", [])] == want["inputs"])
    if "kind" in want:
        checks.append(fig.get("kind") == want["kind"])
    for k in ("at", "value"):
        if k in want:
            checks.append(same(fig.get(k), want[k]))
    if "plan" in want:
        checks.append(same(f.get("plan"), want["plan"]))
    if "lopsided" in want:
        checks.append([i["input"] for i in fig.get("lopsided", [])] == want["lopsided"])
    if "input" in want:
        checks.append(f.get("input") == want["input"])
    if "alone" in want:
        checks.append(len(fig.get("alone", [])) == 2 and all(map(same, fig["alone"], want["alone"])))
    if "equilibria" in want:
        got = equilibria(fig)
        checks.append(len(got) == len(want["equilibria"]) and all(
            (wp is None or gp == wp) and all(same(a, b) for a, b in zip(gy, wy))
            for (gp, gy), (wp, wy) in zip(got, want["equilibria"])))
    if "better" in want:
        b = fig.get("better", {})
        checks.append(b.get("plays") == want["better"][0] and all(map(same, b.get("payoffs", []), want["better"][1])))
    return all(checks)


def run_insights(cwd, mcp):
    rows = []
    out = os.path.join(cwd, "ins.json")
    for cid, file, word, output, want in INSIGHTS:
        subject = want.get("input") if isinstance(want, dict) else ("a.xa" if cid == "ins_sign_xa" else None)
        if os.path.exists(out):
            os.remove(out)
        code, text = cli(cwd, "insights", file, "--all", "-o", "ins.json")
        answer = json.load(open(out)) if code == 0 and os.path.exists(out) else REFUSED
        f_cli = finding_of(answer, word, output, subject)
        ans, _ = mcp.tool("forge_insights", {"file_path": file})
        f_mcp = finding_of(ans, word, output, subject)
        rows.append((cid, want, f_cli and f_cli.get("figures"), f_mcp and f_mcp.get("figures"), "",
                     answer != REFUSED and insight_ok(f_cli, want), ans != REFUSED and insight_ok(f_mcp, want)))
        if cid == "ins_be":
            for side, f in (("cli", f_cli), ("mcp", f_mcp)):
                moved = {i["input"]: i["moved"] for i in f["figures"]["inputs"]} if f else {}
                for name, w in INSIGHTS_MOVED.items():
                    g = moved.get(name, "missing")
                    ok = number(g) and abs(g - w) <= 1e-6 * abs(w)
                    rows.append((f"ins_be_moved_{name}_{side}", w, g, g, "", ok, ok))
    return rows


def audit_value(node):
    """A node's value: a scalar's number, or a column's list."""
    for k in ("calculated_value", "value", "calculated_values", "values"):
        if node.get(k) is not None:
            return node[k]
    return None


def cli_value(s):
    """A value as the command prints it: a number, or a column's (rows, first, last)."""
    s = s.strip()
    c = re.fullmatch(r"(\d+) rows: (\S+) … (\S+)", s)
    if c:
        return (int(c.group(1)), float(c.group(2)), float(c.group(3)))
    try:
        return float(s.replace(",", ""))
    except ValueError:
        return s


def as_cli(w):
    """A figure in the terms the command prints it."""
    if isinstance(w, list):
        return (len(w), w[0], w[-1])
    if isinstance(w, dict):
        return {k: as_cli(v) for k, v in w.items()}
    return w


def audit_cli(text):
    """The command's "Calculated:" value, its first level {name: value}, and the level under
    each first-level name."""
    m = re.search(r"Calculated: (.+)", text)
    lines = [(len(s), n, cli_value(v)) for s, n, v in
             re.findall(r"^(\s*)└─ (\S+) \([^)]*\) = (.+?)(?: =| \[|$)", text, re.M)]
    least = min((d for d, _, _ in lines), default=0)
    first, under, cur = {}, {}, None
    for d, n, v in lines:
        if d == least:
            first[n], cur = v, n
            under.setdefault(n, {})
        elif cur is not None and d == min(dd for dd, _, _ in lines if dd > least):
            under[cur][n] = v
    return (cli_value(m.group(1)) if m else "missing"), first, under


def run_audit(cwd, mcp):
    rows = []
    for cid, file, var, value, deps, children in AUDIT:
        code, text = cli(cwd, "audit", file, var)
        ans, _ = mcp.tool("forge_audit", {"file_path": file, "variable": var})
        if value == REFUSED:
            rows.append((cid, REFUSED, REFUSED if code else "answered", ans if ans == REFUSED else "answered", ""))
            continue
        top, first, under = audit_cli(text) if code == 0 else (REFUSED, {}, {})
        rows.append((f"{cid}_names", sorted(deps), sorted(first) if code == 0 else REFUSED,
                     REFUSED if ans == REFUSED else sorted(d["name"] for d in ans["dependencies"]), ""))
        if ans == REFUSED:
            continue
        rows.append((f"{cid}_value", value, top, audit_value(ans), "",
                     same(top, as_cli(value)), same(audit_value(ans), value)))
        by = {d["name"]: d for d in ans["dependencies"]}
        for name, w in deps.items():
            g = audit_value(by[name]) if name in by else "missing"
            gc = first.get(name, "missing")
            rows.append((f"{cid}_{name}", w, gc, g, "", same(gc, as_cli(w)), same(g, w)))
        if children is not None and deps:
            head = next(iter(deps))
            kids = {c["name"]: audit_value(c) for c in by.get(head, {}).get("children", [])}
            kc = under.get(head, {})
            rows.append((f"{cid}_children", children, kc, kids, "", same(kc, as_cli(children)), same(kids, children)))
        if cid in ("au_stale", "au_chain"):
            # The stale file says so; the calculated one does not.
            stale = cid == "au_stale"
            rows.append((f"{cid}_says_stale", stale, "forge calculate" in text, ans.get("is_valid") is False, ""))
        if cid == "au_included":
            src = by.get("@costs.c.unit_cost", {}).get("source")
            rows.append(("au_included_source", True, "costs.yaml" in text, bool(src) and "costs.yaml" in str(src), ""))
    return rows


# Where Forge differs from the figure here, the roadmap item that holds it.
HELD = {
    # E-INCLUDED-INPUTS-IN-VARIANCE-AND-COMPARE: the YAML report has no not_compared and no
    # unfavorable, no-direction or on-target count.
    **{f"v_not_compared_{n}": "E-INCLUDED-INPUTS-IN-VARIANCE-AND-COMPARE (CLI)" for n in NOT_COMPARED},
    **{f"v_count_{k}": "E-INCLUDED-INPUTS-IN-VARIANCE-AND-COMPARE (CLI)"
       for k in ("unfavorable", "no_direction", "on_target")},
    # E-INCLUDED-INPUTS-IN-VARIANCE-AND-COMPARE: the YAML report rounds variance_pct to 2 places.
    "v10_revenue.services_variance_pct": "E-INCLUDED-INPUTS-IN-VARIANCE-AND-COMPARE (CLI: 10.00)",
    "v10_revenue.licences_variance_pct": "E-INCLUDED-INPUTS-IN-VARIANCE-AND-COMPARE (CLI: 10.00)",
    # Found by this file (2026-12-08):
    "s_mode_lognormal": "M-PLAN-FIGURE-WORDS: Lognormal's plan is its mean, --help says likeliest",
    "be_exact_root_at_min": "E-BREAK-EVEN-ROOT-AT-A-BOUND",
    "be_linear_root_at_min": "E-BREAK-EVEN-ROOT-AT-A-BOUND",
    "be_step_jump_only": "E-BREAK-EVEN-UNCONVERGED-SAYS-FOUND (CLI)",
    "be_if_jump": "E-BREAK-EVEN-UNCONVERGED-SAYS-FOUND (CLI)",
    "be_exact_units_at_min": "E-BREAK-EVEN-ROOT-AT-A-BOUND",
    "be_quad_unbounded": "E-BREAK-EVEN-SEARCH-FROM-THE-INPUT",
    # Found by this file (2026-12-09):
    "gs_root_at_min": "E-BREAK-EVEN-ROOT-AT-A-BOUND (goal-seek shares the root finder)",
    "gs_flat_region_at_min": "E-BREAK-EVEN-ROOT-AT-A-BOUND (goal-seek shares the root finder)",
    "gs_quad_unbounded": "E-BREAK-EVEN-SEARCH-FROM-THE-INPUT (goal-seek shares the root finder)",
    "cmp_dear_included_row": "E-INCLUDED-INPUTS-IN-VARIANCE-AND-COMPARE",
    "gs_negative_value": "E-NEGATIVE-OPTION-VALUES (CLI)",
    "gs_negative_min": "E-NEGATIVE-OPTION-VALUES (CLI)",
    "be_negative_min": "E-NEGATIVE-OPTION-VALUES (CLI)",
    "gs_fixed_negative": "E-GOAL-SEEK-ROOT-OF-THE-OTHER-SIGN",
    "gs_tolerance_default": "E-BREAK-EVEN-UNCONVERGED-SAYS-FOUND (CLI; goal-seek shares the root finder)",
}


def judge(name, rows, check=None):
    bad = new = 0
    for row in rows:
        cid, want, got_cli, got_mcp, note = row[:5]
        if check or len(row) > 5:
            ok_cli, ok_mcp = row[5], row[6]
        else:
            ok_cli, ok_mcp = same(got_cli, want), same(got_mcp, want)
            if cid.startswith(("v_count", "v_not_compared")) and got_cli == "not in the YAML report":
                ok_cli = cid not in HELD  # held: judged by the MCP answer
        if ok_cli and ok_mcp:
            continue
        bad += 1
        held = HELD.get(cid)
        new += held is None
        print(f"{cid:44} want {str(want):22} CLI {str(got_cli):22} MCP {str(got_mcp):22} "
              f"{held or 'NEW'} {note[:160]}")
    print(f"== {name}: {len(rows)} cases, {bad} differ, {new} held by no item")
    return bad


def main():
    variance_files()
    with tempfile.TemporaryDirectory() as d:
        for f, text in FILES.items():
            with open(os.path.join(d, f), "w") as h:
                h.write(text)
        mcp = Mcp(d)
        judge("scenarios", run_scenarios(d, mcp))
        judge("variance", run_variance(d, mcp))
        judge("break-even", run_break_even(d, mcp), check=True)
        judge("goal-seek", run_goal_seek(d, mcp))
        judge("simulate --seek", run_seek(d, mcp))
        judge("compare", run_compare(d, mcp))
        judge("insights", run_insights(d, mcp))
        judge("audit", run_audit(d, mcp))


if __name__ == "__main__":
    main()
