"""What 10.0.0-rc.52 and 10.0.0-rc.53 changed in Forge's formulas, judged from
outside (AU-SINCE-LAST-RELEASE, against rc.51).

    FORGE=../../target/release/forge python3 -I rc53.py

The changes: numeric text left out of an aggregate's range or array and read
by an operator as VALUE reads it; text that is no number given where a number
or a flag is taken; date-shaped text handed on (LET, IF, IFERROR, IFNA, IFS,
CHOOSE, SWITCH, INDEX, a lookup, a LAMBDA, item by item) that stays text to N,
TYPE and the IS functions; a LET name that holds an error; serials below 0 and
after 9999-12-31; XMATCH and XLOOKUP across types; DDB, MODE, XNPV and XIRR's
edges; and a row formula that reads a whole column wherever Excel reads a range.

Each figure was written before running Forge, from Excel's pages: SUM, COUNT,
AVERAGE, MAX, PRODUCT, SUMSQ and the rest say text in an array or a reference
is ignored and text typed as an argument is read when it is a number; VALUE's
page (a constant number, date or time format); N's page (a date is its serial,
anything else 0), TYPE's (text 2, a logical 4, an error 16, an array 64);
LET's (a name holds the value of its calculation); YEAR's (1900 to 9999), DATE's
(#NUM! for a year below 0 or 10000 and on), DDB's (every argument positive);
XMATCH's; NPV's and IRR's (text in an array or reference ignored); XIRR's. The
figures of the row formulas are worked by hand on n = 3, 1, 2 and c = -100,
60, 60, or in Python (IRR of -100, 60, 60: the root of 5x^2 - 3x - 3 = 0, less
the division: 1 + r = (3 + sqrt(69)) / 10).

Each case runs alone, as out.r in a model of shared data or as a column of the
table r, so one refusal does not hide the rest. The cases Forge answers are
then written together by `forge export`, the values it cached are taken out,
and LibreOffice recalculates the workbook: a difference there is the export's,
or LibreOffice's own (JUDGE_OFF says which).
"""
import csv, math, os, re, shutil, subprocess, sys, zipfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import FORGE, to_num

CODES = r"#(?:NULL!|DIV/0!|VALUE!|REF!|NAME\?|NUM!|N/A|CALC!)"
REFUSED = "refused"
ANY_ERROR = "#an error"  # one IFERROR catches, its message with no code
FORGE_MESSAGES = {"Division by zero": "#DIV/0!", "SQRT of negative": "#NUM!", "Operand must be a number": "#VALUE!"}
V, U, D0, NA = "#VALUE!", "#NUM!", "#DIV/0!", "#N/A"

DATA = """_forge_version: "5.7.0"
tx:
  t: ["x", "3", "y"]
  n: [1, 2, 4]
mx:
  m: [2, "3", 5]
o:
  n: [3, 1, 2]
  c: [-100, 60, 60]
  t: ["a", "b", "c"]
"""
ROWS = """r:
  n: [3, 1, 2]
  c: [-100, 60, 60]
  t: ["a", "b", "c"]
  f: [true, true, false]
  d: [45306, 45672, 46037]
"""


def b(x):
    """A logical case read as 1 or 0, so every case is a number."""
    return f"=IF({x}, 1, 0)"


ISO = '"2024-01-15"'
JAN15, JAN1 = 45306, 45292
ROOT = (3 + math.sqrt(69)) / 10 - 1

