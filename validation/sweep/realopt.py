"""forge real-options at its edges, each value against a closed form or a tree
built here (AU-MAP-OTHER-ANALYSES).

    FORGE=../../target/release/forge python3 -I realopt.py

What each kind is, by the textbooks (Trigeorgis 1996, ch. 5; Hull, ch. 13
and 17), and as docs/FEATURES.md and docs/architecture/ADR-020 describe it:

- defer: a call on the project's value V, struck at the cost to build it,
  that lives as long as the wait allowed (max_deferral, within time_horizon);
- expand by a factor x at a cost I: a call on (x - 1) V struck at I;
- contract to a share c of the project, saving S: a put on (1 - c) V struck
  at S (the saving is written as exercise_cost);
- abandon for a salvage value A: a put on V struck at A;

each living time_horizon unless said. method: black_scholes values the
European option (Merton's formula with the dividend yield q); binomial
values the American option on a Cox-Ross-Rubinstein tree of binomial_steps
steps (u = exp(sigma sqrt(dt)), d = 1 / u, p = (exp((r - q) dt) - d) /
(u - d)), the tree written below; monte_carlo is that tree with 200 steps
(docs/FEATURES.md). A tree of the same steps must agree to 1E-9, and
QuantLib's analytic engine is a second judge of each Black-Scholes value.
Where the tree's p leaves [0, 1] (sigma sqrt(dt) below |r - q| dt) the tree
models nothing, and the judge is the American value it should converge to:
the deterministic one at a volatility of 1E-4, QuantLib's finite differences
(2,000 by 2,000) otherwise, within 1% of the project's value.

At zero volatility or at expiry there is no chance: the European value is
max(+-(V e^(-qT) - K e^(-rT)), 0), and the American value the best of
exercising at each time, worked out below.

Needs QuantLib (pip install QuantLib).
"""
import math, os, subprocess, sys, tempfile
import numpy as np
import yaml
import QuantLib as ql
from scipy.stats import norm

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import FORGE

# What a difference is held by, until its item is done
HELD = {
    "E-REAL-OPTIONS-TREE-PROBABILITY": "the tree's probability leaves [0, 1] at a low volatility or few steps",
    "E-REAL-OPTIONS-VALID-INPUTS-REFUSED": "a negative rate, zero volatility, expiry and a volatility over 200% refused",
    "E-REAL-OPTIONS-NONSENSE-VALUED": "NaN, inputs no option has, and missing inputs valued in silence",
    "E-REAL-OPTIONS-ABANDON-TRIGGER": "the abandon rule of thumb abandons above the salvage",
}


# ---------------------------------------------------------------- the judges
def european(S, K, r, q, s, T, call):
    """Merton's formula; the deterministic limit at zero volatility or time."""
    if s == 0 or T == 0:
        f = S * math.exp(-q * T) - K * math.exp(-r * T)
        return max(f if call else -f, 0.0)
    d1 = (math.log(S / K) + (r - q + s * s / 2) * T) / (s * math.sqrt(T)) if K > 0 else math.inf
    d2 = d1 - s * math.sqrt(T)
    if call:
        return S * math.exp(-q * T) * norm.cdf(d1) - K * math.exp(-r * T) * norm.cdf(d2)
    return K * math.exp(-r * T) * norm.cdf(-d2) - S * math.exp(-q * T) * norm.cdf(-d1)


def crr(S, K, r, q, s, T, n, call, american=True):
    """The textbook Cox-Ross-Rubinstein tree of n steps."""
    if T == 0:
        return max((S - K) if call else (K - S), 0.0)
    dt = T / n
    u = math.exp(s * math.sqrt(dt))
    d = 1 / u
    p = (math.exp((r - q) * dt) - d) / (u - d)
    disc = math.exp(-r * dt)
    j = np.arange(n + 1)
    st = S * u ** (n - j) * d ** j
    v = np.maximum(st - K, 0) if call else np.maximum(K - st, 0)
    for i in range(n - 1, -1, -1):
        st = S * u ** (i - np.arange(i + 1)) * d ** np.arange(i + 1)
        v = disc * (p * v[:-1] + (1 - p) * v[1:])
        if american:
            v = np.maximum(v, st - K if call else K - st)
    return float(v[0])


