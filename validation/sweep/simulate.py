"""forge simulate's printed figures, each checked against R on the run's own
draws (AU-MAP-SIMULATE).

    FORGE=../../target/release/forge python3 -I simulate.py

A model with a decision: section writes its draws (--draws: each uncertain
input, then the objective under each option), and the objective under an
option that sets nothing is the simulation's own output, so R reads the same
draws the statistics were made from and each figure must agree exactly, not
within a sampling tolerance: the mean, median, minimum and maximum, every
percentile (Excel's PERCENTILE.INC, R's type 7, quantile() of the draws), each
threshold's share (strict or not as written), the expected shortfall (the
mean of the worst ceil(n p / 100) runs, the highest when the output has
better: lower), each driver's rank correlation (cor(method = "spearman"),
ties averaged), each input's mean, each option's mean and the share of runs
it is best in, the EVPI (the mean of the best option per draw less the best
mean) and the runner-up's difference with its standard error.

The value of knowing one input, which Forge estimates on cross-fitted groups
of draws, is checked against the regression estimate of Strong, Oakley and
Brennan (2014), R's voi method, fitted with mgcv on 20,000 draws, within three
of Forge's standard errors; and exactly on a choice solved by hand, where it
equals the EVPI. (validation/r checks each estimate exactly against ADR-083's
method written again in R, in CI.) --seek is checked against the sorted draws, the samplers by
Kolmogorov-Smirnov against R's distribution functions, and the copula's rank
correlation against (6/pi) asin(rho/2), as docs/FEATURES.md gives it.

Needs Rscript with jsonlite and mgcv (apt-get install r-cran-jsonlite
r-cran-mgcv).
"""
import csv, json, math, os, subprocess, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import FORGE

# What a difference is held by, until its item is done
HELD = {
    "tie share": "F-DECISION-TIE-SHARE",
    "fractional percent": "E-SIMULATE-FRACTIONAL-PERCENT",
    "seek -o": "E-SEEK-OUTPUT-WRITES-NOTHING",
}

MODEL = """_forge_version: "5.7.0"
inp:
  units: {formula: "=MC.PERT(800, 1000, 1500)"}
  price: {formula: "=MC.Normal(20, 3)"}
  cost: {formula: "=MC.Triangular(8, 10, 15)"}
  fixed: {formula: "=MC.Uniform(4000, 6000)"}
  shock: {formula: "=MC.Discrete({0, -2000}, {0.8, 0.2})"}
  delay: {formula: "=MC.Exponential(3)"}
  fx: {formula: "=MC.Lognormal(1, 0.1)"}
  ad: {value: 0}
t:
  k: [1, 2, 3]
  rev: "=t.k * inp.price"
out:
  profit: {formula: "=(inp.units * (inp.price - inp.cost) - inp.fixed + inp.shock - 100 * inp.delay) * inp.fx + inp.ad / 1000 * (100 + 3 * (inp.units - 1050) + 150 * (inp.price - 20))"}
  loss:
    formula: "=-out.profit"
    better: lower
  hit: {formula: "=inp.shock"}
decision:
  maximize: out.profit
  options:
    none: {}
    advertise:
      scalars: {inp.ad: 1000}
monte_carlo:
  iterations: 1001
  sampling: monte_carlo
  seed: 7
  outputs:
    - variable: out.profit
      percentiles: [1, 33, 99, 100, 0]
      thresholds: ["> 0", ">= 0", "< 5000", "<= 5000", "= 0", "> 4000"]
      expected_shortfall: [5, 10, 1, 99]
    - variable: out.loss
      percentiles: [1, 99]
      expected_shortfall: [5, 10, 1, 99]
    - variable: out.hit
      percentiles: [19, 20, 21, 80]
      thresholds: ["= 0", "= -2000", "> -2000", ">= -2000", "< 0", "<= 0"]
      expected_shortfall: [5, 20, 21, 50]
    - variable: t.rev
      percentiles: [50]
"""
# The same model on 1,000 Latin hypercube draws, units and price correlated
LHS = (MODEL.replace("iterations: 1001", "iterations: 1000")
       .replace("sampling: monte_carlo", "sampling: latin_hypercube")
       .replace("seed: 7", "seed: 11\n  correlations:\n    - variables: [units, price]\n      coefficient: -0.5"))
