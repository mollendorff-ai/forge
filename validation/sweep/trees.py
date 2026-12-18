"""forge decision-tree and forge bayesian against exact solutions
(AU-MAP-DECISION-TREE-BAYESIAN).

    FORGE=../../target/release/forge python3 -I trees.py

Each tree is solved by hand in its comment, in fractions: the rollback (a
decision takes its best branch, a chance node its expected value, a branch's
cost is taken from what follows it), the policy, the risk profile under the
policy (each path's value and probability, the best and worst case, P(value >
0)), and --vary's switch points by algebra, with the node's other branches
sharing what is left in proportion to their probabilities (--help: "the
others share what it leaves"). Forge's figures are read from -o's YAML, which
keeps 15 digits.

Each Bayesian network is enumerated exactly: the joint probability of every
combination of states is the product of each node's prior or CPT row, in
Python's Fraction from the decimals as written, and a posterior is the sum
over the combinations that meet the evidence, over their total. Forge's
posteriors, from -o's YAML, must agree to 1e-12.
"""
import itertools, os, subprocess, sys, tempfile
from fractions import Fraction as Fr
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import FORGE
import yaml

# What a difference is held by, until its item is done (each filed 2026-12-07)
HELD = {
    "tree refuses negative_probability": "E-DECISION-TREE-INPUT-CHECKS",
    "tree refuses value_and_next": "E-DECISION-TREE-INPUT-CHECKS",
    "net sprinkler: evidence of probability 0 refused": "E-BAYESIAN-IMPOSSIBLE-EVIDENCE",
    "net sprinkler: evidence of probability 0 refused, all nodes known": "E-BAYESIAN-IMPOSSIBLE-EVIDENCE",
    "net sprinkler: -o read by a YAML 1.1 reader keeps yes and no": "E-YAML-OUTPUT-OLD-BOOLEANS",
}
NEGATIVE_ZERO = "E-NEGATIVE-ZERO-AND-PRECISION"


class Yaml12(yaml.SafeLoader):
    """YAML 1.2's booleans only: yes, no, on and off are text, as Forge writes them."""


Yaml12.yaml_implicit_resolvers = {
    k: [(tag, rx) for tag, rx in v if tag != "tag:yaml.org,2002:bool"] for k, v in yaml.SafeLoader.yaml_implicit_resolvers.items()}
for ch in "tTfF":
    Yaml12.add_implicit_resolver("tag:yaml.org,2002:bool", __import__("re").compile(r"^(?:true|True|TRUE|false|False|FALSE)$"), [ch])

# --- Decision trees ------------------------------------------------------

TREES = {}

# --help's tree. invest: 0.6 x 5,000,000 + 0.4 x -2,000,000 - 2,000,000 =
# 200,000 > 0. Paths: 5,000,000 - 2,000,000 = 3,000,000 (0.6) and
# -2,000,000 - 2,000,000 = -4,000,000 (0.4). Varying success to p: invest is
# 7,000,000 p - 4,000,000, 0 at p = 4/7.
TREES["help"] = ("""_forge_version: "5.1.0"
decision_tree:
  name: "R&D"
  root:
    type: decision
    name: "Invest?"
    branches:
      invest: {cost: 2000000, next: tech_outcome}
      dont_invest: {value: 0}
  nodes:
    tech_outcome:
      type: chance
      name: "Works?"
      branches:
        success: {probability: 0.60, value: 5000000}
        failure: {probability: 0.40, value: -2000000}
""", dict(ev=Fr(200000), policy={"root": "invest"}, best=Fr(3000000), worst=Fr(-4000000), ppos=Fr(6, 10),
          outcomes={("root.invest", "tech_outcome.success"): (Fr(3000000), Fr(6, 10)),
                    ("root.invest", "tech_outcome.failure"): (Fr(-4000000), Fr(4, 10))},
          vary={"tech_outcome.success": [("root", Fr(4, 7), "dont_invest", "invest", Fr(0))]}))

