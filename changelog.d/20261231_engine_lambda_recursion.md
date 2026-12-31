### Fixed

- **A `LAMBDA` that calls itself without end is an error and no longer ends
  Forge.** Some 1,100 calls inside one another (fewer in `forge serve` and
  `forge mcp`, some 250 in the browser) ran out of stack, which ends the whole
  process and every other request with it. A recursion may now be 512 calls
  deep, past Excel's own limit of 1,024 divided by the parameters and one, on
  every thread, and past that it is `#NUM!`, as in Excel, with a message that
  names the recursion. The browser's module has a smaller stack and refuses
  sooner, some 150 calls for a short body, with the same message.
  <!-- test: a_recursion_too_deep_is_an_error_that_names_it -->
