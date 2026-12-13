"""The formula grammar against Excel's operator table: every pair of operators,
in both orders, with and without parentheses, and each operator on every kind
of operand (roadmap AU-MAP-OPERATORS).

    FORGE=../../target/release/forge python3 -I operators.py [--show N]

Excel's figure for each case comes from `excel()` below, which is Microsoft's
page "Calculation operators and precedence in Excel" written as a program:

- Precedence, highest first: negation (-, and the + sign), %, ^, * and /,
  + and -, &, then = < > <= >= <>. Operators of the same rank group left to
  right, ^ included (=2^3^2 is 64).
- Arithmetic (+ - * / ^ % and the sign) reads TRUE as 1, FALSE as 0, an empty
  cell as 0, and text as the number it spells ("2" is 2); other text, "" included,
  is #VALUE! (the page's ="1"+"2" is 3). x/0 is #DIV/0!; 0^0, a negative number
  to a fractional power and an overflow are #NUM!; 0 to a negative power #DIV/0!.
- & reads a number as Excel's General format writes it, TRUE and FALSE as
  their names, an empty cell as "" (the page's ="A"&TRUE is ATRUE).
- A comparison of two values of different kinds orders them numbers, then
  text, then FALSE, then TRUE (Excel's order of types, as in "Sort data in a
  range or table"), so 1="1" is FALSE and TRUE>100 is TRUE; text is compared
  without case. An empty cell compares as 0 against a number, "" against text,
  FALSE against a logical.

The reference operators (: , and the space) join cell ranges, which a Forge
formula does not have: it names columns.

Each case runs alone through Forge (one refusal would stop a model) as a
column of a one-row table, =IFERROR(case, "#ERR"), so its value keeps its kind:
a number, a text, a logical, or #ERR for any error. LibreOffice (26, as
validation.yml installs it) recalculates a workbook written here with the
same formulas, each beside ISTEXT of it. Where they differ from Excel's figure,
each case is matched to the roadmap item that holds it by what it does (the
tags `excel()` gives it), and Forge's answer is checked to be the one that
item's reading gives (`excel(..., reading="forge")`), so an item does not hide
a second cause; a difference no item holds is printed as NEW. A difference of
LibreOffice's is excused only where its own reading gives its answer. Each case that
a scalar can hold runs again as a scalar, which must answer as the column.
Exits 1 when either finds something. Gnumeric 1.12 is not a judge here: it
groups ^ right to left.
"""
import concurrent.futures as cf
import csv, json, math, os, re, shutil, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import FORGE
import openpyxl

WORK = os.path.join(os.path.dirname(os.path.abspath(__file__)), "work")

# ── Excel's operator table, as a program ─────────────────────────────────────
# A value is (kind, x): ("n", float), ("t", str), ("b", bool), ("e", None) for
# an empty cell, ("x", None) for any error.
ERRV = ("x", None)
ORDER = ("=", "<>", "<=", ">=", "<", ">")
TOKEN = re.compile(r'\s*(?:(\d+(?:\.\d*)?(?:E[-+]?\d+)?)|("(?:[^"]|"")*")|(TRUE|FALSE)\b|(e)\b|(<>|<=|>=|[-+*/^&=<>%()]))')


def tokens(src):
    out, i = [], 0
    while i < len(src):
        if src[i:].strip() == "":
            break
        m = TOKEN.match(src, i)
        if not m:
            raise ValueError(f"cannot read {src[i:]!r} in {src!r}")
        num, text, logical, empty, op = m.groups()
        if num is not None:
            out.append(("n", float(num)))
        elif text is not None:
            out.append(("t", text[1:-1].replace('""', '"')))
        elif logical is not None:
            out.append(("b", logical == "TRUE"))
        elif empty is not None:
            out.append(("e", None))
        else:
            out.append(("op", op))
        i = m.end()
    return out


def as_number(v, tags):
    k, x = v
    if k == "n":
        return x
    if k == "b":
        tags.add("logical")
        return 1.0 if x else 0.0
    if k == "e":
        return 0.0
    if k == "t":
        tags.add("text-as-number")
        try:
            return float(x) if x.strip() else None
        except ValueError:
            return None
    return None


def general(x):
    """A number as Excel's General format writes it (15 significant digits)."""
    if x == 0:
        return "0"
    s = format(x, ".15g")
    if "e" in s:
        mant, exp = s.split("e")
        return f"{mant}E{'+' if int(exp) >= 0 else '-'}{abs(int(exp)):02d}"
    return s


