# From a workbook to a model and back

Many models start as a workbook. This page takes one across: `forge export` writes a workbook from a model, `forge import` reads one back, and in between the model is text, which git keeps and `forge edit` changes line by line, as [lesson 3](03-keeping-a-model.md) does. It shows what comes in as a formula and what as a value, and what Excel cannot hold.

The workbook here is made by Forge from the bagel shop of [lesson 1](01-first-ten-minutes.md), so that every command can be run as you read. A workbook of your own is read the same way: a sheet whose header is `Name`, `Value` is a group of inputs, a sheet of labels and amounts that other cells add up is one too, and any other sheet is a table with its header in the first row (`forge import --help` has the whole rule).

Studio does the same in a browser tab with nothing installed: Files opens a workbook and saves one ([the tour](studio.md)).

## Out: forge export

```text
$ forge export examples/bagel/bagel.yaml shop.xlsx
✅ Export Complete!
   Excel file: shop.xlsx
⚠️  Not exported, or not as Excel formulas:
   - scenarios: not exported (base, flour_shock, rainy_year, tourist_summer); Excel has no equivalent, so keep the YAML file as the source of truth
   - tornado: not exported; Excel has no equivalent, so run them from the YAML file
   - comments (5 line(s) with #) not exported; they stay in the YAML file
```

`shop.xlsx` has a sheet for the table of months, one for each group of inputs and one for the included file `costs.yaml`, and each formula is a formula in a cell, so changing a price in Excel changes the profit there. What the workbook cannot hold is listed, every time, and stays in the YAML file: the scenarios, the tornado, the comments. The list is the reason the YAML file stays the source of truth and the workbook is what you hand to someone who lives in Excel.

## In: forge import

```text
$ forge import shop.xlsx shop.yaml
✅ Import Complete!
   YAML file: shop.yaml
   Included files: costs.yaml
✅ All 18 formula(s) kept as formulas
```

Every Excel formula came back as a Forge formula, with the names of the model (`months.profit`, not `H2:H13`), and the sheet of `costs` came back as its own file, `costs.yaml`, beside `shop.yaml`. Open `shop.yaml`: the inputs are values, and the year's results are formulas with their results next to them.

```yaml
# shop.yaml, part of it
  revenue:
    formula: =SUM(months.revenue)
    value: 386827.449537828
  profit:
    formula: =SUM(months.profit)
    value: 786.320361712362
```

A formula Forge cannot express is imported as its value instead, and the import lists it: a reference to another row of a table, a range where Forge reads the row's own value, a named range. The count line is the check: when it says `All 18 formula(s) kept`, nothing came in as a bare number.

## A workbook with Excel tables

A workbook that holds an Excel table (a range turned into a table with Insert, Table, and a name such as `SalesTbl`) is read by the name Excel gives the table's columns. Say `Sales` is the sheet of the table `SalesTbl` (header `region`, `units`, `price`, `revenue`) and a `Summary` sheet adds it up. These come back as formulas of the model, not as numbers:

| In Excel | In the model |
| --- | --- |
| `=SUM(SalesTbl[revenue])` | `=SUM(sales.revenue)` |
| `=SUM(SalesTbl[[#Data],[revenue]])` | `=SUM(sales.revenue)` |
| `=SUM(Sales!D:D)` | `=SUM(sales.revenue)` |
| `=SalesTbl[@units] * SalesTbl[@price]`, in a row of the table | `=units * price` |
| `=SalesTbl[[#This Row],[units]]`, in a row of the table | `=units` |

A whole column such as `Sales!D:D` is read inside `SUM`, `AVERAGE`, `MIN`, `MAX`, `COUNT`, `PRODUCT` and `MEDIAN`, which leave out the header's text. Anything else stays a value, and the import lists it as a warning, the way it lists a named range it cannot follow: `[#All]`, `[#Headers]` and `[#Totals]`, `COUNTA`, `ROWS`, `MATCH`, `INDEX` and `COUNTIF` over a whole column (`COUNTA(Sales!A:A)` counts the header too), a bare column in a scalar (`=SalesTbl[revenue]` with no function around it), and a table with a totals row. The count line, `All N formula(s) kept`, is where to look.

This needs the release after 10.0.0-rc.50: that release reads such a workbook with the total as a number and the warning `unsupported name 'SalesTbl'`.

## What an uncertain input becomes

Excel has no distribution, so an input that Forge draws from one is written as its plan value, with the formula in a note and a line in the list. Write a small model with one:

```yaml
# stall.yaml
_forge_version: "5.1.0"
stall:
  price: 4
  cups_per_day: {formula: "=MC.Triangular(80, 100, 130)", value: 100}
  days: 26
  revenue: {formula: "=price * cups_per_day * days"}
```

```text
$ forge export stall.yaml stall.xlsx
⚠️  Not exported, or not as Excel formulas:
   - stall.cups_per_day: written as its plan value 100 (function MC.Triangular has no Excel equivalent; forge simulate draws it): =MC.Triangular(80, 100, 130)
```

```text
$ forge import stall.xlsx stall-back.yaml
✅ All 1 formula(s) kept as formulas
```

The workbook calculates the plan, 100 cups a day. Back in YAML, `cups_per_day` is the number 100 and the distribution is gone, so a model that is run with `forge simulate` keeps its YAML file and sends the workbook only as a copy.

## Keep it in git, change it, send it back

The imported model is a file like any other. Calculate it, keep it as lesson 3 does, change the price and calculate again:

```text
$ forge calculate shop.yaml
✅ shop.yaml is up to date (no stored result changed)
```

```text
$ forge edit shop.yaml --set assumptions.price_per_dozen=17
✅ Wrote shop.yaml (as it was: shop.yaml.bak)
```

```text
$ forge calculate shop.yaml
💾 7 values updated in shop.yaml
```

```text
$ forge report shop.yaml
group     revenue     profit  margin  dozens_sold  food_cost_share  worst_month_profit  npv_first_year  first_year_return
year   411,004.17  24,334.44    5.9%    24,176.72           0.1506           -6,571.56      -73,239.67             0.2562
```

A price of 17 instead of 16 turns the year from a profit of 786.32 into 24,334.44. Then the workbook for whoever lives in Excel:

```text
$ forge export shop.yaml shop17.xlsx
✅ Export Complete!
   Excel file: shop17.xlsx
```

`shop17.xlsx` holds the new price and every result that follows from it, as formulas that go on working when its reader changes a cell. When they send a changed workbook back, `forge import` it again and `git diff` shows, line by line, what they changed.

## Your turn

The oven and fit-out cost 95,000. At a price of 17, what share of it does the first year's profit pay back?

<details>
<summary>The answer</summary>

`first_year_return` is the year's profit over that cost: 24,334.44 / 95,000 = `0.2562`, which is what `forge report` printed. At 16 the same ratio was 0.0083: the oven paid back almost nothing in the first year, and a dollar on the dozen made it a quarter.

</details>

Next: [Keeping a model](03-keeping-a-model.md) has git and `forge validate`, or [4. What if](04-what-if.md) asks what else the price could be.