CASES = [
    # ── 1. Numeric text in a range or an array is left out ──
    ("sum_text_col", "=SUM(tx.t)", 0), ("count_text_col", "=COUNT(tx.t)", 0), ("counta_text_col", "=COUNTA(tx.t)", 3),
    ("max_text_col", "=MAX(tx.t)", 0), ("min_text_col", "=MIN(tx.t)", 0), ("avg_text_col", "=AVERAGE(tx.t)", D0),
    ("product_text_col", "=PRODUCT(tx.t)", 0), ("median_text_col", "=MEDIAN(tx.t)", U),
    ("stdev_text_col", "=STDEV(tx.t)", D0), ("sum_mixed_col", "=SUM(mx.m)", 7), ("count_mixed_col", "=COUNT(mx.m)", 2),
    ("avg_mixed_col", "=AVERAGE(mx.m)", 3.5), ("product_mixed_col", "=PRODUCT(mx.m)", 10),
    ("median_mixed_col", "=MEDIAN(mx.m)", 3.5), ("large_mixed_col", "=LARGE(mx.m, 2)", 2),
    ("large_mixed_past", "=LARGE(mx.m, 3)", U), ("small_mixed_col", "=SMALL(mx.m, 2)", 5),
    ("stdevp_mixed_col", "=STDEV.P(mx.m)", 1.5), ("sumproduct_mixed", "=SUMPRODUCT(mx.m, o.n)", 16),  # 6 + 0 + 10
    ("countif_gt_text", '=COUNTIF(tx.t, ">2")', 0), ("countif_eq_num", "=COUNTIF(tx.t, 3)", 1),       # "3" matches 3
    ("countif_eq_text", '=COUNTIF(tx.t, "3")', 1), ("sumif_text_crit", '=SUMIF(tx.t, "3", tx.n)', 2),
    ("sumif_mixed_sum", '=SUMIF(tx.n, ">0", mx.m)', 7), ("averageif_mixed", '=AVERAGEIF(tx.n, ">1", mx.m)', 5),
    ("maxifs_mixed", '=MAXIFS(mx.m, tx.n, "<4")', 2), ("minifs_text", '=MINIFS(tx.t, tx.n, ">0")', 0),
    ("sumifs_text", '=SUMIFS(tx.t, tx.n, ">0")', 0), ("sum_const", '=SUM({1,"3",2})', 3),
    ("avg_const", '=AVERAGE({1,"3",2})', 1.5), ("max_const", '=MAX({1,"3",2})', 2), ("min_const", '=MIN({"0",1,2})', 1),
    ("median_const", '=MEDIAN({1,"30",2,3})', 2), ("var_const", '=VAR.S({1,"9",3})', 2),
    ("large_const", '=LARGE({1,"3",2}, 1)', 2), ("small_const", '=SMALL({"0",1,2}, 1)', 1),
    ("percentile_const", '=PERCENTILE({1,"9",3}, 1)', 3), ("geomean_const", '=GEOMEAN({1,"3",4})', 2),
    ("npv_text_item", '=NPV(0.1, {"100",110})', 100), ("irr_text_item", '=IRR({-100,"5",110})', 0.1),
    ("slope_text_pair", '=SLOPE({2,"9",6}, {1,2,3})', 2), ("correl_text_pair", '=CORREL({1,"9",3}, {1,2,3})', 1),
    ("forecast_text_pair", '=FORECAST(4, {2,"9",6}, {1,2,3})', 8),
    ("sum_typed", '=SUM("3", 1)', 4), ("count_typed", '=COUNT("3", 1)', 2), ("max_typed", '=MAX("3", 1)', 3),
    ("avg_typed", '=AVERAGE("3", 1)', 2), ("product_typed", '=PRODUCT("3", 2)', 6), ("sum_typed_word", '=SUM("x", 1)', V),
    ("count_typed_word", '=COUNT("x", 1)', 1), ("sum_typed_empty", '=SUM("", 1)', V),
    ("sum_typed_percent", '=SUM("50%", 1)', 1.5), ("sum_logical_typed", "=SUM(TRUE, 1)", 2),
    ("sum_logical_array", "=SUM({TRUE,1})", 1), ("sum_iferror_array", '=SUM(IFERROR({"5",1}, 0))', 1),
    ("sum_if_array", '=SUM(IF({TRUE,FALSE}, "5", 1))', 1), ("sum_unique", '=SUM(UNIQUE({2;"2";2;3}))', 5),
    ("sum_filter", '=SUM(FILTER({"4";5;6}, {1;1;0}))', 5), ("sum_plus_zero", '=SUM({1,"3",2} + 0)', 6),
    ("sum_dashes", "=SUM(--(tx.t = \"3\"))", 1), ("sum_value", '=SUM(VALUE({"1","3"}))', 4),
    # ── 2. An operator reads text as VALUE does ──
    ("op_percent", '="50%" + 1', 1.5), ("op_dollar", '="$5" + 1', 6), ("op_commas", '="1,000" + 1', 1001),
    ("op_spaces", '=" 5 " + 1', 6), ("op_brackets", '="(5)" + 1', -4), ("op_exponent", '="1e3" + 1', 1001),
    ("op_minus_dollar", '="-$5" + 0', -5), ("op_two_texts", '="5%" * "200"', 10), ("op_negate", '=-"50%"', -0.5),
    ("op_percent_sign", '="50%"%', 0.005), ("op_commas_dec", '="$1,234.50" * 2', 2469), ("op_dot5", '=".5" + 0', 0.5),
    ("op_5dot", '="5." + 0', 5), ("op_plus", '="+5" + 0', 5), ("op_time", '="10:30" + 0', 0.4375),
    ("op_date", f"={ISO} + 1", JAN15 + 1), ("op_empty", '="" + 1', V), ("op_true_text", '="TRUE" + 1', V),
    ("op_hex", '="0x10" + 1', V), ("op_minus_minus", '="--5" + 0', V), ("op_nan", '="NaN" + 0', V),
    ("op_inf", '="inf" + 0', V), ("op_infinity", '="Infinity" + 0', V), ("op_underscore", '="1_000" + 0', V),
    ("op_power", '="3" ^ "2"', 9), ("op_divide_zero", '=1 / "0"', D0), ("op_array", '=SUM({"50%","$2"} * 1)', 2.5),
    ("fn_round", '=ROUND("50%", 1)', 0.5), ("fn_sqrt", '=SQRT("16")', 4), ("fn_abs", '=ABS("-$5")', 5),
    ("op_compare_text", b('"50%" = 0.5'), 0), ("op_compare_gt", b('"5" > 1000'), 1),   # text is above every number
    # ── 3. Text that is no number where a number or a flag is taken ──
    ("arg_round", '=ROUND(2.345, "x")', V), ("arg_round_num", '=ROUND(2.345, "1")', 2.3),
    ("arg_round_empty", '=ROUND(2.345, "")', V), ("arg_roundup", '=ROUNDUP(1.234, "x")', V),
    ("arg_trunc", '=TRUNC(1.234, "x")', V), ("arg_mod", '=MOD(7, "x")', V), ("arg_power", '=POWER("x", 2)', V),
    ("arg_log", '=LOG(8, "x")', V), ("arg_log_num", '=LOG(8, "2")', 3), ("arg_ceiling", '=CEILING(2.5, "x")', V),
    ("arg_floor", '=FLOOR(2.5, "x")', V), ("arg_mround", '=MROUND(2.5, "x")', V), ("arg_abs", '=ABS("x")', V),
    ("arg_left", '=LEN(LEFT("apple", "x"))', V), ("arg_left_num", '=LEN(LEFT("apple", "2"))', 2),
    ("arg_right", '=LEN(RIGHT("apple", "x"))', V), ("arg_mid_start", '=LEN(MID("apple", "x", 1))', V),
    ("arg_mid_len", '=LEN(MID("apple", 1, "x"))', V), ("arg_rept", '=LEN(REPT("a", "x"))', V),
    ("arg_rept_num", '=LEN(REPT("a", "3"))', 3), ("arg_find", '=FIND("a", "bab", "x")', V),
    ("arg_search", '=SEARCH("a", "bab", "x")', V), ("arg_replace", '=LEN(REPLACE("abc", "x", 1, "z"))', V),
    ("arg_substitute", '=LEN(SUBSTITUTE("aaa", "a", "b", "x"))', V),
    ("arg_textjoin_flag", '=LEN(TEXTJOIN(",", "x", "a", "b"))', V),
    ("arg_textjoin_true", '=LEN(TEXTJOIN(",", "TRUE", "a", "", "b"))', 3),
    ("arg_pmt_rate", '=PMT("x", 12, 1000)', V), ("arg_pmt_type", '=PMT(0.05, 12, 1000, 0, "x")', V),
    ("arg_pv", '=PV(0.05, "x", 100)', V), ("arg_fv", '=FV(0.05, 12, "x")', V), ("arg_nper", '=NPER(0.05, "x", 1000)', V),
    ("arg_rate_guess", '=RATE(12, -100, 1000, 0, 0, "x")', V), ("arg_ipmt", '=IPMT(0.05, "x", 12, 1000)', V),
    ("arg_ppmt", '=PPMT(0.05, 1, "x", 1000)', V), ("arg_sln", '=SLN("x", 0, 5)', V), ("arg_syd", '=SYD(100, 0, 5, "x")', V),
    ("arg_db_month", '=DB(1000, 100, 5, 1, "x")', V), ("arg_ddb_factor", '=DDB(1000, 100, 5, 1, "x")', V),
    ("arg_ddb_factor_num", '=DDB(10000, 1000, 5, 1, "2")', 4000), ("arg_vdb_flag", '=VDB(10000, 1000, 5, 1, 3, 2, "x")', V),
    ("arg_effect", '=EFFECT("x", 4)', V), ("arg_nominal", '=NOMINAL(0.05, "x")', V), ("arg_rri", '=RRI("x", 100, 200)', V),
    ("arg_cumipmt", '=CUMIPMT(0.01, 12, 1000, 1, 12, "x")', V), ("arg_npv_rate", '=NPV("x", 100)', V),
    ("arg_irr_guess", '=IRR({-100,110}, "x")', V), ("arg_mirr", '=MIRR({-100,110}, "x", 0.1)', V),
    ("arg_date", '=DATE("x", 1, 1)', V), ("arg_date_num", '=DATE("2024", "1", "15")', JAN15),
    ("arg_time", '=TIME("x", 0, 0)', V), ("arg_edate", '=EDATE(45306, "x")', V), ("arg_edate_num", '=EDATE(45306, "0")', JAN15),
    ("arg_eomonth", '=EOMONTH(45306, "x")', V), ("arg_weekday", '=WEEKDAY(45306, "x")', V),
    ("arg_weekday_num", '=WEEKDAY(45306, "2")', 1), ("arg_weeknum", '=WEEKNUM(45306, "x")', V),
    ("arg_yearfrac", '=YEARFRAC(45306, 45406, "x")', V), ("arg_yearfrac_empty", '=YEARFRAC(45306, 45406, "")', V),
    ("arg_days360", '=DAYS360(45306, 45406, "x")', V), ("arg_workday", '=WORKDAY(45306, "x")', V),
    ("arg_networkdays", '=NETWORKDAYS("x", 45306)', V), ("arg_accrint", '=ACCRINT(45306, 45400, 45350, 0.1, "x", 2)', V),
    ("arg_index", '=INDEX({1,2,3}, "x")', V), ("arg_index_num", '=INDEX({1,2,3}, "2")', 2),
    ("arg_choose", '=CHOOSE("x", 10, 20)', V), ("arg_choose_num", '=CHOOSE("2", 10, 20)', 20),
    ("arg_match_type", '=MATCH(2, {1,2,3}, "x")', V), ("arg_xmatch_mode", '=XMATCH(2, {1,2,3}, "x")', V),
    ("arg_xlookup_mode", '=XLOOKUP(2, {1,2,3}, {4,5,6}, 0, "x")', V), 
    ("arg_hlookup_flag", '=HLOOKUP(4, {1,2,4,7,9}, 1, "x")', V),
    ("arg_offset", '=SUM(OFFSET(o.n, "x", 0))', V), ("arg_large", '=LARGE({1,2,3}, "x")', V),
    ("arg_large_num", '=LARGE({1,2,3}, "2")', 2), ("arg_percentile", '=PERCENTILE({1,2,3}, "x")', V),
    ("arg_quartile", '=QUARTILE({1,2,3}, "x")', V), ("arg_norm_flag", '=NORM.DIST(1, 0, 1, "x")', V),
    ("arg_norm_flag_true", '=NORM.DIST(0, 0, 1, "TRUE")', 0.5), ("arg_norm_inv", '=NORM.INV("x", 0, 1)', V),
    ("arg_forecast", '=FORECAST("x", {1,2}, {1,2})', V), ("arg_sequence", '=SUM(SEQUENCE("x"))', V),
    ("arg_sequence_num", '=SUM(SEQUENCE("3"))', 6), ("arg_sort_index", '=SUM(SORT({3;1;2}, "x"))', V),
    ("arg_if", '=IF("x", 1, 2)', V), ("arg_if_true", '=IF("TRUE", 1, 2)', 1), ("arg_if_empty", '=IF("", 1, 2)', V),
    ("arg_not", b('NOT("x")'), V), ("arg_and_typed", b('AND("x", TRUE)'), 1), ("arg_iseven", b('ISEVEN("x")'), V),
    ("arg_address", '=LEN(ADDRESS("x", 1))', V), ("arg_sin", '=SIN("x")', V), ("arg_year", '=YEAR("x")', V),
    # ── 4. Date-shaped text handed on is text; a date is its serial ──
    ("n_iferror", f"=N(IFERROR({ISO}, 0))", 0), ("n_ifna", f"=N(IFNA({ISO}, 0))", 0),
    ("n_iferror_fallback", f"=N(IFERROR(1/0, {ISO}))", 0), ("n_ifna_fallback", f"=N(IFNA(NA(), {ISO}))", 0),
    ("n_iferror_date", "=N(IFERROR(DATE(2024,1,15), 0))", JAN15), ("n_ifna_date", "=N(IFNA(DATE(2024,1,15), 0))", JAN15),
    ("n_nested_if", f"=N(IFERROR(IF(TRUE, {ISO}, 1), 0))", 0), ("n_nested_iferror", f"=N(IF(TRUE, IFERROR({ISO}, 0), 1))", 0),
    ("n_nested_date", "=N(IF(TRUE, IFERROR(DATE(2024,1,15), 0), 1))", JAN15), ("n_choose", f"=N(CHOOSE(2, 1, {ISO}))", 0),
    ("n_switch", f"=N(SWITCH(1, 1, {ISO}, 0))", 0), ("n_switch_default", f"=N(SWITCH(9, 1, 0, {ISO}))", 0),
    ("n_ifs", f"=N(IFS(FALSE, 1, TRUE, {ISO}))", 0), ("n_lambda", f"=N(LAMBDA(x, x)({ISO}))", 0),
    ("n_lambda_iferror", f"=N(LAMBDA(x, IFERROR(x, 0))({ISO}))", 0), ("n_lambda_date", "=N(LAMBDA(x, IFERROR(x, 0))(DATE(2024,1,15)))", JAN15),
    ("n_let_if", f"=N(LET(x, {ISO}, IF(TRUE, x, 0)))", 0), ("n_let_iferror", f"=N(LET(x, {ISO}, IFERROR(x, 0)))", 0),
    ("n_let_inside", f"=LET(x, {ISO}, N(IFERROR(x, 0)))", 0), ("n_let_two", f"=LET(x, {ISO}, y, x, N(y))", 0),
    ("n_let_let", f"=N(LET(x, {ISO}, LET(y, x, CHOOSE(1, y))))", 0), ("n_let_date", "=N(LET(x, DATE(2024,1,15), IF(TRUE, x, 0)))", JAN15),
    ("n_let_shadow", f"=LET(x, {ISO}, N(LET(x, DATE(2024,1,15), x)))", JAN15),
    ("n_let_unused", f"=LET(x, {ISO}, y, DATE(2024,1,15), N(IF(FALSE, x, y)))", JAN15),
    ("n_concat_op", '=N("2024" & "-01-15")', 0), ("n_text", '=N(TEXT(DATE(2024,1,15), "yyyy-mm-dd"))', 0),
    ("n_left", f"=N(LEFT({ISO}, 10))", 0), ("n_trim", f"=N(TRIM({ISO}))", 0), ("n_concat", f"=N(CONCAT({ISO}))", 0),
    ("n_substitute", '=N(SUBSTITUTE("2024/01/15", "/", "-"))', 0), ("n_index", '=N(INDEX({"2024-01-15","x"}, 1))', 0),
    ("n_iferror_index", '=N(IFERROR(INDEX({"2024-01-15","x"}, 1), 0))', 0),
    ("n_xlookup", '=N(XLOOKUP(1, {1,2}, {"2024-01-15","x"}))', 0), ("n_xlookup_else", f"=N(XLOOKUP(9, {{1,2}}, {{1,2}}, {ISO}))", 0),
    ("n_number_text", '=N(IFERROR("5", 0))', 0), ("n_time_text", '=N(IFERROR("10:30", 0))', 0),
    ("n_true_text", '=N(IFERROR("TRUE", 0))', 0), ("n_max_typed", f"=N(MAX({ISO}, 1))", JAN15), ("n_value", f"=N(VALUE({ISO}))", JAN15),
    ("n_date_plus", f"=N(IFERROR({ISO} + 0, 0))", JAN15), ("n_eomonth", "=N(IFERROR(EOMONTH(45306, 0), 0))", 45322),
    ("istext_iferror", b(f"ISTEXT(IFERROR({ISO}, 0))"), 1), ("istext_ifna", b(f"ISTEXT(IFNA({ISO}, 0))"), 1),
    ("istext_date", b("ISTEXT(IFERROR(DATE(2024,1,15), 0))"), 0), ("isnumber_iferror", b(f"ISNUMBER(IFERROR({ISO}, 0))"), 0),
    ("isnumber_date", b("ISNUMBER(IFERROR(DATE(2024,1,15), 0))"), 1), ("isnontext_iferror", b(f"ISNONTEXT(IFERROR({ISO}, 0))"), 0),
    ("isnontext_date", b("ISNONTEXT(IFNA(DATE(2024,1,15), 0))"), 1), ("type_iferror", f"=TYPE(IFERROR({ISO}, 0))", 2),
    ("type_date", "=TYPE(IFERROR(DATE(2024,1,15), 0))", 1), ("type_let", f"=TYPE(LET(x, {ISO}, IFS(TRUE, x)))", 2),
    ("type_array", '=TYPE(IFERROR({1,2}, 0))', 64), ("type_true", "=TYPE(IFERROR(TRUE, 0))", 4),
    ("item_text", f"=INDEX(N(IF({{TRUE,FALSE}}, {ISO}, DATE(2024,1,1))), 1)", 0),
    ("item_date", f"=INDEX(N(IF({{TRUE,FALSE}}, {ISO}, DATE(2024,1,1))), 2)", JAN1),
    ("item_sum", '=SUM(N(IFERROR({1,"2024-01-15"}, 0)))', 1), ("item_sum_ifna", '=SUM(N(IFNA({3,"2024-01-15",4}, 0)))', 7),
    ("item_istext", f"=SUMPRODUCT(--ISTEXT(IF({{TRUE,FALSE,TRUE}}, {ISO}, 1)))", 2),
    ("item_isnumber", f"=SUMPRODUCT(--ISNUMBER(IF({{TRUE,FALSE,TRUE}}, {ISO}, DATE(2024,1,1))))", 1),
    ("item_isnontext", '=SUMPRODUCT(--ISNONTEXT(IFERROR({1,"2024-01-15",TRUE}, 0)))', 2),
    ("item_iferror_mix", '=SUM(N(IFERROR({1,2}/{0,1}, "2024-01-15")))', 2),
    ("item_let", '=LET(x, IF({TRUE,FALSE}, "2024-01-15", DATE(2024,1,1)), SUM(N(x)))', JAN1),
    ("item_choose", f"=SUM(N(CHOOSE({{1,2}}, {ISO}, DATE(2024,1,1))))", JAN1),
    ("item_switch", "=SUM(SWITCH({1,2}, 1, 5, 2, 6))", 11), ("item_ifs", "=SUM(IFS({TRUE,FALSE}, 5, TRUE, 6))", 11),
    ("item_unique", '=SUMPRODUCT(--ISTEXT(UNIQUE({"2024-01-15";"2024-01-15";"x"})))', 2),
    ("cmp_text_above", b(f"IFERROR({ISO}, 0) > 99999"), 1), ("cmp_not_date", b(f"IFERROR({ISO}, 0) = DATE(2024,1,15)"), 0),
    ("cmp_same_text", b(f"IFERROR({ISO}, 0) = {ISO}"), 1), ("len_handed", f"=LEN(IFERROR({ISO}, 0))", 10),
    ("len_date", "=LEN(IFERROR(DATE(2024,1,15), 0))", 5), ("len_date_let", "=LET(d, DATE(2024,1,15), LEN(d))", 5),
    ("add_handed", f"=IFERROR({ISO}, 0) + 1", JAN15 + 1), ("year_handed", f"=YEAR(IFERROR({ISO}, 0))", 2024),
    # ── 5. A LET name that holds an error ──
    ("let_ifna", "=LET(x, NA(), IFNA(x, 7))", 7), ("let_iferror", "=LET(x, 1/0, IFERROR(x, 3))", 3),
    ("let_ifna_div", "=LET(x, 1/0, IFNA(x, 3))", D0), ("let_unread", "=LET(x, 1/0, 5)", 5),
    ("let_iserror", b("LET(x, 1/0, ISERROR(x))"), 1), ("let_isna", b("LET(x, NA(), ISNA(x))"), 1),
    ("let_isna_div", b("LET(x, 1/0, ISNA(x))"), 0), ("let_iserr_na", b("LET(x, NA(), ISERR(x))"), 0),
    ("let_chain", "=LET(x, 1/0, y, x + 1, IFERROR(y, 9))", 9), ("let_chain_unread", "=LET(x, 1/0, y, x + 1, 4)", 4),
    ("let_if_skips", "=LET(x, 1/0, IF(TRUE, 1, x))", 1), ("let_if_reads", "=LET(x, 1/0, IF(FALSE, 1, x))", D0),
    ("let_direct", "=LET(x, NA(), x)", NA), ("let_choose_skips", "=LET(x, NA(), CHOOSE(2, x, 5))", 5),
    ("let_type", "=LET(x, NA(), TYPE(x))", 16), ("let_count", "=LET(x, NA(), COUNT(x, 1))", 1),
    ("let_counta", "=LET(x, NA(), COUNTA(x, 1))", 2), ("let_sum", "=LET(x, NA(), SUM(x, 1))", NA),
    ("let_iferror_sum", "=LET(x, 1/0, IFERROR(SUM(1, x), 4))", 4), ("let_shadow", "=LET(x, 1/0, LET(x, 2, x))", 2),
    ("let_num_error", "=LET(x, SQRT(-1), IFERROR(x, 6))", 6), ("let_num_kept", "=LET(x, SQRT(-1), x + 1)", U),
    ("let_value_error", '=LET(x, VALUE("a"), IFERROR(x, 1))', 1), ("let_match", "=LET(x, MATCH(9, {1,2}, 0), IF(ISNA(x), 0, x))", 0),
    ("let_isnumber", b("LET(x, NA(), ISNUMBER(x))"), 0), ("let_istext", b("LET(x, NA(), ISTEXT(x))"), 0),
    ("let_concat", '=LET(x, 1/0, LEN(x & "a"))', D0), ("let_array", "=LET(x, {1,2}/{0,1}, SUM(IFERROR(x, 0)))", 2),
    ("let_array_count", "=LET(x, {1,2}/{0,1}, COUNT(x))", 1), ("let_lambda", "=LET(f, LAMBDA(a, 1/a), IFERROR(f(0), 8))", 8),
    ("let_lambda_arg", "=LET(f, LAMBDA(a, IFERROR(a, 8)), f(1/0))", 8), ("let_switch", "=LET(x, NA(), SWITCH(1, 1, 2, x))", 2),
    ("let_ifs", "=LET(x, NA(), IFS(TRUE, 3, TRUE, x))", 3), ("let_and", b("LET(x, NA(), AND(ISNUMBER(x), TRUE))"), 0),
    ("let_xlookup_else", "=LET(x, 1/0, XLOOKUP(1, {1,2}, {5,6}, x))", 5),
    ("count_error", "=COUNT(NA(), 1)", 1), ("counta_error", "=COUNTA(NA(), 1)", 2), ("xlookup_na_else", "=XLOOKUP(1, {1,2}, {5,6}, NA())", 5),
    ("lambda_unread", "=LAMBDA(a, 5)(1/0)", 5), ("lambda_iferror", "=LAMBDA(a, IFERROR(a, 8))(1/0)", 8),
    ("let_lambda_called", "=LET(f, LAMBDA(a, 1/a), IFERROR(f(2), 8))", 0.5), ("let_ref", "=LET(x, INDEX({1,2}, 5), IFERROR(x, 2))", 2),
    ("let_first_error", "=LET(x, NA(), y, 1/0, IFERROR(x, 0) + IFERROR(y, 1))", 1), ("let_isna_text", b('LET(x, NA(), IFNA(x, "a") = "a")'), 1),
    # ── 6. Serials below 0 and after 9999-12-31 ──
    ("year_neg_frac", "=YEAR(-0.5)", U), ("month_neg_frac", "=MONTH(-0.5)", U), ("day_neg_frac", "=DAY(-0.5)", U),
    ("weekday_neg", "=WEEKDAY(-1)", U), ("weeknum_neg", "=WEEKNUM(-1)", U), ("hour_neg", "=HOUR(-0.5)", U),
    ("minute_neg", "=MINUTE(-0.5)", U), ("second_neg", "=SECOND(-0.5)", U), ("edate_neg_frac", "=EDATE(-0.5, 0)", U),
    ("edate_to_neg", "=EDATE(10, -1)", U), ("eomonth_neg", "=EOMONTH(-1, 0)", U), ("year_day0", "=YEAR(0.5)", 1900),
    ("year_last", "=YEAR(2958465)", 9999), ("year_last_time", "=YEAR(2958465.9)", 9999), ("year_past", "=YEAR(2958466)", U),
    ("month_past", "=MONTH(2958466)", U), ("weekday_past", "=WEEKDAY(2958466)", U), ("weeknum_past", "=WEEKNUM(2958466)", U),
    ("isoweeknum_past", "=ISOWEEKNUM(2958466)", U), ("hour_past", "=HOUR(2958466.5)", U), ("edate_past", "=EDATE(2958465, 1)", U),
    ("edate_back", "=EDATE(2958465, -1)", 2958434), ("eomonth_last", "=EOMONTH(2958465, 0)", 2958465),
    ("eomonth_past", "=EOMONTH(2958465, 1)", U), ("date_10000", "=DATE(10000, 1, 1)", U), ("date_day32", "=DATE(9999, 12, 32)", U),
    ("date_month13", "=DATE(9999, 13, 1)", U), ("date_neg_year", "=DATE(-1, 1, 1)", U), ("date_last", "=DATE(9999, 12, 31)", 2958465),
    ("date_to_neg", "=DATE(1900, 1, -5)", U), ("workday_past", "=WORKDAY(2958465, 1)", U), ("workday_neg", "=WORKDAY(2, -5)", U),
    ("days_neg", "=DAYS(-1, 5)", U), ("days_past", "=DAYS(2958466, 1)", U), ("datedif_neg", '=DATEDIF(-1, 5, "d")', U),
    ("yearfrac_neg", "=YEARFRAC(-1, 5)", U), ("networkdays_neg", "=NETWORKDAYS(-1, 5)", U), ("days360_neg", "=DAYS360(-1, 5)", U),
    ("date_arith_past", "=DATE(9999, 12, 31) + 1", 2958466), ("date_arith_neg", "=DATE(1900, 1, 1) - 5", -4),
    # ── 7. XMATCH and XLOOKUP across types: number < text < FALSE < TRUE ──
    ("xm_larger_text", '=XMATCH(10, {1,"z",TRUE}, 1)', 2), ("xm_smaller_text", '=XMATCH(FALSE, {1,"a",TRUE}, -1)', 2),
    ("xm_text_to_number", '=XMATCH("a", {1,TRUE}, -1)', 1), ("xm_text_to_logical", '=XMATCH("a", {1,TRUE}, 1)', 2),
    ("xm_true_smaller", '=XMATCH(TRUE, {1,"z",FALSE}, -1)', 3), ("xm_none_smaller", '=XMATCH(5, {"a",TRUE}, -1)', NA),
    ("xm_none_larger", '=XMATCH(TRUE, {1,"a",FALSE}, 1)', NA), ("xm_exact_type", '=XMATCH(1, {TRUE,"1",1})', 3),
    ("xm_smaller_same_kind", '=XMATCH(5, {"a",3,TRUE,4}, -1)', 4), ("xl_smaller_text", '=XLOOKUP(FALSE, {1,"a",TRUE}, {7,8,9}, 0, -1)', 8),
    ("xl_row_by_col", "=XLOOKUP(4, {1,2,4,7,9}, {4;1;9;2;7})", V), ("xl_col_by_row", "=XLOOKUP(4, {1;2;4;7;9}, {4,1,9,2,7})", V),
    ("xl_lengths", "=XLOOKUP(2, {1,2,3}, {4,5})", V), ("xl_same", "=XLOOKUP(2, {1,2,3}, {4,5,6})", 5),
    # ── 8. DDB, VDB, MODE, XNPV, XIRR ──
    ("ddb_factor0", "=DDB(10000, 1000, 5, 2, 0)", U), ("ddb_factor_false", "=DDB(10000, 1000, 5, 2, FALSE)", U),
    ("ddb_factor_neg", "=DDB(10000, 1000, 5, 2, -1)", U), ("ddb_factor_true", "=DDB(10000, 1000, 5, 1, TRUE)", 2000),
    ("ddb_neg_salvage", "=DDB(10000, -1000, 5, 2, 1.5)", U), ("ddb_neg_cost", "=DDB(-10000, 1000, 5, 2)", U),
    ("ddb_past_life", "=DDB(10000, 1000, 5, 6)", U), ("ddb_period0", "=DDB(10000, 1000, 5, 0)", U),
    ("ddb_salvage_above", "=DDB(1000, 2000, 5, 1)", 0), ("ddb_zero_salvage", "=DDB(10000, 0, 5, 5)", 10000 * 0.6 ** 4 * 0.4),
    ("vdb_factor0", "=VDB(10000, 1000, 5, 0, 2, 0)", 3600), ("mode_logicals", "=MODE(TRUE, TRUE, 2)", NA),
    ("mode_logicals_sngl", "=MODE.SNGL(TRUE, TRUE, 2, 2)", 2), ("mode_text_array", '=MODE({"3","3",2,2})', 2),
    ("xnpv_logical", "=XNPV(0.1, {-100,TRUE,40}, {45306,45366,45473})", U),
    ("xirr_leap", "=XIRR({-100,110}, {45306,45672})", 1.1 ** (365 / 366) - 1), ("xirr_one_sign", "=XIRR({100,110}, {45306,45672})", U),
]

