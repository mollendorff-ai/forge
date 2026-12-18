"""What 10.0.0-rc.50 changed in Forge's formulas, judged from outside
(AU-SINCE-LAST-RELEASE, against rc.49).

    FORGE=../../target/release/forge python3 -I rc50.py

The changes: a formula may start a term with + (E-UNARY-PLUS); text that is
no number typed into SUM and the other aggregates is #VALUE!, and IF, IFS,
CHOOSE and SWITCH are typed by the result they give
(E-TYPED-TEXT-NOT-A-NUMBER); AND, OR and XOR leave a range's empty cells and
text out (E-LOGICAL-RANGE-EMPTY-AND-TEXT); a text that holds "" is text to the
criteria, and COUNTIF(range, "=") counts only empty cells; ISREF and
ISFORMULA answer for their argument; a name LET binds is not the scalar of
the same name; COLUMNS, UNIQUE, FILTER and SORT follow Excel on their
arguments; the text NaN, inf or infinity is a word (E-RANGE-NAN-TEXT);
VARIANCE_STATUS's third argument.

Each figure was written before reading the code, from Excel's pages (SUM,
AVERAGE, MAX, MIN, PRODUCT, MEDIAN, STDEV, COUNT: "text that cannot be
translated into numbers causes an error" when typed, text in a reference is
left out; AND: "if an array or reference argument contains text or empty
cells, those values are ignored; if the range contains no logical values,
#VALUE!"; COUNTIF: "" counts empty cells and "", "=" only empty cells, "*"
any text, the empty one too; ISREF: TRUE for a reference, and IF, CHOOSE and
INDEX give one; ISFORMULA: #VALUE! when the argument is no reference; LET:
a name is local to its calculation; UNIQUE: a number and its digits as text
are two values; FILTER: #VALUE! for an include that is not logical or a
number, #CALC! when nothing is left; SORT: #VALUE! for a sort_index below 1
or past the array, and a sort_order other than 1 or -1), from docs/FEATURES.md
for VARIANCE_STATUS (Forge's own), or a hand calculation in the comment.

Each case runs alone, as out.r in a model of shared data, so one refusal
does not hide the rest; a model refused with an error names it (#VALUE!),
which is compared with the error Excel gives. LibreOffice 26 recalculates the
same formulas in a workbook written with openpyxl in Excel's layout, as a
second judge where it is one (JUDGE_OFF says where it is not).
"""
import csv, math, os, re, shutil, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import ERR, FORGE, run, to_num
import openpyxl
from openpyxl.worksheet.formula import ArrayFormula

ERRORS = {"#NULL!": 1, "#DIV/0!": 2, "#VALUE!": 3, "#REF!": 4, "#NAME?": 5, "#NUM!": 6, "#N/A": 7, "#CALC!": 14}
REFUSED = "refused"
# A scalar that is an error refuses the model; some refusals name the error
# only in words
FORGE_MESSAGES = {"Division by zero": "#DIV/0!", "SQRT of negative": "#NUM!", "Operand must be a number": "#VALUE!"}

DATA = """_forge_version: "5.4.0"
inp:
  price: 10
  calc: {formula: "=inp.price * 2"}
  x: 7
s:
  v: ['', ' a  b ', 'Banana', 'date', 'x', 'Hello World']
e:
  v: ['', 'x']
a:
  v: [1, null, 3]
z:
  v: [0, null]
lg:
  v: [true, false]
tx:
  v: ['p', 'q']
g:
  b: [1, 2]
  k: "=b * 2"
nan:
  n: [4, 1, 2]
  w: '=IF(n > 3, "NaN", n)'
  i: '=IF(n > 3, "inf", n)'
  f: '=IF(n > 3, "Infinity", n)'
  m: '=IF(n > 3, "-inf", n)'
  l: '=IF(n > 3, "nan", n)'
"""

# Where each name of DATA is in LibreOffice's workbook (sheet d): a range, or
# one cell; the cells are written by lo_data below.
LO_NAMES = {
    "inp.price": "d!$A$2", "inp.calc": "d!$B$2", "inp.x": "d!$C$2",
    "s.v": "d!$D$2:$D$7", "e.v": "d!$E$2:$E$3", "a.v": "d!$F$2:$F$4", "z.v": "d!$G$2:$G$3",
    "lg.v": "d!$H$2:$H$3", "tx.v": "d!$I$2:$I$3", "g.b": "d!$J$2:$J$3", "g.k": "d!$K$2:$K$3",
    "nan.n": "d!$L$2:$L$4", "nan.w": "d!$M$2:$M$4", "nan.i": "d!$N$2:$N$4", "nan.f": "d!$O$2:$O$4",
    "nan.m": "d!$P$2:$P$4", "nan.l": "d!$Q$2:$Q$4",
}


def b(x):
    """A logical case read as 1 or 0, so every case is a number."""
    return f"=IF({x}, 1, 0)"


