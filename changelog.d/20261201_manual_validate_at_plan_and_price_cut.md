### Changed

- **The skill, `docs/MCP.md` and lesson 5 say `forge validate` checks an uncertain model at its plan** (M-VALIDATE-AT-PLAN-DOCS). The skill said `forge validate` refuses a model with `MC.` distributions, as it did before 10.0.0-rc.39. `docs/MCP.md` names `forge_validate`'s `at_plan`, and lesson 5 runs `forge validate` on the uncertain bagel shop.
- **The price cut is one file** (M-PRICE-CUT-ONE-FILE). `examples/questions/price_cut.yaml` now holds the share of customers who leave as a range, with 28 in 100 at plan, and is played with `forge game --plan` and simulated. `price_cut_unsure.yaml`, kept only because `forge game` could not play an uncertain street at its plan, is gone.
