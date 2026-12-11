### Fixed

- **`VARIANCE_STATUS` takes a threshold, `"cost"` or `"revenue"` as its third argument, and any other text is an error that names the three.** `=VARIANCE_STATUS(80, 100, "costs")` was -1 (unfavorable), read as no argument at all; it is now `#VALUE!`. `"revenue"`, in any case, is the default written out, so `=VARIANCE_STATUS(90, 100, "revenue")` is still -1. `forge export` writes the call the same way, and no longer writes `"0.5"`, `TRUE` or other text as a formula with the 1% band (it writes the value), and `forge functions` shows the third argument.
  <!-- test: variance_status_reads_its_third_argument_as_excel_reads_it -->
