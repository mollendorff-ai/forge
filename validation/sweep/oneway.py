"""forge tornado and forge sensitivity at their edges, each figure from the
model's formula worked by hand (AU-MAP-OTHER-ANALYSES).

    FORGE=../../target/release/forge python3 -I oneway.py

Tornado, as forge tornado --help and docs/FEATURES.md define it: each input is
moved to its low and then its high value while every other keeps the model's
own value (the base, not the middle of the range); swing is the output at the
high less the output at the low, abs_swing its size, the bars ordered by
abs_swing, largest first, and total_variance the sum of the abs_swings.

Sensitivity, as forge sensitivity --help defines it: start,end,step gives
start, start + step, ... up to end (0.01,0.15,0.02 is 0.01, 0.03, ..., 0.15),
each the output of the model with that one input (two, for --vary2: a row
for each value of the first, a column for each of the second) changed.

Each model is linear in each input, so its figures are written by hand here,
or has one interaction (x * y), or is a chain through a table column; the
values of a range are start + k step (R's seq()), never a running sum, so
0.1,0.3,0.1 is 0.1, 0.2, 0.3 and 0,1,0.3 is 0, 0.3, 0.6, 0.9.
"""
import json, os, subprocess, sys, tempfile
import yaml

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import FORGE

# What a difference is held by, until its item is done
HELD = {
    "E-ANALYSIS-MESSAGES-NAME-THE-PLACE": "a --vary or a tornado input that names a formula replaces it in silence",
    "E-SENSITIVITY-INPUT-TWICE": "an input named twice, and --vary2 without --range2, answered in silence",
}

MODEL = """_forge_version: "5.1.0"
inp:
  x: 1
  y: 2
  z: 4
  big: 1000000000000000
  r: 0.08
t:
  k: [1, 2, 3]
  rev: "=t.k * inp.x * 100"
out:
  lin: {formula: "=3 * inp.x - 2 * inp.y + 0.5 * inp.z + 10"}
  prod: {formula: "=inp.x * inp.y"}
  chain: {formula: "=SUM(t.rev) - inp.z"}
  big_plus: {formula: "=inp.big + inp.x"}
  npv: {formula: "=NPV(inp.r, 100, 100, 100)"}
  inverse: {formula: "=1 / inp.x"}
  square: {formula: "=inp.x ^ 2"}
  fx: {formula: "=inp.x * 3"}
"""
# Only the --plan cases have an uncertain input: without --plan it is refused
UNCERTAIN = """unc:
  plan: {formula: "=MC.Triangular(1, 4, 10)"}
up:
  at_plan: {formula: "=unc.plan * 2 + inp.x"}
"""

BASE = dict(x=1, y=2, z=4, big=10**15, r=0.08, plan=4)
F = {
    "lin": lambda v: 3 * v["x"] - 2 * v["y"] + 0.5 * v["z"] + 10,
    "prod": lambda v: v["x"] * v["y"],
    "chain": lambda v: 600 * v["x"] - v["z"],
    "big_plus": lambda v: v["big"] + v["x"],
    "npv": lambda v: sum(100 / (1 + v["r"]) ** k for k in (1, 2, 3)),
    "square": lambda v: v["x"] ** 2,
    "at_plan": lambda v: v["plan"] * 2 + v["x"],
}


class Run:
    def __init__(self, tmp):
        self.tmp, self.n = tmp, 0

    def file(self, extra=""):
        self.n += 1
        p = os.path.join(self.tmp, f"m{self.n}.yaml")
        with open(p, "w") as f:
            f.write(MODEL + extra)
        return p

    def tornado(self, output, inputs, *args):
        sec = yaml.safe_dump({"tornado": {"output": output, "inputs": inputs}}, sort_keys=False)
        y = self.file((UNCERTAIN if "at_plan" in output else "") + sec)
        out = y + ".out.yaml"
        r = subprocess.run([FORGE, "tornado", y, "-o", out, *args], capture_output=True, text=True)
        if r.returncode or not os.path.exists(out):
            return None, (r.stdout + r.stderr).strip().splitlines()[-1]
        with open(out) as f:
            return yaml.safe_load(f), r.stdout

    def sensitivity(self, *args):
        y = self.file(UNCERTAIN if "--plan" in args else "")
        r = subprocess.run([FORGE, "sensitivity", y, "--format", "json", *args], capture_output=True, text=True)
        if r.returncode:
            return None, (r.stdout + r.stderr).strip().splitlines()[-1]
        return json.loads(r.stdout), ""


