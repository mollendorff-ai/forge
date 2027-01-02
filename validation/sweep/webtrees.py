"""Random decision trees and Bayesian networks, each solved again in Python.

    FORGE=../../target/release/forge python3 webtrees.py --fail

trees.py holds trees and networks small enough to solve by hand. Here they
are drawn: trees of up to 14 nodes that several branches share, costs on any
branch, chances of 0, ties; networks of up to 9 nodes with up to three
parents, named queries, rare states and states with awkward names, in any
order in the file; and wide networks of up to 40 nodes.

A tree is solved in fractions from its definition (forge decision-tree
--help): a chance node is its expected value, a decision its best branch, a
branch's cost is taken from what follows. Held against it: every node's value
and every branch's, the choice at each decision (any of them, when they tie),
each path under the policy with its value and its chance, the best and worst
case, P(value > 0), and what is printed of them. With --vary, each node's
value is a line in that chance or a chain of lines (no path meets a node
twice), so every point where a choice changes is worked out exactly.

A network's posteriors come from the whole joint distribution, summed by
numpy; a wide network's from numpy's einsum, which contracts the same product
in an order of its own. Evidence no state can give must be refused.
"""
import os
import random
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor
from fractions import Fraction as Fr

import numpy as np
import yaml

FORGE = os.path.abspath(os.environ.get("FORGE", "../../target/release/forge"))
TREES, NETS, WIDE = 1500, 1200, 150
# A kind of difference -> the roadmap item that holds it
HELD = {
    "evidence left out": "E-BAYESIAN-EVIDENCE-LEFT-OUT",
    "impossible evidence given zeros": "E-BAYESIAN-IMPOSSIBLE-EVIDENCE",
    "vary: a switch where two choices only meet at 0 or 1": "E-TREE-VARY-SWITCH-AT-THE-END",
}


class Yaml12(yaml.SafeLoader):
    """YAML 1.2's booleans only: yes, no, on and off are text."""


Yaml12.yaml_implicit_resolvers = {
    k: [(t, rx) for t, rx in v if t != "tag:yaml.org,2002:bool"] for k, v in yaml.SafeLoader.yaml_implicit_resolvers.items()}


def close(a, b, scale=1.0, rel=1e-11):
    return abs(float(a) - float(b)) <= rel * max(abs(float(scale)), abs(float(b)), 1e-300)


def run(tmp, name, text, *args):
    """Forge's -o, read back, and what it printed."""
    y, o = os.path.join(tmp, name + ".yaml"), os.path.join(tmp, name + ".out.yaml")
    with open(y, "w") as f:
        f.write(text)
    if os.path.exists(o):
        os.remove(o)
    r = subprocess.run([FORGE, args[0], y, "-o", o, *args[1:]], capture_output=True, text=True)
    if r.returncode or not os.path.exists(o):
        return None, r.stdout + r.stderr
    with open(o) as f:
        return yaml.load(f, Loader=Yaml12), r.stdout


# --- Trees ---------------------------------------------------------------

def draw_tree(rng):
    """Nodes in the order a parent comes before its children; nodes[0] is root."""
    n = rng.randint(1, 14)
    names = ["root"] + [f"n{i}" for i in range(1, n)]
    size = rng.choice([1, 10, 1000, 10 ** 6, 10 ** 9])
    tied = rng.random() < 0.25      # whole numbers from 0 to 4: choices tie

    def money():
        if tied:
            return Fr(rng.randint(0, 4))
        return Fr(rng.randint(-10 ** 4, 10 ** 4) * size, rng.choice([1, 10, 100]) * 10 ** 4)
    nodes, needed = {}, list(names[1:])
    for i, name in enumerate(names):
        kind = rng.choice(["decision", "chance"])
        k = rng.randint(1 if rng.random() < 0.1 else 2, 4)
        branches = {}
        if kind == "chance":
            cuts = sorted(rng.randint(0, 1000) for _ in range(k - 1))
            probs = [Fr(b - a, 1000) for a, b in zip([0] + cuts, cuts + [1000])]
        for j in range(k):
            b = {}
            if kind == "chance":
                b["probability"] = probs[j]
            later = names[i + 1:]
            if later and (needed and needed[0] in later and j == 0 or rng.random() < 0.55):
                # a node no one leads to yet, or any later one, shared
                to = needed[0] if j == 0 and needed and needed[0] in later else rng.choice(later)
                b["next"] = to
                if to in needed:
                    needed.remove(to)
            else:
                b["value"] = money()
            if rng.random() < 0.3:
                b["cost"] = abs(money())
            branches[f"b{j}"] = b
        nodes[name] = (kind, branches)
    return nodes


