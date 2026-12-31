"""How Excel orders text: questions for the maintainer's Excel (E-TEXT-COLLATION).

Forge ordered two texts by their code points after lowercasing them, so
"école" < "zoo" was FALSE (é is past z) and "~x" < "a" FALSE (~ is past a).
Excel orders text by a collation, which is locale-dependent and documented
only for sorting (Microsoft's "Sort data in a range or table": hyphens and
apostrophes are ignored, unless two texts differ in nothing else). These
rows ask the maintainer's Excel for iPhone what it does, before a library's
order is chosen. Rows 1 to 8 sort a list and join it with |, so one cell shows
a whole order; the rest ask < and = of a pair, and MATCH of a sorted list.

    python3 -I collation.py --write collation.xlsx     # the workbook to send
    FORGE=../../target/debug/forge python3 -I collation.py   # Forge's answers

The Forge column is the answer of the Forge that wrote the workbook.
"""
import json, os, re, subprocess, sys, tempfile

ROWS = [
    # Symbols, digits and letters
    '=TEXTJOIN("|",TRUE,SORT({"b";"~";"!";"1";"_";"a";"#";"9";"+";"@";"$";"&"}))',
    # A space and punctuation inside a word
    '=TEXTJOIN("|",TRUE,SORT({"a b";"ab";"a.b";"a,b";"a!";"a"}))',
    # Hyphens and apostrophes, said to be ignored
    '=TEXTJOIN("|",TRUE,SORT({"coop";"co-op";"co\'op";"cop";"co op";"coo";"co-oq"}))',
    # Accents, with their base letter or after z
    '=TEXTJOIN("|",TRUE,SORT({"ez";"éa";"e";"é";"è";"ê";"f";"E";"ëb"}))',
    # Other Latin letters
    '=TEXTJOIN("|",TRUE,SORT({"ss";"ß";"st";"sr";"ae";"æ";"af";"o";"ø";"p";"n";"ñ";"nz"}))',
    # Other scripts
    '=TEXTJOIN("|",TRUE,SORT({"中";"z";"я";"α";"a";"ア";"1"}))',
    # Digits as text
    '=TEXTJOIN("|",TRUE,SORT({"10";"9";"1-2";"12";"1a";"1 2";"02"}))',
    # Case: ignored (a stable sort keeps A before a) or a tie-break
    '=TEXTJOIN("|",TRUE,SORT({"B";"b";"A";"a"}))',
    '="école"<"zoo"',
    '="~x"<"a"',
    '="a-c"<"ab"',
    '="-b"<"a"',
    '="co-op"<"coop"',
    '="coop"<"co-op"',
    '="a"<"a-"',
    '="a"<"A"',
    '="A"<"a"',
    '="ß"<"st"',
    '="!b"<"a"',
    '="1"<"!"',
    '=" "<"!"',
    '=""<" "',
    '="é"<"f"',
    '="–b"<"a"',
    '="ß"="ss"',
    '="é"="e"',
    '="co-op"="coop"',
    '=MATCH("f",{"a";"é";"z"},1)',
    '=MATCH("b",{"a";"co-op";"coop";"z"},1)',
]

PREFIX = {"TEXTJOIN": "_xlfn.", "SORT": "_xlfn._xlws."}


def excel_formula(formula):
    for name, prefix in PREFIX.items():
        formula = formula.replace(name + "(", prefix + name + "(")
    return formula


def forge_answer(forge, formula, workdir):
    """Forge's answer as the sheet shows it, or refused: a column of one row,
    as a scalar holds no text"""
    path = os.path.join(workdir, "asked.yaml")
    with open(path, "w", encoding="utf-8") as f:
        f.write(f'_forge_version: "5.7.0"\nq:\n  x: [1]\n  c: {json.dumps(formula)}\n')
    out = subprocess.run([forge, "calculate", path, "--dry-run"], capture_output=True, text=True, check=False)
    found = re.search(r"^\s+c = \[(.*)\]$", out.stdout, re.M)
    if not found:
        return "refused"
    answer = found.group(1)
    return json.loads(answer) if answer.startswith('"') else answer


def write(path, answers):
    """One sheet for a phone: #, Excel (a one-cell array formula), Forge, and the formula as text"""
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
    for r, (formula, forge) in enumerate(zip(ROWS, answers), 3):
        s.cell(r, 1, r - 2)
        s.cell(r, 2).value = ArrayFormula(f"B{r}", excel_formula(formula))
        s.cell(r, 2).fill = PatternFill("solid", fgColor="FFF2CC")
        s.cell(r, 3, forge).data_type = "s"
        s.cell(r, 4, formula[1:]).data_type = "s"
        s.cell(r, 1).alignment = Alignment(horizontal="center")
    for col, width in zip("ABCD", [4, 26, 26, 60]):
        s.column_dimensions[col].width = width
    s.freeze_panes = "A3"
    wb.save(path)


def main():
    forge = os.environ.get("FORGE", "forge")
    with tempfile.TemporaryDirectory() as workdir:
        answers = [forge_answer(forge, formula, workdir) for formula in ROWS]
    if len(sys.argv) > 2 and sys.argv[1] == "--write":
        write(sys.argv[2], answers)
    for row, (formula, answer) in enumerate(zip(ROWS, answers), 1):
        print(f"{row:2}  {answer:40}  {formula}")


if __name__ == "__main__":
    main()
