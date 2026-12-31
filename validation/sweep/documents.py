#!/usr/bin/env python3
"""One model in one YAML document, and cut into several.

webs.py's random models, whose every value is known from Python, are cut into
two to five documents at any place between two groups, or inside a group of
scalars (ADR-052: the documents of a file are one model laid out in parts).
However it is cut, forge calculate must give Python's values and write them
beside their formulas and nowhere else, forge validate must accept the file,
the workbook must come back the same, and every analysis must print and write
what it does for the model in one document. Then the ways YAML 1.2 lets a
document start: with no --- before the first one (9.1.3, a bare document),
and with its content on the line of its --- (9.1.4). PyYAML reads each file
first, so a file it does not read as the documents meant judges nothing.

    FORGE=../../target/release/forge python3 documents.py --fail
"""
import os
import random
import re
import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

import yaml

from webs import GROUPS, calculated, compare, forge, web

MODELS = 600
VERSION = '_forge_version: "5.1.0"\n'
HELD = {'bare': 'E-MULTIDOC-FIRST-DOCUMENT-DROPPED', 'inline': 'E-MULTIDOC-FIRST-DOCUMENT-DROPPED'}


def analyses(r, scalars):
    """The sections that ask something of the model, and the commands that read them."""
    inputs = [k for k in scalars if k[1][0] == 'k']
    outputs = [k for k in scalars if k[1][0] == 'f']
    if not outputs:
        return None
    a, b = r.sample(['.'.join(k) for k in inputs], 2)
    out = '.'.join(r.choice(outputs))
    sections = [
        f'scenarios:\n  low: {{probability: 0.25, scalars: {{{a}: -3}}}}\n',
        f'scenarios:\n  high: {{probability: 0.75, scalars: {{{a}: 4, {b}: 2}}}}\n',
        f'tornado:\n  output: {out}\n  inputs:\n    - {{name: {a}, low: -5, high: 5}}\n    - {{name: {b}, low: 1, high: 6}}\n',
    ]
    commands = {
        'scenarios': ['scenarios', '-o', 'O.yaml'],
        'low': ['calculate', '--dry-run', '--scenario', 'low'],
        'compare': ['compare', '--scenarios', 'base,low,high'],
        'tornado': ['tornado', '-o', 'O.json'],
        'sensitivity': ['sensitivity', '--vary', a, '--range', '-4,4,2', '--output-var', out],
        'elasticity': ['elasticity', '--output-var', out],
        'audit': ['audit', out],
    }
    return sections, commands


def documents(r, text, sections):
    """The model's groups, some cut in two, and its sections, dealt into documents."""
    blocks = re.findall(r'^\w+:\n(?:  .*\n)+', text, re.M)
    parts = []
    for block in blocks:
        head, *lines = block.splitlines(True)
        if head[:-2] in GROUPS and len(lines) > 1 and r.random() < .4:
            at = r.randint(1, len(lines) - 1)
            parts += [head + ''.join(lines[:at]), head + ''.join(lines[at:])]
        else:
            parts.append(block)
    parts += sections
    r.shuffle(parts)
    docs = [[] for _ in range(r.randint(2, min(5, len(parts))))]
    for n, part in enumerate(parts):
        home = docs[n] if n < len(docs) else r.choice([d for d in docs if head_of(part) not in map(head_of, d)] or [None])
        if home is None or home is docs[n % len(docs)] and head_of(part) in map(head_of, home):
            home = []
            docs.append(home)
        home.append(part)
    return [''.join(d) for d in docs if d]


def head_of(part):
    return part.split(':', 1)[0]


def written(r, docs):
    """The documents in one file, each separator written one of the ways YAML has."""
    out = r.choice(['', '# the plan --- in parts\n', '\n\n'])
    for n, doc in enumerate(docs):
        out += r.choice(['---\n', '--- \n', '---   # a part\n']) + r.choice(['', '\n', '# notes\n'])
        out += VERSION + r.choice(['', f'_name: part{n}\n', f'_name: "part {n}"\n']) + doc
        out += r.choice(['', '\n', '# the end of a part\n', '---\n# nothing here\n'])
    return out


def meant(path, docs):
    """Whether PyYAML reads the file as these documents."""
    with open(path, encoding='utf-8') as f:
        got = [d for d in yaml.safe_load_all(f) if d]
    want = [yaml.safe_load(d) for d in docs]
    return [{k: v for k, v in d.items() if k[0] != '_'} for d in got] == want


def said(folder, name, command):
    """What a command prints and writes for a file, without the file's own name."""
    output = f'{folder}/{name}-out.{command[command.index("-o") + 1][2:]}' if '-o' in command else ''
    args = [output if a.startswith('O.') else a for a in command]
    code, out, err = forge(args[0], f'{folder}/{name}.yaml', *args[1:])
    if output and os.path.exists(output):
        with open(output) as f:
            out += f.read()
    lines = (out + err).replace(f'{folder}/{name}', 'FILE').splitlines()
    return code, sorted(lines) if command[0] in ('calculate', 'audit') else lines


