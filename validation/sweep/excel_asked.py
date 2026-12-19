"""Questions only Excel could answer, and the answers the maintainer's Excel gave.

Where LibreOffice and Gnumeric cannot judge a case (no logical type, an
argument they refuse, a function they lack), the audit lane asks the
maintainer, whose Excel is on an iPhone. This writes the questions as one
narrow sheet to open there and screenshot (columns #, Excel, Forge), and
keeps each round's answers with the Forge release they were asked about.

    python3 -I excel_asked.py --write questions.xlsx   # the workbook to send
    python3 -I excel_asked.py --write lookup.xlsx lookup   # a later round's
    FORGE=../../target/release/forge python3 -I excel_asked.py   # Forge against Excel's answers
    FORGE=../../target/release/forge python3 -I excel_asked.py --fail   # exit 1 when a row Forge got right, or whose item is built, differs

A text answer is written as it is shown ("a"); a logical value as TRUE or
FALSE; an error by its name. Rows a release fixes stop being printed.
"""
import json, os, re, subprocess, sys

M = '{"b";2;TRUE;1;"a";FALSE}'
N = '{3;1;2;3;4;-1;2;0.5}'

# Round of 2026-12-09, asked about 10.0.0-rc.46: (row, formula, Excel's answer,
# rc.46's answer, where it is held).
ROUND_2026_12_09 = [
    (1, "=TRUE>100", "TRUE", "FALSE", "Forge agrees: E-LOGICAL-ABOVE-NUMBERS, built"),
    (2, "=FALSE>1E300", "TRUE", "FALSE", "Forge agrees: E-LOGICAL-ABOVE-NUMBERS, built"),
    (3, "=XMATCH(1.5,{TRUE,0.5},-1)", "2", "1", "E-XMATCH-LOGICAL-AS-NUMBER"),
    (4, "=XLOOKUP(1.5,{TRUE,0.5},{10,20},-9,-1)", "20", "10", "E-XMATCH-LOGICAL-AS-NUMBER"),
    (5, "=ROWS(UNIQUE({TRUE;FALSE;TRUE;1;0}))", "4", "4", "arrayf.py u_logical_vs_number"),
    # 64, an array: in a one-cell array formula Excel's TYPE sees INDEX's
    # result as an array. Not the question asked (is UNIQUE's first value
    # TRUE?), which row 5 answers: TRUE and 1 are kept apart.
    (6, "=TYPE(INDEX(UNIQUE({TRUE;1}),1))", "64", "4", "arrayf.py u_logical_first"),
] + [
    (6 + k, f"=INDEX(SORT({M}),{k})", x, f, "E-UNIQUE-SORT-TEXT")
    for k, x, f in zip(range(1, 7), ["1", "2", "a", "b", "FALSE", "TRUE"], ["0", "1", "1", "2", "refused", "refused"])
] + [
    (12 + k, f"=INDEX(SORT({M},1,-1),{k})", x, "refused", "F-FILTER-SORT-UNIQUE-ARGUMENTS")
    for k, x in zip(range(1, 7), ["TRUE", "FALSE", "b", "a", "2", "1"])
] + [
    (19, "=UNIQUE(5)", "5", "5", "arrayf.py u_scalar"),
    (20, "=SORT(5)", "5", "5", "arrayf.py s_scalar"),
    (21, "=SUM(FILTER({5;6},{-1;0}))", "5", "5", "arrayf.py f_include_negative"),
    (22, f'=ROWS(FILTER({N},{N}>100,"none"))', "1", "refused", "F-FILTER-SORT-UNIQUE-ARGUMENTS"),
    (23, f'=INDEX(FILTER({N},{N}>100,"none"),1)', "none", "refused", "F-FILTER-SORT-UNIQUE-ARGUMENTS"),
    (24, '=ROWS(UNIQUE({1;"1"}))', "2", "1", "E-UNIQUE-NUMBER-AND-TEXT"),
]

