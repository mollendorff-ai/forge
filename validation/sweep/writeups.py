#!/usr/bin/env python3
"""A write-up's numbers, filled in and checked, whatever Markdown is around.

Each write-up links to results of one of files.py's models (as written and
under a scenario) from tables, lists, quotes, headings, notes and reference
links, each number written wrong in a random format: decimals, separators, a
percentage. forge calculate must write each as Python's decimal arithmetic
rounds it (half away from zero, from 15 significant digits) and change no
other byte; forge validate must fail before and pass after. Links in code,
comments and pictures, and to other places, must stay as they are.

    FORGE=../../target/release/forge python3 writeups.py --fail
"""
import os
import random
import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from decimal import ROUND_HALF_UP, Decimal

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import files  # noqa: E402

PAGES = 2000
AROUND = ['The figure is {} here.', 'It is **{}**, _{}_.', '| a | {} |\n|---|---|\n| b | {} |', '- one {}\n  - two {}', '> quoted {} and {}',
          '# A title of {}', '利润是{}。Coût : {} €', 'a_{}_b {}\\*', '<b>{}</b> &amp; {}', 'x[^1] {}\n\n[^1]: note {}', 'line {}\r\nnext {}\r\n']
KEPT = ['`[1](model.yaml#s.w0)` in code', '```\n[2](model.yaml#s.w0)\n```', '[4](https://x.org/model.yaml#s.w0)', '[words](model.yaml)',
        '\\[5](model.yaml#s.w0)', '<!-- [6](model.yaml#s.w0) -->', '![7](model.yaml#s.w0)']


def written(value, decimals, commas, percent):
    d = Decimal(f'{value:.15g}') * (100 if percent else 1)
    d = d.quantize(Decimal(1).scaleb(-decimals), rounding=ROUND_HALF_UP)
    digits = f'{abs(d):,f}' if commas else f'{abs(d):f}'
    return ('-' if d < 0 else '') + digits + ('%' if percent else '')


def one(seed):
    r = random.Random(f'page {seed}')
    texts, values, _, _ = files.draw(seed)
    scale = r.choice([1, 1000, 0.001, 123456.789])
    texts[0] += f'big:\n  z: {{formula: "=s.w0 * {scale} - s.w1"}}\nscenarios:\n  new: {{probability: 1.0, scalars: {{"s.v0": 3}}}}\n'
    runs = {}
    for query, change in (('', {}), ('?scenario=new', {(0, 'v0'): 3})):
        v = values(change)
        z = v[0, 'w0'] * scale - v[0, 'w1']
        runs[query] = {'s.w0': v[0, 'w0'], 's.w1': v[0, 'w1'], 'big.z': z, 'z': z, 's.v0': v[0, 'v0']}
    before, after, places = [], [], []

    def link():
        query, result = r.choice(list(runs)), r.choice(['s.w0', 's.w1', 'big.z', 'z', 's.v0'])
        value, form = runs[query][result], (r.randint(0, 6), r.random() < .5, r.random() < .3)
        # At a tie the last bit of a sum decides, and Python's sum() keeps one more than Forge's
        while len({written(value * (1 + e), *form) for e in (-1e-13, 0, 1e-13)}) > 1:
            form = r.randint(0, 6), *form[1:]
        # A wrong number of four digits or more: a shorter one says nothing about separators
        wrong, right = written(r.choice([1, -1]) * 98765.4321, *form), written(value, *form)
        where, kind = f'model.yaml{query}#{result}', r.random()
        if kind < .6:
            return f'[{wrong}]({where})', f'[{right}]({where})'
        if kind < .75:
            return f'[{wrong}](<{where}> "a title")', f'[{right}](<{where}> "a title")'
        places.append(f'[ref {len(places)}]: {where}')
        return f'[{wrong}][ref {len(places) - 1}]', f'[{right}][ref {len(places) - 1}]'

    for _ in range(r.randint(2, 6)):
        frame = r.choice(AROUND)
        links = [link() for _ in range(frame.count('{}'))]
        before.append(frame.format(*[x for x, _ in links]))
        after.append(frame.format(*[x for _, x in links]))
        if r.random() < .4:
            before.append(r.choice(KEPT))
            after.append(before[-1])
    before, after = ('\n\n'.join(p + places) + '\n' for p in (before, after))
    with tempfile.TemporaryDirectory() as d:
        for i, text in texts.items():
            with open(f'{d}/{"model" if i == 0 else f"f{i}"}.yaml', 'w') as f:
                f.write(text)
        with open(f'{d}/page.md', 'w', newline='') as f:
            f.write(before)
        early = files.forge(d, 'validate', 'page.md').startswith('FAILED')
        said = files.forge(d, 'calculate', 'page.md')
        with open(f'{d}/page.md', newline='') as f:
            got = f.read()
        late = files.forge(d, 'validate', 'page.md')
    if said.startswith('FAILED'):
        return seed, said[:300]
    if got != after:
        return seed, next((f'{a!r}, not {b!r}' for a, b in zip(got.split('\n'), after.split('\n')) if a != b), 'another length')
    if early != (before != after) or late.startswith('FAILED'):
        return seed, f'validate: failed before {early}, after {late[:200]}'
    return seed, None


if __name__ == '__main__':
    count = Counter()
    with ThreadPoolExecutor(4) as ex:
        for seed, wrong in ex.map(one, range(PAGES)):
            count['new' if wrong else 'right'] += 1
            if wrong:
                print(f'NEW page {seed}: {wrong}')
    print(f'{PAGES} write-ups, {count["new"]} new')
    sys.exit(1 if count['new'] and '--fail' in sys.argv else 0)
