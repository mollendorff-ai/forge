"""The array functions (UNIQUE, FILTER, SORT, SEQUENCE, RANDARRAY) by hand,
each case with Excel's answer written next to it (roadmap AU-MAP-ARRAY).

    FORGE=../../target/release/forge python3 -I arrayf.py

Gnumeric 1.12 has none of the five, so LibreOffice (26, as validation.yml
installs it; Ubuntu's 24.2 lacks them) is the only engine judge, and the
figure written in each case is Excel's, from its function pages: UNIQUE
compares without case and keeps the first spelling met, by_col compares
columns, exactly_once keeps what occurs once, nothing left is #CALC!; FILTER
keeps what include is not 0 for, include must match the array's height (or
width), text in it is #VALUE!, nothing kept is #CALC! unless if_empty is
given; SORT orders numbers, then text without case, then FALSE and TRUE,
sort_order is 1 or -1, sort_index past the array is #VALUE!, by_col sorts
columns; SEQUENCE(rows, [columns], [start], [step]) fills a row before the
next, each argument 1 when left out, 0 rows or columns #CALC! and fewer
#VALUE!; RANDARRAY lies in [min, max), whole numbers with integer TRUE, min
above max #VALUE!. Text results are read as CODE() or TYPE() so every case is
a number. An error on any side is -999999 (harness.py).

Prints each case where Forge, LibreOffice and Excel's figure do not all agree.
"""
import csv, json, os, re, shutil, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import ERR, FORGE, same, to_num
import openpyxl
from openpyxl.worksheet.formula import ArrayFormula

E = ERR  # an error, written so in Excel's column

# d: eight rows. n numbers, t text in mixed case, f an include of 1 and 0,
# b numbers with an empty cell, k a formula column so d is a table to every reader.
EXTRA = """d:
  n: [3, 1, 2, 3, 4, -1, 2, 0.5]
  t: ["b", "A", "a", "B", "c", "b", "C", "a"]
  f: [1, 0, 1, 1, 0, 0, 1, 0]
  b: [5, null, 2, 5, null, 1, 9, 2]
  k: "=n * 1"
"""

def is_text(expr, want):
    """1 when expr is the one-character text want, in its case (Forge has no
    CODE or EXACT; FIND tells case)."""
    return f'=IF(AND(LEN({expr}) = 1, ISNUMBER(FIND("{want}", {expr}))), 1, 0)'