# (id, Forge's formula, Excel's figure: a number, an error, or REFUSED for a
# formula Forge must report before calculating)
CASES = [
    # E-UNARY-PLUS: Excel's + sign leaves its operand as it is; - is applied before ^
    ("plus_5", "=+5", 5),
    ("plus_neg_sq", "=+-2^2", 4),                    # +((-2)^2)
    ("plus_chain", "=2+-+-2", 4),                    # 2 + -(+(-2))
    ("plus_twice", "=++5", 5),
    ("plus_minus", "=-+2", -2),
    ("plus_pct", "=+2%", 0.02),
    ("plus_group", "=+(1+2)*3", 9),
    ("plus_after_plus", "=1++2", 3),
    ("plus_text_add", '=+"5"+1', 6),                 # "5" + 1, as Excel's + reads numeric text
    ("plus_keeps_text", b('ISTEXT(+"5")'), 1),       # the sign does not make it a number
    ("plus_keeps_logical", b("ISLOGICAL(+TRUE)"), 1),
    ("plus_ref", "=+inp.x", 7),
    ("plus_typed_sum", '=SUM(+"5", 1)', 6),
    ("plus_neg_text", '=+-"a"', "#VALUE!"),
    ("plus_dangling", "=5+", REFUSED),
    ("plus_power_of", "=2^+2", 4),
    ("plus_in_args", "=MAX(+1, +-3)", 1),
    # E-TYPED-TEXT-NOT-A-NUMBER: typed text that is no number is #VALUE!; numeric text counts
    ("sum_text", '=SUM("a", 1)', "#VALUE!"),
    ("sum_empty_text", '=SUM("", 1)', "#VALUE!"),
    ("sum_spaced_num", '=SUM(" 7 ", 1)', 8),
    ("sum_exp_text", '=SUM("1E3", 1)', 1001),
    ("sum_pct_text", '=SUM("50%", 1)', 1.5),
    ("sum_text_true", '=SUM("5", TRUE)', 6),
    ("average_text", '=AVERAGE("a", 1)', "#VALUE!"),
    ("average_numtext", '=AVERAGE("3", 1)', 2),
    ("max_text", '=MAX("a", 1)', "#VALUE!"),
    ("max_numtext", '=MAX("3", 1)', 3),
    ("min_text", '=MIN("a", 1)', "#VALUE!"),
    ("min_numtext", '=MIN("-3", 1)', -3),
    ("product_text", '=PRODUCT("a", 2)', "#VALUE!"),
    ("product_numtext", '=PRODUCT("3", 2)', 6),
    ("median_text", '=MEDIAN("a", 1, 2)', "#VALUE!"),
    ("median_numtext", '=MEDIAN("9", 1, 2)', 2),
    ("stdev_text", '=STDEV("a", 1, 2)', "#VALUE!"),
    ("stdev_numtext", '=STDEV("3", 1, 2)', 1),
    ("var_text", '=VAR("a", 1, 2)', "#VALUE!"),
    ("stdevp_text", '=STDEV.P("a", 1, 2)', "#VALUE!"),
    ("geomean_text", '=GEOMEAN("a", 4)', "#VALUE!"),
    ("geomean_numtext", '=GEOMEAN("4", 1)', 2),
    ("mode_text", '=MODE("a", 1, 1)', "#VALUE!"),
    ("mode_numtext", '=MODE("2", 1, 2)', 2),
    ("mode_sngl_text", '=MODE.SNGL("a", 1, 1)', "#VALUE!"),
    ("var_s_text", '=VAR.S("a", 1, 2)', "#VALUE!"),
    ("var_p_text", '=VAR.P("a", 1, 2)', "#VALUE!"),
    ("varp_text", '=VARP("a", 1, 2)', "#VALUE!"),
    ("stdev_s_text", '=STDEV.S("a", 1, 2)', "#VALUE!"),
    ("stdevp_old_text", '=STDEVP("a", 1, 2)', "#VALUE!"),
    ("avg_text", '=AVG("a", 1)', "#VALUE!"),         # Forge's AVERAGE under another name
    # the maintainer's Excel, 2026-12-16: MODE(TRUE,TRUE,2) is #N/A, a typed
    # TRUE left out (E-MODE-XNPV-TYPED-LOGICAL), so 1 and 2 occur once each
    ("mode_logical", "=MODE(TRUE, 1, 2)", "#N/A"),
    ("sumproduct_text", '=SUMPRODUCT("a", 1)', 0),  # its page: non-numeric entries as 0 (LibreOffice 0)
    ("count_text", '=COUNT("a", 1)', 1),            # COUNT ignores it
    ("count_numtext", '=COUNT("3", 1)', 2),         # and counts numeric text typed in
    ("counta_text", '=COUNTA("a", 1)', 2),
    ("sum_ref_text", "=SUM(tx.v)", 0),              # a reference's text left out
    ("sum_ref_text_plus", "=SUM(tx.v, 1)", 1),
    ("sum_if_blank", '=SUM(IF(TRUE, "", 0), 1)', "#VALUE!"),
    ("sum_if_other", '=SUM(IF(FALSE, "", 0), 1)', 1),
    ("sum_if_numtext", '=SUM(IF(TRUE, "3", 0), 1)', 4),
    ("sum_choose_text", '=SUM(CHOOSE(1, "a", 2), 1)', "#VALUE!"),
    ("sum_choose_num", '=SUM(CHOOSE(2, "a", 2), 1)', 3),
    ("sum_ifs_true", '=SUM(IFS(FALSE, "a", TRUE, TRUE), 1)', 2),
    ("sum_switch_true", '=SUM(SWITCH(2, 1, "a", 2, TRUE), 1)', 2),
    ("sum_if_true_beside_ref", "=SUM(IF(TRUE, TRUE, inp.x), 1)", 2),
    ("sum_let_text", '=SUM(LET(x, "a", x), 1)', "#VALUE!"),
    ("sum_nan_typed", '=SUM("NaN", 1)', "#VALUE!"),
    ("sum_inf_typed", '=SUM("inf", 1)', "#VALUE!"),
    ("max_infinity_typed", '=MAX("infinity", 1)', "#VALUE!"),
    # E-LOGICAL-RANGE-EMPTY-AND-TEXT: a range's empty cells and text left out; no logical value left, #VALUE!
    ("and_nums_gap", b("AND(a.v)"), 1),             # 1, empty, 3
    ("and_zero_gap", b("AND(z.v)"), 0),             # 0, empty
    ("or_zero_gap", b("OR(z.v)"), 0),
    ("xor_nums_gap", b("XOR(a.v)"), 0),             # two TRUE
    ("and_text", b("AND(tx.v)"), "#VALUE!"),
    ("or_text", b("OR(tx.v)"), "#VALUE!"),
    ("xor_text", b("XOR(tx.v)"), "#VALUE!"),
    ("and_text_true", b("AND(tx.v, TRUE)"), 1),
    ("or_text_false", b("OR(tx.v, FALSE)"), 0),
    ("and_empty_text_col", b("AND(e.v)"), "#VALUE!"),  # "" and x: text only
    ("or_logical_col", b("OR(lg.v)"), 1),
    ("and_logical_col", b("AND(lg.v)"), 0),
    ("xor_logical_col", b("XOR(lg.v)"), 1),
    ("and_array_text", b('AND({TRUE, "a"})'), 1),   # an array's text left out too
    ("and_array_only_text", b('AND({"a", "b"})'), "#VALUE!"),
    ("or_text_and_nums", b("OR(tx.v, a.v)"), 1),
    # "" is text to the criteria; "=" only an empty cell (s.v: '', ' a  b ', Banana, date, x, Hello World)
    ("countif_star", '=COUNTIF(s.v, "*")', 6),
    ("match_star", '=MATCH("*", s.v, 0)', 1),
    ("countif_le_b", '=COUNTIF(s.v, "<=b")', 2),
    ("countif_lt_a", '=COUNTIF(s.v, "<a")', 2),
    ("countif_nonempty", '=COUNTIF(s.v, "<>")', 6),
    ("countif_empty", '=COUNTIF(s.v, "")', 1),
    ("countif_eq", '=COUNTIF(s.v, "=")', 0),
    ("countblank_s", "=COUNTBLANK(s.v)", 1),
    ("counta_s", "=COUNTA(s.v)", 6),
    ("countif_qstar", '=COUNTIF(e.v, "?*")', 1),
    ("countif_not_x", '=COUNTIF(e.v, "<>x")', 1),
    ("countifs_empty", '=COUNTIFS(e.v, "")', 1),
    ("countif_eq_gap", '=COUNTIF(a.v, "=")', 1),     # 1, empty, 3
    ("countif_empty_gap", '=COUNTIF(a.v, "")', 1),
    ("countif_nonempty_gap", '=COUNTIF(a.v, "<>")', 2),
    ("countif_not_1_gap", '=COUNTIF(a.v, "<>1")', 2),  # the empty cell and 3
    ("sumif_empty_text", '=SUMIF(e.v, "", g.b)', 1),
    ("istext_empty_text", b("ISTEXT(INDEX(e.v, 1))"), 1),
    ("isblank_empty_text", b("ISBLANK(INDEX(e.v, 1))"), 0),
    ("len_empty_text", "=LEN(INDEX(s.v, 1))", 0),
    ("match_x", '=MATCH("x", e.v, 0)', 2),
    # ISREF and ISFORMULA
    ("isref_scalar", b("ISREF(inp.price)"), 1),
    ("isref_column", b("ISREF(g.b)"), 1),
    ("isref_number", b("ISREF(5)"), 0),
    ("isref_text", b('ISREF("inp.price")'), 0),
    ("isref_expr", b("ISREF(inp.price + 1)"), 0),
    ("isref_if_ref", b("ISREF(IF(TRUE, inp.price, 0))"), 1),
    ("isref_if_value", b("ISREF(IF(FALSE, inp.price, 0))"), 0),
    ("isref_choose", b("ISREF(CHOOSE(1, inp.price, 0))"), 1),
    ("isref_index", b("ISREF(INDEX(g.b, 1))"), 1),
    ("isref_formula_scalar", b("ISREF(inp.calc)"), 1),
    ("isref_sum", b("ISREF(SUM(g.b))"), 0),
    ("isformula_calc", b("ISFORMULA(inp.calc)"), 1),
    ("isformula_value", b("ISFORMULA(inp.price)"), 0),
    ("isformula_formula_col", b("ISFORMULA(g.k)"), 1),
    ("isformula_data_col", b("ISFORMULA(g.b)"), 0),
    ("isformula_if", b("ISFORMULA(IF(TRUE, inp.calc, 0))"), 1),
    ("isformula_index", b("ISFORMULA(INDEX(g.k, 1))"), 1),
    ("isformula_number", b("ISFORMULA(5)"), "#VALUE!"),  # Excel's page: no reference, #VALUE!
    # LET's names are its own
    ("let_same_name", "=LET(price, 2, price) + inp.price", 12),
    ("let_nested_shadow", "=LET(x, 1, LET(x, 2, x) + x)", 3),
    ("let_chain", "=LET(x, 2, LET(y, x + 1, y * x))", 6),
    ("lambda_same_name", "=LAMBDA(price, price * 3)(2) + inp.price", 16),
    # COLUMNS, UNIQUE, FILTER and SORT
    ("columns_div0", "=COLUMNS(1/0)", "#DIV/0!"),
    ("columns_na", "=COLUMNS(NA())", "#N/A"),
    ("columns_num_err", "=COLUMNS(SQRT(-1))", "#NUM!"),
    ("columns_row", "=COLUMNS({1,2,3})", 3),
    ("columns_col", "=COLUMNS({1;2;3})", 1),
    ("columns_scalar", "=COLUMNS(5)", 1),
    ("columns_table_col", "=COLUMNS(g.b)", 1),
    ("columns_unknown", "=COLUMNS(UNKNOWNFN(1))", REFUSED),
    ("rows_div0", "=ROWS(1/0)", "#DIV/0!"),
    ("columns_unique_by_col", "=COLUMNS(UNIQUE({1,2,1}, TRUE))", 2),
    ("unique_num_text", '=ROWS(UNIQUE({1;"1"}))', 2),
    ("unique_num_text_twice", '=ROWS(UNIQUE({1;1;"1";"1"}))', 2),
    ("unique_case", '=ROWS(UNIQUE({"a";"A"}))', 1),
    ("unique_true_one", "=ROWS(UNIQUE({TRUE;1}))", 2),
    ("unique_true_text", '=ROWS(UNIQUE({TRUE;"TRUE"}))', 2),
    ("filter_text_include", '=SUM(FILTER({1;2}, {"a";1}))', "#VALUE!"),
    ("filter_all_text", '=SUM(FILTER({1;2}, {"a";"b"}))', "#VALUE!"),
    ("filter_empty_text", '=SUM(FILTER({1;2}, {"";1}))', "#VALUE!"),
    ("filter_logical", "=SUM(FILTER({1;2}, {TRUE;FALSE}))", 1),
    ("filter_numbers", "=SUM(FILTER({1;2}, {1;2}))", 3),
    ("filter_none_if_empty", "=SUM(FILTER({1;2}, {0;0}, 0))", 0),
    ("filter_none", "=SUM(FILTER({1;2}, {0;0}))", "#CALC!"),
    ("sort_index_0", "=INDEX(SORT({3;1;2}, 0), 1)", "#VALUE!"),
    ("sort_index_neg", "=INDEX(SORT({3;1;2}, -1), 1)", "#VALUE!"),
    ("sort_index_past", "=INDEX(SORT({3;1;2}, 2), 1)", "#VALUE!"),
    ("sort_desc", "=INDEX(SORT({3;1;2}, 1, -1), 1)", 3),
    ("sort_asc", "=INDEX(SORT({3;1;2}), 1)", 1),
    ("sort_order_0", "=INDEX(SORT({3;1;2}, 1, 0), 1)", "#VALUE!"),
    ("sort_order_2", "=INDEX(SORT({3;1;2}, 1, 2), 1)", "#VALUE!"),
    # E-RANGE-NAN-TEXT: NaN, inf, infinity are words (nan.n: 4, 1, 2; row 1 holds the word)
    ("nan_sum", "=SUM(nan.w)", 3),
    ("nan_count", "=COUNT(nan.w)", 2),
    ("nan_counta", "=COUNTA(nan.w)", 3),
    ("nan_average", "=AVERAGE(nan.w)", 1.5),
    ("nan_max", "=MAX(nan.w)", 2),
    ("nan_countif_word", '=COUNTIF(nan.w, "NaN")', 1),
    ("nan_countif_pos", '=COUNTIF(nan.w, ">0")', 2),
    ("nan_isnumber", b("ISNUMBER(INDEX(nan.w, 1))"), 0),
    ("nan_istext", b("ISTEXT(INDEX(nan.w, 1))"), 1),
    ("inf_sum", "=SUM(nan.i)", 3),
    ("infinity_sum", "=SUM(nan.f)", 3),
    ("minus_inf_sum", "=SUM(nan.m)", 3),
    ("lower_nan_sum", "=SUM(nan.l)", 3),
    ("inf_count", "=COUNT(nan.i) + COUNT(nan.f) + COUNT(nan.m) + COUNT(nan.l)", 8),
    ("inf_sumif", '=SUMIF(nan.i, "<>0")', 3),
    ("value_inf", '=VALUE("inf")', "#VALUE!"),
    ("n_nan", '=N("NaN")', 0),
    ("inf_plus", '="inf" + 1', "#VALUE!"),
    ("infinity_negate", '=--"infinity"', "#VALUE!"),
    ("big_text_num", '="1E5" + 0', 100000),
    ("countif_lt_inf", '=COUNTIF(a.v, "<inf")', 0),  # a text criterion: numbers do not match
    ("countif_nan_num", '=COUNTIF(nan.n, "NaN")', 0),
    # VARIANCE_STATUS (docs/FEATURES.md: 1 favorable, 0 within the threshold of |budget|, -1 unfavorable;
    # 1% when none; a number is the threshold; "cost" flips the direction; "revenue" is the default written)
    ("vs_revenue", '=VARIANCE_STATUS(90, 100, "revenue")', -1),
    ("vs_revenue_upper", '=VARIANCE_STATUS(90, 100, "REVENUE")', -1),
    ("vs_revenue_up", '=VARIANCE_STATUS(110, 100, "Revenue")', 1),
    ("vs_revenue_in_band", '=VARIANCE_STATUS(100.5, 100, "revenue")', 0),
    ("vs_cost_mixed_case", '=VARIANCE_STATUS(90, 100, "Cost")', 1),
    ("vs_costs", '=VARIANCE_STATUS(80, 100, "costs")', "#VALUE!"),
    ("vs_empty_text", '=VARIANCE_STATUS(80, 100, "")', "#VALUE!"),
    ("vs_true", "=VARIANCE_STATUS(80, 100, TRUE)", 0),       # threshold 1: |-20| / 100 = 0.2 <= 1
    ("vs_false", "=VARIANCE_STATUS(80, 100, FALSE)", -1),    # threshold 0
    ("vs_numtext_half", '=VARIANCE_STATUS(80, 100, "0.5")', 0),
    ("vs_numtext_tenth", '=VARIANCE_STATUS(80, 100, "0.1")', -1),
    ("vs_zero", "=VARIANCE_STATUS(80, 100, 0)", -1),
    ("vs_zero_on", "=VARIANCE_STATUS(100, 100, 0)", 0),
    ("vs_edge", "=VARIANCE_STATUS(110, 100, 0.1)", 0),        # 10 / 100 = 0.1, within
    ("vs_negative_budget", "=VARIANCE_STATUS(-80, -100)", 1), # above budget by 0.2 of |budget|
    ("vs_negative_budget_cost", '=VARIANCE_STATUS(-80, -100, "cost")', -1),
]

