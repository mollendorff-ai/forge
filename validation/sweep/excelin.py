"""Every function on the inputs no one thought to write (AU-EXCEL-INPUT-SWEEP).

    FORGE=../../target/release/forge python3 -I excelin.py
    FORGE=../../target/release/forge python3 -I excelin.py --only SUM ROUND   # replay some functions
    FORGE=../../target/release/forge python3 -I excelin.py --list            # the cases, not run

generate.py draws arguments at random from a catalogue; this sweep is
systematic. Each function forge functions --json lists, but those no
spreadsheet has or whose result forge export writes as a value (SPECS'
SKIPPED, with the script that judges them instead), has a base call whose
arguments are each valid, and the sweep replaces one argument at a time with
each input of its kind:

- a number: TRUE and FALSE typed, numeric text typed ("3"), text, "", and a
  reference to a cell that is empty, holds TRUE, or holds numeric text; 0, a
  negative and a fraction where the base is a whole number;
- a date: the date with a time of day (+ 0.75), the date as text, TRUE, an
  empty cell, a cell of a date column and of a date-and-time column;
- a range: a column with TRUE in a cell, with numeric text, with text, with
  an empty cell, with a formula's "", the same values as a row constant, as a
  column constant and as a 2-D constant, and one value typed (TRUE, "5", a
  number);
- a criterion, a text and a flag, each its own list;

and each optional argument is given and left out. Each case is calculated by
Forge and by LibreOffice 26.2 and Gnumeric (harness.py, through forge export,
the cached values stripped), and judged as generate.py judges (ADR-062): Forge
alone against both engines, or all three different, is a failure unless a
rule in known.py covers it.

The table e holds the columns the ranges are made from, five rows each; a
cell of a kind is INDEX of a column of that kind, which is how a model reads
one cell.

Where the engines are known to be no judge (LibreOffice has no logical type
and reads TRUE in a cell as 1; it refuses typed numeric text; Gnumeric leaves
typed logical values out), Excel's own rule for the aggregates judges: its
SUM, COUNT, AVERAGE, STDEV, NPV, SUMIF and CORREL pages leave a logical value,
numeric text or text in a range out, as an empty cell is, and count a logical
value or numeric text typed into the list of arguments as the number it is. So
such a case must give what its companion in the same run gives (the call with
that cell empty, or with 1, 0 or the number typed), wherever Forge and both
engines agree on the companion. The other splits are reported, not failed.

A release before 10.0.0-rc.49 cannot calculate a column of text and numbers:
the sweep leaves out the columns it refuses and the cases that read them, so
it runs on any release (on rc.45 and rc.46 it finds the wrong answers of
E-TYPED-LOGICAL-AND-TEXT-ARGS, E-RANGE-BOOLEANS-AND-TEXT and
E-INDEX-COLUMN-ARGUMENT, fixed since; on rc.50, E-ROW-AND-COLUMN-SHAPE's).
"""
import argparse, datetime, json, os, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import ERR, FORGE, run, run_text, same
import known

NUM, TXT = "num", "text"

# The table the ranges are read from: e.v is the plain column, and each other
# column is it with row 2 changed to one kind of value
TABLE = """e:
  k: [1, 2, 3, 4, 5]
  v: [4, 1, 9, 2, 7]
  ve: [4, null, 9, 2, 7]
  vb: "=IF(e.k = 2, TRUE, e.v)"
  vt: "=IF(e.k = 2, \\"5\\", e.v)"
  vx: "=IF(e.k = 2, \\"x\\", e.v)"
  vs: "=IF(e.k = 2, \\"\\", e.v)"
  s: [1, 2, 4, 7, 9]
  sb: "=IF(e.k = 2, TRUE, e.s)"
  w: [3, 5, 2, 8, 6]
  cf: [-100, 30, 40, 50, 20]
  d: [2024-01-15, 2024-03-15, 2024-06-30, 2024-09-01, 2025-01-15]
  dt: "=e.d + 0.75"
  t: ["apple", "Banana", "cherry", "apple", "date"]
  f: [TRUE, FALSE, TRUE, TRUE, FALSE]
"""

ROWVALS = "4,1,9,2,7"


def number_inputs(base):
    """What may stand where a number is taken, with a label each."""
    out = [("TRUE typed", "TRUE"), ("FALSE typed", "FALSE"), ("one", "1"), ("numeric text typed", f'"{base}"'),
           ("text typed", '"x"'), ('"" typed', '""'), ("empty cell", "INDEX(e.ve,2)"),
           ("TRUE in a cell", "INDEX(e.vb,2)"), ("numeric text in a cell", "INDEX(e.vt,2)"),
           ("zero", "0"), ("negative", f"-{base}" if not base.startswith("-") else base[1:])]
    try:
        if float(base).is_integer():
            out.append(("a fraction", f"{base}.7" if "." not in base else base))
    except ValueError:
        pass
    return out


