### Added

- **`forge calculate --only NAME` and `forge scenarios --only NAME`**
  print only the results asked for: a scalar (`terms.payment`), a group
  (`terms`), a table (`schedule`) or one of its columns
  (`schedule.payment`), the flag given again or the names separated by
  commas. On the mortgage, `--only terms.payment` prints the payment,
  2563.6876…, and none of the schedule's 300 rows. What is written to the
  file is the same as without it, and a name that is no result is
  refused with the groups and tables there are.
