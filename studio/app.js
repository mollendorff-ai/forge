// Forge Studio (ADR-056): the YAML is the model, the cards show it, and every
// number on screen comes from Forge through forge-wasm (studio/forge.js).
// This file holds the page: its views and events; state.js holds the state,
// and the Model view's cards, the edits, the grid and Analyze have modules
// of their own. It reads no YAML and calculates nothing; see
// studio/tests/no-engine.mjs.

import { call, start } from "./forge.js";
import { esc, highlightYaml, useFormulaRules } from "./text.js";
import { spark, readNumber, isPercent } from "./format.js";
import { pathHover } from "./games.js";
import { listenGameEdits } from "./gameedit.js";
import { listenTemplates } from "./templates.js";
import { kindOf, questionsCard, setStrip, drawKinds } from "./sets.js";
import { ANALYSES, analysisSlot, analysisTap, drawAnalysis, treeAnswer } from "./analyses.js";
import { bayesExtra } from "./bayesscenario.js";
import { toolArgs, toolsHtml, answerHtml } from "./tools.js";
import { helpButton, helpBody, suggestionStrip } from "./help.js";
import { isModelLink, listenLinks, linkCard, toBase64, fromBase64 } from "./link.js";
import { bandScheduler, listenDistributions, uncertainCount, uncertainText, uncertainNote, distributionsOf, drawBands } from "./uncertain.js";
import { scopeOf, namesFor, gameResults, suggest, apply, schemaOf, suggestKeys, formulaContext, suggestInFormula } from "./suggest.js";
import { $, $$, S, leaf, allScalars, inputs, valueOf, unitAt, formattedAt, fmtAt, shortAt, request, rowLabels, functionList, loadFunctions, templates, loadTemplates, fail, busy } from "./state.js";
import { groupsOf, scalarCards, addButton, addSlot, tagOf, tableCards, reportCards, pulse, showExpected, gameCards, addGameFold, drawGames } from "./cards.js";
import { useEditing, openFormulaEditor, closeFormulaEditor, saveFormula, writeFormula, editModel, openAddForm, setAddKind, closeAddForm, saveAdd, showName, askDelete, deleteElement, isCard, showUndo, undoDelete, dismissUndo } from "./edit.js";
import { renderGrid, listenGrid } from "./grid.js";
import { defaults, renderAnalyze, listenAnalyze } from "./analyze.js";
import { listenChance } from "./chance.js";
import { answerRows, answerCard, drawAnswer, rangeOf, goToCard } from "./answer.js";
import { refusalHtml } from "./refusal.js";
import { newModelButton, newModelForm, newModelOf, showProblem, MODEL_FILE } from "./newmodel.js";

const STORE = "forge-studio-v3";

// ---------- storage (this browser only) ----------
function save() {
  try { localStorage.setItem(STORE, JSON.stringify({ set: S.set, files: S.files, main: S.main, title: S.title })); } catch (e) { /* private mode */ }
}
// The welcome card shows on a first visit until it is dismissed (ADR-056
// addendum): a flag on this device, nothing sent anywhere
const WELCOME = "forge-studio-welcome-seen";
let welcomeSeen = (() => { try { return localStorage.getItem(WELCOME) === "1"; } catch (e) { return false; } })();
function setWelcome(seen) {
  welcomeSeen = seen;
  try { seen ? localStorage.setItem(WELCOME, "1") : localStorage.removeItem(WELCOME); } catch (e) { /* private mode: this visit only */ }
}
const withNewModel = (card) => card.replace('<button type="button" class="btn primary" id="welcome-done">', () => `${newModelButton} <button type="button" class="btn primary" id="welcome-done">`);
function welcomeCard() {
  if (welcomeSeen) return "";
  const models = modelsOf();
  if (models) return withNewModel(questionsCard(setOf().title, models, S.main, S.kinds));
  return withNewModel(`<section class="welcome card" id="welcome" aria-labelledby="welcome-title">
    <h2 id="welcome-title">Welcome to Forge Studio</h2>
    <p>This is a real financial model, calculated by Forge in your browser. Nothing you type leaves this device.</p>
    <ul>
      <li><b>Change an input.</b> Drag a slider or type a number, and every result below is calculated again.</li>
      <li><b>Open a formula.</b> Tap Edit on a result to see how it is calculated, and change it.</li>
      <li><b>Look around.</b> Grid shows the model as a spreadsheet, YAML shows the file itself, and Files has the other examples and your own files.</li>
    </ul>
    <button type="button" class="btn primary" id="welcome-done">Got it</button>
  </section>`);
}
function restore() {
  try {
    const saved = JSON.parse(localStorage.getItem(STORE) || "null");
    if (saved && saved.files && saved.main in saved.files) { Object.assign(S, saved); return true; }
  } catch (e) { /* nothing saved */ }
  return false;
}
// ---------- a set's models (ADR-077) ----------
const setOf = () => S.sets.find((x) => x.id === S.set);
// The open set's models as [file, short name, question], when it has several
// and they are still among the open files
function modelsOf() {
  const set = setOf();
  return set && set.models ? set.models.filter(([file]) => Object.hasOwn(S.files, file)) : null;
}
// The kind of each of the set's models, from Forge's `model` answer for its
// file; worked out once a set is opened, and drawn when each answer comes
async function loadKinds() {
  const models = modelsOf();
  if (!models) return;
  await Promise.all(models.filter(([file]) => !(file in S.kinds)).map(async ([file]) => {
    try { S.kinds[file] = kindOf(await call("model", { files: S.files, main: file })); } catch (e) { S.kinds[file] = "calculation"; }
  }));
  drawKinds(document, S.kinds);
}
const questionOf = (file) => ((modelsOf() || []).find(([f]) => f === file) || [])[2];
// Open one model of the set, as the strip, a question and Files do
async function openModel(file) {
  const set = setOf();
  S.main = file; S.title = set && file === set.main ? set.title : file;
  forget(); save(); show("model"); window.scrollTo(0, 0);
  await load();
}

// A set opens on its own main model, or on `model` when the set has that file
// (`?example=bagel&model=price_war.yaml`, as Files' Open button does)
function openSet(id, model) {
  const set = S.sets.find((x) => x.id === id) || S.sets[0];
  S.set = set.id; S.files = { ...set.files }; S.main = set.main; S.title = set.title; S.kinds = {};
  if (model && model !== set.main && Object.hasOwn(set.files, model)) { S.main = model; S.title = model; }
  forget();
}
// ---------- a link that carries a model after the # (ADR-080, link.js) ----------
// What a link or ?example= would replace, kept only in this browser
const ownFiles = () => Object.keys(S.files).filter((f) => !setOf() || S.files[f] !== setOf().files[f]);
const links = listenLinks({
  replaced: ownFiles, sheet: openSheet,
  example: (id) => (S.sets.find((x) => x.id === id) || S.sets[0] || { title: id }).title,
  openExample: (id, model) => { openSet(id, model); return shown(); },
  open: (link, now) => {
    Object.assign(S, { set: null, files: link.files, main: link.main, title: link.main, kinds: {} });
    forget();
    return now ? shown() : save();
  },
  model: () => ({ files: S.files, order: modelFiles() }),
});
async function shown() { save(); show("model"); window.scrollTo(0, 0); await load(); }
function forget() {
  S.scenario = null; S.open = new Set(); S.prev = {}; S.yamlFile = S.main; S.analyze = {}; S.tools = {}; S.answers = {}; S.bnNodes = null; S.evidence = {}; S.treeVary = null;
}