def one(job):
    seed, folder = job
    r = random.Random(f'documents {seed}')
    text, scalars, columns = web(seed)
    asked = analyses(r, scalars)
    sections, commands = asked or ([], {})
    docs = documents(r, text, sections)
    whole, cut = f'{folder}/{seed}-one', f'{folder}/{seed}-cut'
    in_order = sorted(sections[:2], key=''.join(docs).index)
    scenarios = 'scenarios:\n' + ''.join(s.split('\n', 1)[1] for s in in_order) if sections else ''
    with open(whole + '.yaml', 'w') as f:
        f.write(text + scenarios + ''.join(sections[2:]))
    body = written(r, docs)
    with open(cut + '.yaml', 'w') as f:
        f.write(body)
    if not meant(cut + '.yaml', docs):
        return seed, body, {'yaml': 'the script wrote a file PyYAML reads otherwise'}
    found = {'calculate': calculated(cut + '.yaml', scalars, columns)}
    for name, command in commands.items():
        a, b = said(folder, f'{seed}-one', command), said(folder, f'{seed}-cut', command)
        found[name] = None if a == b else [x for x in zip(a[1], b[1]) if x[0] != x[1]][:2] or (a, b)
    code, _, err = forge('variance', whole + '.yaml', cut + '.yaml', '--threshold', '0.000001', '--fail-on-alert')
    found['variance'] = err if code else None
    if not forge('export', cut + '.yaml', cut + '.xlsx')[0]:
        for flag in ([], ['--multi-doc']):
            code, _, err = forge('import', cut + '.xlsx', cut + '-back.yaml', *flag)
            found[f'back{"".join(flag)}'] = err if code else calculated(cut + '-back.yaml', scalars, columns)
    else:
        found['export'] = 'refused'
    code, _, err = forge('calculate', cut + '.yaml')
    with open(cut + '.yaml') as f:
        stored = f.read()
    got = {}
    for doc in yaml.safe_load_all(stored) if not code else []:
        for g, group in (doc or {}).items():
            if g in GROUPS:
                got |= {(g, k): v['value'] if isinstance(v, dict) else v for k, v in group.items() if not isinstance(v, dict) or 'value' in v}
    found['stored'] = err if code else compare(got, scalars, {})
    found['bytes'] = None if re.sub(r', value: [^}]*}', '}', stored) == body else 'more than results changed'
    code, out, err = forge('validate', cut + '.yaml')
    found['validate'] = out + err if code else None
    return seed, body, {k: v for k, v in found.items() if v} | {'checks': len(found)}


def starts(job):
    """The same documents, the first with no ---, or one with its content beside its ---."""
    seed, folder = job
    r = random.Random(f'starts {seed}')
    text, scalars, columns = web(seed)
    docs = documents(r, text, [])
    kind = ('bare', 'inline')[seed % 2]
    if kind == 'bare':
        body = '---\n'.join(VERSION + d for d in docs)
    else:
        at = r.randrange(len(docs))
        flow = yaml.safe_dump({'_forge_version': '5.1.0'} | yaml.safe_load(docs[at]), default_flow_style=True, width=1e9)
        body = ''.join(f'--- {flow}' if n == at else '---\n' + VERSION + d for n, d in enumerate(docs))
    path = f'{folder}/{kind}{seed}.yaml'
    with open(path, 'w') as f:
        f.write(body)
    if not meant(path, docs):
        return kind, seed, body, 'the script wrote a file PyYAML reads otherwise'
    return kind, seed, body, calculated(path, scalars, columns)


if __name__ == '__main__':
    count, new = Counter(), 0
    with tempfile.TemporaryDirectory() as folder, ThreadPoolExecutor(4) as ex:
        for seed, body, found in ex.map(one, [(s, folder) for s in range(MODELS)]):
            count['checks'] += found.pop('checks', 1)
            for name, wrong in found.items():
                new += 1
                count[name] += 1
                if count[name] < 3:
                    print(f'NEW model {seed}, {name}: {str(wrong)[:600]}')
        for kind, seed, body, wrong in ex.map(starts, [(s, folder) for s in range(200)]):
            count['checks'] += 1
            if wrong and kind in HELD:
                count[f'{kind} refused' if 'calculate: ' in wrong[0] else f'{kind} in silence'] += 1
            elif wrong:
                new += 1
                print(f'NEW start {kind} {seed}: {wrong[:2]}\n{body}')
    print(f'{MODELS} models in several documents: {dict(count)}; held: {HELD["bare"]}; {new} new')
    sys.exit(1 if new and '--fail' in sys.argv else 0)