# Each output's draws, from the draws file's columns
SERIES = """series <- list(
  "out.profit" = d[["out.profit[none]"]], "out.loss" = -d[["out.profit[none]"]],
  "out.hit" = d[["inp.shock"]], "t.rev (row 1)" = d[["inp.price"]],
  "t.rev (row 2)" = 2 * d[["inp.price"]], "t.rev (row 3)" = 3 * d[["inp.price"]])
lower_better <- c("out.loss")
"""

# By hand: x is 0 or 10, each half the time; safe pays 4, bet pays x, and y
# adds to both. With p the share of draws where x is 10, bet's mean less
# safe's is 10p - 4, knowing x picks bet at 10 and safe at 0, so the EVPI is
# E[max] - max E = (4(1-p) + 10p) - 10p = 4(1-p) when bet is best, and the
# value of knowing x alone is the same; y moves both options alike, worth 0;
# z is not read.
HAND = """_forge_version: "5.7.0"
inp:
  x: {formula: "=MC.Discrete({0, 10}, {0.5, 0.5})"}
  y: {formula: "=MC.Normal(0, 1)"}
  z: {formula: "=MC.Uniform(0, 1)"}
  pick: {value: 0}
out:
  pay: {formula: "=IF(inp.pick = 1, inp.x, 4) + inp.y"}
decision:
  maximize: out.pay
  options:
    safe: {}
    bet:
      scalars: {inp.pick: 1}
monte_carlo:
  iterations: 2000
  sampling: monte_carlo
  seed: 3
  outputs:
    - variable: out.pay
"""
# x is 4 or 10: bet is never worse than safe, and the two tie when x is 4
TIE = HAND.replace("{0, 10}", "{4, 10}")
TIE_SWAPPED = TIE.replace("    safe: {}\n    bet:\n      scalars: {inp.pick: 1}\n",
                          "    bet:\n      scalars: {inp.pick: 1}\n    safe: {}\n")

# --seek: profit = price - c, c uniform on 0 to 10, 1,000 draws
SEEK = """_forge_version: "5.7.0"
a:
  c: {formula: "=MC.Uniform(0, 10)"}
  price: {value: 5}
  o: {value: 0}
b:
  profit: {formula: "=a.price - a.c + a.o"}
decision:
  maximize: b.profit
  options:
    one: {}
    two:
      scalars: {a.o: 1}
monte_carlo:
  iterations: 1000
  sampling: monte_carlo
  seed: 5
  outputs:
    - variable: b.profit
"""

R_STATS = r"""
suppressMessages(library(jsonlite))
a <- commandArgs(TRUE)
fj <- fromJSON(a[1], simplifyVector = FALSE)$monte_carlo_results
d <- read.csv(a[2], check.names = FALSE)
n <- nrow(d)
""" + SERIES + r"""
res <- list(); put <- function(k, v) res[[k]] <<- v
for (o in names(fj$outputs)) {
  y <- series[[o]]; s <- fj$outputs[[o]]
  put(paste(o, "mean"), mean(y)); put(paste(o, "median"), median(y))
  put(paste(o, "min"), min(y)); put(paste(o, "max"), max(y))
  put(paste(o, "std_dev"), sd(y))
  for (p in names(s$percentiles))
    put(paste(o, p), unname(quantile(y, as.numeric(sub("p", "", p)) / 100, type = 7)))
  for (th in names(s$thresholds)) {
    op <- sub(" .*", "", th); x <- as.numeric(sub(".* ", "", th))
    put(paste(o, "P", th), mean(switch(op, ">" = y > x, ">=" = y >= x, "<" = y < x, "<=" = y <= x, "=" = y == x)))
  }
  for (es in s$expected_shortfall) {
    srt <- if (o %in% lower_better) sort(y, decreasing = TRUE) else sort(y)
    put(paste(o, "ES", es$percent), mean(srt[1:ceiling(n * es$percent / 100)]))
  }
  for (dr in s$drivers) put(paste(o, "rho", dr$input), cor(d[[dr$input]], y, method = "spearman"))
}
for (i in grep("^inp\\.", names(d), value = TRUE)) put(paste("input", i), mean(d[[i]]))
opts <- grep("\\[", names(d), value = TRUE)
m <- as.matrix(d[, opts])
best <- max.col(m, ties.method = "first")
for (j in seq_along(opts)) {
  put(paste("option mean", opts[j]), mean(m[, j]))
  put(paste("option best", opts[j]), mean(best == j))
}
mx <- apply(m, 1, max); top <- which.max(colMeans(m))
put("evpi", mean(mx) - max(colMeans(m)))
put("evpi se", sd(mx - m[, top]) / sqrt(n))
o2 <- order(-colMeans(m)); diff <- m[, o2[1]] - m[, o2[2]]
put("runner-up difference", mean(diff)); put("runner-up se", sd(diff) / sqrt(n))
cat(toJSON(res, digits = NA, auto_unbox = TRUE))
"""