# (id, the column's formula, Excel's figure in each row): the export's column has
# n in A2:A4 and so on, and Excel reads the range wherever the argument is one
ROW_CASES = [
    ("rank", "=RANK(n, n)", (1, 3, 2)), ("rank_up", "=RANK(n, n, 1)", (3, 1, 2)), ("rank_eq", "=RANK.EQ(n, n)", (1, 3, 2)),
    ("rank_other", "=RANK(n, o.n)", (1, 3, 2)), ("share", "=n / PRODUCT(n)", (0.5, 1 / 6, 1 / 3)), ("product", "=PRODUCT(o.n)", (6, 6, 6)),
    ("large", "=LARGE(n, 1)", (3, 3, 3)), ("small", "=SMALL(n, 2)", (2, 2, 2)), ("large_by_row", "=LARGE(n, n)", (1, 3, 2)),
    ("npv", "=NPV(0.1, c)", [-100 / 1.1 + 60 / 1.21 + 60 / 1.331] * 3), ("npv_plus", "=c + NPV(0.1, c)", [v - 100 / 1.1 + 60 / 1.21 + 60 / 1.331 for v in (-100, 60, 60)]),
    ("npv_rate_row", "=NPV(n / 10, c)", [sum(f / (1 + r) ** i for i, f in enumerate((-100, 60, 60), 1)) for r in (0.3, 0.1, 0.2)]),
    ("irr", "=IRR(c)", [ROOT] * 3), ("irr_other", "=IRR(o.c)", [ROOT] * 3),
    ("mirr", "=MIRR(c, 0.1, 0.12)", [((60 * 1.12 + 60) / 100) ** 0.5 - 1] * 3),
    ("xnpv", "=XNPV(0.1, c, d)", [-100 + 60 / 1.1 ** (366 / 365) + 60 / 1.1 ** (731 / 365)] * 3),
    ("concat", "=LEN(CONCAT(t))", (3, 3, 3)), ("concat_two", "=LEN(CONCAT(o.t))", (3, 3, 3)),
    ("textjoin", '=LEN(TEXTJOIN("-", TRUE, t))', (5, 5, 5)), ("counta", "=COUNTA(t)", (3, 3, 3)),
    ("and", "=IF(AND(f), 1, 0)", (0, 0, 0)), ("or", "=IF(OR(f), 1, 0)", (1, 1, 1)), ("xor", "=IF(XOR(f), 1, 0)", (0, 0, 0)),
    ("sum", "=n / SUM(n)", (0.5, 1 / 6, 1 / 3)), ("average", "=n - AVERAGE(n)", (1, -1, 0)), ("max", "=MAX(n)", (3, 3, 3)),
    ("min", "=MIN(n)", (1, 1, 1)), ("count", "=COUNT(n)", (3, 3, 3)), ("countblank", "=COUNTBLANK(n)", (0, 0, 0)),
    ("countunique", "=COUNTUNIQUE(n)", (3, 3, 3)), ("median", "=MEDIAN(n)", (2, 2, 2)), ("geomean", "=GEOMEAN(n)", [6 ** (1 / 3)] * 3),
    ("stdev", "=STDEV(n)", (1, 1, 1)), ("stdev_s", "=STDEV.S(n)", (1, 1, 1)), ("stdev_p", "=STDEV.P(n)", [math.sqrt(2 / 3)] * 3),
    ("var", "=VAR(n)", (1, 1, 1)), ("var_p", "=VAR.P(n)", [2 / 3] * 3), ("mode", "=MODE(c)", (60, 60, 60)),
    ("percentile", "=PERCENTILE(n, 0.75)", (2.5, 2.5, 2.5)), ("percentile_exc", "=PERCENTILE.EXC(n, 0.5)", (2, 2, 2)),
    ("quartile", "=QUARTILE(n, 1)", (1.5, 1.5, 1.5)), ("quartile_exc", "=QUARTILE.EXC(n, 2)", (2, 2, 2)),
    ("correl", "=CORREL(n, n)", (1, 1, 1)), ("slope", "=SLOPE(c, n)", (-80, -80, -80)),           # n - 2: 1, -1, 0; c: -100, 60, 60
    ("intercept", "=INTERCEPT(c, n)", [20 / 3 + 160] * 3), ("rsq", "=RSQ(n, n)", (1, 1, 1)),
    ("forecast", "=FORECAST(n, c, n)", [20 / 3 - 80 * (x - 2) for x in (3, 1, 2)]),
    ("covar", "=COVARIANCE.S(n, c)", (-80, -80, -80)), ("covar_p", "=COVARIANCE.P(n, c)", [-160 / 3] * 3),
    ("sumproduct", "=SUMPRODUCT(n, c)", (-120, -120, -120)), ("countif", '=COUNTIF(n, ">1")', (2, 2, 2)),
    ("countif_row", "=COUNTIF(c, c)", (1, 2, 2)), ("sumif", "=SUMIF(c, c, n)", (3, 3, 3)), ("averageif", "=AVERAGEIF(c, c, n)", (3, 1.5, 1.5)),
    ("sumifs", '=SUMIFS(n, c, ">0")', (3, 3, 3)), ("maxifs", '=MAXIFS(n, c, ">0")', (2, 2, 2)),
    ("match", "=MATCH(2, n, 0)", (3, 3, 3)), ("match_row", "=MATCH(n, o.n, 0)", (1, 2, 3)), ("xmatch", "=XMATCH(2, n)", (3, 3, 3)),
    ("index", "=INDEX(n, 2)", (1, 1, 1)), ("index_row", "=INDEX(c, n)", (60, -100, 60)), ("xlookup", "=XLOOKUP(2, n, c)", (60, 60, 60)),
    ("xlookup_row", "=XLOOKUP(n, o.n, o.c)", (-100, 60, 60)), ("rows", "=ROWS(n)", (3, 3, 3)),
    ("nested", "=IF(n = LARGE(n, 1), 1, 0)", (1, 0, 0)), ("nested_rank", "=ROUND(RANK(n, n) / COUNTA(t), 2)", (0.33, 1, 0.67)),
    ("nested_iferror", "=IFERROR(LARGE(n, 9), -1)", (-1, -1, -1)), ("let_rank", "=LET(x, n, x * 2)", (6, 2, 4)),
    ("let_product", "=LET(p, PRODUCT(n), n / p)", (0.5, 1 / 6, 1 / 3)), ("sum_expression", "=SUM(n * 2)", (12, 12, 12)),
    ("large_expression", "=LARGE(n * 2, 1)", (6, 6, 6)), ("product_expression", "=PRODUCT(n * 2)", (48, 48, 48)),
    ("npv_expression", "=NPV(0, c * 2)", (40, 40, 40)), ("irr_expression", "=IRR(c * 2)", [ROOT] * 3),
    ("max_expression", "=MAX(n - 1)", (2, 2, 2)), ("and_expression", "=IF(AND(n > 1), 1, 0)", (0, 0, 0)),
    ("textjoin_expression", '=LEN(TEXTJOIN("-", TRUE, t & "z"))', (8, 8, 8)),
]

