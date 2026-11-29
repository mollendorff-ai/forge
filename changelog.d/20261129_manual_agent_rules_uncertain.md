### Changed

- **The guide's rules for an agent say how to commit a model with `MC.` distributions.** Rule 6 of "Rules for an agent in your model repository" (`docs/guide/ai.md`) now says that `forge_validate` refuses such a model as `forge_calculate` does, and that it is committed once `forge_simulate` runs it. Before, rule 5's "commit only when `forge_validate` gives `passed: true`" could not be met by such a model, and two of five agents that followed the rules stopped to ask what to do.