def as_text(v, tags):
    k, x = v
    if k == "n":
        return general(x)
    if k == "b":
        tags.add("logical")
        return "TRUE" if x else "FALSE"
    if k == "e":
        return ""
    return x


def arith(op, a, b, tags, reading="excel"):
    x, y = as_number(a, tags), as_number(b, tags)
    if x is None or y is None:
        return ERRV
    try:
        if op == "+": r = x + y
        elif op == "-": r = x - y
        elif op == "*": r = x * y
        elif op == "/":
            if y == 0:
                return ERRV
            r = x / y
        else:  # ^
            if x == 0 and y == 0:
                tags.add("zero-to-zero")
            if x < 0 and not float(y).is_integer():
                tags.add("root-of-negative")
            if reading == "libreoffice" and x == 0 and y == 0:
                return ("n", 1.0)
            if reading == "libreoffice" and x < 0 and y != 0 and float(1 / y).is_integer() and int(1 / y) % 2:
                return ("n", -((-x) ** y))  # an odd root of a negative number
            if x == 0 and y <= 0:
                return ERRV
            if x < 0 and not float(y).is_integer():
                return ERRV
            r = x ** y
    except OverflowError:
        return ERRV
    if isinstance(r, complex) or math.isinf(r) or math.isnan(r):
        return ERRV
    return ("n", r)


RANK = {"n": 0, "t": 1, "b": 2}


def spells_number(t):
    try:
        float(t)
        return True
    except ValueError:
        return False


def compare(op, a, b, tags, reading="excel"):
    forge_like = reading == "forge"
    if forge_like and op not in ("=", "<>"):
        a, b = (("n", 0.0) if v[0] == "e" else v for v in (a, b))  # an empty cell is 0 to the readings
    if a[0] == "e" and b[0] == "e":
        a = b = ("n", 0.0)
    elif a[0] == "e":
        a = {"n": ("n", 0.0), "t": ("t", ""), "b": ("b", False)}[b[0]]
        tags.add("empty-vs-" + b[0])
    elif b[0] == "e":
        b = {"n": ("n", 0.0), "t": ("t", ""), "b": ("b", False)}[a[0]]
        tags.add("empty-vs-" + a[0])
    kinds = {a[0], b[0]}
    if "b" in kinds:
        tags.add("logical")
    ordering = op not in ("=", "<>")
    if ordering and "t" in kinds:
        tags.add("order-text")
        if any(v[0] == "t" and spells_number(v[1]) for v in (a, b)):
            tags.add("order-numeric-text")
    if ordering and kinds == {"b", "n"}:
        tags.add("order-logical-number")
    if not ordering and len(kinds) == 2:
        tags.add("equal-across-kinds")
    if forge_like and ordering:
        # The held items' readings: a logical and text that spells a number
        # are ordered as numbers, other text is an error.
        x, y = as_number(a, set()), as_number(b, set())
        if x is None or y is None:
            return ERRV
        c = (x > y) - (x < y)
    elif a[0] != b[0]:
        c = (RANK[a[0]] > RANK[b[0]]) - (RANK[a[0]] < RANK[b[0]])
    else:
        x, y = a[1], b[1]
        if a[0] == "t":
            x, y = x.casefold(), y.casefold()
            if a[1] != b[1]:
                tags.add("text-case" if x == y else "text")
        c = (x > y) - (x < y)
    r = {"=": c == 0, "<>": c != 0, "<": c < 0, ">": c > 0, "<=": c <= 0, ">=": c >= 0}[op]
    return ("n", float(r)) if reading == "libreoffice" else ("b", r)


def binary(op, a, b, tags, reading="excel"):
    if a[0] == "x" or b[0] == "x":
        return ERRV
    if op == "&":
        tags.add("concat")
        return ("t", as_text(a, tags) + as_text(b, tags))
    if op in ORDER:
        return compare(op, a, b, tags, reading)
    return arith(op, a, b, tags, reading)


LEVELS = [ORDER, ("&",), ("+", "-"), ("*", "/"), ("^",)]


class Refused(Exception):
    """The held items' reading refuses the formula (a + sign)."""


