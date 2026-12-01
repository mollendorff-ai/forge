### Changed

- **Excel agrees with Forge on the four cells where Gnumeric and LibreOffice differ (ADR-062).** `PRICEDISC` on 30/360 from a settlement in February (two cases), `DB` where the period's depreciation is below 1E-12 of the cost, and `TEXT(1.005, "0%")` (101%) give Excel's answers in Forge. They are four cases of the Gnumeric suite, and the sweep's rules for them cite Excel (E-EXCEL-CHECKS-PENDING). No answer changes.
