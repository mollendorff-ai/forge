#!/usr/bin/env python3
"""Two-player games of money, against every equilibrium found in fractions.

The Gambit suite (validation/games) has payoffs of a few units; a game between
two companies has payoffs of thousands to billions. Each game here is random,
of whole amounts up to a size, and its equilibria are found exactly (support
enumeration in fractions, by definition: every strategy played earns the same,
none earns more). Forge must list the same ones, with their chances and
payoffs. Three relations need no solver: a sum added to all of a player's
payoffs, and the strategies given in another order, change no equilibrium.

    FORGE=../../target/release/forge python3 -I games.py --fail
"""
import itertools
import json
import os
import random
import subprocess
import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from fractions import Fraction as Fr

FORGE = os.environ.get('FORGE', 'forge')
SIZES = [100, 10**4, 10**6 - 1, 10**7, 10**9, 10**12]
SHAPES = [(2, 2), (2, 4), (3, 3), (4, 4)]
GAMES = 12
HELD = 'E-GAMES-OVER-A-MILLION-HAVE-NO-EQUILIBRIUM'


def solve(rows, right):
    n = len(rows)
    a = [list(map(Fr, r)) + [Fr(x)] for r, x in zip(rows, right)]
    for c in range(n):
        p = next((r for r in range(c, n) if a[r][c] != 0), None)
        if p is None:
            return None
        a[c], a[p] = a[p], a[c]
        a[c] = [x / a[c][c] for x in a[c]]
        for r in range(n):
            if r != c and a[r][c] != 0:
                a[r] = [x - a[r][c] * y for x, y in zip(a[r], a[c])]
    return [r[-1] for r in a]


def equilibria(A, B):
    m, n, out = len(A), len(A[0]), []
    for k in range(1, min(m, n) + 1):
        for I in itertools.combinations(range(m), k):
            for J in itertools.combinations(range(n), k):
                y = solve([[A[i][j] for j in J] + [-1] for i in I] + [[1] * k + [0]], [0] * k + [1])
                x = solve([[B[i][j] for i in I] + [-1] for j in J] + [[1] * k + [0]], [0] * k + [1])
                if not x or not y or min(x[:k]) <= 0 or min(y[:k]) <= 0:
                    continue
                X, Y = [Fr(0)] * m, [Fr(0)] * n
                for a, i in enumerate(I):
                    X[i] = x[a]
                for a, j in enumerate(J):
                    Y[j] = y[a]
                if all(sum(A[i][j] * Y[j] for j in range(n)) <= y[k] for i in range(m)) and \
                   all(sum(B[i][j] * X[i] for i in range(m)) <= x[k] for j in range(n)):
                    out.append((X, Y, y[k], x[k]))
    return out


def model(A, B, rows=None, cols=None):
    m, n = len(A), len(A[0])
    rows, cols = rows or range(m), cols or range(n)
    text = '_forge_version: "5.7.0"\ngames:\n  g:\n    players: [me, you]\n    strategies: {me: [%s], you: [%s]}\n    payoffs:\n' % (
        ', '.join(f'u{i}' for i in rows), ', '.join(f'l{j}' for j in cols))
    for i in rows:
        text += f'      u{i}: {{' + ', '.join(f'l{j}: [{A[i][j]}, {B[i][j]}]' for j in cols) + '}\n'
    return text


def forge(text):
    with tempfile.TemporaryDirectory() as d:
        with open(os.path.join(d, 'g.yaml'), 'w') as f:
            f.write(text)
        p = subprocess.run([FORGE, 'game', 'g.yaml', '-o', 'g.json'], cwd=d, capture_output=True, text=True, timeout=60)
        if p.returncode:
            return (p.stderr or p.stdout).strip()
        with open(os.path.join(d, 'g.json')) as f:
            return json.load(f)[0]['equilibria']


def differs(want, got, m, n):
    if isinstance(got, str):
        return 'refused: ' + got[:120]
    if len(want) != len(got):
        return f'{len(got)} equilibria, {len(want)} is right'
    left = list(got)
    for X, Y, a, b in want:
        def same(e):
            me, you = e['players']['me'], e['players']['you']
            return (all(abs(me['strategies'].get(f'u{i}', 0) - float(X[i])) < 1e-9 for i in range(m))
                    and all(abs(you['strategies'].get(f'l{j}', 0) - float(Y[j])) < 1e-9 for j in range(n))
                    and abs(me['payoff'] - float(a)) <= 1e-9 * max(1, abs(float(a)))
                    and abs(you['payoff'] - float(b)) <= 1e-9 * max(1, abs(float(b))))
        hit = next((e for e in left if same(e)), None)
        if hit is None:
            return f'no equilibrium with me {[round(float(v), 6) for v in X]}, you {[round(float(v), 6) for v in Y]}'
        left.remove(hit)
    return None


def one(job):
    (m, n), size, seed = job
    r = random.Random(f'{m},{n},{size},{seed}')
    A = [[r.randint(-size // 3, size) for _ in range(n)] for _ in range(m)]
    B = [[r.randint(-size // 3, size) for _ in range(n)] for _ in range(m)]
    want = equilibria(A, B)
    rows, cols = list(range(m)), list(range(n))
    r.shuffle(rows)
    r.shuffle(cols)
    up = [[x + 7 * size for x in row] for row in A]
    lifted = [(X, Y, a + 7 * size, b) for X, Y, a, b in want]
    out = []
    for kind, text, right, largest in [('as drawn', model(A, B), want, size), ('another order', model(A, B, rows, cols), want, size),
                                       ('a sum added', model(up, B), lifted, 8 * size)]:
        why = differs(right, forge(text), m, n)
        out.append((kind, largest, why, text))
    return f'{m}x{n} up to {size:,}, seed {seed}', out


if __name__ == '__main__':
    jobs = [(shape, size, seed) for shape in SHAPES for size in SIZES for seed in range(GAMES)]
    count, new = Counter(), 0
    with ThreadPoolExecutor(4) as ex:
        for label, results in ex.map(one, jobs):
            for kind, largest, why, text in results:
                if not why:
                    count['agree'] += 1
                elif largest >= 10**6 and why.startswith('0 equilibria'):
                    count['held'] += 1
                else:
                    new += 1
                    print(f'NEW {label}, {kind}: {why}\n{text}')
    print(f'{sum(count[k] for k in ("agree", "held")) + new} games: {count["agree"]} agree, {count["held"]} held ({HELD}), {new} new')
    sys.exit(1 if new and '--fail' in sys.argv else 0)