def date_inputs(base):
    y, m, d = base
    b = f"DATE({y},{m},{d})"
    return [("with a time of day", f"{b}+0.75"), ("as text", f'"{y:04d}-{m:02d}-{d:02d}"'), ("TRUE typed", "TRUE"),
            ("empty cell", "INDEX(e.ve,2)"), ("a date cell", "INDEX(e.d,2)"), ("a date-and-time cell", "INDEX(e.dt,2)"),
            ("a day number", str(_serial(y, m, d))), ("negative", "-1")]


def _serial(y, m, d):
    import datetime as dt
    return (dt.date(y, m, d) - dt.date(1899, 12, 30)).days


def range_inputs(col):
    """What may stand where a range of numbers is taken."""
    return [("TRUE in a cell of the range", "e.vb"), ("numeric text in a cell of the range", "e.vt"),
            ("text in a cell of the range", "e.vx"), ("an empty cell in the range", "e.ve"),
            ('a formula\'s "" in the range', "e.vs"), ("a row constant", "{" + ROWVALS + "}"),
            ("a column constant", "{" + ROWVALS.replace(",", ";") + "}"), ("a 2-D constant", "{4,1;9,2}"),
            ("TRUE typed", "TRUE"), ("numeric text typed", '"5"'), ("one number typed", "4")]


def sorted_inputs(col):
    return [("a row constant", "{1,2,4,7,9}"), ("a column constant", "{1;2;4;7;9}"), ("TRUE in a cell of the range", "e.sb"),
            ("one number typed", "4")]


def text_inputs(base):
    return [("TRUE typed", "TRUE"), ("a number", "12.5"), ('""', '""'), ("empty cell", "INDEX(e.ve,2)"),
            ("TRUE in a cell", "INDEX(e.vb,2)"), ("a number in a cell", "INDEX(e.v,1)")]


def flag_inputs(base):
    return [("1", "1"), ("0", "0"), ("2", "2"), ('"TRUE" typed', '"TRUE"'), ('"x" typed', '"x"'),
            ("empty cell", "INDEX(e.ve,2)"), ("TRUE in a cell", "INDEX(e.vb,2)")]


def criterion_inputs(base):
    return [("a number", "4"), ("numeric text", '"4"'), ("TRUE", "TRUE"), ('""', '""'), ('"<>"', '"<>"'),
            ('"="', '"="'), ('"*"', '"*"'), ("a comparison with text", '">a"'), ("empty cell", "INDEX(e.ve,2)")]


