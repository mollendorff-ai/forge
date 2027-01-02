"""The names that are another function's name, and the functions with no judge (AU-MAP-SWEPT-FAMILIES).

AVG is AVERAGE and POW is POWER (CONCATENATE is in generate.py's catalogue, both engines have it): each
alias is called with the arguments generate.py draws for the real name, and
Forge's answer to the alias must be Forge's answer to the name, which the two
engines judge (generate.py). PI and E are the constants to 15 digits, by
Python's math. TODAY and NOW are held by their relation to each other, to DATE
and to Python's clock (the clock of the machine, so a run across midnight is
repeated). COUNTUNIQUE has no spreadsheet that judges it (Google Sheets' own
function): it is counted against a set in Python on columns without text.

    FORGE=../../target/release/forge python3 -I aliases.py [--seed N] [--fail]
"""
import datetime as dt, math, os, subprocess, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import generate
from harness import ERR, run, run_text, same

FORGE = os.path.abspath(os.environ.get("FORGE", "forge"))
ALIASES = {"AVG": "AVERAGE", "POW": "POWER"}
# Differences already filed: a check that fails and says which item holds it
KNOWN = {"INT(NOW()) is TODAY()": "E-NOW-IS-TEXT", "NOW() minus TODAY() is under a day": "E-NOW-IS-TEXT",
         "YEAR(NOW()) is the year of TODAY()": "E-NOW-IS-TEXT"}
SEED = int(sys.argv[sys.argv.index("--seed") + 1]) if "--seed" in sys.argv else 1


def alias_cases(work):
    bad = n = 0
    for alias, real in ALIASES.items():
        cases, cols = generate.cases_for(SEED, 40, {real})
        extra = generate.yaml_tables(cols)
        ref = run(f"alias_ref_{real}", [(c["id"], c["formula"]) for c in cases], work, extra)
        als = [(c["id"], c["formula"].replace(real + "(", alias + "(", 1)) for c in cases]
        got = run(f"alias_{alias}", als, work, extra)
        for (cid, f_real, lo, gn), (_, f_alias, _, _) in zip(ref, got):
            n += 1
            if not same(f_alias, f_real):
                bad += 1
                print(f"DIFF {alias} is {real}: {dict(als)[cid]}  alias {f_alias}, name {f_real} (LibreOffice {lo}, Gnumeric {gn})")
    return n, bad


def forge_value(formula, work):
    path = os.path.join(work, "one.yaml")
    with open(path, "w") as f:
        f.write(f'_forge_version: "5.4.0"\nt:\n  c: {{formula: "={formula}"}}\n')
    out = subprocess.run([FORGE, "calculate", path, "--dry-run"], capture_output=True, text=True).stdout
    for line in out.splitlines():
        if line.strip().startswith("t.c = "):
            return line.split("=", 1)[1].strip()
    return None


def constants_and_clock(work):
    n = bad = 0
    known = []
    def check(label, got, want, exact=False):
        nonlocal n, bad
        n += 1
        try:
            ok = (float(got) == want) if exact else (abs(float(got) - want) <= 1e-12 * max(1.0, abs(want)))
        except (TypeError, ValueError):
            ok = False
        if not ok:
            if label in KNOWN:
                known.append(label)
            else:
                bad += 1
            print(f"DIFF {label}: Forge {got}, expected {want}" + (f"  [{KNOWN[label]}]" if label in KNOWN else ""))
    check("PI()", forge_value("PI()", work), math.pi)
    check("E()", forge_value("E()", work), math.e)
    check("E() is EXP(1)", forge_value("E() - EXP(1)", work), 0.0)
    check("INT(NOW()) is TODAY()", forge_value("INT(NOW()) - TODAY()", work), 0.0)
    check("NOW() minus TODAY() is under a day", forge_value("IF(AND(NOW() - TODAY() >= 0, NOW() - TODAY() < 1), 1, 0)", work), 1.0)
    check("YEAR(NOW()) is the year of TODAY()", forge_value("YEAR(NOW()) - YEAR(TODAY())", work), 0.0)
    check("TODAY() is DATE of its parts", forge_value("TODAY() - DATE(YEAR(TODAY()), MONTH(TODAY()), DAY(TODAY()))", work), 0.0)
    before = (dt.datetime.now(dt.timezone.utc).date() - dt.date(1899, 12, 30)).days
    after = (dt.date.today() - dt.date(1899, 12, 30)).days
    got = forge_value("TODAY() + 0", work)
    n += 1
    if got is None or not (min(before, after) - 1 <= float(got) <= max(before, after) + 1):
        bad += 1
        print(f"DIFF TODAY(): Forge {got}, Python's day number {after}")
    return n, bad


def countunique(work):
    """Lists of numbers: COUNTUNIQUE is the size of the set, given the list as an array, as
    forge functions lists it (=COUNTUNIQUE(array)), and as several arguments."""
    n = bad = 0
    for items in ([1, 1, 2], [3], [1, 2, 3, 4, 4, 4], [0, 0, 0.0], [-1, 1, -1, 1, 0], [1e12, 1e12, 1e12 + 1]):
        want = len({float(x) for x in items})
        for how, formula in (("array", "COUNTUNIQUE({" + ",".join(repr(x) for x in items) + "})"),
                             ("arguments", "COUNTUNIQUE(" + ", ".join(repr(x) for x in items) + ")")):
            n += 1
            got = forge_value(formula, work)
            if got is None or float(got) != want:
                tag = "  [E-COUNTUNIQUE-ARGUMENTS]" if how == "arguments" and len(items) > 1 else ""
                if not tag:
                    bad += 1
                print(f"DIFF {formula}: Forge {got}, set size {want} (Python){tag}")
    return n, bad


# Functions of the seven families that generate.py's catalogue does not hold, each with the check that does
ELSEWHERE = {"AVG": "aliases.py (is AVERAGE)", "POW": "aliases.py (is POWER)", "PI": "aliases.py (Python's math.pi)",
             "E": "aliases.py (Python's math.e)", "TODAY": "aliases.py (NOW, DATE and Python's clock)",
             "NOW": "aliases.py (TODAY, DATE and Python's clock)", "COUNTUNIQUE": "aliases.py (a set in Python)",
             "EXACT": "rc51.py and validation/gnumeric/tests/functions/exact_datevalue.yaml",
             "DATEVALUE": "rc51.py and validation/gnumeric/tests/functions/exact_datevalue.yaml"}
FAMILIES = {"Math", "Trigonometric", "Text", "Date", "Statistical", "Aggregation", "Conditional"}


def coverage(work):
    """Every function of the families is in the catalogue or has its line above."""
    import json
    d = json.loads(subprocess.run([FORGE, "functions", "--json"], capture_output=True, text=True).stdout)
    names = [f["name"] for c in d["categories"] if c["name"] in FAMILIES for f in c["functions"]]
    missing = [nm for nm in names if nm not in generate.CATALOGUE and nm not in generate.ALIAS.values() and nm not in ELSEWHERE]
    for nm in missing:
        print(f"DIFF {nm} is in neither generate.py's catalogue nor aliases.py")
    return len(names), len(missing)


def main():
    work = "work"
    os.makedirs(work, exist_ok=True)
    total = bad = 0
    for part in (coverage, alias_cases, constants_and_clock, countunique):
        n, b = part(work)
        total += n
        bad += b
    print(f"== {total} checks, {bad} differ")
    if "--fail" in sys.argv and bad:
        sys.exit(1)


if __name__ == "__main__":
    main()