def num(x):
    """A fraction as the decimal it is."""
    s = f"{x.numerator * 10 ** 12 // x.denominator:d}"
    neg, s = s.startswith("-"), s.lstrip("-").rjust(13, "0")
    return ("-" if neg else "") + (s[:-12] + "." + s[-12:]).rstrip("0").rstrip(".")


def tree_yaml(nodes, rng):
    def node(name, pad):
        kind, br = nodes[name]
        out = [f"{pad}type: {kind}", f'{pad}name: "N {name}"', f"{pad}branches:"]
        for b, d in br.items():
            keys = ", ".join(f"{k}: {v if k == 'next' else num(v)}" for k, v in d.items())
            out.append(f"{pad}  {b}: {{{keys}}}")
        return out
    out = ['_forge_version: "5.7.0"', "decision_tree:", '  name: "T"', "  root:", *node("root", "    ")]
    rest = [n for n in nodes if n != "root"]
    rng.shuffle(rest)
    if rest:
        out.append("  nodes:")
        for n in rest:
            out += [f"    {n}:", *node(n, "      ")]
    return "\n".join(out) + "\n"


def solve(nodes):
    ev, bv = {}, {}
    for name in reversed(list(nodes)):
        kind, br = nodes[name]
        bv[name] = {b: (ev[d["next"]] if "next" in d else d["value"]) - d.get("cost", 0) for b, d in br.items()}
        ev[name] = max(bv[name].values()) if kind == "decision" else sum(d["probability"] * bv[name][b] for b, d in br.items())
    return ev, bv


def paths(nodes, policy, at="root", p=Fr(1), paid=Fr(0), so_far=()):
    kind, br = nodes[at]
    for b, d in br.items():
        if kind == "decision" and policy[at] != b:
            continue
        q = p * d.get("probability", 1)
        here, cost = (*so_far, f"{at}.{b}"), paid + d.get("cost", 0)
        if "next" in d:
            yield from paths(nodes, policy, d["next"], q, cost, here)
        else:
            yield here, d["value"] - cost, q


def reached(nodes, start="root"):
    seen, todo = set(), [start]
    while todo:
        n = todo.pop()
        if n not in seen:
            seen.add(n)
            todo += [d["next"] for d in nodes[n][1].values() if "next" in d]
    return seen


