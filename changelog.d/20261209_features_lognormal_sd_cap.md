### Changed

- **`MC.Lognormal` warns of a logarithm's mean and sd only when the sd is under 2.**
  `MC.Lognormal(12, 5.9)` no longer warns, and so no longer suggests the
  conversion `MC.Lognormal(5.894e12, 2.135e20)`: a logarithm's sd over 2 is a
  spread of a factor of 7.4 or more, and those arguments are as plausible as
  a value's own mean and sd. `MC.Lognormal(4.6, 0.47)` still warns.
