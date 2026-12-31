#!/usr/bin/env python3
"""A model over several files: its workbook, its variance, and its scenario
through the MCP server and the REST API.

files.py's random models of two to four files that include one another, whose
every value Python knows for any value of an input.

- Exported with its included files: every figure of the workbook, its cached
  results taken out and recalculated by LibreOffice, is Python's; so it is
  after one input's cell is changed, unless Forge listed a formula it wrote as
  a value; imported back, the files give the same again.
- forge variance of the model and of the same model with one input changed, in
  whichever file it is: each line's budget, actual, variance, percentage and
  alert, by the definition (actual - budget, over the budget's size).
- The changed input as a scenario through forge mcp and forge serve: the same
  figures as the command line gives.

    FORGE=../../target/release/forge python3 filebooks.py --fail
"""
import json
import os
import re
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

import yaml
from openpyxl import load_workbook

from files import close, draw, forge

FORGE = os.environ.get('FORGE', 'forge')
MODELS = 600
BOOKS = 200
HELD = {'scenario': 'E-SCENARIO-MISSES-A-SHARED-INCLUDE'}


def write(folder, texts):
    os.makedirs(folder)
    for i, text in texts.items():
        with open(f'{folder}/{"model" if i == 0 else f"f{i}"}.yaml', 'w') as f:
            f.write(text)


def sheet_of(k, table):
    """The sheet of a value, as forge export --help lays it out."""
    return ('' if k[0] == 0 else f'f{k[0]}.') + ('t' if table else 's' if k[0] == 0 else 'Scalars')


def figures(path):
    """Every figure of a workbook under the name (file, value)."""
    got = {}
    for ws in load_workbook(path, data_only=True):
        i = int(m.group(1)) if (m := re.match(r'f(\d)\.', ws.title)) else 0
        rows = list(ws.iter_rows(values_only=True))
        if ws.title.endswith('t'):
            got.update({(i, c[0]): list(c[1:]) for c in zip(*rows)})
        else:
            got.update({(i, r[0].split('.')[-1]): r[1] for r in rows[1:]})
    return got


def wrong(got, right):
    bad = []
    for k, v in right.items():
        if k not in got:
            bad.append(f'{k} missing')
        elif k[1] == 'col':
            if len(got[k]) != len(v) or not all(isinstance(a, (int, float)) and close(a, b) for a, b in zip(got[k], v)):
                bad.append(f'{k}: {got[k]}, not {v}')
        elif not isinstance(got[k], (int, float)) or not close(got[k], v):
            bad.append(f'{k}: {got[k]}, not {v}')
    return bad


def included(values, texts):
    """The values of the model and of the files it includes itself: those with sheets."""
    own = {0} | {int(n) for n in re.findall(r'file: f(\d)', texts[0])}
    return {k: v for k, v in values.items() if k[0] in own}


def book(job):
    """Export a model; its workbook with no cached figure, as written and with one input changed."""
    seed, folder = job
    texts, _, changed, _ = draw(seed)
    d = f'{folder}/b{seed}'
    write(d, texts)
    said = forge(d, 'export', 'model.yaml', 'm.xlsx')
    if said.startswith('FAILED'):
        return seed, said, False
    live = 'written as a value' not in said
    for name, value in (('as', None), ('to', 7)):
        wb = load_workbook(f'{d}/m.xlsx')
        ws = wb[sheet_of(changed, False)]
        for row in ws.iter_rows(min_row=2):
            if value is not None and row[0].value.split('.')[-1] == changed[1]:
                row[1].value = value
        wb.save(f'{folder}/{name}{seed}.xlsx')
    said = forge(d, 'import', 'm.xlsx', 'back/model.yaml') if os.makedirs(f'{d}/back') is None else ''
    if said.startswith('FAILED'):
        return seed, 'import: ' + said, live
    out = forge(f'{d}/back', 'calculate', 'model.yaml', '--dry-run')
    return seed, back(out, included(draw(seed)[1](), texts)), live


def back(out, right):
    """What the imported files calculate to: the model's scalars, its table and the included scalars."""
    got = {(0, n): float(v) for n, v in re.findall(r'^\s+s\.(\w+) = (\S+)$', out, re.M)}
    got |= {(int(i), n): float(v) for i, n, v in re.findall(r'^\s+@f(\d)\.s\.(\w+) = (\S+)$', out, re.M)}
    got |= {(0, 'col'): [float(x) for x in v.split(',')] for v in re.findall(r'^\s+col = \[(.*)\]$', out, re.M)}
    return wrong(got, {k: v for k, v in right.items() if k[0] == 0 or k[1] != 'col'}) and f'{wrong(got, right)[:3]} {out[-300:]}'


def recalculate(job):
    first, names, folder = job
    subprocess.run(['soffice', f'-env:UserInstallation=file://{folder}/office{first}', '--headless', '--convert-to', 'xlsx',
                    '--outdir', f'{folder}/out', *names], capture_output=True)