def excel(src, reading="excel"):
    """Excel's value of a formula (without its =) and the tags of what it did.
    With reading "forge", the value under the readings the held items name, so
    a held difference can be checked to be that item's and no other; with
    "libreoffice", LibreOffice's (TRUE is 1 and a comparison gives 1 or 0, 0^0
    is 1, an odd root of a negative number is taken), so its differences from
    Excel can be checked to be those and no other."""
    toks, pos, tags = tokens(src), [0], set()
    if reading == "libreoffice":
        toks = [("n", float(t[1])) if t[0] == "b" else t for t in toks]

    def peek():
        return toks[pos[0]] if pos[0] < len(toks) else ("end", None)

    def take():
        t = peek()
        pos[0] += 1
        return t

    def level(i):
        if i == len(LEVELS):
            return percent()
        v = level(i + 1)
        while peek()[0] == "op" and peek()[1] in LEVELS[i]:
            op = take()[1]
            v = binary(op, v, level(i + 1), tags, reading)
        return v

    def percent():
        v = sign()
        while peek() == ("op", "%"):
            take()
            tags.add("percent")
            if v[0] != "x":
                x = as_number(v, tags)
                v = ERRV if x is None else ("n", x / 100)
        return v

    def sign():
        t = peek()
        if t == ("op", "-") or t == ("op", "+"):
            take()
            v = sign()
            if t[1] == "+":
                tags.add("unary-plus")
                if reading == "forge":
                    raise Refused(src)
                return v  # Excel's + sign changes nothing
            tags.add("negation")
            if v[0] == "x":
                return v
            x = as_number(v, tags)
            return ERRV if x is None else ("n", -x)
        return primary()

    def primary():
        t = take()
        if t == ("op", "("):
            v = level(0)
            if take() != ("op", ")"):
                raise ValueError(f"unbalanced {src!r}")
            return v
        if t[0] in ("n", "t", "b", "e"):
            if t[0] == "e":
                tags.add("empty")
            if t[0] == "b":
                tags.add("logical")
            return t
        raise ValueError(f"unexpected {t} in {src!r}")

    v = level(0)
    if pos[0] != len(toks):
        raise ValueError(f"left over in {src!r}")
    if v[0] == "e":  # a formula that is a lone empty cell gives 0
        v = ("n", 0.0)
    return v, tags


# ── The cases ────────────────────────────────────────────────────────────────
BINARY = ["^", "*", "/", "+", "-", "&", "=", "<>", "<", ">", "<=", ">="]
KINDS = ["2", "0", '"2"', '"0"', '"a"', '"B"', '""', "TRUE", "FALSE", "e"]
KIND_NAME = {"2": "n2", "0": "n0", '"2"': "t2", '"0"': "t0", '"a"': "ta", '"B"': "tB", '""': "tq", "TRUE": "bT", "FALSE": "bF", "e": "em"}
OP_NAME = {"^": "pow", "*": "mul", "/": "div", "+": "add", "-": "sub", "&": "cat", "=": "eq", "<>": "ne",
           "<": "lt", ">": "gt", "<=": "le", ">=": "ge"}


