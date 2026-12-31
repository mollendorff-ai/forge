// The analyses that are models of their own (ADR-077): a decision tree, a
// real option, a bootstrap and a Bayesian network. Each runs its tool when
// the model opens and is drawn from the tool's answer; the page adds no
// number of its own. Every number shown carries the JSON pointer of the
// answer it comes from, and the value in full, for the screen test
// (tests/analyses.mjs).

import { esc } from "./text.js";
import { fmt } from "./format.js";
import { scenarioLine } from "./bayesscenario.js";

// The analysis sections of a file (Forge's `model` answers them) that are
// drawn here, each with its tool and what it answers
export const ANALYSES = {
  decision_tree: { tool: "decision_tree", title: "decision tree", about: "Choices and chances in turn. Forge works back from the ends: the best choice at each step, and what it is worth on average." },
  real_options: { tool: "real_options", title: "real options", about: "What the right, not the duty, to wait, expand, abandon, switch or go in stages adds to a project, beside deciding now." },
  bootstrap: { tool: "bootstrap", title: "bootstrap", about: "How sure an estimate from the data alone can be: Forge draws from the data again and again, and reads the spread." },
  bayesian_network: { tool: "bayesian", title: "bayesian network", about: "Chances that depend on one another. Tap what you have seen, and Forge gives the chances of everything else." },
};