// ---------- Forge ----------
async function load() {
  const generation = ++S.generation;
  document.body.dataset.state = "loading";
  S.error = null; S.structure = null; S.calc = null; S.scenarios = null; S.scenarioError = null; S.report = null; S.games = null; S.band = null;
  try {
    const structure = await call("model", request());
    if (generation !== S.generation) return;
    S.structure = structure;
    // Why forge scenarios could not weigh them (none has a probability, or they do not sum to 1), shown on Analyze; an uncertain model at plan (ADR-076)
    if (structure.scenarios.length) S.scenarios = await call("scenarios", request({ plan: true })).catch((e) => { S.scenarioError = e.message; return null; });
    S.report = await call("report", request()).catch(() => null);
    await loadFunctions(); // a distribution's card names its parameters as Forge's list does
    if (S.scenario && !structure.scenarios.includes(S.scenario)) S.scenario = null;
  } catch (e) {
    if (generation !== S.generation) return;
    S.error = e.message;
  }
  if (generation !== S.generation) return;
  renderAll();
  await recalc();
  await loadKinds();
}

async function recalc() {
  if (!S.structure) { finish(); return; }
  const generation = ++S.generation;
  try {
    // An uncertain model at its plan figures; any other as it is (ADR-076)
    const calc = await call("calculate", request({ scenario: S.scenario, plan: true }));
    // The games' results, worked out again with the inputs (ADR-068)
    const games = S.structure.games && S.structure.games.length
      ? await call("game", request({ scenario: S.scenario, plan: true })).catch((e) => ({ error: e.message })) : null;
    const answers = await runAnalyses();
    if (generation !== S.generation) return;
    S.calc = calc; S.games = games; S.answers = answers; S.error = null;
    scheduleBands();
  } catch (e) {
    if (generation !== S.generation) return;
    S.calc = null; S.games = null; S.error = e.message;
  }
  updateValues();
  finish();
}
// The ranges of an uncertain model's outputs (ADR-076, studio/uncertain.js)
const scheduleBands = bandScheduler(S, () => call("simulate", request({ scenario: S.scenario, decision: false })), () => updateValues());
function finish() {
  updateStatus();
  showUndo();
  document.body.dataset.state = S.error ? "error" : "ready";
  document.body.dataset.generation = S.generation;
}

// The file's other analyses, each by its tool; a network with what was seen,
// and its nodes and states from its answer with nothing seen
async function runAnalyses() {
  const answers = {};
  for (const section of S.structure.analyses.filter((a) => ANALYSES[a])) {
    const tool = ANALYSES[section].tool;
    try {
      if (tool === "bayesian" && !S.bnNodes) S.bnNodes = Object.values((await call(tool, request())).queries).map(({ name, states }) => ({ name, states }));
      const extra = tool === "bayesian" ? bayesExtra(S) : {};
      answers[section] = tool === "decision_tree" ? await treeAnswer(call, request, S.treeVary) : await call(tool, request(extra));
    } catch (e) { answers[section] = { error: e.message }; }
  }
  return answers;
}

// ---------- header ----------
function problems() {
  const list = [];
  if (S.error) list.push(S.error);
  if (S.calc) [...S.calc.unit_warnings, ...(S.calc.warnings || [])].forEach((w) => list.push(w));
  return list;
}
function updateStatus() {
  $("#model-title").textContent = S.title || S.main;
  const inc = S.structure ? S.structure.includes.map((i) => i.file) : [];
  $("#model-files").textContent = [S.main, ...inc].join(" + ");
  const p = problems();
  $("#status").classList.toggle("has-errors", !!S.error);
  $("#status-text").textContent = S.error ? "Problem" : uncertainCount(S.calc) ? uncertainText(uncertainCount(S.calc)) : p.length ? `${p.length} warning${p.length > 1 ? "s" : ""}` : S.version ? `Forge ${S.version}` : "Forge";
}
function openSheet(title, html) {
  $("#sheet-title").textContent = title;
  $("#sheet-body").innerHTML = html;
  $("#sheet").hidden = false;
  $("#sheet-close").focus();
}
$("#status").addEventListener("click", () => {
  const p = problems();
  openSheet(p.length ? "Problems" : "Forge",
    p.length ? `<ul>${p.map((x) => `<li>${esc(x)}</li>`).join("")}</ul>`
      : `<p class="note">Forge ${esc(S.version)} calculated this model in your browser. Nothing left this device.</p>`);
});
$("#sheet-close").addEventListener("click", () => { $("#sheet").hidden = true; });
// A formula named in a refusal (studio/refusal.js): its card, the sheet shut
document.addEventListener("click", (e) => {
  const to = e.target.closest("[data-card-of]");
  if (!to) return;
  $("#sheet").hidden = true;
  // From another view (a goal-seek's value Forge refused), the cards first
  if (S.tab !== "model" || (S.wide && layout.hide === "cards")) show("model");
  goToCard($("#view-model"), to.dataset.cardOf);
});
// ---------- help (ADR-077, studio/help.js): a "?" in each slot, a sheet on a tap ----------
let HELP = null;
// A group of scalars is helped as inputs when it has any, as results otherwise
const helpSlot = (list) => `<span data-help-slot="${list.some((s) => s.formula == null) ? "inputs" : "results"}"></span>`;
function fillHelp(root = document) {
  for (const slot of root.querySelectorAll("[data-help-slot]")) slot.outerHTML = helpButton(HELP, slot.dataset.helpSlot);
}
document.addEventListener("click", async (e) => {
  const q = e.target.closest("[data-help]");
  if (q && HELP) { openSheet(HELP[q.dataset.help].title, helpBody(HELP[q.dataset.help], S.version)); return; }
  const ex = e.target.closest("#sheet [data-example]");
  if (ex) { $("#sheet").hidden = true; openSet(ex.dataset.example, ex.dataset.exampleModel); await shown(); }
});
$("#sheet").addEventListener("click", (e) => { if (e.target.id === "sheet") $("#sheet").hidden = true; });
$("#title-btn").addEventListener("click", () => show("files"));

