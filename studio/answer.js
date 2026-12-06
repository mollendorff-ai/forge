// The answer card: the results a model is about, above its groups, so that
// a person who opened a question sees the answer before the inputs. Which
// results those are is Forge's to say (`model` answers the outputs the
// simulation asks about and the scalar `decision:` chooses by); a model with
// neither is about its main file's last group of results. Each row taps
// through to its card, and every number is the one on that card.

import { esc } from "./text.js";
import { distributionOf } from "./uncertain.js";
import { split } from "./state.js";

// A calculated scalar of the model, not an uncertain input
const calculated = (s) => s.formula != null && !distributionOf(s.formula);

// The scalar a name stands for: its path, or a leaf only one result has
function find(results, name) {
  const exact = results.find((s) => s.path === name);
  if (exact) return exact;
  const byLeaf = results.filter((s) => split(s.path).name === name);
  return byLeaf.length === 1 ? byLeaf[0] : null;
}

// The paths of the answer, in order: the decision's objective, then the
// simulation's outputs that are scalars (a table's column has its own
// card's range), each once; else the last group of the main file that has
// a result, its results in the file's order
export function answerPaths(structure) {
  const main = structure.scalars.filter(calculated);
  const all = [...main, ...structure.includes.flatMap((i) => i.scalars.filter(calculated))];
  const named = [structure.objective, ...(structure.outputs || [])].filter(Boolean).map((n) => find(all, n)).filter(Boolean);
  const paths = [...new Set(named.map((s) => s.path))];
  if (paths.length) return paths;
  const last = main.length ? split(main[main.length - 1].path).group : undefined;
  return main.filter((s) => split(s.path).group === last).map((s) => s.path);
}

export function answerCard(paths) {
  if (!paths.length) return "";
  return `<div class="eyebrow" id="answer"><h2>the answer</h2><span class="tag">tap one for its card</span></div>
    <div class="card stack answer">${paths.map((p) => `<button type="button" class="row answer-row" data-answer-of="${esc(p)}"><span class="ans-name mono">${esc(p)}</span><span class="ans-val" data-ans-val></span><span class="ans-range note" data-ans-range></span></button>`).join("")}</div>`;
}

// Fill in each row: `value(path)` is Forge's number, `text(path)` the card's
// text for it, and `range(path)` the simulation's range or ""
export function drawAnswer(root, { value, text, range }) {
  for (const row of root.querySelectorAll("[data-answer-of]")) {
    const path = row.dataset.answerOf, v = value(path);
    // The number Forge answered, in full, for the screen test
    row.dataset.value = v === undefined || v === null ? "" : String(v);
    const el = row.querySelector("[data-ans-val]");
    el.textContent = text(path);
    el.classList.toggle("neg", typeof v === "number" && v < 0);
    const r = range(path);
    row.querySelector("[data-ans-range]").textContent = r;
    row.querySelector("[data-ans-range]").hidden = !r;
  }
}

// The simulation's P5 to P95 of an output, in the card's short figures
export function rangeOf(answer, path, short) {
  const o = answer && answer.monte_carlo_results && answer.monte_carlo_results.outputs[path];
  const p = o && o.percentiles;
  return p && p.p5 != null && p.p95 != null ? `P5 ${short(p.p5, path)} to P95 ${short(p.p95, path)}` : "";
}

// A row tapped: its card in view, and marked as a changed card is
export function goToCard(root, path) {
  const card = [...root.querySelectorAll("[data-card]")].find((c) => c.dataset.card === path);
  if (!card) return;
  // A result of an included file is folded under its file's line
  const fold = card.closest("details");
  if (fold) fold.open = true;
  card.scrollIntoView({ block: "center" });
  card.classList.remove("pulse");
  void card.offsetWidth;
  card.classList.add("pulse");
}