# A difference from Excel's figure that an item already holds
HELD = {
    "isformula_number": "E-ISREF-ISFORMULA-ALWAYS-FALSE decided FALSE (its built: line)",
    "columns_row": "E-ROW-AND-COLUMN-SHAPE",
    "columns_unique_by_col": "F-UNIQUE-SORT-BY-COLUMN",
    "unique_case": "E-UNIQUE-SORT-TEXT",
    "filter_none_if_empty": "F-FILTER-SORT-UNIQUE-ARGUMENTS",
    "filter_none": "E-EXCEL-ERRORS-FILTER-SORT-TYPES",
    "sort_index_past": "E-EXCEL-ERRORS-FILTER-SORT-TYPES",
    "sort_desc": "F-FILTER-SORT-UNIQUE-ARGUMENTS",
    "sort_order_0": "F-FILTER-SORT-UNIQUE-ARGUMENTS",
    "sort_order_2": "F-FILTER-SORT-UNIQUE-ARGUMENTS",
}

# LibreOffice is no judge of these: why (and of any typed text in an
# aggregate: it refuses it, as mixedcol.py found)
JUDGE_OFF = {
    "columns_unknown": "an unknown function: Forge refuses the model, LibreOffice gives #NAME?",
    "columns_scalar": "LibreOffice's COLUMNS refuses a number (Excel 1, refs.py's n_columns_scalar)",
    "and_array_text": "LibreOffice's AND refuses text in an array",
    "unique_num_text": "LibreOffice's UNIQUE takes 1 and \"1\" for one value (Excel for iPhone gives 2, the changelog)",
    "unique_num_text_twice": "as unique_num_text",
    "plus_keeps_logical": "LibreOffice has no logical type",
    "sum_text_true": "LibreOffice refuses typed text in SUM",
    "sum_if_true_beside_ref": "LibreOffice has no logical type",
    "sum_ifs_true": "LibreOffice has no logical type",
    "sum_switch_true": "LibreOffice has no logical type",
    "unique_true_one": "LibreOffice has no logical type",
    "unique_true_text": "LibreOffice has no logical type",
    "and_text_true": "LibreOffice has no logical type",
}