// ---------- Model view (its cards: cards.js) ----------
function renderModel() {
  const v = $("#view-model");
  if (!S.structure) {
    v.innerHTML = `<div class="msg bad">${esc(S.error || "Forge is starting…")}</div><p class="note">Fix it in the YAML tab, or open another model from Files.</p>`;
    return;
  }
  const models = modelsOf();
  let h = welcomeCard() + (models ? setStrip(models, S.main, S.kinds) : "") + `<div class="msg bad" id="model-error" hidden></div><div class="msg uncertain" id="model-uncertain" hidden></div>`;
  h += answerCard(answerRows(S.structure));
  h += S.structure.analyses.filter((a) => ANALYSES[a]).map(analysisSlot).join("");
  if (S.structure.scenarios.length) {
    const info = (n) => (S.scenarios ? S.scenarios.scenarios.find((s) => s.name === n) : null);
    h += `<div class="eyebrow"><h2>scenarios</h2><span class="tag">tap to apply</span><span data-help-slot="scenarios"></span></div>
      <div class="chips" role="group" aria-label="Scenarios"><button type="button" class="chip" data-scn="" aria-pressed="${S.scenario === null}">plan</button>${S.structure.scenarios.map((n) => {
        const p = info(n) && info(n).probability;
        return `<button type="button" class="chip" data-scn="${esc(n)}" aria-pressed="${n === S.scenario}">${esc(n)}${p != null ? `<small>${Math.round(p * 100)}%</small>` : ""}</button>`;
      }).join("")}</div><p class="scn-desc" id="scn-desc"></p>`;
  }
  h += reportCards();
  h += gameCards();
  for (const [g, list] of groupsOf(S.structure.scalars)) {
    h += `<div class="eyebrow"><h2>${esc(g || "top level")}</h2><span class="tag">${tagOf(list)}</span>${helpSlot(list)}${addButton(null, g, list)}</div>${addSlot(null, g)}<div class="card stack">${scalarCards(list)}</div>`;
  }
  h += tableCards(S.structure.tables);
  // An included file's groups are folded under one line (ADR-076 decision 5):
  // the model shown is the one open, not the files it reads
  for (const inc of S.structure.includes) {
    const badge = `<span class="inc">@${esc(inc.as)} · ${esc(inc.file)}</span>`;
    const groups = groupsOf(inc.scalars);
    const count = (n, one) => `${n} ${one}${n === 1 ? "" : "s"}`;
    h += `<details class="inc-fold" data-incfold="${esc(inc.as)}"${S.open.has("inc:" + inc.as) ? " open" : ""}><summary>from ${esc(inc.file)}: ${[count(groups.size, "group"), ...(inc.tables.length ? [count(inc.tables.length, "table")] : [])].join(", ")}</summary>`;
    for (const [g, list] of groups) {
      h += `<div class="eyebrow"><h2>${esc(g || "top level")}</h2><span class="tag">${tagOf(list)}</span>${badge}${helpSlot(list)}${addButton(inc.as, g, list)}</div>${addSlot(inc.as, g)}<div class="card stack">${scalarCards(list)}</div>`;
    }
    h += tableCards(inc.tables, badge) + `</details>`;
  }
  h += addGameFold();
  v.innerHTML = h;
  S.prev = {};
  // The open model's chip in view, however far along the strip it is
  const strip = $(".set-strip", v), on = strip && $('[aria-pressed="true"]', strip);
  if (on) strip.scrollLeft = on.offsetLeft - strip.offsetLeft - (strip.clientWidth - on.offsetWidth) / 2;
}