# Each function: what it gives, and its arguments, each kind:base; ? marks one
# that may be left out. Kinds: n number, i a whole number (a count, a position,
# a type), d date (y-m-d), r range of numbers, rs sorted range, rd range of
# dates, rcf cash flows, rt range of text, t text, b a flag, c criterion,
# a any value, given as written (only perturbed as a number).
SPECS = {
    # aggregation and statistics: one range, and a typed value beside it
    **{f: (NUM, ["r:e.v", "?n:3"]) for f in [
        "SUM", "AVERAGE", "MIN", "MAX", "COUNT", "COUNTA", "PRODUCT", "MEDIAN", "VAR.S", "VARP", "STDEV.S", "STDEVP",
        "VAR", "VAR.P", "STDEV", "STDEV.P", "GEOMEAN"]},
    "MODE": (NUM, ["r:{4,1,9,1,7}", "?n:9"]), "MODE.SNGL": (NUM, ["r:{4,1,9,1,7}", "?n:9"]),
    "COUNTBLANK": (NUM, ["r:e.v"]),
    "SUMPRODUCT": (NUM, ["r:e.v", "?r:e.w"]),
    "LARGE": (NUM, ["r:e.v", "i:2"]), "SMALL": (NUM, ["r:e.v", "i:2"]),
    "RANK.EQ": (NUM, ["n:7", "r:e.v", "?b:0"]),
    "MAXIFS": (NUM, ["r:e.v", "r:e.w", "c:>3"]), "MINIFS": (NUM, ["r:e.v", "r:e.w", "c:>3"]),
    "SUMIF": (NUM, ["r:e.v", "c:>3", "?r:e.w"]), "AVERAGEIF": (NUM, ["r:e.v", "c:>3", "?r:e.w"]),
    "COUNTIF": (NUM, ["r:e.v", "c:>3"]),
    "SUMIFS": (NUM, ["r:e.v", "r:e.w", "c:>3"]), "AVERAGEIFS": (NUM, ["r:e.v", "r:e.w", "c:>3"]),
    "COUNTIFS": (NUM, ["r:e.v", "c:>3", "?r:e.w", "?c:<8"]),
    "SLOPE": (NUM, ["r:e.v", "r:e.w"]), "INTERCEPT": (NUM, ["r:e.v", "r:e.w"]), "RSQ": (NUM, ["r:e.v", "r:e.w"]),
    "CORREL": (NUM, ["r:e.v", "r:e.w"]), "COVARIANCE.P": (NUM, ["r:e.v", "r:e.w"]), "COVARIANCE.S": (NUM, ["r:e.v", "r:e.w"]),
    "FORECAST": (NUM, ["n:4", "r:e.v", "r:e.w"]), "FORECAST.LINEAR": (NUM, ["n:4", "r:e.v", "r:e.w"]),
    "PERCENTILE.INC": (NUM, ["r:e.v", "n:0.3"]), "PERCENTILE.EXC": (NUM, ["r:e.v", "n:0.3"]),
    "PERCENTILE": (NUM, ["r:e.v", "n:0.3"]),
    "QUARTILE.INC": (NUM, ["r:e.v", "i:1"]), "QUARTILE.EXC": (NUM, ["r:e.v", "i:1"]), "QUARTILE": (NUM, ["r:e.v", "i:1"]),
    "NORM.DIST": (NUM, ["n:1.5", "n:1", "n:2", "b:TRUE"]), "NORM.INV": (NUM, ["n:0.3", "n:1", "n:2"]),
    "NORM.S.DIST": (NUM, ["n:1.5", "b:TRUE"]), "NORM.S.INV": (NUM, ["n:0.3"]),
    # conditional and logical
    "IF": (NUM, ["b:TRUE", "n:3", "?n:5"]), "NOT": (NUM, ["b:FALSE"]),
    "AND": (NUM, ["b:TRUE", "?b:TRUE"]), "OR": (NUM, ["b:FALSE", "?b:FALSE"]), "XOR": (NUM, ["b:TRUE", "?b:FALSE"]),
    "IFERROR": (NUM, ["n:3", "n:5"]), "IFNA": (NUM, ["n:3", "n:5"]),
    "IFS": (NUM, ["b:FALSE", "n:3", "b:TRUE", "n:5"]), "SWITCH": (NUM, ["n:2", "n:1", "n:10", "n:2", "n:20", "?n:30"]),
    "CHOOSE": (NUM, ["i:2", "n:10", "n:20", "n:30"]),
    # dates
    "DATE": (NUM, ["i:2024", "i:3", "i:15"]), "YEAR": (NUM, ["d:2024-03-15"]), "MONTH": (NUM, ["d:2024-03-15"]),
    "DAY": (NUM, ["d:2024-03-15"]), "DATEDIF": (NUM, ["d:2024-01-15", "d:2025-03-20", 'a:"MD"']),
    "TIME": (NUM, ["i:10", "i:30", "i:15"]), "HOUR": (NUM, ["n:0.6"]), "MINUTE": (NUM, ["n:0.6"]), "SECOND": (NUM, ["n:0.6"]),
    "WEEKNUM": (NUM, ["d:2024-03-15", "?i:2"]), "ISOWEEKNUM": (NUM, ["d:2024-03-15"]), "WEEKDAY": (NUM, ["d:2024-03-15", "?i:2"]),
    "DAYS": (NUM, ["d:2024-12-25", "d:2024-03-15"]), "EDATE": (NUM, ["d:2024-01-31", "i:1"]), "EOMONTH": (NUM, ["d:2024-01-15", "i:1"]),
    "NETWORKDAYS": (NUM, ["d:2024-03-01", "d:2024-03-29", "?rd:e.d"]), "WORKDAY": (NUM, ["d:2024-03-01", "i:10", "?rd:e.d"]),
    "DAYS360": (NUM, ["d:2024-01-31", "d:2024-03-31", "?b:FALSE"]), "YEARFRAC": (NUM, ["d:2024-01-15", "d:2025-03-20", "?i:1"]),
    # financial
    "PMT": (NUM, ["n:0.05", "i:12", "n:1000", "?n:100", "?b:0"]), "PV": (NUM, ["n:0.05", "i:12", "n:-100", "?n:100", "?b:0"]),
    "FV": (NUM, ["n:0.05", "i:12", "n:-100", "?n:-1000", "?b:0"]), "NPER": (NUM, ["n:0.05", "n:-100", "n:1000", "?n:0", "?b:0"]),
    "RATE": (NUM, ["i:12", "n:-100", "n:1000", "?n:0", "?b:0", "?n:0.1"]),
    "NPV": (NUM, ["n:0.1", "r:e.cf", "?n:25"]), "IRR": (NUM, ["rcf:e.cf", "?n:0.1"]), "MIRR": (NUM, ["rcf:e.cf", "n:0.1", "n:0.12"]),
    "XNPV": (NUM, ["n:0.1", "rcf:e.cf", "rd:e.d"]), "XIRR": (NUM, ["rcf:e.cf", "rd:e.d", "?n:0.1"]),
    "DB": (NUM, ["n:10000", "n:1000", "i:5", "i:2", "?i:7"]), "DDB": (NUM, ["n:10000", "n:1000", "i:5", "i:2", "?n:1.5"]),
    "SLN": (NUM, ["n:10000", "n:1000", "i:5"]), "SYD": (NUM, ["n:10000", "n:1000", "i:5", "i:2"]),
    "IPMT": (NUM, ["n:0.05", "i:2", "i:12", "n:1000", "?n:0", "?b:0"]), "PPMT": (NUM, ["n:0.05", "i:2", "i:12", "n:1000", "?n:0", "?b:0"]),
    "RRI": (NUM, ["i:10", "n:100", "n:200"]),
    "CUMIPMT": (NUM, ["n:0.05", "i:12", "n:1000", "i:2", "i:5", "b:0"]), "CUMPRINC": (NUM, ["n:0.05", "i:12", "n:1000", "i:2", "i:5", "b:0"]),
    "VDB": (NUM, ["n:10000", "n:1000", "i:5", "i:1", "i:3", "?n:2", "?b:FALSE"]),
    "ACCRINT": (NUM, ["d:2024-01-15", "d:2024-07-15", "d:2024-05-01", "n:0.05", "n:1000", "i:2", "?i:0"]),
    "EFFECT": (NUM, ["n:0.06", "i:12"]), "NOMINAL": (NUM, ["n:0.06", "i:12"]),
    "PRICEDISC": (NUM, ["d:2024-02-15", "d:2024-08-15", "n:0.05", "n:100", "?i:0"]),
    "YIELDDISC": (NUM, ["d:2024-02-15", "d:2024-08-15", "n:97", "n:100", "?i:0"]),
    # information
    **{f: (NUM, ["a:3"]) for f in ["ISBLANK", "ISERROR", "ISNA", "ISNUMBER", "ISTEXT", "ISLOGICAL", "TYPE", "N"]},
    "ISEVEN": (NUM, ["n:4"]), "ISODD": (NUM, ["n:3"]),
    # lookup
    "INDEX": (NUM, ["r:e.v", "i:3", "?i:1"]), "MATCH": (NUM, ["n:4", "rs:e.s", "?i:0"]),
    "VLOOKUP": (NUM, ["n:4", "rs:e.s", "i:1", "?b:FALSE"]), "HLOOKUP": (NUM, ["n:4", "rs:{1,2,4,7,9}", "i:1", "?b:FALSE"]),
    "XMATCH": (NUM, ["n:4", "rs:e.s", "?i:0", "?i:1"]), "XLOOKUP": (NUM, ["n:4", "rs:e.s", "r:e.v", "?n:-1", "?i:0", "?i:1"]),
    "ROWS": (NUM, ["r:e.v"]), "COLUMNS": (NUM, ["r:e.v"]),
    "ADDRESS": (TXT, ["i:3", "i:2", "?i:1", "?b:TRUE"]),
    # math and trigonometry
    "ABS": (NUM, ["n:-2.5"]), "SQRT": (NUM, ["n:6.25"]), "ROUND": (NUM, ["n:2.345", "i:2"]),
    "ROUNDUP": (NUM, ["n:2.345", "i:2"]), "ROUNDDOWN": (NUM, ["n:2.345", "i:2"]), "FLOOR": (NUM, ["n:7.3", "n:2"]),
    "CEILING": (NUM, ["n:7.3", "n:2"]), "MOD": (NUM, ["n:7", "n:3"]), "POWER": (NUM, ["n:2", "n:3"]), "EXP": (NUM, ["n:1.5"]),
    "LN": (NUM, ["n:2.5"]), "LOG": (NUM, ["n:8", "?n:2"]), "MROUND": (NUM, ["n:7.3", "n:2"]), "LOG10": (NUM, ["n:250"]),
    "INT": (NUM, ["n:-2.5"]), "SIGN": (NUM, ["n:-2.5"]), "TRUNC": (NUM, ["n:-2.567", "?i:1"]),
    "DEGREES": (NUM, ["n:1.5"]), "RADIANS": (NUM, ["n:90"]),
    **{f: (NUM, ["n:0.5"]) for f in ["SIN", "COS", "TAN", "ASIN", "ACOS", "ATAN", "SINH", "COSH", "TANH"]},
    # text
    "CONCAT": (TXT, ['t:"ab"', "?n:12"]), "CONCATENATE": (TXT, ['t:"ab"', "?n:12"]),
    "LEFT": (TXT, ['t:"apple"', "?i:2"]), "RIGHT": (TXT, ['t:"apple"', "?i:2"]), "MID": (TXT, ['t:"apple"', "i:2", "i:3"]),
    "LEN": (NUM, ['t:"apple"']), "UPPER": (TXT, ['t:"apple"']), "LOWER": (TXT, ['t:"APPLE"']), "TRIM": (TXT, ['t:" a  b "']),
    "REPT": (TXT, ['t:"ab"', "i:2"]), "TEXTJOIN": (TXT, ['t:","', "b:TRUE", "rt:e.t"]),
    "TEXT": (TXT, ["n:1234.5", 'a:"0.00"']), "VALUE": (NUM, ['t:"12.5"']),
    "FIND": (NUM, ['t:"p"', 't:"apple"', "?i:1"]), "SEARCH": (NUM, ['t:"P"', 't:"apple"', "?i:1"]),
    "REPLACE": (TXT, ['t:"apple"', "i:2", "i:2", 't:"XY"']), "SUBSTITUTE": (TXT, ['t:"apple"', 't:"p"', 't:"b"', "?i:1"]),
}

