"""OFFSET, INDIRECT, ROW, COLUMN, ROWS, COLUMNS and ADDRESS by hand, each case
with Excel's answer written next to it (roadmap AU-MAP-LOOKUP).

    FORGE=../../target/release/forge python3 -I refs.py

ADR-062 keeps OFFSET and INDIRECT out of generate.py, and forge export
writes them, and ROW of a reference, as values ("no Excel equivalent"), so
harness.py's engines would only echo Forge. This writes its own workbook with
openpyxl, as arrayf.py does: table d on sheet d as forge export lays it out
(a header row, then a in A, b in B, t in C, k in D, rows 2 to 6), each case an
array formula of one cell, recalculated by LibreOffice (26, as validation.yml
installs it). Gnumeric is not asked: it does not recalculate INDIRECT of a
sheet's range from a fresh workbook the same way, and LibreOffice is the
judge the roadmap names.

The figures are Excel's, from its function pages, written before reading
Forge's code: OFFSET(reference, rows, cols, [height], [width]) moves the
reference and sizes it (height and width default to the reference's, 0 is
#REF!, off the sheet is #REF!, a fraction is truncated); INDIRECT(ref_text)
is the reference the text names, #REF! for text that names none; ROW and
COLUMN give a reference's row and column numbers; ROWS and COLUMNS its
height and width; ADDRESS(row, column, [abs_num], [a1], [sheet_text]) the
address as text, abs_num 1 to 4, A1 or R1C1, rows 1 to 1,048,576 and columns
1 to 16,384, else #VALUE!. Forge's own meanings, from forge functions: INDIRECT
reads a Forge name ("d.a" is the table column, written d!A2:A6 for
LibreOffice); ROW counts a table's first row as 1, where the sheet's is 2, so
its Excel formula subtracts 1; COLUMN is the column as forge export lays the
table out. Text results are compared in the formula (=IF(x = "...", 1, 0)),
so every case is a number. An error on any side is -999999 (harness.py).

Prints each case where Forge, LibreOffice and Excel's figure do not all agree.
"""
import csv, json, os, re, shutil, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import ERR, FORGE, same, to_num
import openpyxl
from openpyxl.worksheet.formula import ArrayFormula

E = ERR  # an error, written so in Excel's column

EXTRA = """d:
  a: [10, 20, 30, 40, 50]
  b: [1, 2, 3, 4, 5]
  t: ["x", "y", "z", "w", "v"]
  k: "=a * 1"
"""
COLS = {"a": "A", "b": "B", "t": "C", "k": "D"}
DATA = {"a": [10, 20, 30, 40, 50], "b": [1, 2, 3, 4, 5], "t": ["x", "y", "z", "w", "v"]}