function updateValues() {
  if (!S.structure) { renderModel(); return; }
  const problem = $("#model-error");
  if (problem) {
    problem.hidden = !S.error;
    problem.textContent = S.error || "";
  }
  const un = $("#model-uncertain"), n = uncertainCount(S.calc);
  if (un) { un.hidden = !n; un.innerHTML = n ? uncertainNote(n, S.band, document.body.dataset.band === "running") : ""; }
  const d = $("#scn-desc");
  if (d) {
    const info = S.scenarios && S.scenarios.scenarios.find((s) => s.name === S.scenario);
    d.textContent = S.scenario === null ? "The plan as written in the file." : info && info.description ? info.description : "";
  }
  // The games first: a game's "what moves it" has input cards of its own
  drawGames();
  const byPath = new Map(allScalars().map((s) => [s.path, s]));
  for (const card of $$("#view-model [data-path]")) {
    const path = card.dataset.path, s = byPath.get(path), v = valueOf(path);
    // The number Forge answered, in full, for the screen test
    if (card.dataset.scalar) card.dataset.value = v === undefined || v === null ? "" : String(v);
    pulse(card, path, String(v));
    if (s.formula == null) {
      const f = $("[data-input]", card), r = $("[data-range]", card), b = $("[data-byscn]", card);
      const forced = S.scenario !== null && v !== undefined && v !== s.value;
      const shown = v === undefined ? s.value : v;
      if (document.activeElement !== f) f.value = shown ?? "";
      if (r && document.activeElement !== r && shown != null) r.value = shown;
      f.disabled = forced;
      if (r) r.disabled = forced;
      b.hidden = !forced;
      if (forced) b.textContent = `Set by the ${S.scenario} scenario. The plan has ${fmtAt(s.value, path)}.`;
      const formatted = formattedAt(path);
      $("[data-hint]", card).textContent = formatted !== undefined ? formatted : shown != null && isPercent(leaf(path), unitAt(path), shown) ? fmtAt(shown, path) : "";
    } else {
      const el = $("[data-val]", card);
      el.textContent = S.calc ? formattedAt(path) ?? fmtAt(v, path) : "Not calculated";
      el.classList.toggle("neg", typeof v === "number" && v < 0);
      showExpected(card, path);
    }
  }
  for (const card of $$("#view-model [data-table]")) {
    const t = S.calc && S.calc.tables[card.dataset.table];
    const vals = t ? t.values[card.dataset.column] || [] : [];
    const name = card.dataset.column, meta = $("[data-meta]", card), sp = $("[data-spark]", card), list = $("[data-vals]", card);
    pulse(card, card.dataset.card, JSON.stringify(vals));
    // A column of numbers may have empty cells (null, ADR-059): the spark and
    // the range are of its numbers
    const nums = vals.filter((x) => x !== null);
    const numbers = nums.length && nums.every((x) => typeof x === "number");
    sp.innerHTML = numbers ? spark(nums) : "";
    meta.innerHTML = !vals.length ? "<span>Not calculated</span>"
      : numbers ? `<span>${esc(shortAt(Math.min(...nums), card.dataset.card))} to ${esc(shortAt(Math.max(...nums), card.dataset.card))}</span><span>last ${esc(fmtAt(vals[vals.length - 1], card.dataset.card))}</span>`
      : `<span>${esc(vals.slice(0, 3).map((x) => fmtAt(x, card.dataset.card)).join(", "))}${vals.length > 3 ? ", …" : ""}</span><span>${vals.length} rows</span>`;
    if (!list.hidden) {
      const labels = rowLabels(card.dataset.table);
      list.innerHTML = vals.map((x, i) => `<span><i>${esc(labels[i] ?? i + 1)}</i>${esc(fmtAt(x, card.dataset.card))}</span>`).join("");
    }
  }
  drawBands($("#view-model"), S.band && S.band.answer, shortAt, S.open);
  drawAnswer($("#view-model"), { value: valueOf, text: (p) => (S.calc ? formattedAt(p) ?? fmtAt(valueOf(p), p) : "Not calculated"), range: (p) => rangeOf(S.band && S.band.answer, p, shortAt) });
  for (const slot of $$("#view-model [data-analysis]")) {
    const answer = S.answers[slot.dataset.analysis];
    if (answer) drawAnalysis(slot, slot.dataset.analysis, answer, S.bnNodes, S.evidence, S.scenario);
  }
  fillHelp($("#view-model"));
}
let typing = 0;
// An input's value written by Forge's `edit`, one change after another so
// that a fast typist's changes are never made on stale files
let writing = Promise.resolve();
function setInput(path, value) {
  writing = writing.then(async () => {
    let answer;
    try {
      answer = await call("edit", { files: S.files, main: S.main, changes: [{ op: "set_value", path, value }] });
    } catch (e) {
      openSheet("Not changed", refusalHtml(e.message, null, isCard));
      return;
    }
    S.files = { ...S.files, ...answer.files };
    for (const file of Object.keys(answer.files)) refreshEditor(file);
    const s = allScalars().find((x) => x.path === path);
    if (s) s.value = value;
    save();
    clearTimeout(typing);
    typing = setTimeout(recalc, 120);
  });
}
// The generation under the pointer on a game's dynamics chart
$("#view-model").addEventListener("pointermove", pathHover);
$("#view-model").addEventListener("pointerdown", pathHover);
// A game's list of results stays open or shut while the games are drawn again
$("#view-model").addEventListener("toggle", (e) => {
  const d = e.target.closest && e.target.closest("[data-results], [data-gedit], details[data-band], [data-movesof], [data-incfold], [data-addgame]");
  if (!d) return;
  // What moves a game is open until it is shut; an included file, shut until opened
  if (d.dataset.movesof) { if (d.open) S.open.delete("shut-moves:" + d.dataset.movesof); else S.open.add("shut-moves:" + d.dataset.movesof); return; }
  const k = d.dataset.results ? "results:" + d.dataset.results : d.dataset.gedit ? "gedit:" + d.dataset.gedit : d.dataset.incfold ? "inc:" + d.dataset.incfold : d.hasAttribute("data-addgame") ? "addgame" : "band:" + d.dataset.band;
  if (d.open) S.open.add(k); else S.open.delete(k);
}, true);
$("#view-model").addEventListener("input", (e) => {
  if (e.target.matches && e.target.matches("[data-aname]")) { showName(e.target.closest("[data-addslot]")); return; }
  const t = e.target, path = t.dataset.input || t.dataset.range;
  if (!path) return;
  if (t.dataset.date) {
    // A whole date only, so the file never holds half of one
    if (/^\d{4}-\d{2}-\d{2}$/.test(t.value.trim())) setInput(path, t.value.trim());
    return;
  }
  const n = readNumber(t.value);
  if (n === null) return;
  const card = t.closest("[data-card]");
  if (t.dataset.range) $("[data-input]", card).value = n; else $("[data-range]", card).value = n;
  setInput(path, n);
});
$("#view-model").addEventListener("click", (e) => {
  if (e.target.id === "welcome-done") { setWelcome(true); $("#welcome").remove(); return; }
  // A state seen on a Bayesian network, or a chance of a tree to vary
  if (analysisTap(e.target, S)) { recalc(); return; }
  const model = e.target.closest("[data-model]");
  if (model) {
    // A question answered is the welcome card read, and goes; the strip stays
    if (model.closest("#welcome")) { setWelcome(true); $("#welcome").remove(); }
    if (model.dataset.model !== S.main) openModel(model.dataset.model);
    return;
  }
  const answer = e.target.closest("[data-answer-of]");
  if (answer) { goToCard($("#view-model"), answer.dataset.answerOf); return; }
  const sug = e.target.closest("[data-sug]");
  if (sug) { takeSuggestion(sug); return; }
  const chip = e.target.closest("[data-scn]");
  if (chip) {
    S.scenario = chip.dataset.scn || null;
    $$("[data-scn]").forEach((b) => b.setAttribute("aria-pressed", (b.dataset.scn || null) === S.scenario));
    recalc();
    return;
  }
  const col = e.target.closest("[data-col]");
  if (col) {
    const k = col.dataset.col;
    if (S.open.has(k)) S.open.delete(k); else S.open.add(k);
    col.setAttribute("aria-expanded", S.open.has(k));
    col.parentElement.querySelector("[data-vals]").hidden = !S.open.has(k);
    const edit = col.parentElement.querySelector(".col-edit");
    if (edit) edit.hidden = !S.open.has(k);
    updateValues();
    return;
  }
  const edit = e.target.closest("[data-edit]");
  if (edit) { openFormulaEditor(edit.dataset.edit); return; }
  const add = e.target.closest("[data-add]");
  if (add) { openAddForm(add); return; }
  const kind = e.target.closest("[data-akind]");
  if (kind) { setAddKind(kind.closest("[data-addslot]"), kind.dataset.akind); return; }
  const addCancel = e.target.closest("[data-acancel]");
  if (addCancel) { closeAddForm(addCancel.closest("[data-addslot]")); return; }
  const addSave = e.target.closest("[data-asave]");
  if (addSave) { saveAdd(addSave.closest("[data-addslot]")); return; }
  const uncertain = e.target.closest("[data-uncertain]");
  if (uncertain) {
    uncertain.disabled = true;
    editModel([{ op: "make_uncertain", path: uncertain.dataset.uncertain }]).then((why) => {
      if (why) { openSheet("Not changed", refusalHtml(why, null, isCard)); uncertain.disabled = false; }
    });
    return;
  }
  const del = e.target.closest("[data-del]");
  if (del) { askDelete(del); return; }
  const delYes = e.target.closest("[data-delyes]");
  if (delYes) { deleteElement(delYes.dataset.delyes); return; }
  const delNo = e.target.closest("[data-delno]");
  if (delNo) { const ask = delNo.closest(".del-ask"); ask.previousElementSibling.hidden = false; ask.remove(); return; }
  const cancel = e.target.closest("[data-fcancel]");
  if (cancel) { closeFormulaEditor(cancel.dataset.fcancel); return; }
  const keep = e.target.closest("[data-fsave]");
  if (keep) saveFormula(keep.dataset.fsave);
});
// A distribution card's kind or parameter changed: its formula is written as an edited formula is
listenDistributions($("#view-model"), () => distributionsOf(functionList), (path, formula) => writeFormula(path, formula),
  (path) => editModel([{ op: "make_certain", path }]));
listenGameEdits($("#view-model"), editModel);
listenTemplates($("#view-model"), () => templates, editModel);
$("#view-model").addEventListener("keydown", (e) => {
  const slot = e.target.closest("[data-addslot]");
  if (slot && e.target.matches("input")) {
    if (e.key === "Enter") { e.preventDefault(); saveAdd(slot); }
    if (e.key === "Escape") closeAddForm(slot);
    return;
  }
  const input = e.target.closest("[data-finput]");
  if (!input) return;
  if (e.key === "Enter") { e.preventDefault(); saveFormula(input.dataset.finput); }
  if (e.key === "Escape") closeFormulaEditor(input.dataset.finput);
});