# Functions this sweep leaves to another script, or to no spreadsheet
SKIPPED = {
    "LET": "native.py (LibreOffice 26.2 has LET, the arguments are names)", "LAMBDA": "native.py",
    "SCENARIO": "native.py (Forge's own)", "AVG": "an alias of AVERAGE", "POW": "an alias of POWER",
    "COUNTUNIQUE": "Forge's own", "PREV": "native.py", "VARIANCE": "native.py", "VARIANCE_PCT": "native.py",
    "VARIANCE_STATUS": "native.py, rc50.py", "BREAKEVEN_UNITS": "native.py", "BREAKEVEN_REVENUE": "native.py",
    "UNIQUE": "arrayf.py (forge export writes it as a value)", "FILTER": "arrayf.py", "SORT": "arrayf.py",
    "SEQUENCE": "arrayf.py", "RANDARRAY": "random", "TODAY": "changes daily", "NOW": "changes",
    "OFFSET": "refs.py (export writes a value)", "INDIRECT": "refs.py", "ROW": "refs.py", "COLUMN": "refs.py",
    "ISREF": "rc50.py", "ISFORMULA": "rc50.py", "NA": "no argument", "TRUE": "no argument", "FALSE": "no argument",
    "PI": "no argument", "E": "no argument",
    **{f"MC.{d}": "simulate.py" for d in ("Normal", "Triangular", "Uniform", "PERT", "Lognormal", "Exponential", "Discrete")},
}

