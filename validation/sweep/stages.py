"""forge real-options' compound and switch options (ADR-096), from outside.

    FORGE=../../target/release/forge python3 -I stages.py

What each is held to, none of it read from Forge's code:
  geske    a compound of two stages under black_scholes, against the value at
           the first date integrated numerically over the project's value there
           (scipy's quad; no bivariate normal, which is what Geske's formula
           and Forge use)
  stages   a compound of two to four stages under binomial, against a
           Cox-Ross-Rubinstein tree written from ADR-096's decision 3: a stage
           starts at any step up to its date, several may start at one step, a
           date falls on its nearest step (halfway, the later one)
  margrabe a free switch at the horizon under black_scholes, against
           Margrabe's formula (1978)
  switch   a switch once, or back and forth, under binomial, against
           Rubinstein's two-value tree (1994), whoever runs a mode receiving
           what it pays out (decisions 6 and 7)
Needs numpy and scipy.
"""
import concurrent.futures, itertools, math, os, subprocess, sys, tempfile
import numpy as np
import yaml
from scipy.integrate import quad
from scipy.optimize import brentq
from scipy.stats import norm

FORGE = os.path.abspath(os.environ["FORGE"]) if os.sep in os.environ.get("FORGE", "") else os.environ.get("FORGE", "forge")


def forge(option, V, s, r, T, q, method, steps):
    underlying = {"current_value": V, "volatility": s, "risk_free_rate": r, "time_horizon": T}
    if q is not None:
        underlying["dividend_yield"] = q
    model = {"_forge_version": "5.1.0", "real_options": {
        "name": "x", "method": method, "underlying": underlying, "binomial_steps": steps,
        "traditional_npv": 0.0, "options": [{"name": "o", **option}]}}
    with tempfile.TemporaryDirectory() as d:
        with open(os.path.join(d, "m.yaml"), "w") as f:
            yaml.safe_dump(model, f, sort_keys=False)
        ran = subprocess.run([FORGE, "real-options", "m.yaml", "-o", "o.yaml"], cwd=d, capture_output=True, text=True)
        if ran.returncode:
            return (ran.stdout + ran.stderr).strip().splitlines()[-1][-200:]
        with open(os.path.join(d, "o.yaml")) as f:
            return value(yaml.safe_load(f))


def value(node):
    """The value of the option named o, wherever the output holds it."""
    if isinstance(node, dict):
        if node.get("name") == "o" and "value" in node:
            return node["value"]
        if isinstance(node.get("o"), (int, float)):
            return node["o"]
        node = list(node.values())
    if isinstance(node, list):
        return next((v for v in map(value, node) if v is not None), None)
    return None


def call(S, K, s, r, q, T):
    if K <= 0:
        return S * math.exp(-q * T) - K * math.exp(-r * T)
    v = s * math.sqrt(T)
    d = (math.log(S / K) + (r - q) * T) / v + v / 2
    return S * math.exp(-q * T) * norm.cdf(d) - K * math.exp(-r * T) * norm.cdf(d - v)


def geske(S, s, r, q, K1, t1, K2, t2):
    if t1 == 0:
        return max(call(S, K2, s, r, q, t2) - K1, 0)
    at = lambda z: S * math.exp((r - q - s * s / 2) * t1 + s * math.sqrt(t1) * z)
    gain = lambda z: call(at(z), K2, s, r, q, t2 - t1) - K1
    start = -12 if gain(-12) >= 0 else 12 if gain(12) <= 0 else brentq(gain, -12, 12, xtol=1e-14)
    cuts = np.linspace(start, 12, 9)
    return math.exp(-r * t1) * sum(quad(lambda z: max(gain(z), 0) * norm.pdf(z), a, b, epsabs=1e-13, epsrel=1e-13, limit=200)[0]
                                   for a, b in zip(cuts, cuts[1:]))


def stage_tree(S, s, r, q, stages, n):
    dt = stages[-1][1] / n
    u = math.exp(s * math.sqrt(dt))
    p = (math.exp((r - q) * dt) - 1 / u) / (u - 1 / u)
    assert 0 <= p <= 1, "a case the plain tree does not value"
    at, discount = [math.floor(t / dt + 0.5) for _, t in stages], math.exp(-r * dt)
    worth = [None] * len(stages)
    for i in range(n, -1, -1):
        then = S * u ** (2.0 * np.arange(i + 1) - i)
        for k in reversed(range(len(stages))):
            if i > at[k]:
                worth[k] = np.zeros(i + 1)
            else:
                wait = np.zeros(i + 1) if i == at[k] else discount * (p * worth[k][1:] + (1 - p) * worth[k][:-1])
                worth[k] = np.maximum(wait, then - stages[k][0])
            then = worth[k]
    return float(worth[0][0])


