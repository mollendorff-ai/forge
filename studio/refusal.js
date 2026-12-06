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
// A failure starts with the formula's name (a column's with its row)
const NAMED = /^(@?[\p{L}\p{N}_.]+)(?: row \d+)?: /u;
const UNKNOWN = /Unknown (?:name|variable): (@?[\p{L}\p{N}_.]*[\p{L}\p{N}_])/u;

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
  for (const line of lines.slice(1).map((l) => l.trim())) {
    if (line === NOT_CALCULATED) list = notCalculated;
    else if (line.startsWith("- ")) list.push(list === failures ? failure(line.slice(2)) : line.slice(2));
  }
  return { failures, notCalculated };
}

// "a", "a and b", "a, b and c"
const and = (xs) => (xs.length < 2 ? xs.join("") : `${xs.slice(0, -1).join(", ")} and ${xs[xs.length - 1]}`);
const link = (path) => `<button type="button" class="card-link" data-card-of="${esc(path)}">${esc(path)}</button>`;
const linked = (f) => (f.path ? link(f.path) + esc(f.text.slice(f.path.length)) : esc(f.text));
// "months.card_fees (uses months.revenue)"
const linkedName = (x) => { const name = /^\S+/u.exec(x)[0]; return link(name) + esc(x.slice(name.length)); };

// The formulas that use `deleted`: those that failed on its name, as they
// write it (price, assumptions.price or @costs.price)
export function usersOf(read, deleted) {
  const name = deleted.split(".").pop();
  const uses = (n) => n === deleted || n === name || deleted.endsWith("." + n);
  return [...new Set(read.failures.filter((f) => f.path && f.unknown && uses(f.unknown)).map((f) => f.path))];
}

// The refusal as the page shows it: its first line, then what else Forge
// said. `deleted` is the path of a refused delete, when it was one.
export function refusalHtml(message, deleted = null) {
  const read = readRefusal(message);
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
