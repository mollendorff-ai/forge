#!/usr/bin/env python3
"""What each analysis prints, against the figures of its own results file.

A command's text can be wrong where its JSON is right: `forge simulate` printed
a value of 730 as "about 73" from 10.0.0-rc.52 (E-SIMULATE-ABOUT-DROPS-ZEROS),
and no check of the JSON could see it. Here each command runs on models of many
sizes (a millionth to a trillion, below zero, whole hundreds) and every number
of its text must be a figure of its results file, or of the model, rounded to
the digits printed: half away from zero from 15 significant digits, the rule of
docs/REPORT.md. Three faults are told apart:

  WRONG  a printed number that no figure rounds to
  LOST   a figure that is not zero printed as zero, or a chance that is neither
         0 nor 1 printed as 0% or 100%
  SIZE   a printed amount that does not move with the model: the same line of
         the same model at another size says what it must be. This one catches
         what the first cannot: "about 11" for 110.04 is some figure of the
         run after all, when its seed is 11

    FORGE=../../target/release/forge python3 -I prints.py --fail
"""
import json
import os
import re
import subprocess
import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from decimal import ROUND_HALF_UP, Decimal

FORGE = os.environ.get('FORGE', 'forge')
SCALES = ['1e-6', '1e-4', '0.01', '1', '73', '100', '1000', '1e6', '1e9', '1e12', '-1', '-1000']


def num(x):
    """A number as YAML text, 15 significant digits, never an exponent."""
    d = Decimal(repr(float(f'{x:.15g}')))
    s = format(d, 'f')
    return s


def simulate(k):
    return f"""_forge_version: "5.1.0"
i:
  a:
    value: {num(7.3 * k)}
    formula: "=MC.Normal({num(7.3 * k)}, {num(abs(1.9 * k))})"
  b:
    value: {num(2.1 * k)}
    formula: "=MC.Uniform({num(min(1.2 * k, 3.4 * k))}, {num(max(1.2 * k, 3.4 * k))})"
  c: {num(0.37 * k)}
r:
  out:
    formula: "=i.a - i.b * 1.3 - i.c"
monte_carlo:
  iterations: 2000
  seed: 11
  outputs:
    - variable: r.out
      percentiles: [10, 50, 90]
      thresholds: ["> {num(4 * k)}", "> {num(-90 * abs(k))}"]
      expected_shortfall: [5]
"""


def decision(k):
    return f"""_forge_version: "5.7.0"
i:
  a:
    value: {num(7.3 * k)}
    formula: "=MC.Normal({num(1.1 * k)}, {num(abs(4.7 * k))})"
  go: 1
r:
  out:
    formula: "=i.a * i.go"
monte_carlo:
  iterations: 2000
  seed: 11
  outputs:
    - variable: r.out
decision:
  maximize: r.out
  options:
    go: {{scalars: {{}}}}
    stop: {{scalars: {{i.go: 0}}}}
"""


def scenarios(k):
    return f"""_forge_version: "5.1.0"
i:
  a: {num(7.3 * k)}
  b: {num(2.1 * k)}
r:
  out:
    formula: "=i.a - i.b * 2"
  rate:
    formula: "=i.b / i.a / 1000"
scenarios:
  up: {{probability: 0.3333, scalars: {{i.a: {num(9.17 * k)}}}}}
  mid: {{probability: 0.6627, scalars: {{i.a: {num(5.03 * k)}}}}}
  low: {{probability: 0.004, scalars: {{i.a: {num(1.19 * k)}}}}}
"""


def tree(k):
    return f"""_forge_version: "5.1.0"
decision_tree:
  name: T
  root:
    type: decision
    name: Go
    branches:
      go: {{cost: {num(1.37 * k)}, next: c}}
      stay: {{value: {num(0.21 * k)}}}
  nodes:
    c:
      type: chance
      name: Luck
      branches:
        good: {{probability: 0.99957, value: {num(8.31 * k)}}}
        bad: {{probability: 0.00043, value: {num(-3.7 * k)}}}
"""


def tornado(k):
    return f"""_forge_version: "5.1.0"
tornado:
  output: r.out
  inputs:
    - {{name: i.a, low: {num(min(5.1 * k, 9.7 * k))}, high: {num(max(5.1 * k, 9.7 * k))}}}
    - {{name: i.b, low: {num(min(1.13 * k, 2.9 * k))}, high: {num(max(1.13 * k, 2.9 * k))}}}
i:
  a: {num(7.3 * k)}
  b: {num(2.1 * k)}
r:
  out:
    formula: "=i.a - i.b * 1.7"
"""