CASES = [
    # ── UNIQUE ────────────────────────────────────────────────────────────────
    ("u_rows", "=ROWS(UNIQUE(d.n))", 6),                     # 3 1 2 4 -1 0.5
    ("u_sum", "=SUM(UNIQUE(d.n))", 9.5),
    ("u_first", "=INDEX(UNIQUE(d.n), 1)", 3),
    ("u_last", "=INDEX(UNIQUE(d.n), 6)", 0.5),
    ("u_text_rows", "=ROWS(UNIQUE(d.t))", 3),                # b A c: no case
    ("u_text_first_spelling", is_text('INDEX(UNIQUE(d.t), 2)', "A"), 1),   # "A", met before "a"
    ("u_text_third", is_text('INDEX(UNIQUE(d.t), 3)', "c"), 1),    # "c", met before "C"
    ("u_counta", "=COUNTA(UNIQUE(d.t))", 3),
    ("u_once_rows", "=ROWS(UNIQUE(d.n, FALSE, TRUE))", 4),   # 1 4 -1 0.5
    ("u_once_sum", "=SUM(UNIQUE(d.n, FALSE, TRUE))", 4.5),
    ("u_once_none", "=ROWS(UNIQUE(d.t, FALSE, TRUE))", E),   # every text twice or more: #CALC!
    ("u_explicit_defaults", "=SUM(UNIQUE(d.n, FALSE, FALSE))", 9.5),
    ("u_bycol_on_column", "=ROWS(UNIQUE(d.n, TRUE))", 8),    # one column: itself
    ("u_bycol_on_column_sum", "=SUM(UNIQUE(d.n, TRUE))", 14.5),
    ("u_row_whole", "=COLUMNS(UNIQUE({1,2,1}))", 3),         # one row: itself
    ("u_row_whole_sum", "=SUM(UNIQUE({1,2,1}))", 4),
    ("u_row_bycol", "=COLUMNS(UNIQUE({1,2,1}, TRUE))", 2),
    ("u_row_bycol_sum", "=SUM(UNIQUE({1,2,1}, TRUE))", 3),
    ("u_row_bycol_once", is_text('UNIQUE({"x","y","X"}, TRUE, TRUE)', "y"), 1),
    ("u_column_constant", "=ROWS(UNIQUE({1;2;1}))", 2),
    ("u_number_vs_text", "=ROWS(UNIQUE({1;\"1\"}))", 2),
    ("u_logical_vs_number", "=ROWS(UNIQUE({TRUE;FALSE;TRUE;1;0}))", 4),
    ("u_logical_first", "=TYPE(INDEX(UNIQUE({TRUE;1}), 1))", 4),
    ("u_scalar", "=UNIQUE(5)", 5),
    ("u_empty_text_vs_text", "=ROWS(UNIQUE({\"\";\"a\";\"\"}))", 2),
    ("u_sum_then_sequence", "=SUM(SEQUENCE(ROWS(UNIQUE(d.n))))", 21),
    # ── FILTER ────────────────────────────────────────────────────────────────
    ("f_sum", "=SUM(FILTER(d.n, d.f = 1))", 10),             # 3 2 3 2
    ("f_rows", "=ROWS(FILTER(d.n, d.f = 1))", 4),
    ("f_numbers_as_include", "=SUM(FILTER(d.n, d.f))", 10),
    ("f_text_no_case", "=SUM(FILTER(d.n, d.t = \"b\"))", 5),  # b B b: 3 3 -1
    ("f_and", "=SUM(FILTER(d.n, (d.n > 1) * (d.f = 1)))", 10),
    ("f_or", "=SUM(FILTER(d.n, (d.n < 0) + (d.n > 3)))", 3),
    ("f_empty", "=SUM(FILTER(d.n, d.n > 100))", E),          # #CALC!
    ("f_empty_if_empty", "=SUM(FILTER(d.n, d.n > 100, 0))", 0),
    ("f_empty_if_empty_text", "=ROWS(FILTER(d.n, d.n > 100, \"none\"))", 1),
    ("f_empty_if_empty_value", "=FILTER(d.n, d.n > 100, 7)", 7),
    ("f_not_empty_ignores_if_empty", "=SUM(FILTER(d.n, d.n > 3, 7))", 4),
    ("f_text_column", "=COUNTA(FILTER(d.t, d.n > 2))", 3),   # rows 1 4 5
    ("f_text_column_third", is_text('INDEX(FILTER(d.t, d.n > 2), 3)', "c"), 1),
    ("f_row", "=SUM(FILTER({1,2,3,4}, {1,0,1,0}))", 4),
    ("f_row_columns", "=COLUMNS(FILTER({1,2,3,4}, {1,0,1,0}))", 2),
    ("f_wrong_size", "=SUM(FILTER(d.n, {1;0}))", E),         # #VALUE!
    ("f_include_text", "=SUM(FILTER({1;2}, {\"a\";1}))", E),  # #VALUE!
    ("f_include_all_text", "=SUM(FILTER({1;2}, {\"a\";\"b\"}))", E),
    ("f_include_logical", "=SUM(FILTER({5;6;7}, {TRUE;FALSE;TRUE}))", 12),
    ("f_include_negative", "=SUM(FILTER({5;6}, {-1;0}))", 5),
    ("f_include_fraction", "=SUM(FILTER({5;6}, {0.5;0}))", 5),
    ("f_one_kept", "=FILTER(d.n, d.n = 4)", 4),
    ("f_all_kept", "=ROWS(FILTER(d.n, d.n <> 99))", 8),
    ("f_empty_cells", "=COUNT(FILTER(d.b, d.n > 0))", 5),    # b's two empty cells are kept, and not counted
    ("f_empty_cells_rows", "=ROWS(FILTER(d.b, d.n > 0))", 7),
    # ── SORT ──────────────────────────────────────────────────────────────────
    ("s_first", "=INDEX(SORT(d.n), 1)", -1),
    ("s_last", "=INDEX(SORT(d.n), 8)", 4),
    ("s_second", "=INDEX(SORT(d.n), 2)", 0.5),
    ("s_desc_first", "=INDEX(SORT(d.n, 1, -1), 1)", 4),
    ("s_rows", "=ROWS(SORT(d.n))", 8),
    ("s_sum", "=SUM(SORT(d.n))", 14.5),
    ("s_text_first", is_text('INDEX(SORT(d.t), 1)', "A"), 1),      # A and a tie: Excel keeps their order
    ("s_text_second", is_text('INDEX(SORT(d.t), 2)', "a"), 1),
    ("s_text_last", is_text('INDEX(SORT(d.t), 8)', "C"), 1),       # c then C: "C" is last
    ("s_text_desc_first", is_text('INDEX(SORT(d.t, 1, -1), 1)', "c"), 1),
    ("s_mixed_1", "=TYPE(INDEX(SORT({\"b\";2;TRUE;1;\"a\";FALSE}), 1))", 1),
    ("s_mixed_2", "=INDEX(SORT({\"b\";2;TRUE;1;\"a\";FALSE}), 2)", 2),
    ("s_mixed_3", is_text('INDEX(SORT({"b";2;TRUE;1;"a";FALSE}), 3)', "a"), 1),
    ("s_mixed_5", "=TYPE(INDEX(SORT({\"b\";2;TRUE;1;\"a\";FALSE}), 5))", 4),
    ("s_mixed_5_false", "=IF(INDEX(SORT({\"b\";2;TRUE;1;\"a\";FALSE}), 5), 1, 0)", 0),
    ("s_mixed_6_true", "=IF(INDEX(SORT({\"b\";2;TRUE;1;\"a\";FALSE}), 6), 1, 0)", 1),
    ("s_mixed_desc_1", "=IF(INDEX(SORT({\"b\";2;TRUE;1;\"a\";FALSE}, 1, -1), 1), 1, 0)", 1),
    ("s_mixed_desc_3", is_text('INDEX(SORT({"b";2;TRUE;1;"a";FALSE}, 1, -1), 3)', "b"), 1),
    ("s_mixed_desc_6", "=INDEX(SORT({\"b\";2;TRUE;1;\"a\";FALSE}, 1, -1), 6)", 1),
    ("s_number_before_text", "=INDEX(SORT({\"10\";9}), 1)", 9),
    ("s_index_past", "=SUM(SORT(d.n, 2))", E),               # #VALUE!
    ("s_index_zero", "=SUM(SORT(d.n, 0))", E),
    ("s_order_zero", "=SUM(SORT(d.n, 1, 0))", E),
    ("s_order_two", "=SUM(SORT(d.n, 1, 2))", E),
    ("s_index_negative", "=SUM(SORT(d.n, -1))", E),
    ("s_row_by_rows", "=INDEX(SORT({3,1,2}), 1)", 3),        # one row: nothing to sort
    ("s_row_bycol", "=INDEX(SORT({3,1,2}, 1, 1, TRUE), 1)", 1),
    ("s_row_bycol_desc", "=INDEX(SORT({3,1,2}, 1, -1, TRUE), 1)", 3),
    ("s_column_bycol", "=INDEX(SORT({3;1;2}, 1, 1, TRUE), 1)", 3),  # one column: nothing to sort
    ("s_empty_cells_count", "=COUNT(SORT(d.b))", 6),
    ("s_empty_cells_rows", "=ROWS(SORT(d.b))", 8),
    ("s_empty_cells_first", "=INDEX(SORT(d.b), 1)", 1),
    ("s_scalar", "=SORT(5)", 5),
    ("s_of_unique", is_text('INDEX(SORT(UNIQUE(d.t)), 2)', "b"), 1),  # A b c
    ("s_of_filter", "=INDEX(SORT(FILTER(d.n, d.f = 1), 1, -1), 4)", 2),
    # ── SEQUENCE ──────────────────────────────────────────────────────────────
    ("q_sum", "=SUM(SEQUENCE(5))", 15),
    ("q_rows", "=ROWS(SEQUENCE(5))", 5),
    ("q_columns_one", "=COLUMNS(SEQUENCE(5))", 1),
    ("q_grid_sum", "=SUM(SEQUENCE(2, 3))", 21),
    ("q_grid_rows", "=ROWS(SEQUENCE(2, 3))", 2),
    ("q_grid_columns", "=COLUMNS(SEQUENCE(2, 3))", 3),
    ("q_grid_row_major", "=INDEX(SEQUENCE(2, 3), 2, 1)", 4),
    ("q_grid_row_major_2", "=INDEX(SEQUENCE(2, 3), 1, 3)", 3),
    ("q_one_row", "=SUM(SEQUENCE(1, 4))", 10),
    ("q_one_row_rows", "=ROWS(SEQUENCE(1, 4))", 1),
    ("q_start_step_negative", "=SUM(SEQUENCE(4, 1, 10, -3))", 22),
    ("q_start_step_last", "=INDEX(SEQUENCE(4, 1, 10, -3), 4)", 1),
    ("q_fractions", "=SUM(SEQUENCE(3, 1, 0.5, 0.25))", 2.25),
    ("q_negative_start", "=SUM(SEQUENCE(3, 1, -5))", -12),
    ("q_step_zero", "=SUM(SEQUENCE(3, 1, 7, 0))", 21),
    ("q_rows_fraction", "=ROWS(SEQUENCE(2.9))", 2),
    ("q_columns_fraction", "=COLUMNS(SEQUENCE(1, 3.5))", 3),
    ("q_rows_zero", "=SUM(SEQUENCE(0))", E),                 # #CALC!
    ("q_columns_zero", "=SUM(SEQUENCE(1, 0))", E),
    ("q_rows_negative", "=SUM(SEQUENCE(-1))", E),            # #VALUE!
    ("q_one", "=SEQUENCE(1)", 1),
    ("q_one_start", "=SEQUENCE(1, 1, 42)", 42),
    ("q_rows_text", "=SUM(SEQUENCE(\"3\"))", 6),
    ("q_rows_text_bad", "=SUM(SEQUENCE(\"x\"))", E),
    ("q_rows_true", "=ROWS(SEQUENCE(TRUE))", 1),
    ("q_large", "=SUM(SEQUENCE(1000))", 500500),
    ("q_average", "=AVERAGE(SEQUENCE(10, 1, 0, 0.1))", 0.45),
    ("q_counta", "=COUNTA(SEQUENCE(3, 4))", 12),
    ("q_index_past", "=INDEX(SEQUENCE(3), 4)", E),           # #REF!
    ("q_times", "=SUM(SEQUENCE(3) * 2)", 12),
    ("q_from_rows", "=SUM(SEQUENCE(ROWS(d.n)))", 36),
    ("q_unique_of", "=ROWS(UNIQUE(SEQUENCE(4, 1, 1, 0)))", 1),
    ("q_sort_of", "=INDEX(SORT(SEQUENCE(4), 1, -1), 1)", 4),
    ("q_filter_of", "=SUM(FILTER(SEQUENCE(10), MOD(SEQUENCE(10), 2) = 0))", 30),
    ("q_filter_of_compare", "=SUM(FILTER(SEQUENCE(10), SEQUENCE(10) > 7))", 27),
    # ── a function of one value given an array: Excel applies it to each ─────
    ("a_len_column", "=SUM(LEN(d.t))", 8),
    ("a_len_constant", "=SUM(LEN({\"ab\";\"c\"}))", 3),
    ("a_len_numbers", "=SUM(LEN(d.n))", 11),                  # 3 1 2 3 4 -1 2 0.5
    ("a_len_rows", "=ROWS(LEN(d.t))", 8),
    ("a_len_unique", "=SUM(LEN(UNIQUE(d.t)))", 3),
    ("a_upper_equals", "=SUMPRODUCT(--(UPPER(d.t) = \"B\"))", 3),
    ("a_upper_exact", "=SUMPRODUCT(--ISNUMBER(FIND(\"B\", UPPER(d.t))))", 3),
    ("a_mod_constant", "=SUM(MOD({1;2;3}, 2))", 2),
    ("a_mod_column", "=SUM(MOD(d.n, 2))", 4.5),               # 1 1 0 1 0 1 0 0.5: MOD(-1, 2) is 1
    ("a_abs_sequence", "=SUM(ABS(SEQUENCE(3, 1, -1)))", 2),
    ("a_round_column", "=SUM(ROUND(d.n, 0))", 15),            # 0.5 rounds to 1
    ("a_int_column", "=SUM(INT(d.n))", 14),
    ("a_sqrt_sequence", "=SUM(SQRT(SEQUENCE(4)))", 1 + 2 ** 0.5 + 3 ** 0.5 + 2),
    ("a_if_column", "=SUM(IF(d.n > 2, 1, 0))", 3),
    ("a_times_sequence", "=SUM(SEQUENCE(3) * 2)", 12),
    # ── ROWS and COLUMNS of an error: the error ───────────────────────────────
    ("c_columns_div0", "=COLUMNS(1/0)", E),
    ("c_rows_div0", "=ROWS(1/0)", E),
    ("c_columns_na", "=COLUMNS(NA())", E),
    # ── RANDARRAY: shape and bounds only ──────────────────────────────────────
    ("r_rows", "=ROWS(RANDARRAY(3, 2))", 3),
    ("r_columns", "=COLUMNS(RANDARRAY(3, 2))", 2),
    ("r_count", "=COUNT(RANDARRAY(3, 2))", 6),
    ("r_default_in_0_1", "=IF(AND(RANDARRAY() >= 0, RANDARRAY() < 1), 1, 0)", 1),
    ("r_default_one", "=COUNT(RANDARRAY())", 1),
    ("r_bounds_low", "=IF(MIN(RANDARRAY(200, 1, 5, 6)) >= 5, 1, 0)", 1),
    ("r_bounds_high", "=IF(MAX(RANDARRAY(200, 1, 5, 6)) <= 6, 1, 0)", 1),
    ("r_integer_whole", "=SUMPRODUCT(--(MOD(RANDARRAY(200, 1, 1, 3, TRUE), 1) = 0))", 200),
    ("r_integer_low", "=MIN(RANDARRAY(500, 1, 1, 3, TRUE))", 1),   # 1 in 500 draws: (2/3)^500 to miss
    ("r_integer_high", "=MAX(RANDARRAY(500, 1, 1, 3, TRUE))", 3),  # max is inclusive with integer TRUE
    ("r_min_equals_max", "=SUM(RANDARRAY(3, 1, 7, 7))", 21),
    ("r_min_above_max", "=SUM(RANDARRAY(3, 1, 6, 5))", E),   # #VALUE!
    ("r_rows_zero", "=SUM(RANDARRAY(0))", E),                # #CALC!
    ("r_rows_negative", "=SUM(RANDARRAY(-1))", E),           # #VALUE!
    ("r_negative_bounds", "=IF(MAX(RANDARRAY(100, 1, -2, -1)) <= -1, 1, 0)", 1),
]

