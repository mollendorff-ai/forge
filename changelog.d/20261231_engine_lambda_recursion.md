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
- **A long chain of `LAMBDA`s that hold one another is let go without running
  out of stack.** A recursion that adds a `LAMBDA` to its accumulator some
  thousands of times ended Forge after it had its answer.
  <!-- test: a_long_chain_of_lambdas_is_let_go -->
- **A formula of chains inside chains is refused past the depth Forge can
  calculate.** `(((1+1)+1+1)+1+1+1)...`, one link more at each of some 35
  levels, passed the limit of 128 levels and ended the process with a stack
  overflow. It is now the error a formula nested too deep has always given.
  <!-- test: the_tree_stays_under_twice_the_limit -->