def short(name):
    return name.split(".")[-1]


def tornado(run, report):
    cases = [
        ("linear", "out.lin", [dict(name="x", low=0, high=2), dict(name="inp.y", low=1, high=5), dict(name="z", low=-4, high=4)]),
        ("interaction", "out.prod", [dict(name="x", low=1, high=4), dict(name="y", low=0, high=10)]),
        ("chain through a column", "out.chain", [dict(name="x", low=0.5, high=1.5), dict(name="z", low=0, high=1000)]),
        ("base outside the range", "out.lin", [dict(name="x", low=5, high=7), dict(name="y", low=-3, high=-1)]),
        ("1E15 plus a unit", "out.big_plus", [dict(name="x", low=0, high=3)]),
        ("npv's rate", "out.npv", [dict(name="r", low=0.05, high=0.12)]),
        ("a U shape (swing 0 by definition)", "out.square", [dict(name="x", low=-2, high=2), dict(name="y", low=0, high=1)]),
    ]
    for label, output, inputs in cases:
        out, msg = run.tornado(output, inputs)
        if out is None:
            report(f"tornado {label}: refused", msg, "a value")
            continue
        f = F[short(output)]
        report(f"tornado {label} base_value", out["base_value"], f(BASE))
        bars = {short(b["input_name"]): b for b in out["bars"]}
        want_bars = []
        for i in inputs:
            n = short(i["name"])
            lo, hi = f({**BASE, n: i["low"]}), f({**BASE, n: i["high"]})
            b = bars.get(n)
            if b is None:
                report(f"tornado {label} {n}", "missing", "a bar")
                continue
            report(f"tornado {label} {n} output_at_low", b["output_at_low"], lo)
            report(f"tornado {label} {n} output_at_high", b["output_at_high"], hi)
            report(f"tornado {label} {n} swing", b["swing"], hi - lo)
            report(f"tornado {label} {n} abs_swing", b["abs_swing"], abs(hi - lo))
            report(f"tornado {label} {n} input_low, input_high", [b["input_low"], b["input_high"]], [i["low"], i["high"]])
            want_bars.append((abs(hi - lo), n))
        order = [short(b["input_name"]) for b in out["bars"]]
        sizes = [abs(b["output_at_high"] - b["output_at_low"]) for b in out["bars"]]
        report(f"tornado {label} order, largest first", sizes == sorted(sizes, reverse=True), True)
        report(f"tornado {label} total_variance", out["total_variance"], sum(s for s, _ in want_bars))
    # --output-var, --plan
    out, msg = run.tornado("out.lin", [dict(name="x", low=0, high=2)], "--output-var", "out.prod")
    report("tornado --output-var overrides", None if out is None else out["base_value"], F["prod"](BASE))
    out, msg = run.tornado("up.at_plan", [dict(name="x", low=0, high=2)])
    report("tornado of an uncertain model without --plan: refused", out is None, True)
    out, msg = run.tornado("up.at_plan", [dict(name="x", low=0, high=2)], "--plan")
    report("tornado --plan: Triangular(1, 4, 10) at its mode 4",
           None if out is None else [out["base_value"], out["bars"][0]["output_at_high"]], [F["at_plan"](BASE), F["at_plan"]({**BASE, "x": 2})])
    out, msg = run.tornado("up.at_plan", [dict(name="unc.plan", low=1, high=10)], "--plan")
    report("tornado --plan varying the MC input itself",
           None if out is None else [out["bars"][0]["output_at_low"], out["bars"][0]["output_at_high"]], [3, 21])
    # Refused, naming the reason
    for label, output, inputs, hold in (
        ("low equal to high", "out.lin", [dict(name="x", low=1, high=1)], None),
        ("low above high", "out.lin", [dict(name="x", low=2, high=0)], None),
        ("an input not in the model", "out.lin", [dict(name="nope", low=0, high=1)], None),
        ("an output not in the model", "out.nope", [dict(name="x", low=0, high=1)], None),
        ("no inputs", "out.lin", [], None),
        ("an input that is a formula", "out.lin", [dict(name="out.fx", low=0, high=1)], "E-ANALYSIS-MESSAGES-NAME-THE-PLACE"),
        ("the same input twice", "out.lin", [dict(name="x", low=0, high=1), dict(name="inp.x", low=0, high=2)], "E-SENSITIVITY-INPUT-TWICE"),
        ("an end the output cannot be calculated at (1 / 0)", "out.inverse", [dict(name="x", low=0, high=2)], "E-ANALYSIS-MESSAGES-NAME-THE-PLACE"),
    ):
        out, msg = run.tornado(output, inputs)
        report(f"tornado {label}", "refused" if out is None else "answered", "refused", hold)


