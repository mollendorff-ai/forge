#!/usr/bin/env python3
"""Random schedules: columns that read one another and the rows above.

Each table has a period column, inputs, and formula columns that read inputs,
earlier columns in the same row, any column (itself and later ones included)
through PREV one or more rows back, ROW(), the period's date and scalars;
scalars then read the columns, and a second table reads the first. Python
works the schedule out row by row from the definitions, the lines are
shuffled, and Forge must give every value. With --books, 200 are exported,
their stored results removed and recalculated by LibreOffice, and imported
back and calculated.

    FORGE=../../target/release/forge python3 periods.py --fail --books
"""
import calendar
import datetime
import math
import os
import random
import re
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import webs  # noqa: E402

MODELS = 2000
BOOKS = 200
HELD = 'E-PREV-COLUMN-BY-BOTH-ITS-NAMES'


def starts(first, count, unit):
    """The dates on which the periods start; a start on the 31st gives a shorter month's last day."""
    out = []
    for n in range(count):
        if unit in ('day', 'week'):
            out.append(first + datetime.timedelta(days=n * (7 if unit == 'week' else 1)))
            continue
        months = first.year * 12 + first.month - 1 + n * {'month': 1, 'quarter': 3, 'year': 12}[unit]
        year, month = divmod(months, 12)
        out.append(datetime.date(year, month + 1, min(first.day, calendar.monthrange(year, month + 1)[1])))
    return out


def schedule(seed):
    """The text, the scalars, the columns, and the period column's dates."""
    r = random.Random(f'schedule {seed}')
    rows = r.randint(1, 14)
    first = datetime.date(r.randint(1995, 2035), r.choice([1, 3, 5, 7, 8, 10, 12]), r.choice([1, 1, 1, 15, 28, 29, 30, 31]))
    unit = r.choice(['day', 'week', 'month', 'quarter', 'year'])
    dates = starts(first, rows, unit)
    scalars = {('p', f'k{i}'): round(r.uniform(-2, 2), 2) for i in range(3)}
    text = {k: str(v) for k, v in scalars.items()}
    names = [f'f{i}' for i in range(r.randint(2, 5))]
    inputs = {f'c{i}': [round(r.uniform(-3, 3), 2) for _ in range(rows)] for i in range(2)}
    text.update({('s', c): str(v) for c, v in inputs.items()})
    text['s', 'at'] = f'{{start: {first}, count: {rows}, unit: {unit}}}'
    rules = {}
    for n, f in enumerate(names):
        terms, line = [], []
        for _ in range(r.randint(1, 3)):
            kind, sign = r.random(), r.choice([1, -1])
            if kind < .45:
                c, back, k = r.choice(names + list(inputs)), r.choice([1, 1, 1, 2, 5]), r.choice(list(scalars))
                m = r.choice([0.5, 1, -0.25])
                what = f'PREV({c} * {m}, p.{k[1]}' + (f', {back})' if back > 1 or r.random() < .2 else ')')
                terms.append((sign, lambda i, get, c=c, m=m, back=back, k=k: get(c, i - back) * m if i >= back else scalars[k]))
            elif kind < .7:
                c, m = r.choice(names[:n] + list(inputs)), r.choice([0.5, 1, -0.25])
                what = f'{r.choice(["", "s."])}{c} * {m}'
                terms.append((sign, lambda i, get, c=c, m=m: get(c, i) * m))
            elif kind < .8:
                what = 'ROW() / 10'
                terms.append((sign, lambda i, get: (i + 1) / 10))
            elif kind < .9:
                what = '(YEAR(at) - 2000 + MONTH(at) / 100 + DAY(at) / 1000)'
                terms.append((sign, lambda i, get: dates[i].year - 2000 + dates[i].month / 100 + dates[i].day / 1000))
            else:
                c, d = r.choice(list(inputs)), r.choice(names[:n] + list(inputs))
                # Equal decimals may differ in the last bit: Excel and Forge compare 15 digits
                what = f'IF({c} > {d}, MAX({c}, 1), {d})'
                terms.append((sign, lambda i, get, c=c, d=d: max(get(c, i), 1) if get(c, i) > get(d, i) + 1e-9 else get(d, i)))
            line.append((' + ' if sign > 0 else ' - ') * bool(line) + ('-' if sign < 0 and not line else '') + what)
        rules[f], text['s', f] = terms, f'"={"".join(line)}"'
    columns = {**{c: list(v) for c, v in inputs.items()}, **{f: [] for f in names}}
    for i in range(rows):
        for f in names:
            columns[f].append(math.fsum(sign * term(i, lambda c, j: columns[c][j]) for sign, term in rules[f]))
    a, b, at = r.choice(names), r.choice(names), r.randint(1, rows)
    for name, formula, value in [
        ('total', f'=SUM(s.{a}) - INDEX(s.{b}, {at})', math.fsum(columns[a]) - columns[b][at - 1]),
        ('last', f'=INDEX(s.{a}, COUNT(s.{a})) + MAX(s.{b})', columns[a][-1] + max(columns[b])),
        ('days', '=MAX(s.at) - MIN(s.at)', (dates[-1] - dates[0]).days),
    ]:
        scalars['o', name], text['o', name] = value, f'{{formula: "{formula}"}}'
    of = {('s', c): v for c, v in columns.items()}
    run, total = [], scalars['o', 'last']
    for x, y in zip(columns[a], columns[b]):
        total = total / 2 + x - y
        run.append(total)
    of['u', 'run'], text['u', 'run'] = run, f'"=PREV(run, o.last) / 2 + s.{a} - s.{b}"'
    of['u', 'one'], text['u', 'one'] = [1.0] * rows, str([1] * rows)
    blocks = []
    for g in 'psou':
        lines = [f'  {k[1]}: {v}\n' for k, v in text.items() if k[0] == g]
        r.shuffle(lines)
        blocks.append(f'{g}:\n' + ''.join(lines))
    r.shuffle(blocks)
    return '_forge_version: "5.2.0"\n' + ''.join(blocks), scalars, of, dates