# A difference from Excel's figure that an item already holds
HELD = {
    "let_lambda_arg": "F-LET-LAMBDA-CALLED-BY-NAME", "let_lambda_called": "F-LET-LAMBDA-CALLED-BY-NAME",
    "n_lambda_iferror": "E-LAMBDA-BODY-READ-UNEVALUATED", "item_let": "E-TYPED-TEXT-ITEMS-THROUGH-A-NAME",
    "item_choose": "E-CHOOSE-SWITCH-IFS-OF-AN-ARRAY", "item_switch": "E-CHOOSE-SWITCH-IFS-OF-AN-ARRAY",
    "item_ifs": "E-CHOOSE-SWITCH-IFS-OF-AN-ARRAY", "countunique": "E-COUNTUNIQUE-IN-A-ROW-FORMULA",
}
HELD |= {cid: "E-NUMBER-TEXT-IN-ARGUMENTS" for cid in ("op_negate", "op_percent_sign", "fn_round", "fn_abs", "arg_norm_flag_true")}
HELD |= {cid: "E-ERROR-IN-AN-ARGUMENT" for cid in (
    "let_count", "let_counta", "let_xlookup_else", "count_error", "counta_error", "xlookup_na_else", "lambda_unread", "lambda_iferror")}
HELD |= {cid: "E-DATES-PAST-9999-ELSEWHERE" for cid in ("weekday_past", "weeknum_past", "isoweeknum_past", "days_past")}

