### Changed

- **The forge-modelling skill says what a model must not leave out.** Its step 2 now opens with four things to find in the question: an input given as a range, a rival's reply, a choice made in turn, and a break-even that must be safe. Each comes with the command that answers it, and the agent is told to read `references/yaml.md` before writing. A weaker model (Haiku 5.5) had held ranges at their likely value and left out the rival.
- **`references/yaml.md` gives the names `forge examples` serves**, beside the files on GitHub. An agent had passed a GitHub file name to `forge_examples`, which refused it.