def calculated(path, scalars, columns, dates):
    code, out, err = webs.forge('calculate', path, '--dry-run')
    if code:
        return ['calculate: ' + err]
    got, table, days = {}, None, None
    for line in out.split('\n'):
        if m := re.search(r'Table: (\w+)', line):
            table = m.group(1)
        elif m := re.match(r'\s+(\w+) = \[(.*)\]', line):
            if m.group(1) == 'at':
                days = re.findall(r'\d{4}-\d\d-\d\d', m.group(2))
            else:
                got[table, m.group(1)] = [float(x) for x in m.group(2).split(',')]
        elif m := re.match(r'\s+(\w+)\.(\w+) = (\S+)$', line):
            got[m.group(1), m.group(2)] = float(m.group(3))
    bad = webs.compare(got, scalars, columns)
    return bad if days in (None, [str(d) for d in dates]) else bad + [f'dates {days}, not {[str(d) for d in dates]}']


def held(text, bad):
    """A formula that reads a column of its table as s.x and as x in PREV is calculated before that column."""
    both = any(re.search(rf'PREV\({c} ', f) for f in re.findall(r'"=(.*)"', text) for c in re.findall(r's\.(f\d)', f))
    return both and all('is known only up to the row being calculated' in b or 'use a failed formula' in b for b in bad)


def one(job):
    seed, folder = job
    text, *right = schedule(seed)
    with open(f'{folder}/{seed}.yaml', 'w') as f:
        f.write(text)
    return seed, text, calculated(f'{folder}/{seed}.yaml', *right)


def book(job):
    seed, folder = job
    _, *right = schedule(seed)
    if wrong := webs.bare_book(seed, folder):
        return seed, [wrong]
    return seed, ['back: ' + b for b in calculated(f'{folder}/b{seed}.yaml', *right)]


def recalculated(seed, folder):
    from openpyxl import load_workbook
    _, scalars, columns, dates = schedule(seed)
    if not os.path.exists(f'{folder}/out/s{seed}.xlsx'):
        return ['LibreOffice wrote no workbook']
    got, bad = {}, []
    for ws in load_workbook(f'{folder}/out/s{seed}.xlsx', data_only=True):
        rows = list(ws.iter_rows(values_only=True))
        if ws.title in ('p', 'o'):
            got.update({(ws.title, r[0]): r[1] for r in rows[1:]})
            continue
        for c in zip(*rows):
            if c[0] == 'at':
                days = [v.date() if isinstance(v, datetime.datetime) else v for v in c[1:]]
                bad += [] if days == dates else [f'dates {days}']
            else:
                got[ws.title, c[0]] = list(c[1:])
    return ['LibreOffice: ' + b for b in bad + webs.compare(got, scalars, columns)]


if __name__ == '__main__':
    new = known = 0
    with tempfile.TemporaryDirectory() as folder, ThreadPoolExecutor(4) as ex:
        for seed, text, bad in ex.map(one, [(s, folder) for s in range(MODELS)]):
            if bad and held(text, bad):
                known += 1
            elif bad:
                new += 1
                print(f'NEW schedule {seed}: {bad[:2]}\n{text}')
        print(f'{MODELS} schedules calculated, {known} held ({HELD}), {new} new')
        if '--books' in sys.argv:
            wrong = dict(ex.map(book, [(s, folder) for s in range(BOOKS)]))
            list(ex.map(webs.recalculate, [(first, folder) for first in range(0, BOOKS, 100)]))
            for seed in range(BOOKS):
                bad = wrong[seed] + recalculated(seed, folder)
                if bad and not held(schedule(seed)[0], wrong[seed] or ['']):
                    new += 1
                    print(f'NEW book {seed}: {bad[:2]}')
            print(f'{BOOKS} workbooks recalculated by LibreOffice and imported back, {new} new')
    sys.exit(1 if new and '--fail' in sys.argv else 0)