# Who judges (generate.py's JUDGES): LibreOffice alone where Gnumeric cannot
JUDGES = {"DATEDIF": "Gnumeric 1.12 cannot read DATEDIF from an xlsx file", "XMATCH": "Gnumeric 1.12 has no XMATCH",
          "XLOOKUP": "Gnumeric 1.12 has no XLOOKUP", "FORECAST.LINEAR": "Gnumeric 1.12 has no FORECAST.LINEAR",
          "CONCAT": "Gnumeric 1.12 has no CONCAT", "TEXTJOIN": "Gnumeric 1.12 has no TEXTJOIN",
          "IFS": "Gnumeric 1.12 has no IFS", "SWITCH": "Gnumeric 1.12 has no SWITCH",
          "MAXIFS": "Gnumeric 1.12 has no MAXIFS", "MINIFS": "Gnumeric 1.12 has no MINIFS"}


def inputs(kind, base):
    if kind in ("n", "i"):
        return number_inputs(base)
    if kind == "d":
        return date_inputs(tuple(int(x) for x in base.split("-")))
    if kind == "r":
        return range_inputs(base)
    if kind in ("rcf", "rd", "rt"):
        return [x for x in range_inputs(base) if x[0] in ("TRUE in a cell of the range", "an empty cell in the range",
                                                           "a row constant", "a column constant", "one number typed")] \
            if kind != "rd" else [("an empty cell in the range", "e.ve"), ("TRUE typed", "TRUE")]
    if kind == "rs":
        return sorted_inputs(base)
    if kind == "t":
        return text_inputs(base)
    if kind == "b":
        return flag_inputs(base)
    if kind == "c":
        return criterion_inputs(base)
    if kind == "a":
        return [("TRUE typed", "TRUE"), ("numeric text typed", '"3"'), ("text typed", '"x"'), ('"" typed', '""'),
                ("empty cell", "INDEX(e.ve,2)"), ("TRUE in a cell", "INDEX(e.vb,2)"),
                ("numeric text in a cell", "INDEX(e.vt,2)"), ("an error", "1/0"), ("a date", "DATE(2024,3,15)")]
    raise ValueError(kind)


def written(kind, base):
    if kind == "d":
        y, m, d = (int(x) for x in base.split("-"))
        return f"DATE({y},{m},{d})"
    if kind == "c":
        return f'"{base}"'
    return base


def cases(only=None):
    out = []
    for fn in sorted(SPECS):
        if only and fn not in only:
            continue
        kind, spec = SPECS[fn]
        args = []
        for a in spec:
            opt = a.startswith("?")
            k, base = a.lstrip("?").split(":", 1)
            args.append((opt, k, base))
        base_args = [written(k, b) for _, k, b in args]
        variants = [("the base call", base_args)]
        # each optional argument left out, from the last
        n_req = max((i + 1 for i, (o, _, _) in enumerate(args) if not o), default=0)
        for cut in range(len(args) - 1, n_req - 1, -1):
            variants.append((f"arguments {cut + 1} on left out", base_args[:cut]))
        for i, (_, k, b) in enumerate(args):
            for label, value in inputs(k, b):
                vs = list(base_args)
                vs[i] = value
                variants.append((f"argument {i + 1}: {label}", vs))
        for n, (label, vs) in enumerate(variants):
            formula = f"{fn}({','.join(vs)})"
            cid = f"{fn.replace('.', '_').lower()}_{n}"
            case = {"id": cid, "fn": fn, "name": fn, "label": label, "args": vs, "kind": kind, "formula": "=" + formula}
            if kind == TXT and any("e." in v for v in vs):
                case.update(kind=NUM, formula=f"=LEN({formula})")
            out.append(case)
    return out


