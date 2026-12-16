"""forge simulate against a vectorised NumPy simulation of the same model
(roadmap E-MONTE-CARLO-SPEED).

    FORGE=../../target/release/forge python3 -I monte_carlo.py [draws ...]

Three models: examples/monte-carlo.yaml (5 rows), examples/bagel/
bagel_simulate.yaml (12 rows, an include) and a model of 1,000 rows this
script writes (rows.yaml in a temporary folder). For each, at each number of
draws (10,000 and 100,000 unless given), it times `forge simulate` (the
release build, its draws file not written) and NumPy computing every formula
once over the vector of all draws, and prints both with the mean and the
10th, 50th and 90th percentiles of the output, Forge's beside NumPy's: the
draws differ (each has its own generator), so the statistics agree within
sampling noise, the outside check of Forge's figures.
"""
import os, re, subprocess, sys, tempfile, time
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
EXAMPLES = os.path.join(HERE, "..", "..", "examples")
FORGE = os.environ.get("FORGE", os.path.join(HERE, "..", "..", "target", "release", "forge"))


def pert(rng, lo, mode, hi, n):
    # The PERT of lambda 4, Forge's (src/monte_carlo/distributions.rs)
    a = 1 + 4 * (mode - lo) / (hi - lo)
    b = 1 + 4 * (hi - mode) / (hi - lo)
    return lo + rng.beta(a, b, n) * (hi - lo)


def npv(rate, flows):
    # Excel's NPV: the first flow at the end of the first period
    t = np.arange(1, flows.shape[1] + 1)
    return (flows / (1 + rate[:, None]) ** t).sum(axis=1)


def monte_carlo(rng, n):
    growth = rng.normal(0.15, 0.05, n)
    costs0 = rng.triangular(400000, 500000, 700000, n)
    rate = rng.uniform(0.08, 0.12, n)
    year = np.arange(1, 6)
    revenue = 1000000 * (1 + growth[:, None]) ** year
    costs = costs0[:, None] * (1 + 0.03 * (year - 1))
    ebit = revenue - costs
    cash = ebit - np.maximum(0, ebit * 0.25)
    return npv(rate, cash)


def bagel(rng, n):
    opening = pert(rng, 40, 55, 70, n)
    staff = rng.triangular(28, 32, 38, n)
    flour_kg = rng.triangular(1.05, 1.15, 1.70, n)
    wage = rng.uniform(17.50, 20.50, n)
    month = np.arange(1, 13)
    season = np.array([0.85, 1.25, 0.80, 0.80, 0.90, 0.95, 1.05, 1.15, 1.25, 1.25, 1.05, 1.00])
    dozens = opening[:, None] * 1.03 ** (month - 1) * season * 30
    revenue = dozens * 16
    flour = dozens * 12 / 9 * flour_kg[:, None]
    sesame = dozens * 12 * 6 / 1000 * 9.40
    other = dozens * 0.35
    labour = (staff * 30 * wage * 1.15)[:, None]
    fixed = 4800 + 950
    profit = revenue - (flour + sesame + other + labour + fixed + revenue * 0.026)
    return profit.sum(axis=1)


ROWS = 1000


def rows_model(seed):
    items = ", ".join(str(i) for i in range(1, ROWS + 1))
    return f"""_forge_version: "5.1.0"
monte_carlo:
  iterations: 1000
  sampling: monte_carlo
  seed: {seed}
  outputs:
    - variable: total.profit
      percentiles: [10, 50, 90]
inputs:
  growth: {{formula: "=MC.Normal(0.02, 0.01)"}}
  cost: {{formula: "=MC.Triangular(50, 60, 80)"}}
  price: {{formula: "=MC.Uniform(90, 110)"}}
items:
  i: [{items}]
  units: "=100 * (1 + inputs.growth) ^ (i / 100)"
  profit: "=units * (inputs.price - inputs.cost)"
total:
  profit: {{formula: "=SUM(items.profit)"}}
"""


def rows(rng, n):
    growth = rng.normal(0.02, 0.01, n)
    cost = rng.triangular(50, 60, 80, n)
    price = rng.uniform(90, 110, n)
    i = np.arange(1, ROWS + 1)
    units = 100 * (1 + growth[:, None]) ** (i / 100)
    return (units * (price - cost)[:, None]).sum(axis=1)


def forge(path, n):
    """Seconds forge simulate takes, and the mean and P10, P50, P90 it prints"""
    start = time.perf_counter()
    out = subprocess.run([FORGE, "simulate", path, "--iterations", str(n)],
                         capture_output=True, text=True, cwd=os.path.dirname(path), check=True).stdout
    took = time.perf_counter() - start
    mean = float(re.search(r"Mean:\s*(-?[\d,.]+)", out).group(1).replace(",", ""))
    pcts = [float(m.replace(",", "")) for m in re.findall(r"P(?:10|50|90):\s*(-?[\d,.]+)", out)[:3]]
    return took, mean, pcts


def numpy(model, n):
    rng = np.random.default_rng(1)
    start = time.perf_counter()
    values = model(rng, n)
    took = time.perf_counter() - start
    return took, values.mean(), list(np.percentile(values, [10, 50, 90]))


def main():
    draws = [int(a) for a in sys.argv[1:]] or [10000, 100000]
    with tempfile.TemporaryDirectory() as tmp:
        rows_path = os.path.join(tmp, "rows.yaml")
        with open(rows_path, "w") as f:
            f.write(rows_model(1))
        models = [
            ("monte-carlo.yaml", os.path.join(EXAMPLES, "monte-carlo.yaml"), monte_carlo),
            ("bagel_simulate.yaml", os.path.join(EXAMPLES, "bagel", "bagel_simulate.yaml"), bagel),
            (f"rows.yaml ({ROWS} rows)", rows_path, rows),
        ]
        print(f"{'model':28} {'draws':>8} {'Forge s':>9} {'NumPy s':>9} {'ratio':>7}   mean Forge / NumPy, P10 P50 P90")
        for name, path, model in models:
            for n in draws:
                f_took, f_mean, f_p = forge(path, n)
                n_took, n_mean, n_p = numpy(model, n)
                print(f"{name:28} {n:>8} {f_took:>9.3f} {n_took:>9.4f} {f_took / n_took:>7.0f}   "
                      f"{f_mean:,.1f} / {n_mean:,.1f}; "
                      + ", ".join(f"{a:,.0f}/{b:,.0f}" for a, b in zip(f_p, n_p)))


if __name__ == "__main__":
    main()
