"""Row formulas whose rows give different kinds of value: a number in some
rows, text, a logical value, a date, an error or a one-value array in others
(roadmap E-MIXED-FORMULA-COLUMN, fixed in 10.0.0-rc.49; audited by
AU-SINCE-LAST-RELEASE).

    FORGE=../../target/release/forge python3 -I mixedcol.py

Each figure is Excel's, written before reading the code, from Excel's rules
for a cell that holds a formula: each cell keeps the kind of value its
formula gave; a formula that returns an empty cell gives 0; SUM, AVERAGE,
MAX, MIN and COUNT of a reference leave text and logical values out;
COUNTA counts every cell that holds a formula, "" included; COUNTBLANK and
COUNTIF(range, "") count a "" as blank; SUMPRODUCT reads what is not a
number as 0; MATCH compares a number with numbers and text with text.

Three judges: the figure written here; a workbook written by openpyxl in
Excel's own layout (one formula a cell) and recalculated by LibreOffice 26
and Gnumeric; and forge export's workbook of the same model, recalculated
by both (harness.run), which judges what Forge writes. LibreOffice has no
logical type, so a TRUE in a range is 1 there.
"""
import csv, datetime as dt, json, os, shutil, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import ERR, FORGE, run, same, to_num
import openpyxl

N = [4, None, 1, 2]
SERIAL_2026_01_01 = float((dt.date(2026, 1, 1) - dt.date(1899, 12, 30)).days)  # 46023

# Each formula column: Forge's row formula, and the same in an Excel cell of
# row r, where {n} is column A's cell and {c} another column's.
COLUMNS = {
    "big": ('=IF(n > 3, "big", n)', '=IF({n}>3,"big",{n})'),              # big, 0, 1, 2
    "blank": ('=IF(n > 3, "", n)', '=IF({n}>3,"",{n})'),                  # "", 0, 1, 2
    "truth": ("=IF(n > 3, TRUE, n)", "=IF({n}>3,TRUE,{n})"),              # TRUE, 0, 1, 2
    "later": ('=IF(n < 3, "small", n)', '=IF({n}<3,"small",{n})'),        # 4, small, small, small
    "falsy": ("=IF(n > 3, n, FALSE)", "=IF({n}>3,{n},FALSE)"),            # 4, FALSE, FALSE, FALSE
    "alltext": ('=n & ""', '={n}&""'),                                    # "4", "", "1", "2"
    "numtext": ('=IF(n > 3, "5", n)', '=IF({n}>3,"5",{n})'),              # "5", 0, 1, 2 ("5" is text)
    "dated": ("=IF(n > 3, DATE(2026, 1, 1), n)", "=IF({n}>3,DATE(2026,1,1),{n})"),  # 46023, 0, 1, 2
    "arrtext": ('=IF(n > 3, {"x"}, n)', '=IF({n}>3,{{"x"}},{n})'),        # x, 0, 1, 2
    "arrtrue": ("=IF(n > 3, {TRUE}, n)", "=IF({n}>3,{{TRUE}},{n})"),      # TRUE, 0, 1, 2
    "chain": ("=IF(ISNUMBER(big), big * 2, big)", "=IF(ISNUMBER({big}),{big}*2,{big})"),  # big, 0, 2, 4
    "errs": ("=IF(n > 3, NA(), n)", "=IF({n}>3,NA(),{n})"),               # #N/A, 0, 1, 2
}

def b(x):
    """A logical case read as 1 or 0, so every case is a number."""
    return f"=IF({x}, 1, 0)"

