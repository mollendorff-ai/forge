#!/usr/bin/env python3
"""What Forge keeps: a name whatever it is, a stored result, an exported cell.

- One model under 50 awkward names, one name at a time: the answers must be
  those of the plain names, and the model must export.
- A model calculated and then validated, at every size: what forge calculate
  has just stored is not out of date.
- A model with a formula that fails, exported: the cells of the formulas that
  fail must hold no number, and the cell of one that does not, its result.

    FORGE=../../target/release/forge python3 kept.py --fail
"""
import os
import re
import subprocess
import sys
import tempfile
import zipfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

FORGE = os.environ.get('FORGE', 'forge')
PLAIN = {'g': 'alpha', 'x': 'price', 'y': 'units', 't': 'flows', 'c': 'amount', 'd': 'cost', 'r': 'result'}
LONG = 'monthly_recurring_revenue_by_region'
NAMES = ('sum max if rate date pi e1 a1 r1c1 xfd1 log10 year now na row column index mc let not and or n t e i unit '
         'total price_2 price2 Price PRICE _x x_ x1 sum_ summary maximum iffy inf nan infinity none yes no on off '
         'coût hypothèse 单价 ß ı naïve straße résumé_net Ω history flow amounts unit_cost costs').split() + [LONG]
# 12.5 * 40 + 3; 730.75 - 268.75; 55 + 61.5 + 72.25 and 340.25 - 144.5; one / two + 12.5; 730.75 * 12.5
RIGHT = [503, 462, 384.5, 503 / 462 + 12.5, 9134.375]
MODEL = '''_forge_version: "5.1.0"
{g}:
  {x}: 12.5
  {y}: 40
  spare: 3
{t}:
  {c}: [100, 210.5, 340.25, 80]
  {d}: [55, 61.5, 72.25, 80]
  gain: "={c} - {d} * 2"
  scaled: "={c} * {g}.{x}"
{r}:
  one: {{formula: "={g}.{x} * {g}.{y} + {g}.spare"}}
  two: {{formula: "=SUM({t}.{c}) - SUM({t}.{d})"}}
  three: {{formula: '=SUMIF({t}.{c}, ">90", {t}.{d}) + MAX({t}.gain)'}}
  four: {{formula: "=one / two + IF({g}.{y} > 30, {g}.{x}, 0)"}}
  five: {{formula: "=SUM({t}.scaled)"}}
'''
FAILS = '''_forge_version: "5.1.0"
a:
  x: 10
  y: 0
  bad: {formula: "=x / y"}
  uses: {formula: "=bad + 1"}
  good: {formula: "=x * 2"}
'''
HELD = {
    'export': 'E-EXPORT-REFUSES-LONG-AND-TWIN-NAMES',
    'stored': 'E-VALIDATE-REJECTS-WHAT-CALCULATE-WROTE',
    'cell': 'E-EXPORT-FAILED-FORMULA-READS-ZERO',
}


def forge(*args):
    p = subprocess.run([FORGE, *args], capture_output=True, text=True)
    return p.returncode, p.stdout + p.stderr


def named(names):
    """The verdicts of a model under these names: (kind, what, wrong)."""
    text = MODEL.format(**PLAIN | names)
    with tempfile.TemporaryDirectory() as d:
        with open(f'{d}/m.yaml', 'w') as f:
            f.write(text)
        code, out = forge('calculate', f'{d}/m.yaml', '--dry-run')
        got = [float(v) for v in re.findall(r'\.(?:one|two|three|four|five) = (\S+)', out)]
        same = code == 0 and len(got) == 5 and all(abs(a - b) <= 1e-9 * b for a, b in zip(got, RIGHT))
        yield 'answer', names, None if same else (got or out[-300:])
        code, out = forge('export', f'{d}/m.yaml', f'{d}/m.xlsx')
        yield 'export', names, out.strip()[-160:] if code else None


def stored(total):
    with tempfile.TemporaryDirectory() as d:
        path = f'{d}/m.yaml'
        with open(path, 'w') as f:
            f.write(f'_forge_version: "5.1.0"\ni: {{total: {total}, people: 7}}\nr:\n  each: {{formula: "=i.total / i.people"}}\n')
        code, out = forge('calculate', path)
        if code:
            yield 'answer', total, out[-300:]
            return
        code, out = forge('validate', path)
        yield 'stored', total, ' '.join(out.split())[-200:] if code else None


def cell(_):
    with tempfile.TemporaryDirectory() as d:
        with open(f'{d}/m.yaml', 'w') as f:
            f.write(FAILS)
        forge('export', f'{d}/m.yaml', f'{d}/m.xlsx')
        sheet = zipfile.ZipFile(f'{d}/m.xlsx').read('xl/worksheets/sheet1.xml').decode()
    for ref, right in (('B4', None), ('B5', None), ('B6', '20')):
        found = re.search(rf'<c r="{ref}"([^>]*)>(.*?)</c>', sheet)
        value = found and re.search(r'<v>(.*?)</v>', found.group(2))
        number = value and 't="e"' not in found.group(1) and value.group(1) != ''
        wrong = number and value.group(1) != right
        yield 'cell', ref, f'holds {value.group(1)}, right is {right or "no number"}' if wrong else None


def verdicts(job):
    check, what = job
    return list(check(what))


if __name__ == '__main__':
    jobs = [(named, {k: n}) for n in NAMES for k in PLAIN]
    jobs += [(named, {'g': 'Costs', 't': 'costs'}), (named, {'g': 'Costs', 'r': 'costs'})]
    jobs += [(stored, m * 10 ** e) for e in range(3, 16) for m in (1, 3, 11)] + [(cell, None)]
    count, held, new = 0, Counter(), 0
    with ThreadPoolExecutor(4) as ex:
        for results in ex.map(verdicts, jobs):
            for kind, what, wrong in results:
                count += 1
                expected = (kind == 'cell' or kind == 'stored' and what >= 10 ** 11
                            or kind == 'export' and re.search(r'limit of 31|already been used', wrong or ''))
                if wrong and kind in HELD and expected:
                    held[HELD[kind]] += 1
                elif wrong:
                    new += 1
                    print(f'NEW {kind} {what}: {wrong}')
    print(f'{count} checks, {new} new, held: {dict(held)}')
    sys.exit(1 if new and '--fail' in sys.argv else 0)