# Arguments left empty between commas, which Excel reads as left out (or as 0,
# for a few functions such as VLOOKUP's range_lookup). Forge refuses each with
# a syntax error (E-EMPTY-ARGUMENTS), so they run apart: one refusal stops a run.
LEFT_EMPTY = [
    ("u_once_left_out_bycol", "=SUM(UNIQUE(d.n, , TRUE))", 4.5),
    ("s_desc_left_out_index", "=INDEX(SORT(d.n, , -1), 2)", 3),
    ("s_row_bycol_columns", "=COLUMNS(SORT({3,1,2}, , , TRUE))", 3),
    ("q_columns_left_out", "=SUM(SEQUENCE(3, , 5))", 18),
    ("q_start_left_out", "=SUM(SEQUENCE(3, , , 2))", 9),
]


DATA = {"n": [3, 1, 2, 3, 4, -1, 2, 0.5], "t": ["b", "A", "a", "B", "c", "b", "C", "a"],
        "f": [1, 0, 1, 1, 0, 0, 1, 0], "b": [5, None, 2, 5, None, 1, 9, 2]}
PREFIX = {"UNIQUE": "_xlfn.", "SEQUENCE": "_xlfn.", "RANDARRAY": "_xlfn.", "SORT": "_xlfn._xlws.", "FILTER": "_xlfn._xlws."}


