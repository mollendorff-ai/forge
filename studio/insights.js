// The insights card on Analyze (ADR-082): what Forge finds surprising in the
// open model, each finding with the command that shows it. It is drawn from
// forge insights's answer (the `insights` tool) and adds nothing of its own:
// each finding's sentence and command are the answer's, and every count is
// shown with the place in the answer it comes from, for the screen test
// (tests/insights.mjs). It runs when asked, as the tornado does: it moves
// every input across its range and runs the model's own simulation.

import { esc } from "./text.js";

// Each check's heading, as forge insights prints it
export const CHECKS = {
  near_break_even: "Near break-even",
  near_turning_point: "Near a turning point",
  mean_is_not_plan: "The mean is not the plan",
  borrowed_sign: "A driver's sign is borrowed",
  game_equilibrium: "A game's equilibrium",
};

// A count of the answer's `checked`, with where it comes from
const count = (r, k, one, many) => `<span class="num" data-num="/checked/${k}" data-value="${esc(String(r.checked[k]))}">${esc(r.checked[k].toLocaleString("en-US"))}</span> ${r.checked[k] === 1 ? one : many}`;

// The last answer (or error), with the model it was asked for (its main file
// and generation), and whether a run is still going: Analyze is drawn again on
// every change, and the answer is kept
const held = { answer: null, error: null, model: null, pending: false };
const boxHtml = (model) => {
  if (held.pending) return `<p class="note">Forge is moving each input and running the model…</p>`;
  if (!held.model || held.model.main !== model.main) return "";
  const stale = held.model.generation === model.generation ? "" : `<p class="note" data-stale>The model has changed since: look again for its surprises now.</p>`;
  return stale + (held.error ? `<div class="msg bad">${esc(held.error)}</div>` : insightsHtml(held.answer));
};

// The card, with the last answer for this model when there is one; `model`:
// the open model's main file and generation
export const insightsCard = (model) => `<div class="eyebrow" id="an-ins"><h2>what is surprising</h2><span class="tag">forge insights</span><span data-help-slot="insights"></span></div>
  <div class="card row"><p class="note">Forge moves each input across its range, looks for a break-even near the plan, a turning point, a mean far from the plan, a borrowed sign and a game's equilibrium worth a second look, and says only what passes its thresholds, each with the command that shows it.</p>
  <div class="btns"><button class="btn primary" type="button" id="ins-run"${held.pending ? " disabled" : ""}>Look for surprises</button></div><div id="ins-box">${boxHtml(model)}</div></div>`;

// The answer, drawn: each finding in Forge's order, what was checked, and what was not
export function insightsHtml(r) {
  const findings = r.findings.length
    ? r.findings.map((f, i) => `<div class="finding" data-finding="${i}" data-check="${esc(f.check)}" style="padding:8px 0;border-top:1px solid var(--line)">
      <p class="sub">${esc(CHECKS[f.check] || f.check)}</p><p data-says>${esc(f.says)}</p><pre class="code" data-command>${esc(f.command)}</pre></div>`).join("")
    : `<p class="note" data-no-finding>No finding: nothing in this model passes a threshold.</p>`;
  const not = r.not_checked.length
    ? `<p class="sub" style="margin-top:12px">not checked</p><ul class="terms">${r.not_checked.map((n) => `<li data-not-checked="${esc(n.name)}"><span class="mono">${esc(n.name)}</span> ${esc(n.why)}</li>`).join("")}</ul>`
    : "";
  return findings + `<p class="note" data-checked>Checked ${count(r, "inputs", "input", "inputs")} and ${count(r, "outputs", "output", "outputs")}: ${count(r, "calculations", "calculation", "calculations")} and ${count(r, "runs", "simulated run", "simulated runs")}.</p>` + not;
}

// The button: `ask` runs the tool on the open model, `model` gives the open
// model's main file and generation. One run at a time; its answer is drawn
// where the card is when it comes, since the view may have been drawn again
export function listenInsights(view, ask, model) {
  const draw = () => {
    const box = view.querySelector("#ins-box"), button = view.querySelector("#ins-run");
    if (box) box.innerHTML = boxHtml(model());
    if (button) button.disabled = held.pending;
  };
  view.addEventListener("click", async (e) => {
    if (e.target.id !== "ins-run" || held.pending) return;
    const asked = model();
    held.pending = true; draw();
    try { Object.assign(held, { answer: await ask(), error: null }); } catch (err) { Object.assign(held, { answer: null, error: err.message }); }
    Object.assign(held, { model: asked, pending: false });
    draw();
  });
}