# A test before a launch, Bayes' rule written out. The market is good with
# prior 0.4; the test says yes with probability 0.8 when it is good and 0.3
# when it is bad. P(yes) = 0.4 x 0.8 + 0.6 x 0.3 = 0.5; P(good | yes) =
# 0.32 / 0.5 = 0.64; P(good | no) = 0.08 / 0.5 = 0.16. A launch pays 100 in a
# good market and -50 in a bad one; the test costs 5.
#   without the test: launch 0.4 x 100 - 0.6 x 50 = 10 > 0
#   after yes: launch 0.64 x 100 - 0.36 x 50 = 46 > 0
#   after no: launch 0.16 x 100 - 0.84 x 50 = -26 < 0, so stop (0)
#   test: 0.5 x 46 + 0.5 x 0 - 5 = 18 > 10: test (the test is worth 13 more)
# Paths: test, yes, launch, good 95 (0.5 x 0.64 = 0.32); bad -55 (0.18);
# test, no, stop -5 (0.5). Varying yes to q: test is 46 q - 5, against 10 at
# q = 15/46.
TREES["test_then_launch"] = ("""_forge_version: "5.1.0"
decision_tree:
  name: "Test first?"
  root:
    type: decision
    name: "Test?"
    branches:
      test: {cost: 5, next: result}
      no_test: {next: launch_now}
  nodes:
    result:
      type: chance
      name: "Result"
      branches:
        "yes": {probability: 0.5, next: after_yes}
        "no": {probability: 0.5, next: after_no}
    after_yes:
      type: decision
      name: "After yes"
      branches:
        launch: {next: market_yes}
        stop: {value: 0}
    after_no:
      type: decision
      name: "After no"
      branches:
        launch: {next: market_no}
        stop: {value: 0}
    launch_now:
      type: decision
      name: "Launch now?"
      branches:
        launch: {next: market_prior}
        stop: {value: 0}
    market_yes:
      type: chance
      name: "Market after yes"
      branches:
        good: {probability: 0.64, value: 100}
        bad: {probability: 0.36, value: -50}
    market_no:
      type: chance
      name: "Market after no"
      branches:
        good: {probability: 0.16, value: 100}
        bad: {probability: 0.84, value: -50}
    market_prior:
      type: chance
      name: "Market"
      branches:
        good: {probability: 0.4, value: 100}
        bad: {probability: 0.6, value: -50}
""", dict(ev=Fr(18), policy={"root": "test", "after_yes": "launch", "after_no": "stop", "launch_now": "launch"},
          best=Fr(95), worst=Fr(-55), ppos=Fr(32, 100),
          outcomes={("root.test", "result.yes", "after_yes.launch", "market_yes.good"): (Fr(95), Fr(32, 100)),
                    ("root.test", "result.yes", "after_yes.launch", "market_yes.bad"): (Fr(-55), Fr(18, 100)),
                    ("root.test", "result.no", "after_no.stop"): (Fr(-5), Fr(1, 2))},
          vary={"result.yes": [("root", Fr(15, 46), "no_test", "test", Fr(10))]},
          node_ev={"after_yes": Fr(46), "after_no": Fr(0), "launch_now": Fr(10), "market_no": Fr(-26)}))

# Three outcomes, the others sharing in proportion. take: a 0.2 x 100 + b 0.3
# x 0 + c 0.5 x -50 = -5 < 0, so leave. Varying a to p, b and c keep 3 : 5 of
# the rest: take = 100 p - 50 x 5/8 (1 - p) = 131.25 p - 31.25, 0 at p = 5/21.
# (Shared equally it would be 125 p - 25, 0 at 1/5.)
TREES["three_way_vary"] = ("""_forge_version: "5.1.0"
decision_tree:
  name: "Three ways"
  root:
    type: decision
    name: "Take?"
    branches:
      take: {next: n}
      leave: {value: 0}
  nodes:
    n:
      type: chance
      name: "Outcome"
      branches:
        a: {probability: 0.2, value: 100}
        b: {probability: 0.3, value: 0}
        c: {probability: 0.5, value: -50}
""", dict(ev=Fr(0), policy={"root": "leave"}, best=Fr(0), worst=Fr(0), ppos=Fr(0),
          outcomes={("root.leave",): (Fr(0), Fr(1))},
          vary={"n.a": [("root", Fr(5, 21), "leave", "take", Fr(0))]}))