def table_for(forge):
    """The table, less the columns this Forge cannot calculate (a release
    before 10.0.0-rc.49 has no column of text and numbers), and their names."""
    import re
    table, dropped = TABLE, []
    for _ in range(10):
        with tempfile.TemporaryDirectory() as d:
            y = os.path.join(d, "m.yaml")
            with open(y, "w") as f:
                f.write('_forge_version: "5.4.0"\n' + table)
            r = subprocess.run([forge, "calculate", y, "--dry-run"], capture_output=True, text=True)
        bad = sorted(set(re.findall(r"\be\.(\w+) row \d+:", r.stdout + r.stderr)))
        if r.returncode == 0 or not bad:
            return table, dropped
        dropped += bad
        table = "\n".join(l for l in table.splitlines() if not any(l.startswith(f"  {b}:") for b in bad)) + "\n"
    return table, dropped


def screen(cs):
    """Each case alone through Forge: one Forge refuses would stop the whole
    model. A case that gives text moves to the text runner; one refused is
    kept with Forge's message, as Forge's answer."""
    def one(c):
        with tempfile.TemporaryDirectory() as d:
            y = os.path.join(d, "m.yaml")
            body = c["formula"].lstrip("=")
            with open(y, "w") as f:
                if c["kind"] == NUM:
                    f.write('_forge_version: "5.4.0"\nt:\n  x: {formula: ' + json.dumps("=IFERROR(" + body + ", -999999)") + "}\n" + TABLE)
                else:
                    f.write('_forge_version: "5.4.0"\ns:\n  k: [1]\n  x: ' + json.dumps("=IFERROR(" + body + ', "#ERR")') + "\n" + TABLE)
            r = subprocess.run([FORGE, "calculate", y, "--dry-run"], capture_output=True, text=True)
            if r.returncode == 0:
                return None
            out = r.stdout + r.stderr
            for line in out.splitlines():
                if " x: " in line or "s.x" in line or "t.x" in line:
                    return line.split(": ", 1)[-1].split(" (formula:")[0].strip()
            return out.strip().splitlines()[-1][:200]
    with ThreadPoolExecutor(8) as ex:
        msgs = list(ex.map(one, cs))
    for c, m in zip(cs, msgs):
        if m is None:
            continue
        if "result is not a number" in m and c["kind"] == NUM:
            c["kind"] = TXT
            if any("e." in v for v in c["args"]):
                c["formula"] = "=LEN(" + c["formula"].lstrip("=") + ")"
                c["kind"] = NUM
            continue
        c["refused"] = m


def engines_only(name, part, work, kind):
    """The engines' answers to cases Forge refuses: the workbook is written by
    openpyxl, as arrayf.py does, since forge export cannot write them."""
    import csv, shutil, openpyxl
    os.makedirs(work, exist_ok=True)
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = "e"
    # table e as forge export lays it out: a header row, then the rows
    days = [datetime.date.fromisoformat(x) for x in "2024-01-15 2024-03-15 2024-06-30 2024-09-01 2025-01-15".split()]
    cols = {"k": [1, 2, 3, 4, 5], "v": [4, 1, 9, 2, 7], "ve": [4, None, 9, 2, 7], "vb": [4, True, 9, 2, 7],
            "vt": [4, "5", 9, 2, 7], "vx": [4, "x", 9, 2, 7], "vs": [4, "", 9, 2, 7], "s": [1, 2, 4, 7, 9],
            "sb": [1, True, 4, 7, 9], "w": [3, 5, 2, 8, 6], "cf": [-100, 30, 40, 50, 20], "d": days}
    letters = {}
    for j, (cname, vals) in enumerate(cols.items()):
        col = openpyxl.utils.get_column_letter(j + 1)
        letters[cname] = col
        ws[f"{col}1"] = cname
        for i, v in enumerate(vals):
            if v is not None:
                ws[f"{col}{i + 2}"] = v
    t = wb.create_sheet("t")
    import re
    for i, c in enumerate(part):
        f = re.sub(r"\be\.(\w+)", lambda m: f"e!${letters[m.group(1)]}$2:${letters[m.group(1)]}$6", c["formula"].lstrip("="))
        t[f"A{i + 1}"] = c["id"]
        t[f"B{i + 1}"] = "=IFERROR(" + f + (", -999999)" if kind == NUM else ', "#ERR")')
    x = os.path.join(work, f"{name}.xlsx")
    wb.save(x)
    lo_dir = os.path.join(work, "lo_" + name); shutil.rmtree(lo_dir, ignore_errors=True)
    subprocess.run(["soffice", "--headless", "--convert-to",
                    "csv:Text - txt - csv (StarCalc):44,34,76,1,,0,false,true,false,false,false,-1",
                    "--outdir", lo_dir, x], capture_output=True)
    gn_dir = os.path.join(work, "gn_" + name); shutil.rmtree(gn_dir, ignore_errors=True); os.makedirs(gn_dir)
    subprocess.run(["ssconvert", "-S", "--recalc", x, os.path.join(gn_dir, "%s.csv")], capture_output=True)
    from harness import to_num
    def read(p):
        return {r[0]: (to_num(r[1]) if len(r) > 1 else None) for r in csv.reader(open(p)) if r}
    lo = read(os.path.join(lo_dir, f"{name}-t.csv"))
    gn_file = [f for f in os.listdir(gn_dir) if f.endswith(".csv")]
    gn = {}
    for f in gn_file:
        rows = read(os.path.join(gn_dir, f))
        if any(c["id"] in rows for c in part):
            gn = rows
    return [(c["id"], None, lo.get(c["id"]), gn.get(c["id"])) for c in part]