# Strong, Oakley and Brennan's regression estimate of the value of knowing one
# input, with two options: E[max(0, E[inc | x])] - max(0, E[inc])
R_EVPPI = r"""
suppressMessages(library(mgcv))
d <- read.csv(commandArgs(TRUE)[1], check.names = FALSE)
opts <- grep("\\[", names(d), value = TRUE)
inc <- d[[opts[2]]] - d[[opts[1]]]
for (i in grep("^inp\\.", names(d), value = TRUE)) {
  x <- d[[i]]
  f <- if (length(unique(x)) < 10) fitted(lm(inc ~ factor(x))) else fitted(gam(inc ~ s(x)))
  cat(i, mean(pmax(0, f)) - max(0, mean(inc)), "\n")
}
"""

R_SAMPLERS = r"""
d <- read.csv(commandArgs(TRUE)[1], check.names = FALSE)
s2 <- log(1 + 0.1^2)
p <- c(
  units = ks.test((d[["inp.units"]] - 800) / 700, "pbeta", 1 + 4 * 200 / 700, 1 + 4 * 500 / 700)$p.value,
  price = ks.test(d[["inp.price"]], "pnorm", 20, 3)$p.value,
  cost = ks.test(d[["inp.cost"]], function(x) ifelse(x < 10, (x - 8)^2 / 14, 1 - (15 - x)^2 / 35))$p.value,
  fixed = ks.test(d[["inp.fixed"]], "punif", 4000, 6000)$p.value,
  delay = ks.test(d[["inp.delay"]], "pexp", 1 / 3)$p.value,
  fx = ks.test(d[["inp.fx"]], "plnorm", -s2 / 2, sqrt(s2))$p.value,
  shock = binom.test(sum(d[["inp.shock"]] == -2000), nrow(d), 0.2)$p.value,
  rho = cor(d[["inp.units"]], d[["inp.price"]], method = "spearman"))
for (k in names(p)) cat(k, p[[k]], "\n")
"""


def close(a, b, rel=1e-9):
    return abs(a - b) <= rel * max(1.0, abs(a), abs(b))


class Run:
    def __init__(self, tmp):
        self.tmp, self.n = tmp, 0

    def file(self, text, name=None):
        self.n += 1
        p = os.path.join(self.tmp, name or f"m{self.n}.yaml")
        with open(p, "w") as f:
            f.write(text)
        return p

    def simulate(self, text, *args):
        """The run's JSON and its draws, or None and the message."""
        y = self.file(text)
        j, c = y + ".json", y + ".csv"
        r = subprocess.run([FORGE, "simulate", y, "-o", j, "--draws", c, *args], capture_output=True, text=True)
        if r.returncode:
            return None, r.stdout + r.stderr
        with open(j) as f:
            out = json.load(f)["monte_carlo_results"]
        with open(c) as f:
            rows = list(csv.DictReader(f))
        return (out, rows, c, j), r.stdout

    def r(self, code, *args):
        p = self.file(code, f"s{self.n + 1}.R")
        r = subprocess.run(["Rscript", p, *args], capture_output=True, text=True, check=True)
        return r.stdout