class Refused(Exception):
    """Forge refused a formula with a syntax error, which stops its whole run."""


def forge(name, cases, workdir):
    """Forge's value of each case, an error as ERR; a syntax error raises
    Refused, any other failure stops the script."""
    os.makedirs(workdir, exist_ok=True)
    y = os.path.join(workdir, f"{name}.yaml")
    with open(y, "w") as f:
        f.write('_forge_version: "5.4.0"\nt:\n')
        for cid, formula, _ in cases:
            body = json.dumps("=IFERROR(" + formula.lstrip("=") + ", -999999)")
            f.write(f"  {cid}: {{formula: {body}}}\n")
        f.write(EXTRA)
    out = subprocess.run([FORGE, "calculate", y, "--dry-run"], capture_output=True, text=True)
    got = {}
    for line in out.stdout.splitlines():
        m = re.match(r"\s+t\.(\w+) = (.*)$", line)
        if m:
            got[m.group(1)] = to_num(m.group(2))
    if not got:
        text = out.stdout + out.stderr
        if "syntax error" in text:
            raise Refused(text)
        print(text[-4000:])
        raise SystemExit("forge failed")
    return got


def excel_formula(formula):
    """The case as Excel writes it in a workbook: d.n as a range, the five
    functions with their _xlfn prefixes."""
    cols = list(DATA)
    f = re.sub(r"\bd\.(\w)\b", lambda m: "d!$%s$2:$%s$9" % ((chr(65 + cols.index(m.group(1))),) * 2), formula)
    return re.sub(r"\b(UNIQUE|SEQUENCE|RANDARRAY|SORT|FILTER)\(", lambda m: PREFIX[m.group(1)] + m.group(1) + "(", f)


