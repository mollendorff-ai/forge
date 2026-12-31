#!/usr/bin/env python3
"""An answer does not depend on the unit of money: dollars, cents or millions.

Every amount of a model is multiplied by the same number k. Then each figure of
an analysis is either an amount (k times what it was) or a rate, a chance, a
count or a time (what it was), and nothing else may change: no equilibrium
lost, no root missed, no decision turned. The rule needs no other engine.

    FORGE=../../target/release/forge python3 -I scales.py --fail
"""
import json
import os
import re
import subprocess
import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prints  # noqa: E402

FORGE = os.environ.get('FORGE', 'forge')
KS = [1e-6, 1e-4, 0.01, 100.0, 1e4, 1e6, 1e9, 1e12]
n = prints.num

# name: formula over amounts {x} (scaled) in a table t.f of flows; degree 1 or 0
FLOWS = [-1000.0, 210.5, 340.25, 410.75, 388.5]
DATES = ['2024-01-15', '2024-07-01', '2025-03-20', '2026-02-28', '2027-01-15']
FUNCS = {
    'irr': '=IRR(t.f)', 'xirr': '=XIRR(t.f, t.d)', 'mirr': '=MIRR(t.f, 0.1, 0.12)',
    'npv': '=NPV(0.1, t.f)', 'xnpv': '=XNPV(0.1, t.f, t.d)',
    'rate': '=RATE(48, -{p:22.75}, {p:1000})', 'nper': '=NPER(0.01, -{p:22.75}, {p:900})',
    'pmt': '=PMT(0.01, 48, {p:1000})', 'pv': '=PV(0.01, 48, -{p:22.75})', 'fv': '=FV(0.01, 48, -{p:22.75}, -{p:100})',
    'ipmt': '=IPMT(0.01, 7, 48, {p:1000})', 'ppmt': '=PPMT(0.01, 7, 48, {p:1000})',
    'cumipmt': '=CUMIPMT(0.01, 48, {p:1000}, 3, 9, 0)', 'cumprinc': '=CUMPRINC(0.01, 48, {p:1000}, 3, 9, 0)',
    'sln': '=SLN({p:1000}, {p:130}, 7)', 'syd': '=SYD({p:1000}, {p:130}, 7, 3)', 'db': '=DB({p:1000}, {p:130}, 7, 3)',
    'ddb': '=DDB({p:1000}, {p:130}, 7, 3)', 'vdb': '=VDB({p:1000}, {p:130}, 7, 1.5, 3.25)',
    'rri': '=RRI(5, {p:1000}, {p:1610})', 'stdev': '=STDEV(t.f)', 'median': '=MEDIAN(t.f)', 'pct': '=PERCENTILE(t.f, 0.3)', 'correl': '=CORREL(t.f, t.g)',
    'slope': '=SLOPE(t.f, t.g)', 'intercept': '=INTERCEPT(t.f, t.g)', 'rsq': '=RSQ(t.f, t.g)',
    'forecast': '=FORECAST({p:300}, t.f, t.g)',
    'rank': '=RANK({p:340.25}, t.f)', 'match': '=MATCH({p:410.75}, t.f, 0)', 'large': '=LARGE(t.f, 2)',
    'countif': '=COUNTIF(t.f, ">" & {p:340})', 'sumif': '=SUMIF(t.f, ">=" & {p:340.25})', 'countif_eq': '=COUNTIF(t.f, {p:340.25})',
    'eq': '=IF({p:340.25} + {p:70.5} = {p:410.75}, 1, 2)', 'gt': '=IF({p:340.25} > {p:340.2499}, 1, 2)',
    'mod': '=MOD({p:1000}, {p:340.25})',
    'variance_pct': '=VARIANCE_PCT({p:120}, {p:100})', 'status': '=VARIANCE_STATUS({p:120}, {p:100}, 0.1)',
    'be_units': '=BREAKEVEN_UNITS({p:7000}, {p:100}, {p:28})', 'be_revenue': '=BREAKEVEN_REVENUE({p:7000}, 0.72)',
    'accrint': '=ACCRINT(DATE(2024,1,1), DATE(2024,7,1), DATE(2024,5,1), 0.06, {p:1000}, 2, 0)',
    'mround': '=MROUND({p:1003}, {p:50})', 'ceiling': '=CEILING({p:1003}, {p:50})', 'floor': '=FLOOR({p:1003}, {p:50})',
    'lookup': '=XLOOKUP({p:388.5}, t.f, t.g)', 'geomean': '=GEOMEAN({p:3}, {p:12}, {p:7})',
    'dollar_mode': '=MODE({p:5}, {p:7}, {p:5})', 'unique': '=COUNTUNIQUE(t.f)',
    'quartile': '=QUARTILE(t.f, 1)',
}


