### Changed

- **`forge simulate` says how many draws have no answer when one stops it.**
  A formula that fails in some draws, such as an `IRR` with no rate, still
  stops the run, and the message now gives the count out of all the draws,
  the first of them with its formula, and how to count such draws with
  `IFERROR`. It named only the first.