def cases():
    out = []
    # Every pair of binary operators, both orders, bare and with each grouping.
    for a, b, c in (("2", "3", "4"), ("3", "2", "3")):
        for o1 in BINARY:
            for o2 in BINARY:
                n = f"{OP_NAME[o1]}_{OP_NAME[o2]}_{a}{b}{c}"
                out.append((f"pair_{n}", f"{a}{o1}{b}{o2}{c}"))
                out.append((f"left_{n}", f"({a}{o1}{b}){o2}{c}"))
                out.append((f"right_{n}", f"{a}{o1}({b}{o2}{c})"))
    # The sign and % beside each binary operator.
    for o in BINARY:
        n = OP_NAME[o]
        out += [(f"neg_left_{n}", f"-2{o}3"), (f"neg_right_{n}", f"2{o}-3"), (f"neg_both_{n}", f"-2{o}-3"),
                (f"neg_group_{n}", f"-(2{o}3)"), (f"plus_left_{n}", f"+2{o}3"), (f"plus_right_{n}", f"2{o}+3"),
                (f"pct_left_{n}", f"50%{o}3"), (f"pct_right_{n}", f"2{o}50%"), (f"pct_neg_{n}", f"-50%{o}3")]
    # Each binary operator on every pair of kinds of operand.
    for o in BINARY:
        for x in KINDS:
            for y in KINDS:
                out.append((f"kind_{OP_NAME[o]}_{KIND_NAME[x]}_{KIND_NAME[y]}", f"{x}{o}{y}"))
    # The sign and % on every kind.
    for x in KINDS:
        out += [(f"kind_neg_{KIND_NAME[x]}", f"-{x}"), (f"kind_pct_{KIND_NAME[x]}", f"{x}%"),
                (f"kind_negpct_{KIND_NAME[x]}", f"-{x}%")]
    # The item's edges, and more of the sign, %, ^ and &.
    out += [(f"edge_{i:02d}", f) for i, f in enumerate([
        "-2^2", "0-2^2", "2^-1^2", "-2^-2", "2*-3^2", "-3^2*2", "2^3^2", "(2^3)^2", "2^(3^2)",
        "--2", "-(-2)", "2--2", "2---2", "-+2", "+-2", "++2", "2+-+-2", "+-2^2", "-+2^2",
        "-e%", "-e", "e%", "e^0", "1/e", "e&e", "e=e", "e<e",
        "1&2+3", "1+2&3", "1&2*3", "2&3=23", '2&3="23"', "1&50%", "50%&1", "1&-2", "-1&2",
        '"a"<"B"', '"B"<"a"', '"a"="A"', '"10"<"9"', '"2"<"a"', '""<"a"', "TRUE>1", "TRUE>100", "FALSE>1E300",
        "FALSE<TRUE", "TRUE<0", '"z"<FALSE', '"a">100', '""=e', "e=0", "e=FALSE", "1/0", "1/0&1", "1/0=1",
        "0^0", "0^-1", "(-8)^(1/3)", "(-8)^3", "(-2)^0.5", "10^309", "1E308*10", "5%%", "-50%", "2^50%", "50%^2",
        "5%^2", "-10%^2", "TRUE+TRUE", "TRUE&TRUE", "-TRUE", "TRUE%", '"2"%', '"2"+"3"', '"2"&"3"+1',
        "1<2<3", "3>2>1", "1=1=1", "1=1=TRUE", "(1<2)+1", "1+(1<2)", "-(1<2)", "(1<2)&1",
        "2 + 3 * 4", "( 2 + 3 ) * 4", "2 ^ 3 ^ 2", "- 2 ^ 2", "1 & 2 = 12",
    ])]
    seen, unique = set(), []
    for cid, f in out:  # an edge already in a grid is not run twice
        if f not in seen:
            seen.add(f)
            unique.append((cid, f))
    return unique


# ── Forge ────────────────────────────────────────────────────────────────────
def forge_one(cid, formula, workdir):
    y = os.path.join(workdir, f"{cid}.yaml")
    with open(y, "w") as f:
        f.write('_forge_version: "5.4.0"\ns:\n  k: [1]\n  e: [null]\n')
        f.write(f"  x: {json.dumps('=IFERROR(' + formula + ', ' + chr(34) + '#ERR' + chr(34) + ')')}\n")
    out = subprocess.run([FORGE, "calculate", y, "--dry-run"], capture_output=True, text=True)
    for line in out.stdout.splitlines():
        m = re.match(r"\s+x = \[(.*)\]$", line)
        if m:
            return read_forge(m.group(1))
    msg = (out.stdout + out.stderr).strip().splitlines()
    return ("refused", next((l for l in msg if l.startswith("Error")), msg[-1] if msg else "no output"))


def forge_scalar(cid, formula, workdir):
    """The case as a scalar, =IFERROR(case, -999999). A scalar is a number, so
    a logical prints as 1 or 0. A case with the empty cell is not run so: a
    scalar with no value cannot be read (E-EMPTY-SCALAR-MESSAGE)."""
    y = os.path.join(workdir, f"{cid}_scalar.yaml")
    with open(y, "w") as f:
        f.write(f"_forge_version: \"5.4.0\"\nt:\n  x: {{formula: {json.dumps('=IFERROR(' + formula + ', -999999)')}}}\n")
    out = subprocess.run([FORGE, "calculate", y, "--dry-run"], capture_output=True, text=True)
    for line in out.stdout.splitlines():
        m = re.match(r"\s+t\.x = (.*)$", line)
        if m:
            v = float(m.group(1))
            return ERRV if v == -999999 else ("n", v)
    msg = (out.stdout + out.stderr).strip().splitlines()
    return ("refused", next((l for l in msg if l.startswith("Error")), msg[-1] if msg else "no output"))