def functions(k, name):
    f = re.sub(r'\{p:([\d.]+)\}', lambda m: n(float(m.group(1)) * k), FUNCS[name])
    g = [55.0, 61.5, 72.25, 80.0, 96.5]
    f = f.replace('"', '\\"')
    return f"""_forge_version: "5.1.0"
t:
  d: [{', '.join(DATES)}]
  f: [{', '.join(n(x * k) for x in FLOWS)}]
  g: [{', '.join(n(x * k) for x in g)}]
r:
  out:
    formula: "{f}"
"""


def seek(k):
    return f"""_forge_version: "5.1.0"
i:
  price: {n(12.5 * k)}
  units: 1000
  cost: {n(7.25 * k)}
  fixed: {n(4100 * k)}
r:
  profit:
    formula: "=i.units * (i.price - i.cost) - i.fixed"
  margin:
    formula: "=profit / (i.units * i.price)"
"""


def variance(k, up=1.0):
    rows = [('a', 100.0, 103.7), ('b', 0.37, 0.52), ('c', 5200.0, 5200.0), ('d', 7.0, 6.31)]
    return '_forge_version: "5.1.0"\nm:\n' + ''.join(f'  {x}: {n((v if up else b) * k)}\n' for x, b, v in rows)


def game3(k):
    return f"""_forge_version: "5.7.0"
games:
  hd:
    players: [me, you]
    strategies: [hawk, dove]
    symmetric: true
    payoffs:
      hawk: {{hawk: {n(-2.5 * k)}, dove: {n(4 * k)}}}
      dove: {{hawk: 0, dove: {n(2 * k)}}}
    dynamics:
      start: {{hawk: 0.1, dove: 0.9}}
      baseline: {n(3 * k)}
      generations: 30
  pd:
    players: [me, you]
    strategies: [c, d]
    symmetric: true
    payoffs:
      c: {{c: {n(3 * k)}, d: 0}}
      d: {{c: {n(5 * k)}, d: {n(1 * k)}}}
  axelrod:
    tournament:
      round: pd
      players: {{tft: tit_for_tat, ad: always_defect, grim: grim_trigger, wsls: win_stay_lose_shift, gtft: generous_tit_for_tat}}
      continuation: 0.95
      noise: 0.01
"""


def risk(method):
    def make(k):
        if k < 0:
            return None
        return prints.realopt(k).replace('black_scholes', method)
    return make


ANALYSES = [(c, nm, mk, []) for c, ms in prints.COMMANDS.items() if c != 'bayesian' for nm, mk in ms]
ANALYSES += [('game', 'games3', game3, []), ('real-options', 'binomial', risk('binomial'), []),
             ('simulate', 'mc', prints.simulate, ['--sampling', 'monte_carlo'])]
PRINTED = [
    ('goal-seek', 'goal_price', seek, lambda k: ['--target', 'r.profit', '--value', n(2000 * k), '--vary', 'i.price'], 13.35, 1),
    ('goal-seek', 'goal_margin', seek, lambda k: ['--target', 'r.margin', '--value', '0.2', '--vary', 'i.price'], 14.1875, 1),
    ('break-even', 'even_price', seek, lambda k: ['--output-var', 'r.profit', '--vary', 'i.price'], 11.35, 1),
    ('break-even', 'even_units', seek, lambda k: ['--output-var', 'r.profit', '--vary', 'i.units'], 4100 / 5.25, 0),
]

# What the unit still changes, and the item that holds it
HELD = [
    ('E-GAMES-OVER-A-MILLION-HAVE-NO-EQUILIBRIUM', r'^games?3? x 1e\+(06|09|12): .*equilibri'),
    ('E-BREAK-EVEN-TOLERANCE', r'^(insights|even_\w+|goal_price) x '),
]


def sh(args, files):
    with tempfile.TemporaryDirectory() as d:
        for name, text in files.items():
            with open(os.path.join(d, name), 'w') as f:
                f.write(text)
        p = subprocess.run([FORGE, *args], cwd=d, capture_output=True, text=True, timeout=120)
        out = os.path.join(d, 'out.json')
        data = json.load(open(out)) if os.path.exists(out) else None
        return p.returncode, p.stdout, p.stderr, data


def leaves(node, path=''):
    if isinstance(node, dict):
        for k, v in node.items():
            yield from leaves(v, f'{path}.{k}')
    elif isinstance(node, list):
        yield path + '#', len(node)
        for i, v in enumerate(node):
            yield from leaves(v, f'{path}[{i}]')
    else:
        yield path, node


