"""Questions only Excel could answer, and the answers the maintainer's Excel gave.

Where LibreOffice and Gnumeric cannot judge a case (no logical type, an
argument they refuse, a function they lack), the audit lane asks the
maintainer, whose Excel is on an iPhone. This writes the questions as one
narrow sheet to open there and screenshot (columns #, Excel, Forge), and
keeps each round's answers with the Forge release they were asked about.

    python3 -I excel_asked.py --write questions.xlsx   # the workbook to send
    python3 -I excel_asked.py --write lookup.xlsx lookup   # a later round's
    FORGE=../../target/release/forge python3 -I excel_asked.py   # Forge against Excel's answers

A text answer is written as it is shown ("a"); a logical value as TRUE or
FALSE; an error by its name. Rows a release fixes stop being printed.
"""
import json, os, re, subprocess, sys

M = '{"b";2;TRUE;1;"a";FALSE}'
N = '{3;1;2;3;4;-1;2;0.5}'

# Round of 2026-12-09, asked about 10.0.0-rc.46: (row, formula, Excel's answer,
# rc.46's answer, where it is held).
ROUND_2026_12_09 = [
    (1, "=TRUE>100", "TRUE", "FALSE", "E-LOGICAL-ABOVE-NUMBERS"),
    (2, "=FALSE>1E300", "TRUE", "FALSE", "E-LOGICAL-ABOVE-NUMBERS"),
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

# Round of AU-MAP-LOOKUP, asked about 10.0.0-rc.47: (row, formula, Excel's
# answer, None until the maintainer answers, Forge's, what asks it). OFFSET's
# rows refer to the sheet's own column A, as ROWS and COLUMNS, so no cell's
# value is read: Excel's page says height and width must be positive,
# LibreOffice gives #REF!, and Excel is said to count up and to the left (2).
ROUND_LOOKUP = [
    (25, "=ADDRESS(1,1,5)", None, "refused", "known.py address-abs-num-past-4"),
    (26, "=ADDRESS(2,0,2,FALSE)", None, "refused", "known.py address-r1c1-zero"),
    (27, "=ADDRESS(0,3,3,FALSE)", None, "refused", "known.py address-r1c1-zero"),
    (28, "=ROWS(OFFSET($A$5,0,0,-2,1))", None, "1", "refs.py o_height_negative"),
    (29, "=COLUMNS(OFFSET($D$5,0,0,1,-2))", None, "1", "refs.py o_width_negative"),
    (30, "=ROWS(5)", None, "1", "refs.py n_rows_scalar"),
    (31, "=COLUMNS(5)", None, "1", "refs.py n_columns_scalar"),
]

# Round of AU-MAP-LOGICAL-INFORMATION, asked about 10.0.0-rc.47: (row,
# formula, Excel's answer, None until the maintainer answers, Forge's, what
# asks it). Text typed as a condition: LibreOffice refuses every text,
# Gnumeric skips it or reads it, and Excel's pages say only that a range's
# text is ignored and that a range with no logical value is #VALUE!. Rows 46
# and 47 are on Excel's N and TYPE pages (a date is its serial number, a
# number); they confirm E-DATE-READ-AS-A-NUMBER.
ROUND_LOGICAL = [
    (32, '=AND("x")', None, "FALSE", "known.py logical-typed-text"),
    (33, '=AND(TRUE,"x")', None, "FALSE", "known.py logical-typed-text"),
    (34, '=OR(FALSE,"x")', None, "FALSE", "known.py logical-typed-text"),
    (35, '=AND("TRUE")', None, "TRUE", "known.py logical-typed-text"),
    (36, '=AND("1")', None, "TRUE", "known.py logical-typed-text"),
    (37, '=XOR("TRUE",TRUE)', None, "FALSE", "known.py logical-typed-text"),
    (38, '=NOT("x")', None, "TRUE", "known.py logical-typed-text"),
    (39, '=IF("x",1,2)', None, "2", "known.py logical-typed-text"),
    (40, '=IF("",1,2)', None, "2", "known.py logical-typed-text"),
    (41, '=IF("1",1,2)', None, "1", "known.py logical-typed-text"),
    (42, '=IF(" TRUE",1,2)', None, "2", "known.py logical-typed-text"),
    (43, '=IFS("x",1,TRUE,2)', None, "2", "known.py logical-typed-text"),
    (44, "=ISNUMBER({1,2})", None, "FALSE", "known.py information-of-an-array"),
    (45, "=N({1,2})", None, "0", "known.py information-of-an-array"),
    (46, "=N(DATE(2024,1,15))", None, "0", "E-DATE-READ-AS-A-NUMBER"),
    (47, "=TYPE(DATE(2024,1,15))", None, "2", "E-DATE-READ-AS-A-NUMBER"),
]
# Round of AU-MAP-FINANCIAL, asked about 10.0.0-rc.48: (row, formula, Excel's
# answer, None until the maintainer answers, Forge's, what asks it). XNPV's
# page says its values hold one positive and one negative, and both pages
# that a value or a date that is not a number is #VALUE!; the engines split
# on each, and Forge reads numeric text and leaves other text out with its
# date. PMT's page names type 0 and 1 only. Row 55: an XIRR whose first flow
# is 0 is reported to give about 3E-9 in Excel, where the root is 10%.
ROUND_FINANCIAL = [
    (48, "=XNPV(0.1,{100,100},{45000,45365})", None, "190.91", "finedge.py xnpv_one_sign"),
    (49, "=XNPV(0.1,{100},{45000})", None, "100", "finedge.py xnpv_one_value"),
    (50, '=XNPV(0.1,{-1000,"600"},{45000,45182})', None, "-427.85", "finedge.py xnpv_numeric_text_value"),
    (51, '=XNPV(0.1,{-1000,600},{45000,"2023-09-13"})', None, "-427.85", "finedge.py xnpv_numeric_text_date"),
    (52, '=XNPV(0.1,{-1000,"a",600},{45000,45100,45182})', None, "-427.85", "finedge.py xnpv_text_value"),
    (53, '=XIRR({-1000,"1100"},{45000,45365})', None, "0.1", "finedge.py xirr_numeric_text_value"),
    (54, "=PMT(0.1,3,1000,0,2)", None, "-365.56", "finedge.py pmt_type_2"),
    (55, "=XIRR({0,-1000,1100},{44900,45000,45365})", None, "0.1", "finedge.py xirr_leading_zero"),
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
# from FILTER is #CALC!.
ROUND_CLOSEST = [
    (56, '=XMATCH(10,{1,"z",TRUE},1)', None, "#N/A", "blind_cases_awaiting_excel, case 19"),
    (57, '=XMATCH(FALSE,{1,"a",TRUE},-1)', None, "#N/A", "blind_cases_awaiting_excel, case 23"),
    (58, "=XMATCH(0.5,$F$3:$F$6,-1)", None, "#N/A", "blind_cases_awaiting_excel, case 33"),
    (59, "=ISBLANK($F$4)", "TRUE", "TRUE", "the check of row 58"),
    (60, "=XMATCH(1,FILTER({1,2},{FALSE,FALSE}),-1)", "#CALC!", "#N/A", "blind_cases_awaiting_excel, case 42"),
]
# What F3:F6 hold for the rows that read them
CELLS_F3_F6 = [1, None, 3, None]
ROUNDS = {"2026-12-09": ROUND_2026_12_09, "lookup": ROUND_LOOKUP, "logical": ROUND_LOGICAL,
          "financial": ROUND_FINANCIAL, "closest": ROUND_CLOSEST}

PREFIX = {"UNIQUE": "_xlfn.", "XMATCH": "_xlfn.", "XLOOKUP": "_xlfn.", "SORT": "_xlfn._xlws.", "FILTER": "_xlfn._xlws."}


def excel_formula(formula):
    """The formula as a workbook stores it: the newer functions with their prefixes."""
    return re.sub(r"\b(UNIQUE|XMATCH|XLOOKUP|SORT|FILTER)\(", lambda m: PREFIX[m.group(1)] + m.group(1) + "(", formula)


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
    for r, (row, formula, _, forge, _) in enumerate(cases, 3):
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
    if not m:
        return "refused"
    v = m.group(1).strip()
    if re.fullmatch(r"=(TRUE|FALSE)[<>].*", formula):
        return "TRUE" if v == "1" else "FALSE"
    return v


def main():
    if sys.argv[1:2] == ["--write"]:
        write(sys.argv[2], ROUNDS[sys.argv[3]] if len(sys.argv) > 3 else ROUND_2026_12_09)
        return
    forge = os.environ.get("FORGE", "forge")
    os.makedirs("work", exist_ok=True)
    differ = 0
    for row, formula, excel, _, held in ROUND_2026_12_09:
        got = forge_answer(forge, formula, "work")
        if got != excel:
            differ += 1
            print(f"{row:3} {formula:52} Excel {excel:7} Forge {got:9} {held}")
    print(f"== {len(ROUND_2026_12_09)} cases; {differ} where Forge is not Excel")
    for name, cases in ROUNDS.items():
        waiting = [row for row, _, excel, _, _ in cases if excel is None]
        if waiting:
            print(f"== round {name}: {len(waiting)} asked, not yet answered (rows {waiting[0]} to {waiting[-1]})")


if __name__ == "__main__":
    main()
