"""What 10.0.0-rc.51 changed in Forge's formulas, judged from outside
(AU-SINCE-LAST-RELEASE, against rc.50).

    FORGE=../../target/release/forge python3 -I rc51.py

The changes: a function of one value given an array works on each item, two
arrays pair item by item and a single value goes with each item (ADR-094);
ISNONTEXT and ISERR; INDEX with row 0 where it gives a reference, a column
LET binds is a reference, ROW and COLUMN of INDEX and OFFSET, OFFSET's block
with its height and width (#REF! for 0 or left of column A), INDIRECT of a
formula column; ACCRINT's eighth argument calc_method; COUNTUNIQUE, UNIQUE
ignoring case and keeping the first spelling, ISFORMULA of a LET name; an
array keeps its rows and columns (a row constant, SEQUENCE by rows, INDEX of
a row, UNIQUE and SORT by rows, FILTER keeping columns, SUMPRODUCT of other
shapes, a row against a column, SORT across types); comparisons (a logical
above every number, text stays text, an empty cell beside each kind); AND,
OR and XOR of a date column; DATE before 1900-03-01 and YEAR, MONTH and DAY
of serials below 61; XMATCH and XLOOKUP's closest matches.

Each figure was written before running Forge, from Excel's pages, written
next to the case: a function of one value lifts over an array, and Excel
pairs two arrays by row and column, repeating an array of one row or column
along the other and giving #N/A past the shorter (Excel's "dynamic arrays
and spilled array behavior" page; an operator does the same); ISNONTEXT is
TRUE for anything that is not text, an empty cell included, ISERR TRUE for
any error but #N/A (the IS functions page); INDEX's page: row_num 0 gives
the whole column; OFFSET's page: a block of height by width moved rows down
and cols across, #REF! off the sheet; ACCRINT's page: par * rate / frequency
* the sum of A(i)/NL(i) over the quasi-coupon periods, calc_method TRUE (or
omitted) from issue, FALSE from first_interest when settlement is later than
first_interest; DATE's page: Excel's day 1 is 1900-01-01 and it counts 29
February 1900 (serial 60); a year 0 to 1899 has 1900 added; SORT and the
comparison operators order numbers < text < FALSE < TRUE, text without case
(Excel's "sort data" page, and the maintainer's measurements the changelog
cites); XMATCH's page: match_mode -1 and 1 the next smaller or larger item.
Where a figure is the maintainer's measured Excel the comment says so. A
figure for Forge's own ROW (a table's first row is 1, `forge functions`) is
Excel's ROW on the layout `forge export` writes (a header row), less 1.

Each case runs alone, as out.r in a model of shared data, so one refusal
does not hide the rest; a model refused with an error names it (#VALUE!),
which is compared with the error Excel gives. LibreOffice 26.2 recalculates
the same formulas in a workbook written with openpyxl in Excel's layout, as
a second judge where it is one (JUDGE_OFF says where it is not; LET is not
written, as its names need OOXML's _xlpm. prefix).
"""
import csv, math, os, re, shutil, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import FORGE, to_num
import openpyxl
from openpyxl.worksheet.formula import ArrayFormula

ERRORS = {"#NULL!": 1, "#DIV/0!": 2, "#VALUE!": 3, "#REF!": 4, "#NAME?": 5, "#NUM!": 6, "#N/A": 7, "#CALC!": 14}
REFUSED = "refused"
FORGE_MESSAGES = {"Division by zero": "#DIV/0!", "SQRT of negative": "#NUM!", "Operand must be a number": "#VALUE!"}

DATA = """_forge_version: "5.4.0"
inp:
  price: 10
  calc: {formula: "=inp.price * 2"}
d:
  a: [10, 20, 30, 40, 50]
  b: [1, 2, 3, 4, 5]
  c: [-1.5, 2.5, 0, 7, -3]
  k: "=b * 2"
t:
  t: ['b', 'A', 'a', 'B', 'c', 'b', 'C', 'a']
n:
  v: [1, null, 3]
g:
  d: [2024-01-15, 2024-03-01]
h:
  d: [2024-01-15]
w:
  s: ['ab', '', 'x']
"""

# Where each name of DATA is in LibreOffice's workbook: one sheet per table,
# its columns in order from A, a header in row 1, as forge export lays it out
LO_NAMES = {
    "inp.price": "s!$A$2", "inp.calc": "s!$B$2",
    "d.a": "d!$A$2:$A$6", "d.b": "d!$B$2:$B$6", "d.c": "d!$C$2:$C$6", "d.k": "d!$D$2:$D$6",
    "t.t": "t!$A$2:$A$9", "n.v": "n!$A$2:$A$4", "g.d": "g!$A$2:$A$3", "h.d": "h!$A$2", "w.s": "w!$A$2:$A$4",
}


def b(x):
    """A logical case read as 1 or 0, so every case is a number."""
    return f"=IF({x}, 1, 0)"


SIN123 = math.sin(1) + math.sin(2) + math.sin(3)