# (id, Forge's formula, Excel's figure[, the formula LibreOffice is given when
# it is not Forge's with d.x written as d!$X$2:$X$6; None: not asked of it])
CASES = [
    # ── OFFSET ───────────────────────────────────────────────────────────────
    ("o_same", "=SUM(OFFSET(d.a, 0, 0))", 150),
    ("o_down_sized", "=SUM(OFFSET(d.a, 1, 0, 2, 1))", 50),            # A3:A4
    ("o_down_sized_2", "=SUM(OFFSET(d.a, 3, 0, 2))", 90),             # A5:A6, width from the reference
    ("o_right", "=SUM(OFFSET(d.a, 0, 1))", 15),                       # B2:B6
    ("o_height_only", "=SUM(OFFSET(d.a, 0, 0, 2))", 30),              # A2:A3
    ("o_two_wide", "=SUM(OFFSET(d.a, 0, 0, 5, 2))", 165),             # A2:B6
    ("o_one_cell", "=OFFSET(d.a, 2, 0, 1, 1)", 30),                   # A4
    ("o_one_cell_right", "=OFFSET(d.a, 4, 1, 1, 1)", 5),              # B6
    ("o_left", "=OFFSET(d.b, 0, -1, 1, 1)", 10),                      # A2
    ("o_fraction", "=OFFSET(d.a, 1.9, 0, 1, 1)", 20),                 # rows truncated to 1: A3
    ("o_fraction_size", "=SUM(OFFSET(d.a, 0, 0, 2.7, 1))", 30),       # height truncated to 2
    ("o_text_number", "=OFFSET(d.a, \"2\", 0, 1, 1)", 30),            # "2" read as 2
    ("o_height_zero", "=SUM(OFFSET(d.a, 0, 0, 0, 1))", E),            # #REF!
    ("o_width_zero", "=SUM(OFFSET(d.a, 0, 0, 1, 0))", E),             # #REF!
    ("o_left_of_sheet", "=SUM(OFFSET(d.a, 0, -1))", E),               # left of column A: #REF!
    ("o_above_sheet", "=SUM(OFFSET(d.a, -2, 0))", E),                 # row 0: #REF!
    ("o_rows_text", "=SUM(OFFSET(d.a, \"x\", 0))", E),                # #VALUE!
    ("o_rows_count", "=ROWS(OFFSET(d.a, 0, 0, 3))", 3),
    ("o_columns_count", "=COLUMNS(OFFSET(d.a, 0, 0, 1, 3))", 3),
    ("o_index", "=INDEX(OFFSET(d.a, 1, 0, 3, 1), 2)", 30),            # A3:A5, second
    ("o_average", "=AVERAGE(OFFSET(d.b, 2, 0, 3, 1))", 4),            # B4:B6
    ("o_of_formula_column", "=SUM(OFFSET(d.k, 0, 0))", 150),          # D2:D6
    ("o_text_column_left", "=SUM(OFFSET(d.k, 0, -1))", 0),            # C2:C6 is text: SUM 0
    # Below the table the sheet is empty: A3:A7 is 20, 30, 40, 50 and an empty cell
    ("o_past_the_end", "=SUM(OFFSET(d.a, 1, 0))", 140),
    ("o_past_the_end_count", "=COUNT(OFFSET(d.a, 1, 0))", 4),
    # Negative height and width: Excel's page says they must be positive, and
    # LibreOffice gives #REF!; Excel counts up and to the left: the
    # maintainer's Excel gives ROWS(OFFSET($A$5,0,0,-2,1)) 2 and
    # COLUMNS(OFFSET($D$5,0,0,1,-2)) 2 (excel_asked.py rows 28 and 29, 2026-12-12).
    ("o_height_negative", "=SUM(OFFSET(d.a, 4, 0, -2, 1))", 90),     # A5:A6 if counted up from A6
    ("o_width_negative", "=SUM(OFFSET(d.b, 0, 0, 5, -2))", 165),     # A2:B6 if counted left from B
    # ── INDIRECT ─────────────────────────────────────────────────────────────
    ("i_column", "=SUM(INDIRECT(\"d.a\"))", 150, "=SUM(INDIRECT(\"d!A2:A6\"))"),
    ("i_built", "=SUM(INDIRECT(\"d.\" & \"b\"))", 15, "=SUM(INDIRECT(\"d!\" & \"B2:B6\"))"),
    ("i_index", "=INDEX(INDIRECT(\"d.a\"), 3)", 30, "=INDEX(INDIRECT(\"d!A2:A6\"), 3)"),
    ("i_rows", "=ROWS(INDIRECT(\"d.a\"))", 5, "=ROWS(INDIRECT(\"d!A2:A6\"))"),
    ("i_formula_column", "=SUM(INDIRECT(\"d.k\"))", 150, "=SUM(INDIRECT(\"d!D2:D6\"))"),
    ("i_unknown", "=SUM(INDIRECT(\"d.zz\"))", E, "=SUM(INDIRECT(\"d!ZZZZ2:ZZZZ6\"))"),
    ("i_empty", "=SUM(INDIRECT(\"\"))", E),
    ("i_number", "=SUM(INDIRECT(123))", E),
    ("i_of_offset", "=SUM(OFFSET(INDIRECT(\"d.a\"), 1, 0, 2, 1))", 50, "=SUM(OFFSET(INDIRECT(\"d!A2:A6\"), 1, 0, 2, 1))"),
    # ── ROW, COLUMN (Forge counts a table's first row as 1) ───────────────────
    ("r_min", "=MIN(ROW(d.a))", 1, "=MIN(ROW(d!$A$2:$A$6)) - 1"),
    ("r_sum", "=SUM(ROW(d.a))", 15, "=SUM(ROW(d!$A$2:$A$6) - 1)"),
    ("r_of_index", "=ROW(INDEX(d.a, 3))", 3, "=ROW(INDEX(d!$A$2:$A$6, 3)) - 1"),
    ("r_of_offset", "=MIN(ROW(OFFSET(d.a, 2, 0, 2, 1)))", 3, "=MIN(ROW(OFFSET(d!$A$2:$A$6, 2, 0, 2, 1))) - 1"),
    ("c_a", "=COLUMN(d.a)", 1),
    ("c_b", "=COLUMN(d.b)", 2),
    ("c_k", "=COLUMN(d.k)", 4),
    ("c_of_offset", "=COLUMN(OFFSET(d.a, 0, 2, 1, 1))", 3),
    ("c_of_index", "=COLUMN(INDEX(d.b, 2))", 2),
    # ── ROWS, COLUMNS ────────────────────────────────────────────────────────
    ("n_rows_column", "=ROWS(d.a)", 5),
    ("n_columns_column", "=COLUMNS(d.a)", 1),
    ("n_rows_vertical", "=ROWS({1;2;3})", 3),
    ("n_columns_vertical", "=COLUMNS({1;2;3})", 1),
    ("n_rows_horizontal", "=ROWS({1,2,3})", 1),
    ("n_columns_horizontal", "=COLUMNS({1,2,3})", 3),
    ("n_rows_scalar", "=ROWS(5)", 1),
    ("n_columns_scalar", "=COLUMNS(5)", 1),
    ("n_rows_text_column", "=ROWS(d.t)", 5),
    # ── ADDRESS ──────────────────────────────────────────────────────────────
    ("a_absolute", "=IF(ADDRESS(2, 3) = \"$C$2\", 1, 0)", 1),
    ("a_abs_1", "=IF(ADDRESS(2, 3, 1) = \"$C$2\", 1, 0)", 1),
    ("a_row_absolute", "=IF(ADDRESS(2, 3, 2) = \"C$2\", 1, 0)", 1),
    ("a_column_absolute", "=IF(ADDRESS(2, 3, 3) = \"$C2\", 1, 0)", 1),
    ("a_relative", "=IF(ADDRESS(2, 3, 4) = \"C2\", 1, 0)", 1),
    ("a_r1c1", "=IF(ADDRESS(2, 3, 1, FALSE) = \"R2C3\", 1, 0)", 1),
    ("a_r1c1_relative", "=IF(ADDRESS(2, 3, 4, FALSE) = \"R[2]C[3]\", 1, 0)", 1),
    ("a_r1c1_row_abs", "=IF(ADDRESS(2, 3, 2, FALSE) = \"R2C[3]\", 1, 0)", 1),
    ("a_r1c1_col_abs", "=IF(ADDRESS(2, 3, 3, FALSE) = \"R[2]C3\", 1, 0)", 1),
    ("a_sheet", "=IF(ADDRESS(2, 3, 1, TRUE, \"Data\") = \"Data!$C$2\", 1, 0)", 1),
    ("a_sheet_space", "=IF(ADDRESS(2, 3, 1, TRUE, \"My Data\") = \"'My Data'!$C$2\", 1, 0)", 1),
    ("a_col_26", "=IF(ADDRESS(1, 26) = \"$Z$1\", 1, 0)", 1),
    ("a_col_27", "=IF(ADDRESS(1, 27) = \"$AA$1\", 1, 0)", 1),
    ("a_col_702", "=IF(ADDRESS(1, 702) = \"$ZZ$1\", 1, 0)", 1),
    ("a_col_703", "=IF(ADDRESS(1, 703) = \"$AAA$1\", 1, 0)", 1),
    ("a_col_last", "=IF(ADDRESS(1, 16384) = \"$XFD$1\", 1, 0)", 1),
    ("a_row_last", "=IF(ADDRESS(1048576, 1) = \"$A$1048576\", 1, 0)", 1),
    ("a_col_past", "=LEN(ADDRESS(1, 16385))", E),                     # #VALUE!
    ("a_row_past", "=LEN(ADDRESS(1048577, 1))", E),                   # #VALUE!
    ("a_row_zero", "=LEN(ADDRESS(0, 1))", E),                         # #VALUE!
    ("a_col_zero", "=LEN(ADDRESS(1, 0))", E),                         # #VALUE!
    ("a_abs_5", "=LEN(ADDRESS(1, 1, 5))", E),                         # #VALUE!
    ("a_abs_0", "=LEN(ADDRESS(1, 1, 0))", E),                         # #VALUE!
    ("a_fraction", "=IF(ADDRESS(2.9, 3.9) = \"$C$2\", 1, 0)", 1),     # truncated
    ("a_len", "=LEN(ADDRESS(10, 100))", 6),                           # $CV$10
]

