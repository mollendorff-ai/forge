// How likely a result is to pass a figure (F-STUDIO-THRESHOLD), on Analyze's
// simulation and under a result's range on its card. Forge answers it:
// `edit` asks the simulation that threshold (add_threshold) on the files in
// memory, and `simulate` runs those files, as forge simulate runs the file
// with that threshold. Nothing is kept until Keep it, which writes the same
// change as every change is written.

import { call } from "./forge.js";
import { esc } from "./text.js";
import { readNumber } from "./format.js";
import { S, fmtAt } from "./state.js";
import { editModel } from "./edit.js";

// The last answer of each form, by where it is and its output, and the
// folds left open: kept while the cards are drawn again
const said = new Map(), opened = new Set();
const keyOf = (where, out) => `${where} ${out}`;
const words = { "<": "below", ">": "above" };

// A threshold's text (`< 1500`) as its sign and figure
const parts = (text) => {
  const m = /^\s*(>=|<=|>|<|=)\s*(.+)$/.exec(text);
  return m ? [m[1], Number(m[2])] : null;
};

function saysHtml(out, a) {
  if (a.error) return `<div class="msg bad">${esc(a.error)}</div>`;
  return `<p class="note">${esc(out)} ${words[a.sign]} ${esc(fmtAt(a.figure, out))}: <b data-chance="${a.chance}">${(a.chance * 100).toFixed(1)}%</b> of ${a.runs.toLocaleString("en-US")} runs${a.seed != null ? `, seed ${a.seed}` : ""}.</p>` +
    (a.changes ? `<div class="btns"><button type="button" class="edit-btn" data-chance-keep>Keep it in the model</button></div>` : `<p class="note">The model's simulation asks it already.</p>`);
}

// The form for `out`; `where` is "analyze" or "card", whose ranges fold it
export function chanceForm(out, where) {
  const key = keyOf(where, out), last = said.get(key);
  const shown = last && last.generation === S.generation ? last : null;
  const form = `<div class="slide-row"><select class="sel" data-chance-sign aria-label="Below or above">${Object.entries(words).map(([s, w]) => `<option value="${s}"${shown && shown.sign === s ? " selected" : ""}>${w}</option>`).join("")}</select>
    <input class="txt" type="text" data-chance-figure inputmode="decimal" autocomplete="off" aria-label="Figure" placeholder="0" value="${shown ? esc(String(shown.figure)) : ""}">
    <button type="button" class="edit-btn" data-chance-ask>How likely?</button></div>
    <div data-chance-says aria-live="polite">${shown ? saysHtml(out, shown) : ""}</div>`;
  const attrs = `class="chance" data-chance-of="${esc(out)}" data-chance-where="${esc(where)}"`;
  if (where !== "card") return `<div ${attrs}><p class="lab">How likely is ${esc(out)}</p>${form}</div>`;
  return `<details ${attrs}${shown || opened.has(key) ? " open" : ""}><summary>how likely…</summary>${form}</details>`;
}

// Forge's chance for the form's figure: the files with the threshold asked,
// or, when `edit` refuses it (asked already), the files as they are
async function ask(form, settings) {
  const out = form.dataset.chanceOf, where = form.dataset.chanceWhere, box = form.querySelector("[data-chance-says]");
  const sign = form.querySelector("[data-chance-sign]").value, figure = readNumber(form.querySelector("[data-chance-figure]").value);
  if (figure === null) { box.innerHTML = `<div class="msg bad">Type the figure.</div>`; return; }
  box.innerHTML = `<p class="note">Forge is running the simulation…</p>`;
  const generation = S.generation, changes = [{ op: "add_threshold", path: out, value: `${sign} ${figure}` }];
  let a;
  try {
    let files = S.files, keep = changes, refused = null;
    try { files = { ...S.files, ...(await call("edit", { files: S.files, main: S.main, changes })).files }; } catch (e) { keep = null; refused = e.message; }
    const r = (await call("simulate", { files, main: S.main, ...settings(where), decision: false })).monte_carlo_results;
    const hit = Object.entries((r.outputs[out] || {}).thresholds || {}).find(([t]) => {
      const p = parts(t);
      return p && p[0] === sign && p[1] === figure;
    });
    if (!hit) throw new Error(refused || `Forge gives no chance for ${out}.`);
    a = { sign, figure, chance: hit[1], runs: r.iterations, seed: r.seed, changes: keep };
  } catch (e) { a = { sign, figure, error: e.message }; }
  a.generation = generation;
  said.set(keyOf(where, out), a);
  if (generation === S.generation) box.innerHTML = saysHtml(out, a);
}

// The forms' buttons, in both views; `settings(where)` gives the runs, seed
// and scenario a form's simulation uses
export function listenChance(root, settings) {
  root.addEventListener("click", async (e) => {
    const button = e.target.closest && e.target.closest("[data-chance-ask], [data-chance-keep]");
    if (!button) return;
    const form = button.closest("[data-chance-of]");
    if (button.matches("[data-chance-ask]")) { ask(form, settings); return; }
    const a = said.get(keyOf(form.dataset.chanceWhere, form.dataset.chanceOf)), says = form.querySelector("[data-chance-says]");
    // An answer for files that have changed since is asked again, not kept
    if (!a || a.generation !== S.generation) { says.innerHTML = `<div class="msg bad">The model has changed since: ask again.</div>`; return; }
    button.disabled = true;
    const why = await editModel(a.changes);
    if (why) { says.insertAdjacentHTML("beforeend", `<div class="msg bad">${esc(why)}</div>`); button.disabled = false; return; }
    const box = form.isConnected && form.querySelector("[data-chance-says]");
    if (box) box.innerHTML = `<p class="note">Kept: the model's simulation asks it.</p>`;
  });
  root.addEventListener("keydown", (e) => {
    if (e.key !== "Enter" || !e.target.matches("[data-chance-figure]")) return;
    e.preventDefault();
    ask(e.target.closest("[data-chance-of]"), settings);
  });
  root.addEventListener("toggle", (e) => {
    const d = e.target;
    if (!d.matches || !d.matches("details[data-chance-of]")) return;
    const key = keyOf(d.dataset.chanceWhere, d.dataset.chanceOf);
    if (d.open) opened.add(key); else opened.delete(key);
  }, true);
}