# (id, Forge's formula, Excel's figure: a number, an error, or REFUSED)
CASES = [
    # ── 1. ADR-094: a function of one value given an array works on each item ──
    # t.t: b, A, a, B, c, b, C, a; d.c: -1.5, 2.5, 0, 7, -3; n.v: 1, empty, 3
    ("len_col", "=SUM(LEN(t.t))", 8),                                  # eight one-letter texts
    ("len_const", '=SUM(LEN({"ab";"c";""}))', 3),
    ("len_one_item", '=LEN({"hello"})', 5),
    ("len_row", '=SUM(LEN({"ab","c"}))', 3),
    ("len_row_columns", '=COLUMNS(LEN({"ab","c"}))', 2),               # the result keeps the row's shape
    ("len_numbers", "=SUM(LEN(d.c))", 11),                             # "-1.5" "2.5" "0" "7" "-3"
    ("len_gap", "=SUM(LEN(n.v))", 2),                                  # an empty cell is "" to LEN
    ("len_logicals", "=SUM(LEN({TRUE;FALSE}))", 9),                    # "TRUE" and "FALSE"
    ("len_index", "=INDEX(LEN(t.t), 3)", 1),
    ("len_rows", "=ROWS(LEN(t.t))", 8),
    ("max_len", '=MAX(LEN({"a";"abc";""}))', 3),
    ("upper_eq", '=SUMPRODUCT(--(UPPER(t.t) = "B"))', 3),
    ("lower_eq", '=SUMPRODUCT(--(LOWER(t.t) = "a"))', 3),
    ("exact_col", '=SUMPRODUCT(--EXACT(t.t, "b"))', 2),                # EXACT minds case: b twice
    ("upper_numbers", "=SUM(LEN(UPPER(d.a)))", 10),                    # "10" .. "50"
    ("len_eq_case", '=SUMPRODUCT(LEN(t.t) * (t.t = "a"))', 3),         # = ignores case: A, a, a
    ("mod_const", "=SUM(MOD({1;2;3}, 2))", 2),
    ("mod_negative", "=SUM(MOD({-1;-2;-3}, 3))", 3),                   # MOD takes the divisor's sign: 2, 1, 0
    ("mod_scalar_array", "=SUM(MOD(7, {2;3;4}))", 5),                  # 1 + 1 + 3
    ("mod_pairs", "=SUM(MOD({7;8}, {2;3}))", 3),                       # 1 + 2
    ("mod_formula_col", "=SUM(MOD(d.k, 3))", 6),                       # 2,4,6,8,10 mod 3: 2,1,0,2,1
    ("abs_col", "=SUM(ABS(d.c))", 14),
    ("abs_logicals", "=SUM(ABS({TRUE;FALSE}))", 1),                    # a logical in an array constant is 1 or 0 to ABS
    ("round_col", "=SUM(ROUND(d.c, 0))", 5),                           # half away from zero: -2, 3, 0, 7, -3
    ("round_digits", "=SUM(ROUND(2.375, {0;1;2}))", 6.78),             # 2 + 2.4 + 2.38 (2.375 exact in binary)
    ("roundup_col", "=SUM(ROUNDUP(d.c, 0))", 5),                       # away from zero: -2, 3, 0, 7, -3
    ("rounddown_col", "=SUM(ROUNDDOWN(d.c, 0))", 5),                   # toward zero: -1, 2, 0, 7, -3
    ("int_col", "=SUM(INT(d.c))", 4),                                  # down: -2, 2, 0, 7, -3
    ("trunc_col", "=SUM(TRUNC(d.c))", 5),
    ("sign_col", "=SUM(SIGN(d.c))", 0),
    ("ceiling_const", "=SUM(CEILING({1.2;2.5}, 1))", 5),
    ("floor_const", "=SUM(FLOOR({1.7;2.5}, 1))", 3),
    ("sqrt_const", "=SUM(SQRT({4;9;16}))", 9),
    ("sqrt_sequence", "=SUM(SQRT(SEQUENCE(4)))", 6.146264369941973),  # Python: sum of sqrt(1..4)
    ("sqrt_gap", "=SUM(SQRT(n.v))", 1 + math.sqrt(3)),                 # SQRT of an empty cell is 0
    ("power_base", "=SUM(POWER({2;3}, 2))", 13),
    ("power_exp", "=SUM(POWER(2, {0;1;10}))", 1027),
    ("exp_const", "=SUM(EXP({0;1}))", 1 + math.e),
    ("ln_sequence", "=SUM(LN(SEQUENCE(2)))", math.log(2)),
    ("log10_const", "=SUM(LOG10({1;10;100}))", 3),
    ("log_base", "=SUM(LOG({8;4}, 2))", 5),
    ("sin_sequence", "=SUM(SIN(SEQUENCE(3)))", SIN123),                # Python: sin 1 + sin 2 + sin 3
    ("cos_zeros", "=SUM(COS({0;0}))", 2),
    ("degrees_const", "=SUM(DEGREES({0;3.141592653589793}))", 180),
    ("value_const", '=SUM(VALUE({"1";"2.5"}))', 3.5),
    ("trim_const", '=SUM(--TRIM({" 1 ";"2"}))', 3),
    ("find_const", '=SUM(FIND("a", {"abc";"bca"}))', 4),               # 1 + 3
    ("search_const", '=SUM(SEARCH("A", {"abc";"bca"}))', 4),
    ("rept_counts", '=SUM(LEN(REPT("ab", {0;1;3})))', 8),
    ("rept_longest", '=SUM(LEN(REPT("a", {32767;1})))', 32768),        # 32,767 characters is Excel's longest text
    ("left_const", '=SUM(LEN(LEFT({"hello";"hi"}, 3)))', 5),
    ("mid_const", '=SUM(LEN(MID({"hello";"hi"}, 2, 10)))', 5),         # "ello" and "i"
    ("right_counts", '=SUM(LEN(RIGHT("hello", {1;2;3})))', 6),
    ("substitute_const", '=SUM(LEN(SUBSTITUTE({"aaa";"aba"}, "a", "")))', 1),
    ("replace_const", '=SUM(LEN(REPLACE({"abc";"de"}, 1, 1, "XY")))', 7),  # "XYbc" and "XYe"
    ("concatenate_items", '=SUM(LEN(CONCATENATE({"a";"bc"}, "x")))', 5),  # "ax" and "bcx": one text per item
    ("concatenate_rows", '=ROWS(CONCATENATE({"a";"bc"}, "x"))', 2),
    ("text_const", '=SUM(LEN(TEXT({1;22}, "000")))', 6),
    ("text_round", '=SUM(--TEXT({1.5;2.25}, "0.0"))', 3.8),            # "1.5" and "2.3", half away from zero
    ("n_row", "=SUM(N({1,2}))", 3),
    ("isnumber_row", '=SUMPRODUCT(--ISNUMBER({1,"a",3}))', 2),
    ("istext_col", "=SUMPRODUCT(--ISTEXT(t.t))", 8),
    ("isblank_gap", "=SUMPRODUCT(--ISBLANK(n.v))", 1),
    ("islogical_row", '=SUMPRODUCT(--ISLOGICAL({TRUE,1,"TRUE"}))', 1),
    ("isnumber_index", b("INDEX(ISNUMBER({1,2}), 1)"), 1),
    # Excel pairs a row and a column by row and column (a 2-by-2 table each): a function of one value as an operator
    ("round_row_col", "=SUM(ROUND({1.25,2.75}, {0;1}))", 8.1),         # 1, 3 / 1.3, 2.8
    ("mod_row_col", "=SUM(MOD({5,7}, {2;3}))", 5),                     # 1, 1 / 2, 1
    ("power_row_col", "=SUM(POWER({2,3}, {1;2}))", 18),                # 2, 3 / 4, 9
    ("concat_row_col", '=SUM(LEN({"a","bb"} & {"x";"yy"}))', 12),     # ax bbx / ayy bbyy
    ("mod_lengths", "=SUM(MOD({1;2;3}, {2;3}))", "#N/A"),              # past the shorter, #N/A
    # An item in error: Excel keeps it in its item
    ("iferror_item", "=SUM(IFERROR(SQRT({4;-1}), 0))", 2),
    ("isnumber_find", '=SUMPRODUCT(--ISNUMBER(FIND("B", UPPER(t.t))))', 3),
    ("iserror_item", "=SUMPRODUCT(--ISERROR(SQRT({4;-1})))", 1),
    ("iferror_div", "=SUM(IFERROR(1/{1;0}, 0))", 1),
    ("sum_error_item", "=SUM(SQRT({4;-1}))", "#NUM!"),
    ("len_empty_filter", '=SUM(LEN(FILTER({"a";"b"}, {FALSE;FALSE})))', "#CALC!"),

    # ── 2. ISNONTEXT and ISERR ──
    ("isnontext_num", b("ISNONTEXT(5)"), 1),
    ("isnontext_text", b('ISNONTEXT("a")'), 0),
    ("isnontext_empty_text", b('ISNONTEXT("")'), 0),                   # "" is text
    ("isnontext_true", b("ISNONTEXT(TRUE)"), 1),
    ("isnontext_div0", b("ISNONTEXT(1/0)"), 1),                        # an error is not text
    ("isnontext_na", b("ISNONTEXT(NA())"), 1),
    ("isnontext_empty_cell", b("ISNONTEXT(INDEX(n.v, 2))"), 1),
    ("isnontext_text_cell_empty", b("ISNONTEXT(INDEX(w.s, 2))"), 0),   # a cell holding ""
    ("isnontext_date", b("ISNONTEXT(DATE(2024, 1, 1))"), 1),
    ("isnontext_date_cell", b("ISNONTEXT(INDEX(g.d, 1))"), 1),
    ("isnontext_numtext", b('ISNONTEXT("1")'), 0),
    ("isnontext_text_col", "=SUMPRODUCT(--ISNONTEXT(t.t))", 0),
    ("isnontext_gap_col", "=SUMPRODUCT(--ISNONTEXT(n.v))", 3),
    ("isnontext_row", '=SUMPRODUCT(--ISNONTEXT({1,"a",TRUE}))', 2),
    ("iserr_na", b("ISERR(NA())"), 0),
    ("iserr_div0", b("ISERR(1/0)"), 1),
    ("iserr_num", b("ISERR(5)"), 0),
    ("iserr_text", b('ISERR("a")'), 0),
    ("iserr_ref", b("ISERR(INDEX(d.a, 9))"), 1),                       # #REF!
    ("iserr_value", b('ISERR(VALUE("x"))'), 1),
    ("iserr_match", b("ISERR(MATCH(99, d.a, 0))"), 0),                 # #N/A
    ("iserr_sqrt", b("ISERR(SQRT(-1))"), 1),
    ("iserr_empty_cell", b("ISERR(INDEX(n.v, 2))"), 0),
    ("iserr_row", "=SUMPRODUCT(--ISERR({1,2}))", 0),

    # ── 3. INDEX row 0, LET of a column, ROW/COLUMN of INDEX and OFFSET, OFFSET's block, INDIRECT ──
    # d: a 10..50, b 1..5, c, k = b*2 in columns A to D, rows 2 to 6 below a header
    ("row_index0_max", "=MAX(ROW(INDEX(d.a, 0)))", 5),                 # Excel's 6, less the header
    ("row_index0_min", "=MIN(ROW(INDEX(d.a, 0)))", 1),
    ("rows_index0", "=ROWS(INDEX(d.a, 0))", 5),
    ("sum_index0", "=SUM(INDEX(d.a, 0))", 150),                        # INDEX's page: row 0 is the whole column
    ("sum_index0_col1", "=SUM(INDEX(d.a, 0, 1))", 150),
    ("column_index0", "=COLUMN(INDEX(d.b, 0))", 2),
    ("column_col", "=COLUMN(d.c)", 3),
    ("let_column", "=LET(r, d.b, COLUMN(r))", 2),
    ("let_rows", "=LET(r, d.a, ROWS(r))", 5),
    ("let_offset", "=LET(r, d.a, SUM(OFFSET(r, 1, 0)))", 140),
    ("let_row", "=LET(r, d.b, MAX(ROW(r)))", 5),
    ("row_index3", "=ROW(INDEX(d.a, 3))", 3),                          # Excel's 4, less the header
    ("row_index_k", "=MAX(ROW(INDEX(d.k, 0)))", 5),
    ("row_offset", "=ROW(OFFSET(d.a, 2, 0, 1, 1))", 3),
    ("column_offset", "=COLUMN(OFFSET(d.a, 0, 2, 1, 1))", 3),
    ("column_offset_k", "=COLUMN(OFFSET(d.a, 0, 3))", 4),
    ("offset_across", "=SUM(OFFSET(d.a, 0, 1))", 15),
    ("offset_down", "=SUM(OFFSET(d.a, 1, 0))", 140),                   # A3:A7, the cell below empty
    ("offset_height2", "=SUM(OFFSET(d.a, 0, 0, 2))", 30),
    ("offset_down_height2", "=SUM(OFFSET(d.a, 1, 0, 2))", 50),
    ("offset_height0", "=SUM(OFFSET(d.a, 0, 0, 0))", "#REF!"),
    ("offset_width0", "=SUM(OFFSET(d.a, 0, 0, 1, 0))", "#REF!"),
    ("offset_left", "=SUM(OFFSET(d.a, 0, -1))", "#REF!"),
    ("offset_up_header", "=SUM(OFFSET(d.a, -1, 0))", 100),             # A1:A5: the header's text left out by SUM
    ("offset_above_sheet", "=SUM(OFFSET(d.a, -2, 0))", "#REF!"),
    ("offset_neg_height", "=SUM(OFFSET(d.a, 4, 0, -2))", 90),          # the maintainer's Excel: counts up, A5:A6
    ("offset_block_rows", "=ROWS(OFFSET(d.a, 0, 0, 3, 2))", 3),
    ("offset_block_cols", "=COLUMNS(OFFSET(d.a, 0, 0, 3, 2))", 2),
    ("offset_block_sum", "=SUM(OFFSET(d.a, 0, 0, 3, 2))", 66),         # 10+20+30 + 1+2+3
    ("offset_back_left", "=SUM(OFFSET(d.b, 0, -1, 1, 1))", 10),
    ("offset_one_cell", "=OFFSET(d.a, 2, 0, 1, 1) + 0", 30),
    ("offset_formula_col", "=SUM(OFFSET(d.k, 0, 0))", 30),
    ("offset_to_formula_col", "=SUM(OFFSET(d.a, 0, 3))", 30),
    ("offset_past_cols", "=SUM(OFFSET(d.a, 0, 4))", 0),                # column E, empty
    ("offset_past_rows", "=SUM(OFFSET(d.a, 5, 0))", 0),
    ("offset_count", "=COUNT(OFFSET(d.a, 1, 0))", 4),
    ("offset_counta", "=COUNTA(OFFSET(d.a, 1, 0))", 4),
    ("offset_countblank", "=COUNTBLANK(OFFSET(d.a, 1, 0))", 1),
    ("offset_average", "=AVERAGE(OFFSET(d.a, 1, 0))", 35),             # the empty cell left out
    ("indirect_formula_col", '=SUM(INDIRECT("d.k"))', 30),
    ("indirect_built", '=SUM(INDIRECT("d." & "a"))', 150),
    ("indirect_formula_scalar", '=INDIRECT("inp.calc") + 0', 20),
    ("indirect_rows", '=ROWS(INDIRECT("d.k"))', 5),
    ("index_past", "=INDEX(d.a, 6)", "#REF!"),
    ("index_negative", "=INDEX(d.a, -1)", "#VALUE!"),
    ("row_filter", "=SUMPRODUCT((ROW(d.a) > 2) * d.a)", 120),          # rows 3 to 5 of the table

    # ── 4. ACCRINT, calc_method; each figure par * rate / freq * days / (360 / freq) on 30/360 ──
    ("accrint_page", "=ACCRINT(DATE(2008,3,1), DATE(2008,8,31), DATE(2008,5,1), 0.1, 1000, 2, 0)", 16.666666666666668),  # Excel's page: 60/180 * 50
    ("accrint_page_true", "=ACCRINT(DATE(2008,4,5), DATE(2008,8,31), DATE(2008,5,1), 0.1, 1000, 2, 0, TRUE)", 50 * 26 / 180),  # Excel's page 7.2222
    ("accrint_page_false", "=ACCRINT(DATE(2008,3,5), DATE(2008,8,31), DATE(2008,5,1), 0.1, 1000, 2, 0, FALSE)", 50 * 56 / 180),  # Excel's page 15.5556: before first_interest, from issue
    # calc_method FALSE once settlement is past first_interest. Written first from Excel's
    # page (FALSE accrues from first_interest), which gives 8.3333 for accrint_false_after;
    # corrected to TRUE's figure, from issue, because Excel for iOS MEASURED (the maintainer,
    # 2026-12-16, recorded in features.yaml F-ACCRINT-CALC-METHOD's built: line) that FALSE
    # gives TRUE's figure in five cases past first_interest (150 both ways two periods past;
    # 58.15217 for issue 2008-03-01, first_interest 2008-09-01, settlement 2008-10-01, basis 1),
    # and a measurement decides over the page (docs/SESSIONS.md, Auditing).
    # issue 2008-03-01, first_interest 2008-09-01, settlement 2008-10-01: 30/360 days 180 + 30
    ("accrint_false_after", "=ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2008,10,1), 0.1, 1000, 2, 0, FALSE)", 50 * 210 / 180),
    ("accrint_true_after", "=ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2008,10,1), 0.1, 1000, 2, 0, TRUE)", 50 * 210 / 180),
    ("accrint_omitted_after", "=ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2008,10,1), 0.1, 1000, 2, 0)", 50 * 210 / 180),
    ("accrint_zero_after", "=ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2008,10,1), 0.1, 1000, 2, 0, 0)", 50 * 210 / 180),  # 0 is FALSE
    ("accrint_one_after", "=ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2008,10,1), 0.1, 1000, 2, 0, 1)", 50 * 210 / 180),
    ("accrint_two_after", "=ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2008,10,1), 0.1, 1000, 2, 0, 2)", 50 * 210 / 180),  # any number not 0 is TRUE
    # settlement on first_interest is not later than it: calc_method does not apply, from issue
    ("accrint_false_on_first", "=ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2008,9,1), 0.1, 1000, 2, 0, FALSE)", 50),
    # actual/360: 30 days of 180; from issue 184 + 30 days
    ("accrint_false_b2", "=ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2008,10,1), 0.1, 1000, 2, 2, FALSE)", 50 * 214 / 180),
    ("accrint_true_b2", "=ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2008,10,1), 0.1, 1000, 2, 2, TRUE)", 50 * 214 / 180),
    ("accrint_false_b3", "=ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2008,10,1), 0.1, 1000, 2, 3, FALSE)", 50 * (184 + 30) / 182.5),
    # settlement 2009-04-01, two periods past: 30/360 from 2008-09-01 is 210 days, from issue 390
    ("accrint_false_two_periods", "=ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2009,4,1), 0.1, 1000, 2, 0, FALSE)", 50 * 390 / 180),
    ("accrint_true_two_periods", "=ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2009,4,1), 0.1, 1000, 2, 0, TRUE)", 50 * 390 / 180),
    # quarterly: 500 * 0.06 / 4 = 7.5 a quarter of 90 days; 4/15 to 11/20 is 215 days, 1/15 to 11/20 305
    ("accrint_q_false", "=ACCRINT(DATE(2023,1,15), DATE(2023,4,15), DATE(2023,11,20), 0.06, 500, 4, 0, FALSE)", 7.5 * 305 / 90),
    ("accrint_q_true", "=ACCRINT(DATE(2023,1,15), DATE(2023,4,15), DATE(2023,11,20), 0.06, 500, 4, 0, TRUE)", 7.5 * 305 / 90),
    # annual: 50 a year of 360 days; 2021-01-01 to 2021-07-01 is 180 days, from 2020-01-01 540
    ("accrint_annual_false", "=ACCRINT(DATE(2020,1,1), DATE(2021,1,1), DATE(2021,7,1), 0.05, 1000, 1, 0, FALSE)", 75),
    ("accrint_annual_true", "=ACCRINT(DATE(2020,1,1), DATE(2021,1,1), DATE(2021,7,1), 0.05, 1000, 1, 0, TRUE)", 75),
    # basis 4 (European 30/360): 9/1 to 10/31 is 30 + 29 = 59 days, from 3/1 239
    ("accrint_false_b4", "=ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2008,10,31), 0.1, 1000, 2, 4, FALSE)", 50 * 239 / 180),
    ("accrint_true_b4", "=ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2008,10,31), 0.1, 1000, 2, 4, TRUE)", 50 * 239 / 180),
    ("accrint_false_settle_before_issue", "=ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2008,2,1), 0.1, 1000, 2, 0, FALSE)", "#NUM!"),
    ("accrint_false_rate0", "=ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2008,10,1), 0, 1000, 2, 0, FALSE)", "#NUM!"),
    ("accrint_false_freq3", "=ACCRINT(DATE(2008,3,1), DATE(2008,9,1), DATE(2008,10,1), 0.1, 1000, 3, 0, FALSE)", "#NUM!"),

    # ── 5. COUNTUNIQUE (against Excel's ROWS(UNIQUE(..))), UNIQUE's case, ISFORMULA of a LET name ──
    ("countunique_num_text", '=COUNTUNIQUE({1;"1"})', 2),
    ("countunique_case", '=COUNTUNIQUE({"a";"A"})', 1),
    ("countunique_col", "=COUNTUNIQUE(t.t)", 3),
    ("countunique_nums", "=COUNTUNIQUE({1;1;2})", 2),
    ("countunique_true_one", "=COUNTUNIQUE({TRUE;1})", 2),
    ("countunique_accents", '=COUNTUNIQUE({"é";"É"})', 1),            # Excel's case ignores the accent's case too
    ("countunique_args", "=COUNTUNIQUE(1, 1, 2)", 2),
    ("unique_rows_col", "=ROWS(UNIQUE(t.t))", 3),
    ("unique_first_spelling", b('EXACT(INDEX(UNIQUE(t.t), 2), "A")'), 1),  # b, A, c: A met before a
    ("unique_first_upper", b('EXACT(INDEX(UNIQUE({"B";"b";"a"}), 1), "B")'), 1),
    # EXACT is unknown to Forge (exact_col): FIND tells the case too
    ("unique_first_spelling_find", b('ISNUMBER(FIND("A", INDEX(UNIQUE(t.t), 2)))'), 1),
    ("unique_first_upper_find", b('ISNUMBER(FIND("B", INDEX(UNIQUE({"B";"b";"a"}), 1)))'), 1),
    ("unique_accents", '=ROWS(UNIQUE({"é";"É"}))', 1),
    ("unique_num_text", '=ROWS(UNIQUE({1;"1";1}))', 2),
    ("isformula_let_value", b("LET(calc, 5, ISFORMULA(calc))"), "#VALUE!"),
    ("isformula_let_formula", b("LET(r, inp.calc, ISFORMULA(r))"), 1),
    ("isformula_let_input", b("LET(r, inp.price, ISFORMULA(r))"), 0),

    # ── 6. Array shapes ──
    ("rows_row", "=ROWS({1,2,3})", 1),
    ("columns_row", "=COLUMNS({1,2,3})", 3),
    ("rows_sequence", "=ROWS(SEQUENCE(2, 3))", 2),
    ("columns_sequence", "=COLUMNS(SEQUENCE(1, 4))", 4),
    ("sequence_by_rows", "=INDEX(SEQUENCE(2, 3), 2, 1)", 4),
    ("sequence_by_rows_2", "=INDEX(SEQUENCE(2, 3), 1, 3)", 3),
    ("sequence_step", "=INDEX(SEQUENCE(3, 2, 10, 5), 3, 2)", 35),      # 10 15 / 20 25 / 30 35
    ("index_row_times", "=INDEX({1,2,3} * 2, 1, 3)", 6),
    ("index_row_negate", "=INDEX(-{1,2,3}, 1, 2)", -2),
    ("index_let_row", "=LET(x, {1,2,3}, INDEX(x, 1, 3))", 3),
    ("index_row_one_arg", "=INDEX({1,2,3}, 2)", 2),                    # one row: the number picks the column
    ("index_row_past", "=INDEX({1,2,3}, 1, 4)", "#REF!"),
    ("index_table_row", "=SUM(INDEX(SEQUENCE(2, 3), 2))", 15),         # the whole second row: 4 + 5 + 6
    ("index_table_col", "=SUM(INDEX(SEQUENCE(2, 3), 0, 2))", 7),       # 2 + 5
    ("unique_row", "=SUM(UNIQUE({1,2,1}))", 4),
    ("unique_row_by_col", "=SUM(UNIQUE({1,2,1}, TRUE))", 3),
    ("sort_row", "=INDEX(SORT({3,1,2}), 1)", 3),                       # one row: nothing to sort
    ("sort_row_by_col", "=INDEX(SORT({3,1,2}, 1, 1, TRUE), 1)", 1),
    ("filter_cols", "=COLUMNS(FILTER({1,2,3,4}, {1,0,1,0}))", 2),
    ("filter_cols_sum", "=SUM(FILTER({1,2,3,4}, {1,0,1,0}))", 4),
    ("filter_wrong_shape", "=SUM(FILTER({1,2,3}, {1;0;1}))", "#VALUE!"),
    ("sumproduct_shapes", "=SUMPRODUCT({1,2,3}, {1;2;3})", "#VALUE!"),
    ("sumproduct_rows", "=SUMPRODUCT({1,2,3}, {4,5,6})", 32),
    ("seq_times_seq", "=SUM(SEQUENCE(2, 3) * SEQUENCE(3, 2))", "#N/A"),
    ("seq_times_row", "=SUM(SEQUENCE(2, 3) * {1,0,1})", 14),
    ("seq_times_col", "=SUM(SEQUENCE(2, 3) * {1;2})", 36),             # 6 + 2 * 15
    ("row_plus_col", "=SUM({1,2,3} + {10;20;30})", 198),
    ("row_times_col", "=SUM({1,2} * {1;2;3})", 18),
    ("row_times_col_rows", "=ROWS({1,2} * {1;2;3})", 3),
    ("row_times_col_cols", "=COLUMNS({1,2} * {1;2;3})", 2),
    ("row_plus_short_row", "=SUM({1,2,3} + {10,20})", "#N/A"),
    ("sort_types_1", '=INDEX(SORT({"b";2;TRUE;1;"a";FALSE}), 1)', 1),
    ("sort_types_2", '=INDEX(SORT({"b";2;TRUE;1;"a";FALSE}), 2)', 2),
    ("sort_types_3", b('INDEX(SORT({"b";2;TRUE;1;"a";FALSE}), 3) = "a"'), 1),
    ("sort_types_4", b('INDEX(SORT({"b";2;TRUE;1;"a";FALSE}), 4) = "b"'), 1),
    ("sort_types_5", b('ISLOGICAL(INDEX(SORT({"b";2;TRUE;1;"a";FALSE}), 5))'), 1),
    ("sort_types_5_false", b('NOT(INDEX(SORT({"b";2;TRUE;1;"a";FALSE}), 5))'), 1),
    ("sort_types_6", b('INDEX(SORT({"b";2;TRUE;1;"a";FALSE}), 6)'), 1),
    ("sort_desc_types", '=INDEX(SORT({1;"a";TRUE}, 1, -1), 3)', 1),    # TRUE, a, 1
    ("sort_types_rows", '=ROWS(SORT({TRUE;"a";1;FALSE}))', 4),
    ("sort_types_true_last", b('AND(ISLOGICAL(INDEX(SORT({TRUE;"a";1;FALSE}), 4)), INDEX(SORT({TRUE;"a";1;FALSE}), 4))'), 1),
    ("sort_text_rows", "=ROWS(SORT(t.t))", 8),
    ("sort_text_first", b('INDEX(SORT(t.t), 1) = "a"'), 1),
    ("sort_text_last", b('INDEX(SORT(t.t), 8) = "c"'), 1),
    ("sort_gap_rows", "=ROWS(SORT(n.v))", 3),
    ("sort_gap_order", "=INDEX(SORT(n.v), 2)", 3),                     # 1, 3, then the empty cell
    ("unique_gap_counta", "=COUNTA(UNIQUE(n.v))", 3),                  # the empty cell comes back as 0
    ("unique_gap_sum", "=SUM(UNIQUE(n.v))", 4),

    # ── 7. Comparisons: numbers < text < FALSE < TRUE, text without case ──
    ("true_gt_100", "=TRUE > 100", 1),
    ("false_gt_big", "=FALSE > 1E300", 1),
    ("text_gt_num", '="2" > 2', 1),
    ("text_order", '="10" < "9"', 1),
    ("text_case_order", '="a" < "B"', 1),
    ("false_lt_true", "=FALSE < TRUE", 1),
    ("text_lt_false", '="z" < FALSE', 1),
    ("text_no_case_gt", '="abc" > "ABC"', 0),
    ("text_no_case_eq", '="abc" = "ABC"', 1),
    ("text_le_case", '="A" <= "a"', 1),
    ("empty_text_lt", '="" < "a"', 1),
    ("prefix_lt", '="a" < "aa"', 1),
    ("neg_lt_empty_text", '=-1 < ""', 1),
    ("big_lt_text", '=1E300 < ""', 1),
    ("date_lt_text", '=DATE(2024, 1, 1) < "a"', 1),
    ("true_ne_one", "=TRUE = 1", 0),
    ("empty_eq_zero", "=INDEX(n.v, 2) = 0", 1),
    ("empty_eq_text", '=INDEX(n.v, 2) = ""', 1),
    ("empty_eq_false", "=INDEX(n.v, 2) = FALSE", 1),
    ("empty_lt_one", "=INDEX(n.v, 2) < 1", 1),
    ("empty_gt_neg", "=INDEX(n.v, 2) > -1", 1),
    ("empty_lt_text", '=INDEX(n.v, 2) < "a"', 1),
    ("empty_lt_true", "=INDEX(n.v, 2) < TRUE", 1),
    ("col_gt_text", '=SUMPRODUCT(--(t.t > "b"))', 2),                 # c, C
    ("col_ge_text", '=SUMPRODUCT(--(t.t >= "b"))', 5),                # b, B, c, b, C
    ("array_gt_zero", '=SUMPRODUCT(--({1,"1",TRUE} > 0))', 3),
    ("array_eq_text", '=SUMPRODUCT(--({1;"1";TRUE} = "1"))', 1),
    ("numtext_col_gt", '=SUMPRODUCT(--(d.a > "1"))', 0),              # every number below every text

    # ── 8. AND, OR, XOR of dates; DATE before 1900-03-01; YEAR, MONTH, DAY below 61 ──
    ("and_dates", b("AND(g.d)"), 1),
    ("or_dates", b("OR(g.d)"), 1),
    ("xor_dates", b("XOR(g.d)"), 0),                                   # two TRUE
    ("xor_one_date", b("XOR(h.d)"), 1),
    ("and_dates_false", b("AND(g.d, FALSE)"), 0),
    ("date_1", "=DATE(1900, 1, 1)", 1),
    ("date_59", "=DATE(1900, 2, 28)", 59),
    ("date_60", "=DATE(1900, 2, 29)", 60),
    ("date_61", "=DATE(1900, 3, 1)", 61),
    ("date_mar0", "=DATE(1900, 3, 0)", 60),                            # the day before March 1st
    ("date_feb30", "=DATE(1900, 2, 30)", 61),                          # DATE(1900, 2, 1) + 29
    ("date_jan0", "=DATE(1900, 1, 0)", 0),
    ("date_jan_neg", "=DATE(1900, 1, -1)", "#NUM!"),
    ("date_month0", "=DATE(1900, 0, 1)", "#NUM!"),                     # December 1899, before day 0
    ("date_year_1899", "=DATE(1899, 12, 31)", 693962),                 # DATE's page: 1900 added, 3799-12-31
    ("year_0", "=YEAR(0)", 1900),
    ("month_0", "=MONTH(0)", 1),
    ("day_0", "=DAY(0)", 0),                                           # Excel shows day 0 as 1900-01-00
    ("day_1", "=DAY(1)", 1),
    ("day_59", "=DAY(59)", 28),
    ("day_60", "=DAY(60)", 29),
    ("month_60", "=MONTH(60)", 2),
    ("year_60", "=YEAR(60)", 1900),
    ("day_61", "=DAY(61)", 1),
    ("month_61", "=MONTH(61)", 3),
    ("day_31", "=DAY(31)", 31),
    ("month_32", "=MONTH(32)", 2),
    ("weekday_61", "=WEEKDAY(61)", 5),                                 # 1900-03-01 was a Thursday
    ("weekday_1", "=WEEKDAY(1)", 1),                                   # Excel's 1900-01-01 is a Sunday (its day 60 shifts it)
    ("weekday_59", "=WEEKDAY(59)", 3),                                 # MOD(59 - 1, 7) + 1, as for serial 61
    ("weekday_60", "=WEEKDAY(60)", 4),                                 # Excel's 29 February 1900, a Wednesday to it
    ("weekday_1_type2", "=WEEKDAY(1, 2)", 7),                          # Excel's Sunday, Monday = 1 counting
    ("text_jan1", b('TEXT(1, "yyyy-mm-dd") = "1900-01-01"'), 1),
    ("text_59", b('TEXT(59, "yyyy-mm-dd") = "1900-02-28"'), 1),
    ("text_61", b('TEXT(61, "yyyy-mm-dd") = "1900-03-01"'), 1),
    ("text_day0", b('TEXT(0, "yyyy-mm-dd") = "1900-01-00"'), 1),        # Excel shows day 0 as 1900-01-00
    ("datevalue_feb29", '=DATEVALUE("1900-02-29")', 60),               # Excel takes its 29 February 1900
    ("datevalue_jan1", '=DATEVALUE("1900-01-01")', 1),
    ("datetext_plus", '="1900-02-29" + 0', 60),
    ("datetext_jan1", '="1900-01-01" + 0', 1),                         # date text in arithmetic is its serial
    ("datetext_feb28", '="1900-02-28" + 0', 59),
    ("value_datetext_jan1", '=VALUE("1900-01-01")', 1),
    ("days_before_march", "=DAYS(DATE(1900, 3, 1), DATE(1900, 1, 1))", 60),  # DAYS's page: end_date - start_date, 61 - 1
    ("edate_1", "=EDATE(1, 1)", 32),                                   # 1900-02-01
    ("isnumber_date_1", b("ISNUMBER(DATE(1900, 1, 1))"), 1),
    ("date_diff_feb", "=DATE(1900, 3, 1) - DATE(1900, 2, 28)", 2),
    ("text_feb29", b('TEXT(DATE(1900, 2, 29), "yyyy-mm-dd") = "1900-02-29"'), 1),

    # ── 9. XMATCH and XLOOKUP's closest matches ──
    ("xmatch_logical_smaller", "=XMATCH(1.5, {TRUE, 0.5}, -1)", 2),
    ("xlookup_logical_smaller", "=XLOOKUP(1.5, {TRUE, 0.5}, {10, 20}, -9, -1)", 20),
    ("xmatch_logical_larger", "=XMATCH(1.5, {TRUE, 0.5, 2}, 1)", 3),
    # Written first as #N/A (a logical is no number to a closest match); corrected by the audit lane:
    # the maintainer's Excel gives XMATCH(10,{1,"z",TRUE},1) 2 (excel_asked.py row 56), so a next larger
    # item of another kind counts, by Excel's order of types, and FALSE is the smallest item above 0.7
    ("xmatch_only_logicals", "=XMATCH(0.7, {TRUE, FALSE}, 1)", 2),
    ("xmatch_text_smaller", '=XMATCH("bb", {"a", "c", "b"}, -1)', 3),
    ("xmatch_text_larger", '=XMATCH("bb", {"a", "c", "b"}, 1)', 2),
    ("xmatch_text_larger_case", '=XMATCH("BB", {"a", "c", "b"}, 1)', 2),
    ("xmatch_text_exact_case", '=XMATCH("B", {"a", "b", "c"}, 0)', 2),
    ("xmatch_text_none_larger", '=XMATCH("zz", {"a", "c"}, 1)', "#N/A"),
    ("xmatch_text_none_smaller", '=XMATCH("0", {"a", "c"}, -1)', "#N/A"),
    ("xmatch_num_among_text", '=XMATCH(5, {"a", "c"}, -1)', "#N/A"),
    ("xmatch_empty_closest", "=XMATCH(1, FILTER({1, 2}, {FALSE, FALSE}), -1)", "#CALC!"),
    ("xmatch_empty_exact", "=XMATCH(1, FILTER({1, 2}, {FALSE, FALSE}))", "#CALC!"),
    ("xlookup_text_case", '=XLOOKUP("b", {"A", "B", "C"}, {1, 2, 3})', 2),
    ("xmatch_num_smaller", "=XMATCH(2.5, {1, 2, 3}, -1)", 2),
    ("xmatch_num_larger", "=XMATCH(2.5, {1, 2, 3}, 1)", 3),
    ("xmatch_unsorted_smaller", "=XMATCH(2.5, {3, 1, 2}, -1)", 3),
    ("xmatch_from_last", "=XMATCH(2, {1, 2, 2}, 0, -1)", 3),
    ("xlookup_text_smaller", '=XLOOKUP("Bz", {"a", "b", "c"}, {1, 2, 3}, -9, -1)', 2),
    ("xmatch_col_text", '=XMATCH("B", t.t)', 1),                       # b is met first, case ignored
]

