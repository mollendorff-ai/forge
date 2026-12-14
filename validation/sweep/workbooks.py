"""forge import and forge export on workbooks Forge did not write (AU-MAP-IMPORT-EXPORT).

Each case is a workbook made by openpyxl with what a modeller's sheet holds
(merged cells, absolute and mixed references, a 1904 date system, a formula
giving text, an error cell, a named range, a second sheet, a structured
reference, dates, percentages, booleans, empty cells). LibreOffice opens and
recalculates it (so every cell holds the value an engine that is not Forge
gives), Forge imports that file, calculates the model and exports it, and the
values of the exported workbook are compared with LibreOffice's, sheet by
sheet, as a sorted list of values: the layout of an import (a sheet of
scalars becomes Name and Value) is not what is judged, the figures are.

    FORGE=../../target/release/forge python3 -I workbooks.py [--only NAME] [--keep DIR]

A difference is printed with both lists. A case named in KNOWN is a finding
already filed (its item); a new difference exits 1 with --fail.
"""
import datetime as dt, os, re, shutil, subprocess, sys, tempfile, warnings

warnings.filterwarnings("ignore")

import openpyxl
from openpyxl.workbook.defined_name import DefinedName
from openpyxl.worksheet.table import Table

FORGE = os.environ.get("FORGE", "forge")
KNOWN = {"merged_cells": "E-IMPORT-TITLE-ROW-SILENT", "error_cell": "E-IMPORT-ERROR-CELL"}


def case_basic(wb):
    s = wb.active
    s.title = "Data"
    s.append(["Item", "Qty", "Price", "Total"])
    for i, (n, q, p) in enumerate([("a", 2, 10.5), ("b", 3, 4), ("c", 5, 1.25)], 2):
        s.append([n, q, p, f"=B{i}*C{i}"])
    s["F1"], s["F2"] = "Tax", 0.2
    s["F3"] = "=SUM(D2:D4)*(1+$F$2)"


def case_scalars_sheet(wb):
    s = wb.active
    s.title = "Inputs"
    s.append(["Name", "Value"])
    s.append(["rate", 0.05])
    s.append(["years", 10])
    s.append(["principal", 1000])
    s.append(["growth", "=principal_cell_placeholder"])
    s["B5"] = "=B4*(1+B2)^B3"
    s["A5"] = "future"


def case_merged_cells(wb):
    s = wb.active
    s.title = "Report"
    s["A1"] = "Quarterly"
    s.merge_cells("A1:C1")
    s.append(["Region", "Q1", "Q2"])
    s.append(["north", 10, 20])
    s.append(["south", 5, 7])
    s["D2"] = "Total"
    s["D3"] = "=B3+C3"
    s["D4"] = "=B4+C4"


def case_references(wb):
    s = wb.active
    s.title = "Refs"
    s.append(["x", "y", "abs", "mixed_col", "mixed_row"])
    for i in range(2, 6):
        s.append([i, i * 10, f"=A{i}*$A$2", f"=$A{i}+B{i}", f"=A$2+B{i}"])


def case_date_1904(wb):
    wb.epoch = dt.datetime(1904, 1, 1)
    s = wb.active
    s.title = "Dates"
    s.append(["when", "plus30", "year"])
    for i, d in enumerate([dt.datetime(2024, 1, 15), dt.datetime(2024, 12, 31), dt.datetime(1999, 7, 4)], 2):
        s.append([d, f"=A{i}+30", f"=YEAR(A{i})"])
        s[f"A{i}"].number_format = "yyyy-mm-dd"
        s[f"B{i}"].number_format = "yyyy-mm-dd"


def case_text_formulas(wb):
    s = wb.active
    s.title = "Text"
    s.append(["name", "n", "label", "flag", "upper"])
    for i, (n, k) in enumerate([("apple", 3), ("kiwi", 12), ("fig", 0)], 2):
        s.append([n, k, f'=A{i}&"-"&B{i}', f'=IF(B{i}>5,"big","small")', f"=UPPER(A{i})"])


def case_error_cell(wb):
    s = wb.active
    s.title = "Errors"
    s.append(["a", "b", "ratio", "safe"])
    s.append([4, 2, "=A2/B2", "=IFERROR(A2/B2,0)"])
    s.append([4, 0, "=A3/B3", "=IFERROR(A3/B3,-1)"])


def case_named_range(wb):
    s = wb.active
    s.title = "Model"
    s.append(["Name", "Value"])
    s.append(["base", 200])
    s.append(["uplift", 0.1])
    s.append(["result", "=Base*(1+Uplift)"])
    wb.defined_names["Base"] = DefinedName("Base", attr_text="Model!$B$2")
    wb.defined_names["Uplift"] = DefinedName("Uplift", attr_text="Model!$B$3")


def case_second_sheet(wb):
    s = wb.active
    s.title = "Assumptions"
    s.append(["Name", "Value"])
    s.append(["price", 12.5])
    s.append(["units", 40])
    t = wb.create_sheet("Calc")
    t.append(["Name", "Value"])
    t.append(["revenue", "=Assumptions!B2*Assumptions!B3"])
    t.append(["after_tax", "=B2*0.75"])


