// The answer card: the results a model is about, above its groups, so that
// a person who opened a question sees the answer before the inputs. Which
// results those are is Forge's to say (`model` answers the outputs the
// simulation asks about and the scalar `decision:` chooses by); a model with
// neither is about its main file's last group of results that is not its
// checks (a group named check or checks, as the mortgage's three zeros that
// hold its schedule to the closed forms). Each row taps
// through to its card, and every number is the one on that card.

import { esc } from "./text.js";
import { distributionOf } from "./uncertain.js";
import { split } from "./state.js";

// A calculated scalar of the model, not an uncertain input
const calculated = (s) => s.formula != null && !distributionOf(s.formula);

// The rows of the answer, in order, each a scalar's path and the name the
// simulation keys its range by: the scalar the decision chooses by, then
// each scalar the simulation asks about, once, all as Forge names them; else
// the last group of the main file that has a result and is not its checks,
// its results in the file's order; a model with nothing but checks is about
// them
const CHECKS = new Set(["check", "checks"]);
export function answerRows(structure) {
  const rows = [];
  if (structure.objective) rows.push({ path: structure.objective, name: structure.objective });
  for (const o of structure.outputs || []) if (!rows.some((r) => r.path === o.path)) rows.push(o);
  if (rows.length) return rows;
  const all = structure.scalars.filter(calculated);
  const answers = all.filter((s) => !CHECKS.has(split(s.path).group));
  const main = answers.length ? answers : all;
  const last = main.length ? split(main[main.length - 1].path).group : undefined;
  return main.filter((s) => split(s.path).group === last).map((s) => ({ path: s.path, name: s.path }));
}

export function answerCard(rows) {
  if (!rows.length) return "";
  return `<div class="eyebrow" id="answer"><h2>the answer</h2><span class="tag">tap one for its card</span></div>
    <div class="card stack answer-card">${rows.map(({ path, name }) => `<button type="button" class="row answer-row" data-answer-of="${esc(path)}" data-answer-name="${esc(name)}"><span class="ans-name mono">${esc(path)}</span><span class="ans-val" data-ans-val></span><span class="ans-range note" data-ans-range></span></button>`).join("")}</div>`;
}

// Fill in each row: `value(path)` is Forge's number, `text(path)` the card's
// text for it, and `range(name)` the simulation's range of the name its
// results are keyed by, or ""
export function drawAnswer(root, { value, text, range }) {
  for (const row of root.querySelectorAll("[data-answer-of]")) {
    const path = row.dataset.answerOf, v = value(path);
    // The number Forge answered, in full, for the screen test
    row.dataset.value = v === undefined || v === null ? "" : String(v);
    const el = row.querySelector("[data-ans-val]");
    el.textContent = text(path);
    el.classList.toggle("neg", typeof v === "number" && v < 0);
    const r = range(row.dataset.answerName);
    row.querySelector("[data-ans-range]").textContent = r;
    row.querySelector("[data-ans-range]").hidden = !r;
  }
}

// The simulation's P5 to P95 of an output, in the card's short figures
export function rangeOf(answer, path, short) {
  const o = answer && answer.monte_carlo_results && answer.monte_carlo_results.outputs[path];
  const p = o && o.percentiles;
  return p && p.p5 != null && p.p95 != null && p.p5 !== p.p95 ? `P5 ${short(p.p5, path)} to P95 ${short(p.p95, path)}` : "";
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