# A difference from Excel's figure that an item already holds
HELD = {
    "countunique_args": "E-COUNTUNIQUE-ARGUMENTS",
    "unique_row_by_col": "F-UNIQUE-SORT-BY-COLUMN",
    "sort_row_by_col": "F-UNIQUE-SORT-BY-COLUMN",
    "sort_desc_types": "F-FILTER-SORT-UNIQUE-ARGUMENTS",
    "exact_col": "F-EXACT-AND-DATEVALUE", "unique_first_spelling": "F-EXACT-AND-DATEVALUE",
    "unique_first_upper": "F-EXACT-AND-DATEVALUE", "datevalue_feb29": "F-EXACT-AND-DATEVALUE",
    "datevalue_jan1": "F-EXACT-AND-DATEVALUE",
    "datetext_jan1": "E-DATE-TEXT-BEFORE-MARCH-1900", "datetext_feb28": "E-DATE-TEXT-BEFORE-MARCH-1900",
    "value_datetext_jan1": "E-DATE-TEXT-BEFORE-MARCH-1900",
}

# A difference from Excel's figure that a done item decided on purpose: not held,
# listed so the report says so (E-SERIALS-BEFORE-MARCH-1900-ELSEWHERE's how:, 2026-12-15:
# "weekdays are the calendar's ... 1900-01-01 a Monday (Excel's Sunday)", "0 is
# 1899-12-31 (Excel's 1900-01-00), and 60 ... no day (#NUM!)")
SERIALS = "E-SERIALS-BEFORE-MARCH-1900-ELSEWHERE (done) chose the calendar over Excel"
DECIDED = {cid: SERIALS for cid in ("weekday_1", "weekday_59", "weekday_60", "weekday_1_type2", "text_day0",
                                    "text_feb29", "datetext_plus", "days_before_march")}