def bootstrap(k):
    data = [5.2, -1.8, 3.1, 4.5, -2.7, 6.8, 2.3, -4.1, 3.7, 5.5, -1.2, 8.2]
    rows = ', '.join(num(x * k) for x in data)
    return f"""_forge_version: "5.1.0"
bootstrap:
  iterations: 2000
  confidence_levels: [0.90, 0.95, 0.995]
  seed: 42
  data: [{rows}]
  statistic: mean
"""


def realopt(k):
    if k < 0:
        return None
    return f"""_forge_version: "5.1.0"
real_options:
  name: R
  method: black_scholes
  underlying:
    current_value: {num(12.37 * k)}
    volatility: 0.3047
    risk_free_rate: 0.0513
    time_horizon: 3
    dividend_yield: 0.02
  traditional_npv: {num(1.91 * k)}
  options:
    - {{type: defer, name: wait, max_deferral: 2, exercise_cost: {num(10.46 * k)}}}
    - {{type: expand, name: grow, exercise_cost: {num(5.39 * k)}, expansion_factor: 1.7}}
    - {{type: abandon, name: sell, salvage_value: {num(3.71 * k)}}}
"""


def game(k):
    return f"""_forge_version: "5.7.0"
games:
  g:
    players: [me, you]
    strategies: {{me: [up, down], you: [left, right]}}
    payoffs:
      up: {{left: [{num(1.37 * k)}, {num(2.6 * k)}], right: [{num(5.21 * k)}, {num(1.9 * k)}]}}
      down: {{left: [{num(3.3 * k)}, {num(0.7 * k)}], right: [{num(2.45 * k)}, {num(4.1 * k)}]}}
"""


def insights(k):
    return f"""_forge_version: "5.1.0"
i:
  price: {num(7.3 * k)}
  cost: {num(7.03 * k)}
  fixed: {num(0.11 * k)}
r:
  out:
    formula: "=i.price - i.cost - i.fixed"
"""


def bayes(p):
    if not 0 < p < 1:
        return None
    return f"""_forge_version: "5.1.0"
bayesian_network:
  name: N
  nodes:
    rain:
      type: discrete
      states: ["yes", "no"]
      prior: [{num(p)}, {num(1 - p)}]
    wet:
      type: discrete
      states: ["yes", "no"]
      parents: ["rain"]
      cpt:
        "yes": [0.9, 0.1]
        "no": [0.2, 0.8]
"""


def rates(k):
    """The varied input as an input is written: eighths of a point, a loan."""
    return f"""_forge_version: "5.1.0"
i:
  rate: 0.04375
  loan: {num(400000 * k)}
r:
  payment:
    formula: "=-PMT(i.rate / 12, 300, i.loan)"
"""


def mixed(k):
    """Numbers of every size at once, for the commands that show a model."""
    return f"""_forge_version: "5.1.0"
i:
  a: {num(0.000734 * k)}
  b: {num(730 * k)}
  c: 2.675
  d: 99.996
r:
  s:
    formula: "=i.b * i.c"
  t:
    formula: "=i.a / 3"
  u:
    formula: "=i.b / i.d"
scenarios:
  x: {{i.b: {num(100 * k)}}}
  y: {{i.b: {num(990 * k)}}}
"""


COMMANDS = {
    'simulate': [('simulate', simulate), ('decision', decision)],
    'scenarios': [('scenarios', scenarios)],
    'decision-tree': [('tree', tree)],
    'tornado': [('tornado', tornado)],
    'bootstrap': [('bootstrap', bootstrap)],
    'real-options': [('realopt', realopt)],
    'game': [('game', game)],
    'insights': [('insights', insights)],
    'bayesian': [('bayes', bayes)],
    'sensitivity': [('one way', rates), ('two way', rates)],
    'elasticity': [('elasticity', mixed)],
    'compare': [('compare', mixed)],
    'report': [('report', mixed)],
}
SPAN = ['--vary', 'i.rate', '--range', '0.04125,0.045,0.00125', '--output-var', 'r.payment']
# The commands whose text and JSON are two --format of one run
FORMATS = {'one way': SPAN, 'elasticity': ['--output-var', 'r.s'], 'compare': ['--scenarios', 'x,y'], 'report': []}
# Numbers that are no figure of the results: how the run was made, and advice
NOT_FIGURES = re.compile(r'Execution time|Iterations:|Nodes:|File:|fewer than 5,000 runs|Checked \d+ inputs|min=\S+ max=\S+|Mean of the worst \S+%|1% more of an input|^\s+Vary2?: ')
# (model, kind) -> the item that holds it
HELD = {
    'E-SIMULATE-ABOUT-DROPS-ZEROS': r'about \d',
    'E-BOOTSTRAP-CONFIDENCE-LABEL': r'% CI: |Original statistic|Bootstrap mean|Bootstrap std error|Bias: ',
    'E-RARE-CHANCES-PRINTED-AS-NEVER': r'with probability|P\(|Most likely|best in \S+% of runs|^bayesian .*\|',
    'E-AMOUNTS-UNDER-A-CENT': r'^(decision-tree|real-options) .*\$0\.00',
    'E-GAMES-OVER-A-MILLION-HAVE-NO-EQUILIBRIUM': r'^game 0 equilibria',
}
# docs/REPORT.md: closer to zero than this prints 0.00
TINY = Decimal('0.0000005')
NUMBER = re.compile(r'(?<![\w.])([-−+]?)\$?(\d{1,3}(?:,\d{3})+|\d+)(\.\d+)?(e[-+]?\d+)?(%?)(?![\w])', re.I)