def libreoffice(name, cases, workdir):
    """LibreOffice's value of each case: a workbook written here (forge export
    writes the five as values), each case an array formula of one cell."""
    os.makedirs(workdir, exist_ok=True)
    wb = openpyxl.Workbook()
    t = wb.active
    t.title = "t"
    d = wb.create_sheet("d")
    for c, (col, vals) in enumerate(DATA.items(), 1):
        d.cell(1, c, col)
        for r, v in enumerate(vals, 2):
            if v is not None:
                d.cell(r, c, v)
    for r, (cid, formula, _) in enumerate(cases, 1):
        t.cell(r, 1, cid)
        t.cell(r, 2).value = ArrayFormula(f"B{r}", "=IFERROR(" + excel_formula(formula).lstrip("=") + ",-999999)")
    x = os.path.join(workdir, f"{name}_lo.xlsx")
    wb.save(x)
    out = os.path.join(workdir, "lo_" + name)
    shutil.rmtree(out, ignore_errors=True)
    subprocess.run(["soffice", "--headless", "--convert-to",
                    "csv:Text - txt - csv (StarCalc):44,34,76,1,,0,false,true,false,false,false,-1",
                    "--outdir", out, x], capture_output=True)
    rows = list(csv.reader(open(os.path.join(out, f"{name}_lo-t.csv"))))  # one file a sheet
    return {r[0]: to_num(r[1]) for r in rows}


