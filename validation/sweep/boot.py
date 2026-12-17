"""forge bootstrap at its edges, each figure checked exactly on the run's own
resamples and the resamples against every resample there is
(AU-MAP-OTHER-ANALYSES).

    FORGE=../../target/release/forge python3 -I boot.py

forge bootstrap -o writes each resample's statistic (distribution:), so each
figure it prints must follow from them exactly: the bootstrap mean, the
standard error (R's sd(), n - 1), the bias (the mean less the original
estimate), and each interval by its method, as R's boot.ci and Efron and
Tibshirani (1993, ch. 13 and 14) define them: percentile, the quantiles at
(1 - level) / 2 and (1 + level) / 2; basic, twice the estimate less those,
swapped; BCa, the quantiles at Phi(z0 + (z0 + z) / (1 - a (z0 + z))), with
z0 = Phi^-1(share of resamples below the estimate) and a from the jackknife,
sum((m - t_i)^3) / (6 sum((m - t_i)^2)^1.5). Which order statistic stands for
a quantile differs between programs (R's boot interpolates between those at
(B + 1) p, type 7 at (B - 1) p + 1): a bound agrees when it lies within two
order statistics of those. A resample whose statistic equals the estimate is
counted below it or not as float rounding falls, in Forge as in R's boot
(sum(t < t0)), so a BCa bound agrees when its level lies between the two
counts. With no resample below the estimate (a minimum) z0 is minus
infinity and there is no BCa interval: a refusal.

The samples are small enough that every resample can be written out (n^n
ordered draws, each as likely), so the resamples Forge drew are checked
against that exact distribution (Kolmogorov-Smirnov at 1%, its bound made
wider by nothing), and the original estimate against the definition of each
statistic: mean, median, std and var with n - 1 (as R's sd and var, Excel's
STDEV.S and VAR.S), min, max, and percentile as PERCENTILE.INC (R type 7).
"""
import itertools, math, os, statistics, subprocess, sys, tempfile
import numpy as np
import yaml
from scipy.stats import norm

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import FORGE

# What a difference is held by, until its item is done
HELD = {"E-BOOTSTRAP-PERCENTILE-ENDS": "percentile 0 and 100 refused; percentile_value defaulted or ignored in silence"}


def stat(name, xs, p=None):
    x = sorted(xs)
    n = len(x)
    if name == "mean":
        return sum(x) / n
    if name == "median":
        return statistics.median(x)
    if name == "std":
        return statistics.stdev(x) if n > 1 else float("nan")
    if name == "var":
        return statistics.variance(x) if n > 1 else float("nan")
    if name == "min":
        return x[0]
    if name == "max":
        return x[-1]
    h = (n - 1) * p / 100
    lo = math.floor(h)
    return x[lo] + (h - lo) * (x[min(lo + 1, n - 1)] - x[lo])


def exact(name, data, p=None):
    """Every ordered resample, each as likely: the sorted values of the statistic."""
    return np.sort([stat(name, t, p) for t in itertools.product(data, repeat=len(data))])


def order_bounds(d, q):
    """The order statistics either side of the quantile q of the sorted d, by both conventions."""
    b = len(d)
    idx = [(b + 1) * q, (b - 1) * q + 1]
    lo = min(d[max(0, min(b - 1, math.floor(i) - 3))] for i in idx)
    hi = max(d[max(0, min(b - 1, math.ceil(i) + 1))] for i in idx)
    return lo, hi


def jackknife_a(name, data, p):
    n = len(data)
    t = [stat(name, data[:i] + data[i + 1:], p) for i in range(n)]
    m = sum(t) / n
    num = sum((m - ti) ** 3 for ti in t)
    den = 6 * sum((m - ti) ** 2 for ti in t) ** 1.5
    return num / den if den else 0.0


class Run:
    def __init__(self, tmp):
        self.tmp, self.n = tmp, 0

    def boot(self, body, *args):
        self.n += 1
        y = os.path.join(self.tmp, f"b{self.n}.yaml")
        with open(y, "w") as f:
            f.write('_forge_version: "5.1.0"\n' + yaml.safe_dump({"bootstrap": body}, sort_keys=False))
        out = y + ".out.yaml"
        r = subprocess.run([FORGE, "bootstrap", y, "-o", out, *args], capture_output=True, text=True)
        if r.returncode or not os.path.exists(out):
            return None, (r.stdout + r.stderr).strip().splitlines()[-1] if (r.stdout + r.stderr).strip() else "exit 0, no file"
        with open(out) as f:
            return yaml.safe_load(f), r.stdout


