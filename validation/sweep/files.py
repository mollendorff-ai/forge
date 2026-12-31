#!/usr/bin/env python3
"""A model over several files, and one input changed by every route.

Each model is two to four files that include one another at random (never in
a circle), so a file is often reached by two paths. Each formula is kept as a
Python function beside its text, so the right values are known for any value of
an input. One input the model can name is then changed by each route Forge
has: a scenario, forge tornado, forge sensitivity, and forge edit --set
followed by forge calculate. All must give what Python gives.

    FORGE=../../target/release/forge python3 -I files.py --fail
"""
import os
import random
import re
import subprocess
import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

FORGE = os.environ.get('FORGE', 'forge')
MODELS = 1000
HELD = 'E-SCENARIO-MISSES-A-SHARED-INCLUDE'


def draw(seed):
    """The files' texts, the values as a function of what changes, and the input."""
    r = random.Random(seed)
    count = r.randint(2, 4)
    includes = {i: [j for j in range(i + 1, count) if r.random() < .6] for i in range(count)}
    includes[0] = includes[0] or [1]
    cells, order, texts = {}, [], {}
    for i in reversed(range(count)):
        lines = []
        for n in range(2):
            value = round(r.uniform(1, 9), 1)
            cells[i, f'v{n}'] = lambda env, value=value: value
            order.append((i, f'v{n}'))
            lines.append(f'  v{n}: {value}\n')
        column = [round(r.uniform(1, 9), 1) for _ in range(3)]
        near = [k for k in order if (k[0] == i or k[0] in includes[i]) and k[1] != 'col']
        name = lambda k: f's.{k[1]}' if k[0] == i else f'@f{k[0]}.s.{k[1]}'
        k = r.choice(near)
        cells[i, 'col'] = lambda env, column=column, k=k: [x * env[k] for x in column]
        table = f't:\n  c: {column}\n  col: "=c * {name(k)}"\n'
        order.append((i, 'col'))
        for n in range(r.randint(2, 4)):
            near = [k for k in order if (k[0] == i or k[0] in includes[i]) and k[1] != 'col']
            a, b, m = r.choice(near), r.choice(near), r.choice([1, 2, 0.5])
            j = r.choice([i] + includes[i])
            cells[i, f'w{n}'] = lambda env, a=a, b=b, m=m, j=j: env[a] * m - env[b] + sum(env[j, 'col'])
            order.append((i, f'w{n}'))
            where = 't.col' if j == i else f'@f{j}.t.col'
            lines.append(f'  w{n}: {{formula: "={name(a)} * {m} - {name(b)} + SUM({where})"}}\n')
        head = '_includes:\n' + ''.join(f'  - {{file: f{j}.yaml, as: f{j}}}\n' for j in includes[i]) if includes[i] else ''
        texts[i] = '_forge_version: "5.1.0"\n' + head + 's:\n' + ''.join(lines) + table

    def values(changes=()):
        env = {}
        for k in order:
            env[k] = changes[k] if k in changes else cells[k](env)
        return env

    changed = r.choice([(i, v) for i in [0] + includes[0] for v in ('v0', 'v1')])
    reads = {j: sum(j in includes[i] for i in range(count) if i in reached(includes)) for j in range(count)}
    return texts, values, changed, reads[changed[0]] > 1


def reached(includes):
    seen, todo = {0}, [0]
    while todo:
        for j in includes[todo.pop()]:
            if j not in seen:
                seen.add(j)
                todo.append(j)
    return seen


def forge(folder, *args):
    p = subprocess.run([FORGE, *args], cwd=folder, capture_output=True, text=True)
    return p.stdout if p.returncode == 0 else 'FAILED ' + p.stderr


def close(got, want):
    return abs(got - want) <= 1e-9 * max(1, abs(want))


def differs(out, right):
    """What forge calculate prints of the model's own scalars, against Python."""
    got = {n: float(v) for n, v in re.findall(r'^\s+s\.(\w+) = (\S+)$', out, re.M)}
    want = {k[1]: v for k, v in right.items() if k[0] == 0 and k[1] != 'col'}
    bad = {n: (got.get(n), round(v, 9)) for n, v in want.items() if n not in got or not close(got[n], v)}
    return f'{bad} {out[:200] if out.startswith("FAILED") else ""}' if bad else None


def one(seed):
    texts, values, changed, shared = draw(seed)
    name = f's.{changed[1]}' if changed[0] == 0 else f'@f{changed[0]}.s.{changed[1]}'
    out = max(n for i, n in values() if i == 0 and n.startswith('w'))
    texts[0] += (f'scenarios:\n  new: {{probability: 1.0, scalars: {{"{name}": 3}}}}\n'
                 f'tornado:\n  output: s.{out}\n  inputs:\n    - {{name: "{name}", low: 3, high: 7}}\n')
    at = {x: values({changed: x}) for x in (3, 5, 7)}
    found = {}
    with tempfile.TemporaryDirectory() as d:
        for i, text in texts.items():
            with open(f'{d}/{"model" if i == 0 else f"f{i}"}.yaml', 'w') as f:
                f.write(text)
        found['calculate'] = differs(forge(d, 'calculate', 'model.yaml', '--dry-run'), values())
        found['scenario'] = differs(forge(d, 'calculate', 'model.yaml', '--scenario', 'new'), at[3])
        said = forge(d, 'tornado', 'model.yaml', '-o', 't.json')
        text = open(f'{d}/t.json').read() if os.path.exists(f'{d}/t.json') else ''
        got = [float(v) for v in re.findall(r'"output_at_(?:low|high)": (\S+?),?$', text, re.M)]
        want = [at[3][0, out], at[7][0, out]]
        same = len(got) == 2 and all(close(a, b) for a, b in zip(got, want))
        found['tornado'] = None if same or close(*want) and 'no effect' in said else f'{got}, not {want} {said[-300:]}'
        said = forge(d, 'sensitivity', 'model.yaml', '--vary', name, '--range', '3,7,2', '--output-var', f's.{out}')
        rows = re.findall(r'^\s*(\d\.\d+)\s+(-?[\d,.]+)$', said, re.M)
        want = [at[x][0, out] for x in (3, 5, 7)]
        found['sensitivity'] = None
        if len(rows) != 3 or any(abs(float(v.replace(',', '')) - w) > .0051 for (_, v), w in zip(rows, want)):
            found['sensitivity'] = f'{rows}, not {want} {said[-200:]}'
        said = forge(d, 'edit', 'model.yaml', '--set', f'{name}=3')
        found['edit'] = said if said.startswith('FAILED') else differs(forge(d, 'calculate', 'model.yaml', '--dry-run'), at[3])
    return seed, shared, name, found, texts


if __name__ == '__main__':
    count, new = Counter(), 0
    with ThreadPoolExecutor(4) as ex:
        for seed, shared, name, found, texts in ex.map(one, range(MODELS)):
            for route, wrong in found.items():
                count['checks'] += 1
                if not wrong:
                    continue
                if route == 'scenario' and shared:
                    count['held'] += 1
                    continue
                new += 1
                print(f'NEW model {seed}, {route} of {name}: {wrong}')
                if new < 3:
                    print('\n'.join(f'# f{i}\n{t}' for i, t in sorted(texts.items())))
    print(f'{MODELS} models, {count["checks"]} checks, {count["held"]} held ({HELD}), {new} new')
    sys.exit(1 if new and '--fail' in sys.argv else 0)