def case_structured_reference(wb):
    s = wb.active
    s.title = "Sales"
    s.append(["Item", "Qty", "Price", "Total"])
    for i, (n, q, p) in enumerate([("a", 2, 3.5), ("b", 4, 2.25), ("c", 1, 10)], 2):
        s.append([n, q, p, f"=SalesT[[#This Row],[Qty]]*SalesT[[#This Row],[Price]]"])
    tab = Table(displayName="SalesT", ref="A1:D4")
    s.add_table(tab)
    s["F1"] = "grand"
    s["F2"] = "=SUM(SalesT[Total])"


def case_dates_percent_booleans(wb):
    s = wb.active
    s.title = "Mixed"
    s.append(["day", "share", "ok", "note", "amount"])
    s.append([dt.datetime(2024, 3, 1), 0.25, True, "x", 100])
    s.append([dt.datetime(2024, 4, 1), 0.5, False, None, 200])
    s.append([None, 0.75, True, "z", None])
    s["A2"].number_format = "yyyy-mm-dd"
    s["A3"].number_format = "yyyy-mm-dd"
    s["B2"].number_format = "0%"
    s["B3"].number_format = "0%"
    s["B4"].number_format = "0%"
    s["F1"] = "total"
    s["F2"] = "=SUM(E2:E4)"


def case_other_row_reference(wb):
    s = wb.active
    s.title = "Flow"
    s.append(["month", "cash", "running"])
    s.append([1, 100, "=B2"])
    for i in range(3, 7):
        s.append([i - 1, 50 * i, f"=C{i - 1}+B{i}"])


def case_empty_cells_and_trailing(wb):
    s = wb.active
    s.title = "Gaps"
    s.append(["a", "b", "c"])
    s.append([1, None, 3])
    s.append([None, 2, None])
    s.append([4, 5, 6])
    s["A9"] = None
    s["D1"] = "sum"
    s["D2"] = "=SUM(A2:C4)"


def case_unicode_names(wb):
    s = wb.active
    s.title = "hypothèses"
    s.append(["Name", "Value"])
    s.append(["coût_unitaire", 12])
    s.append(["quantité", 5])
    s.append(["total", "=B2*B3"])


def case_text_that_looks_like_numbers(wb):
    s = wb.active
    s.title = "Codes"
    s.append(["code", "n"])
    s.append(["007", 7])
    s.append(["1E3", 1000])
    s.append(["12", 12])
    s["A4"].data_type = "s"
    s["C1"] = "len"
    s["C2"] = "=LEN(A2)"


def case_empty_string_and_logicals(wb):
    s = wb.active
    s.title = "Flags"
    s.append(["n", "blank_if_neg", "positive", "both"])
    for i, n in enumerate([5, -2, 0], 2):
        s.append([n, f'=IF(A{i}<0,"",A{i})', f"=A{i}>0", f"=AND(A{i}>=0,A{i}<10)"])


def case_lookups_across_sheets(wb):
    s = wb.active
    s.title = "Orders"
    s.append(["sku", "qty", "price"])
    for i, (k, q) in enumerate([("b", 2), ("a", 5), ("c", 1)], 2):
        s.append([k, q, f"=VLOOKUP(A{i},Prices!$A$2:$B$4,2,FALSE)"])
    t = wb.create_sheet("Prices")
    t.append(["sku", "price"])
    for r in [("a", 1.5), ("b", 2.5), ("c", 4)]:
        t.append(list(r))
    s["E1"] = "revenue"
    s["E2"] = "=SUMPRODUCT(B2:B4,C2:C4)"
    s["E3"] = '=SUMIF(A2:A4,"a",B2:B4)'


def case_date_formulas(wb):
    s = wb.active
    s.title = "Cal"
    s.append(["start", "months", "end", "eom", "weekday"])
    for i, (d, m) in enumerate([(dt.datetime(2024, 1, 31), 1), (dt.datetime(2024, 2, 29), 12)], 2):
        s.append([d, m, f"=EDATE(A{i},B{i})", f"=EOMONTH(A{i},B{i})", f"=WEEKDAY(A{i})"])
        for c in "ACD":
            s[f"{c}{i}"].number_format = "yyyy-mm-dd"


def case_currency_formats(wb):
    s = wb.active
    s.title = "Money"
    s.append(["item", "cost"])
    s.append(["a", 1234.5])
    s.append(["b", 99.999])
    s["B2"].number_format = '"$"#,##0.00'
    s["B3"].number_format = '"$"#,##0.00'
    s["D1"] = "total"
    s["D2"] = "=SUM(B2:B3)"
    s["D2"].number_format = '"$"#,##0.00'


def case_hidden_sheet_and_scalar_mix(wb):
    s = wb.active
    s.title = "Visible"
    s.append(["Name", "Value"])
    s.append(["x", 3])
    s.append(["y", "=x_hidden"])
    s["B3"] = "=Notes!B2*2"
    h = wb.create_sheet("Notes")
    h.append(["Name", "Value"])
    h.append(["factor", 21])
    h.sheet_state = "hidden"


CASES = {k[5:]: v for k, v in dict(globals()).items() if k.startswith("case_")}


