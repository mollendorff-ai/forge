"""Known differences for generate.py (ADR-062, decision 4).

Each rule picks out one class of input where Forge differs from the judges on
purpose, or where the right answer waits for Excel. It names the functions it
covers, a test on the case, the reason and where the question is tracked. A
rule is never a whole function. The weekly report lists the rules that matched
nothing, so a fixed difference does not stay excused.

A test gets the case: fn (the function), args (the argument texts as drawn),
forge, lo, gn (the three values; -999999 for an error, text for text).
"""
import re

ERR = -999999.0


def num(a):
    """An argument as a number, or None (a date, a text, a column)."""
    try:
        return float(a)
    except (TypeError, ValueError):
        return None


def ymd(a):
    m = re.fullmatch(r"DATE\((-?\d+),(-?\d+),(-?[\d.]+)\)", a or "")
    return tuple(float(x) for x in m.groups()) if m else None


def whole(x):
    return x is not None and float(x).is_integer()


def before_march_1900(a):
    d = ymd(a)
    return d is not None and (d[0] < 1900 or (d[0] == 1900 and d[1] < 3))


def negative_serial(args):
    """Whether DATE(year, month, day) of these argument texts is below day 0
    of Excel's 1900 system (1900-01-00): a year from 0 to 1899 adds 1900, the
    year, month and day are cut towards 0, and a month out of 1 to 12 carries."""
    from datetime import date, timedelta
    try:
        y, m, d = (int(float(a)) for a in args)
    except (TypeError, ValueError):
        return False
    y = y + 1900 if 0 <= y < 1900 else y
    y, m = y + (m - 1) // 12, (m - 1) % 12 + 1
    if not 1 <= y <= 9998:
        return False
    return date(y, m, 1) + timedelta(days=d - 1) < date(1899, 12, 31)


class Rule:
    def __init__(self, rid, functions, test, reason, tracked):
        self.id, self.functions, self.test = rid, set(functions), test
        self.reason, self.tracked = reason, tracked

    def covers(self, case):
        return ("*" in self.functions or case["fn"] in self.functions) and bool(self.test(case))