# Round of AU-MAP-LOOKUP, asked about 10.0.0-rc.47 and answered on 2026-12-12
# (the maintainer's Excel for iPhone, transcribed from a screenshot): (row,
# formula, Excel's answer, Forge's when asked, what holds the difference). OFFSET's
# rows refer to the sheet's own column A, as ROWS and COLUMNS, so no cell's
# value is read: Excel's page says height and width must be positive,
# LibreOffice gives #REF!, and Excel is said to count up and to the left (2).
ROUND_LOOKUP = [
    (25, "=ADDRESS(1,1,5)", "#VALUE!", "refused", "Forge agrees (#VALUE!)"),
    (26, "=ADDRESS(2,0,2,FALSE)", "R2C", "refused", "E-ADDRESS-R1C1-ZERO"),
    (27, "=ADDRESS(0,3,3,FALSE)", "RC3", "refused", "E-ADDRESS-R1C1-ZERO"),
    (28, "=ROWS(OFFSET($A$5,0,0,-2,1))", "2", "1", "E-OFFSET-ONE-VALUE"),
    (29, "=COLUMNS(OFFSET($D$5,0,0,1,-2))", "2", "1", "E-OFFSET-ONE-VALUE"),
    (30, "=ROWS(5)", "1", "1", "Forge agrees"),
    (31, "=COLUMNS(5)", "1", "1", "Forge agrees"),
]