def lo_formula(formula):
    f = formula
    for name in sorted(LO_NAMES, key=len, reverse=True):
        f = re.sub(r"(?<![\w.])" + re.escape(name) + r"(?![\w.])", LO_NAMES[name], f)
    for fn in ("UNIQUE", "FILTER", "SORT", "XOR", "IFS", "SWITCH", "ISFORMULA", "STDEV.P"):
        prefix = "_xlfn._xlws." if fn in ("FILTER", "SORT") else "_xlfn."
        f = re.sub(r"(?<![\w.])" + re.escape(fn) + r"\(", prefix + fn + "(", f)
    return f


def lo_data(d):
    cols = {"A": [10], "B": ["=A2*2"], "C": [7],
            "D": ['=""', " a  b ", "Banana", "date", "x", "Hello World"], "E": ['=""', "x"],
            "F": [1, None, 3], "G": [0, None], "H": [True, False], "I": ["p", "q"],
            "J": [1, 2], "K": ["=J2*2", "=J3*2"], "L": [4, 1, 2]}
    for letter, word in zip("MNOPQ", ("NaN", "inf", "Infinity", "-inf", "nan")):
        cols[letter] = [f'=IF(L{r}>3,"{word}",L{r})' for r in (2, 3, 4)]
    for letter, vals in cols.items():
        for r, v in enumerate(vals, 2):
            if v is not None:
                d[f"{letter}{r}"] = v