# Two switches: A goes to n (100 p), B is 30, C goes to k, half to n and half
# 50 (50 p + 25). The best is B up to p = 1/10, C to 1/2, A above. At 0.3:
# C, 40. Costs on a chance branch and on a terminal: k's half to n costs 0,
# and D, a terminal worth 45 with a cost of 20, is 25 and never best.
TREES["two_switches"] = ("""_forge_version: "5.1.0"
decision_tree:
  name: "Two switches"
  root:
    type: decision
    name: "Choose"
    branches:
      A: {next: n}
      B: {value: 30}
      C: {next: k}
      D: {cost: 20, value: 45}
  nodes:
    k:
      type: chance
      name: "Half"
      branches:
        via: {probability: 0.5, next: n}
        fixed: {probability: 0.5, value: 50}
    n:
      type: chance
      name: "Hit"
      branches:
        hit: {probability: 0.3, value: 100}
        miss: {probability: 0.7, value: 0}
""", dict(ev=Fr(40), policy={"root": "C"}, best=Fr(100), worst=Fr(0), ppos=Fr(65, 100),
          outcomes={("root.C", "k.via", "n.hit"): (Fr(100), Fr(15, 100)),
                    ("root.C", "k.via", "n.miss"): (Fr(0), Fr(35, 100)),
                    ("root.C", "k.fixed"): (Fr(50), Fr(1, 2))},
          vary={"n.hit": [("root", Fr(1, 10), "B", "C", Fr(30)), ("root", Fr(1, 2), "C", "A", Fr(50))]},
          branch_values={"root": {"A": Fr(30), "B": Fr(30), "C": Fr(40), "D": Fr(25)}}))

# Every choice loses: the least loss is chosen, and nothing is above 0.
# keep: -10; sell: 0.5 x -30 + 0.5 x 0 - 2 = -17. keep, -10.
TREES["all_losses"] = ("""_forge_version: "5.1.0"
decision_tree:
  name: "Losses"
  root:
    type: decision
    name: "Which loss?"
    branches:
      keep: {value: -10}
      sell: {cost: 2, next: m}
  nodes:
    m:
      type: chance
      name: "Price"
      branches:
        down: {probability: 0.5, value: -30}
        flat: {probability: 0.5, value: 0}
""", dict(ev=Fr(-10), policy={"root": "keep"}, best=Fr(-10), worst=Fr(-10), ppos=Fr(0),
          outcomes={("root.keep",): (Fr(-10), Fr(1))}, branch_values={"root": {"keep": Fr(-10), "sell": Fr(-17)}}))

# Probabilities that sum to 1 only as decimals do: thirds written to 16
# digits sum to 0.9999999999999999 in binary, and are the thirds a reader
# means. EV = (90 + 0 - 30) / 3 = 20.
TREES["thirds"] = ("""_forge_version: "5.1.0"
decision_tree:
  name: "Thirds"
  root:
    type: decision
    name: "Go?"
    branches:
      go: {next: t}
      stay: {value: 0}
  nodes:
    t:
      type: chance
      name: "Thirds"
      branches:
        a: {probability: 0.3333333333333333, value: 90}
        b: {probability: 0.3333333333333333, value: 0}
        c: {probability: 0.3333333333333334, value: -30}
""", dict(ev=Fr(20), policy={"root": "go"}))

# Refusals the page asks for: probabilities that sum to 0.99, a negative
# probability, and a cycle
REFUSED_TREES = {
    "sum_0.99": TREES["three_way_vary"][0].replace("probability: 0.5,", "probability: 0.49,"),
    "negative_probability": TREES["three_way_vary"][0].replace("{probability: 0.2,", "{probability: -0.2,")
                                                       .replace("probability: 0.5,", "probability: 0.9,"),
    "cycle": TREES["two_switches"][0].replace("miss: {probability: 0.7, value: 0}", "miss: {probability: 0.7, next: k}"),
    # A branch is a value or the node it leads to, not both
    "value_and_next": TREES["help"][0].replace("invest: {cost: 2000000, next: tech_outcome}",
                                               "invest: {cost: 2000000, value: 1000, next: tech_outcome}"),
}


def close(a, b, rel=1e-12):
    return abs(float(a) - float(b)) <= rel * max(1.0, abs(float(a)), abs(float(b)))