# The workbook's figure is off Excel's, and an item holds it
HELD_IN_WORKBOOK = {cid: "E-EXPORT-ROW-FORMULA-OVER-A-RANGE" for cid in (
    "sum_expression", "large_expression", "product_expression", "npv_expression", "max_expression", "textjoin_expression")}
HELD_IN_WORKBOOK["n_let_date"] = "E-EXPORT-DATE-THROUGH-A-CHOICE"

# A difference from Excel's figure that a done item or an ADR decided on purpose
DATE_TEXT = "ADR-054 (decided): text written as a date compares as the date, and a date is its YYYY-MM-DD as text"
DECIDED = {
    "cmp_text_above": DATE_TEXT, "cmp_not_date": DATE_TEXT, "len_date": DATE_TEXT, "len_date_let": DATE_TEXT,
    "and_expression": "ADR-058's addendum, decision 4 (the maintainer, 2026-12-17): an expression in AND is the row's",
}

# LibreOffice is no judge of these: why
TYPED = "LibreOffice refuses a number typed as text in SUM and its like (SESSIONS-AUDIT.md)"
LOGICAL = "LibreOffice has no logical type"
DAY1 = "LibreOffice's day 1 is 1899-12-31, and it has dates past 9999"
JUDGE_OFF = {
    "sum_typed": TYPED, "max_typed": TYPED, "avg_typed": TYPED, "product_typed": TYPED, "sum_typed_percent": TYPED,
    "npv_text_item": TYPED, "arg_and_typed": TYPED, "arg_large_num": TYPED, "sum_logical_array": LOGICAL, "type_true": LOGICAL,
    "mode_logicals_sngl": LOGICAL, "xm_smaller_text": LOGICAL, "xm_text_to_logical": LOGICAL, "xm_true_smaller": LOGICAL,
    "xm_exact_type": LOGICAL, "xl_smaller_text": LOGICAL, "year_day0": DAY1, "date_arith_past": DAY1, "date_arith_neg": DAY1,
    "days_past": DAY1,
    "n_let_shadow": "LibreOffice reads a LET inside a LET's calculation as #NAME?",
    "ddb_salvage_above": "LibreOffice refuses a salvage above the cost", "vdb_factor0": "LibreOffice refuses a factor of 0",
}