def quantlib(S, K, r, q, s, T, call, american):
    """QuantLib's value: analytic for the European, finite differences for the American."""
    today = ql.Date(1, 1, 2026)
    ql.Settings.instance().evaluationDate = today
    dc = ql.Actual365Fixed()
    days = round(T * 365)
    expiry = today + days
    Tq = days / 365
    payoff = ql.PlainVanillaPayoff(ql.Option.Call if call else ql.Option.Put, K)
    ex = ql.AmericanExercise(today, expiry) if american else ql.EuropeanExercise(expiry)
    opt = ql.VanillaOption(payoff, ex)
    proc = ql.BlackScholesMertonProcess(
        ql.QuoteHandle(ql.SimpleQuote(S)),
        ql.YieldTermStructureHandle(ql.FlatForward(today, q, dc, ql.Continuous)),
        ql.YieldTermStructureHandle(ql.FlatForward(today, r, dc, ql.Continuous)),
        ql.BlackVolTermStructureHandle(ql.BlackConstantVol(today, ql.NullCalendar(), s, dc)))
    opt.setPricingEngine(ql.FdBlackScholesVanillaEngine(proc, 2000, 2000) if american
                         else ql.AnalyticEuropeanEngine(proc))
    return opt.NPV(), Tq


def tree_is_a_probability(s, r, q, T, n):
    """p in [0, 1]: otherwise the tree is no model of anything (sigma sqrt(dt) below |r - q| dt)."""
    if T == 0:
        return True
    dt = T / n
    u = math.exp(s * math.sqrt(dt))
    p = (math.exp((r - q) * dt) - 1 / u) / (u - 1 / u)
    return 0 <= p <= 1


def american_deterministic(S, K, r, q, T, call):
    """Zero volatility: the best of exercising at t in [0, T], in today's money."""
    ts = np.linspace(0, T, 200001)
    f = S * np.exp(-q * ts) - K * np.exp(-r * ts)
    return float(max(0.0, (f if call else -f).max()))


def spec(kind, o, S):
    """The option a kind is: (underlying, strike, call)."""
    if kind == "defer":
        return S, o.get("exercise_cost", 0), True
    if kind == "expand":
        return (o.get("expansion_factor", 1.5) - 1) * S, o.get("exercise_cost", 0), True
    if kind == "contract":
        return (1 - o.get("contraction_factor", 0.5)) * S, abs(o.get("exercise_cost", 0)), False
    return S, o.get("salvage_value", 0), False


# --------------------------------------------------------------- the command
class Run:
    def __init__(self, tmp):
        self.tmp, self.n = tmp, 0

    def value(self, method, und, options, extra=None):
        """Forge's -o, read back, or None and the last line it printed."""
        self.n += 1
        body = {"name": "t", "method": method, "underlying": und, "options": options, **(extra or {})}
        y = os.path.join(self.tmp, f"m{self.n}.yaml")
        with open(y, "w") as f:
            f.write('_forge_version: "5.1.0"\n' + yaml.safe_dump({"real_options": body}, sort_keys=False))
        out = y + ".out.yaml"
        r = subprocess.run([FORGE, "real-options", y, "-o", out], capture_output=True, text=True)
        if r.returncode or not os.path.exists(out):
            return None, (r.stdout + r.stderr).strip().splitlines()[-1]
        with open(out) as f:
            return yaml.safe_load(f), r.stdout


def close(a, b, rel=1e-9, ab=1e-9):
    return abs(a - b) <= max(ab, rel * max(abs(a), abs(b)))