def lines(nodes, vary):
    """Each decision's changes of choice as vary = (node, branch) goes 0 to 1:
    [(at, below, above, worth)], or None where two choices tie over a range.
    A function of p is its values at sorted points, straight between them."""
    vn, vb = vary
    rest = 1 - nodes[vn][1][vb]["probability"]

    def at(f, p):
        for (x0, y0), (x1, y1) in zip(f, f[1:]):
            if x0 <= p <= x1:
                return y0 + (y1 - y0) * (p - x0) / (x1 - x0)
        raise ValueError(p)
    fs, changes = {}, {}
    for name in reversed(list(nodes)):
        kind, br = nodes[name]
        bf = {}
        for b, d in br.items():
            f = fs[d["next"]] if "next" in d else [(Fr(0), d["value"]), (Fr(1), d["value"])]
            bf[b] = [(x, y - d.get("cost", 0)) for x, y in f]
        xs = sorted({x for f in bf.values() for x, _ in f})
        if kind == "chance":
            if name == vn:      # its children do not hold it, so they are constant
                v = {b: f[0][1] for b, f in bf.items()}
                other = sum(d["probability"] * v[b] for b, d in br.items() if b != vb) / rest
                fs[name] = [(Fr(0), other), (Fr(1), v[vb])]
            else:
                fs[name] = [(x, sum(d["probability"] * at(bf[b], x) for b, d in br.items())) for x in xs]
            continue
        cross = set(xs)
        names = list(bf)
        for i, a in enumerate(names):
            for c in names[i + 1:]:
                for x0, x1 in zip(xs, xs[1:]):
                    g0, g1 = at(bf[a], x0) - at(bf[c], x0), at(bf[a], x1) - at(bf[c], x1)
                    if g0 * g1 < 0:
                        cross.add(x0 + (x1 - x0) * g0 / (g0 - g1))
        xs = sorted(cross)
        fs[name] = [(x, max(at(f, x) for f in bf.values())) for x in xs]
        best, found, tie = None, [], False
        for x0, x1 in zip(xs, xs[1:]):
            mid = (x0 + x1) / 2
            vals = {b: at(f, mid) for b, f in bf.items()}
            top = [b for b in vals if vals[b] == max(vals.values())]
            tie |= len(top) > 1
            if best is not None and top[0] != best:
                found.append((x0, best, top[0], at(fs[name], x0)))
            best = top[0]
        changes[name] = None if tie else found
    return changes


def money_printed(text):
    return float(text.replace("$", "").replace(",", ""))


def check_tree(job):
    i, tmp = job
    rng = random.Random(f"tree {i}")
    nodes = draw_tree(rng)
    text = tree_yaml(nodes, rng)
    out, name = [], f"tree{i}"

    def say(kind, got, want):
        out.append((kind, name, got, want))
    got, msg = run(tmp, name, text, "decision-tree")
    if got is None:
        say("tree refused", msg.strip()[-160:], "a result")
        return out, 1
    ev, bv = solve(nodes)
    scale = max(abs(v) for b in bv.values() for v in b.values()) or 1
    n = 0
    live = reached(nodes)
    if not live <= set(got["node_results"]):
        say("tree nodes", sorted(got["node_results"]), sorted(live))
        return out, 1
    for m in got["node_results"]:
        r = got["node_results"][m]
        n += 1 + len(bv[m])
        if not close(r["expected_value"], ev[m], scale):
            say("tree value", (m, r["expected_value"]), float(ev[m]))
        if set(r["branch_values"]) != set(bv[m]):
            say("tree branches", sorted(r["branch_values"]), sorted(bv[m]))
            continue
        for b, v in bv[m].items():
            if not close(r["branch_values"][b], v, scale):
                say("tree branch value", (m, b, r["branch_values"][b]), float(v))
    policy = got["decision_policy"]
    decisions = {m for m in got["node_results"] if nodes[m][0] == "decision"}
    if set(policy) != decisions:
        say("tree policy names", sorted(policy), sorted(decisions))
        return out, n
    for m, c in policy.items():
        n += 1
        if bv[m][c] != max(bv[m].values()):
            say("tree choice", (m, c), {b: float(v) for b, v in bv[m].items()})
    want = sorted((p, v, q) for p, v, q in paths(nodes, policy) if q > 0)
    rp = got["risk_profile"]
    have = sorted((tuple(o["path"]), o["value"], o["probability"]) for o in rp["outcomes"])
    n += 3 + 2 * len(want)
    if [w[0] for w in want] != [h[0] for h in have]:
        say("tree paths", [h for h in have if h[0] not in {w[0] for w in want}][:2], [w[0] for w in want if w[0] not in {h[0] for h in have}][:2])
    else:
        for w, h in zip(want, have):
            if not close(h[1], w[1], scale) or not close(h[2], w[2], 1):
                say("tree outcome", h, (float(w[1]), float(w[2])))
    for key, v, s in (("best_case", max(w[1] for w in want), scale), ("worst_case", min(w[1] for w in want), scale),
                      ("probability_positive", sum(w[2] for w in want if w[1] > 0), 1)):
        if not close(rp[key], v, s):
            say("tree " + key, rp[key], float(v))
    # What is printed
    shown = re.search(r"Expected Value: (-?\$[\d,.]+)", msg)
    if not shown or abs(money_printed(shown.group(1)) - float(ev["root"])) > 0.0051 + 1e-11 * float(scale):
        say("tree printed value", shown and shown.group(1), float(ev["root"]))
    for m, block in re.findall(r'At "(\w+)": choose "\w+"\n((?:         .*\n)+)', msg):
        for line in block.splitlines():
            k = re.match(r"\s+(b\d) (-?\$[\d,.]+)", line)
            if k:
                n += 1
                if abs(money_printed(k.group(2)) - float(bv[m][k.group(1)])) > 0.0051 + 1e-11 * float(scale):
                    say("tree printed branch", line.strip(), float(bv[m][k.group(1)]))
    # Where a choice changes
    chances = [(m, b) for m in live if nodes[m][0] == "chance" for b, d in nodes[m][1].items() if d["probability"] < 1]
    if not chances:
        return out, n
    vary = rng.choice(sorted(chances))
    got, msg = run(tmp, name + "v", text, "decision-tree", "--vary", ".".join(vary))
    if got is None:
        say("vary refused", msg.strip()[-160:], "a result")
        return out, n + 1
    have = {}
    for s in got["vary"]["switches"]:
        have.setdefault(s["decision"], []).append(s)
    for m, want in lines(nodes, vary).items():
        if want is None or m not in live:
            continue
        n += 1
        mine = have.get(m, [])
        ok = len(mine) == len(want) and all(
            close(s["at"], w[0], 1, 1e-9) and (s["below"], s["above"]) == w[1:3] and close(s["value"], w[3], scale, 1e-9)
            for s, w in zip(mine, want))
        # A choice that is only equalled at 0 or at 1 never changes
        inside = [s for s in mine if 1e-6 < s["at"] < 1 - 1e-6]
        if not ok:
            say("vary: a switch where two choices only meet at 0 or 1" if len(inside) == len(want) < len(mine) else "vary switches", (".".join(vary), m, [(s["at"], s["below"], s["above"], s["value"]) for s in mine]),
                [(float(w[0]), w[1], w[2], float(w[3])) for w in want])
    return out, n


