### Fixed

- **The Gnumeric suite reads a spec's table of a period column alone as a table.** `{start, count, unit}` as a table's only column was read as a scalar group, and left out of the case's model. No spec does this today (E-GNUMERIC-PERIOD-TABLE).
