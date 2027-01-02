#!/usr/bin/env python3
"""The searches and the weighted scenarios, on models whose right values Python knows.

    FORGE=../../target/release/forge python3 -I seeks.py --fail

Searches: an output that is a known function of one input (a line, a parabola,
a cubic, a pole, a power, a logarithm, steps, a floor at 0, a kink, a present
value, a column's sum), at sizes from a thousandth to a billion, is brought to
a value by forge goal-seek, and to zero by forge break-even, with and without
--min and --max. An answer must give the value within the tolerance, by
Python; where Python has the value between the two bounds of a continuous
function, or an only root near the input, a refusal is wrong; the figures a
refusal prints must be the function's.

Weighted: files.py's models of several files, with two to four scenarios that
each set some of their inputs. Held against Python: each scenario's results,
the expected values, the chance of being above 0 and the range of
forge scenarios, the table of forge compare, and forge elasticity by its
definition (--help), (Y(1.01 x) - Y(0.99 x)) / (0.02 Y).
"""
import csv
import io
import json
import math
import os
import random
import re
import sys
import tempfile
from collections import Counter
from concurrent.futures import ProcessPoolExecutor

import yaml

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import files

SEARCHES, MODELS = 2500, 600
# A kind of difference -> the roadmap item that holds it
HELD = {'a value too large for the tolerance refused': 'E-SEEK-REFUSES-A-LARGE-AMOUNT'}


def num(x):
    return format(x, 'f') if abs(x) < 1e15 else repr(x)


# Each shape: the formula over i.x with the constants a, b, c; the function;
# the ranges its constants come from; where it is continuous; whether it only
# rises or only falls there
def shapes(r):
    k = 10.0 ** r.randint(-3, 9)
    a, b, c = (round(r.uniform(1, 9), 2) for _ in range(3))
    s = r.choice([1, -1])
    everywhere = (-math.inf, math.inf)
    return r.choice([
        ('line', f'{s} * m.k * (m.a * i.x - m.b)', lambda x: s * k * (a * x - b), everywhere, True),
        ('parabola', f'{s} * m.k * ((i.x - m.a) ^ 2 - m.b)', lambda x: s * k * ((x - a) ** 2 - b), everywhere, False),
        ('cubic', f'm.k * (i.x - m.a) ^ 3 - m.k * {s} * m.b', lambda x: k * (x - a) ** 3 - k * s * b, everywhere, True),
        ('pole', f'm.k * ({s} / (i.x - m.a) - m.b)', lambda x: k * (s / (x - a) - b), (a, math.inf), True),
        ('power', 'm.k * (m.a ^ i.x - m.b)', lambda x: k * ((a + 0.0) ** x - b), everywhere, True),
        ('logarithm', 'm.k * (LN(i.x) - m.a / m.b)', lambda x: k * (math.log(x) - a / b), (0, math.inf), True),
        ('root', 'm.k * (SQRT(i.x) - m.a)', lambda x: k * (math.sqrt(x) - a), (0, math.inf), True),
        ('floor at 0', 'MAX(0, m.k * (i.x - m.a)) - m.k * m.b', lambda x: max(0, k * (x - a)) - k * b, everywhere, False),
        ('kink', f'IF(i.x > m.a, m.k * (i.x - m.a) * m.c, {s} * m.k * (i.x - m.a)) - {s} * m.k * m.b',
         lambda x: (k * (x - a) * c if x > a else s * k * (x - a)) - s * k * b, everywhere, False),
        ('steps', 'm.k * (ROUND(i.x, 0) - m.a)', lambda x: k * (math.copysign(math.floor(abs(x) + .5), x) - a), None, False),
        ('present value', 'm.k * (m.a / (1 + i.x) + m.b / (1 + i.x) ^ 2 - m.c)',
         lambda x: k * (a / (1 + x) + b / (1 + x) ** 2 - c), (-1, math.inf), True),
        ('growth', 'm.k * ((1 + i.x) ^ 10 - m.a)', lambda x: k * ((1 + x) ** 10 - a), (-1, math.inf), True),
        ('column', 'm.k * (SUM(t.v) - m.b)', lambda x: k * (a * x + c * x + x - b), everywhere, True),
    ]), (k, a, b, c)


def bounded(text):
    return float(text.replace(',', ''))