def run(tmp, name, text, *args):
    y = os.path.join(tmp, name + ".yaml")
    o = os.path.join(tmp, name + ".out.yaml")
    with open(y, "w") as f:
        f.write(text)
    if os.path.exists(o):
        os.remove(o)
    r = subprocess.run([FORGE, *args[:1], y, "-o", o, *args[1:]], capture_output=True, text=True)
    if r.returncode or not os.path.exists(o):
        return None, r.stdout + r.stderr
    with open(o) as f:
        return yaml.load(f, Loader=Yaml12), r.stdout


def trees(tmp, report):
    for name, (text, want) in TREES.items():
        got, msg = run(tmp, name, text, "decision-tree")
        if got is None:
            report(f"tree {name}", "refused: " + msg[-200:], "a result")
            continue
        report(f"tree {name} EV", got["root_expected_value"], want["ev"])
        report(f"tree {name} policy", got["decision_policy"], want["policy"])
        for node, ev in want.get("node_ev", {}).items():
            report(f"tree {name} {node} EV", got["node_results"][node]["expected_value"], ev)
        for node, bv in want.get("branch_values", {}).items():
            for b, v in bv.items():
                report(f"tree {name} {node}.{b}", got["node_results"][node]["branch_values"][b], v)
        if "best" in want:
            rp = got["risk_profile"]
            report(f"tree {name} best case", rp["best_case"], want["best"])
            report(f"tree {name} worst case", rp["worst_case"], want["worst"])
            report(f"tree {name} P(value > 0)", rp["probability_positive"], want["ppos"])
            if want["ppos"] == 0:
                report(f"tree {name} P(value > 0) is not -0", str(rp["probability_positive"]), "0.0", NEGATIVE_ZERO)
            outs = {tuple(o["path"]): (o["value"], o["probability"]) for o in rp["outcomes"]}
            report(f"tree {name} outcome paths", sorted(outs), sorted(want["outcomes"]))
            for path, (v, p) in want["outcomes"].items():
                if path in outs:
                    report(f"tree {name} {'>'.join(path)} value", outs[path][0], v)
                    report(f"tree {name} {'>'.join(path)} probability", outs[path][1], p)
        for branch, switches in want.get("vary", {}).items():
            got_v, _ = run(tmp, name + "_vary", text, "decision-tree", "--vary", branch)
            sw = (got_v or {}).get("vary", {}).get("switches", [])
            report(f"tree {name} --vary {branch} switches", len(sw), len(switches))
            for s, (node, at, below, above, value) in zip(sw, switches):
                report(f"tree {name} --vary {branch} at", s["at"], at)
                report(f"tree {name} --vary {branch} choices", (s["decision"], s["below"], s["above"]), (node, below, above))
                report(f"tree {name} --vary {branch} worth there", s["value"], value)
    for name, text in REFUSED_TREES.items():
        got, msg = run(tmp, "refuse_" + name, text, "decision-tree")
        report(f"tree refuses {name}", got is None, True)


# --- Bayesian networks ---------------------------------------------------

def enumerate_posteriors(net, evidence):
    """Each node's posterior, in fractions, by summing the joint."""
    nodes = net["nodes"]
    names = list(nodes)
    states = {n: nodes[n]["states"] for n in names}
    total = Fr(0)
    sums = {n: [Fr(0)] * len(states[n]) for n in names}
    for combo in itertools.product(*(range(len(states[n])) for n in names)):
        a = dict(zip(names, combo))
        if any(states[n][a[n]] != s for n, s in evidence.items()):
            continue
        p = Fr(1)
        for n in names:
            nd = nodes[n]
            if nd.get("parents"):
                row = nd["cpt"][", ".join(states[q][a[q]] for q in nd["parents"])]
            else:
                row = nd["prior"]
            p *= Fr(str(row[a[n]]))
        total += p
        for n in names:
            sums[n][a[n]] += p
    if total == 0:
        return None
    return {n: [s / total for s in sums[n]] for n in names}


NETS = {}
NETS["credit"] = (open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../examples/bayesian.yaml")).read(),
                  [{}, {"economic_conditions": "bad"}, {"default_probability": "high"},
                   {"company_revenue": "low", "default_probability": "high"}])