UNDERLYINGS = {
    "atm": dict(current_value=100, volatility=0.2, risk_free_rate=0.05, time_horizon=1),
    "yield": dict(current_value=100, volatility=0.3, risk_free_rate=0.05, time_horizon=3, dividend_yield=0.02),
    "deep_in_call": dict(current_value=1000, volatility=0.25, risk_free_rate=0.04, time_horizon=2),
    "deep_in_put": dict(current_value=10, volatility=0.25, risk_free_rate=0.04, time_horizon=2),
    "near_zero_vol": dict(current_value=100, volatility=0.0001, risk_free_rate=0.05, time_horizon=1, dividend_yield=0.08),
    "highest_vol_long": dict(current_value=100, volatility=2.0, risk_free_rate=0.03, time_horizon=30),
    "zero_rate": dict(current_value=100, volatility=0.2, risk_free_rate=0, time_horizon=1),
    "rate_100pct": dict(current_value=100, volatility=0.2, risk_free_rate=1.0, time_horizon=1),
    "low_vol_long": dict(current_value=100, volatility=0.01, risk_free_rate=0.05, time_horizon=10),
    "short": dict(current_value=100, volatility=0.2, risk_free_rate=0.05, time_horizon=0.01),
    "millions": dict(current_value=12_000_000, volatility=0.3, risk_free_rate=0.05, time_horizon=3, dividend_yield=0.02),
}


def options_for(S, T):
    k = S
    return [
        dict(type="defer", name="defer_whole", max_deferral=T, exercise_cost=k),
        dict(type="defer", name="defer_half", max_deferral=T / 2, exercise_cost=k),
        dict(type="defer", name="defer_now", max_deferral=0, exercise_cost=0.9 * k),
        dict(type="defer", name="defer_past_horizon", max_deferral=T * 2, exercise_cost=k),
        dict(type="expand", name="expand_double", expansion_factor=2, exercise_cost=k),
        dict(type="expand", name="expand_default", exercise_cost=0.4 * k),
        dict(type="expand", name="expand_by_one", expansion_factor=1, exercise_cost=0.1 * k),
        dict(type="contract", name="contract_fifth", contraction_factor=0.8, exercise_cost=0.3 * k),
        dict(type="contract", name="contract_default", exercise_cost=0.6 * k),
        dict(type="abandon", name="abandon_at", salvage_value=k),
        dict(type="abandon", name="abandon_low", salvage_value=0.6 * k),
        dict(type="abandon", name="abandon_high", salvage_value=1.5 * k),
    ]


def life(o, T):
    return min(max(o.get("max_deferral", 0), 0), T) if o["type"] == "defer" else T


def values(run, report):
    """Every kind on every underlying, by each method."""
    for uname, u in UNDERLYINGS.items():
        S, s, r, T = u["current_value"], u["volatility"], u["risk_free_rate"], u["time_horizon"]
        q = u.get("dividend_yield", 0)
        opts = options_for(S, T)
        for method, steps in (("black_scholes", None), ("binomial", 1), ("binomial", 2), ("binomial", None),
                              ("binomial", 500), ("monte_carlo", None)):
            extra = {"binomial_steps": steps} if steps else None
            n = 200 if method == "monte_carlo" else (steps or 100)
            out, msg = run.value(method, u, opts, extra)
            tag = f"{uname} {method}{'' if steps is None else ' ' + str(steps)}"
            if out is None:
                report(f"{tag}: refused", msg, "values")
                continue
            for o in opts:
                under, K, call = spec(o["type"], o, S)
                t = life(o, T)
                got = out["options"][o["name"]]["value"]
                if method == "black_scholes":
                    want = european(under, K, r, q, s, t, call) if under > 0 else (max(K * math.exp(-r * t), 0) if not call else 0.0)
                    report(f"{tag} {o['name']}", got, want, rel=1e-9, ab=1e-9 * S)
                    if under > 0 and t > 0 and K > 0:
                        ql_v, tq = quantlib(under, K, r, q, s, t, call, False)
                        if abs(tq - t) < 1e-12:
                            report(f"{tag} {o['name']} (QuantLib analytic)", got, ql_v, rel=1e-7, ab=1e-7 * S)
                elif under <= 0:
                    report(f"{tag} {o['name']}", got, K if not call else 0.0, rel=1e-9, ab=1e-9 * S)
                elif tree_is_a_probability(s, r, q, t, n):
                    report(f"{tag} {o['name']}", got, crr(under, K, r, q, s, t, n, call), rel=1e-9, ab=1e-9 * S)
                else:
                    # No tree: the converged American value (deterministic at sigma 1E-4,
                    # QuantLib's finite differences otherwise), within 1% of S
                    want = (american_deterministic(under, K, r, q, t, call) if s < 0.001
                            else quantlib(under, K, r, q, s, t, call, True)[0])
                    report(f"{tag} {o['name']} (p outside [0, 1])", got, want, "E-REAL-OPTIONS-TREE-PROBABILITY",
                           rel=0, ab=1e-2 * S)