def libreoffice(workdir):
    wb = openpyxl.Workbook()
    t = wb.active
    t.title = "t"
    lo_data(wb.create_sheet("d"))
    for r, (cid, formula, _) in enumerate(CASES, 1):
        if any(w in formula for w in ("LET(", "LAMBDA(", "VARIANCE_STATUS(")) or formula.endswith("+"):
            continue
        body = lo_formula(formula).lstrip("=")
        t.cell(r, 1, cid)
        t.cell(r, 2).value = ArrayFormula(f"B{r}", f"=IFERROR({body},-1000-ERROR.TYPE({body}))")
    x = os.path.join(workdir, "rc50_lo.xlsx")
    wb.save(x)
    out = os.path.join(workdir, "lo_rc50")
    shutil.rmtree(out, ignore_errors=True)
    subprocess.run(["soffice", "--headless", "--convert-to",
                    "csv:Text - txt - csv (StarCalc):44,34,76,1,,0,false,true,false,false,false,-1",
                    "--outdir", out, x], capture_output=True)
    got = {}
    for row in csv.reader(open(os.path.join(out, "rc50_lo-t.csv"))):
        if row and row[0]:
            v = to_num(row[1])
            if isinstance(v, float) and -1100 < v <= -1000:
                v = next((e for e, n in ERRORS.items() if n == -1000 - v), f"error {-1000 - v:g}")
            got[row[0]] = v
    return got


def forge(cid, formula, workdir):
    y = os.path.join(workdir, f"rc50_{cid}.yaml")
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


# ── The commands: forge elasticity, MC.Exponential, goal-seek's new edges, messages ──
# Each figure from ADR-091's definition, E = (Y(1.01 x) - Y(0.99 x)) / (0.02 Y),
# worked in Python as written beside it, or by hand.