# Explaining away: rain and a sprinkler both wet the grass. Seeing the grass
# wet raises rain; seeing the sprinkler on as well lowers it again.
NETS["sprinkler"] = ("""_forge_version: "5.1.0"
bayesian_network:
  name: "Grass"
  nodes:
    rain:
      type: discrete
      states: ["yes", "no"]
      prior: [0.2, 0.8]
    sprinkler:
      type: discrete
      states: ["on", "off"]
      prior: [0.1, 0.9]
    wet:
      type: discrete
      states: ["wet", "dry"]
      parents: [rain, sprinkler]
      cpt:
        "yes, on": [0.99, 0.01]
        "yes, off": [0.8, 0.2]
        "no, on": [0.9, 0.1]
        "no, off": [0.0, 1.0]
""", [{}, {"wet": "wet"}, {"wet": "wet", "sprinkler": "on"}, {"wet": "dry"}, {"rain": "no", "sprinkler": "off"}])
# A chain of four with three states, evidence at the far end and in the middle
NETS["chain"] = ("""_forge_version: "5.1.0"
bayesian_network:
  name: "Chain"
  nodes:
    a:
      type: discrete
      states: [lo, mid, hi]
      prior: [0.25, 0.5, 0.25]
    b:
      type: discrete
      states: [lo, mid, hi]
      parents: [a]
      cpt:
        lo: [0.7, 0.2, 0.1]
        mid: [0.15, 0.7, 0.15]
        hi: [0.05, 0.25, 0.7]
    c:
      type: discrete
      states: [x, y]
      parents: [b]
      cpt:
        lo: [0.9, 0.1]
        mid: [0.5, 0.5]
        hi: [0.2, 0.8]
    d:
      type: discrete
      states: [p, q]
      parents: [c, a]
      cpt:
        "x, lo": [0.6, 0.4]
        "x, mid": [0.5, 0.5]
        "x, hi": [0.3, 0.7]
        "y, lo": [0.1, 0.9]
        "y, mid": [0.35, 0.65]
        "y, hi": [0.95, 0.05]
""", [{}, {"d": "p"}, {"c": "y"}, {"d": "q", "b": "mid"}, {"c": "x", "d": "p"}])


def bayes(tmp, report):
    for name, (text, cases) in NETS.items():
        net = yaml.safe_load(text)["bayesian_network"]
        for ev in cases:
            args = ["bayesian"] + [x for k, v in ev.items() for x in ("-e", f"{k}={v}")]
            label = f"net {name} " + (", ".join(f"{k}={v}" for k, v in ev.items()) or "no evidence")
            got, msg = run(tmp, name, text, *args)
            want = enumerate_posteriors(net, ev)
            if got is None:
                report(label, "refused: " + msg[-200:], "a result")
                continue
            for n, q in got["queries"].items():
                report(f"{label}: {n} states", q["states"], net["nodes"][n]["states"])
                for s, p, w in zip(q["states"], q["probabilities"], want[n]):
                    report(f"{label}: P({n}={s})", p, w)
                best = max(range(len(want[n])), key=lambda i: want[n][i])
                if list(want[n]).count(want[n][best]) == 1:
                    report(f"{label}: {n} most likely", q["most_likely"], q["states"][best])
            for n in net["nodes"]:
                if n not in ev:
                    report(f"{label}: {n} answered", n in got["queries"], True)
    # Evidence of probability 0 (no rain, sprinkler off, wet) has no posterior,
    # with rain never falling (prior 0) and the grass wet with the sprinkler
    # off, or with every node known
    text = NETS["sprinkler"][0]
    got, _ = run(tmp, "sprinkler", text.replace("prior: [0.2, 0.8]", "prior: [0.0, 1.0]"), "bayesian", "-e", "sprinkler=off", "-e", "wet=wet")
    report("net sprinkler: evidence of probability 0 refused", got is None, True)
    got, _ = run(tmp, "sprinkler", text, "bayesian", "-e", "rain=no", "-e", "sprinkler=off", "-e", "wet=wet")
    report("net sprinkler: evidence of probability 0 refused, all nodes known", got is None, True)
    got, _ = run(tmp, "sprinkler", text, "bayesian")
    with open(os.path.join(tmp, "sprinkler.out.yaml")) as f:
        old = yaml.safe_load(f)
    report("net sprinkler: -o read by a YAML 1.1 reader keeps yes and no", old["queries"]["rain"]["states"], ["yes", "no"])


