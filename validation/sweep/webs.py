#!/usr/bin/env python3
"""Random webs of scalars and tables that read each other, in any order.

Each model has three groups and two tables, whose formulas read one another
across groups, tables and rows. Python works out every value as it writes the
formula, from the definition of each operation; the lines of a group, and the
groups, are then shuffled, so a formula often stands before what it reads.
Forge must give every value. With --books, the first 300 models are also
exported, their stored results removed and the workbooks recalculated by
LibreOffice (soffice), and imported back and calculated by Forge.

    FORGE=../../target/release/forge python3 webs.py --fail --books
"""
import math
import os
import random
import re
import subprocess
import sys
import tempfile
import zipfile
from concurrent.futures import ThreadPoolExecutor

FORGE = os.environ.get('FORGE', 'forge')
MODELS = 3000
BOOKS = 300
GROUPS, TABLES = ['ga', 'gb', 'gc'], ['ta', 'tb']
OF_A_COLUMN = [('SUM', math.fsum), ('MAX', max), ('MIN', min), ('AVERAGE', lambda v: math.fsum(v) / len(v)), ('COUNT', len)]


def web(seed):
    """The model's text, its scalars and its columns with their right values."""
    r = random.Random(seed)
    scalars, columns, text = {}, {}, {}
    number = lambda: round(r.uniform(-9, 9), 2)
    rows = r.randint(1, 6)
    for g in GROUPS:
        for i in range(2):
            scalars[g, f'k{i}'] = number()
            text[g, f'k{i}'] = str(scalars[g, f'k{i}'])
    for t in TABLES:
        length = rows if r.random() < .6 else r.randint(1, 6)
        for i in range(2):
            columns[t, f'c{i}'] = [number() for _ in range(length)]
            text[t, f'c{i}'] = str(columns[t, f'c{i}'])
    for n in range(r.randint(4, 16)):
        if r.random() < .55:
            g, line, value = r.choice(GROUPS), '', 0.0
            for j in range(r.randint(1, 3)):
                sign, kind = r.choice([1, -1]) if j else 1, r.random()
                if kind < .5:
                    k, m = r.choice(list(scalars)), r.choice([1, 2, 0.5])
                    name = k[1] if k[0] == g and r.random() < .5 else '.'.join(k)
                    part, worth = f'{name} * {m}', scalars[k] * m
                elif kind < .8:
                    c, (fn, of) = r.choice(list(columns)), r.choice(OF_A_COLUMN)
                    part, worth = f'{fn}({".".join(c)})', of(columns[c])
                else:
                    c = r.choice(list(columns))
                    i = r.randint(1, len(columns[c]))
                    part, worth = f'INDEX({".".join(c)}, {i})', columns[c][i - 1]
                line += (' + ' if sign > 0 else ' - ') * bool(j) + part
                value += sign * worth
            scalars[g, f'f{n}'], text[g, f'f{n}'] = value, f'{{formula: "={line}"}}'
        else:
            t = r.choice(TABLES)
            a = r.choice([c for c in columns if c[0] == t])
            b = r.choice([c for c in columns if len(columns[c]) == len(columns[a])])
            k, c = r.choice(list(scalars)), r.choice(list(columns))
            other = b[1] if b[0] == t else '.'.join(b)
            tenth = math.fsum(columns[c]) / 10
            columns[t, f'f{n}'] = [x * scalars[k] - y + tenth for x, y in zip(columns[a], columns[b])]
            text[t, f'f{n}'] = f'"={a[1]} * {".".join(k)} - {other} + SUM({".".join(c)}) / 10"'
    blocks = []
    for g in GROUPS + TABLES:
        lines = [f'  {k[1]}: {v}\n' for k, v in text.items() if k[0] == g]
        r.shuffle(lines)
        blocks.append(f'{g}:\n' + ''.join(lines))
    r.shuffle(blocks)
    return '_forge_version: "5.1.0"\n' + ''.join(blocks), scalars, columns


def near(got, want):
    return isinstance(got, (int, float)) and abs(got - want) <= 1e-9 * max(1, abs(want))


def forge(*args):
    p = subprocess.run([FORGE, *args], capture_output=True, text=True)
    return p.returncode, p.stdout, p.stderr