def search(i, folder):
    r = random.Random(f'search {i}')
    (shape, formula, f, where, steady), (k, a, b, c) = shapes(r)
    lo, hi = where or (-math.inf, math.inf)
    inside = lambda x: lo < x < hi
    while not inside(x := round(r.uniform(-5, 15), 2)) or x == 0:
        pass
    text = (f'_forge_version: "5.1.0"\ni:\n  x: {num(x)}\nm:\n  k: {num(k)}\n  a: {a}\n  b: {b}\n  c: {c}\n'
            f't:\n  w: [{a}, {c}, 1]\n  v: "=w * i.x"\no:\n  y: {{formula: "={formula}"}}\n')
    path = f'{folder}/s{i}.yaml'
    with open(path, 'w') as q:
        q.write(text)
    zero = r.random() < .5
    target = 0.0 if zero else float(f'{f(min(max(r.uniform(-4, 14), lo + .5), hi)):.4g}')
    low = high = None
    if r.random() < .6:
        while not inside(low := round(r.uniform(-6, 14), 2)):
            pass
        high = round(low + r.uniform(.5, 12), 2)
    args = (['break-even', path, '--output-var', 'o.y'] if zero else ['goal-seek', path, '--target', 'o.y', '--value', num(target)])
    args += ['--vary', 'i.x'] + (['--min', num(low), '--max', num(high)] if low is not None else [])
    out = files.forge(folder, *args)
    bad = []

    def say(kind, got, want):
        bad.append((kind, f'search {i} {shape}: y = {formula}, k {num(k)} a {a} b {b} c {c}, x {x}, ' + ' '.join(args[2:]), got, want))

    def y(v):
        try:
            return f(v)
        except (ValueError, ZeroDivisionError, OverflowError):
            return None
    found = re.search(r'i\.x = (\S+?)(?: \((\S+)\))? → o\.y = (\S+)', out)
    if found:
        v = bounded(found.group(2) or found.group(1))
        got = y(v)
        # The value printed has 15 digits at best: what it cannot say of y is not judged
        slack = 1e-4 + max((abs(y(v * (1 + e)) - got) for e in (-1e-14, 1e-14) if y(v * (1 + e)) is not None and got is not None), default=0)
        if got is None or abs(got - target) > slack * 1.0001:
            say('answer off the target', (v, got), target)
        elif abs(bounded(found.group(3)) - got) > .0051 + slack:
            say('output printed beside the answer', found.group(3), got)
        if low is not None and not low <= v <= high:
            say('answer outside the bounds', v, (low, high))
        return bad, 1
    # Refused: wrong where the value is surely there. A continuous output is
    # said to jump when neighbouring floats of x are further apart in y than the tolerance
    too_large = where and 'without reaching' in out
    if low is not None:
        ends = y(low), y(high)
        if where and None not in ends and (ends[0] - target) * (ends[1] - target) < 0:
            say('a value too large for the tolerance refused' if too_large else 'no answer between bounds that hold one', out[-300:], ends)
    elif steady and where and not (shape in ('pole', 'logarithm', 'root', 'present value', 'growth')):
        near = [y(v) for v in (x - 400 * abs(x), x + 400 * abs(x))]
        if None not in near and (near[0] - target) * (near[1] - target) < 0:
            say('a value too large for the tolerance refused' if too_large else 'no answer near an input that has one', out[-300:], near)
    for at, said in re.findall(r"(?:is|and) (-?\d[\d.e+-]*) at (-?\d+(?:\.\d+)?(?:e[+-]?\d+)?)", out):
        w = y(float(said))
        if w is not None and abs(float(at) - w) > 1e-9 * max(1, abs(w), abs(k)):
            say('figure in a refusal', (at, said), w)
    return bad, 1