# --- Networks ------------------------------------------------------------

AWKWARD = ["yes", "no", "on", "off", "true", "null", "1", "0", "2.50", "1e3", "low", "high", "très élevé", "低", "a b", "x-y",
           "North/South", "=up", "#1", "50%", "q.r", "~"]


def draw_row(rng, k, rare):
    if rare:        # one in a hundred million
        first = [Fr(rng.randint(1, 99), 10 ** 10) for _ in range(k - 1)]
        row = [*first, 1 - sum(first)]
        rng.shuffle(row)
        return row
    cuts = sorted(rng.randint(0, 100) for _ in range(k - 1))
    return [Fr(b - a, 100) for a, b in zip([0] + cuts, cuts + [100])]


def draw_net(rng, count, parents, states):
    net = {}
    rare = rng.random() < 0.2
    awkward = rng.random() < 0.3
    for i in range(count):
        k = rng.randint(2, states)
        names = rng.sample(AWKWARD, k) if awkward else [f"s{j}" for j in range(k)]
        ps = rng.sample(list(net), min(len(net), rng.randint(0, parents)))
        size = [len(net[p][0]) for p in ps]
        rows = {ix: draw_row(rng, k, rare and rng.random() < 0.5) for ix in np.ndindex(*size)}
        net[f"v{i}"] = (names, ps, rows)
    return net


def q(s):
    return '"' + s.replace('"', '\\"') + '"'