CASES = [
    # big, 0, 1, 2: the item's own figures first
    ("big_isnumber_3", b("ISNUMBER(INDEX(d.big, 3))"), 1),
    ("big_match_1", "=MATCH(1, d.big, 0)", 3),
    ("big_match_0", "=MATCH(0, d.big, 0)", 2),            # the empty input gave 0
    ("big_row2_is_0", b("INDEX(d.big, 2) = 0"), 1),
    ("big_average", "=AVERAGE(d.big)", 1),                # (0 + 1 + 2) / 3
    ("big_count", "=COUNT(d.big)", 3),
    ("big_counta", "=COUNTA(d.big)", 4),
    ("big_countblank", "=COUNTBLANK(d.big)", 0),
    ("big_sumproduct", "=SUMPRODUCT(d.big)", 3),
    ("big_sum", "=SUM(d.big)", 3),
    ("big_max", "=MAX(d.big)", 2),
    ("big_min", "=MIN(d.big)", 0),
    ("big_istext_1", b("ISTEXT(INDEX(d.big, 1))"), 1),
    ("big_len_1", "=LEN(INDEX(d.big, 1))", 3),
    ("big_match_text", '=MATCH("big", d.big, 0)', 1),
    ("big_countif_text", '=COUNTIF(d.big, "big")', 1),
    ("big_countif_pos", '=COUNTIF(d.big, ">0")', 2),
    ("big_sumif_pos", '=SUMIF(d.big, ">0")', 3),
    # "", 0, 1, 2
    ("blank_countblank", "=COUNTBLANK(d.blank)", 1),      # only row 1's "": row 2 gave 0
    ("blank_countif_empty", '=COUNTIF(d.blank, "")', 1),
    ("blank_counta", "=COUNTA(d.blank)", 4),              # a formula's "" is counted
    ("blank_count", "=COUNT(d.blank)", 3),
    ("blank_sum", "=SUM(d.blank)", 3),
    ("blank_len_1", "=LEN(INDEX(d.blank, 1))", 0),
    ("blank_istext_1", b("ISTEXT(INDEX(d.blank, 1))"), 1),
    ("blank_isnumber_2", b("ISNUMBER(INDEX(d.blank, 2))"), 1),
    # TRUE, 0, 1, 2
    ("truth_sum", "=SUM(d.truth)", 3),                    # a reference's TRUE is left out
    ("truth_count", "=COUNT(d.truth)", 3),
    ("truth_counta", "=COUNTA(d.truth)", 4),
    ("truth_average", "=AVERAGE(d.truth)", 1),
    ("truth_max", "=MAX(d.truth)", 2),
    ("truth_sumproduct", "=SUMPRODUCT(d.truth)", 3),      # not a number: 0
    ("truth_countif_true", "=COUNTIF(d.truth, TRUE)", 1),
    ("truth_match_true", "=MATCH(TRUE, d.truth, 0)", 1),
    ("truth_islogical_1", b("ISLOGICAL(INDEX(d.truth, 1))"), 1),
    ("truth_plus_0", "=INDEX(d.truth, 1) + 0", 1),        # TRUE in arithmetic is 1
    ("truth_and", b("AND(d.truth)"), 0),                  # the 0 is FALSE
    ("truth_or", b("OR(d.truth)"), 1),
    # 4, small, small, small: a number first, then text
    ("later_sum", "=SUM(d.later)", 4),
    ("later_count", "=COUNT(d.later)", 1),
    ("later_counta", "=COUNTA(d.later)", 4),
    ("later_first", "=INDEX(d.later, 1)", 4),
    ("later_istext_2", b("ISTEXT(INDEX(d.later, 2))"), 1),
    ("later_countif", '=COUNTIF(d.later, "small")', 3),
    # 4, FALSE, FALSE, FALSE: a number first, then logical values
    ("falsy_sum", "=SUM(d.falsy)", 4),
    ("falsy_count", "=COUNT(d.falsy)", 1),
    ("falsy_counta", "=COUNTA(d.falsy)", 4),
    ("falsy_countif_false", "=COUNTIF(d.falsy, FALSE)", 3),
    ("falsy_islogical_2", b("ISLOGICAL(INDEX(d.falsy, 2))"), 1),
    # "4", "", "1", "2": every row text
    ("alltext_count", "=COUNT(d.alltext)", 0),
    ("alltext_sum", "=SUM(d.alltext)", 0),
    ("alltext_counta", "=COUNTA(d.alltext)", 4),
    ("alltext_countblank", "=COUNTBLANK(d.alltext)", 1),
    ("alltext_istext_3", b("ISTEXT(INDEX(d.alltext, 3))"), 1),
    ("alltext_value_3", "=VALUE(INDEX(d.alltext, 3))", 1),
    ("alltext_first_is_4", b('INDEX(d.alltext, 1) = "4"'), 1),
    ("alltext_match_text", '=MATCH("1", d.alltext, 0)', 3),
    ("alltext_match_number", "=MATCH(1, d.alltext, 0)", ERR),  # text is not the number 1: #N/A
    # "5", 0, 1, 2: numeric text stays text
    ("numtext_sum", "=SUM(d.numtext)", 3),
    ("numtext_count", "=COUNT(d.numtext)", 3),
    ("numtext_istext_1", b("ISTEXT(INDEX(d.numtext, 1))"), 1),
    ("numtext_plus_0", "=INDEX(d.numtext, 1) + 0", 5),    # arithmetic reads "5" as 5
    ("numtext_sumproduct", "=SUMPRODUCT(d.numtext)", 3),
    # 46023, 0, 1, 2: a date is a number
    ("dated_sum", "=SUM(d.dated)", SERIAL_2026_01_01 + 3),
    ("dated_count", "=COUNT(d.dated)", 4),
    ("dated_max", "=MAX(d.dated)", SERIAL_2026_01_01),
    ("dated_year_1", "=YEAR(INDEX(d.dated, 1))", 2026),
    ("dated_isnumber_1", b("ISNUMBER(INDEX(d.dated, 1))"), 1),
    # x, 0, 1, 2 and TRUE, 0, 1, 2 from a one-value array
    ("arrtext_istext_1", b("ISTEXT(INDEX(d.arrtext, 1))"), 1),
    ("arrtext_is_x", b('INDEX(d.arrtext, 1) = "x"'), 1),
    ("arrtext_count", "=COUNT(d.arrtext)", 3),
    ("arrtext_sum", "=SUM(d.arrtext)", 3),
    ("arrtrue_islogical_1", b("ISLOGICAL(INDEX(d.arrtrue, 1))"), 1),
    ("arrtrue_sum", "=SUM(d.arrtrue)", 3),
    ("arrtrue_count", "=COUNT(d.arrtrue)", 3),
    # big, 0, 2, 4: a mixed column read by another row formula
    ("chain_sum", "=SUM(d.chain)", 6),
    ("chain_count", "=COUNT(d.chain)", 3),
    ("chain_last", "=INDEX(d.chain, 4)", 4),
    ("chain_istext_1", b("ISTEXT(INDEX(d.chain, 1))"), 1),
    ("chain_counta", "=COUNTA(d.chain)", 4),
    # #N/A, 0, 1, 2: an error in one row
    ("errs_count", "=COUNT(d.errs)", 3),
    ("errs_counta", "=COUNTA(d.errs)", 4),
    ("errs_isna_1", b("ISNA(INDEX(d.errs, 1))"), 1),
    ("errs_sum", "=SUM(d.errs)", ERR),                    # an error in the range is the sum's
    ("errs_iserror_sum", b("ISERROR(SUM(d.errs))"), 1),
    ("errs_max", "=MAX(d.errs)", ERR),
    ("errs_isnumber_3", b("ISNUMBER(INDEX(d.errs, 3))"), 1),
]

