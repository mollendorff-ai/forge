"""Run formula cases through Forge, LibreOffice and Gnumeric, and compare.

Each case (id, formula) becomes a scalar t.<id> = IFERROR(formula, -999999),
so an error on either side is the number -999999. Forge calculates the model;
`forge export` writes it to a workbook; LibreOffice recalculates a copy with
the cached values removed, and Gnumeric recalculates with --recalc. A value
is the same when it agrees to 1e-9, relative. The result, in
<workdir>/<name>_result.json, sorts every case into: all agree; Forge against
both engines; the engines against each other (Forge with one of them); all
three different. A case where Forge is alone is a candidate, not a verdict:
the suite holds Excel checks where Excel agrees with Forge against both.
"""
import csv, datetime as dt, json, os, re, shutil, subprocess, sys, zipfile

FORGE = os.environ.get("FORGE", "forge")
BASE = dt.date(1899, 12, 30)
ERR = -999999.0

def to_num(s):
    s = s.strip().strip('"')
    if s == "": return None
    m = re.fullmatch(r"(\d{4})[-/](\d{2})[-/](\d{2})", s)
    if m:
        return float((dt.date(*map(int, m.groups())) - BASE).days)
    m = re.fullmatch(r"(-?[\d.]+(?:E[-+]?\d+)?)%", s)
    if m: return float(m.group(1)) / 100
    m = re.fullmatch(r"(\d{1,2}):(\d{2}):(\d{2}(?:\.\d+)?)(?: (AM|PM))?", s)
    if m:
        h, mi, se, ap = int(m.group(1)), int(m.group(2)), float(m.group(3)), m.group(4)
        if ap == "PM" and h != 12: h += 12
        if ap == "AM" and h == 12: h = 0
        return (h * 3600 + mi * 60 + se) / 86400
    m = re.fullmatch(r"(\d{2})/(\d{2})/(\d{4,5})", s)
    if m:
        mo, d, y = map(int, m.groups())
        try: return float((dt.date(y, mo, d) - BASE).days)
        except ValueError: return s
    if s.upper() in ("TRUE", "FALSE"): return 1.0 if s.upper() == "TRUE" else 0.0
    try: return float(s)
    except ValueError: return s

def refusals(output, table, ids):
    """The cases of a model Forge refused, by id, with Forge's message: the
    lines that name a formula of the table (t.<id>, or <table>.<id> row 1)."""
    found = {}
    for m in re.finditer(rf"\b{table}\.(\w+)(?: row \d+)?: (.*)", output):
        if m.group(1) in ids:
            found[m.group(1)] = m.group(2).strip()
    return found


def calculate(y, cases, write, table, parse, refused):
    """Forge's values of the cases, writing the model with write(cases). Given
    a dict, refused gets each case whose formula makes Forge refuse the whole
    model, with its message, and the model is calculated again without it; the
    cases left are returned with the values."""
    cases = list(cases)
    while True:
        write(cases)
        out = subprocess.run([FORGE, "calculate", y, "--dry-run"], capture_output=True, text=True)
        forge = parse(out.stdout)
        if forge or refused is None:
            return cases, forge, out
        got = refusals(out.stdout + out.stderr, table, {cid for cid, _ in cases})
        if not got:
            return cases, forge, out
        refused.update(got)
        cases = [c for c in cases if c[0] not in got]