V = '_forge_version: "5.4.0"\n'
MODELS = {
    "el_linear.yaml": V + "a:\n  price: 10\n  units: 100\n  fixed: 500\n  unused: 3\n"
                          "r:\n  profit: {formula: \"=a.price * a.units - a.fixed\"}\n",
    "el_cube.yaml": V + "a:\n  x: 3\nr:\n  y: {formula: \"=a.x ^ 3\"}\n",
    "el_inverse.yaml": V + "a:\n  x: 2\nr:\n  y: {formula: \"=1 / a.x\"}\n",
    "el_cobb.yaml": V + "a:\n  l: 3\n  k: 5\nr:\n  y: {formula: \"=a.l ^ 0.7 * a.k ^ 0.3\"}\n",
    "el_zero_input.yaml": V + "a:\n  x: 0\n  k: 5\nr:\n  y: {formula: \"=a.x + a.k\"}\n",
    "el_zero_output.yaml": V + "a:\n  x: 5\nr:\n  y: {formula: \"=a.x - 5\"}\n",
    "el_negative_output.yaml": V + "a:\n  x: 5\n  c: 10\nr:\n  y: {formula: \"=a.x - a.c\"}\n",
    "el_negative_input.yaml": V + "a:\n  x: -2\nr:\n  y: {formula: \"=a.x ^ 2\"}\n",
    "el_chain.yaml": V + "a:\n  x: 4\nr:\n  m: {formula: \"=a.x * 2\"}\n  y: {formula: \"=r.m + 1\"}\n",
    "el_table.yaml": V + "a:\n  rate: 0.1\nt:\n  amount: [100, 200]\nr:\n  y: {formula: \"=SUM(t.amount) * (1 + a.rate)\"}\n",
    "el_kink.yaml": V + "a:\n  x: 100\nr:\n  y: {formula: \"=MAX(a.x - 100, 0) + 1\"}\n",
    "el_date.yaml": V + "a:\n  d: 2026-01-31\n  x: 10\nr:\n  y: {formula: \"=a.d - DATE(2026, 1, 1) + a.x\"}\n",
    "el_mc.yaml": V + "a:\n  x: {formula: \"=MC.Normal(10, 1)\"}\n  k: 4\nr:\n  y: {formula: \"=a.x * a.k\"}\n"
                      "monte_carlo:\n  iterations: 100\n  seed: 1\n  outputs:\n    - variable: r.y\n",
    "ex_plan.yaml": V + "a:\n  w: {formula: \"=MC.Exponential(10)\"}\n  v: {value: 7, formula: \"=MC.Exponential(10)\"}\n"
                        "r:\n  y: {formula: \"=a.w + 0\"}\n  z: {formula: \"=a.v + 0\"}\n",
    "ex_sim.yaml": V + "a:\n  w: {formula: \"=MC.Exponential(10)\"}\nr:\n  y: {formula: \"=a.w * 1\"}\n"
                       "monte_carlo:\n  iterations: 20000\n  seed: 7\n  outputs:\n    - variable: r.y\n",
    "gs_zero_start.yaml": V + "a:\n  x: 0\nr:\n  y: {formula: \"=2 * a.x - 10\"}\n",
    "gs_pole.yaml": V + "a:\n  x: 1\nr:\n  y: {formula: \"=1 / a.x\"}\n",
    "gs_never.yaml": V + "a:\n  x: 1\nr:\n  y: {formula: \"=EXP(a.x)\"}\n",
    "gs_at_target.yaml": V + "a:\n  units: 20\n  price: 50\n  fixed: 1000\nr:\n  profit: {formula: \"=a.units * a.price - a.fixed\"}\n",
}
for name, fn in (("MC.Normal()", "Normal()"), ("MC.Exponential()", "Exponential()"), ("MC.Exponential(0)", "Exponential(0)"),
                 ("MC.Exponential(-5)", "Exponential(-5)"), ("MC.Exponential(10, 2)", "Exponential(10, 2)")):
    MODELS[f"msg_{fn.replace('(', '_').replace(')', '').replace(', ', '_').replace('-', 'm')}.yaml"] = (
        V + f"a:\n  x: {{formula: \"={name}\"}}\nr:\n  y: {{formula: \"=a.x * 1\"}}\n"
        "monte_carlo:\n  iterations: 100\n  seed: 1\n  outputs:\n    - variable: r.y\n")

NO = "none"  # a row with no elasticity, listed after the ranked ones
ELASTICITY = [
    # (case, file, output, flags, the rows in order: (input, elasticity or NO))
    ("el_linear", "el_linear.yaml", "r.profit", [], [("a.price", 2), ("a.units", 2), ("a.fixed", -1)]),
    ("el_linear_bare", "el_linear.yaml", "profit", [], [("a.price", 2), ("a.units", 2), ("a.fixed", -1)]),
    ("el_cube", "el_cube.yaml", "r.y", [], [("a.x", 3.0001)]),                     # (1.01^3 - 0.99^3) / 0.02
    ("el_inverse", "el_inverse.yaml", "r.y", [], [("a.x", -1 / 0.9999)]),           # (1/1.01 - 1/0.99) / 0.02
    ("el_cobb", "el_cobb.yaml", "r.y", [], [("a.l", 0.7000045501726764), ("a.k", 0.30000595029722743)]),
    ("el_zero_input", "el_zero_input.yaml", "r.y", [], [("a.k", 1), ("a.x", NO)]),
    ("el_zero_output", "el_zero_output.yaml", "r.y", [], [("a.x", NO)]),
    ("el_negative_output", "el_negative_output.yaml", "r.y", [], [("a.c", 2), ("a.x", -1)]),  # Y = -5
    ("el_negative_input", "el_negative_input.yaml", "r.y", [], [("a.x", 2)]),
    ("el_chain", "el_chain.yaml", "r.y", [], [("a.x", 0.16 / 0.18)]),               # 9.08 - 8.92 over 0.02 * 9
    ("el_table", "el_table.yaml", "r.y", [], [("a.rate", 0.6 / 6.6)]),              # columns are no inputs
    ("el_kink", "el_kink.yaml", "r.y", [], [("a.x", 50)]),                          # (2 - 1) / 0.02
    ("el_date", "el_date.yaml", "r.y", [], [("a.x", 0.25), ("a.d", NO)]),           # Y = 30 + 10
    ("el_mc_refused", "el_mc.yaml", "r.y", [], REFUSED),
    # At plan an MC input has a value, its plan figure (10): it is ranked with the others
    ("el_mc_plan", "el_mc.yaml", "r.y", ["--plan"], [("a.k", 1), ("a.x", 1)]),
    ("el_unknown_output", "el_linear.yaml", "r.nothing", [], REFUSED),
]