def seq(start, end, step):
    n = int((end - start) / step + 1e-9)
    return [start + k * step for k in range(n + 1)]


def sensitivity(run, report):
    for label, var, rng, output in (
        ("help's example", "x", (0.01, 0.15, 0.02), "out.lin"),
        ("0.1 to 0.3 by 0.1 keeps its end", "x", (0.1, 0.3, 0.1), "out.lin"),
        ("0 to 1 by 0.3 stops at 0.9", "x", (0, 1, 0.3), "out.lin"),
        ("a step larger than the range", "x", (0, 1, 5), "out.lin"),
        ("one point", "x", (2, 2, 1), "out.lin"),
        ("negative values", "y", (-3, 3, 1.5), "out.lin"),
        ("a chain through a column", "x", (0, 2, 0.25), "out.chain"),
        ("1E15 plus a unit", "x", (0, 4, 1), "out.big_plus"),
        ("npv's rate", "r", (0, 0.2, 0.05), "out.npv"),
        ("a thousand points", "x", (0, 999, 1), "out.lin"),
    ):
        out, msg = run.sensitivity("--vary", var, "--range", ",".join(map(str, rng)), "--output-var", output)
        if out is None:
            report(f"sensitivity {label}: refused", msg, "a value")
            continue
        ent = out["data"]["OneVar"]["entries"]
        xs = seq(*rng)
        report(f"sensitivity {label} count", len(ent), len(xs))
        f = F[short(output)]
        for e, x in zip(ent, xs):
            report(f"sensitivity {label} input {x}", e["input"], x)
            report(f"sensitivity {label} output at {x}", e["output"], f({**BASE, var: x}))
    # Two at once: the interaction, row by the first, column by the second
    out, msg = run.sensitivity("--vary", "x", "--vary2", "y", "--range", "-1,2,1", "--range2", "0,10,2.5", "--output-var", "out.prod")
    if out is None:
        report("sensitivity 2D: refused", msg, "a value")
    else:
        tv = out["data"]["TwoVar"]
        rows, cols = seq(-1, 2, 1), seq(0, 10, 2.5)
        report("sensitivity 2D rows", tv["row_values"], rows)
        report("sensitivity 2D columns", tv["col_values"], cols)
        report("sensitivity 2D matrix", tv["matrix"], [[x * y for y in cols] for x in rows])
    out, msg = run.sensitivity("--vary", "x", "--range", "0,2,1", "--output-var", "up.at_plan", "--plan")
    report("sensitivity --plan", None if out is None else [e["output"] for e in out["data"]["OneVar"]["entries"]],
           [F["at_plan"]({**BASE, "x": x}) for x in (0, 1, 2)])
    # A range going down is R's seq(10, 0, -2): 10, 8, ..., 0, or refused; never empty
    out, msg = run.sensitivity("--vary", "x", "--range", "10,0,-2", "--output-var", "out.lin")
    got = "refused" if out is None else [e["input"] for e in out["data"]["OneVar"]["entries"]]
    report("sensitivity 10,0,-2", got if got in ("refused", [10, 8, 6, 4, 2, 0]) else got, got if got in ("refused", [10, 8, 6, 4, 2, 0]) else "refused or 10, 8, ..., 0")
    for label, args, hold in (
        ("a step of 0", ("--vary", "x", "--range", "0,1,0", "--output-var", "out.lin"), None),
        ("start above end, step up", ("--vary", "x", "--range", "1,0,0.5", "--output-var", "out.lin"), None),
        ("two numbers", ("--vary", "x", "--range", "0,1", "--output-var", "out.lin"), None),
        ("an input not in the model", ("--vary", "nope", "--range", "0,1,1", "--output-var", "out.lin"), None),
        ("a formula as the input", ("--vary", "out.fx", "--range", "0,1,1", "--output-var", "out.lin"), "E-ANALYSIS-MESSAGES-NAME-THE-PLACE"),
        ("--vary2 without --range2", ("--vary", "x", "--vary2", "y", "--range", "0,1,1", "--output-var", "out.lin"), "E-SENSITIVITY-INPUT-TWICE"),
        ("the same input twice", ("--vary", "x", "--vary2", "inp.x", "--range", "0,1,1", "--range2", "5,6,1", "--output-var", "out.lin"), "E-SENSITIVITY-INPUT-TWICE"),
        ("a step of NaN", ("--vary", "x", "--range", "0,1,NaN", "--output-var", "out.lin"), None),
    ):
        out, msg = run.sensitivity(*args)
        report(f"sensitivity {label}", "refused" if out is None else "answered", "refused", hold)
    # An end the output cannot be calculated at: the point says so, the others are kept
    out, msg = run.sensitivity("--vary", "x", "--range", "-1,1,1", "--output-var", "out.inverse")
    if out is None:
        report("sensitivity 1 / x through 0: refused", msg, "the two other points")
    else:
        ent = out["data"]["OneVar"]["entries"]
        report("sensitivity 1 / x through 0", [(e["input"], e["output"], e["error"] is not None) for e in ent],
               [(-1, -1, False), (0, None, True), (1, 1, False)])


def main():
    differ, held, count = [], [], [0]

    def close(a, b):
        num = lambda v: isinstance(v, (int, float)) and not isinstance(v, bool)
        if num(a) and num(b):
            return abs(a - b) <= 1e-12 * max(1.0, abs(a), abs(b))
        if isinstance(a, (list, tuple)) and isinstance(b, (list, tuple)):
            return len(a) == len(b) and all(close(x, y) for x, y in zip(a, b))
        return a == b

    def report(name, got, want, hold=None):
        count[0] += 1
        if not close(got, want):
            (held if hold in HELD else differ).append((name, got, want, hold))

    with tempfile.TemporaryDirectory() as tmp:
        run = Run(tmp)
        tornado(run, report)
        sensitivity(run, report)
    for name, got, want, item in held:
        print(f"held  {name}: Forge {got}, outside {want}  ({item})")
    for name, got, want, _ in differ:
        print(f"NEW   {name}: Forge {got}, outside {want}")
    print(f"{count[0]} checks: {count[0] - len(held) - len(differ)} agree, {len(held)} held, {len(differ)} new")
    # --fail: exit 1 when a difference is held by no item
    sys.exit(1 if differ and "--fail" in sys.argv[1:] else 0)


if __name__ == "__main__":
    main()