# A block wider than one column: Forge has no two-dimensional values (ADR-064, decided), and refuses
# it naming the columns to sum one by one
DECIDED["offset_block_sum"] = "ADR-064 (decided): no two-dimensional values"

# LibreOffice is no judge of these: why
LOGICAL = "LibreOffice has no logical type"
JUDGE_OFF = {
    "len_logicals": LOGICAL, "abs_logicals": LOGICAL, "islogical_row": LOGICAL, "isnontext_true": LOGICAL,
    "isnontext_row": LOGICAL,
    "true_gt_100": LOGICAL, "false_gt_big": LOGICAL, "false_lt_true": LOGICAL, "text_lt_false": LOGICAL,
    "true_ne_one": LOGICAL, "empty_eq_false": LOGICAL, "empty_lt_true": LOGICAL, "array_gt_zero": LOGICAL,
    "array_eq_text": LOGICAL, "countunique_true_one": LOGICAL,
    "sort_types_1": LOGICAL, "sort_types_2": LOGICAL, "sort_types_3": LOGICAL, "sort_types_4": LOGICAL,
    "sort_types_5": LOGICAL, "sort_types_5_false": LOGICAL, "sort_types_6": LOGICAL, "sort_desc_types": LOGICAL,
    "xmatch_logical_smaller": LOGICAL, "xlookup_logical_smaller": LOGICAL, "xmatch_logical_larger": LOGICAL,
    "xmatch_only_logicals": LOGICAL, "sort_types_true_last": LOGICAL,
    "offset_neg_height": "LibreOffice gives #N/A for a negative height; the maintainer's Excel counts up",
    "unique_num_text": "LibreOffice's UNIQUE takes 1 and \"1\" for one value (Excel for iPhone gives 2, rc50.py)",
    "seq_times_seq": "LibreOffice pairs arrays of other shapes where Excel gives #N/A past an array's end",
    "row_plus_short_row": "as seq_times_seq",
    "unique_gap_counta": "LibreOffice's UNIQUE gives the empty cell back empty, which COUNTA leaves out",
    "datetext_jan1": "as datetext_plus", "value_datetext_jan1": "as datetext_plus", "datetext_feb28": "as datetext_plus",
    "datetext_plus": "LibreOffice's day 1 is 1899-12-31 and it has no 29 February 1900",
}
for cid, f, _ in CASES:
    if "ROW(" in f.replace("ROWS(", ""):
        JUDGE_OFF[cid] = "Forge's ROW counts a table's first row as 1; Excel's is one more on the export layout"
    if f.startswith("=ACCRINT") or "COUNTUNIQUE" in f or "INDIRECT" in f:
        JUDGE_OFF.setdefault(cid, "ACCRINT: LibreOffice takes no calc_method and sums the span at once (finedge.py); "
                                  "COUNTUNIQUE is Forge's own; INDIRECT names a table column")
    if re.search(r"DATE\(1900|DAY\(|MONTH\(|YEAR\(|WEEKDAY\(|DATE\(1899|TEXT\(\d|DATEVALUE|EDATE", f):
        JUDGE_OFF.setdefault(cid, "LibreOffice's day 1 is 1899-12-31 and it has no 29 February 1900")