GOAL_SEEK_EDGES = [
    # (case, file, target, value, vary, min, max, the answer or None for no root). An answer
    # is an input whose output is within --tolerance (0.0001) of the target, by --help: 1/x is
    # within it of 0 for |x| >= 10,000 and EXP(x) for x <= ln(0.0001) = -9.2103, so either an
    # answer there or no root is right for those two.
    ("gs_zero_start", "gs_zero_start.yaml", "r.y", 0, "a.x", None, None, 5.0),     # 2x - 10 = 0 from x = 0
    ("gs_pole_root", "gs_pole.yaml", "r.y", -1, "a.x", None, None, -1.0),           # 1/x = -1 past the pole at 0
    ("gs_pole_no_root", "gs_pole.yaml", "r.y", 0, "a.x", None, None, lambda x: abs(x) >= 1e4),  # 1/x is never 0
    ("gs_never", "gs_never.yaml", "r.y", 0, "a.x", None, None, lambda x: x <= math.log(1e-4)),  # EXP is never 0
    ("gs_at_target", "gs_at_target.yaml", "r.profit", 0, "a.units", None, None, 20.0),  # already at the target
    ("gs_at_target_bounded", "gs_at_target.yaml", "r.profit", 0, "a.units", 0, 100, 20.0),
]

MESSAGES = [
    # (case, file, what forge simulate's refusal must say: forge calculate refuses
    # any model with a distribution before reading it)
    ("msg_normal_empty", "msg_Normal_.yaml", "MC.Normal requires 2 arguments: (mean, stdev)"),
    ("msg_exponential_empty", "msg_Exponential_.yaml", "(mean)"),
    ("msg_exponential_zero", "msg_Exponential_0.yaml", "rexp(n, 0.1) is MC.Exponential(10)"),
    ("msg_exponential_negative", "msg_Exponential_m5.yaml", "rexp(n, 0.1) is MC.Exponential(10)"),
    ("msg_exponential_two", "msg_Exponential_10_2.yaml", "MC.Exponential"),
]


def elasticity_rows(ans):
    return [(r["input"], r["elasticity"] if r.get("elasticity") is not None else NO) for r in ans["rows"]]


def rows_agree(got, want):
    if not isinstance(got, list) or len(got) != len(want):
        return False
    for (gi, ge), (wi, we) in zip(got, want):
        if gi != wi or (we == NO) != (ge == NO):
            return False
        if we != NO and abs(ge - we) > 1e-6 * max(1, abs(we)):
            return False
    return True


def commands(workdir):
    from analyses import Mcp, cli
    import json, statistics
    for name, text in MODELS.items():
        with open(os.path.join(workdir, name), "w") as f:
            f.write(text)
    mcp = Mcp(workdir)
    bad = total = 0

    def report(cid, ok, want, got, extra=""):
        nonlocal bad, total
        total += 1
        bad += not ok
        if not ok:
            print(f"{cid:28} want {str(want)[:70]:72} got {str(got)[:90]} {extra}")

    for cid, f, out, flags, want in ELASTICITY:
        code, text = cli(workdir, "elasticity", f, "--output-var", out, "--format", "json", *flags)
        got_cli = REFUSED if code else elasticity_rows(json.loads(text[text.index("{"):]))
        ans, mtext = mcp.tool("forge_elasticity", {"file_path": f, "output_var": out, "plan": "--plan" in flags})
        got_mcp = REFUSED if ans == "refused" else elasticity_rows(ans)
        for side, got in (("CLI", got_cli), ("MCP", got_mcp)):
            ok = got == want if want == REFUSED else rows_agree(got, want)
            report(f"{cid} ({side})", ok, want, got, "" if ok else " ".join(text.split())[-120:])
        if want != REFUSED and not code:
            # the table's ranking: the same order as the JSON
            code_t, table = cli(workdir, "elasticity", f, "--output-var", out, *flags)
            order = [w[0] for w in want]
            seen = [i for i in order if i in table]
            report(f"{cid} (table)", seen == order and sorted(table.find(i) for i in order) == [table.find(i) for i in order],
                   order, table.strip().splitlines()[-2:])

    for cid, f, target, value, vary, lo, hi, want in GOAL_SEEK_EDGES:
        args = ["goal-seek", f, "--target", target, "--value", value, "--vary", vary]
        args += (["--min", lo] if lo is not None else []) + (["--max", hi] if hi is not None else [])
        code, text = cli(workdir, *args)
        m = re.search(r" = (-?[\d,.]+)(?: \((-?[\d.e+-]+)\))? →", text)
        got = None if code else float(m.group(2) or m.group(1).replace(",", "")) if m and "Within tolerance" in text else "said found, not within tolerance"
        t = {"file_path": f, "target": target, "value": value, "vary": vary}
        t |= ({"min": lo} if lo is not None else {}) | ({"max": hi} if hi is not None else {})
        ans, mtext = mcp.tool("forge_goal_seek", t)
        got_mcp = None if ans == "refused" or not ans.get("converged") else ans["solution"]
        for side, g in (("CLI", got), ("MCP", got_mcp)):
            if callable(want):
                ok = g is None or isinstance(g, float) and want(g)
            else:
                ok = g is None if want is None else isinstance(g, float) and abs(g - want) <= 1e-3 * max(1, abs(want))
            report(f"{cid} ({side})", ok, "an answer within tolerance, or no root" if callable(want) else want if want is not None else "no root", g,
                   "" if ok else " ".join(text.split())[-160:])

    for cid, f, words in MESSAGES:
        code, text = cli(workdir, "simulate", f)
        report(cid, code != 0 and words in text, f"refused, saying {words!r}", " ".join(text.split())[-160:])

    # MC.Exponential at plan: its mean, or its value: (ADR-091)
    code, text = cli(workdir, "calculate", "ex_plan.yaml", "--dry-run", "--plan")
    y = re.search(r"r\.y = (\S+)", text)
    z = re.search(r"r\.z = (\S+)", text)
    report("ex_plan_mean", bool(y) and float(y.group(1)) == 10, 10, y and y.group(1))
    report("ex_plan_value", bool(z) and float(z.group(1)) == 7, 7, z and z.group(1))

    # MC.Exponential's draws (a run of 20,000, Latin hypercube, seed 7), from its workbook. Each
    # percentile of the Summary sheet against R's qexp(p, 1/10) = -10 ln(1 - p): with one draw in
    # each of the n strata, the draw at p lies in p's stratum, so 1 - exp(-P / 10) is within 2/n
    # of p. The mean within four standard errors of plain sampling, 4 * 10 / sqrt(n). The first
    # 1,000 draws (all the Input_Samples sheet keeps) at or above 0, and their largest gap from
    # 1 - exp(-x / 10) under 1.63 / sqrt(1000), the Kolmogorov-Smirnov bound at 1%.
    code, text = cli(workdir, "simulate", "ex_sim.yaml", "-o", "ex_sim.xlsx")
    if code:
        report("ex_draws", False, "a run", text[-200:])
    else:
        wb = openpyxl.load_workbook(os.path.join(workdir, "ex_sim.xlsx"))
        rows = list(wb["Summary"].iter_rows(values_only=True))
        head = next(r for r in rows if r[0] == "Variable")
        stats = dict(zip(head, next(r for r in rows if r[0] == "r.y")))
        n = 20000
        report("ex_mean", abs(stats["Mean"] - 10) <= 4 * 10 / math.sqrt(n), 10, stats["Mean"])
        # P99 is headed in the sheet and left empty, and P5 (in the report and the JSON) is not
        # there: E-SIMULATE-WORKBOOK-PERCENTILES
        for label in ("P10", "P25", "P50", "P75", "P90", "P95"):
            q = int(label[1:]) / 100
            got = stats.get(label)
            ok = isinstance(got, float) and abs((1 - math.exp(-got / 10)) - q) <= 2 / n
            report(f"ex_{label.lower()}", ok, -10 * math.log(1 - q), got)
        ws = wb["Input_Samples"]
        xs = sorted(r[0] for r in ws.iter_rows(min_row=2, values_only=True) if isinstance(r[0], float))
        k = len(xs)
        ks = max(max(abs((i + 1) / k - (1 - math.exp(-x / 10))), abs(i / k - (1 - math.exp(-x / 10)))) for i, x in enumerate(xs))
        report("ex_draws_nonnegative", xs[0] >= 0, ">= 0", xs[0])
        report("ex_draws_ks", ks < 1.63 / math.sqrt(k), f"< {1.63 / math.sqrt(k):.5f}", ks)
    print(f"== rc50 commands: {total} checks, {bad} differ")
    return bad