def judge(name, cases):
    """Runs cases and prints each where Forge, LibreOffice and Excel's figure
    do not all agree; returns how many do not."""
    lo = libreoffice(name, cases, "work")
    f = forge(name, cases, "work")
    bad = new = 0
    for cid, formula, x in cases:
        x = float(x)
        fx, lx = same(f.get(cid), x), same(lo.get(cid), x)
        why = []
        if cid not in f or cid not in lo:
            why.append("MISSING from " + " and ".join(w for w, got in (("Forge", f), ("LibreOffice", lo)) if cid not in got))
        if not fx and cid in f:
            why.append(HELD.get(cid, "Forge differs: NEW, to file"))
            new += cid not in HELD
        if fx and cid in HELD:
            why.append(f"Forge now agrees: {HELD[cid]} may be done, or its case here is stale")
        if not lx and cid in lo:
            why.append(LIBREOFFICE_DIFFERS.get(cid, "LibreOffice differs: NEW, to judge"))
        if not why:
            continue
        bad += not (fx and lx)
        print(f"{cid:28} Excel {x:<9g} Forge {str(f.get(cid)):10} LibreOffice {str(lo.get(cid)):10} {'; '.join(why)}")
    print(f"== {name}: {len(cases)} cases; {len(cases) - bad} agree with Excel's figure in both; "
          f"{bad} do not; {new} of Forge's differences held by no item")
    return bad