def figures(node, out):
    if isinstance(node, dict):
        for k, v in node.items():
            figures(v, out)
            for m in NUMBER.finditer(str(k)):
                out.append(value_of(m)[0])
    elif isinstance(node, list):
        for v in node:
            figures(v, out)
    elif isinstance(node, bool):
        pass
    elif isinstance(node, (int, float)):
        out.append(Decimal(repr(node)))
    elif isinstance(node, str):
        for m in NUMBER.finditer(node):
            out.append(value_of(m)[0])


def value_of(m):
    sign, whole, frac, exp, pct = m.groups()
    text = whole.replace(',', '') + (frac or '') + (exp or '')
    v = Decimal(text)
    if sign in '-−' and sign:
        v = -v
    return v, len(frac or '.') - 1, pct


def rounds_to(fig, shown, places):
    d = Decimal(f'{fig:.15g}') if fig else Decimal(0)
    if abs(d) > Decimal('1e25'):
        return False
    q = d.quantize(Decimal(1).scaleb(-places), rounding=ROUND_HALF_UP)
    return q == shown


def check(line, sources, money=False):
    """The numbers of a line no figure rounds to, and those shown as zero."""
    bad = []
    for m in NUMBER.finditer(line):
        shown, places, pct = value_of(m)
        if line[:m.start()].endswith('about '):  # three significant digits, ADR-083
            if not any(f and abs(shown / f - 1) <= Decimal('0.0051') for x in sources for f in (abs(x),)) and any(abs(f) >= TINY for f in sources):
                bad.append(('WRONG', m.group(0)))
            continue
        near = [f * 100 if pct else f for f in sources]
        if not any(rounds_to(f, s, places) for f in near for s in (shown, -shown)):
            bad.append(('WRONG', m.group(0)))
        elif shown == 0 and (places or pct or money) and not any(abs(f) < TINY for f in near):
            bad.append(('LOST', m.group(0)))
        elif pct and shown == 100 and Decimal(100) not in near:
            bad.append(('LOST', m.group(0)))
    return bad


REFERENCE = '1e6'  # amounts there print eight digits or more


def moves(line, reference, k):
    """The amounts of a line that are not the reference line's, times k."""
    a, b = list(NUMBER.finditer(line)), list(NUMBER.finditer(reference))
    if len(a) != len(b) or NUMBER.sub('#', line).split() != NUMBER.sub('#', reference).split():
        return []
    bad = []
    for m, r in zip(a, b):
        shown, places, _ = value_of(m)
        said, there, _ = value_of(r)
        slack = Decimal(1).scaleb(-places) * Decimal('0.51')
        rough = Decimal('0.011') if line[:m.start()].endswith('about ') else Decimal('0.000002')
        ok = any(abs(shown - want) <= slack + abs(want) * rough + Decimal(1).scaleb(-there) * k for want in (said * k, said))
        if not ok and shown == 0 and abs(said * k) < TINY:
            ok = True
        if not ok:
            bad.append(('SIZE', m.group(0)))
    return bad


def run(job):
    command, name, scale, text = job
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, 'm.yaml'), 'w') as f:
            f.write(text)

        def forge(*args):
            return subprocess.run([FORGE, command, 'm.yaml', *args], cwd=folder, capture_output=True, text=True, timeout=120)
        if name == 'two way':
            k = float(scale)
            low = min(400000 * k, 401000 * k)
            args = [*SPAN, '--vary2', 'i.loan', '--range2=' + ','.join(num(x) for x in (low, low + abs(1000 * k), abs(1000 * k)))]
            p, q = forge(*args), forge(*args, '--format', 'json')
            data = q.stdout
        elif name in FORMATS:
            p, q = forge(*FORMATS[name]), forge(*FORMATS[name], '--format', 'json')
            data = q.stdout
        else:
            p = forge('-o', 'out.json')
            data = None
            if p.returncode == 0:
                with open(os.path.join(folder, 'out.json')) as f:
                    data = f.read()
    return command, name, scale, text, p.returncode, p.stdout, p.stderr, json.loads(data) if p.returncode == 0 else None