// A number of the answer at `pointer`, as shown and in full
const num = (answer, pointer, shown = fmt) => {
  const v = pointer.split("/").slice(1).reduce((o, k) => (o == null ? o : o[k.replace(/~1/g, "/").replace(/~0/g, "~")]), answer);
  return `<span class="num" data-num="${esc(pointer)}" data-value="${esc(String(v))}">${esc(shown(v))}</span>`;
};
const key = (k) => String(k).replace(/~/g, "~0").replace(/\//g, "~1");
const pct = (v) => `${(v * 100).toFixed(1)}%`;

function decisionTree(r) {
  const root = r.node_results.root;
  const branches = Object.keys(root.branch_values);
  return `<p class="lead-num"><b>${esc(root.optimal_choice)}</b>, worth ${num(r, "/root_expected_value")} on average</p>
    <table class="report"><thead><tr><th scope="col">${esc(root.name)}</th><th scope="col">expected value</th></tr></thead><tbody>${branches.map((b) =>
      `<tr${b === root.optimal_choice ? ' class="best"' : ""}><th scope="row">${esc(b)}${b === root.optimal_choice ? ' <span class="pill live">best</span>' : ""}</th><td>${num(r, `/node_results/root/branch_values/${key(b)}`)}</td></tr>`).join("")}</tbody></table>
    <p class="sub">the best plan</p><ol class="path">${r.optimal_path.map((step) => `<li>${esc(step.trim())}</li>`).join("")}</ol>
    <p class="sub">what can happen on it</p><table class="report"><tbody>${r.risk_profile.outcomes.map((o, i) =>
      `<tr><th scope="row">${esc(o.path.slice(1).map((p) => p.split(".")[1]).join(", "))}</th><td>${num(r, `/risk_profile/outcomes/${i}/probability`, pct)}</td><td>${num(r, `/risk_profile/outcomes/${i}/value`)}</td></tr>`).join("")}</tbody></table>
    <p class="note">From ${num(r, "/risk_profile/worst_case")} to ${num(r, "/risk_profile/best_case")}; more than 0 with a chance of ${num(r, "/risk_profile/probability_positive", pct)}.</p>${treeVary(r)}`;
}

// Where each choice changes as one chance goes from 0 to 1 (ADR-084): a chip
// for each branch of each chance node; the one tapped is asked of the tool as
// `vary`, and its answer's switches are drawn, to two decimals
const pct2 = (v) => `${(v * 100).toFixed(2)}%`;
// One switch: where the choice changes, a tie region (the choices worth the
// same, up to `tied_to`) when it has one, and what each choice is worth a step
// either side (ADR-084's addendum of 2026-12-08)
function switchRow(r, s, at) {
  const choices = (names) => names.map((c) => `<b>${esc(c)}</b>`).join(" or ");
  const tied = !s.tied || !s.tied.length ? `<b>${esc(s.above)}</b> above`
    : s.tied_to == null ? `${choices(s.tied)} (worth the same) above`
      : `${choices(s.tied)} (worth the same) up to ${num(r, `${at}/tied_to`, pct2)}, <b>${esc(s.above)}</b> above`;
  const side = (k) => `at ${num(r, `${at}/${k}/probability`, pct2)}: ${esc(s.below)} ${num(r, `${at}/${k}/below`)}, ${esc(s.above)} ${num(r, `${at}/${k}/above`)}`;
  return `<b>${esc(s.below)}</b> up to ${num(r, `${at}/at`, pct2)}, ${tied}<br><small class="note" data-switch-sides>worth ${side("before")}; ${side("after")}</small>`;
}

function treeVary(r) {
  const chances = Object.entries(r.node_results).filter(([, n]) => n.node_type === "chance")
    .flatMap(([id, n]) => Object.keys(n.branch_values).map((b) => [`${id}.${b}`, `${n.name}: ${b}`]));
  if (!chances.length) return "";
  const asked = r.vary ? r.vary.varied : r.vary_asked;
  const name = (id) => (r.node_results[id] ? r.node_results[id].name : id);
  const chance = esc((chances.find(([at]) => at === asked) || [asked, asked])[1]);
  const switches = !r.vary ? "" : !r.vary.switches.length
    ? `<p class="note" data-vary-none>No choice changes, whatever the chance of ${chance} (now ${num(r, "/vary/probability", pct)}).</p>`
    : `<p class="note">${chance} is now ${num(r, "/vary/probability", pct)}; as it goes from 0 to 1:</p><table class="report"><tbody>${r.vary.switches.map((s, i) =>
      `<tr data-switch="${esc(s.decision)}"><th scope="row">${esc(name(s.decision))}</th><td>${switchRow(r, s, `/vary/switches/${i}`)}</td></tr>`).join("")}</tbody></table>`;
  return `<p class="sub">where the choice changes</p><p class="note">Tap a chance: Forge moves it from 0 to 1 and finds where each choice changes.</p>
    <div class="chips">${chances.map(([at, label]) => `<button type="button" class="chip" data-vary="${esc(at)}" aria-pressed="${at === asked}">${esc(label)}</button>`).join("")}</div>
    ${r.vary_error ? `<div class="msg bad">${esc(r.vary_error)}</div>` : switches}`;
}

// The tree's answer, with `vary` when a chance is tapped that the tree still
// has (an edit may have renamed it). A chance Forge cannot vary (its node has
// no other branch to give way) keeps the tree and says why, without the
// command line's flag, so the chips stay to tap another
export async function treeAnswer(call, request, vary) {
  const plain = await call("decision_tree", request());
  const [node, ...rest] = (vary || "").split(".");
  if (!vary || !(plain.node_results[node] && rest.join(".") in plain.node_results[node].branch_values)) return plain;
  try { return await call("decision_tree", request({ vary })); } catch (e) { return { ...plain, vary_asked: vary, vary_error: e.message.replace("--vary: ", "") }; }
}

// A tap on a card of an analysis: a state of a network seen, or, tapped
// again, seen no more; a chance of a tree to vary, or, tapped again, not.
// True when the tap was one of these and the analyses must run again
export function analysisTap(target, state) {
  const ev = target.closest("[data-ev]"), vary = target.closest("[data-vary]");
  if (vary) { state.treeVary = state.treeVary === vary.dataset.vary ? null : vary.dataset.vary; return true; }
  if (!ev) return false;
  const node = ev.dataset.ev, seen = state.evidence[node] === ev.dataset.state;
  state.evidence = Object.fromEntries([...Object.entries(state.evidence).filter(([n]) => n !== node), ...(seen ? [] : [[node, ev.dataset.state]])]);
  return true;
}

function realOptions(r) {
  const names = Object.keys(r.options);
  return `<p class="lead-num">${num(r, "/project_value_with_options")} <span class="note">with the best option, against ${num(r, "/traditional_npv")} deciding now</span></p>
    <div class="options">${names.map((n) =>
      `<div class="option${n === r.best_option ? " best" : ""}"><div class="option-top"><b>${esc(n)}</b><span class="pill${n === r.best_option ? " live" : ""}">${esc(r.options[n].option_type)}</span></div>
        <div class="note">adds ${num(r, `/options/${key(n)}/value_added`)}; exercise when ${esc(r.options[n].optimal_trigger.replace(/^value /, "the value is "))}</div></div>`).join("")}</div>
    <p class="note">${esc(r.recommendation)}</p>`;
}

function bootstrap(r) {
  return `<p class="lead-num">${num(r, "/original_estimate")} <span class="note">from the data, and from ${num(r, "/iterations", (v) => v.toLocaleString("en-US"))} draws:</span></p>
    <table class="report"><thead><tr><th scope="col">sure to</th><th scope="col">from</th><th scope="col">to</th></tr></thead><tbody>${r.confidence_intervals.map((c, i) =>
      `<tr><th scope="row">${num(r, `/confidence_intervals/${i}/level`, (v) => `${Math.round(v * 100)}%`)}</th><td>${num(r, `/confidence_intervals/${i}/lower`)}</td><td>${num(r, `/confidence_intervals/${i}/upper`)}</td></tr>`).join("")}</tbody></table>
    <p class="note">Standard error ${num(r, "/bootstrap_std_error")}, bias ${num(r, "/bias")} (${esc(r.method)} method).</p>`;
}

// `evidence`: what the person has seen, {node: state}; a node seen is shown
// with its state pressed and no chances
function bayesian(r, nodes, evidence, scenario) {
  return scenarioLine(scenario) + `<p class="note">${Object.keys(evidence).length ? "Given what you have seen:" : "Nothing seen yet. Tap a state you have seen."}</p>` +
    nodes.map(({ name, states }) => {
      const q = r.queries[name], seen = evidence[name];
      return `<div class="bn-node" data-node="${esc(name)}"><p class="sub">${esc(name)}</p>${states.map((s, i) => {
        const pressed = seen === s;
        return `<div class="bn-state"><button type="button" class="chip" data-ev="${esc(name)}" data-state="${esc(s)}" aria-pressed="${pressed}">${esc(s)}</button>${q ? `<span class="bn-bar"><i style="width:${(q.probabilities[i] * 100).toFixed(2)}%"></i></span>${num(r, `/queries/${key(name)}/probabilities/${i}`, pct)}` : pressed ? '<span class="note">seen</span>' : ""}</div>`;
      }).join("")}</div>`;
    }).join("");
}

// A card's slot, before the answer comes
export const analysisSlot = (section) => `<div class="eyebrow"><h2>${esc(ANALYSES[section].title)}</h2><span class="tag">analysis</span><span data-help-slot="${esc(section)}"></span></div>
  <div class="card row analysis" data-analysis="${esc(section)}"><p class="note">${esc(ANALYSES[section].about)}</p><div data-answer><p class="note">Forge is working it out…</p></div></div>`;

// The answer drawn into its slot; `nodes` and `evidence` for a network
export function drawAnalysis(slot, section, answer, nodes, evidence, scenario = null) {
  const box = slot.querySelector("[data-answer]");
  if (answer.error) { box.innerHTML = `<div class="msg bad">${esc(answer.error)}</div>`; return; }
  box.innerHTML = section === "decision_tree" ? decisionTree(answer)
    : section === "real_options" ? realOptions(answer)
      : section === "bootstrap" ? bootstrap(answer)
        : bayesian(answer, nodes, evidence, scenario);
}
