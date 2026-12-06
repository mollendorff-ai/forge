// A change Forge refused, said in a sentence (roadmap F-STUDIO-ERRORS).
// Forge's `edit` words a refusal for a command line: "Validation error:
// delete assumptions.price_per_dozen: Forge refuses the model with this
// change: Formula evaluation error: 1 formula failed: - months.revenue row 1:
// Unknown name: ... Not calculated, because they use a failed formula: - ...
// No file was changed". The card that asked already says which change it was
// and that nothing changed, so those words go; what is left is Forge's own,
// unchanged: the failed formula's message first, then the other failures,
// then the names not calculated, folded. A delete refused because formulas
// use the name says which, each a link to its card.
import { esc } from "./text.js";

// The words `edit` puts around the engine's message, in the order it puts
// them: the change's op (Op::name in src/edit/mod.rs) and path first
const OP = /^(?:set_value|set_formula|add|delete|rename|make_uncertain|make_certain|add_strategy|delete_strategy|add_player|delete_player|set_habit|insert|add_threshold) \S+: /u;
const FORGE_REFUSES = "Forge refuses the model with this change: ";
const FORMULA_ERROR = "Formula evaluation error: ";
const NOT_CALCULATED = "Not calculated, because they use a failed formula:";
// A failure starts with the formula's name (a column's with its row). A name
// holds what Forge's names hold (is_name in src/edit/mod.rs, nameFor in
// edit.js), the marks of Devanagari's vowels too; the engine words a name it
// does not know four ways (src/core/array_calculator/evaluator/mod.rs)
const NAMED = /^(@?[\p{Alphabetic}\p{M}\p{N}_.]+)(?: row \d+)?: /u;
const UNKNOWN = /Unknown (?:name|variable|column|included value): (@?[\p{Alphabetic}\p{M}\p{N}_.]*[\p{Alphabetic}\p{M}\p{N}_])/u;

const failure = (text) => {
  const named = NAMED.exec(text), unknown = UNKNOWN.exec(text);
  return { text, path: named ? named[1] : null, unknown: unknown ? unknown[1] : null };
};

// The engine's message without the wrapping, as parts: the failures (each its
// line, the formula's name and the name it did not know) and the names not
// calculated. A message of another shape is one failure, as Forge words it.
export function readRefusal(message) {
  let m = String(message).trim().replace(/\.? No file was changed\.?$/u, "");
  if (m.startsWith("Validation error: ")) m = m.slice("Validation error: ".length).replace(OP, "");
  if (m.startsWith(FORGE_REFUSES)) m = m.slice(FORGE_REFUSES.length);
  if (m.startsWith(FORMULA_ERROR)) m = m.slice(FORMULA_ERROR.length);
  const lines = m.split("\n");
  if (!/^\d+ formulas? failed:$/u.test(lines[0])) return { failures: [failure(m)], notCalculated: [] };
  const failures = [], notCalculated = [];
  let list = failures;
  for (const line of lines.slice(1).map((l) => l.trim()).filter(Boolean)) {
    if (line === NOT_CALCULATED) { list = notCalculated; continue; }
    const item = line.startsWith("- ") ? line.slice(2) : line === "-" ? "" : null;
    if (item === "") continue;
    // A line that is not an item goes on with the one before, so no word is lost
    if (item === null && list.length) {
      const last = list.pop();
      list.push(list === failures ? failure(`${last.text} ${line}`) : `${last} ${line}`);
    } else list.push(list === failures ? failure(item ?? line) : item ?? line);
  }
  return { failures, notCalculated };
}

// "a", "a and b", "a, b and c"
const and = (xs) => (xs.length < 2 ? xs.join("") : `${xs.slice(0, -1).join(", ")} and ${xs[xs.length - 1]}`);
// A name is a link to its card when the page has one (`isCard`)
const linker = (isCard) => (path) => (isCard(path) ? `<button type="button" class="card-link" data-card-of="${esc(path)}">${esc(path)}</button>` : esc(path));
const linkedWith = (link) => (f) => (f.path ? link(f.path) + esc(f.text.slice(f.path.length)) : esc(f.text));
// "months.card_fees (uses months.revenue)"
const linkedNameWith = (link) => (x) => { const name = /^\S+/u.exec(x); return name ? link(name[0]) + esc(x.slice(name[0].length)) : esc(x); };

// The formulas that use `deleted`: those that failed on its name, as they
// write it (price, assumptions.price or @costs.price)
export function usersOf(read, deleted) {
  const name = deleted.split(".").pop();
  const uses = (n) => n === deleted || n === name || deleted.endsWith("." + n);
  return [...new Set(read.failures.filter((f) => f.path && f.unknown && uses(f.unknown)).map((f) => f.path))];
}

// The refusal as the page shows it: its first line, then what else Forge
// said. `deleted` is the path of a refused delete, when it was one; `isCard`
// says which names have a card to link to.
export function refusalHtml(message, deleted = null, isCard = () => false) {
  const read = readRefusal(message);
  const link = linker(isCard), linked = linkedWith(link), linkedName = linkedNameWith(link);
  const users = deleted ? usersOf(read, deleted) : [];
  const first = users.length
    ? `${and(users.map(link))} ${users.length > 1 ? "use" : "uses"} ${esc(deleted.split(".").pop())}`
    : linked(read.failures[0]);
  const rest = users.length ? read.failures : read.failures.slice(1);
  const n = read.notCalculated.length;
  return `<p class="refusal-first">${first}</p>`
    + (rest.length ? `<ul class="refusal-list">${rest.map((f) => `<li>${linked(f)}</li>`).join("")}</ul>` : "")
    + (n ? `<details class="refusal-fold"><summary>${n} not calculated, because they use a failed formula</summary><ul class="refusal-list">${read.notCalculated.map((x) => `<li>${linkedName(x)}</li>`).join("")}</ul></details>` : "");
}