# Judged again on forge export's workbook, recalculated by LibreOffice and Gnumeric
# (harness.run): what Forge writes, "" written as ="" (E-EMPTY-TEXT-EXPORTED-AS-NO-CELL)
# and the word columns. An error is ERR on each side.
EXPORTED = ["countif_star", "countif_le_b", "countif_lt_a", "countif_nonempty", "countif_empty", "countif_eq",
            "countblank_s", "counta_s", "countif_qstar", "countif_not_x", "countifs_empty", "istext_empty_text",
            "isblank_empty_text", "len_empty_text", "match_x", "match_star", "sumif_empty_text",
            "nan_sum", "nan_count", "nan_counta", "nan_average", "nan_max", "nan_countif_word", "nan_countif_pos",
            "nan_isnumber", "nan_istext", "inf_sum", "infinity_sum", "minus_inf_sum", "lower_nan_sum", "inf_count",
            "and_nums_gap", "and_zero_gap", "xor_nums_gap", "and_text", "or_text", "and_text_true", "and_empty_text_col",
            "countif_eq_gap", "countif_empty_gap", "countif_nonempty_gap", "countif_not_1_gap"]


def exported(workdir):
    cases = [(cid, f) for cid, f, _ in CASES if cid in EXPORTED]
    want = {cid: (ERR if isinstance(w, str) else float(w)) for cid, _, w in CASES if cid in EXPORTED}
    extra = DATA.split("\n", 1)[1]
    off = forge_off = 0
    for cid, f, lo, gn in run("rc50_export", cases, workdir, extra):
        sides = [(n, v) for n, v in (("Forge", f), ("LibreOffice", lo), ("Gnumeric", gn))
                 if not (isinstance(v, float) and abs(v - want[cid]) <= 1e-9 * max(1, abs(want[cid])))]
        if sides:
            off += 1
            forge_off += sides[0][0] == "Forge"
            print(f"exported {cid:24} Excel {want[cid]:<10g} " + ", ".join(f"{n} {v}" for n, v in sides))
    print(f"== rc50 exported: {len(cases)} cases, {off} where a side is off Excel's figure, Forge in {forge_off}")
    return forge_off


def main():
    workdir = "work"
    os.makedirs(workdir, exist_ok=True)
    lo = libreoffice(workdir)
    agree = held = new = lo_off = lo_judged = 0
    for cid, formula, want in CASES:
        got, text = forge(cid, formula, workdir)
        lx = lo.get(cid, "not run")
        fok = same(got, want)
        typed_text = re.search(r'[A-Z.]+\((?:[^()]*, )?\+?"', formula) is not None
        judged = lx != "not run" and cid not in JUDGE_OFF and not typed_text
        # LibreOffice's ERROR.TYPE knows only Excel's errors: any error stands for an error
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
        else:
            new += 1
            note = "  <- NEW: " + " ".join(text.split())[-160:]
        if not fok or not lok or note:
            print(f"{cid:26} {formula:46} Excel {str(want):8} Forge {str(got):8} LibreOffice {str(lx):8}{note}")
    print(f"== rc50: {len(CASES)} cases, {agree} agree with Excel's figure, {held} held by an item, "
          f"{new} Forge differences held by no item; LibreOffice judged {lo_judged}, off Excel's figure in {lo_off}")
    return new + exported(workdir) + commands(workdir)


if __name__ == "__main__":
    # --fail: exit 1 when a difference of Forge's is held by no item
    sys.exit(1 if main() and "--fail" in sys.argv[1:] else 0)
