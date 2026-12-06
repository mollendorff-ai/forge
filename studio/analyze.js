// The Analyze view: Forge's surprises, goal seek and break-even, the
// scenarios weighed, the tornado, the simulation and budget against actual,
// each the answer of Forge's own tool.

import { call } from "./forge.js";
import { esc } from "./text.js";
import { readNumber } from "./format.js";
import { insightsCard, listenInsights } from "./insights.js";
import { driversHtml } from "./drivers.js";
import { decisionHtml } from "./decision.js";
import { scenarioWhy } from "./uncertain.js";
import { chanceForm } from "./chance.js";
import { $, S, split, fileOfNs, inputs, results, valueOf, fmtAt, shortAt, request, fail, busy } from "./state.js";

// ---------- Analyze view ----------
const opt = (path, sel) => `<option value="${esc(path)}" ${path === sel ? "selected" : ""}>${esc(path)}</option>`;
export function defaults() {
  const A = S.analyze, outs = results().map((s) => s.path), ins = inputs().map((s) => s.path);
  if (!outs.includes(A.out)) A.out = outs.find((p) => /profit|total|value|net/.test(p)) || outs[0];
  if (!ins.includes(A.vary)) A.vary = ins[0];
  const others = Object.keys(S.files).filter((f) => f !== S.main && !S.structure.includes.some((i) => i.file === f));
  if (!others.includes(A.actual)) A.actual = others.find((f) => /actual/i.test(f)) || others[0];
  A.others = others;
  return A;
}
export function renderAnalyze() {
  const v = $("#view-analyze");
  if (!S.structure) { v.innerHTML = `<div class="msg bad">${esc(S.error || "No model")}</div>`; return; }
  const A = defaults(), outs = results(), ins = inputs();
  v.innerHTML = `<div class="jump"><a href="#an-ins">Surprises</a><a href="#an-seek">Goal seek</a><a href="#an-scn">Scenarios</a><a href="#an-tor">Tornado</a><a href="#an-sim">Simulate</a><a href="#an-var">Budget against actual</a></div>${insightsCard({ main: S.main, generation: S.generation })}
  <div class="eyebrow" id="an-seek"><h2>goal seek</h2><span class="tag">forge goal-seek · break-even</span><span data-help-slot="goal-seek"></span></div>
  <div class="card row form">
    ${outs.length && ins.length ? `<div><label class="lab" for="sk-out">Result</label><select class="sel" id="sk-out">${outs.map((s) => opt(s.path, A.out)).join("")}</select></div>
    <div class="grid2"><div><label class="lab" for="sk-target">Target</label><input class="txt" id="sk-target" inputmode="decimal" value="${esc(A.target ?? "")}" placeholder="0 for break-even"></div>
    <div><label class="lab">Now</label><div class="now" id="sk-now"></div></div></div>
    <div><label class="lab" for="sk-vary">By changing</label><select class="sel" id="sk-vary">${ins.map((s) => opt(s.path, A.vary)).join("")}</select></div>
    <div class="btns"><button class="btn primary" type="button" id="sk-run">Find the value</button><button class="btn" type="button" id="be-run">Break-even</button></div>
    <div id="sk-result"></div>` : `<p class="note">Goal seek needs an input and a result in the model's scalars.</p>`}
  </div>
  <div class="eyebrow" id="an-scn"><h2>scenarios</h2><span class="tag">forge scenarios</span><span data-help-slot="scenarios"></span></div>
  <div class="card row" id="scn-box">${S.scenarios ? "" : S.scenarioError ? scenarioWhy(S.scenarioError) : `<p class="note">This model has no scenarios section.</p>`}</div>
  <div class="eyebrow" id="an-tor"><h2>tornado</h2><span class="tag">forge tornado</span><span data-help-slot="tornado"></span></div>
  <div class="card row"><div class="btns"><button class="btn" type="button" id="tor-run">Rank the inputs</button></div><div id="tor-box"></div></div>
  <div class="eyebrow" id="an-sim"><h2>simulate</h2><span class="tag">forge simulate · Latin hypercube</span><span data-help-slot="simulate"></span></div>
  <div class="card row form">
    <div class="grid2"><div><label class="lab" for="sim-n">Runs</label><select class="sel" id="sim-n">${[1000, 5000, 10000].map((n) => `<option ${n === (A.runs || 5000) ? "selected" : ""}>${n}</option>`).join("")}</select></div>
    <div><label class="lab" for="sim-seed">Seed</label><input class="txt" id="sim-seed" inputmode="numeric" value="${A.seed ?? 7}"></div></div>
    <div class="btns"><button class="btn primary" type="button" id="sim-run">Run the simulation</button></div><div id="sim-box"></div>
  </div>
  <div class="eyebrow" id="an-var"><h2>budget against actual</h2><span class="tag">forge variance</span><span data-help-slot="variance"></span></div>
  <div class="card row form">${A.others.length ? `<div class="grid2"><div><label class="lab" for="var-file">Actual</label><select class="sel" id="var-file">${A.others.map((f) => `<option ${f === A.actual ? "selected" : ""}>${esc(f)}</option>`).join("")}</select></div>
    <div><label class="lab" for="var-th">Alert above (%)</label><input class="txt" id="var-th" inputmode="decimal" value="${A.threshold ?? 10}"></div></div>
    <div class="btns"><button class="btn primary" type="button" id="var-run">Compare with ${esc(S.main)}</button></div><div id="var-box"></div>`
    : `<p class="note">Add a second model with the same names (the actuals) on the Files tab to compare it with this one.</p>`}</div>`;
  updateSeekNow();
  drawScenarios();
}
function updateSeekNow() {
  const el = $("#sk-now");
  if (el) el.textContent = fmtAt(valueOf(S.analyze.out), S.analyze.out);
}
function drawScenarios() {
  const box = $("#scn-box");
  if (!box || !S.scenarios) return;
  const out = S.analyze.out;
  const rows = S.scenarios.scenarios.map((s) => `<tr><th scope="row">${esc(s.name)}</th><td>${s.probability != null ? Math.round(s.probability * 100) + "%" : "—"}</td><td class="${s.outputs[out] < 0 ? "neg" : ""}">${esc(fmtAt(s.outputs[out], out))}</td></tr>`).join("");
  const ev = S.scenarios.expected_values ? S.scenarios.expected_values[out] : undefined;
  box.innerHTML = `<div class="scroll-x"><table class="report"><thead><tr><th scope="col">scenario</th><th scope="col">chance</th><th scope="col">${esc(out)}</th></tr></thead><tbody>${rows}</tbody>
    ${ev !== undefined ? `<tfoot><tr><th scope="row">expected</th><td></td><td>${esc(fmtAt(ev, out))}</td></tr></tfoot>` : ""}</table></div>
    <p class="note">The result chosen under goal seek, in each scenario, and weighted by the chances.</p>
    ${S.scenarios.unweighted && S.scenarios.unweighted.length ? `<p class="note" id="scn-unweighted">Not weighted, with no probability: ${esc(S.scenarios.unweighted.join(", "))}. They are choices to compare, not chances: tap one on the Model tab to apply it.</p>` : ""}`;
}

async function runSeek(breakEven) {
  const A = S.analyze, box = $("#sk-result");
  const target = breakEven ? 0 : readNumber($("#sk-target").value);
  if (target === null) { box.innerHTML = `<div class="msg bad">Type the value the result should reach.</div>`; return; }
  A.target = target;
  busy(box, "Forge is searching…");
  try {
    const r = breakEven ? await call("break_even", request({ output: A.out, vary: A.vary, plan: true }))
      : await call("goal_seek", request({ target: A.out, value: target, vary: A.vary, plan: true }));
    A.solution = r.solution;
    box.innerHTML = `<div class="answer"><div class="note">${esc(r.vary)}</div><div class="res-val" data-value="${r.solution}">${esc(fmtAt(Number(r.solution.toFixed(6)), r.vary))}</div>
      <div class="note">gives ${esc(r.target)} = ${esc(fmtAt(r.achieved, r.target))}, against ${esc(fmtAt(valueOf(r.vary), r.vary))} now. ${r.converged ? `Found in ${r.iterations} calculations.` : "Forge did not converge."}</div></div>
      <div class="btns"><button class="btn" type="button" id="sk-use">Use this value</button></div>`;
  } catch (e) { fail(box, e); }
}
function drawTornado(t) {
  const box = $("#tor-box"), out = t.output;
  const lo = Math.min(...t.bars.map((b) => Math.min(b.output_at_low, b.output_at_high)), t.base_value);
  const hi = Math.max(...t.bars.map((b) => Math.max(b.output_at_low, b.output_at_high)), t.base_value);
  const pos = (v) => ((v - lo) / (hi - lo || 1)) * 100;
  box.innerHTML = `<p class="note" style="margin:10px 0">How far ${esc(t.output)} moves when each input goes from its low to its high value, one at a time. The line is the plan, ${esc(fmtAt(t.base_value, out))}. Copper means the result drops.</p><div class="tor">` +
    t.bars.map((b) => {
      const a = Math.min(b.output_at_low, b.output_at_high), z = Math.max(b.output_at_low, b.output_at_high);
      const down = b.output_at_high < b.output_at_low;
      return `<div class="tor-row"><div class="tor-name"><span>${esc(b.input_name)}</span><span>swing ${esc(shortAt(b.abs_swing, out))}</span></div>
        <div class="tor-track"><div class="tor-bar" style="left:${pos(a)}%;width:${Math.max(0.5, pos(z) - pos(a))}%;background:${down ? "var(--ember)" : "var(--accent)"}"></div><div class="tor-axis" style="left:${pos(t.base_value)}%"></div></div>
        <div class="tor-ends"><span>${esc(fmtAt(b.input_low, b.input_name))} → ${esc(shortAt(b.output_at_low, out))}</span><span>${esc(fmtAt(b.input_high, b.input_name))} → ${esc(shortAt(b.output_at_high, out))}</span></div></div>`;
    }).join("") + "</div>";
}
function drawSim() {
  const A = S.analyze, box = $("#sim-box"), r = A.sim;
  if (!r) return;
  const outs = r.output_order || Object.keys(r.outputs); // the model's order, not the keys sorted as text
  if (!outs.includes(A.simOut)) A.simOut = outs.find((o) => !/\(row \d+\)/.test(o)) || outs[0];
  const o = r.outputs[A.simOut], out = A.simOut;
  const th = Object.entries(o.thresholds || {});
  const p = o.percentiles;
  box.innerHTML = `<div style="margin-top:10px"><label class="lab" for="sim-out">Output</label><select class="sel" id="sim-out">${outs.map((x) => opt(x, A.simOut)).join("")}</select></div>
    <div class="stats" style="margin-top:10px">${[["mean", o.mean], ["P5", p.p5], ["P50", p.p50], ["P95", p.p95]].map(([k, v]) => `<div class="stat"><b>${k}</b><span>${esc(shortAt(v, out))}</span></div>`).join("")}</div>
    ${th.map(([k, v]) => `<p class="note" style="margin-top:8px">Chance that ${esc(A.simOut)} ${esc(k)}: <b>${(v * 100).toFixed(1)}%</b></p>`).join("")}
    ${/\(row \d+\)$/.test(A.simOut) ? "" : chanceForm(A.simOut, "analyze")}
    ${driversHtml(o.drivers)}${decisionHtml(r.decision)}
    <p class="note" style="margin-top:8px">${r.iterations.toLocaleString("en-US")} runs, seed ${esc(A.seed)}. The same seed gives the same numbers as <span class="mono">forge simulate</span>.</p>`;
}
function drawVariance(r) {
  const box = $("#var-box");
  box.innerHTML = `<div class="stats var-sum" style="margin:10px 0">${[["alerts", r.alert_count], ["favorable", r.favorable_count], ["unfavorable", r.unfavorable_count], ["on target", r.on_target_count]].map(([k, v]) => `<div class="stat"><b>${k}</b><span>${v}</span></div>`).join("")}</div>
    <div class="stack">${r.results.map((x) => {
      const pill = x.is_favorable === true ? '<span class="pill good">favorable</span>' : x.is_favorable === false ? '<span class="pill bad">unfavorable</span>' : '<span class="pill none">no direction</span>';
      return `<div class="var ${x.exceeds_threshold ? "" : "dim"}" style="padding:8px 0;border-top:1px solid var(--line)"><div class="var-top"><span class="var-name">${esc(x.name)}</span>${pill}</div>
        <div class="var-nums"><span>${esc(fmtAt(x.budget, x.name))} → ${esc(fmtAt(x.actual, x.name))}</span><span>${x.variance_pct == null ? "" : x.pct_meaningful === false ? "n/m" : (x.variance_pct > 0 ? "+" : "") + x.variance_pct.toFixed(1) + "%"}</span></div></div>`;
    }).join("")}</div>`;
}
// The view's fields and buttons; `page.setInput` writes a goal seek's value (app.js)
export function listenAnalyze(page) {
  const va = $("#view-analyze"); listenInsights(va, () => call("insights", request()), () => ({ main: S.main, generation: S.generation }));
  va.addEventListener("change", (e) => {
    const A = S.analyze;
    if (e.target.id === "sk-out") { A.out = e.target.value; updateSeekNow(); drawScenarios(); }
    if (e.target.id === "sk-vary") A.vary = e.target.value;
    if (e.target.id === "sim-out") { A.simOut = e.target.value; drawSim(); }
    if (e.target.id === "var-file") A.actual = e.target.value;
  });
  va.addEventListener("click", async (e) => {
    const A = S.analyze, id = e.target.id;
    if (id === "sk-run" || id === "be-run") return runSeek(id === "be-run");
    if (id === "sk-use") {
      page.setInput(A.vary, Number(A.solution.toFixed(6)));
      $("#sk-result").insertAdjacentHTML("beforeend", `<p class="note">Written to ${esc(fileOfNs(split(A.vary).ns))}.</p>`);
      return;
    }
    if (id === "tor-run") {
      const box = $("#tor-box");
      busy(box, "Forge is moving each input…");
      try { drawTornado(await call("tornado", request({ plan: true }))); } catch (err) { fail(box, err); }
    }
    if (id === "sim-run") {
      const box = $("#sim-box");
      A.runs = Number($("#sim-n").value);
      A.seed = readNumber($("#sim-seed").value) ?? 7;
      busy(box, `Forge is running ${A.runs.toLocaleString("en-US")} simulations…`);
      try {
        const r = await call("simulate", request({ iterations: A.runs, seed: A.seed, scenario: S.scenario }));
        A.sim = r.monte_carlo_results; drawSim();
      } catch (err) { fail(box, err); }
    }
    if (id === "var-run") {
      const box = $("#var-box");
      A.threshold = readNumber($("#var-th").value) ?? 10;
      busy(box, "Forge is comparing…");
      try { drawVariance(await call("variance", { files: S.files, budget: S.main, actual: A.actual, threshold: A.threshold })); } catch (err) { fail(box, err); }
    }
  });
}