def lo_formula(formula):
    f = formula
    for name in sorted(LO_NAMES, key=len, reverse=True):
        f = re.sub(r"(?<![\w.])" + re.escape(name) + r"(?![\w.])", LO_NAMES[name], f)
    for fn in ("UNIQUE", "FILTER", "SORT", "XOR", "SEQUENCE", "XMATCH", "XLOOKUP", "ISFORMULA", "DAYS"):
        prefix = "_xlfn._xlws." if fn in ("FILTER", "SORT") else "_xlfn."
        f = re.sub(r"(?<![\w.])" + re.escape(fn) + r"\(", prefix + fn + "(", f)
    return f


def lo_data(wb):
    sheets = {
        "s": {"A": [10], "B": ["=A2*2"]},
        "d": {"A": [10, 20, 30, 40, 50], "B": [1, 2, 3, 4, 5], "C": [-1.5, 2.5, 0, 7, -3],
              "D": [f"=B{r}*2" for r in range(2, 7)]},
        "t": {"A": ["b", "A", "a", "B", "c", "b", "C", "a"]},
        "n": {"A": [1, None, 3]},
        "g": {"A": ["=DATE(2024,1,15)", "=DATE(2024,3,1)"]},
        "h": {"A": ["=DATE(2024,1,15)"]},
        "w": {"A": ["ab", '=""', "x"]},
    }
    heads = {"s": "price calc", "d": "a b c k", "t": "t", "n": "v", "g": "d", "h": "d", "w": "s"}
    for name, cols in sheets.items():
        ws = wb.create_sheet(name)
        for letter, head in zip("ABCD", heads[name].split()):
            ws[f"{letter}1"] = head
        for letter, vals in cols.items():
            for r, v in enumerate(vals, 2):
                if v is not None:
                    ws[f"{letter}{r}"] = v


