### Changed

- **`docs/FEATURES.md`'s Results and `forge simulate --help` say what each printed statistic is.** The standard deviation is the sample's (n - 1: Excel's `STDEV.S`, R's `sd()`), the percentiles are Excel's `PERCENTILE.INC` (R's `quantile` type 7) with P0 and P100 the minimum and the maximum, a threshold's probability is the share of draws that meet it, the drivers are Spearman's rank correlation with tied ranks averaged, and the workbook's `Output_Samples` lets a reader check a figure in Excel.