RULES = [
    Rule("date-year-below-1900", ["DATE"],
         lambda c: num(c["args"][0]) is not None and 0 <= num(c["args"][0]) < 1900,
         "DATE with a year from 0 to 1899 adds 1900: Excel gives 3799-12-31 for DATE(1899,12,31), as Forge does and as Microsoft's DATE page says; both engines use the year as it is",
         "Excel, 2026-11-14 (validation/gnumeric/tests/edge/edge_excel_checks.yaml)"),
    Rule("date-negative-serial", ["DATE"],
         lambda c: negative_serial(c["args"]),
         "DATE whose day number is below 0 (DATE(1900,-1,3) is 3 November 1899): #NUM! in Excel, whose day numbers start at 0 on 1900-01-00 (Microsoft's DATE page: a result outside the date system is #NUM!), as Forge gives; both engines count back to a negative number",
         "Excel's DATE page; E-DATE-READ-AS-A-NUMBER (engine, built: DATE(1900,1,-1) is #NUM!)"),
    Rule("days360-before-march-1900", ["DAYS360"],
         lambda c: any(before_march_1900(a) for a in c["args"]),
         "DAYS360 with a date before 1900-03-01: Forge is a day off the 30/360 count of the dates' own year, month and day (DAYS360(DATE(2020,1,31), DATE(1900,2,28)) is -43172 by hand: 120 years of 360, minus 30 for January against February, plus 2 for day 30 against 28; Forge gives -43173); LibreOffice agrees in most cases and Gnumeric differs in others",
         "E-DAYS360-BEFORE-MARCH-1900 (engine)"),
    Rule("before-march-1900", ["YEARFRAC", "DAYS", "DATEDIF", "EDATE", "EOMONTH", "WEEKDAY", "WEEKNUM", "NETWORKDAYS", "WORKDAY",
                                "ACCRINT", "PRICEDISC", "YIELDDISC", "YEAR", "MONTH", "DAY", "ISOWEEKNUM"],
         lambda c: any(before_march_1900(a) for a in c["args"]),
         "A date before 1900-03-01: Excel's day numbers count the 29 February 1900 that never was, and the engines and Forge each place those dates differently (ADR-054)",
         "ADR-054"),
    Rule("value-true", ["VALUE"],
         lambda c: c["args"][0].strip('"').upper() in ("TRUE", "FALSE"),
         "VALUE(\"TRUE\"): Excel gives #VALUE!, as Forge does; both engines give 1",
         "Excel, 2026-11-14 (validation/gnumeric/tests/edge/edge_excel_checks.yaml)"),
    Rule("discount-30-360-month-end", ["PRICEDISC", "YIELDDISC"],
         lambda c: (len(c["args"]) < 5 or (num(c["args"][4]) is not None and int(num(c["args"][4])) in (0, 4))) and any(
             (d := ymd(a)) and (d[2] >= 30 or (d[1] == 2 and d[2] >= 28)) for a in c["args"][:2]),
         "PRICEDISC and YIELDDISC on 30/360 with a month-end date: Excel counts the days as Forge does (the NASD rule; PRICEDISC from 28 February 95.8333, YIELDDISC 0.03711), and both engines do not",
         "Excel, 2026-11-14 (validation/gnumeric/tests/edge/edge_excel_checks.yaml)"),
    Rule("discount-actual-actual-over-a-year", ["PRICEDISC", "YIELDDISC"],
         lambda c: len(c["args"]) > 4 and num(c["args"][4]) is not None and int(num(c["args"][4])) == 1
             and (a := ymd(c["args"][0])) and (b := ymd(c["args"][1])) and abs(b[0] - a[0]) >= 1,
         "PRICEDISC and YIELDDISC on actual/actual over more than a year: Excel divides by the average length of the years spanned, as Forge does (-4.33217); both engines divide by 365 or 366",
         "Excel, 2026-11-14 (validation/gnumeric/tests/edge/edge_excel_checks.yaml)"),
    Rule("accrint-coupon-periods", ["ACCRINT"],
         lambda c: len(c["args"]) < 7 or (num(c["args"][6]) is not None and int(num(c["args"][6])) in (0, 1, 4)),
         "ACCRINT on a 30/360 or actual/actual basis: Excel sums each coupon period on its own, as Forge does (83.3333 over month ends); both engines count the whole span at once",
         "Excel, 2026-11-14 (validation/gnumeric/tests/edge/edge_excel_checks.yaml)"),
    Rule("time-fractions", ["TIME"],
         lambda c: any(num(a) is not None and not whole(num(a)) for a in c["args"]),
         "TIME with a fraction of an hour, minute or second: Excel cuts each to a whole number, as Forge does (TIME(23,59,59.5) is 0.999988); both engines keep the fraction",
         "Excel, 2026-11-14 (validation/gnumeric/tests/edge/edge_excel_checks.yaml)"),
    Rule("syd-past-the-life", ["SYD"],
         lambda c: num(c["args"][2]) is not None and num(c["args"][3]) is not None
             and (num(c["args"][3]) > num(c["args"][2]) or num(c["args"][2]) < 1 or num(c["args"][3]) < 1),
         "SYD with a period after the life, or a life or period below 1: Excel gives #NUM!, as Forge does; both engines give a number",
         "Excel, 2026-11-14 (validation/gnumeric/tests/edge/edge_excel_checks.yaml)"),
    Rule("negative-time", ["HOUR", "MINUTE", "SECOND"],
         lambda c: num(c["args"][0]) is not None and num(c["args"][0]) < 0,
         "HOUR, MINUTE and SECOND of a negative number: Excel gives #NUM!, as Forge does; both engines count back from midnight",
         "Excel, 2026-11-14 (validation/gnumeric/tests/edge/edge_excel_checks.yaml)"),
    Rule("nper-near-zero-rate", ["NPER"],
         lambda c: num(c["args"][0]) is not None and 0 < abs(num(c["args"][0])) < 1e-6,
         "NPER at a rate near 0: Forge's answer is the exact one to 15 digits (checked with 50-digit decimal arithmetic, 2026-11-14); both engines lose digits",
         "the engines"),
    Rule("rate-without-a-near-root", ["RATE"],
         lambda c: any(v == ERR or (isinstance(v, float) and v < -0.3) for v in (c["forge"], c["lo"], c["gn"])),
         "RATE where an answer is a loss of 30% or more a period, or Forge or an engine finds none: the equation has no root near the guess of 10%, and each solver stops somewhere else",
         "T1-EXCEL-CHECKS"),
    Rule("ifs-pattern-on-numbers", ["MAXIFS", "MINIFS"],
         lambda c: any(re.search(r'"[^"]*[*?][^"]*"', a) for a in c["args"][2:]),
         "MAXIFS and MINIFS with a pattern (* or ?): Excel matches text only and gives 0 over numbers, as Forge does; LibreOffice matches numbers with it, Gnumeric gives an error",
         "Excel, 2026-11-14 (validation/gnumeric/tests/edge/edge_excel_checks.yaml)"),
    Rule("pattern-on-dates", ["COUNTIF", "COUNTIFS", "SUMIF", "SUMIFS", "AVERAGEIF", "AVERAGEIFS"],
         lambda c: any(re.fullmatch(r"[gh]\.d", a) for a in c["args"]) and any(re.search(r'"[^"]*[*?][^"]*"', a) for a in c["args"]),
         "A pattern (* or ?) over a column of dates: a date is a number in the workbook, and Excel matches a pattern with text only (MAXIFS with \"*\" over numbers is 0 in Excel, checked 2026-11-14), as Forge does; both engines match dates with it. COUNTIF over dates itself is not yet checked in Excel",
         "T1-EXCEL-CHECKS"),
    Rule("cumulative-fractions-and-extreme-rates", ["CUMIPMT", "CUMPRINC"],
         lambda c: any(num(a) is not None and not whole(num(a)) for a in c["args"][1:2] + c["args"][3:5])
             or (num(c["args"][0]) is not None and (num(c["args"][0]) >= 0.5 or num(c["args"][0]) < 1e-6)),
         "CUMIPMT and CUMPRINC with a fractional number of periods, start or end: Excel cuts them, as Forge does (CUMIPMT(0.01,10.5,1000,1,5,0) is -40.3457, checked in Excel 2026-11-14), LibreOffice does not. A rate of 50% or more or below 1E-6: the engines lose digits there, and Forge's CUMPRINC, a closed form, is the exact one (checked with fractions, 2026-11-14)",
         "Excel, 2026-11-14 (validation/gnumeric/tests/edge/edge_excel_checks.yaml); the engines"),
    Rule("weeknum-year-end-types-11-17", ["WEEKNUM"],
         lambda c: len(c["args"]) > 1 and c["args"][1] in [str(t) for t in range(11, 18)]
             and (d := ymd(c["args"][0])) is not None and d[1] == 12 and d[2] >= 25,
         "WEEKNUM with types 11 to 17 in the last week of December: Excel gives 53 (54 for type 14), as Forge and the calendar do; LibreOffice gives 1",
         "Excel, 2026-11-14 (validation/gnumeric/tests/edge/edge_excel_checks.yaml)"),
    Rule("text-date-before-march-1900", ["TEXT"],
         lambda c: num(c["args"][0]) is not None and num(c["args"][0]) < 61 and re.search(r"[ymd]", c["args"][1]),
         "TEXT of a day number before 61 (1900-03-01) in a date format: Forge #VALUE! below 0; the engines and Forge each place the days before March 1900 differently (ADR-054)",
         "ADR-054"),
    Rule("double-precision-limit", ["FORECAST", "SLOPE", "INTERCEPT", "RSQ", "CORREL", "COVARIANCE.P", "COVARIANCE.S",
                                    "CUMIPMT", "CUMPRINC", "IRR", "MIRR", "RATE", "NPER", "PMT", "PV", "FV", "IPMT", "PPMT"],
         lambda c: c.get("verdict") == "all-different" and all(isinstance(v, float) and v != ERR for v in (c["forge"], c["lo"], c["gn"]))
             and max(c["forge"], c["lo"], c["gn"]) - min(c["forge"], c["lo"], c["gn"]) <= 1e-5 * max(1.0, abs(c["lo"])),
         "All three differ, within 1E-5 of each other: the answer is a difference of large numbers, so 64-bit arithmetic leaves only a few digits (FORECAST on columns from 1 to 1E+15: about six), and Gnumeric's 80-bit arithmetic keeps more. No engine is a reference there",
         "the engines"),
    Rule("datedif-yd-from-february-29", ["DATEDIF"],
         lambda c: (d := ymd(c["args"][0])) is not None and d[1] == 2 and d[2] == 29 and c["args"][2] == '"YD"',
         "DATEDIF \"YD\" from 29 February: Excel counts from 28 February in a year without one (304), as Forge does; LibreOffice from 1 March (303)",
         "Excel, 2026-11-14 (validation/gnumeric/tests/edge/edge_excel_checks.yaml)"),
    Rule("vdb-fractional-start", ["VDB"],
         lambda c: num(c["args"][3]) is not None and not whole(num(c["args"][3])),
         "VDB with a fractional start period: Excel gives 22.22 for VDB(100,10,3,0.5,1), as Forge does; both engines give 33.33",
         "Excel, 2026-11-14 (validation/gnumeric/tests/edge/edge_excel_checks.yaml)"),
    Rule("db-fractions", ["DB"],
         lambda c: any(num(a) is not None and not whole(num(a)) for a in c["args"][2:4]),
         "DB with a fractional life or period: Forge, LibreOffice and Gnumeric each read the fraction differently, and Microsoft's page does not say. (A fractional month is cut, in Excel as in Forge and LibreOffice: checked 2026-11-14)",
         "T1-EXCEL-CHECKS"),
    Rule("pricedisc-30-360-from-february", ["PRICEDISC"],
         lambda c: (len(c["args"]) < 5 or num(c["args"][4]) == 0) and (d := ymd(c["args"][0])) is not None and d[1] == 2,
         "PRICEDISC on 30/360 from a settlement in February: both engines count the days differently from their own DAYS360, which counts 139 for DATE(1904,2,27) to DATE(1904,7,16) where their PRICEDISC counts 138 (137 from 1905-02-27); Excel and Forge count 139, as their DAYS360 does. Their YIELDDISC and basis 4 count as Forge does",
         "Excel, 2026-12-01 (validation/gnumeric/tests/edge/edge_excel_checks_2.yaml)"),
    Rule("rate-with-a-payment-near-zero", ["RATE"],
         lambda c: num(c["args"][1]) is not None and 0 < abs(num(c["args"][1])) < 1e-9,
         "RATE with a payment near 0 and a long nper: the answer is a root where the equation is nearly flat. Forge's -0.0971083946239559 for RATE(270.2,-1E-12,10) is the root to 4E-16 (60-digit decimal arithmetic, 2026-11-29); LibreOffice is off by 5E-6 and Gnumeric by 7E-4",
         "the engines"),
    Rule("db-past-double-precision", ["DB"],
         lambda c: (cost := num(c["args"][0])) and isinstance(c["forge"], float) and c["forge"] != ERR
             and 0 < abs(c["forge"]) < 1e-12 * abs(cost)
            and all(isinstance(v, float) and v != ERR and abs(v - c["forge"]) < 1e-12 * abs(cost) for v in (c["lo"], c["gn"])),
         "DB where the period's depreciation is below 1E-12 of the cost: both engines subtract the depreciation so far from the cost, which leaves 0 in 64-bit arithmetic. Excel and Forge give 1.85318141956999E-06 for DB(1E+15,1E-12,21,18,4), the value to 15 digits (60-digit decimal arithmetic, 2026-11-29). Gnumeric can keep a few of the digits instead: DB(1E+15,0.041656622346,17,17,9) is 1.07667865839719 in Forge and in 60-digit arithmetic (2026-12-09), 0 in LibreOffice and 1.11375 in Gnumeric",
         "Excel, 2026-12-01 (validation/gnumeric/tests/edge/edge_excel_checks_2.yaml)"),
    Rule("address-abs-num-past-4", ["ADDRESS"],
         lambda c: len(c["args"]) > 2 and num(c["args"][2]) is not None and int(num(c["args"][2])) > 4,
         "ADDRESS with abs_num 5 or more: #VALUE!, as Forge refuses it; both engines read 5 as 1 ($A$1)",
         "the maintainer's Excel, 2026-12-12: ADDRESS(1,1,5) #VALUE! (excel_asked.py row 25)"),
    Rule("address-r1c1-zero", ["ADDRESS"],
         lambda c: len(c["args"]) > 3 and c["args"][3] == "FALSE"
             and any(num(a) is not None and int(num(a)) == 0 for a in c["args"][:2]),
         "ADDRESS in R1C1 with a row or column of 0: Excel, as both engines, writes the relative offset of 0 bare (ADDRESS(2,0,2,FALSE) R2C, ADDRESS(0,3,3,FALSE) RC3, excel_asked.py rows 26 and 27); Forge refuses it",
         "E-ADDRESS-R1C1-ZERO (engine)"),
    Rule("logical-typed-text", ["AND", "OR", "XOR", "NOT", "IF", "IFS"],
         lambda c: any(a.startswith('"') for i, a in enumerate(c["args"])
                       if c["fn"] in ("AND", "OR", "XOR", "NOT") or (c["fn"] == "IF" and i == 0) or (c["fn"] == "IFS" and i % 2 == 0)),
         "Text typed as a condition (\"x\", \"\", \"1\", \"TRUE\"): LibreOffice refuses every text and Gnumeric skips it or reads it. Excel (excel_asked.py rows 32 to 43) reads \"TRUE\", gives #VALUE! for any other text in IF and NOT and for AND or OR with no logical value left, and skips it beside one (AND(TRUE,\"x\") TRUE); Forge skips text it cannot read and reads \"1\". XOR(\"TRUE\",TRUE) is FALSE and IFS(\"x\",1,TRUE,2) #VALUE! (rows 37 and 43)",
         "E-LOGICAL-TYPED-TEXT (engine)"),
    Rule("date-read-as-text", ["N", "TYPE", "ISNUMBER", "ISTEXT"],
         lambda c: any(re.search(r"\b[gh]\.d\b", a) or any(not is_before_march_1900(*d) for d in date_calls(a)) for a in c["args"]),
         "A date read by N, TYPE, ISNUMBER or ISTEXT: Excel reads its serial number (N(DATE(2024,1,15)) 45306, TYPE 1, ISNUMBER TRUE); Forge reads its text by ADR-054's table, and forge export writes the formula over TEXT(...) so the workbook agrees with Forge. A condition (IF, IFS, AND, OR, XOR, NOT) and SWITCH read the day number since E-DATE-READ-AS-A-NUMBER, and a DATE before 1900-03-01 is the number it is in both",
         "E-DATE-TYPE-AND-ISNUMBER and N of a date (engine)"),
    Rule("information-of-an-array", ["ISNUMBER", "ISTEXT", "ISLOGICAL", "N", "TYPE"],
         lambda c: c["args"][0].startswith("{"),
         "An information function of an array constant: Forge gives FALSE for ISNUMBER({1,2}) and 0 for N({1,2}); Excel, as both engines, reads the first value (TRUE and 1, excel_asked.py rows 44 and 45)",
         "E-INFORMATION-OF-AN-ARRAY (engine)"),
    Rule("type-of-a-formula-cell", ["TYPE"],
         lambda c: re.fullmatch(r"INDEX\([gh]\.t,\d+\)", c["args"][0]) is not None
             and c["lo"] == 8.0,
         "TYPE of a text cell that holds \"\": forge export writes it as the formula =\"\" (E-EMPTY-TEXT-EXPORTED-AS-NO-CELL, the one way LibreOffice 24.2 reads it as text), and LibreOffice's TYPE of a cell that holds a formula is 8, where Excel's TYPE page gives 2 for text, as Forge does",
         "LibreOffice's TYPE (8 for a formula), not Forge"),
    # Rules of the systematic sweep (excelin.py, AU-EXCEL-INPUT-SWEEP): each
    # reads the case's label, the input put in place of one argument
    Rule("two-dimensional-constant", ["*"],
         lambda c: "a 2-D constant" in c.get("label", "") and "refused" in c,
         "A two-dimensional array constant ({4,1;9,2}): Forge has no two-dimensional values and refuses it, naming the row and column forms to write instead; Excel and both engines read it",
         "ADR-064 (decided)"),
    Rule("row-and-column-shape", ["XLOOKUP"],
         lambda c: "a row constant" in c.get("label", ""),
         "XLOOKUP of a row against a column's values: 9 in Forge, #VALUE! in Excel and LibreOffice (a lookup across a row returns a column of return_array, which a column has one of). ROWS, COLUMNS and SUMPRODUCT tell a row from a column since E-ROW-AND-COLUMN-SHAPE (2026-12-13)",
         "E-XLOOKUP-ROW-AGAINST-COLUMN (engine)"),
    Rule("range-numeric-text", ["*"],
         lambda c: "numeric text in a cell of the range" in c.get("label", ""),
         "Numeric text (\"5\") in a cell of a range: Forge reads it as 5 in SUM, COUNT, STDEV, VAR, PERCENTILE, QUARTILE, CORREL, SLOPE, FORECAST, COVARIANCE, GEOMEAN and NPV; Excel leaves text in a reference out (its SUM, COUNT and AVERAGE pages), as LibreOffice does; Gnumeric reads it in some",
         "E-RANGE-NUMERIC-TEXT (engine)"),
    Rule("criteria-range-not-a-reference", ["COUNTIF", "COUNTIFS", "SUMIF", "SUMIFS", "AVERAGEIF", "AVERAGEIFS", "COUNTBLANK"],
         lambda c: any(k in c.get("label", "") for k in ("a row constant", "a column constant", "one number typed", "TRUE typed",
                                                          "numeric text typed")),
         "A constant or a typed value where COUNTIF, SUMIF, AVERAGEIF, their -S forms or COUNTBLANK take a range: Excel will not enter the formula (its pages: range is a range of cells), so there is no Excel figure to differ from. Forge refuses a constant and reads a typed value as a one-cell range; both engines take a constant and refuse a typed value",
         "Excel's COUNTIF and SUMIF pages; no finding"),
    Rule("logical-kept-logical", ["CONCAT", "CONCATENATE", "TEXTJOIN", "SWITCH", "XLOOKUP", "XMATCH", "MINIFS", "MAXIFS", "IFS",
                                  "FORECAST.LINEAR"],
         lambda c: any(k in c.get("label", "") for k in ("TRUE typed", "FALSE typed", "TRUE in a cell"))
             or (c["fn"] == "IFS" and "negative" in c.get("label", "")),
         "A logical value kept as one: CONCAT(TRUE,12) \"TRUE12\", TEXTJOIN of TRUE \"TRUE\", SWITCH and XLOOKUP never matching TRUE to 1, MINIFS and FORECAST.LINEAR leaving TRUE in a range out (Excel's CONCAT, TEXTJOIN, MINIFS and FORECAST pages; Excel's = gives FALSE for TRUE=1), as Forge and Gnumeric do; LibreOffice has no logical type and reads TRUE as 1. IFS(FALSE,3,TRUE,-5) is -5 by its page; LibreOffice gives 1",
         "LibreOffice, not Forge (R-SESSIONS-LIBREOFFICE-TYPED-TEXT)"),
    Rule("text-is-not-a-number-in-a-match", ["SWITCH", "XLOOKUP", "XMATCH"],
         lambda c: "numeric text typed" in c.get("label", ""),
         "Numeric text matched against numbers: SWITCH(\"2\",1,10,2,20,30) 30 and XLOOKUP(\"4\",...) not found, since Excel's \"2\"=2 is FALSE (its operators page), as Forge gives; LibreOffice reads the text as the number",
         "LibreOffice, not Forge"),
    Rule("typed-numeric-text-counted", ["SUM", "AVERAGE", "MAX", "MIN", "MEDIAN", "PRODUCT", "STDEV", "STDEV.S", "STDEV.P", "STDEVP",
                                        "VAR", "VAR.S", "VAR.P", "VARP", "GEOMEAN", "NPV"],
         lambda c: "numeric text typed" in c.get("label", ""),
         "Numeric text typed as an argument (SUM(\"5\",3) 8): Excel counts it (its SUM page: text representations of numbers that you type directly into the list of arguments are counted; NPV's page: numbers, empty cells, logical values or text representations of numbers are counted), as Forge does; LibreOffice refuses it and Gnumeric leaves it out. NPV's is asked again in excel_asked.py row 62",
         "Excel's SUM and NPV pages; E-TYPED-LOGICAL-AND-TEXT-ARGS (done)"),
    Rule("geomean-typed-zero", ["GEOMEAN"],
         lambda c: "FALSE typed" in c.get("label", ""),
         "GEOMEAN(e.v,FALSE): a logical value typed is counted (FALSE as 0), and a 0 gives #NUM! (Excel's GEOMEAN page), as Forge gives; LibreOffice gives 0 and Gnumeric leaves FALSE out",
         "Excel's GEOMEAN page"),
    Rule("value-of-a-logical-cell", ["VALUE"],
         lambda c: c.get("raw", c["args"])[0] in ("INDEX(e.vb,2)", "TRUE"),
         "VALUE of TRUE, typed or in a cell: #VALUE! in Excel, as VALUE(TRUE) is, and as Forge gives; both engines give 1",
         "Excel, as value-true"),
    Rule("type-of-a-cell", ["TYPE"],
         lambda c: c.get("raw", c["args"])[0] in ("INDEX(e.vb,2)", "INDEX(e.vt,2)"),
         "TYPE of one cell (INDEX(e.vb,2) holding TRUE, INDEX(e.vt,2) holding \"5\"): Excel's TYPE page gives the type of the value, 4 and 2, as Forge does; LibreOffice gives 8 (a formula) and Gnumeric 16",
         "Excel's TYPE page; the engines, not Forge"),
    Rule("day-before-march-1900", ["YEAR", "MONTH", "DAY", "DAYS", "DAYS360", "DATEDIF", "EDATE", "EOMONTH", "ISOWEEKNUM", "WEEKDAY",
                                   "WEEKNUM", "NETWORKDAYS", "WORKDAY", "YEARFRAC", "PRICEDISC", "YIELDDISC", "ACCRINT"],
         lambda c: any(v is not None and v < 61 for v in c.get("date_args", [])),
         "A date given as a day number before 61 (TRUE, FALSE, an empty cell, 0, -1): before 1900-03-01, where Forge has no dates (ADR-054); Excel counts its 29 February 1900 there, and a negative day is #NUM! in Excel and a date in both engines",
         "ADR-054 (decided)"),
    Rule("text-true-is-not-a-number", ["CUMIPMT", "CUMPRINC", "NORM.DIST"],
         lambda c: '"TRUE" typed' in c.get("label", ""),
         "The text \"TRUE\" typed where a number or a flag is taken: #VALUE! in Excel, which converts no text but a number's (its = \"TRUE\"*1 is #VALUE!), as Forge gives here; both engines read it as TRUE",
         "Excel's conversion of text; the engines, not Forge"),
    Rule("vdb-negative-salvage", ["VDB"],
         lambda c: "argument 2: negative" in c.get("label", ""),
         "VDB with a negative salvage: #NUM! (Excel's VDB page: all arguments but no_switch must be positive), as Forge gives; both engines depreciate past the cost",
         "Excel's VDB page"),
    Rule("text-format-asked", ["TEXT"],
         lambda c: c.get("label", "").startswith("argument 2"),
         "TEXT with a format of a literal (\"x\", \"3\") or of a value that is not text (TRUE, a date, a cell): Forge refuses it; both engines print the literal, as Excel does (\"x\" gives x, \"3\" gives 3; TRUE is #VALUE!, the maintainer's Excel 2026-12-13, rows 64 to 66)",
         "E-TEXT-LITERAL-FORMAT (engine)"),
    Rule("forecast-row-against-column", ["FORECAST.LINEAR"],
         lambda c: "a row constant" in c.get("label", ""),
         "FORECAST.LINEAR of a row constant against a table column of as many values: Forge pairs them; LibreOffice refuses the shapes; Excel pairs them as Forge does (5.210526, the maintainer's Excel 2026-12-13, row 67)",
         "excel_asked.py round inputs (row 67): no finding"),
    Rule("text-read-as-zero", ["*"],
         lambda c: any(c.get("label", "").endswith(t) for t in ("text typed", '"" typed', '"x" typed', '"TRUE" typed'))
             and c["forge"] not in (ERR, "#ERR"),
         "Text typed where a number or a flag is taken (\"x\", \"\", \"TRUE\"): Forge reads it as 0 or FALSE and answers (ROUND(2.345,\"x\") 2, PMT(\"x\",12,1000) -83.33); Excel gives #VALUE!, as both engines do but for \"TRUE\", which they read as TRUE",
         "E-TEXT-ARGUMENT-READ-AS-ZERO (engine)"),
    Rule("empty-cell-time-and-flag", ["HOUR", "MINUTE", "SECOND", "NORM.DIST"],
         lambda c: "empty cell" in c.get("label", ""),
         "An empty cell given to HOUR, MINUTE or SECOND, or as NORM.DIST's flag: an error in Forge; 0 and FALSE in Excel, as in both engines",
         "E-EMPTY-CELL-TIME-AND-FLAG (engine)"),
    Rule("ddb-vdb-not-positive", ["DDB", "VDB"],
         lambda c: any(k in c.get("label", "") for k in ("zero", "negative", "FALSE typed", "empty cell"))
             and not (c["fn"] == "VDB" and c["label"].startswith("argument 6")),
         "DDB with a cost, salvage or factor of 0 or below, and VDB with a negative figure: Forge gives a figure; #NUM! in Excel (its DDB and VDB pages: the arguments must be positive), as in both engines. Not VDB's factor of 0, which Excel takes: VDB(10000,1000,5,1,3,0,FALSE) is 3600, as Forge gives (the maintainer's Excel 2026-12-13, row 72)",
         "E-DDB-VDB-NOT-POSITIVE (engine)"),
    Rule("vdb-factor-zero", ["VDB"],
         lambda c: c.get("label", "").startswith("argument 6") and any(k in c.get("label", "") for k in ("zero", "FALSE typed", "empty cell")),
         "VDB with a factor of 0 (or FALSE, or an empty cell): Forge gives 3600 for VDB(10000,1000,5,1,3,0,FALSE), as Excel does (the maintainer's Excel 2026-12-13, excel_asked.py row 72); LibreOffice 26.2 and Gnumeric 1.12 give an error",
         "Excel, excel_asked.py round inputs (row 72)"),
    Rule("xirr-date-of-zero", ["XIRR"],
         lambda c: "an empty cell in the range" in c.get("label", ""),
         "XIRR with an empty cell among its dates: Forge gives 2.58E+16, which is no root (the function is positive at every rate, worked in the item); Excel and both engines give #NUM!",
         "E-XIRR-DATE-OF-ZERO (engine)"),
]