# Round of AU-MAP-LOGICAL-INFORMATION, asked about 10.0.0-rc.47 and answered
# on 2026-12-12: (row, formula, Excel's answer, Forge's when asked, what
# holds the difference). Rows 37 and 43 came back #NAME?, the workbook's
# doing: write() gave XOR and IFS no _xlfn. prefix (PREFIX has them now), and
# were answered from a two-row workbook the same day. Text typed as a condition: LibreOffice refuses every text,
# Gnumeric skips it or reads it, and Excel's pages say only that a range's
# text is ignored and that a range with no logical value is #VALUE!. Rows 46
# and 47 are on Excel's N and TYPE pages (a date is its serial number, a
# number); they confirm E-DATE-READ-AS-A-NUMBER.
ROUND_LOGICAL = [
    (32, '=AND("x")', "#VALUE!", "FALSE", "Forge agrees: E-LOGICAL-TYPED-TEXT, built"),
    (33, '=AND(TRUE,"x")', "TRUE", "FALSE", "Forge agrees: E-LOGICAL-TYPED-TEXT, built"),
    (34, '=OR(FALSE,"x")', "FALSE", "FALSE", "Forge agrees"),
    (35, '=AND("TRUE")', "TRUE", "TRUE", "Forge agrees"),
    (36, '=AND("1")', "#VALUE!", "TRUE", "Forge agrees: E-LOGICAL-TYPED-TEXT, built"),
    (37, '=XOR("TRUE",TRUE)', "FALSE", "FALSE", "Forge agrees"),
    (38, '=NOT("x")', "#VALUE!", "TRUE", "Forge agrees: E-LOGICAL-TYPED-TEXT, built"),
    (39, '=IF("x",1,2)', "#VALUE!", "2", "Forge agrees: E-LOGICAL-TYPED-TEXT, built"),
    (40, '=IF("",1,2)', "#VALUE!", "2", "Forge agrees: E-LOGICAL-TYPED-TEXT, built"),
    (41, '=IF("1",1,2)', "#VALUE!", "1", "Forge agrees: E-LOGICAL-TYPED-TEXT, built"),
    (42, '=IF(" TRUE",1,2)', "#VALUE!", "2", "Forge agrees: E-LOGICAL-TYPED-TEXT, built"),
    (43, '=IFS("x",1,TRUE,2)', "#VALUE!", "2", "Forge agrees: E-LOGICAL-TYPED-TEXT, built"),
    (44, "=ISNUMBER({1,2})", "TRUE", "FALSE", "E-INFORMATION-OF-AN-ARRAY, built: a one-cell array is refused, Excel reads its first value"),
    (45, "=N({1,2})", "1", "0", "E-INFORMATION-OF-AN-ARRAY, built: a one-cell array is refused, Excel reads its first value"),
    (46, "=N(DATE(2024,1,15))", "45306", "0", "Forge agrees: E-DATE-READ-AS-A-NUMBER, built"),
    (47, "=TYPE(DATE(2024,1,15))", "1", "2", "Forge agrees: E-DATE-TYPE-AND-ISNUMBER, built"),
]
# Round of AU-MAP-FINANCIAL, asked about 10.0.0-rc.48 and answered on
# 2026-12-12: (row, formula, Excel's answer, Forge's when asked, what holds the
# difference). XNPV's
# page says its values hold one positive and one negative, and both pages
# that a value or a date that is not a number is #VALUE!; the engines split
# on each, and Forge reads numeric text and leaves other text out with its
# date. PMT's page names type 0 and 1 only. Row 55: an XIRR whose first flow
# is 0 is reported to give about 3E-9 in Excel, where the root is 10%: it
# does (2.98E-09), and that is no root (the flows' XNPV there is about 100),
# so Forge keeps 10%, XIRR's page's definition. The maintainer decided
# 2026-12-12 that sound math comes before Excel's compatibility: a known
# Excel difference, not a finding. Rows 50 to 52 are #NUM!, not the #VALUE! the
# page names; row 53 reads "1100" as a number, as Forge does.
ROUND_FINANCIAL = [
    (48, "=XNPV(0.1,{100,100},{45000,45365})", "190.9091", "190.91", "Forge agrees"),
    (49, "=XNPV(0.1,{100},{45000})", "100", "100", "Forge agrees"),
    (50, '=XNPV(0.1,{-1000,"600"},{45000,45182})', "#NUM!", "-427.85", "E-XNPV-TEXT-IS-NUM-ERROR"),
    (51, '=XNPV(0.1,{-1000,600},{45000,"2023-09-13"})', "#NUM!", "-427.85", "E-XNPV-TEXT-IS-NUM-ERROR"),
    (52, '=XNPV(0.1,{-1000,"a",600},{45000,45100,45182})', "#NUM!", "-427.85", "E-XNPV-TEXT-IS-NUM-ERROR"),
    (53, '=XIRR({-1000,"1100"},{45000,45365})', "0.1", "0.1", "Forge agrees"),
    (54, "=PMT(0.1,3,1000,0,2)", "-365.559", "-365.56", "Forge agrees"),
    (55, "=XIRR({0,-1000,1100},{44900,45000,45365})", "2.98E-09", "0.1", "known Excel difference: its figure is no root (decided 2026-12-12)"),
]
# Round of E-XMATCH-LOGICAL-AS-NUMBER's blind cases (2026-12-12), asked about
# the Lookup branch: (row, formula, Excel's answer, None until the maintainer
# answers, Forge's, what asks it). Does a closest match (match_mode -1 or 1)
# consider only the items of the lookup value's kind, or Excel's whole order
# of types (numbers, text, FALSE, TRUE)? Rows 56 and 57 give #N/A on the first
# reading and 2 on the second. Row 58 reads F3:F6, which hold 1, an empty
# cell, 3 and an empty cell: #N/A if an empty cell is skipped, 2 if it counts
# as 0; row 59 checks that the cells are empty and not "". Row 60, answered
# 2026-12-12 in Excel for iOS as a one-cell array formula: an empty array
# from FILTER is #CALC!. Rows 56 to 58 and 61 answered 2026-12-13 (the
# maintainer's Excel for iPhone, one-cell array formulas, from a screenshot):
# a closest match follows Excel's whole order of types, numbers then text then
# FALSE then TRUE (56 and 57 give 2, where Forge gives #N/A:
# E-XMATCH-CLOSEST-ORDER-OF-TYPES); an empty cell is skipped (58, #N/A, as
# Forge); 61 gives 2, as Forge. Asked the same day on another sheet:
# ISNUMBER(DATE(2024,1,15)) TRUE and ISTEXT of it FALSE, with TYPE 1 (row
# 47), held by E-DATE-TYPE-AND-ISNUMBER.
ROUND_CLOSEST = [
    (56, '=XMATCH(10,{1,"z",TRUE},1)', "2", "#N/A", "Forge agrees: E-XMATCH-CLOSEST-ORDER-OF-TYPES, built"),
    (57, '=XMATCH(FALSE,{1,"a",TRUE},-1)', "2", "#N/A", "Forge agrees: E-XMATCH-CLOSEST-ORDER-OF-TYPES, built"),
    (58, "=XMATCH(0.5,$F$3:$F$6,-1)", "#N/A", "#N/A", "Forge agrees (an empty cell is skipped)"),
    (59, "=ISBLANK($F$4)", "TRUE", "TRUE", "the check of row 58"),
    (60, "=XMATCH(1,FILTER({1,2},{FALSE,FALSE}),-1)", "#CALC!", "#N/A", "blind_cases_awaiting_excel, case 42"),
    (61, "=XMATCH(2,{3,3},1,-1)", "2", "2", "Forge agrees (LibreOffice gives 1)"),
]
# Round of AU-EXCEL-INPUT-SWEEP (2026-12-13), asked about 10.0.0-rc.50: (row,
# formula, Excel's answer, None until the maintainer answers, Forge's, what asks
# it). Rows 62 and 64 to 67 are where LibreOffice and Gnumeric disagree with
# each other or cannot judge; the others confirm the figure a finding rests
# on, from Excel's pages: text where a number is taken is #VALUE! (63, 68),
# an empty cell is 0 to HOUR and FALSE to NORM.DIST (69, 70, on F4, empty),
# DDB and VDB take only positive arguments (71, 72), XIRR has no root with a
# date of 0 (73), COUNTIF takes a range (74), a row is not a column (75).
# Rows 76 to 78 are cases where the engines split and no page settles it;
# row 79 confirms E-XLOOKUP-ROW-AGAINST-COLUMN.
# Answered 2026-12-13 (the maintainer's Excel for iPhone, a screenshot, rows 62
# to 79 but 74): Forge agrees on 62 (typed numeric text is counted by NPV, as
# Forge does; Gnumeric and NPV's page were the odd ones), 67 (FORECAST.LINEAR
# of a row against a column pairs them, as Forge does; LibreOffice refuses), 72
# (VDB with a factor of 0 is 3600: the item on VDB's factor is wrong, DDB's
# stands), 77 and 78. Excel differs from Forge on 63, 68 (#VALUE!:
# E-TEXT-ARGUMENT-READ-AS-ZERO), 64 to 66 (TEXT takes any text as a format and
# prints a literal; TRUE is #VALUE!: E-TEXT-LITERAL-FORMAT), 71 (E-DDB-VDB-NOT-POSITIVE),
# 73 (E-XIRR-DATE-OF-ZERO), 75, 79 (#VALUE!: E-ROW-AND-COLUMN-SHAPE built,
# E-XLOOKUP-ROW-AGAINST-COLUMN) and 76 (a logical value among XNPV's values is
# #NUM!, as text is: E-XNPV-LOGICAL-IS-NUM-ERROR). Rows 69 and 70 confirm
# E-EMPTY-CELL-TIME-AND-FLAG (0, and the density 0.193334). Row 74 has no
# answer: the workbook with it would not open in Excel for iPhone, so it is not
# written (UNWRITTEN) and stays a question; it opened once that row was out and
# NORM.DIST and DAYS carried _xlfn. (which of the two fixed it is not known).
ROUND_INPUTS = [
    (62, '=NPV(0.1,"5",25)', "25.20661", "25.2066", "typed numeric text: counted (Forge) or left out (NPV's page, Gnumeric)?"),
    (63, '=ROUND(2.345,"x")', "#VALUE!", "2", "E-TEXT-ARGUMENT-READ-AS-ZERO"),
    (64, '=TEXT(1234.5,"x")', "x", "refused", "E-TEXT-LITERAL-FORMAT"),
    (65, '=TEXT(1234.5,"3")', "3", "refused", "E-TEXT-LITERAL-FORMAT"),
    (66, "=TEXT(1234.5,TRUE)", "#VALUE!", "refused", "E-TEXT-LITERAL-FORMAT"),
    (67, "=FORECAST.LINEAR(4,{4,1,9,2,7},{3;5;2;8;6})", "5.210526", "5.21053", "Forge agrees (LibreOffice refuses the shapes)"),
    (68, '=PMT(0.05,12,1000,100,"TRUE")', "#VALUE!", "-119.108", "E-TEXT-ARGUMENT-READ-AS-ZERO"),
    (69, "=HOUR($F$4)", "0", "refused", "E-EMPTY-CELL-TIME-AND-FLAG"),
    (70, "=NORM.DIST(1.5,1,2,$F$4)", "0.193334", "refused", "E-EMPTY-CELL-TIME-AND-FLAG"),
    (71, "=DDB(10000,1000,5,2,0)", "#NUM!", "0", "E-DDB-VDB-NOT-POSITIVE"),
    (72, "=VDB(10000,1000,5,1,3,0,FALSE)", "3600", "3600", "Forge agrees: Excel takes a factor of 0 in VDB (E-DDB-VDB-NOT-POSITIVE corrected)"),
    (73, "=XIRR({-100,30,40,50,20},{45306,0,45473,45536,45672})", "#NUM!", "2.58E+16", "E-XIRR-DATE-OF-ZERO; Forge on main refuses with 'did not converge', Excel #NUM!"),
    (74, '=COUNTIF({4,1,9,2,7},">3")', None, "refused", "known.py criteria-range-not-a-reference"),
    (75, "=SUMPRODUCT({4,1,9,2,7},{3;5;2;8;6})", "#VALUE!", "93", "E-ROW-AND-COLUMN-SHAPE, built: Forge on main is #VALUE! with a message, as Excel"),
    (76, "=XNPV(0.1,{-100,TRUE,40},{45306,45366,45473})", "#NUM!", "-59.7", "E-XNPV-LOGICAL-IS-NUM-ERROR"),
    (77, "=DAYS(45651.75,45366)", "285", "285", "a time of day in DAYS: cut (Forge, Gnumeric) or kept (LibreOffice, 285.75)?"),
    (78, "=SMALL({4,1,9,2,7},2.7)", "2", "2", "a fractional k: cut (Forge, LibreOffice, 2) or rounded up (Gnumeric, 4)?"),
    (79, "=XLOOKUP(4,{1,2,4,7,9},{4;1;9;2;7})", "#VALUE!", "9", "Forge agrees: E-XLOOKUP-ROW-AGAINST-COLUMN, built"),
]
# What F3:F6 hold for the rows that read them
CELLS_F3_F6 = [1, None, 3, None]
ROUNDS = {"2026-12-09": ROUND_2026_12_09, "lookup": ROUND_LOOKUP, "logical": ROUND_LOGICAL,
          "financial": ROUND_FINANCIAL, "closest": ROUND_CLOSEST, "inputs": ROUND_INPUTS}