# A prior that is a formula over the model's scalars, worked out under a
# scenario, and a named query read by a formula. P(bad | big) = p x 0.6 /
# (p x 0.6 + (1 - p) x 0.1): 0.12 / 0.2 = 3/5 at p = 0.2, 0.3 / 0.35 = 6/7
# under stress, p = 0.5.
LINKED = """_forge_version: "5.6.0"
outlook:
  p_bad: 0.2
bayesian_network:
  name: "F"
  nodes:
    econ:
      type: discrete
      states: [good, bad]
      prior: ["=1 - outlook.p_bad", "=outlook.p_bad"]
    loss:
      type: discrete
      states: [small, big]
      parents: [econ]
      cpt:
        good: [0.9, 0.1]
        bad: [0.4, 0.6]
  queries:
    big_given_bad: {node: econ, evidence: {loss: big}}
risk:
  pbad_post: {formula: "=bayesian_network.big_given_bad.bad"}
scenarios:
  stress:
    p_bad: 0.5
"""


def linked(tmp, report):
    y = os.path.join(tmp, "linked.yaml")
    with open(y, "w") as f:
        f.write(LINKED)
    for args, want in (((), Fr(3, 5)), (("--scenario", "stress"), Fr(6, 7))):
        r = subprocess.run([FORGE, "calculate", y, "--dry-run", *args], capture_output=True, text=True)
        line = [x for x in r.stdout.splitlines() if "risk.pbad_post =" in x]
        got = float(line[0].split("=")[1]) if line else None
        report(f"named query read by a formula {' '.join(args) or 'as written'}", got is not None and close(got, want, 1e-14), True)
    got, _ = run(tmp, "linked_b", LINKED, "bayesian", "--scenario", "stress", "-q", "econ", "-e", "loss=big")
    # With --query, -o holds that node's answer alone
    report("bayesian --scenario stress: P(econ=bad | loss=big)", got["probabilities"][1], Fr(6, 7))
    # Two choices worth the same, 0.5 x 0.2 + 0.5 x 0.4 against 0.3 (binary
    # gives 0.30000000000000004): flagged as a tie, not chosen by the numbers
    tie = TREES["help"][0].split("  root:")[0] + """  root:
    type: decision
    name: "Pick"
    branches:
      a: {next: c}
      b: {value: 0.3}
  nodes:
    c:
      type: chance
      name: "C"
      branches:
        x: {probability: 0.5, value: 0.2}
        y: {probability: 0.5, value: 0.4}
"""
    y = os.path.join(tmp, "tie.yaml")
    with open(y, "w") as f:
        f.write(tie)
    r = subprocess.run([FORGE, "decision-tree", y], capture_output=True, text=True)
    report("a tie is flagged", "equally good: b" in r.stdout, True)
    # a = 0.4 - 0.2 p against 0.3: a up to p = 1/2, b above
    got, _ = run(tmp, "tie_vary", tie, "decision-tree", "--vary", "c.x")
    sw = got["vary"]["switches"]
    report("a tie's --vary switch", [(s["below"], s["above"], round(s["at"], 12)) for s in sw], [("a", "b", 0.5)])


def main():
    differ, held, count = [], [], [0]

    def report(name, got, want, hold=None):
        count[0] += 1
        num = lambda v: isinstance(v, (int, float, Fr)) and not isinstance(v, bool)
        same = close(got, want) if num(got) and num(want) else got == want
        if not same:
            (held if hold or name in HELD else differ).append((name, got, want, HELD.get(name, hold)))

    with tempfile.TemporaryDirectory() as tmp:
        trees(tmp, report)
        bayes(tmp, report)
        linked(tmp, report)
    for name, got, want, item in held:
        print(f"held  {name}: Forge {got}, outside {want}  ({item})")
    for name, got, want, _ in differ:
        print(f"NEW   {name}: Forge {got}, outside {want}")
    print(f"{count[0]} checks: {count[0] - len(held) - len(differ)} agree, {len(held)} held, {len(differ)} new")
    # --fail: exit 1 when a difference is held by no item
    sys.exit(1 if differ and "--fail" in sys.argv[1:] else 0)


if __name__ == "__main__":
    main()