DATA = {
    "four": [1, 2, 4, 9],
    "skewed_negative": [-3, -1, 0, 0.5, 12],
    "two": [10, 20],
    "ties": [2, 2, 2, 5, 5],
    "help_six": [0.05, -0.02, 0.08, 0.03, -0.05, 0.12],
}
STATS = (("mean", None), ("median", None), ("std", None), ("var", None), ("min", None), ("max", None),
         ("percentile", 90), ("percentile", 25))
LEVELS = [0.9, 0.95, 0.5]
B = 40000


def figures(run, report):
    for dname, data in DATA.items():
        for sname, p in STATS:
            ex = exact(sname, data, p)
            t0 = stat(sname, data, p)
            for method in ("percentile", "basic", "bca"):
                body = dict(iterations=B, confidence_levels=LEVELS, seed=11, data=data, statistic=sname, method=method)
                if p is not None:
                    body["percentile_value"] = p
                tag = f"{dname} {sname}{p or ''} {method}"
                out, msg = run.boot(body)
                tol = 1e-9 * max(1.0, abs(t0))
                if method == "bca" and np.mean(ex < t0 - tol) == 0:
                    # z0 = Phi^-1(0): no resample below the estimate, no interval
                    report(f"{tag}: refused (no resample below the estimate)", out is None, True)
                    continue
                if out is None:
                    report(f"{tag}: refused", msg, "a value")
                    continue
                d = np.sort(np.array(out["distribution"], dtype=float))
                if method == "percentile":
                    report(f"{tag} original_estimate", out["original_estimate"], t0)
                    report(f"{tag} resamples", len(d), B)
                    report(f"{tag} bootstrap_mean", out["bootstrap_mean"], float(d.mean()))
                    report(f"{tag} std_error (n - 1)", out["bootstrap_std_error"], float(d.std(ddof=1)))
                    report(f"{tag} bias", out["bias"], float(d.mean()) - t0)
                    # The draws against every resample there is
                    r12 = np.vectorize(lambda v: float(f"{v:.12g}"))
                    ex12, d12 = r12(ex), r12(d)
                    grid = np.union1d(ex12, d12)
                    f_ex = np.searchsorted(ex12, grid, side="right") / len(ex)
                    f_d = np.searchsorted(d12, grid, side="right") / len(d)
                    ks = float(np.max(np.abs(f_ex - f_d)))
                    report(f"{tag} resamples drawn as the exact bootstrap (KS {ks:.4f})", ks <= 1.63 / math.sqrt(B), True)
                for ci in out["confidence_intervals"]:
                    lv = ci["level"]
                    a1, a2 = (1 - lv) / 2, (1 + lv) / 2
                    if method == "bca":
                        # A resample equal to the estimate may be counted below it or
                        # not: float rounding decides it, in Forge as in R's boot
                        tol = 1e-9 * max(1.0, abs(t0))
                        shares = (float(np.mean(d < t0 - tol)), float(np.mean(d <= t0 + tol)))
                        a = jackknife_a(sname, data, p)
                        if math.isnan(a):
                            continue  # the jackknife is undefined (std of one value): not judged
                        bands = []
                        for alpha in (a1, a2):
                            z = norm.ppf(alpha)
                            ends = []
                            for share in shares:
                                z0 = norm.ppf(min(max(share, 1e-300), 1 - 1e-16))
                                ends.append(float(norm.cdf(z0 + (z0 + z) / (1 - a * (z0 + z)))))
                            bands.append((min(ends), max(ends)))
                        (l0, l1), (u0, u1) = bands
                        lo_b = (order_bounds(d, l0)[0], order_bounds(d, l1)[1])
                        hi_b = (order_bounds(d, u0)[0], order_bounds(d, u1)[1])
                    else:
                        lo_b, hi_b = order_bounds(d, a1), order_bounds(d, a2)
                    if method == "basic":
                        want_lo = (2 * t0 - hi_b[1], 2 * t0 - hi_b[0])
                        want_hi = (2 * t0 - lo_b[1], 2 * t0 - lo_b[0])
                    else:
                        want_lo, want_hi = lo_b, hi_b
                    for side, got, (w0, w1) in (("lower", ci["lower"], want_lo), ("upper", ci["upper"], want_hi)):
                        ok = w0 - 1e-12 <= got <= w1 + 1e-12
                        report(f"{tag} {lv} {side}", got if not ok else "within", "within" if ok else f"[{w0}, {w1}]")