def zero_life(run, report):
    """At expiry (a defer of no wait) and at a volatility near zero, by hand."""
    u = dict(current_value=100, volatility=0.0001, risk_free_rate=0.05, time_horizon=1, dividend_yield=0.08)
    S, r, q, T = 100, 0.05, 0.08, 1
    for K in (90, 100, 110):
        opts = [dict(type="defer", name="d", max_deferral=1, exercise_cost=K),
                dict(type="abandon", name="a", salvage_value=K)]
        for method in ("black_scholes", "binomial"):
            out, msg = run.value(method, u, opts, {"binomial_steps": 1000} if method == "binomial" else None)
            if out is None:
                report(f"near zero vol K={K} {method}: refused", msg, "values")
                continue
            for name, call in (("d", True), ("a", False)):
                want = european(S, K, r, q, 0, T, call) if method == "black_scholes" else american_deterministic(S, K, r, q, T, call)
                # a volatility of 1E-4 moves a value by at most about S * 1E-4
                hold = None if method == "black_scholes" else "E-REAL-OPTIONS-TREE-PROBABILITY"
                report(f"near zero vol K={K} {method} {name}", out["options"][name]["value"], want, hold, rel=0, ab=0.02)


def decisions(run, report):
    """traditional_npv: the project value with each option, the best one, the decision."""
    u = UNDERLYINGS["atm"]
    opts = [dict(type="defer", name="wait", max_deferral=1, exercise_cost=100),
            dict(type="expand", name="grow", expansion_factor=1.2, exercise_cost=30),
            dict(type="abandon", name="quit", salvage_value=80)]
    for npv in (5.0, -20.0, -60.0):
        out, msg = run.value("black_scholes", u, opts, {"traditional_npv": npv})
        if out is None:
            report(f"npv {npv}: refused", msg, "values")
            continue
        v = {}
        for o in opts:
            under, K, call = spec(o["type"], o, 100)
            v[o["name"]] = european(under, K, 0.05, 0, 0.2, 1, call)
        proj = {k: (x if k == "wait" else npv + x) for k, x in v.items()}
        for k in v:
            report(f"npv {npv} {k} project_value", out["options"][k].get("project_value"), proj[k])
        best = max(proj, key=proj.get)
        report(f"npv {npv} best_option", out.get("best_option"), best)
        report(f"npv {npv} project_value_with_options", out.get("project_value_with_options"), proj[best])
        dec = out.get("decision", "")
        # A project worth less than nothing with its best option is not accepted
        report(f"npv {npv} decision accepts only a positive value", dec.startswith("ACCEPT"), proj[best] > 0)