# Where an engine is no judge of a case, and why. Each figure above stays
# Excel's.
NOT_A_JUDGE = {
    "LibreOffice": {
        "truth_sum": "no logical type: TRUE is 1",
        "truth_count": "no logical type: TRUE is 1",
        "truth_average": "no logical type: TRUE is 1",
        "truth_islogical_1": "no logical type",
        "truth_countif_true": "no logical type: TRUE matches 1",
        "truth_match_true": "no logical type",
        "falsy_count": "no logical type: FALSE is 0",
        "falsy_countif_false": "no logical type: FALSE matches 0",
        "falsy_islogical_2": "no logical type",
        "arrtrue_islogical_1": "no logical type",
        "arrtrue_sum": "no logical type: TRUE is 1",
        "arrtrue_count": "no logical type: TRUE is 1",
        "truth_max": "no logical type: TRUE is 1",
        "truth_sumproduct": "no logical type: TRUE is 1",
        "blank_isnumber_2": "a formula that returns an empty cell is empty there, where Excel and Gnumeric give 0",
    },
}

# Where Forge differs from Excel's figure, the roadmap item that holds it.
# forge export writes Forge's figure for these as a value, so the engines on
# its workbook echo Forge.
HELD = {
    "alltext_count": "E-RANGE-NUMERIC-TEXT (engine: a range's numeric text is counted)",
    "alltext_sum": "E-RANGE-NUMERIC-TEXT (engine)",
    "numtext_count": "E-RANGE-NUMERIC-TEXT (engine)",
    "numtext_sum": "E-RANGE-NUMERIC-TEXT (engine)",
    "dated_isnumber_1": "E-DATE-READ-AS-A-NUMBER (engine: ISNUMBER of a date is FALSE, by ADR-054's table)",
}