def variance(job):
    seed, folder = job
    texts, values, changed, _ = draw(seed)
    d = f'{folder}/v{seed}'
    write(f'{d}/budget', texts)
    actual = dict(texts)
    actual[changed[0]] = re.sub(rf'^  {changed[1]}: .*$', f'  {changed[1]}: 7', texts[changed[0]], flags=re.M)
    write(f'{d}/actual', actual)
    said = forge(d, 'variance', 'budget/model.yaml', 'actual/model.yaml', '-o', 'v.yaml')
    if said.startswith('FAILED'):
        return seed, said
    with open(f'{d}/v.yaml') as f:
        report = yaml.safe_load(f)
    before, after = values(), values({changed: 7})
    bad, lines = [], report['variances']
    rows = {r['name']: r for r in lines} if isinstance(lines, list) else lines
    for k, b in before.items():
        if k[0] or k[1] == 'col':
            continue
        row, a = rows.get(f's.{k[1]}'), after[k]
        if row is None:
            bad.append(f'{k} missing')
            continue
        moved = 0 if close(a, b) else a - b
        percent = moved / abs(b) * 100 if b else 0
        alert = bool(moved) and (abs(percent) >= 10 or a * b <= 0)
        ok = (abs(row['budget'] - b) < 1e-6 and abs(row['actual'] - a) < 1e-6 and abs(row['variance'] - moved) < 1e-6
              and (a * b <= 0 or abs(row['variance_pct'] - percent) < .0051))
        if not ok or abs(abs(percent) - 10) > 1e-6 and row.get('alert', row.get('exceeds_threshold')) != alert:
            bad.append(f'{k}: {row}, not {b} {a} {moved} {percent} {alert}')
    return seed, bad


def served(folder, seeds):
    """The changed input as a scenario, by the command line, forge mcp and forge serve."""
    calls, found = [], []
    for seed in seeds:
        texts, _, changed, _ = draw(seed)
        name = f's.{changed[1]}' if changed[0] == 0 else f'@f{changed[0]}.s.{changed[1]}'
        texts[0] += f'scenarios:\n  new: {{probability: 1.0, scalars: {{"{name}": 7}}}}\n'
        write(f'{folder}/s{seed}', texts)
        calls.append({'file_path': f'{folder}/s{seed}/model.yaml', 'dry_run': True, 'scenario': 'new'})
    lines = [{'jsonrpc': '2.0', 'id': 0, 'method': 'initialize', 'params': {
        'protocolVersion': '2024-11-05', 'capabilities': {}, 'clientInfo': {'name': 'sweep', 'version': '1'}}},
        {'jsonrpc': '2.0', 'method': 'notifications/initialized'}]
    lines += [{'jsonrpc': '2.0', 'id': n + 1, 'method': 'tools/call', 'params': {'name': 'forge_calculate', 'arguments': c}}
              for n, c in enumerate(calls)]
    p = subprocess.run([FORGE, 'mcp', '--root', folder], input='\n'.join(map(json.dumps, lines)) + '\n', capture_output=True, text=True)
    answers = {m['id']: m for m in map(json.loads, p.stdout.splitlines())}
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        port = s.getsockname()[1]
    server = subprocess.Popen([FORGE, 'serve', '-p', str(port)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    try:
        for _ in range(100):
            try:
                opener.open(f'http://127.0.0.1:{port}/health').close()
                break
            except OSError:
                time.sleep(.05)
        for n, (seed, call) in enumerate(zip(seeds, calls)):
            _, values, changed, shared = draw(seed)
            right = {f's.{k[1]}': v for k, v in values({changed: 7}).items() if k[0] == 0 and k[1] != 'col'}
            out = forge(f'{folder}/s{seed}', 'calculate', 'model.yaml', '--dry-run', '--scenario', 'new')
            line = {f's.{k}': float(v) for k, v in re.findall(r'^\s+s\.(\w+) = (\S+)$', out, re.M)}
            tool = json.loads(answers[n + 1]['result']['content'][0]['text'])['scalars']
            request = urllib.request.Request(f'http://127.0.0.1:{port}/api/v1/calculate', json.dumps(call).encode(),
                                             {'Content-Type': 'application/json'})
            with opener.open(request) as reply:
                rest = json.load(reply)['data']['result']['scalars']
            same = all(close(tool[k], line[k]) and close(rest[k], line[k]) for k in right)
            found.append((seed, shared, same, all(close(line[k], v) for k, v in right.items())))
    finally:
        server.terminate()
        server.wait()
    return found


if __name__ == '__main__':
    count, new = Counter(), 0

    def report(what, seed, bad):
        global new
        if bad:
            new += 1
            count[f'{what} wrong'] += 1
            if count[f'{what} wrong'] < 3:
                print(f'NEW model {seed}, {what}: {str(bad)[:700]}')

    with tempfile.TemporaryDirectory() as folder, ThreadPoolExecutor(4) as ex:
        live = {}
        for seed, bad, live[seed] in ex.map(book, [(s, folder) for s in range(BOOKS)]):
            report('export and import', seed, bad)
        names = [f'{folder}/{n}{s}.xlsx' for s in range(BOOKS) for n in ('as', 'to') if os.path.exists(f'{folder}/{n}{s}.xlsx')]
        list(ex.map(recalculate, [(n, names[n:n + 100], folder) for n in range(0, len(names), 100)]))
        for seed in range(BOOKS):
            texts, values, changed, _ = draw(seed)
            for name, right in (('as', values()), ('to', values({changed: 7}))):
                if name == 'to' and not live[seed]:
                    continue
                count[f'workbooks {name}'] += 1
                path = f'{folder}/out/{name}{seed}.xlsx'
                report(f'workbook {name}', seed, wrong(figures(path), included(right, texts)) if os.path.exists(path) else 'no workbook')
        for seed, bad in ex.map(variance, [(s, folder) for s in range(MODELS)]):
            count['variances'] += 1
            report('variance', seed, bad)
        for seed, shared, same, right in served(folder, range(BOOKS)):
            count['scenarios served'] += 1
            report('mcp or rest is not the command line', seed, not same)
            count['scenario held'] += not right and shared
            report('scenario', seed, not right and not shared)
    print(f'{dict(count)}; held: {HELD["scenario"]}; {new} new')
    sys.exit(1 if new and '--fail' in sys.argv else 0)