def weighted(i, folder):
    texts, values, _ = files.draw(i + 10 ** 6)
    r = random.Random(f'weighted {i}')
    near = [0] + [int(j) for j in re.findall(r'as: f(\d)', texts[0])]
    name = lambda key: f's.{key[1]}' if key[0] == 0 else f'@f{key[0]}.s.{key[1]}'
    inputs = [(j, v) for j in near for v in ('v0', 'v1')]
    cases, left = {}, 100
    count = r.randint(2, 4)
    for n in range(count):
        p = left if n == count - 1 else r.randint(0, left)
        left -= p
        cases[f'c{n}'] = (p / 100, {key: round(r.uniform(-9, 9), 1) for key in r.sample(inputs, r.randint(1, 3))})
    cases['choice'] = (None, {r.choice(inputs): 4.0})
    lines = ['scenarios:\n']
    for n, (p, sets) in cases.items():
        lines.append(f'  {n}:\n' + (f'    probability: {p}\n' if p is not None else '') + '    scalars:\n'
                     + ''.join(f'      "{name(key)}": {v}\n' for key, v in sets.items()))
    texts[0] += ''.join(lines)
    d = f'{folder}/w{i}'
    os.mkdir(d)
    for j, text in texts.items():
        with open(f'{d}/{"model" if j == 0 else f"f{j}"}.yaml', 'w') as q:
            q.write(text)
    right = {n: values(sets) for n, (_, sets) in cases.items()}
    results = [key for key in values() if key[0] == 0 and key[1].startswith('w')]
    bad, n = [], 0

    def say(kind, got, want):
        bad.append((kind, f'weighted {i}', got, want))
    said = files.forge(d, 'scenarios', 'model.yaml', '-o', 'out.yaml')
    if said.startswith('FAILED'):
        say('scenarios refused', said[-300:], 'a result')
    else:
        with open(f'{d}/out.yaml') as q:
            got = yaml.safe_load(q)
        each = {s['name']: s['outputs'] for s in got['scenarios']}
        odds = {m: p for m, (p, _) in cases.items() if p is not None}
        for key in results:
            out = name(key)
            for m in odds:
                n += 1
                if not files.close(each.get(m, {}).get(out, math.nan), right[m][key]):
                    say('scenario result', (m, out, each.get(m, {}).get(out)), right[m][key])
            mean = math.fsum(p * right[m][key] for m, p in odds.items())
            live = [right[m][key] for m, p in odds.items()]
            n += 3
            if not abs(got['expected_values'].get(out, math.nan) - mean) <= 1e-9 * max(1, *map(abs, live)):
                say('expected value', (out, got['expected_values'].get(out)), mean)
            above = math.fsum(p for m, p in odds.items() if right[m][key] > 1e-9)
            if min(map(abs, live)) > 1e-9 and not files.close(got['probability_positive'].get(out, math.nan), above):
                say('chance above 0', (out, got['probability_positive'].get(out)), above)
            rng = got['ranges'].get(out, [math.nan] * 2)
            if not (files.close(rng[0], min(live)) and files.close(rng[1], max(live))):
                say('range', (out, rng), (min(live), max(live), odds))
    said = files.forge(d, 'compare', 'model.yaml', '--scenarios', ','.join(cases), '--format', 'csv')
    rows = list(csv.reader(io.StringIO(said[said.find('ariable') - 1:]))) if 'ariable' in said else []
    table = {row[0]: row[1:] for row in rows[1:] if row}
    for key in results:
        n += 1
        row = table.get(name(key), [])
        want = [right[m][key] for m in cases]
        if not want_near(row, want):
            say('compare', (name(key), row, said[-200:] if not rows else ''), want)
    key = r.choice(results)
    said = files.forge(d, 'elasticity', 'model.yaml', '--output-var', name(key), '--format', 'json')
    try:
        got = json.loads(said)
    except ValueError:
        say('elasticity refused', said[-300:], 'a result')
        return bad, n
    base = values()
    rows = {row['input']: row.get('elasticity') for row in got['rows']}
    for inp in inputs:
        x, y0 = base[inp], base[key]
        up, down = (values({inp: x * e})[key] for e in (1.01, .99))
        e = (up - down) / (.02 * y0) if abs(y0) > 1e-9 else None
        scale = max(abs(up), abs(down)) / abs(y0) if e is not None else 1
        n += 1
        have = rows.get(name(inp), 0)
        if e is None:
            continue
        if have is None or abs(have - e) > 1e-8 * max(1, scale * 50):
            say('elasticity', (name(key), name(inp), rows.get(name(inp), 'no row')), e)
    for a, b in zip(got['rows'], got['rows'][1:]):
        if a.get('elasticity') is not None and b.get('elasticity') is not None and abs(a['elasticity']) < abs(b['elasticity']) * (1 - 1e-12):
            say('elasticity order', (a, b), 'largest first')
    return bad, n


def want_near(row, want):
    try:
        return len(row) == len(want) and all(abs(bounded(g) - w) <= .0051 for g, w in zip(row, want))
    except ValueError:
        return False


def one(job):
    what, i, folder = job
    return (search if what == 'search' else weighted)(i, folder)


def main():
    checks, new, held = 0, {}, Counter()
    with tempfile.TemporaryDirectory() as folder, ProcessPoolExecutor(os.cpu_count()) as pool:
        jobs = [('search', i, folder) for i in range(SEARCHES)] + [('weighted', i, folder) for i in range(MODELS)]
        for bad, n in pool.map(one, jobs, chunksize=10):
            checks += n
            for d in bad:
                if d[0] in HELD:
                    held[d[0]] += 1
                else:
                    new.setdefault(d[0], []).append(d)
    for kind, k in held.items():
        print(f'held: {k} {kind} ({HELD[kind]})')
    for kind, ds in new.items():
        print(f'NEW {kind}: {len(ds)}')
        for d in ds[:4]:
            print(f'  {d[1]}\n    Forge {d[2]}\n    should be {d[3]}')
    print(f'{SEARCHES} searches and {MODELS} models, {checks} checks, {sum(map(len, new.values()))} new differences')
    sys.exit(1 if new and '--fail' in sys.argv else 0)


if __name__ == '__main__':
    main()