def calculated(path, scalars, columns):
    """What Forge gives that Python does not, for a model on disk."""
    code, out, err = forge('calculate', path, '--dry-run')
    if code:
        return ['calculate: ' + err[-300:]]
    got, table = {}, None
    for line in out.split('\n'):
        if m := re.search(r'Table: (\w+)', line):
            table = m.group(1)
        elif m := re.match(r'\s+(\w+) = \[(.*)\]', line):
            got[table, m.group(1)] = [float(x) for x in m.group(2).split(',')]
        elif m := re.match(r'\s+(\w+)\.(\w+) = (\S+)$', line):
            got[m.group(1), m.group(2)] = float(m.group(3))
    return compare(got, scalars, columns)


def compare(got, scalars, columns):
    bad = [f'{".".join(k)}: {got.get(k)}, not {v}' for k, v in scalars.items() if not near(got.get(k), v)]
    for k, v in columns.items():
        g = got.get(k) or []
        if len(g) != len(v) or not all(map(near, g, v)):
            bad.append(f'{".".join(k)}: {g}, not {v}')
    return bad


def one(job):
    seed, folder = job
    text, scalars, columns = web(seed)
    path = f'{folder}/{seed}.yaml'
    with open(path, 'w') as f:
        f.write(text)
    return seed, text, calculated(path, scalars, columns)


def bare_book(seed, folder):
    """Export a model, take the stored results out, import it back: what went wrong, or None."""
    code, out, err = forge('export', f'{folder}/{seed}.yaml', f'{folder}/{seed}.xlsx')
    if code or 'Not exported' in out:
        return f'export: {out[-300:]}{err}'
    with zipfile.ZipFile(f'{folder}/{seed}.xlsx') as z, zipfile.ZipFile(f'{folder}/s{seed}.xlsx', 'w') as q:
        for name in z.namelist():
            body = z.read(name)
            if name.startswith('xl/worksheets/sheet'):
                body = re.sub(rb'(</f>)<v>[^<]*</v>', rb'\1', body)
            q.writestr(name, body)
    code, _, err = forge('import', f'{folder}/{seed}.xlsx', f'{folder}/b{seed}.yaml')
    return f'import: {err}' if code else None


def book(job):
    seed, folder = job
    _, scalars, columns = web(seed)
    if wrong := bare_book(seed, folder):
        return seed, [wrong]
    return seed, ['back: ' + b for b in calculated(f'{folder}/b{seed}.yaml', scalars, columns)]


def recalculate(job):
    """A hundred workbooks through LibreOffice, which writes none of 300 given at once."""
    first, folder = job
    subprocess.run(['soffice', f'-env:UserInstallation=file://{folder}/office{first}', '--headless', '--convert-to', 'xlsx',
                    '--outdir', f'{folder}/out', *[f'{folder}/s{s}.xlsx' for s in range(first, first + 100)]], capture_output=True)


def recalculated(seed, folder):
    from openpyxl import load_workbook
    _, scalars, columns = web(seed)
    path = f'{folder}/out/s{seed}.xlsx'
    if not os.path.exists(path):
        return ['LibreOffice wrote no workbook']
    got = {}
    for ws in load_workbook(path, data_only=True):
        rows = list(ws.iter_rows(values_only=True))
        if ws.title in GROUPS:
            got.update({(ws.title, r[0]): r[1] for r in rows[1:]})
        else:
            got.update({(ws.title, c[0]): [v for v in c[1:] if v is not None] for c in zip(*rows)})
    return ['LibreOffice: ' + b for b in compare(got, scalars, columns)]


if __name__ == '__main__':
    new = 0
    with tempfile.TemporaryDirectory() as folder, ThreadPoolExecutor(4) as ex:
        for seed, text, bad in ex.map(one, [(s, folder) for s in range(MODELS)]):
            if bad:
                new += 1
                print(f'NEW web {seed}: {bad[:2]}\n{text}')
        print(f'{MODELS} webs calculated, {new} differ')
        if '--books' in sys.argv:
            wrong = dict(ex.map(book, [(s, folder) for s in range(BOOKS)]))
            list(ex.map(recalculate, [(first, folder) for first in range(0, BOOKS, 100)]))
            for seed in range(BOOKS):
                bad = wrong[seed] + recalculated(seed, folder)
                if bad:
                    new += 1
                    print(f'NEW book {seed}: {bad[:2]}')
            print(f'{BOOKS} workbooks recalculated by LibreOffice and imported back, {new} webs and workbooks differ')
    sys.exit(1 if new and '--fail' in sys.argv else 0)