def statistics(run, name, text, report):
    """Every figure of the JSON against R on the same draws."""
    (out, _rows, c, j), _ = run.simulate(text)
    r = json.loads(run.r(R_STATS, j, c))
    for o, s in out["outputs"].items():
        for k in ("mean", "median", "min", "max", "std_dev"):
            report(f"{name} {o} {k}", s[k], r[f"{o} {k}"])
        for p, v in s["percentiles"].items():
            report(f"{name} {o} {p}", v, r[f"{o} {p}"])
        for th, v in s.get("thresholds", {}).items():
            report(f"{name} {o} P({th})", v, r[f"{o} P {th}"])
        for es in s.get("expected_shortfall", []):
            report(f"{name} {o} ES {es['percent']}", es["mean"], r[f"{o} ES {es['percent']}"])
        for dr in s["drivers"]:
            report(f"{name} {o} rho {dr['input']}", dr["rank_correlation"], r[f"{o} rho {dr['input']}"])
        mags = [abs(dr["rank_correlation"]) for dr in s["drivers"]]
        report(f"{name} {o} drivers largest first", mags == sorted(mags, reverse=True), True)
    for i, v in out["inputs"].items():
        report(f"{name} input {i} mean", v["mean"], r[f"input {i}"])
    dec = out["decision"]
    for op in dec["options"]:
        col = f"{dec['objective']}[{op['name']}]"
        report(f"{name} {op['name']} mean", op["mean"], r[f"option mean {col}"])
        report(f"{name} {op['name']} best share", op["best_share"], r[f"option best {col}"])
    report(f"{name} EVPI", dec["evpi"]["value"], r["evpi"])
    report(f"{name} EVPI standard error", dec["evpi"]["standard_error"], r["evpi se"])
    report(f"{name} runner-up difference", dec["runner_up"]["difference"], r["runner-up difference"])
    report(f"{name} runner-up standard error", dec["runner_up"]["standard_error"], r["runner-up se"])
    told = abs(r["runner-up difference"]) >= 3 * r["runner-up se"]
    report(f"{name} told apart (3 standard errors)", dec["runner_up"]["told_apart"], told)


def by_hand(run, report):
    for goal, text in (("maximize", HAND), ("minimize", HAND.replace("maximize:", "minimize:"))):
        (out, rows, _, _), _ = run.simulate(text)
        n = len(rows)
        p = sum(float(x["inp.x"]) == 10 for x in rows) / n
        dec = out["decision"]
        values = {v["input"]: v for v in dec["inputs"]["values"]}
        # Maximizing, bet (10p) beats safe (4) and loses when x is 0; minimizing,
        # safe is best and bet is better when x is 0: the EVPI is 4(1-p) either way
        report(f"hand {goal} best", dec["best"], "bet" if goal == "maximize" else "safe")
        report(f"hand {goal} EVPI", dec["evpi"]["value"], 4 * (1 - p))
        report(f"hand {goal} value of x", values["inp.x"]["value"], 4 * (1 - p))
        report(f"hand {goal} value of y", values["inp.y"]["value"], 0.0)
        report(f"hand {goal} z not read", dec["inputs"]["not_read"], ["inp.z"])
        shares = {o["name"]: o["best_share"] for o in dec["options"]}
        bet = p if goal == "maximize" else 1 - p
        report(f"hand {goal} bet's share", shares["bet"], bet)
    # x is 4 or 10: bet is strictly best when x is 10 and ties with safe at 4.
    # Safe is never better than bet, and its share should not depend on the
    # order the options are written in; ADR-083 gives a tied draw to the
    # option written first, so safe is "best in 50% of runs" written first
    # and in none written second
    first, _ = run.simulate(TIE)
    swapped, _ = run.simulate(TIE_SWAPPED)
    share = lambda r: {o["name"]: o["best_share"] for o in r[0]["decision"]["options"]}["safe"]
    report("tie: safe's share, safe written first", share(first), share(swapped), "tie share")


def evppi(run, report):
    (out, _rows, c, _), _ = run.simulate(MODEL, "-n", "20000")
    r = dict(line.split() for line in run.r(R_EVPPI, c).splitlines())
    for v in out["decision"]["inputs"]["values"]:
        want = float(r[v["input"]])
        within = abs(v["estimate"] - want) <= 3 * v["standard_error"] + 1e-9 * max(1, abs(want))
        report(f"value of {v['input']} within 3 se of mgcv's {want:.2f}", within, True)