def margrabe(V1, s1, q1, V2, s2, q2, rho, T):
    v = math.sqrt(max(s1 * s1 + s2 * s2 - 2 * rho * s1 * s2, 0) * T)
    a, b = V2 * math.exp(-q2 * T), V1 * math.exp(-q1 * T)
    if v < 1e-12:
        return max(a - b, 0)
    d = math.log(a / b) / v + v / 2
    return a * norm.cdf(d) - b * norm.cdf(d - v)


def switch_tree(V1, s1, q1, V2, s2, q2, rho, r, T, cost, back, n):
    dt = T / n
    h, discount, w = math.sqrt(dt), math.exp(-r * dt), math.sqrt(max(1 - rho * rho, 0))
    drift1 = math.exp((r - q1) * dt) / math.cosh(s1 * h)
    drift2 = math.exp((r - q2) * dt) / np.mean([math.exp(s2 * h * (a * rho + b * w)) for a in (1, -1) for b in (1, -1)])

    def modes(i):
        j, k = np.meshgrid(2 * np.arange(i + 1) - i, 2 * np.arange(i + 1) - i, indexing="ij")
        return V1 * drift1 ** i * np.exp(s1 * h * j), V2 * drift2 ** i * np.exp(s2 * h * (rho * j + w * k))

    def choose(a, b):
        return np.maximum(a, b - cost), b if back is None else np.maximum(b, a - back)

    ahead = lambda m: discount * (m[1:, 1:] + m[1:, :-1] + m[:-1, 1:] + m[:-1, :-1]) / 4
    first, second = choose(*modes(n))
    for i in range(n - 1, -1, -1):
        X, Y = modes(i)
        first, second = choose(ahead(first) + X * (1 - math.exp(-q1 * dt)), ahead(second) + Y * (1 - math.exp(-q2 * dt)))
    return float(first[0, 0] - V1)


def cases():
    compound = lambda stages: {"type": "compound", "stages": [{"cost": c, "at": t} for c, t in stages]}
    for V, s, r, q, one, two in itertools.product((60.0, 100.0, 160.0), (0.1, 0.3, 0.9), (0.01, 0.08), (None, 0.04),
                                                  ((5, 0.5), (20, 1), (0, 1), (10, 0)), ((80, 3), (0, 2))):
        yield "geske", (compound([one, two]), V, s, r, 3.0, q, "black_scholes", 100), (geske, (V, s, r, q or 0, *one, *two))
    for V, s, q, stages, n in itertools.product(
            (70.0, 120.0), (0.2, 0.6), (None, 0.05),
            ([(5, 0.5), (80, 2)], [(5, 1), (10, 2), (70, 3)], [(3, 0), (90, 3)], [(0, 1), (0, 2), (100, 3)], [(1, 0.01), (90, 3)],
             [(2, 1), (2, 1.3), (2, 1.31), (90, 3)]), (50, 200, 333)):
        yield "stages", (compound(stages), V, s, 0.05, 3.0, q, "binomial", n), (stage_tree, (V, s, 0.05, q or 0, stages, n))
    for V2, s2, rho, q, q2, T in itertools.product((80.0, 120.0), (0.1, 0.3, 0.7), (-1, -0.4, 0, 0.9, 1), (None, 0.03), (0.0, 0.06), (1.0, 4.0)):
        other = {"current_value": V2, "volatility": s2, "correlation": rho, "dividend_yield": q2}
        yield "margrabe", ({"type": "switch", "switch_to": other, "exercise_cost": 0}, 100.0, 0.3, 0.05, T, q, "black_scholes", 100), (
            margrabe, (100.0, 0.3, q or 0, V2, s2, q2, rho, T))
    for V2, s2, rho, q, cost, back, n in itertools.product((90.0, 115.0), (0.25, 0.5), (-1, -0.3, 0.6, 1), (None, 0.05), (0, 5), (None, 0, 3), (7, 60)):
        option = {"type": "switch", "exercise_cost": cost,
                  "switch_to": {"current_value": V2, "volatility": s2, "correlation": rho, "dividend_yield": 0.04}}
        if back is not None:
            option["switch_back_cost"] = back
        yield "switch", (option, 100.0, 0.3, 0.05, 2.0, q, "binomial", n), (
            switch_tree, (100.0, 0.3, q or 0, V2, s2, 0.04, rho, 0.05, 2.0, cost, back, n))


def check(case):
    kind, asked, (judge, given) = case
    got, want = forge(*asked), judge(*given)
    return kind, isinstance(got, (int, float)) and abs(got - want) <= 1e-6, f"{kind} {given}: Forge {got}, outside {want}"


def main():
    count, new = {}, 0
    with concurrent.futures.ProcessPoolExecutor() as pool:
        for kind, agrees, line in pool.map(check, list(cases()), chunksize=8):
            count[kind] = count.get(kind, 0) + 1
            if not agrees:
                new += 1
                print("NEW", line)
    print(f"== stages: {sum(count.values())} checks ({', '.join(f'{k} {n}' for k, n in count.items())}), {new} new")
    return new


if __name__ == "__main__":
    # --fail: exit 1 when a check differs
    sys.exit(1 if main() and "--fail" in sys.argv[1:] else 0)
