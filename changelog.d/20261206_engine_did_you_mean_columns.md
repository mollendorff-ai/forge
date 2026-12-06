### Changed

- **A misspelt column or table is answered with the column that is there.** `=SUM(months.profits)` answered only `Unknown column: months.profits`, and `=SUM(month.profit)` only `Unknown name: month.profit.`; both now add `Did you mean 'months.profit'?`, as a misspelt variable already did.