def extra(names):
    """The table d with column n and the named formula columns, as Forge reads it."""
    return "d:\n  n: [4, null, 1, 2]\n" + "".join(f"  {k}: {json.dumps(COLUMNS[k][0])}\n" for k in names)

# A row formula that fails in one row refuses the whole model (Forge keeps
# no error value in a cell), so the errs column runs as a model of its own.
REFUSED_AS_A_MODEL = {"errs": "F-ERROR-VALUES-ACROSS-CELLS"}


def excel_cell(template, r):
    """A column's formula in Excel's row r: {n} is A{r}, {name} that column's cell."""
    cols = ["n"] + list(COLUMNS)
    return template.replace("{{", "\0").replace("}}", "\1").format(
        **{c: f"{chr(65 + i)}{r}" for i, c in enumerate(cols)}).replace("\0", "{").replace("\1", "}")


def excel_case(formula):
    """A case's formula on sheet t, d.col read as d!$X$2:$X$5."""
    cols = ["n"] + list(COLUMNS)
    out = formula
    for i, c in enumerate(cols):
        col = chr(65 + i)
        out = out.replace(f"d.{c},", f"d!${col}$2:${col}$5,").replace(f"d.{c})", f"d!${col}$2:${col}$5)")
    return out


def engines(workdir):
    """LibreOffice's and Gnumeric's value of each case on a workbook in Excel's
    layout, one formula a cell, written here rather than by Forge."""
    wb = openpyxl.Workbook()
    t = wb.active
    t.title = "t"
    d = wb.create_sheet("d")
    d.cell(1, 1, "n")
    for r, v in enumerate(N, 2):
        if v is not None:
            d.cell(r, 1, v)
    for c, (name, (_, tmpl)) in enumerate(COLUMNS.items(), 2):
        d.cell(1, c, name)
        for r in range(2, 6):
            d.cell(r, c).value = excel_cell(tmpl, r)
    for r, (cid, formula, _) in enumerate(CASES, 1):
        t.cell(r, 1, cid)
        t.cell(r, 2).value = "=IFERROR(" + excel_case(formula).lstrip("=") + ",-999999)"
    os.makedirs(workdir, exist_ok=True)
    x = os.path.join(workdir, "mixedcol_excel.xlsx")
    wb.save(x)
    lo = os.path.join(workdir, "lo_mixedcol_excel")
    shutil.rmtree(lo, ignore_errors=True)
    subprocess.run(["soffice", "--headless", "--convert-to",
                    "csv:Text - txt - csv (StarCalc):44,34,76,1,,0,false,true,false,false,false,-1",
                    "--outdir", lo, x], capture_output=True)
    gn = os.path.join(workdir, "gn_mixedcol_excel")
    shutil.rmtree(gn, ignore_errors=True)
    os.makedirs(gn)
    subprocess.run(["ssconvert", "-S", "--recalc", x, os.path.join(gn, "%s.csv")], capture_output=True)
    lo_rows = list(csv.reader(open(os.path.join(lo, "mixedcol_excel-t.csv"))))
    gn_rows = list(csv.reader(open(os.path.join(gn, "t.csv"))))
    return ({r[0]: to_num(r[1]) for r in lo_rows if len(r) > 1},
            {r[0]: to_num(r[1]) for r in gn_rows if len(r) > 1})