# Where Excel's page leaves the figure open, while the maintainer's Excel is
# asked (none now: rows 28 to 31 of excel_asked.py answered on 2026-12-12).
UNSURE = {}

# Where LibreOffice is not Excel's judge.
LIBREOFFICE_DIFFERS = {
    "o_height_negative": "LibreOffice gives #REF!; Excel counts up (excel_asked.py row 28)",
    "o_width_negative": "LibreOffice gives #REF!; Excel counts left (excel_asked.py row 29)",
    "n_rows_scalar": "LibreOffice refuses a number; Excel gives 1 (excel_asked.py row 30)",
    "n_columns_scalar": "LibreOffice refuses a number; Excel gives 1 (excel_asked.py row 31)",
    "a_abs_5": "LibreOffice takes abs_num 5 to 8 (its own sheet-relative forms); Excel's page: 1 to 4",
}

# Where Forge differs from Excel's figure, the roadmap item that holds it.
HELD = {}
for item, ids in {
    "E-OFFSET-ONE-VALUE": "o_same o_down_sized o_down_sized_2 o_right o_height_only o_two_wide o_one_cell_right o_left "
                          "o_fraction_size o_height_zero o_width_zero o_left_of_sheet o_rows_count o_columns_count o_index "
                          "o_average o_of_formula_column o_text_column_left o_past_the_end o_past_the_end_count i_of_offset "
                          "o_height_negative o_width_negative",
    "E-INDIRECT-FORMULA-COLUMN": "i_formula_column",
    "E-ROW-COLUMN-OF-A-REFERENCE": "r_of_index r_of_offset c_of_offset c_of_index",
    "E-ROW-AND-COLUMN-SHAPE": "n_rows_horizontal n_columns_horizontal",
}.items():
    for cid in ids.split():
        HELD[cid] = item


