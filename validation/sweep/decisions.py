#!/usr/bin/env python3
"""Every draw of a simulated decision, worked out again in Python.

files.py's models of several files, with one to three uncertain inputs of any
of the seven distributions, in any of the files, and a decision of up to three
options. forge simulate --draws writes each draw's inputs and what each option
gives; Python works each option out from the same inputs, then the options'
means, the best choice, the value of perfect information and the output's
mean. No option sets a value of a file that two files read: that is
E-SCENARIO-MISSES-A-SHARED-INCLUDE, held by files.py.

    FORGE=../../target/release/forge python3 decisions.py --fail
"""
import csv
import json
import math
import os
import random
import re
import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import files  # noqa: E402

MODELS = 600
LAWS = ['MC.Uniform(1, 9)', 'MC.Normal(5, 2)', 'MC.Triangular(1, 4, 9)', 'MC.PERT(1, 3, 9)', 'MC.Discrete({1, 4}, {0.3, 0.7})',
        'MC.Lognormal(5, 1)', 'MC.Exponential(4)']


def name(k):
    return f's.{k[1]}' if k[0] == 0 else f'@f{k[0]}.s.{k[1]}'


def decision(seed):
    """The files, the right values, the uncertain inputs, the options and the aim, or None."""
    r = random.Random(f'decision {seed}')
    texts, values, _, _ = files.draw(seed)
    read = Counter(int(j) for t in texts.values() for j in re.findall(r'file: f(\d)', t))
    own = [int(j) for j in re.findall(r'file: f(\d)', texts[0])]
    inputs = [(i, v) for i in [0] + own for v in ('v0', 'v1')]
    r.shuffle(inputs)
    unsure = inputs[:r.randint(1, 3)]
    settable = [k for k in inputs if k not in unsure and read[k[0]] <= 1]
    if not settable:
        return None
    for i, v in unsure:
        texts[i] = re.sub(rf'  {v}: .*', lambda _: f'  {v}: {{formula: "={r.choice(LAWS)}"}}', texts[i], count=1)
    options = {'base': {}}
    for o in ('a', 'b'):
        options[o] = {k: round(r.uniform(1, 9), 1) for k in r.sample(settable, r.randint(1, len(settable)))}
    aim, out = r.choice(['maximize', 'minimize']), max(k[1] for k in values() if k[0] == 0 and k[1][0] == 'w')
    lines = [f'    {o}: {{scalars: {{' + ', '.join(f'"{name(k)}": {v}' for k, v in s.items()) + '}}\n' if s else f'    {o}: {{}}\n'
             for o, s in r.sample(list(options.items()), len(options))]
    texts[0] += (f'monte_carlo:\n  enabled: true\n  iterations: 100\n  seed: {seed}\n  sampling: {r.choice(["latin_hypercube", "monte_carlo"])}\n'
                 f'  outputs:\n    - variable: s.{out}\ndecision:\n  {aim}: s.{out}\n  options:\n' + ''.join(lines))
    return {i: t.replace('5.1.0', '5.7.0') for i, t in texts.items()}, values, unsure, options, aim, out


def one(seed):
    made = decision(seed)
    if made is None:
        return seed, 0, [], {}
    texts, values, unsure, options, aim, out = made
    with tempfile.TemporaryDirectory() as d:
        for i, text in texts.items():
            with open(f'{d}/{"model" if i == 0 else f"f{i}"}.yaml', 'w') as f:
                f.write(text)
        said = files.forge(d, 'simulate', 'model.yaml', '--draws', 'd.csv', '-o', 'r.json')
        if said.startswith('FAILED'):
            return seed, 1, [said[:300]], texts
        with open(f'{d}/d.csv') as f:
            rows = list(csv.DictReader(f))
        with open(f'{d}/r.json') as f:
            result = json.load(f)['monte_carlo_results']
    pairs, gives = [], {o: [] for o in options}
    for n, row in enumerate(rows):
        drawn = {k: float(row[name(k)]) for k in unsure}
        for o, sets in options.items():
            gives[o].append(values({**drawn, **sets})[0, out])
            pairs.append((f'draw {n} of {o}', float(row[f's.{out}[{o}]']), gives[o][-1]))
    better = max if aim == 'maximize' else min
    means = {o: math.fsum(v) / len(rows) for o, v in gives.items()}
    said = result['decision']
    pairs += [(f"mean of {x['name']}", x['mean'], means[x['name']]) for x in said['options']]
    pairs.append(('the best', means[said['best']], better(means.values())))
    known = math.fsum(better(v) for v in zip(*gives.values())) / len(rows)
    pairs.append(('EVPI', said['evpi']['value'], abs(known - better(means.values()))))
    pairs.append(('the output', result['outputs'][f's.{out}']['mean'], means['base']))
    return seed, len(pairs), [f'{what}: {got}, not {want}' for what, got, want in pairs if not files.close(got, want)], texts


if __name__ == '__main__':
    count, new = 0, 0
    with ThreadPoolExecutor(4) as ex:
        for seed, checks, wrong, texts in ex.map(one, range(MODELS)):
            count += checks
            if wrong:
                new += 1
                print(f'NEW decision {seed}: {wrong[:3]}\n' + '\n'.join(f'# f{i}\n{t}' for i, t in sorted(texts.items())))
    print(f'{MODELS} decisions, {count} figures, {new} new')
    sys.exit(1 if new and '--fail' in sys.argv else 0)