PREFIX = {"UNIQUE": "_xlfn.", "XMATCH": "_xlfn.", "XLOOKUP": "_xlfn.", "SORT": "_xlfn._xlws.", "FILTER": "_xlfn._xlws.",
          "XOR": "_xlfn.", "IFS": "_xlfn.", "SWITCH": "_xlfn.", "LET": "_xlfn.", "ISFORMULA": "_xlfn.",
          "FORECAST\\.LINEAR": "_xlfn.", "NORM\\.DIST": "_xlfn.", "DAYS": "_xlfn."}
# Rows left out of the workbook: Excel for iPhone would not open it with them
UNWRITTEN = {74}
# Rows Forge cannot read as written (the sheet's own cells): refs.py,
# excelin.py and match_fn.rs's tests judge the same question on Forge's names.
ELSEWHERE = {28: "refs.py o_height_negative", 29: "refs.py o_width_negative", 69: "excelin.py hour_*",
             70: "excelin.py norm_dist_*", 58: "match_fn.rs blind_cases_awaiting_excel (a table with blanks)",
             59: "the check of row 58"}


def excel_formula(formula):
    """The formula as a workbook stores it: the newer functions with their prefixes."""
    names = "|".join(PREFIX)
    key = {k.replace("\\", ""): v for k, v in PREFIX.items()}
    return re.sub(r"(?<![\w.])(" + names + r")\(", lambda m: key[m.group(1)] + m.group(1) + "(", formula)