// ---------- suggestions while a formula is typed (roadmap S10) ----------
// A strip of names and functions above the field, from the model and from
// Forge's own function list (suggest.js); a tap inserts exactly its text.
const formulaFields = "[data-finput], [data-aform]";
function scopeFor(input) {
  if (input.dataset.finput) return scopeOf(S.structure, input.dataset.finput);
  const { ns, group, kind } = input.closest("[data-addslot]").dataset;
  return kind === "column" ? { ns: ns || null, group: null, table: group || null } : { ns: ns || null, group: group || null, table: null };
}
function showSuggestions(input) {
  const strip = input.parentElement.querySelector("[data-suggest]");
  if (!strip || !S.structure) return;
  if (!functionList) loadFunctions().then(() => { if (input.isConnected) showSuggestions(input); });
  const list = suggest({ names: namesFor(S.structure, scopeFor(input), gameResults(S.structure, S.calc)), functions: functionList || [] }, input.value, input.selectionStart ?? input.value.length);
  strip.innerHTML = suggestionStrip(list, (x, i) => `<button type="button" class="sug ${x.kind}" data-sug="${i}" title="${esc(x.title)}">${esc(x.label)}</button>`);
  strip._list = list;
  strip.hidden = !list.length;
}
function takeSuggestion(button) {
  const strip = button.closest("[data-suggest]"), input = strip.parentElement.querySelector("input, textarea");
  const r = apply(input.value, strip._list[Number(button.dataset.sug)]);
  input.value = r.text;
  input.focus();
  input.setSelectionRange(r.caret, r.caret);
  if (input.id === "yaml-editor") input.dispatchEvent(new Event("input", { bubbles: true })); // paint, and apply on a wide screen
  else showSuggestions(input);
}

// Keys of the model format in the YAML editor (roadmap S12): from the schema
// Forge returns for the file's own format version (the `schema` tool)
const schemas = new Map();
function loadSchema(text) {
  const m = /^_forge_version:\s*["']?(\d+\.\d+\.\d+)/m.exec(text);
  const version = m ? `v${m[1]}` : "latest";
  if (!schemas.has(version)) {
    schemas.set(version, (async () => {
      try {
        let v = version;
        if (v === "latest") {
          const list = JSON.parse(await call("schema", {})).available_versions;
          v = list[list.length - 1].version;
        }
        return schemaOf(await call("schema", { version: v }));
      } catch (e) { return null; }
    })());
  }
  return schemas.get(version);
}
let keysFor = 0;
async function showKeySuggestions(editor) {
  const strip = $("#view-yaml [data-suggest]");
  if (!strip) return;
  const token = ++keysFor;
  const text = editor.value, caret = editor.selectionStart ?? text.length;
  let list;
  if (formulaContext(text, caret)) {
    // In a formula: the names and functions of the cards, not keys
    await loadFunctions();
    if (token !== keysFor || !editor.isConnected) return;
    const part = S.structure && (S.yamlFile === S.main || S.structure.includes.some((i) => i.file === S.yamlFile));
    list = suggestInFormula({ structure: part ? S.structure : null, functions: functionList || [], file: S.yamlFile, results: gameResults(S.structure, S.calc) }, text, caret) || [];
  } else {
    const schema = await loadSchema(text);
    if (token !== keysFor || !editor.isConnected) return;
    list = suggestKeys(schema, text, caret);
  }
  strip.innerHTML = suggestionStrip(list, (x, i) => `<button type="button" class="sug ${x.kind}${x.used ? " used" : ""}" data-sug="${i}" title="${esc(x.title)}">${esc(x.label)}</button>`);
  strip._list = list;
  strip.hidden = !list.length;
}
for (const type of ["input", "keyup", "click", "focusin"]) {
  $("#view-model").addEventListener(type, (e) => { if (e.target.matches && e.target.matches(formulaFields)) showSuggestions(e.target); });
}
// A tap on a suggestion must not take the focus (and the keyboard) from the field
$("#view-model").addEventListener("mousedown", (e) => { if (e.target.closest("[data-sug]")) e.preventDefault(); });

// ---------- a formula edited, an element added or deleted (edit.js) ----------
useEditing({ refreshEditor, save, load, openSheet, redraw: () => { renderModel(); updateValues(); } });

$("#undo").addEventListener("click", (e) => {
  if (e.target.closest("[data-undo]")) undoDelete();
  else if (e.target.closest("[data-undoclose]")) dismissUndo();
});

// ---------- the grid (grid.js) and Analyze (analyze.js) ----------
listenGrid({ openSheet, show });
listenAnalyze({ setInput });
// A chance asked on Analyze runs its runs and seed; on a card, the model's own
listenChance(document.body, (where) => (where === "analyze" ? { iterations: S.analyze.runs, seed: S.analyze.seed, scenario: S.scenario } : { scenario: S.scenario }));

// ---------- YAML view ----------
function renderYaml() {
  const v = $("#view-yaml");
  if (!(S.yamlFile in S.files)) S.yamlFile = S.main;
  v.innerHTML = `
    <p class="lead">The YAML is the model. Every card comes from these files, and a change on a card is written back here, comments and all.</p>
    <div class="chips" role="group" aria-label="File">${Object.keys(S.files).map((n) => `<button type="button" class="chip" data-file="${esc(n)}" aria-pressed="${n === S.yamlFile}">${esc(n)}${n === S.main ? "<small>main</small>" : ""}</button>`).join("")}</div>
    <div class="suggest" data-suggest hidden aria-label="Keys of the model format"></div>
    <div class="editor-wrap"><pre class="editor hl" id="yaml-hl" aria-hidden="true"></pre><textarea class="editor ta" id="yaml-editor" wrap="off" spellcheck="false" autocapitalize="off" autocomplete="off" autocorrect="off" aria-label="YAML of ${esc(S.yamlFile)}"></textarea></div>
    <p class="note legend"><span class="t-fn">functions</span> <span class="t-name">names</span> <span class="t-inc">@included values</span> <span class="t-num">numbers</span> <span class="t-op">operators</span> <span class="t-str">"text"</span> · formula colors follow Forge's VS Code extension</p>
    <div class="msg" id="yaml-msg">In use by the model.</div>
    <div class="btns"><button type="button" class="btn primary" id="yaml-apply" disabled>Check and apply</button><button type="button" class="btn" id="yaml-revert" disabled>Undo edits</button></div>`;
  $("#yaml-editor").value = S.files[S.yamlFile];
  paintYaml();
}
function paintYaml() {
  const ta = $("#yaml-editor"), pre = $("#yaml-hl");
  if (!ta || !pre) return;
  pre.innerHTML = highlightYaml(ta.value);
  pre.scrollTop = ta.scrollTop; pre.scrollLeft = ta.scrollLeft;
}
function yamlDirty() {
  const dirty = $("#yaml-editor").value !== S.files[S.yamlFile];
  $("#yaml-apply").disabled = $("#yaml-revert").disabled = !dirty;
  if (dirty) { $("#yaml-msg").className = "msg"; $("#yaml-msg").textContent = "Edited. Check and apply to let Forge read it."; }
  return dirty;
}
const vy = $("#view-yaml");
// On a wide screen the cards are beside the editor, so Forge reads the text
// as it is typed (after a pause); on a phone the edit is applied with a button.
let editing = 0;
vy.addEventListener("input", (e) => {
  if (e.target.id !== "yaml-editor") return;
  paintYaml();
  showKeySuggestions(e.target);
  const dirty = yamlDirty();
  if (dirty) dismissUndo(); // an undo would write the files over the typed text
  if (!dirty || !S.wide) return;
  clearTimeout(editing);
  editing = setTimeout(applyEditor, 450);
});
vy.addEventListener("scroll", (e) => { if (e.target.id === "yaml-editor") paintYaml(); }, true);
vy.addEventListener("keydown", (e) => {
  if (e.target.id === "yaml-editor" && e.key === "Tab") { e.preventDefault(); document.execCommand("insertText", false, "  "); }
});
for (const type of ["keyup", "click", "focusin"]) {
  vy.addEventListener(type, (e) => { if (e.target.id === "yaml-editor") showKeySuggestions(e.target); });
}
vy.addEventListener("mousedown", (e) => { if (e.target.closest("[data-sug]")) e.preventDefault(); });
// On a phone the editor is taller than what is left above the keyboard, and
// the page scrolls to keep the caret in view, which takes the strip (above
// the editor) off the top of the screen. While the editor has the focus the
// strip is docked at the bottom of what is visible: on the keyboard.
const vv = window.visualViewport;
function placeDock() {
  const keyboard = vv ? Math.max(0, innerHeight - vv.height - vv.offsetTop) : 0;
  const tabs = $(".tabs");
  document.documentElement.style.setProperty("--dock", (keyboard || (tabs ? tabs.offsetHeight : 0)) + "px");
}
if (vv) { vv.addEventListener("resize", placeDock); vv.addEventListener("scroll", placeDock); }
let undock = 0;
vy.addEventListener("focusin", (e) => {
  if (e.target.id !== "yaml-editor" || S.wide) return;
  clearTimeout(undock);
  placeDock();
  $("#view-yaml [data-suggest]").classList.add("docked");
});
vy.addEventListener("focusout", (e) => {
  if (e.target.id !== "yaml-editor") return;
  // Not at once: a tap on a suggestion takes the focus before it is a click
  undock = setTimeout(() => { const strip = $("#view-yaml [data-suggest]"); if (strip) strip.classList.remove("docked"); }, 700);
});
vy.addEventListener("click", async (e) => {
  const sug = e.target.closest("[data-sug]");
  if (sug) { takeSuggestion(sug); return; }
  const f = e.target.closest("[data-file]");
  if (f) { S.yamlFile = f.dataset.file; renderYaml(); return; }
  if (e.target.id === "yaml-revert") { renderYaml(); return; }
  if (e.target.id === "yaml-apply") await applyEditor();
});
async function applyEditor() {
  const editor = $("#yaml-editor"), msg = $("#yaml-msg");
  if (!editor) return;
  const file = S.yamlFile, text = editor.value;
  const files = { ...S.files, [file]: text };
  try {
    await call("validate", { files, main: S.main, expectations: false });
    if (editor.value !== text || S.yamlFile !== file) return; // typed on meanwhile
    S.files = files; save();
    msg.className = "msg"; msg.textContent = "Forge read it. The cards are up to date.";
    $("#yaml-apply").disabled = $("#yaml-revert").disabled = true;
    await load();
  } catch (err) {
    if (editor.value !== text) return;
    msg.className = "msg bad"; msg.textContent = `Forge did not accept it: ${err.message}`;
  }
}
// A change on a card shows in the editor beside it, unless someone is typing there
function refreshEditor(file) {
  const editor = $("#yaml-editor");
  if (!editor || S.yamlFile !== file || document.activeElement === editor) return;
  editor.value = S.files[file];
  paintYaml();
}

// ---------- Tools view: the MCP server's tools, run here (studio/tools.js) ----------
// The open model as the Tools view sends it
function toolModel() {
  const first = inputs()[0];
  return { A: defaults(), v: first ? first.value : 1, main: S.main, scenario: S.scenario, scenarios: S.structure.scenarios };
}
function renderTools() {
  const v = $("#view-mcp");
  if (!S.structure) { v.innerHTML = `<div class="msg bad">${esc(S.error || "No model")}</div>`; return; }
  v.innerHTML = toolsHtml(S.tools.open, S.tools.out, toolModel());
}
$("#view-mcp").addEventListener("click", async (e) => {
  const t = e.target.closest("[data-tool]");
  if (t) { S.tools.open = S.tools.open === t.dataset.tool ? null : t.dataset.tool; renderTools(); return; }
  const c = e.target.closest("[data-copy]");
  if (c) {
    const said = $("[data-copied]", c.parentElement);
    try { await navigator.clipboard.writeText(S.tools.answer); said.textContent = "Copied."; } catch (err) { said.textContent = "This browser did not allow copying: use Download."; }
    return;
  }
  const d = e.target.closest("[data-dl-answer]");
  if (d) { download(`forge_${d.dataset.dlAnswer}.json`, S.tools.answer, "application/json"); return; }
  const r = e.target.closest("[data-run]");
  if (r) {
    const name = r.dataset.run, box = $(`[data-out="${name}"]`), args = toolArgs(name, toolModel());
    if (args.files) args.files = S.files;
    busy(box, "Running…");
    try {
      // The whole answer, never cut (ADR-077)
      S.tools.answer = JSON.stringify(await call(name, args), null, 2);
      S.tools.out = [name, answerHtml(name, S.tools.answer)];
    } catch (err) { S.tools.out = [name, `<div class="msg bad">${esc(err.message)}</div>`]; }
    box.innerHTML = S.tools.out[1];
  }
});

// ---------- Files view ----------
function download(name, text, type = "text/yaml") {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([text], { type }));
  a.download = name;
  document.body.append(a); a.click(); a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}