# An input Excel itself reads as a number, for known.py's rules: TRUE as 1, an
# empty cell as 0, typed numeric text as its number, a date's time of day,
# text or day number as the day
AS_NUMBER = {"TRUE": "1", "FALSE": "0", "INDEX(e.ve,2)": "0", "INDEX(e.vb,2)": "1", "INDEX(e.vt,2)": "5"}


def normalised(c):
    import re
    out, dates = [], []
    spec = SPECS[c["fn"]][1]
    for i, a in enumerate(c["args"]):
        k = spec[i].lstrip("?").split(":", 1)[0] if i < len(spec) else "n"
        v = AS_NUMBER.get(a, a)
        m = re.fullmatch(r'"(-?[\d.]+)"', v)
        if m and k in ("n", "i", "b"):
            v = m.group(1)
        if k == "i" and re.fullmatch(r"-?\d+\.\d+", v):
            v = str(int(float(v)))  # Excel truncates a whole-number argument
        if k == "d":
            m = re.fullmatch(r"(DATE\(\d+,\d+,\d+\))\+0\.75", a) or re.fullmatch(r'"(\d{4})-(\d{2})-(\d{2})"', a)
            if m and len(m.groups()) == 1:
                v = m.group(1)
            elif m:
                v = "DATE(%d,%d,%d)" % tuple(int(x) for x in m.groups())
            from known import ymd, num
            d = ymd(v)
            n = num(v)
            if d is not None:
                dates.append(_serial(int(d[0]), int(d[1]), int(d[2])))
            elif n is not None:
                dates.append(n)
                if n >= 61:
                    import datetime as dt
                    x = dt.date(1899, 12, 30) + dt.timedelta(days=int(n))
                    v = f"DATE({x.year},{x.month},{x.day})"
        if k == "rd" and a == "TRUE":
            dates.append(1)
        out.append(v)
    return out, dates


# Excel's rule for the aggregates (its SUM, COUNT, AVERAGE, STDEV, NPV,
# SUMIF and CORREL pages): a logical value, numeric text or text in a range is
# left out, as an empty cell is; a logical value or numeric text typed into the
# list of arguments is counted, as the number it is. So each such case must
# give what its companion gives: the same call with the cell empty, or with
# the number typed. Each companion is a case of the same run, and judges only
# where Forge, LibreOffice and Gnumeric agree on it.
AGGREGATES = {"SUM", "AVERAGE", "MIN", "MAX", "COUNT", "PRODUCT", "MEDIAN", "VAR.S", "VARP", "STDEV.S", "STDEVP", "VAR",
              "VAR.P", "STDEV", "STDEV.P", "GEOMEAN", "LARGE", "SMALL", "PERCENTILE.INC", "PERCENTILE.EXC", "PERCENTILE",
              "QUARTILE.INC", "QUARTILE.EXC", "QUARTILE", "SUMIF", "AVERAGEIF", "SUMIFS", "AVERAGEIFS", "MAXIFS", "MINIFS",
              "NPV", "SUMPRODUCT", "CORREL", "SLOPE", "INTERCEPT", "RSQ", "FORECAST", "FORECAST.LINEAR", "COVARIANCE.P",
              "COVARIANCE.S", "IRR", "MIRR"}
IN_RANGE = {"TRUE in a cell of the range": "an empty cell in the range", "numeric text in a cell of the range": "an empty cell in the range",
            "text in a cell of the range": "an empty cell in the range"}
TYPED = {"TRUE typed": "one", "FALSE typed": "zero", "numeric text typed": None}


def companions(cs):
    """For each aggregate case under Excel's rule, the id of the case it must equal."""
    by = {(c["fn"], c["label"]): c for c in cs}
    out = {}
    for c in cs:
        if c["fn"] not in AGGREGATES or ": " not in c["label"]:
            continue
        pos, what = c["label"].split(": ", 1)
        spec = SPECS[c["fn"]][1]
        i = int(pos.split()[1]) - 1
        kind = spec[i].lstrip("?").split(":", 1)[0]
        if what in IN_RANGE and kind in ("r", "rcf"):
            twin = by.get((c["fn"], f"{pos}: {IN_RANGE[what]}"))
        elif what in TYPED and kind == "n" and i > 0 and spec[0].lstrip("?").startswith(("r:", "rcf:")) or (
                what in TYPED and c["fn"] == "NPV" and i == 2):
            twin = by.get((c["fn"], f"{pos}: {TYPED[what]}")) if TYPED[what] else by.get((c["fn"], "the base call"))
        else:
            twin = None
        if twin is not None:
            out[c["id"]] = twin["id"]
    return out