def quoted(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def calculate(path, model):
    with open(path, "w") as f:
        f.write(model)
    out = subprocess.run([FORGE, "calculate", path, "--dry-run"], capture_output=True, text=True)
    return out.returncode, out.stdout + out.stderr


def failure(text):
    """The error a refused model names, or REFUSED, and Forge's line."""
    err = re.search(r"Error:.*", text)
    line = err.group(0) if err else text.strip().splitlines()[-1]
    for message, code in FORGE_MESSAGES.items():
        if message in line:
            return code, line
    code = re.search(CODES, line)
    return (code.group(0) if code else REFUSED), line


def scalar(cid, formula, workdir):
    path = os.path.join(workdir, f"rc53_{cid}.yaml")
    code, text = calculate(path, DATA + f"out:\n  r: {{formula: {quoted(formula)}}}\n")
    if code:
        got, line = failure(text)
        if got == REFUSED:  # no code in the message: an error all the same when IFERROR catches it
            caught = calculate(path, DATA + f"out:\n  r: {{formula: {quoted(f'=IFERROR({formula[1:]}, -9)')}}}\n")[1]
            got = ANY_ERROR if re.search(r"^\s+out\.r = -9$", caught, re.M) else REFUSED
        return got, line
    m = re.search(r"^\s+out\.r = (.*)$", text, re.M)
    return (to_num(m.group(1)) if m else "no out.r"), text


def column(cid, formula, workdir):
    path = os.path.join(workdir, f"rc53_row_{cid}.yaml")
    with open(path, "w") as f:
        f.write(DATA + ROWS + f"  z: {quoted(formula)}\n")
    ran = subprocess.run([FORGE, "calculate", path, "--dry-run", "--only", "r.z"], capture_output=True, text=True)
    text = ran.stdout + ran.stderr
    if ran.returncode:
        return failure(text)
    m = re.search(r"^\s+z = \[(.*)\]$", text, re.M)
    return (tuple(to_num(x) for x in m.group(1).split(",")) if m else "no r.z"), text


def same(got, want):
    if isinstance(want, (tuple, list)):
        return isinstance(got, (tuple, list)) and len(got) == len(want) and all(map(same, got, want))
    if isinstance(want, str) or isinstance(got, str) or got is None:
        return got == want or (got == ANY_ERROR and want.startswith("#") if isinstance(want, str) else False)
    return not isinstance(got, (tuple, list)) and abs(got - want) <= 1e-9 * max(1.0, abs(want))


def exported(scalars, rows, workdir):
    """LibreOffice's figures for the workbook `forge export` writes of the
    cases Forge answers, its cached values taken out: (scalars, columns)."""
    path = os.path.join(workdir, "rc53_all.yaml")
    with open(path, "w") as f:
        f.write(DATA + ROWS + "".join(f"  z_{cid}: {quoted(formula)}\n" for cid, formula in rows))
        f.write("out:\n" + "".join(f"  {cid}: {{formula: {quoted(formula)}}}\n" for cid, formula in scalars))
    x, s = os.path.join(workdir, "rc53_all.xlsx"), os.path.join(workdir, "rc53_bare.xlsx")
    ran = subprocess.run([FORGE, "export", path, x], capture_output=True, text=True)
    if ran.returncode:
        raise SystemExit("export failed: " + ran.stdout[-500:] + ran.stderr[-500:])
    with zipfile.ZipFile(x) as zin, zipfile.ZipFile(s, "w", zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            if item.filename.startswith("xl/worksheets/"):
                data = re.sub(rb"(<c [^>]*>)(<f[^>]*>[^<]*</f>)<v>[^<]*</v>", rb"\1\2", data)
            zout.writestr(item, data)
    out = os.path.join(workdir, "lo_rc53")
    shutil.rmtree(out, ignore_errors=True)
    subprocess.run(["soffice", "--headless", "--convert-to",
                    "csv:Text - txt - csv (StarCalc):44,34,76,1,,0,false,true,false,false,false,-1",
                    "--outdir", out, s], capture_output=True)
    read = lambda sheet: list(csv.reader(open(os.path.join(out, f"rc53_bare-{sheet}.csv"))))
    one = {row[0]: to_num(row[1]) for row in read("out")[1:]}
    table = read("r")
    many = {head[2:]: tuple(to_num(row[i]) for row in table[1:]) for i, head in enumerate(table[0]) if head.startswith("z_")}
    return one, many


ABOUT = """_forge_version: "5.7.0"
s:
  x: {{formula: "=MC.Discrete({{{low},{high}}}, {{0.5,0.5}})"}}
  pick: 1
  profit: {{formula: "=IF(s.pick = 1, s.x, 0)"}}
decision:
  maximize: s.profit
  options:
    go: {{scalars: {{}}}}
    stop: {{scalars: {{s.pick: 0}}}}
monte_carlo: {{enabled: true, iterations: 2000, seed: 1, sampling: latin_hypercube, outputs: [{{variable: s.profit}}]}}
"""


def about(workdir):
    """What forge simulate prints a value of information as. Going earns 2v or
    -2.002v at even odds against 0 for stopping, so knowing x first is worth v
    (half of 2v), and the hypercube draws each half exactly."""
    new = held = 0
    values = (5, 20, 99.6, 100, 150, 200, 500, 730, 990, 1000, 1200, 250000)
    path = os.path.join(workdir, "rc53_about.yaml")
    for v in values:
        with open(path, "w") as f:
            f.write(ABOUT.format(low=-2.002 * v, high=2 * v))
        out = subprocess.run([FORGE, "simulate", path], capture_output=True, text=True).stdout
        m = re.search(r"EVPI\) is worth about ([\d,.]+);", out)
        got = float(m.group(1).replace(",", "")) if m else None
        if got != v:
            known = 100 <= v < 1000 and v % 10 == 0
            held, new = held + known, new + (not known)
            print(f"EVPI {v}: printed about {got}" + ("  held: E-SIMULATE-ABOUT-DROPS-ZEROS" if known else "  <- NEW"))
    print(f"== rc53 about: {len(values)} values of information, {held} held by an item, {new} new")
    return new


def main():
    workdir = "work"
    os.makedirs(workdir, exist_ok=True)
    answers = {("out", cid): scalar(cid, f, workdir) for cid, f, _ in CASES}
    answers |= {("r", cid): column(cid, f, workdir) for cid, f, _ in ROW_CASES}
    ran = lambda kind, cid: not (isinstance(got := answers[kind, cid][0], str) and got.startswith(("#", REFUSED)))
    one, many = exported([(c, f) for c, f, _ in CASES if ran("out", c)], [(c, f) for c, f, _ in ROW_CASES if ran("r", c)], workdir)
    agree = held = decided = new = off = judged = 0
    for kind, (cid, formula, want) in [("out", c) for c in CASES] + [("r", c) for c in ROW_CASES]:
        got, text = answers[kind, cid]
        book = (one if kind == "out" else many).get(cid, "not run")
        fok = same(got, want)
        # a workbook that repeats a difference of Forge's own is no second difference
        lok = book == "not run" or cid in JUDGE_OFF or same(book, want) or (not fok and same(book, got))
        judged += book != "not run" and cid not in JUDGE_OFF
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
        if not lok and cid in HELD_IN_WORKBOOK:
            held += 1
            note += f"  the workbook, held: {HELD_IN_WORKBOOK[cid]}"
        elif not lok:
            off += 1
            note += "  <- NEW in the workbook"
        elif cid in HELD_IN_WORKBOOK:
            note += f"  <- the workbook now agrees: {HELD_IN_WORKBOOK[cid]} may be done"
        if note:
            print(f"{cid:22} {formula:46} Excel {want} Forge {got} workbook {book}{note}")
    print(f"== rc53: {len(CASES) + len(ROW_CASES)} cases, {agree} agree with Excel's figure, {held} held by an item, "
          f"{decided} decided against Excel by a done item, {new} Forge differences held by no item; "
          f"LibreOffice recalculated {judged} from the workbook, {off} off Excel's figure and held by no item")
    return new + off + about(workdir)


if __name__ == "__main__":
    # --fail: exit 1 when a difference is held by no item
    sys.exit(1 if main() and "--fail" in sys.argv[1:] else 0)