function csvOf(table) {
  const t = S.calc.tables[table];
  const q = (x) => (typeof x === "string" && /[",\n]/.test(x) ? `"${x.replace(/"/g, '""')}"` : String(x));
  const n = Math.max(0, ...Object.values(t.values).map((c) => c.length));
  return [t.columns.join(","), ...Array.from({ length: n }, (_, i) => t.columns.map((c) => q((t.values[c] || [])[i] ?? "")).join(","))].join("\n") + "\n";
}
function renderFiles() {
  const v = $("#view-files");
  const set = S.sets.find((x) => x.id === S.set);
  const edited = set && Object.keys(S.files).some((f) => S.files[f] !== set.files[f]);
  const included = new Set(S.structure ? S.structure.includes.map((i) => i.file) : []);
  v.innerHTML = `<div class="eyebrow"><h2>examples</h2><span class="tag">from forge's examples/</span></div>
    <div class="card stack">${S.sets.map((x) => `<div class="row"><button type="button" class="ex" data-set="${esc(x.id)}"><b>${esc(x.title)}</b>${x.id === S.set ? '<span class="pill live">open</span>' : ""}<span class="note">${esc(x.blurb)}</span></button></div>`).join("")}</div>
    <div class="eyebrow"><h2>save</h2><span class="tag">files, icloud drive</span></div>
    <div class="card row form"><div class="file"><div><b>${esc(modelFiles().join(" + "))}</b><p class="note">On an iPhone or iPad, Save opens the share sheet: choose Save to Files, then iCloud Drive and a folder. Elsewhere the files are downloaded.</p></div>
      <button class="btn primary" type="button" id="save-yaml">Save</button></div><div id="save-msg"></div></div>
    ${linkCard(modelFiles())}
    <div class="eyebrow"><h2>this model's files</h2><span class="tag">${Object.keys(S.files).length}</span></div>
    <div class="card stack">${Object.keys(S.files).map((f) => `<div class="row file"><div><b>${esc(f)}</b><p class="note">${f === S.main ? "Main model" : included.has(f) ? "Included by the main model" : "Another model"}${questionOf(f) ? `: ${esc(questionOf(f))} <span class="kind small" data-kind-of="${esc(f)}" data-kind="${esc(S.kinds[f] || "")}">${esc(S.kinds[f] || "")}</span>` : ""}</p></div>
      ${f !== S.main && !included.has(f) ? `<button class="btn" type="button" data-main="${esc(f)}">Open</button>` : ""}<button class="btn" type="button" data-dl="${esc(f)}">Download</button></div>`).join("")}</div>
    <div class="eyebrow"><h2>excel</h2><span class="tag">forge export</span></div>
    <div class="card row form"><div class="file"><div><b>${esc(S.main.replace(/\.ya?ml$/i, ""))}.xlsx</b><p class="note">The workbook <span class="mono">forge export</span> writes: every table and scalar group on its own sheet, with live formulas.</p></div>
      <button class="btn primary" type="button" id="xlsx" ${S.structure ? "" : "disabled"}>Save</button></div><div id="xlsx-msg"></div></div>
    ${S.calc && Object.keys(S.calc.tables).length ? `<div class="eyebrow"><h2>tables as CSV</h2><span class="tag">calculated</span></div><div class="card stack">${Object.keys(S.calc.tables).map((t) => `<div class="row file"><div><b>${esc(t)}.csv</b></div><button class="btn" type="button" data-csv="${esc(t)}">Download</button></div>`).join("")}</div>` : ""}
    <div class="eyebrow"><h2>your own model</h2></div>
    <div class="card row form"><p class="note">Start with nothing: name a group and its first input, then add the rest.</p>${newModelButton}</div>
    <div class="card row form"><label class="lab" for="imp">Open YAML files from this device (the main model and the files it includes), or an Excel workbook (.xlsx), which <span class="mono">forge import</span> turns into a model</label><input type="file" id="imp" accept=".yaml,.yml,.xlsx,text/yaml,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" multiple>
      <div id="imp-msg"></div><p class="note">They stay in this browser.</p></div>
    ${edited ? `<div class="btns"><button class="btn warn" type="button" id="reset">Undo all edits to ${esc(set.title)}</button></div>` : ""}
    ${welcomeSeen ? `<div class="btns"><button class="btn" type="button" id="welcome-again">Show the welcome tips again</button></div>` : ""}`;
  // Made now, so that a tap on Save can open the share sheet at once (below)
  if (S.structure) prepareWorkbook().catch(() => {});
  links.prepare().catch(() => {});
}
const vf = $("#view-files");
vf.addEventListener("click", async (e) => {
  const t = e.target;
  if (t.closest("[data-set]")) { openSet(t.closest("[data-set]").dataset.set); save(); show("model"); await load(); return; }
  if (t.dataset.main) { await openModel(t.dataset.main); return; }
  if (t.dataset.dl) download(t.dataset.dl, S.files[t.dataset.dl]);
  if (t.dataset.csv) download(t.dataset.csv + ".csv", csvOf(t.dataset.csv), "text/csv");
  if (t.id === "reset") { openSet(S.set); save(); show("model"); await load(); }
  if (t.id === "welcome-again") { setWelcome(false); renderModel(); updateValues(); show("model"); window.scrollTo(0, 0); return; }
  if (t.id === "xlsx") await exportWorkbook();
  if (t.id === "save-yaml") {
    const how = await saveFiles(modelFiles().map((f) => ({ name: f, data: S.files[f], type: "text/plain" })));
    $("#save-msg").innerHTML = how === "downloaded" ? `<p class="note" style="margin-top:8px">Downloaded ${esc(modelFiles().join(", "))}.</p>` : "";
  }
});

// ---------- saving: the share sheet where there is one ----------
// The main model and the files it includes: what another Forge needs to open it
function modelFiles() {
  const included = S.structure ? S.structure.includes.map((i) => i.file).filter((f) => f in S.files) : [];
  return [S.main, ...included];
}
// Safari opens the share sheet only within a tap: share() is called before
// anything is awaited. Where files cannot be shared (most desktop browsers),
// or the browser refuses, they are downloaded. Answers how they were saved.
async function saveFiles(list) {
  const files = list.map((f) => new File([f.data], f.name, { type: f.type }));
  if (navigator.canShare && navigator.canShare({ files })) {
    try {
      await navigator.share({ files });
      return "shared";
    } catch (e) {
      if (e.name === "AbortError") return "cancelled";
    }
  }
  for (const f of list) download(f.name, f.data, f.type);
  return "downloaded";
}

// ---------- Excel (roadmap S8): forge export and forge import, in the browser ----------
// A workbook crosses to and from forge-wasm as base64, as in the MCP tool (toBase64 and fromBase64, link.js)
const warningList = (title, warnings) => (warnings.length ? `<div class="msg" style="margin-top:8px"><b>${esc(title)}</b><ul>${warnings.map((w) => `<li>${esc(w)}</li>`).join("")}</ul></div>` : "");
const XLSX = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
// The workbook of the files as they are now, made once per change
let workbook = null;
async function prepareWorkbook() {
  const key = JSON.stringify([S.main, S.files]);
  if (workbook && workbook.key === key) return workbook;
  const r = await call("export", request());
  workbook = { key, name: `${S.main.replace(/\.ya?ml$/i, "")}.xlsx`, bytes: fromBase64(r.excel_base64), r };
  return workbook;
}
async function exportWorkbook() {
  const box = $("#xlsx-msg");
  const key = JSON.stringify([S.main, S.files]);
  try {
    // Ready: share within the tap. Not ready yet: make it, then share or download
    let w = workbook && workbook.key === key ? workbook : null;
    if (!w) { busy(box, "Forge is writing the workbook…"); w = await prepareWorkbook(); }
    const how = await saveFiles([{ name: w.name, data: w.bytes, type: XLSX }]);
    const { r } = w;
    box.innerHTML = (how === "cancelled" ? "" : `<p class="note" style="margin-top:8px">${esc(w.name)}: ${r.table_count} tables, ${r.scalar_count} scalars, ${(r.byte_count / 1024).toFixed(0)} KB${how === "downloaded" ? ", downloaded" : ""}.</p>`) + warningList("forge export says:", r.warnings);
  } catch (err) { fail(box, err); }
}
vf.addEventListener("change", async (e) => {
  if (e.target.id !== "imp" || !e.target.files.length) return;
  const workbook = [...e.target.files].find((f) => /\.xlsx$/i.test(f.name));
  if (workbook) {
    const box = $("#imp-msg");
    busy(box, "Forge is reading the workbook…");
    try {
      const name = workbook.name.replace(/\.xlsx$/i, ".yaml");
      const r = await call("import", { excel_base64: toBase64(new Uint8Array(await workbook.arrayBuffer())), name });
      Object.assign(S, { set: null, files: r.files, main: r.main, title: workbook.name });
      forget(); await shown();
      if (r.warnings.length) openSheet("Imported, with warnings", warningList("forge import says:", r.warnings));
    } catch (err) { fail(box, err); }
    return;
  }
  const files = {}, names = [...e.target.files].map((f) => f.name);
  for (const f of e.target.files) files[f.name] = await f.text();
  const main = names.find((n) => /^\s*_includes\s*:/m.test(files[n])) || names[0];
  Object.assign(S, { set: null, files, main, title: main });
  forget(); await shown();
});

// ---------- a model of one's own (newmodel.js) ----------
document.addEventListener("click", (e) => {
  if (!e.target.closest("[data-newmodel]")) return;
  openSheet("New model", newModelForm());
  $("[data-nm-name]", $("#sheet-body")).focus();
});
$("#sheet-body").addEventListener("submit", async (e) => {
  const form = e.target.closest("[data-newmodel-form]");
  if (!form) return;
  e.preventDefault();
  const made = newModelOf(form);
  if (made.problem) { showProblem(form, made.problem); return; }
  // Forge reads the lines first: a name it cannot take (a reserved one, say)
  // is refused here, and the model that is open stays
  try { await call("calculate", { files: { [MODEL_FILE]: made.text }, main: MODEL_FILE }); } catch (err) { showProblem(form, String(err.message || err)); return; }
  Object.assign(S, { set: null, files: { [MODEL_FILE]: made.text }, main: MODEL_FILE, title: "New model", kinds: {} });
  setWelcome(true);
  forget(); $("#sheet").hidden = true;
  await shown();
  // Add opens on the group, for the second element
  const add = $(`[data-add="${CSS.escape(made.group)}"]`, $("#view-model"));
  if (add) openAddForm(add);
});

// ---------- routing and layout ----------
// Below 900 px: one view at a time and the tabs at the bottom. Wider: the
// YAML editor on the left, the other views on the right, a divider between
// them that can be dragged, and controls to hide either side (ADR-056).
const VIEWS = ["model", "grid", "yaml", "analyze", "mcp", "files"];
// Each view drawn, then its help slots filled
const RENDER = Object.fromEntries(Object.entries({ model: () => { renderModel(); updateValues(); }, grid: renderGrid, yaml: renderYaml, analyze: renderAnalyze, mcp: renderTools, files: renderFiles })
  .map(([tab, draw]) => [tab, () => { draw(); fillHelp(); }]));
const WIDE = matchMedia("(min-width: 900px)");
const LAYOUT = "forge-studio-layout";
const layout = (() => { try { return JSON.parse(localStorage.getItem(LAYOUT)) || {}; } catch (e) { return {}; } })();
const keepLayout = () => { try { localStorage.setItem(LAYOUT, JSON.stringify(layout)); } catch (e) { /* private mode */ } };

function show(tab) {
  if (S.wide && tab === "yaml") tab = S.tab === "yaml" ? "model" : S.tab;
  S.tab = tab;
  for (const v of VIEWS) $("#view-" + v).hidden = !(v === tab || (S.wide && v === "yaml"));
  $$(".tab").forEach((b) => (b.dataset.tab === tab ? b.setAttribute("aria-current", "page") : b.removeAttribute("aria-current")));
  if (S.wide && layout.hide === "cards") hidePane(null);
  RENDER[tab]();
  if (S.wide) $("#view-" + tab).scrollTop = 0; else window.scrollTo(0, 0);
}
function renderAll() {
  RENDER[S.tab]();
  const editor = $("#yaml-editor");
  if (S.wide && editor && (!(S.yamlFile in S.files) || editor.value !== S.files[S.yamlFile]) && document.activeElement !== editor) renderYaml();
  updateStatus();
}
function arrange() {
  const was = S.wide;
  S.wide = WIDE.matches;
  document.body.classList.toggle("wide", S.wide);
  $("main").style.setProperty("--left", `${layout.left || 42}%`);
  hidePane(S.wide ? layout.hide || null : null, false);
  if (S.wide && !was) { renderYaml(); show(S.tab); }
  if (!S.wide && was) show(S.tab);
}
function hidePane(side, remember = true) {
  if (side) document.body.dataset.hide = side; else delete document.body.dataset.hide;
  $("#hide-editor").setAttribute("aria-pressed", side === "editor");
  $("#hide-cards").setAttribute("aria-pressed", side === "cards");
  if (remember) { layout.hide = side; keepLayout(); }
}
$$(".tab").forEach((b) => b.addEventListener("click", () => show(b.dataset.tab)));
document.addEventListener("click", (e) => { const to = e.target.closest("[data-show]"); if (to) { e.preventDefault(); show(to.dataset.show); const at = $(to.getAttribute("href")); if (at) at.scrollIntoView(); } });
$("#hide-editor").addEventListener("click", () => hidePane(document.body.dataset.hide === "editor" ? null : "editor"));
$("#hide-cards").addEventListener("click", () => hidePane(document.body.dataset.hide === "cards" ? null : "cards"));
WIDE.addEventListener("change", arrange);

// The divider: drag it, or focus it and use the arrow keys
const divider = $("#divider");
function setLeft(percent) {
  layout.left = Math.round(Math.min(75, Math.max(25, percent)) * 10) / 10;
  $("main").style.setProperty("--left", `${layout.left}%`);
  divider.setAttribute("aria-valuenow", Math.round(layout.left));
}
divider.addEventListener("pointerdown", (e) => {
  divider.setPointerCapture(e.pointerId);
  document.body.classList.add("dragging");
});
divider.addEventListener("pointermove", (e) => {
  if (!divider.hasPointerCapture(e.pointerId)) return;
  const box = $("main").getBoundingClientRect();
  setLeft(((e.clientX - box.left) / box.width) * 100);
});
divider.addEventListener("pointerup", (e) => {
  divider.releasePointerCapture(e.pointerId);
  document.body.classList.remove("dragging");
  keepLayout();
});
divider.addEventListener("keydown", (e) => {
  const step = { ArrowLeft: -2, ArrowRight: 2 }[e.key];
  if (!step) return;
  e.preventDefault();
  setLeft((layout.left || 42) + step);
  keepLayout();
});

// ---------- start ----------
let askedExample = null;
async function boot() {
  try {
    S.sets = await (await fetch("examples.json")).json();
  } catch (e) {
    S.error = "The examples could not be loaded."; S.sets = [];
  }
  try { HELP = await (await fetch("help.json")).json(); } catch (e) { /* no "?" then */ }
  try {
    useFormulaRules(await (await fetch("formula-rules.json")).json());
  } catch (e) { /* formulas stay plain in the editor; the cards do not need the colours */ }
  const params = new URLSearchParams(location.search), asked = params.get("example"), restored = restore();
  if (asked && restored && ownFiles().length) askedExample = [asked, params.get("model")]; // asks first (link.js)
  else if (asked || !restored) { if (S.sets.length) openSet(asked || S.sets[0].id, asked ? params.get("model") : null); }
  if (isModelLink(location.hash)) await links.open(location.hash, false);
  S.yamlFile = S.main;
  arrange();
  show("model");
  try {
    S.version = await start();
  } catch (e) {
    S.error = e.message; renderAll(); finish(); return;
  }
  await loadTemplates();
  await load();
  if (askedExample) links.askExample(...askedExample);
  loadFunctions();
  keepOffline();
}

// Keeps the page on the device (sw.js) once Forge is running, so as not to
// compete with it for the connection; where a service worker is not allowed
// (plain http, a private window) Studio works as before, online.
function keepOffline() {
  if (!("serviceWorker" in navigator)) return;
  navigator.serviceWorker.register("sw.js").catch(() => {});
}
boot();