def verdict(c):
    f, lo, gn = c["forge"], c["lo"], c["gn"]
    if c["fn"] in JUDGES:
        return "agreed" if same(f, lo) else "forge-alone"
    if same(f, lo) and same(f, gn):
        return "agreed"
    if same(lo, gn):
        return "forge-alone"
    if same(f, lo) or same(f, gn):
        return "judges-split"
    return "all-different"


def show(v):
    return "an error" if v == ERR or v == "#ERR" else repr(v)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--only", nargs="*")
    p.add_argument("--work", default="work")
    p.add_argument("--list", action="store_true")
    p.add_argument("--fail", action="store_true", help="exit 1 when a case fails")
    a = p.parse_args()
    cs = cases(set(a.only) if a.only else None)
    if a.list:
        for c in cs:
            print(c["id"], c["formula"], " #", c["label"])
        return
    global TABLE
    TABLE, dropped = table_for(FORGE)
    if dropped:
        cs = [c for c in cs if not any(f"e.{b}" in v for b in dropped for v in c["args"])]
        print(f"this Forge cannot calculate column{'s' if len(dropped) > 1 else ''} {', '.join('e.' + b for b in dropped)}: "
              f"the cases that read {'them' if len(dropped) > 1 else 'it'} are left out")
    screen(cs)
    for c in cs:
        if "refused" in c:
            c["forge"] = ERR if c["kind"] == NUM else "#ERR"
    for kind, runner, suffix in ((NUM, run, ""), (TXT, run_text, "t")):
        part = [c for c in cs if c["kind"] == kind]
        if not part:
            continue
        # A case Forge refuses goes to the engines alone: Forge reads a stand-in
        # (0) and its own answer is the refusal
        values = {n: (f, lo, gn) for n, f, lo, gn in runner(
            f"excelin{suffix}", [(c["id"], c["formula"]) for c in part if "refused" not in c], a.work, TABLE)}
        refused = [c for c in part if "refused" in c]
        if refused:
            values.update({n: (f, lo, gn) for n, f, lo, gn in engines_only(f"excelin{suffix}r", refused, a.work, kind)})
        for c in part:
            f, c["lo"], c["gn"] = values[c["id"]]
            if "refused" not in c:
                c["forge"] = f
    counts = {"agreed": 0, "forge-alone": 0, "judges-split": 0, "all-different": 0, "against Excel's rule": 0}
    failures, explained = [], {r.id: 0 for r in known.RULES}
    twins = companions(cs)
    by_id = {c["id"]: c for c in cs}
    for c in cs:
        v = c["verdict"] = verdict(c)
        t = by_id.get(twins.get(c["id"]))
        if t is not None and "refused" not in c and same(t["forge"], t["lo"]) and same(t["forge"], t["gn"]):
            c["rule_value"] = t["forge"]
            if same(c["forge"], t["forge"]):
                v = c["verdict"] = "agreed"
            else:
                v = c["verdict"] = "against Excel's rule"
        counts[v] += 1
        if v in ("forge-alone", "all-different", "against Excel's rule"):
            nargs, dates = normalised(c)
            # each rule on the arguments as written, then as Excel reads them
            rule = (known.explain({**c, "raw": c["args"], "date_args": dates})
                    or known.explain({**c, "args": nargs, "raw": c["args"], "date_args": dates}))
            if rule:
                explained[rule.id] += 1
                c["known"] = rule.id
            else:
                failures.append(c)
    bad = counts["forge-alone"] + counts["all-different"] + counts["against Excel's rule"]
    print(f"{len(cs)} cases over {len(SPECS)} functions: {counts['agreed']} agreed, {counts['judges-split']} with the engines split "
          f"(reported, not failed), {bad - len(failures)} covered by known.py, {len(failures)} failed "
          f"({counts['against Excel' + chr(39) + 's rule']} judged by Excel's rule for the aggregates)")
    for rule in known.RULES:
        if explained[rule.id]:
            print(f"  known {rule.id}: {explained[rule.id]}")
    unused = [r for r in sorted(known.EXCELIN) if not explained[r]]
    if unused and not a.only:
        print(f"  known differences of this sweep that matched nothing this run: {', '.join(unused)}")
    for c in failures:
        judges = "LibreOffice" if c["fn"] in JUDGES else "LibreOffice, Gnumeric"
        fg = f"refused ({c['refused'][:60]})" if "refused" in c else show(c["forge"])
        rule = f"; by Excel's rule {show(c['rule_value'])}" if "rule_value" in c else ""
        print(f"FAIL {c['fn']} [{c['label']}] {c['formula']}  Forge {fg}; {judges}: {show(c['lo'])}"
              + ("" if c["fn"] in JUDGES else f", {show(c['gn'])}") + rule + f"  [{c['verdict']}]")
    json.dump(cs, open(os.path.join(a.work, "excelin_cases.json"), "w"), indent=1, default=str)
    for f in os.listdir(a.work):
        if f.startswith("excelin") and f.endswith(".xlsx"):
            os.remove(os.path.join(a.work, f))
    if a.fail and failures:
        sys.exit(1)


if __name__ == "__main__":
    main()