def forge(name, cases, workdir):
    """Forge's value of each case, an error as ERR."""
    os.makedirs(workdir, exist_ok=True)
    y = os.path.join(workdir, f"{name}.yaml")
    with open(y, "w") as f:
        f.write('_forge_version: "5.4.0"\nt:\n')
        for case in cases:
            body = json.dumps("=IFERROR(" + case[1].lstrip("=") + ", -999999)")
            f.write(f"  {case[0]}: {{formula: {body}}}\n")
        f.write(EXTRA)
    out = subprocess.run([FORGE, "calculate", y, "--dry-run"], capture_output=True, text=True)
    got = {}
    for line in out.stdout.splitlines():
        m = re.match(r"\s+t\.(\w+) = (.*)$", line)
        if m:
            got[m.group(1)] = to_num(m.group(2))
    if not got:
        print((out.stdout + out.stderr)[-4000:])
        raise SystemExit("forge failed")
    return got


def excel_formula(case):
    """The case as LibreOffice is given it: its own formula when the case has
    one, else Forge's with d.x as a range of sheet d."""
    if len(case) > 3:
        return case[3]
    return re.sub(r"\bd\.(\w)\b", lambda m: "d!$%s$2:$%s$6" % ((COLS[m.group(1)],) * 2), case[1])


