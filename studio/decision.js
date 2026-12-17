// The decision on Analyze's simulate card (ADR-083): the options with their
// means and shares, the best choice, what knowing every uncertain input
// first is worth (EVPI) and what knowing each alone is worth, largest first.
// It draws what forge simulate answers under monte_carlo_results.decision;
// a model with no decision: has none.

import { esc } from "./text.js";

// Fewer runs than this lean the values low (ADR-083, decision 7)
export const FIRM_RUNS = 5000;

const plain = (x) => x.toLocaleString("en-US", { maximumFractionDigits: 2 });

// A value as forge simulate prints it: "about", to three significant digits
// (1,500.4 is about 1,500), with as many decimals as they need, so that a
// bound of 3e-11 does not read as 0
export const about = (x) => (x === 0 || !Number.isFinite(x) ? String(x) : `about ${Number(x.toPrecision(3)).toLocaleString("en-US", { maximumFractionDigits: 20 })}`);

// An input's value as forge simulate prints it: "about" its value, or, when
// the runs cannot tell it from 0 (its JSON's under), the most it may be
// worth (ADR-083's addendum of 2026-12-17), since a 0 reads as "not worth
// finding out"
export const worth = (i, runs) => (i.under == null ? about(i.value) : `under ${about(i.under)}, which ${runs.toLocaleString("en-US")} runs cannot tell from 0`);

// The card's section, or nothing when the answer has no decision
export function decisionHtml(d) {
  if (!d) return "";
  const goal = d.goal === "minimize" ? "lowest" : "highest";
  const run = d.runner_up;
  const rows = d.options.map((o) => `<div class="var-nums" data-option="${esc(o.name)}" data-mean="${o.mean}" data-share="${o.best_share}"><span class="mono">${esc(o.name)}</span><span>${plain(o.mean)}</span><span class="note">best in ${(o.best_share * 100).toFixed(1)}% of runs</span></div>`).join("");
  const inputs = d.inputs.values.map((i) => `<div class="var-nums" data-decision-input="${esc(i.input)}" data-value="${i.value}"><span class="mono">${esc(i.input)}</span><span>${worth(i, d.runs)}</span></div>`).join("");
  const unread = d.inputs.not_read.length ? `<p class="note" data-not-read="${esc(d.inputs.not_read.join(","))}">Not read by ${esc(d.objective)}, worth 0: ${esc(d.inputs.not_read.join(", "))}.</p>` : "";
  const columns = d.inputs.not_checked.length ? `<p class="note" data-not-checked="${esc(d.inputs.not_checked.join(","))}">Columns not valued (each is many inputs): ${esc(d.inputs.not_checked.join(", "))}.</p>` : "";
  const lean = d.runs < FIRM_RUNS ? `<p class="note" data-lean-low>With fewer than ${FIRM_RUNS.toLocaleString("en-US")} runs the values lean low; more runs would firm them up.</p>` : "";
  return `<p class="sub" style="margin-top:12px" data-decision-goal="${esc(d.goal)}">decision: the ${goal} ${esc(d.objective)}</p>${rows}
    <p class="note" style="margin-top:8px" data-best="${esc(d.best)}" data-told-apart="${run.told_apart}">Best: <b>${esc(d.best)}</b>, ahead of ${esc(run.name)} by ${about(run.difference)}; ${run.told_apart ? "the simulation tells the two apart" : "the simulation cannot tell the two apart, and more runs would"}.</p>
    <p class="note" data-evpi="${d.evpi.value}">Knowing every uncertain input before choosing is worth <b>${about(d.evpi.value)}</b> (EVPI); a study that costs more is not worth buying.</p>
    ${inputs ? `<p class="sub" style="margin-top:12px">what knowing one input first is worth</p>${inputs}` : ""}${unread}${columns}${lean}`;
}
