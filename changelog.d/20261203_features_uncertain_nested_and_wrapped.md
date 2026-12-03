### Fixed

- **An uncertain input two includes down is found.** `forge calculate` and the what-if commands refuse it by its full name (`@costs.@market.flour`), and `--plan` and `forge simulate` draw and plan it, where they used to fail on an unknown function. An uncertain file that two includes reach is one input, drawn once, so the two copies agree in every simulated future, and `forge edit` makes an input of such a file uncertain.
- **A distribution inside a formula is refused, saying how to write it.** `=MAX(MC.Normal(2, 1), 0)` or `=MC.Normal(2, 1) + 1` failed as an unknown function in every command; each now names the input and says to give the distribution an input of its own, which `forge simulate` and `--plan` run.
