// A change Forge refused, as Studio shows it (studio/refusal.js, roadmap
// F-STUDIO-ERRORS): the words `forge edit` wraps the engine's message in go,
// the failed formula's message comes first, the names not calculated are a
// list folded under it, and a delete refused because formulas use the name
// says which. Every word left is Forge's. The messages are the ones Forge
// gives on the bagel (examples/bagel/bagel.yaml); elements.mjs and
// formulas.mjs check the same in the page, with Forge's own messages.
//
//   node studio/tests/refusal.mjs

import { readRefusal, usersOf, refusalHtml } from "../refusal.js";

const failures = [];
const same = (what, got, want) => { if (JSON.stringify(got) !== JSON.stringify(want)) failures.push(`${what}: got ${JSON.stringify(got)}, want ${JSON.stringify(want)}`); };
// The text a person reads, line by line: each paragraph, item and summary
const text = (html) => html.replace(/<\/(p|li|summary)>/g, "\n").replace(/<[^>]+>/g, "").replace(/&quot;/g, '"').replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&").split("\n").filter(Boolean);
// The cards a refusal links to, in order
const links = (html) => [...html.matchAll(/data-card-of="([^"]+)"/g)].map((m) => m[1]);

// Deleting price_per_dozen in the bagel
const deleted = `Validation error: delete assumptions.price_per_dozen: Forge refuses the model with this change: Formula evaluation error: 1 formula failed:
  - months.revenue row 1: Unknown name: assumptions.price_per_dozen. (formula: =dozens * assumptions.price_per_dozen)
  Not calculated, because they use a failed formula:
  - months.card_fees (uses months.revenue)
  - months.costs (uses months.card_fees)
  - months.profit (uses months.revenue)
  - year.first_year_return (uses year.profit)
  - year.food_cost_share (uses year.revenue)
  - year.margin (uses year.profit)
  - year.npv_first_year (uses months.profit)
  - year.profit (uses months.profit)
  - year.revenue (uses months.revenue)
  - year.worst_month_profit (uses months.profit). No file was changed`;
const read = readRefusal(deleted);
same("the delete's failure", read.failures, [{ text: "months.revenue row 1: Unknown name: assumptions.price_per_dozen. (formula: =dozens * assumptions.price_per_dozen)", path: "months.revenue", unknown: "assumptions.price_per_dozen" }]);
same("the delete's names not calculated", read.notCalculated.length, 10);
same("the last name, without 'No file was changed'", read.notCalculated[9], "year.worst_month_profit (uses months.profit)");
same("who uses price_per_dozen", usersOf(read, "assumptions.price_per_dozen"), ["months.revenue"]);
const shown = refusalHtml(deleted, "assumptions.price_per_dozen");
same("the delete's first line", text(shown)[0], "months.revenue uses price_per_dozen");
same("the delete's lines", text(shown).slice(1, 3), ["months.revenue row 1: Unknown name: assumptions.price_per_dozen. (formula: =dozens * assumptions.price_per_dozen)", "10 not calculated, because they use a failed formula"]);
same("the delete's names, folded", /<details[^>]*><summary>10 not calculated/.test(shown), true);
same("each name a link to its card", links(shown).slice(0, 3), ["months.revenue", "months.revenue", "months.card_fees"]);
for (const prefix of ["Validation error", "delete assumptions", "Forge refuses", "Formula evaluation error", "No file was changed", "formula failed"]) {
  if (shown.includes(prefix)) failures.push(`the delete still says "${prefix}"`);
}

// Deleting profit, which two formulas use as it is written in their group
const two = "Validation error: delete year.profit: Forge refuses the model with this change: Formula evaluation error: 2 formulas failed:\n  - year.first_year_return: Unknown variable: profit (formula: =profit / assumptions.oven_and_fit_out)\n  - year.margin: Unknown variable: profit (formula: =profit / revenue). No file was changed";
same("two formulas use profit", text(refusalHtml(two, "year.profit"))[0], "year.first_year_return and year.margin use profit");
same("their lines", text(refusalHtml(two, "year.profit")).slice(1), ["year.first_year_return: Unknown variable: profit (formula: =profit / assumptions.oven_and_fit_out)", "year.margin: Unknown variable: profit (formula: =profit / revenue)"]);
same("three names joined", text(refusalHtml(two.replace("2 formulas failed:", "3 formulas failed:\n  - months.x: Unknown variable: year.profit (formula: =year.profit)"), "year.profit"))[0], "months.x, year.first_year_return and year.margin use profit");

// A typo in margin's formula
const typo = "Validation error: set_formula year.margin: Forge refuses the model with this change: Formula evaluation error: year.margin: Unknown variable: reveune. Did you mean 'revenue'? (formula: =profit / reveune). No file was changed";
const typoLines = text(refusalHtml(typo));
same("the typo's first line", typoLines, ["year.margin: Unknown variable: reveune. Did you mean 'revenue'? (formula: =profit / reveune)"]);
same("the typo links its formula", links(refusalHtml(typo)), ["year.margin"]);
// Not a delete: two failures, the first one first
same("a set_formula's failures", text(refusalHtml(two.replace("delete year.profit", "set_formula year.x"))), ["year.first_year_return: Unknown variable: profit (formula: =profit / assumptions.oven_and_fit_out)", "year.margin: Unknown variable: profit (formula: =profit / revenue)"]);
// A delete that failed for another reason says what Forge says
same("a delete no formula uses", text(refusalHtml("Validation error: delete nothing: it is not in the model (bagel.yaml). No file was changed", "nothing")), ["it is not in the model (bagel.yaml)"]);
// A message of another shape is shown as Forge words it, escaped
same("another message", text(refusalHtml("Validation error: the model <x> & \"y\"")), ['the model <x> & "y"']);
same("another message, escaped", refusalHtml("a <b>"), "<p class=\"refusal-first\">a &lt;b&gt;</p>");
// A Unicode name is a name
same("a Unicode name", readRefusal("Validation error: delete 假设.单价: Forge refuses the model with this change: Formula evaluation error: 假设.收入: Unknown variable: 单价 (formula: =单价 * 2). No file was changed").failures, [{ text: "假设.收入: Unknown variable: 单价 (formula: =单价 * 2)", path: "假设.收入", unknown: "单价" }]);

if (failures.length) {
  console.error(failures.map((f) => `FAIL ${f}`).join("\n"));
  process.exit(1);
}
console.log("Refusals: the wrapping goes, the failed formula comes first, its names folded under it, and a delete says which formulas use the name.");