def net_yaml(net, rng, queries):
    out = ['_forge_version: "5.7.0"', "bayesian_network:", '  name: "B"', "  nodes:"]
    order = list(net)
    rng.shuffle(order)
    for n in order:
        names, ps, rows = net[n]
        out += [f"    {n}:", "      type: discrete", f"      states: [{', '.join(map(q, names))}]"]
        if ps:
            out += [f"      parents: [{', '.join(ps)}]", "      cpt:"]
            for ix, row in rows.items():
                key = ", ".join(net[p][0][j] for p, j in zip(ps, ix))
                out.append(f"        {q(key)}: [{', '.join(map(num, row))}]")
        else:
            out.append(f"      prior: [{', '.join(map(num, rows[()]))}]")
    if queries:
        out.append("  queries:")
        for name, (node, ev) in queries.items():
            e = ", ".join(f"{k}: {q(v)}" for k, v in ev.items())
            out.append(f"    {name}: {{node: {node}, evidence: {{{e}}}}}" if ev else f"    {name}: {{node: {node}}}")
        out.append("read:")
        for name, (node, _) in queries.items():
            first = net[node][0][0]
            out.append(f'  {name}_first: {{formula: "=bayesian_network.{name}.{first}"}}')
    return "\n".join(out) + "\n"


def posteriors(net, ev):
    """Each node's posterior by einsum over the tables, None when impossible."""
    ids = {n: i for i, n in enumerate(net)}
    ops = []
    for n, (names, ps, rows) in net.items():
        t = np.array([[float(x) for x in rows[ix]] for ix in np.ndindex(*[len(net[p][0]) for p in ps])])
        ops += [t.reshape([len(net[p][0]) for p in ps] + [len(names)]), [ids[p] for p in ps] + [ids[n]]]
    for n, s in ev.items():
        ops += [np.array([float(x == s) for x in net[n][0]]), [ids[n]]]
    out = {}
    if len(net) <= 9:
        joint = np.einsum(*ops, list(range(len(net))), optimize="greedy")
        total = joint.sum()
        if total == 0:
            return None
        for n, i in ids.items():
            out[n] = joint.sum(axis=tuple(j for j in range(len(net)) if j != i)) / total
        return out
    for n, i in ids.items():
        v = np.einsum(*ops, [i], optimize="greedy")
        if v.sum() == 0:
            return None
        out[n] = v / v.sum()
    return out


def check_net(job):
    i, tmp, wide = job
    rng = random.Random(f"net {wide} {i}")
    net = draw_net(rng, rng.randint(15, 40), 2, 3) if wide else draw_net(rng, rng.randint(1, 9), 3, 4)
    plain = all(re.fullmatch(r"s\d", s) for names, _, _ in net.values() for s in names)
    out, n, name = [], 0, f"{'wide' if wide else 'net'}{i}"

    def say(kind, got, want):
        out.append((kind, name, got, want))

    def draw_ev():
        return {v: rng.choice(net[v][0]) for v in rng.sample(list(net), rng.randint(0, min(3, len(net) - 1)))}
    queries = {}
    if plain and not wide:
        for j in range(2):
            ev = draw_ev()
            if posteriors(net, ev) is not None:
                queries[f"q{j}"] = (rng.choice([v for v in net if v not in ev]), ev)
    text = net_yaml(net, rng, queries)
    for ev in ({}, draw_ev(), draw_ev()):
        want = posteriors(net, ev)
        got, msg = run(tmp, name, text, "bayesian", *[x for k, v in ev.items() for x in ("-e", f"{k}={v}")])
        n += 1
        if got is not None and got["evidence"] != ev:
            say("evidence left out" if any("=" in s for s in ev.values()) else "net evidence", (ev, got["evidence"]), "the evidence given, or a refusal")
            continue
        if want is None or got is None:
            if got is not None and not any(x for r in got["queries"].values() for x in r["probabilities"]):
                say("impossible evidence given zeros", ev, "a refusal")
            elif (want is None) != (got is None):
                say("net refusal", (ev, msg.strip()[-200:] if got is None else "answered"), "no posterior" if want is None else "a result")
            continue
        if set(got["queries"]) != set(net) - set(ev):
            say("net nodes", sorted(got["queries"]), sorted(set(net) - set(ev)))
        for v, r in got["queries"].items():
            n += 1
            p = want[v]
            if r["states"] != net[v][0]:
                say("net states", (v, r["states"]), net[v][0])
            elif not all(close(a, b, max(b, 1e-6), 1e-9) for a, b in zip(r["probabilities"], p)):
                say("net posterior", (ev, v, r["probabilities"]), p.tolist())
            elif p.max() - p[net[v][0].index(r["most_likely"])] > 1e-12:
                say("net most likely", (v, r["most_likely"]), p.tolist())
    if queries:
        y = os.path.join(tmp, name + ".yaml")
        r = subprocess.run([FORGE, "calculate", y], capture_output=True, text=True)
        with open(y) as f:
            stored = yaml.load(f, Loader=Yaml12)
        for k, (node, ev) in queries.items():
            n += 1
            v, w = stored["read"][f"{k}_first"].get("value"), posteriors(net, ev)[node][0]
            if r.returncode or v is None or not close(v, w, max(w, 1e-6), 1e-9):
                say("net query", (k, node, ev, v, (r.stdout + r.stderr)[-200:] if r.returncode else ""), float(w))
    return out, n