def write(path, cases):
    """One sheet for a phone: #, Excel (a one-cell array formula, so no @ is
    added), Forge's answer, and the formula as text."""
    import openpyxl
    from openpyxl.styles import Alignment, Font, PatternFill
    from openpyxl.worksheet.formula import ArrayFormula
    wb = openpyxl.Workbook()
    s = wb.active
    s.title = "Ask"
    s["A1"] = "Screenshot columns A to C once it has calculated. Thank you!"
    s["A1"].font = Font(bold=True)
    for c, h in enumerate(["#", "Excel", "Forge", "Formula"], 1):
        s.cell(2, c, h).font = Font(bold=True)
        s.cell(2, c).fill = PatternFill("solid", fgColor="DDDDDD")
    for r, (row, formula, _, forge, _) in enumerate([c for c in cases if c[0] not in UNWRITTEN], 3):
        s.cell(r, 1, row)
        s.cell(r, 2).value = ArrayFormula(f"B{r}", excel_formula(formula))
        s.cell(r, 2).fill = PatternFill("solid", fgColor="FFF2CC")
        s.cell(r, 3, forge)
        s.cell(r, 4, formula[1:]).data_type = "s"
        for c in range(1, 4):
            s.cell(r, c).alignment = Alignment(horizontal="center")
    for col, width in zip("ABCD", [4, 9, 9, 48]):
        s.column_dimensions[col].width = width
    if any("$F$3" in formula for _, formula, _, _, _ in cases):
        s["F2"] = "Cells F3 to F6 are read by the rows above; leave them as they are"
        for r, value in enumerate(CELLS_F3_F6, 3):
            if value is not None:
                s.cell(r, 6, value)
    s.freeze_panes = "A3"
    wb.save(path)