def date_calls(text):
    """The (year, month, day) of each DATE(...) of numbers in `text`, with a
    year that is not one taken as a date (0, 0, 0 is never before March 1900)."""
    calls = []
    for args in re.findall(r"DATE\(([^()]*)\)", text):
        parts = [p.strip() for p in args.split(",")]
        try:
            calls.append(tuple(int(float(p)) for p in parts) if len(parts) == 3 else (9999, 1, 1))
        except ValueError:
            calls.append((9999, 1, 1))
    return calls


def is_before_march_1900(year, month, day):
    """Whether DATE(year, month, day) is a day before 1900-03-01, Excel's
    serial 60 or less: a number in Forge as in Excel, read alike by both."""
    year = year + 1900 if 0 <= year < 1900 else year
    months = year * 12 + month - 1
    return (months, day) < (1900 * 12 + 2, 1) if day >= 1 else months <= 1900 * 12 + 2


# The rules of excelin.py, which read a case's label: each sweep lists, as
# matching nothing, only the rules of its own
EXCELIN = {"two-dimensional-constant", "row-and-column-shape", "range-numeric-text", "criteria-range-not-a-reference",
           "logical-kept-logical", "text-is-not-a-number-in-a-match", "typed-numeric-text-counted", "geomean-typed-zero",
           "value-of-a-logical-cell", "type-of-a-cell", "day-before-march-1900", "text-true-is-not-a-number",
           "vdb-negative-salvage", "text-format-asked", "forecast-row-against-column", "text-read-as-zero",
           "empty-cell-time-and-flag", "ddb-vdb-not-positive", "vdb-factor-zero", "xirr-date-of-zero"}
assert EXCELIN <= {r.id for r in RULES}


def explain(case):
    """The first rule that covers the case, or None."""
    for rule in RULES:
        if rule.covers(case):
            return rule
    return None