def judge(cases, names, lo_x, gn_x):
    """Prints each case where Forge or a judge is not Excel's figure; returns
    (agree, held, new)."""
    want = {cid: float(x) for cid, _, x in cases}
    res = run("mixedcol_" + names[-1], [(cid, f) for cid, f, _ in cases], "work", extra(names))
    agree = held = new = 0
    for cid, forge, lo_e, gn_e in res:
        x = want[cid]
        judges = {"LibreOffice": lo_x.get(cid), "Gnumeric": gn_x.get(cid),
                  "LibreOffice on forge export": lo_e, "Gnumeric on forge export": gn_e}
        off = [w for w, v in judges.items()
               if not same(v, x) and cid not in NOT_A_JUDGE.get(w.split()[0], {})]
        if same(forge, x) and not off:
            agree += 1
            continue
        note = []
        if not same(forge, x):
            item = HELD.get(cid)
            note.append(f"held by {item}" if item else "Forge differs: NEW, to file")
            held += bool(item)
            new += not item
        if off:
            note.append("judges off: " + ", ".join(f"{w} {judges[w]}" for w in off))
        print(f"{cid:22} Excel {x:<9g} Forge {str(forge):10} " + "; ".join(note))
    return agree, held, new


def main():
    lo_x, gn_x = engines("work")
    alone = [c for c in COLUMNS if c in REFUSED_AS_A_MODEL]
    together = [c for c in COLUMNS if c not in REFUSED_AS_A_MODEL]
    of = lambda cols: [c for c in CASES if c[0].split("_")[0] in cols]
    agree, held, new = judge(of(together), together, lo_x, gn_x)
    refused = 0
    for col in alone:
        cases = of([col])
        for cid, _, x in cases:
            if not (same(lo_x.get(cid), float(x)) and same(gn_x.get(cid), float(x))):
                print(f"{cid:22} Excel {float(x):<9g} judges off: LibreOffice {lo_x.get(cid)}, Gnumeric {gn_x.get(cid)}")
        model = os.path.join("work", f"mixedcol_{col}.yaml")
        with open(model, "w") as f:
            f.write('_forge_version: "5.4.0"\nt:\n  one: 1\n' + extra(["big", col] if col == "chain" else [col]))
        out = subprocess.run([FORGE, "calculate", model, "--dry-run"], capture_output=True, text=True)
        if out.returncode:
            refused += len(cases)
            print(f"{col}: {len(cases)} cases, the model refused ({REFUSED_AS_A_MODEL[col]}): "
                  + " ".join((out.stdout + out.stderr).split("Error:")[-1].split())[:160])
        else:
            print(f"{col}: the model now calculates: {REFUSED_AS_A_MODEL[col]} may be done; judge its cases")
    print(f"== mixedcol: {len(CASES)} cases; {agree} agree with Excel's figure on every side judged; "
          f"{held} held; {refused} refused as a model ({', '.join(sorted(set(REFUSED_AS_A_MODEL.values())))}); "
          f"{new} Forge differences held by no item")
    return new

if __name__ == "__main__":
    # --fail: exit 1 when a difference of Forge's is held by no item
    sys.exit(1 if main() and "--fail" in sys.argv[1:] else 0)