def scalar_differs(cs, column):
    """Each case whose answer as a scalar is not its answer as a column, for
    the cases a scalar can hold (a number or a logical, no empty cell)."""
    run = [(cid, f) for cid, f in cs if column[cid][0] in ("n", "b", "x") and not re.search(r"\be\b", f)]
    d = os.path.join(WORK, "operators_forge")
    with cf.ThreadPoolExecutor(8) as pool:
        got = dict(zip((c[0] for c in run), pool.map(lambda c: forge_scalar(c[0], c[1], d), run)))
    out = []
    for cid, f in run:
        col = column[cid]
        want = ("n", float(col[1])) if col[0] == "b" else col
        if not same(got[cid], want):
            out.append((cid, f, show(col), show(got[cid]) if got[cid][0] != "refused" else got[cid][1]))
    return len(run), out


def read_forge(s):
    if s.startswith('"'):
        t = json.loads(s)
        return ERRV if t == "#ERR" else ("t", t)
    if s in ("TRUE", "FALSE"):
        return ("b", s == "TRUE")
    if s == "null":
        return ("e", None)
    return ("n", float(s))


def forge_all(cs):
    d = os.path.join(WORK, "operators_forge")
    shutil.rmtree(d, ignore_errors=True)
    os.makedirs(d)
    with cf.ThreadPoolExecutor(8) as pool:
        got = pool.map(lambda c: forge_one(c[0], c[1], d), cs)
        return dict(zip((c[0] for c in cs), got))


# ── LibreOffice ──────────────────────────────────────────────────────────────
def libreoffice(cs):
    wb = openpyxl.Workbook()
    t = wb.active
    t.title = "t"
    d = wb.create_sheet("d")
    d["B1"] = 1  # d!A1 stays empty: the empty cell e
    for r, (cid, formula) in enumerate(cs, 1):
        f = re.sub(r"\be\b", "d!$A$1", formula)
        t.cell(r, 1, cid)
        t.cell(r, 2).value = f'=IFERROR({f},"#ERR")'
        t.cell(r, 3).value = f"=IF(ISTEXT(B{r}),2,1)"  # TYPE of a formula cell is 8 in LibreOffice
    x = os.path.join(WORK, "operators_lo.xlsx")
    wb.save(x)
    out = os.path.join(WORK, "lo_operators")
    shutil.rmtree(out, ignore_errors=True)
    subprocess.run(["soffice", "--headless", "--convert-to",
                    "csv:Text - txt - csv (StarCalc):44,34,76,1,,0,false,true,false,false,false,-1",
                    "--outdir", out, x], capture_output=True)
    rows = list(csv.reader(open(os.path.join(out, "operators_lo-t.csv"), newline="")))
    got = {}
    for cid, v, typ in rows:
        if v == "#ERR":
            got[cid] = ERRV
        elif typ == "2":
            got[cid] = ("t", v)
        elif v in ("TRUE", "FALSE"):
            got[cid] = ("b", v == "TRUE")
        else:
            got[cid] = ("n", float(v.rstrip("%")) / (100 if v.endswith("%") else 1))
    return got


# ── Judging ──────────────────────────────────────────────────────────────────
def same(a, b):
    if a[0] != b[0]:
        return False
    if a[0] == "n":
        return abs(a[1] - b[1]) <= 1e-9 * max(1.0, abs(a[1]), abs(b[1]))
    if a[0] == "t":
        return a[1] == b[1]
    return a[1] == b[1]


def show(v):
    k, x = v
    return {"n": lambda: general(x), "t": lambda: json.dumps(x), "b": lambda: "TRUE" if x else "FALSE",
            "x": lambda: "#ERR", "e": lambda: "empty", "refused": lambda: "REFUSED"}[k]()


# Where Forge differs from Excel, the roadmap item that holds the difference,
# chosen by what the case does (its tags) and how Forge answers.
def held_by(tags, formula, f):
    if "unary-plus" in tags and f[0] == "refused":
        return "E-UNARY-PLUS"
    if "order-numeric-text" in tags and f[0] == "b":
        return "E-NUMERIC-TEXT-ORDERED-AS-A-NUMBER"
    if "order-text" in tags and (f[0] == "refused" or f == ERRV):
        return "F-TEXT-ORDER-AND-INDEX-ZERO"  # an error under IFERROR; refused as a scalar outside one
    if "order-logical-number" in tags and f[0] != "refused":
        return "E-LOGICAL-ABOVE-NUMBERS"
    return None


