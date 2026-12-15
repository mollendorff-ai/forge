### Changed

- **Forge Studio shows a name under `IFERROR` that the model does not hold as a warning.**
  `=IFERROR(nothing_here, 0)` is 0, as in Excel, and `forge calculate` warns that
  `nothing_here` names nothing; Studio showed the 0 and no warning, so a typo stayed
  a silent fallback. The status now says "1 warning" and the sheet names it.