def samplers(run, report):
    (_out, _rows, c, _), _ = run.simulate(LHS, "-n", "20000")
    r = {k: float(v) for k, v in (line.split() for line in run.r(R_SAMPLERS, c).splitlines())}
    rho = r.pop("rho")
    for k, p in r.items():
        report(f"sampler {k} fits (p > 0.001)", p > 0.001, True)
    want = 6 / math.pi * math.asin(-0.5 / 2)
    report("rank correlation within 3/sqrt(n) of (6/pi) asin(rho/2)", abs(rho - want) <= 3 / math.sqrt(20000), True)


def seek(run, report):
    from analyses import Mcp
    y = run.file(SEEK, "seek.yaml")
    (_, rows, _, _), _ = run.simulate(SEEK)
    c = sorted(float(x["a.c"]) for x in rows)
    tol = 10 * 1e-6 + 1e-12  # a millionth of the range, 0 to 10
    m = Mcp(run.tmp)
    # P(price - c > 0) >= 0.8 first at the 800th lowest c; P(price - c < 0) >= 0.8
    # until the 201st lowest; P(price - c >= 1) >= 0.8 from the 800th lowest plus 1
    for goal, want in (("P(b.profit > 0) = 0.8", c[799]), ("P(b.profit < 0) = 0.8", c[200]),
                       ("P(b.profit >= 1) = 0.8", c[799] + 1)):
        ans, text = m.tool("forge_simulate", {"file_path": "seek.yaml", "seek": goal, "vary": "a.price", "min": 0, "max": 10})
        report(f"seek {goal}", isinstance(ans, dict) and abs(ans["value"] - want) <= tol, True)
    j = y + ".out.json"
    subprocess.run([FORGE, "simulate", y, "--seek", "P(b.profit > 0) = 0.8", "--vary", "a.price",
                    "--min", "0", "--max", "10", "-o", j], capture_output=True, text=True)
    report("seek -o writes the file, or is refused", os.path.exists(j), True, "seek -o")


def one_run(run, report):
    (out, rows, _, _), _ = run.simulate(MODEL, "-n", "1")
    v = float(rows[0]["out.profit[none]"])
    s = out["outputs"]["out.profit"]
    for k in ("mean", "median", "min", "max", "p5", "p95"):
        report(f"one run {k}", s[k] if k in s else s["percentiles"][k], v)
    report("one run: the options cannot be told apart", out["decision"]["runner_up"]["told_apart"], False)


def fractional(run, report):
    for key in ("percentiles: [1, 33, 99, 100, 0]", "expected_shortfall: [5, 10, 1, 99]"):
        text = MODEL.replace(key, key.split(":")[0] + ": [2.5]", 1)
        res, msg = run.simulate(text)
        report(f"{key.split(':')[0]} [2.5] (a 95% interval's tail, Basel's ES)", res is not None, True, "fractional percent")


def main():
    differ, held, count = [], [], [0]

    def report(name, got, want, hold=None):
        count[0] += 1
        num = lambda v: isinstance(v, (int, float)) and not isinstance(v, bool)
        same = close(got, want) if num(got) and num(want) else got == want
        if not same:
            (held if hold in HELD else differ).append((name, got, want, HELD.get(hold)))

    with tempfile.TemporaryDirectory() as tmp:
        run = Run(tmp)
        statistics(run, "monte_carlo", MODEL, report)
        statistics(run, "latin_hypercube", LHS, report)
        for check in (by_hand, evppi, samplers, seek, one_run, fractional):
            check(run, report)
    for name, got, want, item in held:
        print(f"held  {name}: Forge {got}, outside {want}  ({item})")
    for name, got, want, _ in differ:
        print(f"NEW   {name}: Forge {got}, outside {want}")
    print(f"{count[0]} checks: {count[0] - len(held) - len(differ)} agree, {len(held)} held, {len(differ)} new")
    # --fail: exit 1 when a difference is held by no item
    sys.exit(1 if differ and "--fail" in sys.argv[1:] else 0)


if __name__ == "__main__":
    main()