def refusals(run, report):
    """What is valid must be valued, and what is not refused, never NaN."""
    u = UNDERLYINGS["atm"]
    d = [dict(type="defer", name="d", max_deferral=1, exercise_cost=100),
         dict(type="abandon", name="a", salvage_value=100)]
    # Valid inputs, valued by the formulas above
    for label, ch in (("negative rate", dict(risk_free_rate=-0.01)), ("zero volatility", dict(volatility=0)),
                      ("at expiry", dict(time_horizon=0)), ("volatility 250%", dict(volatility=2.5))):
        uu = {**u, **ch}
        for method in ("black_scholes", "binomial"):
            out, msg = run.value(method, uu, d)
            S, s, r, T = uu["current_value"], uu["volatility"], uu["risk_free_rate"], uu["time_horizon"]
            for o in d:
                under, K, call = spec(o["type"], o, S)
                if method == "black_scholes":
                    want = european(under, K, r, 0, s, T, call)
                elif s == 0:
                    want = american_deterministic(under, K, r, 0, T, call)
                else:
                    want = crr(under, K, r, 0, s, T, 100, call)
                got = msg if out is None else out["options"][o["name"]]["value"]
                report(f"{label} {method} {o['name']}", got, want, "E-REAL-OPTIONS-VALID-INPUTS-REFUSED")
    # Inputs no option has: refused, not valued
    bad = (("expansion_factor below 1", dict(type="expand", name="x", expansion_factor=0.5, exercise_cost=10)),
           ("contraction_factor above 1", dict(type="contract", name="x", contraction_factor=1.5, exercise_cost=10)),
           ("negative salvage", dict(type="abandon", name="x", salvage_value=-5)),
           ("negative wait", dict(type="defer", name="x", max_deferral=-1, exercise_cost=100)),
           ("negative cost", dict(type="defer", name="x", max_deferral=1, exercise_cost=-100)),
           ("defer without a cost", dict(type="defer", name="x", max_deferral=1)),
           ("abandon without a salvage", dict(type="abandon", name="x")),
           ("contract without a saving", dict(type="contract", name="x", contraction_factor=0.8)),
           ("defer without a wait", dict(type="defer", name="x", exercise_cost=100)))
    for label, o in bad:
        for method in ("black_scholes", "binomial"):
            out, msg = run.value(method, u, [o])
            got = "refused" if out is None else out["options"]["x"]["value"]
            report(f"{label} {method}", got, "refused", "E-REAL-OPTIONS-NONSENSE-VALUED")
    # Two options of one name: both kept, or refused
    two = [dict(type="defer", name="same", max_deferral=1, exercise_cost=100),
           dict(type="abandon", name="same", salvage_value=100)]
    out, msg = run.value("black_scholes", u, two)
    got = "refused" if out is None else len(out["options"])
    report("two options of one name", got, "refused or 2", "E-REAL-OPTIONS-NONSENSE-VALUED" if got == 1 else None)


def triggers(run, report):
    """The abandon rule of thumb must not abandon a project worth more than its salvage."""
    out, _ = run.value("binomial", UNDERLYINGS["atm"], [dict(type="abandon", name="a", salvage_value=100)])
    trig = out["options"]["a"]["optimal_trigger"]
    level = float(trig.split("$")[1].replace(",", ""))
    # the trigger is right at $100 or below; above it, it is the held item's
    report("abandon trigger at or below the salvage", trig if level > 100 else "at or below $100",
           "at or below $100", "E-REAL-OPTIONS-ABANDON-TRIGGER")


def main():
    differ, held, count = [], [], [0]

    def report(name, got, want, hold=None, rel=1e-9, ab=1e-9):
        count[0] += 1
        num = lambda v: isinstance(v, (int, float)) and not isinstance(v, bool)
        if want == "refused or 2":
            same = got in ("refused", 2)
        elif num(got) and num(want):
            same = close(got, want, rel, ab)
        else:
            same = got == want
        if not same:
            (held if hold in HELD else differ).append((name, got, want, hold))

    with tempfile.TemporaryDirectory() as tmp:
        run = Run(tmp)
        for check in (values, zero_life, decisions, refusals, triggers):
            check(run, report)
    for name, got, want, item in held:
        print(f"held  {name}: Forge {got}, outside {want}  ({HELD[item]})")
    for name, got, want, item in differ:
        print(f"NEW   {name}: Forge {got}, outside {want}" + (f"  [{item}]" if item and item != "values" else ""))
    print(f"{count[0]} checks: {count[0] - len(held) - len(differ)} agree, {len(held)} held, {len(differ)} new")
    # --fail: exit 1 when a difference is held by no item
    sys.exit(1 if differ and "--fail" in sys.argv[1:] else 0)


if __name__ == "__main__":
    main()
