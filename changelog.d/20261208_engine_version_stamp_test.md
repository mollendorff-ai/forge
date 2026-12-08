### Fixed

- **The test of `forge --version` accepts a commit of more than seven digits.** `git rev-parse --short=7` gives eight or more when the first seven are shared with another object, and the test then failed on a correct version line.
