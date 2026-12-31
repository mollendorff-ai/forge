#!/usr/bin/env python3
"""Chains of renames: whatever is renamed, every answer stays what it was.

Each of webs.py's random models gets five formulas that repeat their names
where a rename may trip (a LET or LAMBDA name, a text, a comment, twice in a
line), then up to eight forge edit --rename in a row, to names drawn from a
small pool of functions, cells and names already there. After each, Forge must
give every value under its new name; a rename onto a taken name must be
refused, and a refused one must leave the file as it was.

    FORGE=../../target/release/forge python3 renames.py --fail
"""
import math
import os
import random
import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import webs  # noqa: E402

MODELS = 1000
POOL = ('k0 k1 c0 c1 f1 f2 f3 x y sum max index ga gb ta tb average a1 e pi kk0 k coût date let n f10 ga2 total_k0 K0 C0').split()


def tripping(text, scalars, columns):
    a, b, c = scalars['ga', 'k0'], scalars['gb', 'k1'], columns['ta', 'c0']
    for (g, k), formula, value in [
        (('gc', 'z1'), '=LET(k0, 3, k0 * ga.k0) + LET(c0, ga.k0, c0 + gb.k1)', 3 * a + a + b),
        (('ga', 'z2'), '=IF(\\"k0 ga.k0 ta.c0\\" = \\"k0\\", 1, k0) + LEN(\\"ga.k0\\")', a + 5),
        (('gb', 'z3'), '=SUM(ta.c0)*2-SUM(ta.c0)+ga.k0-k1', math.fsum(c) + a - b),
        (('gb', 'z4'), '=SUMPRODUCT(ta.c0, ta.c0) + LET(ta, 2, ta * k1) - LAMBDA(k1, k1 * 2)(ga.k0)', math.fsum(x * x for x in c) + 2 * b - 2 * a),
        (('ga', 'z5'), '=-k0+k1*-1-(k0)', -2 * a - scalars['ga', 'k1']),
    ]:
        text = text.replace(f'{g}:\n', f'{g}:\n  {k}: {{formula: "{formula}"}} # reads k0, ga.k0 and ta.c0\n', 1)
        scalars[g, k] = value
    return text


def one(seed):
    r = random.Random(f'renames {seed}')
    text, scalars, columns = webs.web(seed)
    text = tripping(text, scalars, columns)
    count = Counter()
    with tempfile.TemporaryDirectory() as folder:
        path = f'{folder}/m.yaml'
        with open(path, 'w') as f:
            f.write(text)
        if bad := webs.calculated(path, scalars, columns):
            return seed, count, f'before any rename: {bad[:2]}', text
        for _ in range(8):
            names, new = [*scalars, *columns], r.choice(POOL)
            whole = r.random() < .25
            old = (r.choice(sorted({k[0] for k in names})), None) if whole else r.choice(names)
            if new in (old[1], whole and old[0]):
                continue
            taken = any(k[0] == new for k in names) if whole else (old[0], new) in names
            with open(path) as f:
                before = f.read()
            change = f'{old[0]}={new}' if whole else f'{old[0]}.{old[1]}={new}'
            code, _, err = webs.forge('edit', path, '--rename', change)
            if code:
                count['refused'] += 1
                with open(path) as f:
                    if f.read() != before:
                        return seed, count, f'{change} was refused and the file changed', before
                if not taken and 'would read something else once renamed' not in err:
                    return seed, count, f'{change} was refused: {err[:300]}', before
                continue
            if taken:
                return seed, count, f'{change} was accepted, and the name is taken', before
            count['renamed'] += 1
            put = lambda k: ((new, k[1]) if k[0] == old[0] else k) if whole else ((k[0], new) if k == old else k)
            scalars = {put(k): v for k, v in scalars.items()}
            columns = {put(k): v for k, v in columns.items()}
            if bad := webs.calculated(path, scalars, columns):
                return seed, count, f'{change}: {bad[:2]}', before
    return seed, count, None, None


if __name__ == '__main__':
    total, new = Counter(), 0
    with ThreadPoolExecutor(4) as ex:
        for seed, count, wrong, text in ex.map(one, range(MODELS)):
            total += count
            if wrong:
                new += 1
                print(f'NEW model {seed}: {wrong}\n{text}')
    print(f'{MODELS} models, {total["renamed"]} renames, {total["refused"]} refused, {new} new')
    sys.exit(1 if new and '--fail' in sys.argv else 0)