def libreoffice_recalc(src, out_dir):
    subprocess.run(["soffice", "--headless", "--calc", "--convert-to", "xlsx:Calc MS Excel 2007 XML", "--outdir", out_dir, src],
                   capture_output=True, text=True, check=True, timeout=180)
    return os.path.join(out_dir, os.path.basename(src))


def sheet_values(path):
    """Each sheet's non-empty values, as sorted strings: numbers to 9 digits."""
    wb = openpyxl.load_workbook(path, data_only=True)
    out = {}
    for ws in wb.worksheets:
        vals = []
        for row in ws.iter_rows():
            for c in row:
                v = c.value
                if v is None or v == "":
                    continue
                if isinstance(v, bool):
                    v = float(v)
                elif isinstance(v, (dt.datetime, dt.date)):
                    v = (v - dt.datetime(1899, 12, 30)).total_seconds() / 86400 if isinstance(v, dt.datetime) else float((v - dt.date(1899, 12, 30)).days)
                if isinstance(v, (int, float)):
                    vals.append(f"{float(v):.9g}")
                else:
                    vals.append("t:" + str(v))
        out[ws.title.lower()] = sorted(vals)
    return out


def labels(vals):
    """The text of a sheet that is a Forge layout (headers, names) is not compared."""
    return [v for v in vals if not v.startswith("t:")]


def run_case(name, build, work):
    d = os.path.join(work, name)
    os.makedirs(d, exist_ok=True)
    wb = openpyxl.Workbook()
    build(wb)
    src = os.path.join(d, "src.xlsx")
    wb.save(src)
    lo_dir = os.path.join(d, "lo")
    os.makedirs(lo_dir, exist_ok=True)
    lo = libreoffice_recalc(src, lo_dir)
    y, x = os.path.join(d, "m.yaml"), os.path.join(d, "out.xlsx")
    imp = subprocess.run([FORGE, "import", lo, y], capture_output=True, text=True)
    if imp.returncode:
        return "import refused: " + (imp.stdout + imp.stderr).strip().splitlines()[-1], None, None, None
    calc = subprocess.run([FORGE, "calculate", y], capture_output=True, text=True)
    if calc.returncode:
        return "calculate refused: " + (calc.stdout + calc.stderr).strip().splitlines()[-1], None, None, None
    exp = subprocess.run([FORGE, "export", y, x], capture_output=True, text=True)
    if exp.returncode:
        return "export refused: " + (exp.stdout + exp.stderr).strip().splitlines()[-1], None, None, None
    rec = os.path.join(d, "recalc.xlsx")
    r = subprocess.run(["ssconvert", "--recalc", x, rec], capture_output=True, text=True)
    return None, sheet_values(lo), sheet_values(x), (sheet_values(rec) if r.returncode == 0 else None)


def compare(want, got):
    """Numbers of each LibreOffice sheet must all be in Forge's exported workbook,
    in the sheet of the same name or, failing that, anywhere (an import may move a
    scalar sheet's values to a sheet of its own). Returns the numbers missing."""
    pool = [v for vs in got.values() for v in labels(vs)]
    missing = []
    for sheet, vs in want.items():
        own = list(labels(got.get(sheet, [])))
        for v in labels(vs):
            if v in own:
                own.remove(v)
                pool.remove(v)
            elif v in pool:
                pool.remove(v)
                missing.append((sheet, v, "in another sheet"))
            else:
                missing.append((sheet, v, "absent"))
    text_missing = []
    pool_t = [v for vs in got.values() for v in vs if v.startswith("t:")]
    for sheet, vs in want.items():
        for v in vs:
            if v.startswith("t:"):
                if v in pool_t:
                    pool_t.remove(v)
                else:
                    text_missing.append((sheet, v, "absent"))
    return missing, text_missing


def main():
    args = sys.argv[1:]
    only = args[args.index("--only") + 1] if "--only" in args else None
    keep = args[args.index("--keep") + 1] if "--keep" in args else None
    work = keep or tempfile.mkdtemp()
    bad = new = 0
    for name, build in CASES.items():
        if only and name != only:
            continue
        refused, want, got, rec = run_case(name, build, work)
        if refused:
            problem = refused
        else:
            missing, text_missing = compare(want, got)
            problem = None if not (missing or text_missing) else f"numbers {missing} text {text_missing}"
            if problem is None and rec is not None:
                # the exported workbook, recalculated by Gnumeric, holds the values Forge wrote
                missing, text_missing = compare(got, rec)
                problem = None if not (missing or text_missing) else f"recalculated by Gnumeric: numbers {missing} text {text_missing}"
        if problem:
            bad += 1
            tag = KNOWN.get(name)
            new += tag is None
            print(f"DIFF {name}: {problem}" + (f"  [{tag}]" if tag else ""))
        else:
            print(f"ok   {name}")
    print(f"== {len(CASES) if not only else 1} workbooks, {bad} differ, {new} not yet filed")
    if not keep:
        shutil.rmtree(work, ignore_errors=True)
    if "--fail" in args and new:
        sys.exit(1)


if __name__ == "__main__":
    main()