def libreoffice(workdir):
    wb = openpyxl.Workbook()
    x_sheet = wb.active
    x_sheet.title = "x"
    lo_data(wb)
    for r, (cid, formula, _) in enumerate(CASES, 1):
        if "LET(" in formula or cid in JUDGE_OFF:
            continue
        body = lo_formula(formula).lstrip("=")
        x_sheet.cell(r, 1, cid)
        x_sheet.cell(r, 2).value = ArrayFormula(f"B{r}", f"=IFERROR({body},-1000-ERROR.TYPE({body}))")
    x = os.path.join(workdir, "rc51_lo.xlsx")
    wb.save(x)
    out = os.path.join(workdir, "lo_rc51")
    shutil.rmtree(out, ignore_errors=True)
    subprocess.run(["soffice", "--headless", "--convert-to",
                    "csv:Text - txt - csv (StarCalc):44,34,76,1,,0,false,true,false,false,false,-1",
                    "--outdir", out, x], capture_output=True)
    got = {}
    for row in csv.reader(open(os.path.join(out, "rc51_lo-x.csv"))):
        if row and row[0]:
            v = to_num(row[1])
            if isinstance(v, float) and -1100 < v <= -1000:
                v = next((e for e, n in ERRORS.items() if n == -1000 - v), f"error {-1000 - v:g}")
            got[row[0]] = v
    return got