# Where LibreOffice is not Excel's judge: only when LibreOffice's own reading
# gives its answer, so the reason hides no other difference.
def libreoffice_differs(tags, formula, lv):
    want = excel(formula, reading="libreoffice")[0]
    if lv[0] == "b" and want[0] == "n":
        ok = (want[1] != 0) == lv[1]  # a number in a cell LibreOffice formats as logical: -TRUE prints TRUE
    else:
        ok = same(lv, want)
    if not ok:
        return None
    if "zero-to-zero" in tags:
        return "LibreOffice gives 0^0 as 1; Excel #NUM!"
    if "root-of-negative" in tags:
        return "LibreOffice gives an odd root of a negative number; Excel #NUM!"
    if "logical" in tags:
        return "LibreOffice has no logical type: TRUE is 1 (ADR-090's Limits)"
    return None


def explained(formula, fv):
    """Whether Forge's answer is the one the held items' readings give."""
    try:
        want = excel(formula, reading="forge")[0]
    except Refused:
        return fv[0] == "refused"
    return fv[0] != "refused" and same(fv, want)


def main():
    show_n = int(sys.argv[sys.argv.index("--show") + 1]) if "--show" in sys.argv else 30
    os.makedirs(WORK, exist_ok=True)
    cs = cases()
    ids = [c[0] for c in cs]
    assert len(set(ids)) == len(ids), "duplicate case ids"
    ref = {cid: excel(f) for cid, f in cs}
    f = forge_all(cs)
    n_scalar, scalar = scalar_differs(cs, f)
    lo = libreoffice(cs)
    held, new, lo_known, lo_new, agree = {}, [], {}, [], 0
    rows = []
    for cid, formula in cs:
        x, tags = ref[cid]
        fv, lv = f[cid], lo.get(cid, ("missing", None))
        fok, lok = same(fv, x), same(lv, x)
        agree += fok and lok
        row = {"id": cid, "formula": formula, "excel": show(x), "forge": show(fv) if fv[0] != "refused" else fv[1],
               "libreoffice": show(lv) if lv[0] != "missing" else "MISSING", "tags": sorted(tags)}
        if not fok:
            item = held_by(tags, formula, fv)
            if item and not explained(formula, fv):
                row["unexplained"] = f"{item}'s reading does not give Forge's answer: another cause"
                item = None
            row["forge_held_by"] = item or "NEW"
            if item:
                held.setdefault(item, []).append(row)
            else:
                new.append(row)
        if not lok:
            why = libreoffice_differs(tags, formula, lv) if lv[0] != "missing" else None
            row["libreoffice_why"] = why or "NEW"
            if why:
                lo_known.setdefault(why, []).append(row)
            else:
                lo_new.append(row)
        rows.append(row)
    json.dump(rows, open(os.path.join(WORK, "operators_result.json"), "w"), indent=1)

    def line(r):
        return f"  ={r['formula']:<22} Excel {r['excel']:<10} Forge {str(r['forge'])[:70]:<12} LibreOffice {r['libreoffice']}"
    print(f"== operators: {len(cs)} cases; {agree} agree with Excel's table in Forge and LibreOffice")
    print(f"== Forge differs from Excel in {sum(map(len, held.values())) + len(new)}: "
          f"{sum(map(len, held.values()))} held by an item, {len(new)} held by none")
    for item, rs in sorted(held.items()):
        print(f"-- {item}: {len(rs)}")
        for r in rs[:3]:
            print(line(r))
    if new:
        print(f"-- NEW, to file: {len(new)}")
        for r in new[:show_n]:
            print(line(r), " ", ",".join(r["tags"]), r.get("unexplained", ""))
    print(f"== LibreOffice differs from Excel in {sum(map(len, lo_known.values())) + len(lo_new)}: "
          f"{sum(map(len, lo_known.values()))} for a known reason, {len(lo_new)} to judge")
    for why, rs in sorted(lo_known.items()):
        print(f"-- {why}: {len(rs)}")
    for r in lo_new[:show_n]:
        print(line(r), " ", ",".join(r["tags"]))
    print(f"== As a scalar: {n_scalar} cases; {len(scalar)} answer otherwise than as a column")
    for cid, formula, col, sc in scalar[:show_n]:
        print(f"  ={formula:<22} column {col:<8} scalar {sc[:90]}")
    return len(new) + len(lo_new) + len(scalar)


if __name__ == "__main__":
    sys.exit(1 if main() else 0)