def derived(command, data):
    """Figures a line works out from two of the file: the gap to the plan."""
    out = []
    if command == 'simulate':
        for o in data['monte_carlo_results']['outputs'].values():
            out.append(Decimal(repr(abs(o['mean'] - o['at_plan']))))
    return out


def jobs():
    for command, models in COMMANDS.items():
        for name, make in models:
            for s in SCALES if name != 'bayes' else ['0.0000312', '0.0004', '0.0975', '0.99996', '0.5']:
                text = make(float(s))
                if text:
                    yield command, name, s, text


def rules():
    """The value at which exercising an option neither gains nor loses, by hand:
    (factor - 1) x value = cost to expand, (1 - factor) x value = what a
    contraction saves, the salvage for an abandon."""
    kinds = [('expand', f, k, k / (f - 1), '>') for f in (1.1, 1.5, 2.0, 3.0) for k in (20.0, 5000000.0)]
    kinds += [('contract', f, k, k / (1 - f), '<') for f in (0.2, 0.5, 0.9) for k in (10.0, 2000000.0)]
    kinds += [('abandon', None, k, k, '<') for k in (0.41, 80.0, 3000000.0)]
    for kind, f, k, right, side in kinds:
        inputs = {'expand': f'exercise_cost: {num(k)}, expansion_factor: {f}',
                  'contract': f'exercise_cost: {num(k)}, contraction_factor: {f}',
                  'abandon': f'salvage_value: {num(k)}'}[kind]
        data = run(('real-options', 'rules', '1', f"""_forge_version: "5.1.0"
real_options:
  name: Rules
  method: binomial
  underlying: {{current_value: {num(5 * k)}, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 3}}
  options:
    - {{type: {kind}, name: o, {inputs}}}
"""))[7]
        said = data['options']['o']['optimal_trigger']
        m = re.fullmatch(r'value ([<>]) \$([\d,.]+)', said)
        ok = m and m.group(1) == side and abs(float(m.group(2).replace(',', '')) / right - 1) < 0.005
        yield kind, inputs, said, right, ok


def main():
    count, new = Counter(), 0
    for kind, inputs, said, right, ok in rules():
        count['numbers'] += 1
        if not ok:
            count['E-REAL-OPTIONS-EXPAND-AND-CONTRACT-RULES'] += 1
            if '--show' in sys.argv:
                print(f'held: {kind} {inputs}: {said}, {right:,.2f} is right')
    with ThreadPoolExecutor(4) as ex:
        results = list(ex.map(run, list(jobs())))
    at_reference = {r[1]: r[5].split('\n') for r in results if r[2] == REFERENCE}
    for command, name, scale, text, code, out, err, data in results:
        if code:
            new += 1
            print(f'NEW {name} {scale}, refused: {(err or out).strip()[-300:]}')
            continue
        if command == 'sensitivity':  # an input is printed as written
            first = [line.split()[0] for line in out.split('\n') if re.match(r'\s*0\.04', line)]
            for want in ('0.04125', '0.0425', '0.04375', '0.045'):
                count['numbers'] += 1
                if not any(re.fullmatch(want + '0*', x) for x in first):
                    count['E-SENSITIVITY-VARIED-INPUT-DIGITS'] += 1
        src = derived(command, data)
        figures(data, src)
        if name not in ('bayes',):
            figures(text, src)
        lines = out.split('\n')
        same = at_reference.get(name, [])
        if len(same) != len(lines) or float(scale) < 0:
            same = [None] * len(lines)
        for line, other in zip(lines, same):
            seen = NOT_FIGURES.sub('', line) if 'min=' in line or 'worst' in line else '' if NOT_FIGURES.search(line) else line
            found = check(seen, src, '$' in line)
            if other and seen:
                k = Decimal(scale) / Decimal(REFERENCE)
                found += [x for x in moves(line, other, k) if x[1] not in [y[1] for y in found]]
            for kind, tok in found:
                where = f'{command} {line.strip()} @{tok}'
                item = next((i for i, rule in HELD.items() if re.search(rule, where)), None)
                if item:
                    count[item] += 1
                else:
                    new += 1
                    print(f'NEW {kind} {name} {scale}: {tok!r} in: {line.strip()[:170]}')
            count['numbers'] += len(NUMBER.findall(seen))
    print(f'{count.pop("numbers")} printed numbers, {new} new; held:')
    for item, k in count.most_common():
        print(f'  {k:4} {item}')
    sys.exit(1 if new and '--fail' in sys.argv else 0)


if __name__ == '__main__':
    main()