def forge(cid, formula, workdir):
    y = os.path.join(workdir, f"rc51_{cid}.yaml")
    with open(y, "w") as f:
        f.write(DATA + f"out:\n  r: {{formula: {repr_yaml(formula)}}}\n")
    out = subprocess.run([FORGE, "calculate", y, "--dry-run"], capture_output=True, text=True)
    text = out.stdout + out.stderr
    if out.returncode == 0:
        m = re.search(r"^\s+out\.r = (.*)$", text, re.M)
        return to_num(m.group(1)) if m else "no out.r", text
    err = re.search(r"Error:.*", text)
    line = err.group(0) if err else text.strip().splitlines()[-1]
    for message, code in FORGE_MESSAGES.items():
        if "out.r" in line and message in line:
            return code, line
    if "out.r" in line:
        code = re.search(r"#(?:NULL!|DIV/0!|VALUE!|REF!|NAME\?|NUM!|N/A|CALC!)", line)
        if code:
            return code.group(0), line
    return REFUSED, line


def repr_yaml(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def same(got, want):
    if isinstance(want, str) or isinstance(got, str):
        return got == want
    if got is None:
        return False
    return abs(got - want) <= 1e-9 * max(1.0, abs(want))


def main():
    workdir = "work"
    os.makedirs(workdir, exist_ok=True)
    lo = libreoffice(workdir)
    agree = held = decided = new = lo_off = lo_judged = 0
    for cid, formula, want in CASES:
        got, text = forge(cid, formula, workdir)
        lx = lo.get(cid, "not run")
        fok = same(got, want)
        judged = lx != "not run" and cid not in JUDGE_OFF
        lok = not judged or same(lx, want) or (want in ERRORS and isinstance(lx, str) and lx.startswith(("#", "error")))
        lo_judged += judged
        lo_off += not lok
        note = ""
        if fok:
            agree += 1
            if cid in HELD:
                note = f"  <- Forge now agrees: {HELD[cid]} may be done"
        elif cid in HELD:
            held += 1
            note = f"  held: {HELD[cid]}"
        elif cid in DECIDED:
            decided += 1
            note = f"  decided, not held: {DECIDED[cid]}"
        else:
            new += 1
            note = "  <- NEW: " + " ".join(text.split())[-200:]
        if not fok or not lok or note:
            print(f"{cid:26} {formula:46} Excel {str(want):8} Forge {str(got):8} LibreOffice {str(lx):8}{note}")
    print(f"== rc51: {len(CASES)} cases, {agree} agree with Excel's figure, {held} held by an item, "
          f"{decided} decided against Excel by a done item, "
          f"{new} Forge differences held by no item; LibreOffice judged {lo_judged}, off Excel's figure in {lo_off}")
    return new


if __name__ == "__main__":
    # --fail: exit 1 when a difference of Forge's is held by no item
    sys.exit(1 if main() and "--fail" in sys.argv[1:] else 0)