def forge_answer(forge, formula, workdir):
    """Forge's answer as the sheet shows it: a comparison as TRUE or FALSE, a
    refusal as refused."""
    y = os.path.join(workdir, "asked.yaml")
    with open(y, "w") as f:
        f.write(f'_forge_version: "5.1.0"\nt:\n  c: {{formula: {json.dumps(formula)}}}\n')
    out = subprocess.run([forge, "calculate", y, "--dry-run"], capture_output=True, text=True)
    m = re.search(r"t\.c = (.*)", out.stdout)
    if not m and "t.c: result is not a number" in out.stdout + out.stderr:
        # a scalar holds no text: a column of a one-row table does
        with open(y, "w") as f:
            f.write(f'_forge_version: "5.1.0"\ns:\n  k: [1]\n  c: {json.dumps(formula)}\n')
        col = subprocess.run([forge, "calculate", y, "--dry-run"], capture_output=True, text=True)
        t = re.search(r"\bc = \[(.*)\]", col.stdout)
        if t:
            return json.loads(t.group(1)) if t.group(1).startswith('"') else t.group(1)
    if not m:
        err = re.search(r"t\.c: (#(?:VALUE!|NUM!|DIV/0!|N/A|REF!|NAME\?|CALC!))", out.stdout + out.stderr)
        return err.group(1) if err else "refused"
    v = m.group(1).strip()
    if re.fullmatch(r"=(TRUE|FALSE)[<>].*", formula):
        return {"1": "TRUE", "0": "FALSE"}.get(v, v)  # Forge prints a comparison as TRUE or FALSE since E-LOGICAL-ABOVE-NUMBERS
    return v


def built():
    """The ids of every lane's done items, from the roadmaps."""
    import glob, yaml
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", ".asimov")
    ids = set()
    for path in glob.glob(os.path.join(root, "roadmap", "*.yaml")) + [os.path.join(root, "roadmap.yaml")]:
        for item in (yaml.safe_load(open(path)) or {}).get("done") or []:
            if isinstance(item, dict) and item.get("id"):
                ids.add(str(item["id"]))
    return ids


BUILT = built()


def agrees(got, excel, formula):
    """Forge's answer against Excel's as the sheet shows it: a logical value
    Forge prints as 1 or 0, a number to the digits Excel shows."""
    if excel in ("TRUE", "FALSE") and got in ("1", "0"):
        return got == ("1" if excel == "TRUE" else "0")
    try:
        x, g = float(excel), float(got)
    except ValueError:
        return got == excel
    digits = max(1, len(re.sub(r"[^0-9]", "", excel.split("E")[0]).lstrip("0")))
    return float(f"{g:.{digits}g}") == float(f"{x:.{digits}g}")


def main():
    if sys.argv[1:2] == ["--write"]:
        write(sys.argv[2], ROUNDS[sys.argv[3]] if len(sys.argv) > 3 else ROUND_2026_12_09)
        return
    forge = os.environ.get("FORGE", "forge")
    os.makedirs("work", exist_ok=True)
    asked = differ = new = 0
    for name, cases in ROUNDS.items():
        for row, formula, excel, _, held in cases:
            if excel is None or row in ELSEWHERE:
                continue
            asked += 1
            got = forge_answer(forge, formula, "work")
            if not agrees(got, excel, formula):
                differ += 1
                # new: a row Forge answered as Excel does, or whose item is
                # built, unless its note says why it still differs (", built: ")
                again = held.startswith("Forge agrees") or (
                    any(i in BUILT for i in re.findall(r"\b[A-Z]{1,2}-[A-Z0-9-]*[A-Z0-9]\b", held)) and ", built: " not in held)
                new += again
                print(f"{row:3} {formula:52} Excel {excel:9} Forge {got:9} {held}" + ("  <- NEW: Forge agreed, or its item is built" if again else ""))
    print(f"== {asked} answered cases; {differ} where Forge is not Excel, {new} of them rows it agreed on or whose item is built; "
          f"rows {', '.join(map(str, ELSEWHERE))} judged on Forge's names elsewhere")
    for name, cases in ROUNDS.items():
        waiting = [row for row, _, excel, _, _ in cases if excel is None]
        if waiting:
            print(f"== round {name}: {len(waiting)} asked, not yet answered (rows {waiting[0]} to {waiting[-1]})")
    return new


if __name__ == "__main__":
    # --fail: exit 1 when a row Forge answered as Excel does, or whose item is built, differs
    sys.exit(1 if main() and "--fail" in sys.argv[1:] else 0)
