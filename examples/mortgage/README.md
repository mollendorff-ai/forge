# A mortgage with extra payments

A 450,000 CAD mortgage at 4.79% over 25 years, and what paying 300 more each month does. Canadian fixed rates compound twice a year while payments are monthly, so the monthly rate is `(1 + 4.79%/2)^(1/6) - 1`, not 4.79%/12. All figures are made up. The model was built through the MCP tools on 2026-11-09; the schedule was added with `PREV` and a period column (ADR-053, format 5.2.0).

The payment is 2,563.69 a month and the interest over 25 years 319,106.29. With 300 more a month the loan is paid off in 247 payments (the last one 42.25, in June 2047), the interest is 254,509.41, and the extra payments save 64,596.88 and 53 months. The first year pays 21,056.17 of interest and 13,308.08 of principal.

The model says this twice. The scalar groups use closed forms (`PMT`, `NPER`). The `schedule` table is the loan month by month for 300 months: each month opens with what the month before closed with (`opening: "=PREV(closing, loan.principal)"`), the last payment is whatever is left, and the months after it are zeros. The `check` group is the difference between the two, and is all zeros.

`src/cli/commands/examples/mod.rs` (its `demo_examples` tests) checks these numbers against a month-by-month amortisation loop written in Python, and the schedule's balances against the loop's in months 1, 12, 60, 120, 246 and 247. The exported workbook, recalculated by Gnumeric and by LibreOffice, gives the same values; in it each opening balance reads the cell of the closing balance above. To save 80,000 of interest, the goal seek says to pay 397.04 more a month; the same loop, solved with SciPy, says 397.044208.

`forge calculate` prints every scalar and all 300 rows of the schedule. `--only` prints just what you ask for: `--only terms.payment` is the payment, 2563.68762956532, and `--only saved` is the group of what the extra payments save (`saved.interest` 64596.88, `saved.months` 53 and `saved.years` 4.42). Give it again, or separate names with commas, for more. A name can be a scalar, a group, a table (`schedule`) or one of its columns (`schedule.payment`). What is written to the file is the same as without it, and a name that is no result is refused with the groups and tables there are.

```bash
forge calculate examples/mortgage/mortgage.yaml --dry-run
forge calculate examples/mortgage/mortgage.yaml --dry-run --only terms.payment
forge calculate examples/mortgage/mortgage.yaml --dry-run --only saved
forge goal-seek examples/mortgage/mortgage.yaml --target saved.interest --value 80000 --vary loan.extra_per_month
forge export examples/mortgage/mortgage.yaml mortgage.xlsx
```