def check_forms(job):
    """Evidence that is not name=state says nothing Forge can use: refused."""
    _, tmp = job
    net = {"rain": (["yes", "no"], [], {(): [Fr(1, 5), Fr(4, 5)]}),
           "wet": (["yes", "no"], ["rain"], {(0,): [Fr(9, 10), Fr(1, 10)], (1,): [Fr(1, 10), Fr(9, 10)]})}
    text, out = net_yaml(net, random.Random(1), {}), []
    forms = ["rain", "rain: yes", "rain:yes", "rain is yes", "rain==yes", "rain=yes=no"]
    for f in forms:
        got, _ = run(tmp, "forms", text, "bayesian", "-q", "wet", "-e", f)
        if got is not None:
            out.append(("evidence left out", "forms", (f, got["probabilities"]), "a refusal"))
    got, _ = run(tmp, "forms", text, "bayesian", "-q", "wet", "-e", "rain=yes")
    if got is None or not close(got["probabilities"][0], 0.9):
        out.append(("net evidence", "forms", got, 0.9))
    return out, len(forms) + 1


def main():
    only = sys.argv[sys.argv.index("--only") + 1] if "--only" in sys.argv else ""
    new, checks, held = [], 0, {}
    with tempfile.TemporaryDirectory() as tmp, ProcessPoolExecutor(os.cpu_count()) as pool:
        for what, fn, jobs in (("trees", check_tree, [(i, tmp) for i in range(TREES)]),
                               ("networks", check_net, [(i, tmp, False) for i in range(NETS)]),
                               ("wide networks", check_net, [(i, tmp, True) for i in range(WIDE)]),
                               ("forms of evidence", check_forms, [(0, tmp)])):
            if only and only != what:
                continue
            bad = 0
            for out, n in pool.map(fn, jobs, chunksize=10):
                checks += n
                for d in out:
                    if d[0] in HELD:
                        held[d[0]] = held.get(d[0], 0) + 1
                    else:
                        new.append(d)
                        bad += 1
            print(f"{what}: {len(jobs)}, {bad} new differences")
    for kind, k in held.items():
        print(f"held: {k} {kind} ({HELD[kind]})")
    kinds = {}
    for d in new:
        kinds.setdefault(d[0], []).append(d)
    for kind, ds in kinds.items():
        print(f"NEW {kind}: {len(ds)}")
        for d in ds[:4]:
            print(f"  {d[1]}: Forge {d[2]}\n    should be {d[3]}")
    print(f"{checks} checks, {len(new)} new differences")
    if "--fail" in sys.argv and new:
        sys.exit(1)


if __name__ == "__main__":
    main()
