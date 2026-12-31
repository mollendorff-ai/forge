### Fixed

- **`forge simulate` prints a decision's value of 730 as "about 730".** A
  value from 100 to 999 that ends in 0 lost its zeros, 730 as "about 73" and
  700 as "about 7": what knowing every input is worth, each input's value,
  its bound and the best option's lead, since 10.0.0-rc.52. The JSON, MCP,
  REST and Studio were right.
  <!-- test: an_evpi_of_730_is_printed_as_730 -->