def edges(run, report):
    base = dict(iterations=2000, confidence_levels=[0.9], seed=1, data=[1, 2, 4, 9], statistic="mean")
    # What is valid must answer
    for label, ch, want in (
        ("all equal", dict(data=[3, 3, 3]), 3.0),
        ("percentile 0 is the min", dict(statistic="percentile", percentile_value=0), 1.0),
        ("percentile 100 is the max", dict(statistic="percentile", percentile_value=100), 9.0),
        ("level 0.999", dict(confidence_levels=[0.999]), 4.0),
    ):
        out, msg = run.boot({**base, **ch})
        report(f"edge {label}", msg if out is None else out["original_estimate"], want,
               "E-BOOTSTRAP-PERCENTILE-ENDS" if label.startswith("percentile") else None)
        if out is not None and label.startswith("all equal"):
            for ci in out["confidence_intervals"]:
                report(f"edge {label} interval", [ci["lower"], ci["upper"]], [want, want])
    # What no bootstrap has must be refused, not answered
    for label, ch in (
        ("no data", dict(data=[])),
        ("one value (every resample is it)", dict(data=[5])),
        ("all equal, bca (z0 undefined)", dict(data=[3, 3, 3], method="bca")),
        ("level 0", dict(confidence_levels=[0])),
        ("level 1", dict(confidence_levels=[1])),
        ("level 1.5", dict(confidence_levels=[1.5])),
        ("negative level", dict(confidence_levels=[-0.9])),
        ("percentile 150", dict(statistic="percentile", percentile_value=150)),
        ("percentile -5", dict(statistic="percentile", percentile_value=-5)),
        ("percentile without a value", dict(statistic="percentile")),
        ("percentile_value with mean", dict(percentile_value=90)),
        ("std of one value", dict(data=[5], statistic="std")),
        ("no iterations", dict(iterations=0)),
        ("unknown method", dict(method="studentized")),
        ("unknown statistic", dict(statistic="mode")),
    ):
        out, msg = run.boot({**base, **ch})
        got = "refused" if out is None else {k: out[k] for k in ("original_estimate", "confidence_intervals")}
        report(f"edge {label}", got, "refused",
               "E-BOOTSTRAP-PERCENTILE-ENDS" if label.startswith(("percentile without", "percentile_value with")) else None)
    # The same seed gives the same resamples; the flags override the file
    a, _ = run.boot(base)
    b, _ = run.boot(base)
    report("seed: the same twice", a["distribution"] == b["distribution"], True)
    c, _ = run.boot(base, "--seed", "2")
    report("--seed overrides", c["seed"] == 2 and c["distribution"] != a["distribution"], True)
    c, _ = run.boot(base, "-n", "500")
    report("-n overrides", (c["iterations"], len(c["distribution"])), (500, 500))
    c, _ = run.boot(base, "--confidence", "0.8,0.99")
    report("--confidence overrides", [ci["level"] for ci in c["confidence_intervals"]], [0.8, 0.99])


def main():
    differ, held, count = [], [], [0]

    def report(name, got, want, hold=None):
        count[0] += 1
        num = lambda v: isinstance(v, (int, float)) and not isinstance(v, bool)
        same = (abs(got - want) <= 1e-9 * max(1.0, abs(got), abs(want))) if num(got) and num(want) else got == want
        if not same:
            (held if hold in HELD else differ).append((name, got, want, hold))

    with tempfile.TemporaryDirectory() as tmp:
        run = Run(tmp)
        for check in (figures, edges):
            check(run, report)
    for name, got, want, item in held:
        print(f"held  {name}: Forge {got}, outside {want}  ({HELD[item]})")
    for name, got, want, _ in differ:
        print(f"NEW   {name}: Forge {got}, outside {want}")
    print(f"{count[0]} checks: {count[0] - len(held) - len(differ)} agree, {len(held)} held, {len(differ)} new")
    # --fail: exit 1 when a difference is held by no item
    sys.exit(1 if differ and "--fail" in sys.argv[1:] else 0)


if __name__ == "__main__":
    main()