def libreoffice(name, cases, workdir):
    """LibreOffice's value of each case it is asked: a workbook written here,
    table d laid out as forge export lays it, each case an array formula of
    one cell."""
    os.makedirs(workdir, exist_ok=True)
    wb = openpyxl.Workbook()
    t = wb.active
    t.title = "t"
    d = wb.create_sheet("d")
    for col, letter in COLS.items():
        d[f"{letter}1"] = col
    for col, vals in DATA.items():
        for r, v in enumerate(vals, 2):
            d[f"{COLS[col]}{r}"] = v
    for r in range(2, 7):
        d[f"D{r}"] = f"=A{r}*1"
    asked = [c for c in cases if excel_formula(c) is not None]
    for r, case in enumerate(asked, 1):
        t.cell(r, 1, case[0])
        t.cell(r, 2).value = ArrayFormula(f"B{r}", "=IFERROR(" + excel_formula(case).lstrip("=") + ",-999999)")
    x = os.path.join(workdir, f"{name}_lo.xlsx")
    wb.save(x)
    out = os.path.join(workdir, "lo_" + name)
    shutil.rmtree(out, ignore_errors=True)
    subprocess.run(["soffice", "--headless", "--convert-to",
                    "csv:Text - txt - csv (StarCalc):44,34,76,1,,0,false,true,false,false,false,-1",
                    "--outdir", out, x], capture_output=True)
    rows = list(csv.reader(open(os.path.join(out, f"{name}_lo-t.csv"))))  # one file a sheet
    return {r[0]: to_num(r[1]) for r in rows if r}


def judge(name, cases):
    """Runs cases and prints each where Forge, LibreOffice and Excel's figure
    do not all agree; returns how many do not."""
    lo = libreoffice(name, cases, "work")
    f = forge(name, cases, "work")
    bad = new = 0
    for case in cases:
        cid, x = case[0], float(case[2])
        fx, lx = same(f.get(cid), x), same(lo.get(cid), x)
        why = []
        if cid not in f:
            why.append("MISSING from Forge")
        if not fx and cid in f:
            why.append(HELD.get(cid) or UNSURE.get(cid) and "unsure: " + UNSURE[cid] or "Forge differs: NEW, to file")
            new += cid not in HELD and cid not in UNSURE
        if fx and cid in HELD:
            why.append(f"Forge now agrees: {HELD[cid]} may be done, or its case here is stale")
        if not lx and cid in lo:
            why.append(LIBREOFFICE_DIFFERS.get(cid) or UNSURE.get(cid) and "unsure: " + UNSURE[cid] or "LibreOffice differs: NEW, to judge")
        if not why:
            continue
        bad += not (fx and (lx or cid not in lo))
        print(f"{cid:24} Excel {x:<9g} Forge {str(f.get(cid)):10} LibreOffice {str(lo.get(cid, '-')):10} {'; '.join(why)}")
    print(f"== {name}: {len(cases)} cases; {len(cases) - bad} agree with Excel's figure; "
          f"{bad} do not; {new} of Forge's differences held by no item")
    return bad


def main():
    judge("refs", CASES)


if __name__ == "__main__":
    main()