def near(a, b, tol):
    return a == b or abs(a - b) <= tol * max(abs(a), abs(b))


SKIP = re.compile(r'execution_time|\.threshold|\.outcomes\[')


def compare(base, got, k, tol=1e-6):
    a = {p: v for p, v in leaves(base) if not SKIP.search(p)}
    b = {p: v for p, v in leaves(got) if not SKIP.search(p)}
    bad = [f'{p}: {a.get(p)!r} at 1, {b.get(p)!r}' for p in sorted(a.keys() ^ b.keys())]
    size = max([abs(v) for v in a.values() if isinstance(v, (int, float)) and not isinstance(v, bool)] + [1])
    for p in a.keys() & b.keys():
        x, y = a[p], b[p]
        if isinstance(x, bool) or isinstance(x, str) or x is None:
            if isinstance(x, str) and isinstance(y, str):
                x, y = (re.sub(r'[-\d.,$]+', '#', z) for z in (x, y))
            if x != y:
                bad.append(f'{p}: {a[p]!r} at 1, {b[p]!r}')
        elif p.endswith('rank_correlation'):  # draws nearly tied are ranked by the last digits
            if not isinstance(y, (int, float)) or abs(x - y) > 1e-4:
                bad.append(f'{p}: {x!r} at 1, {y!r}')
        elif not isinstance(y, (int, float)) or not (near(x, y, tol) or near(x * k, y, tol) or abs(y) <= 1e-12 * size * max(k, 1) and abs(x) <= 1e-12 * size):
            bad.append(f'{p}: {x!r} at 1, {y!r}')
    return bad


def one(job):
    kind, name, k = job
    if kind == 'f':
        files = lambda q: {'m.yaml': functions(q, name)}
        (c1, _, e1, _), (c2, _, e2, _) = (sh(['calculate', 'm.yaml'], files(q)) for q in (1.0, k))
        got = []
        for q in (1.0, k):
            c, o, e, _ = sh(['calculate', 'm.yaml', '--dry-run'], files(q))
            m = re.search(r'r\.out = (\S+)', o)
            got.append(float(m.group(1)) if m else (e or o).strip().split('\n')[0][:140])
        x, y = got
        if isinstance(x, str) or isinstance(y, str):
            return [f'{x} at 1, {y}']  # an error on both sides checks nothing
        return [] if near(x, y, 1e-9) or near(x * k, y, 1e-9) else [f'{x} at 1, {y}']
    if kind == 'a':
        c, _, mk, extra = next(x for x in ANALYSES if x[1] == name)
        if mk(k) is None:
            return []
        if name in prints.FORMATS or name == 'two way':
            a, b = (prints.run((c, name, repr(q), mk(q)))[7] for q in (1.0, k))
            return compare(a, b, k) if a and b else ['refused']
        r = [sh([c, 'm.yaml', '-o', 'out.json', *extra], {'m.yaml': mk(q)}) for q in (1.0, k)]
        if any(x[3] is None for x in r):
            return [] if all(x[3] is None for x in r) and name == '' else [f'refused: {(r[0][2] or "ok")[:80]!r} at 1, {(r[1][2] or r[1][1])[:200]!r}']
        return compare(r[0][3], r[1][3], k)
    c, _, mk, args, right, degree = next(x for x in PRINTED if x[1] == name)
    code, o, e, _ = sh([c, 'm.yaml', *args(k)], {'m.yaml': mk(k)})
    m = re.search(r'i\.\w+ = \S+ \(([-\d.e]+)\)|i\.\w+ = ([-\d.,]+)', o)
    want = right * (k if degree else 1)
    if not m:
        return [f'no answer, {want:.6g} is right: {(e or o).strip()[-160:]}']
    v = float((m.group(1) or m.group(2)).replace(',', ''))
    return [] if near(v, want, 1e-3) else [f'{v:.10g}, {want:.10g} is right']


if __name__ == '__main__':
    jobs = [('f', f, k) for f in FUNCS for k in KS] + [('a', a[1], k) for a in ANALYSES for k in KS] + [('p', p[1], k) for p in PRINTED for k in KS]
    held, new = Counter(), 0
    with ThreadPoolExecutor(4) as ex:
        for job, bad in zip(jobs, ex.map(one, jobs)):
            for b in bad:
                line = f'{job[1]} x {job[2]:g}: {b[:300]}'
                item = next((i for i, rule in HELD if re.search(rule, line)), None)
                held[item] += item is not None
                if item is None:
                    new += 1
                    print('NEW', line)
    print(f'{len(jobs)} checks, {new} new; held: {dict(+held)}')
    sys.exit(1 if new and '--fail' in sys.argv else 0)
