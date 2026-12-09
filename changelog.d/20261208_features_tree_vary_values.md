### Added

- **`forge decision-tree --vary` says what each switch is worth.** Each switch carries the decision's value at it and what its two choices are worth a step (0.001) either side: `value`, `before` and `after` in the JSON, and two lines under each printed switch, so how much the choice matters either side of the point needs no second run.

### Fixed

- **A tie region is one switch, with both its ends and the choices tied.** Two choices worth the same over a range of the probability were reported at one end of it, the end the tie-break by name gave, and the change of policy at the other end was hidden. Such a switch now reads `choose "early" up to 20.00%, "early" or "late" (worth the same) up to 50.00%, "late" above`, with `tied_to` and `tied` in the JSON. A decision whose choice gave way to two tied choices up to 100% reported no switch; it now reads `choose "stay" up to 10.00%, "go1" or "go2" (worth the same) above`.
  <!-- test: a_tie_region_is_one_switch_with_its_two_ends -->
