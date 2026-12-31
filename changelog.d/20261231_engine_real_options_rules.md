### Fixed

- **`forge real-options` says to expand or contract only where it pays.** The
  rule of thumb of an expand was twice its cost and a contract's was the
  factor times today's value, whatever the other inputs: it said to pay 20 for
  a tenth more of a project worth 100, and to give up half of a project worth
  49 to save 10. An expand's is now cost / (factor - 1), 200 there, and a
  contract's savings / (1 - factor), 20. The options' values were right.
  <!-- test: an_expand_and_a_contract_are_taken_where_they_pay -->
- **An amount under a cent in `forge decision-tree` and `forge real-options`
  is no longer `$0.00`.** Below 1 an amount keeps four significant digits
  (`$0.000694`), as in `forge report`, and the rules of thumb and the
  recommendation are no longer rounded to whole dollars (`value < $0.41` was
  `value < $0`).
  <!-- test: two_choices_under_a_cent_do_not_read_the_same -->
