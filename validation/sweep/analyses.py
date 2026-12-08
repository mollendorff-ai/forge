"""forge scenarios, forge variance and forge break-even, each case with its
figure worked by hand or by R (roadmap AU-MAP-SCENARIOS-VARIANCE-BREAKEVEN).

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
import json, os, re, shutil, subprocess, sys, tempfile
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
    if isinstance(a, str) or isinstance(b, str) or isinstance(a, list) or a is None or b is None:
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
}


def judge(name, rows, check=None):
    bad = new = 0
    for row in rows:
        cid, want, got_cli, got_mcp, note = row[:5]
        if check:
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


if __name__ == "__main__":
    main()