def run(name, cases, workdir, extra="", refused=None):
    os.makedirs(workdir, exist_ok=True)
    y = os.path.join(workdir, f"{name}.yaml")
    def write(cases):
        with open(y, "w") as f:
            f.write('_forge_version: "5.4.0"\nt:\n')
            for cid, formula in cases:
                body = formula.lstrip("=")
                f.write(f'  {cid}: {{formula: {json.dumps("=IFERROR(" + body + ", -999999)")}}}\n')
            f.write(extra)
    def parse(stdout):
        forge = {}
        for line in stdout.splitlines():
            m = re.match(r"\s+t\.(\w+) = (.*)$", line)
            if m: forge[m.group(1)] = to_num(m.group(2))
        return forge
    cases, forge, out = calculate(y, cases, write, "t", parse, refused)
    if not forge:
        print(out.stdout[-2000:], out.stderr[-2000:]); raise SystemExit("forge failed")
    x = os.path.join(workdir, f"{name}.xlsx")
    r = subprocess.run([FORGE, "export", y, x], capture_output=True, text=True)
    if r.returncode: print(r.stdout, r.stderr); raise SystemExit("export failed")
    # strip cached values so LibreOffice recalculates
    s = os.path.join(workdir, f"{name}_nocache.xlsx")
    with zipfile.ZipFile(x) as zin, zipfile.ZipFile(s, "w", zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            if item.filename.startswith("xl/worksheets/"):
                data = re.sub(rb"(<c [^>]*>)(<f>[^<]*</f>)<v>[^<]*</v>", rb"\1\2", data)
            zout.writestr(item, data)
    lo_dir = os.path.join(workdir, "lo_" + name); shutil.rmtree(lo_dir, ignore_errors=True)
    subprocess.run(["soffice", "--headless", "--convert-to",
                    "csv:Text - txt - csv (StarCalc):44,34,76,1,,0,false,true,false,false,false,-1",
                    "--outdir", lo_dir, s], capture_output=True)
    gn_dir = os.path.join(workdir, "gn_" + name); shutil.rmtree(gn_dir, ignore_errors=True); os.makedirs(gn_dir)
    subprocess.run(["ssconvert", "-S", "--recalc", x, os.path.join(gn_dir, "%s.csv")], capture_output=True)
    def read(p):
        return list(csv.reader(open(p)))
    lo_rows = read(os.path.join(lo_dir, f"{name}_nocache-t.csv"))
    sheets = sorted(os.listdir(gn_dir))
    gn_rows = max((read(os.path.join(gn_dir, f)) for f in sheets), key=len)
    # LibreOffice CSV loses the Name column header text when values are blank; align by position
    names = [r[0] for r in gn_rows[1:]]
    assert len(names) == len(cases), f"engine CSV has {len(names)} rows for {len(cases)} cases (wrong sheet?)"
    assert len(lo_rows) - 1 == len(cases), f"LibreOffice CSV has {len(lo_rows)-1} rows for {len(cases)} cases"
    lo_vals = [to_num(r[1]) if len(r) > 1 else None for r in lo_rows[1:]]
    gn_vals = [to_num(r[1]) if len(r) > 1 else None for r in gn_rows[1:]]
    res = []
    for i, n in enumerate(names):
        res.append((n, forge.get(n), lo_vals[i] if i < len(lo_vals) else None, gn_vals[i]))
    return res

def same(a, b):
    if a is None or b is None: return a is b
    if isinstance(a, str) or isinstance(b, str): return a == b
    return abs(a - b) <= 1e-9 * max(1.0, abs(a), abs(b)) or (abs(a) < 1e-6 and abs(a - b) <= 5e-15)

def classify(res, formulas):
    out = {"all_agree": [], "forge_vs_both": [], "engines_differ_forge_lo": [], "engines_differ_forge_gn": [], "all_differ": []}
    for n, f, lo, gn in res:
        fl, fg, lg = same(f, lo), same(f, gn), same(lo, gn)
        if fl and fg: out["all_agree"].append(n)
        elif lg: out["forge_vs_both"].append((n, formulas[n], f, lo))
        elif fl: out["engines_differ_forge_lo"].append((n, formulas[n], f, gn))
        elif fg: out["engines_differ_forge_gn"].append((n, formulas[n], f, lo))
        else: out["all_differ"].append((n, formulas[n], f, lo, gn))
    return out

def report(name, cases, workdir, extra="", held=()):
    return _report(run, name, cases, workdir, extra, held)


def run_text(name, cases, workdir, extra="", refused=None):
    """Like run, for formulas that can give text: each case is a column of a
    one-row table s, =IFERROR(formula, "#ERR"), so an error on either side is
    the text #ERR. Values are compared as text, or as numbers when both read
    as numbers."""
    os.makedirs(workdir, exist_ok=True)
    y = os.path.join(workdir, f"{name}.yaml")
    ids = {cid for cid, _ in cases}
    def write(cases):
        with open(y, "w") as f:
            f.write('_forge_version: "5.4.0"\ns:\n  k: [1]\n')
            for cid, formula in cases:
                body = formula.lstrip("=")
                f.write(f'  {cid}: {json.dumps("=IFERROR(" + body + ", \"#ERR\")")}\n')
            f.write(extra)
    def parse(stdout):
        forge = {}
        for line in stdout.splitlines():
            m = re.match(r"\s+(\w+) = \[(.*)\]$", line)
            if m and m.group(1) in ids:
                v = m.group(2)
                forge[m.group(1)] = json.loads(v) if v.startswith('"') else to_num(v)
        return forge
    cases, forge, out = calculate(y, cases, write, "s", parse, refused)
    if not forge:
        print(out.stdout[-3000:], out.stderr[-3000:]); raise SystemExit("forge failed")
    x = os.path.join(workdir, f"{name}.xlsx")
    r = subprocess.run([FORGE, "export", y, x], capture_output=True, text=True)
    if r.returncode: print(r.stdout, r.stderr); raise SystemExit("export failed")
    s = os.path.join(workdir, f"{name}_nocache.xlsx")
    with zipfile.ZipFile(x) as zin, zipfile.ZipFile(s, "w", zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            if item.filename.startswith("xl/worksheets/"):
                data = re.sub(rb"(<c [^>]*>)(<f>[^<]*</f>)<v>[^<]*</v>", rb"\1\2", data)
                data = re.sub(rb'(<c [^>]*?) t="(?:str|s)"([^>]*>)(<f>[^<]*</f>)', rb"\1\2\3", data)
            zout.writestr(item, data)
    lo_dir = os.path.join(workdir, "lo_" + name); shutil.rmtree(lo_dir, ignore_errors=True)
    subprocess.run(["soffice", "--headless", "--convert-to",
                    "csv:Text - txt - csv (StarCalc):44,34,76,1,,0,false,true,false,false,false,-1",
                    "--outdir", lo_dir, s], capture_output=True)
    gn_dir = os.path.join(workdir, "gn_" + name); shutil.rmtree(gn_dir, ignore_errors=True); os.makedirs(gn_dir)
    subprocess.run(["ssconvert", "-S", "--recalc", x, os.path.join(gn_dir, "%s.csv")], capture_output=True)
    def cols(p):
        rows = list(csv.reader(open(p, newline="")))
        return dict(zip(rows[0], rows[1]))
    lo = cols(os.path.join(lo_dir, f"{name}_nocache-s.csv"))
    gn = cols(os.path.join(gn_dir, "s.csv"))
    def val(v):
        if v is None: return None
        n = to_num(v)
        return n if isinstance(n, float) and not re.fullmatch(r"\d{4}-\d{2}-\d{2}|\d{2}/\d{2}/\d{4}", v.strip()) else v
    res = []
    for cid, _ in cases:
        f = forge.get(cid)
        if isinstance(f, str): f = val(f)
        res.append((cid, f, val(lo.get(cid)), val(gn.get(cid))))
    return res

def report_text(name, cases, workdir, extra="", held=()):
    return _report(run_text, name, cases, workdir, extra, held)


# --fail: exit 1 when a case where Forge stands alone (against both engines,
# or all three different) or a case Forge refuses as a model is held by no
# rule of known.py and none of the grid's own (AU-SWEEPS-FAIL-ON-NEW)
FAIL = "--fail" in sys.argv[1:]
NEW = []
USED = {}


def call(formula):
    """The function and the argument texts of a formula that is one call,
    split at the top level: =DATEDIF(DATE(2024,2,29),DATE(2025,1,1),"YD") is
    DATEDIF and its three arguments. (None, []) for any other formula."""
    m = re.fullmatch(r"=?([A-Z][A-Z0-9.]*)\((.*)\)", formula.strip(), re.S)
    if not m:
        return None, []
    fn, body = m.groups()
    args, depth, cur, quoted = [], 0, "", False
    for ch in body:
        if ch == '"':
            quoted = not quoted
        if not quoted and ch in "({":
            depth += 1
        if not quoted and ch in ")}":
            depth -= 1
        if depth < 0:
            return None, []
        if ch == "," and depth == 0 and not quoted:
            args.append(cur.strip())
            cur = ""
        else:
            cur += ch
    args.append(cur.strip())
    return fn, args


class Held:
    """A difference of a grid that known.py's rules cannot name (an
    expression, a refusal): its id, a test on the case, the reason and where it
    is tracked. The case is a dict: id, formula, fn, args, forge, lo, gn and
    refused (Forge's message when it refused the model, else None)."""
    def __init__(self, rid, test, reason, tracked):
        self.id, self.test, self.reason, self.tracked = rid, test, reason, tracked


def holding(case, held):
    """The rule that holds the case, known.py's first, or None."""
    import known
    for rule in list(known.RULES) + list(held):
        try:
            if isinstance(rule, Held) and rule.test(case):
                return rule
            if not isinstance(rule, Held) and rule.covers(case):
                return rule
        except (IndexError, KeyError, TypeError, ValueError, AttributeError):
            continue
    return None


def _report(runner, name, cases, workdir, extra, held):
    formulas = dict(cases)
    refused = {}
    res = runner(name, cases, workdir, extra, refused)
    c = classify(res, formulas)
    c["refused"] = sorted(refused.items())
    print(f"== {name}: {len(cases)} cases; all agree {len(c['all_agree'])}; Forge vs both engines {len(c['forge_vs_both'])}; "
          f"engines differ (Forge=LO) {len(c['engines_differ_forge_lo'])}, (Forge=Gnumeric) {len(c['engines_differ_forge_gn'])}; "
          f"all differ {len(c['all_differ'])}; refused by Forge as a model {len(refused)}")
    json.dump(c, open(os.path.join(workdir, f"{name}_result.json"), "w"), indent=1, default=str)
    alone = [(n, f, lo, lo) for n, _, f, lo in c["forge_vs_both"]] + [(n, f, lo, gn) for n, _, f, lo, gn in c["all_differ"]]
    # a refused case is an error, written as each runner writes one
    alone += [(n, ERR if runner is run else "#ERR", None, None) for n in refused]
    used, new = {}, 0
    for n, f, lo, gn in alone:
        fn, args = call(formulas[n])
        case = {"id": n, "formula": formulas[n], "fn": fn, "args": args, "raw": args, "forge": f, "lo": lo, "gn": gn,
                "refused": refused.get(n)}
        rule = holding(case, held)
        if rule:
            used[rule.id] = used.get(rule.id, 0) + 1
            continue
        new += 1
        why = f"refused: {refused[n]}" if n in refused else f"Forge {f}, LibreOffice {lo}, Gnumeric {gn}"
        NEW.append(f"{name} {n}: {formulas[n]}: {why}")
    for rid, k in sorted(used.items()):
        print(f"  held {rid}: {k}")
    stale = [h.id for h in held if h.id not in used]
    if stale:
        print(f"  held by this grid and matched nothing this run: {', '.join(stale)}")
    print(f"  {len(alone) - new} where Forge stands alone are held, {new} by nothing")
    USED.update(used)
    return c


def finish():
    """Print each case held by nothing, and exit 1 on one under --fail."""
    for line in NEW:
        print("NEW  " + line)
    print(f"== {len(NEW)} where Forge stands alone, held by nothing" + (" (--fail)" if FAIL else ""))
    sys.exit(1 if FAIL and NEW else 0)