# Where LibreOffice is not Excel's judge: it has no logical type (TRUE is 1),
# and refuses what Excel takes. Each figure written in these cases is the
# maintainer's Excel's (2026-12-09, excel_asked.py's rows 5 to 24).
LIBREOFFICE_DIFFERS = {
    "u_logical_vs_number": "LibreOffice has no logical type: TRUE is 1 (Excel 4)",
    "u_logical_first": "LibreOffice has no logical type: TRUE is 1 (Excel keeps TRUE and 1 apart; its TYPE gives 64 in a one-cell array formula)",
    "s_mixed_2": "LibreOffice has no logical type: FALSE sorts as 0 (Excel 1, 2, a, b, FALSE, TRUE)",
    "s_mixed_3": "LibreOffice has no logical type (Excel 1, 2, a, b, FALSE, TRUE)",
    "s_mixed_5": "LibreOffice has no logical type (Excel 1, 2, a, b, FALSE, TRUE)",
    "s_mixed_5_false": "LibreOffice has no logical type (Excel 1, 2, a, b, FALSE, TRUE)",
    "s_mixed_6_true": "LibreOffice has no logical type (Excel 1, 2, a, b, FALSE, TRUE)",
    "s_mixed_desc_1": "LibreOffice has no logical type (Excel TRUE, FALSE, b, a, 2, 1)",
    "s_mixed_desc_3": "LibreOffice has no logical type (Excel TRUE, FALSE, b, a, 2, 1)",
    "s_mixed_desc_6": "LibreOffice has no logical type (Excel TRUE, FALSE, b, a, 2, 1)",
    "u_scalar": "LibreOffice refuses a single value (Excel 5)",
    "s_scalar": "LibreOffice refuses a single value (Excel 5)",
    "f_include_negative": "LibreOffice refuses -1 in include (Excel 5: -1 keeps its row)",
    "f_empty_if_empty_text": "LibreOffice gives an error (Excel 1: the text \"none\")",
    "u_number_vs_text": "LibreOffice takes 1 and \"1\" as one value (Excel 2)",
}

# Where Forge differs from Excel's figure, the roadmap item that holds it.
HELD = {}
for item, ids in {
    "E-UNIQUE-SORT-TEXT": "u_text_rows u_text_third u_counta s_text_first s_text_second s_text_last s_text_desc_first "
                          "s_empty_cells_rows s_of_unique s_mixed_2 s_mixed_3 s_mixed_5 s_mixed_5_false s_mixed_6_true",
    "E-EXCEL-ERRORS-FILTER-SORT-TYPES": "f_empty f_wrong_size s_index_past",
    "F-FILTER-SORT-UNIQUE-ARGUMENTS": "f_empty_if_empty f_empty_if_empty_text f_empty_if_empty_value "
                                      "f_not_empty_ignores_if_empty s_desc_first s_of_filter q_sort_of s_mixed_desc_1 "
                                      "s_mixed_desc_3 s_mixed_desc_6",
    "E-ROW-AND-COLUMN-SHAPE": "f_row_columns q_grid_rows q_grid_columns q_one_row_rows q_columns_fraction r_rows r_columns",
    "F-UNIQUE-SORT-BY-COLUMN": "u_once_rows u_once_sum u_explicit_defaults u_bycol_on_column u_bycol_on_column_sum "
                               "u_row_bycol u_row_bycol_sum u_row_bycol_once s_row_bycol s_row_bycol_desc s_column_bycol",
    "E-ARRAY-FUNCTIONS-ON-A-ROW": "u_row_whole u_row_whole_sum s_row_by_rows q_grid_row_major q_grid_row_major_2",
    "E-FILTER-SORT-BAD-ARGUMENTS": "f_include_text f_include_all_text s_index_zero s_index_negative",
    "E-NUMBER-FUNCTIONS-OF-AN-ARRAY": "q_filter_of a_mod_constant a_mod_column a_abs_sequence a_round_column a_int_column "
                                      "a_sqrt_sequence r_integer_whole",
    "E-TEXT-FUNCTIONS-OF-AN-ARRAY": "a_len_column a_len_constant a_len_numbers a_len_rows a_len_unique a_upper_equals a_upper_exact",
    "E-COLUMNS-IGNORES-ITS-ARGUMENT": "c_columns_div0 c_columns_na",
    "E-UNIQUE-NUMBER-AND-TEXT": "u_number_vs_text",
}.items():
    for cid in ids.split():
        HELD[cid] = item


def main():
    judge("array", CASES)
    try:
        judge("array_left_empty", LEFT_EMPTY)
    except Refused:
        print(f"== array_left_empty: {len(LEFT_EMPTY)} cases refused by Forge (E-EMPTY-ARGUMENTS)")

if __name__ == "__main__":
    main()
