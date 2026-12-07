// The Model view's cards: a group's inputs and results, a table's columns,
// forge report's side-by-side tables and the games, as HTML from the model's
// structure; and the parts drawn again with each answer (a pulse, expect:,
// a game). Every number is Forge's (ADR-056).

import { esc } from "./text.js";
import { fmt, sliderRange } from "./format.js";
import { tableCard, tournamentCard } from "./games.js";
import { gameEditor } from "./gameedit.js";
import { templateCard } from "./templates.js";
import { distributionOf, distributionsOf, distCard } from "./uncertain.js";
import { gameResults } from "./suggest.js";
import { $, $$, S, split, leaf, allScalars, valueOf, fmtAt, functionList, templates } from "./state.js";

export function groupsOf(scalars) {
  const groups = new Map();
  for (const s of scalars) {
    const g = split(s.path).group ?? "";
    if (!groups.has(g)) groups.set(g, []);
    groups.get(g).push(s);
  }
  return groups;
}
const unitOf = (s) => (s.unit ? ` <span class="unit">${esc(s.unit)}</span>` : "");

// `idp`: the start of each field's id, so that a card drawn twice (in a
// game's "what moves it" too) keeps ids of its own
export function scalarCards(list, idp = "in-") {
  // Cards stay in the order of their lines in the YAML, whatever their kind
  const cards = new Map();
  for (const s of list.filter((x) => x.formula == null && x.date)) {
    // A date: typed as 2026-10-31, with no slider (ADR-060)
    const id = idp + s.path.replace(/[^A-Za-z0-9_-]/g, "_");
    cards.set(s, `<div class="row" data-card="${esc(s.path)}" data-path="${esc(s.path)}"${s.path.startsWith("@") ? "" : ` data-scalar="${esc(s.path)}"`}>
      <div class="inp-head"><label class="inp-name" for="${id}">${esc(leaf(s.path))}</label><span class="inp-hint" data-hint></span>
      <input class="field" id="${id}" data-input="${esc(s.path)}" data-date="1" inputmode="numeric" autocomplete="off" placeholder="yyyy-mm-dd" value="${esc(s.value ?? "")}"></div>
      <div class="slide-row">${deleteButton(s.path, true)}</div>
      ${s.notes ? `<div class="note">${esc(s.notes)}</div>` : ""}
      <div class="by-scn" data-byscn hidden></div><div class="err-msg" data-err hidden></div></div>`);
  }
  for (const s of list.filter((x) => x.formula == null && !x.date)) {
    const r = sliderRange(s.value, leaf(s.path), s.unit);
    const id = idp + s.path.replace(/[^A-Za-z0-9_-]/g, "_");
    cards.set(s, `<div class="row" data-card="${esc(s.path)}" data-path="${esc(s.path)}"${s.path.startsWith("@") ? "" : ` data-scalar="${esc(s.path)}"`}>
      <div class="inp-head"><label class="inp-name" for="${id}">${esc(leaf(s.path))}${unitOf(s)}</label><span class="inp-hint" data-hint></span>
      <input class="field" id="${id}" data-input="${esc(s.path)}" inputmode="decimal" autocomplete="off" value="${s.value ?? ""}"></div>
      <div class="slide-row"><input type="range" data-range="${esc(s.path)}" min="${r.min}" max="${r.max}" step="${r.step}" value="${s.value ?? r.min}" aria-label="${esc(leaf(s.path))}">${deleteButton(s.path, true)}</div>
      ${s.better ? `<div class="note">better ${esc(s.better)}</div>` : ""}${s.notes ? `<div class="note">${esc(s.notes)}</div>` : ""}
      <div class="slide-row"><button type="button" class="edit-btn" data-uncertain="${esc(s.path)}" aria-label="Make ${esc(s.path)} uncertain">Make uncertain</button></div>
      <div class="by-scn" data-byscn hidden></div><div class="err-msg" data-err hidden></div></div>`);
  }
  for (const s of list.filter((x) => x.formula != null)) {
    const d = distributionOf(s.formula);
    if (d) { cards.set(s, distCard(s, d, distributionsOf(functionList), { name: leaf(s.path), unit: unitOf(s), deleteButton: deleteButton(s.path, true), editButton: editButton(s.path), idp: idp.replace(/^in-/, "dp-") })); continue; }
    const calculated = !s.path.startsWith("@");
    cards.set(s, `<div class="row" data-card="${esc(s.path)}" data-path="${esc(s.path)}"${calculated ? ` data-scalar="${esc(s.path)}"` : ""}><div class="res-top"><div class="res-name">${esc(leaf(s.path))}${unitOf(s)}</div>${deleteButton(s.path, true)}</div>
      <div class="res-val" data-val>${calculated ? "" : '<span class="note">used by the model</span>'}</div>
      <div class="expect note" data-expect hidden></div>
      <div class="formula-row" data-fslot="${esc(s.path)}"><div class="formula">${esc(s.formula)}</div>${editButton(s.path)}</div></div>`);
  }
  return list.map((s) => cards.get(s)).join("");
}
export const editButton = (path, label = "Edit") => `<button type="button" class="edit-btn" data-edit="${esc(path)}" aria-label="Edit the formula of ${esc(path)}"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 20h4L19 9l-4-4L4 16z"/><path d="M13.5 6.5l4 4"/></svg>${esc(label)}</button>`;
// `icon`: only the bin, so that the card keeps its height (the column's
// buttons, shown when it is open, keep the word)
export const deleteButton = (path, icon = false) => `<button type="button" class="edit-btn del-btn${icon ? " icon" : ""}" data-del="${esc(path)}" aria-label="Delete ${esc(path)}"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13"/></svg>${icon ? "" : "Delete"}</button>`;
// The Add button of a group of scalars (list: its scalars) or of a table
// (list null), in the main file (ns null) or an included one
const addKey = (ns, group) => `${ns ? "@" + ns + "." : ""}${group || ""}`;
export function addButton(ns, group, list) {
  // At the top level a new scalar goes after the last one shown
  const after = !group && list ? leaf(list[list.length - 1].path) : "";
  return `<button type="button" class="edit-btn add-btn" data-add="${esc(addKey(ns, group))}" data-ns="${esc(ns || "")}" data-group="${esc(group || "")}" data-after="${esc(after)}" data-kind="${list ? "scalar" : "column"}" aria-label="Add to ${esc(group || "the top level")}"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14"/></svg>Add</button>`;
}
export const addSlot = (ns, group) => `<div class="card add-form" data-addslot="${esc(addKey(ns, group))}" hidden></div>`;
export function tagOf(list) {
  const i = list.some((s) => s.formula == null), f = list.some((s) => s.formula != null);
  return i && f ? "inputs and results" : i ? "inputs" : "results";
}
export function tableCards(tables, inc = "") {
  let h = "";
  for (const t of tables) {
    const rows = Math.max(0, ...t.columns.map((c) => c.rows || 0));
    const ns = /^@([^.]+)\./.exec(t.name), tname = t.name.replace(/^@[^.]+\./, "");
    h += `<div class="eyebrow"><h2>${esc(tname)}</h2><span class="tag">table${rows ? ` · ${rows} rows` : ""}</span>${inc}<span data-help-slot="tables"></span>${addButton(ns && ns[1], tname, null)}</div>${addSlot(ns && ns[1], tname)}<div class="card stack">`;
    for (const c of t.columns) {
      const key = `${t.name}.${c.name}`;
      const open = S.open.has(key);
      h += `<div class="row" style="padding:0" data-card="${esc(key)}" data-table="${esc(t.name)}" data-column="${esc(c.name)}"><button type="button" class="col" data-col="${esc(key)}" aria-expanded="${open}">
        <span class="col-name">${esc(c.name)}${c.unit ? ` <span class="unit">${esc(c.unit)}</span>` : ""}</span><span data-spark></span>
        ${c.formula ? `<span class="formula">${esc(c.formula)}</span>` : ""}<span class="col-meta" data-meta></span></button>
        <div class="vals" data-vals ${open ? "" : "hidden"}></div>
        <div class="col-edit" ${c.formula ? `data-fslot="${esc(key)}"` : ""} ${open ? "" : "hidden"}>${c.formula ? editButton(key, "Edit the formula") : ""}${deleteButton(key)}</div></div>`;
    }
    h += `</div>`;
  }
  return h;
}
export function reportCards() {
  if (!S.report || !S.report.sections) return "";
  return S.report.sections.filter((s) => s.rows.length >= 2).map((s) =>
    `<div class="eyebrow"><h2>side by side</h2><span class="tag">forge report · swipe sideways</span></div>
    <div class="card scroll-x"><table class="report"><thead><tr><th scope="col">group</th>${s.keys.map((k) => `<th scope="col">${esc(k)}</th>`).join("")}</tr></thead><tbody>` +
    s.rows.map((r) => `<tr><th scope="row">${esc(r.group)}</th>${s.keys.map((k) => { const v = r.values[k]; return `<td class="${typeof v === "number" && v < 0 ? "neg" : ""}">${esc(fmtAt(v, `${r.group}.${k}`))}</td>`; }).join("")}</tr>`).join("") +
    `</tbody></table></div>`).join("");
}
export function pulse(card, key, sig) {
  if (!S.calc) return;
  if (S.prev[key] !== undefined && S.prev[key] !== sig) { card.classList.remove("pulse"); void card.offsetWidth; card.classList.add("pulse"); }
  S.prev[key] = sig;
}

// What the file, or the scenario applied, states this result should be (expect:, ADR-074), and whether Forge gives it: both from Forge's calculate
export function showExpected(card, path) {
  const el = $("[data-expect]", card);
  if (!el) return;
  const check = S.calc && (S.calc.expectations || []).find((e) => e.path === path);
  el.hidden = !check;
  if (!check) return;
  const stated = `${fmtAt(check.expected, path)}${check.formula ? ` (${check.formula})` : ""}`;
  el.textContent = check.met ? `As expect: states, ${stated}` : `expect: states ${stated}, and Forge gives ${fmtAt(check.got, path)}`;
  el.classList.toggle("bad", !check.met);
  card.dataset.expected = check.met ? "met" : "differs";
}

// ---------- games (ADR-068): forge game's answer, drawn ----------
// Every number here is in the answer of the `game` tool; the page only lays
// them out. A cell's payoffs and an equilibrium's chances are also kept in
// data- attributes, in full, for the screen test (tests/games.mjs).
export function gameCards() {
  const names = S.structure.games || [];
  if (!names.length) return "";
  return `<div class="eyebrow" id="games"><h2>games</h2><span class="tag">forge game · moves with the inputs</span><span data-help-slot="games"></span></div>` +
    names.map((n) => `<div class="card row game" data-game="${esc(n)}"><div data-gamebody><p class="note">Forge is working out ${esc(n)}…</p></div><div data-moves></div></div>`).join("") + templateCard(templates);
}
// A model with no game offers "add a game" once, folded, after its cards
export function addGameFold() {
  if ((S.structure.games || []).length || !templates.length) return "";
  return `<details class="inc-fold" data-addgame${S.open.has("addgame") ? " open" : ""}><summary>add a game</summary>${templateCard(templates)}</details>`;
}
export function drawGames() {
  for (const card of $$("#view-model [data-game]")) {
    const r = S.games && !S.games.error ? S.games.find((g) => g.game === card.dataset.game) : null;
    $("[data-gamebody]", card).innerHTML = (r ? (r.kind === "tournament" ? tournamentCard(r) : tableCard(r))
      : `<div class="msg bad">${esc(S.games && S.games.error ? S.games.error : S.error || "Not calculated")}</div>`) + resultsList(card.dataset.game) + (r ? gameEditor(r, S.open.has("gedit:" + r.game)) : "");
    drawMoves(card, r);
    pulse(card, "game:" + card.dataset.game, JSON.stringify(r));
  }
}
// What moves a game (ADR-076 decision 5): the input cards of the inputs
// Forge says its numbers read, here and in their own group alike. Drawn again
// only when the list changes, so that a field being typed in stays.
function drawMoves(card, r) {
  const slot = $("[data-moves]", card), byPath = new Map(allScalars().map((s) => [s.path, s]));
  const shown = (r && r.inputs ? r.inputs : []).map((p) => byPath.get(p)).filter(Boolean);
  const key = shown.map((s) => s.path).join(" ");
  if (slot.dataset.list === key) return;
  slot.dataset.list = key;
  const g = card.dataset.game;
  slot.innerHTML = shown.length ? `<details class="moves" data-movesof="${esc(g)}"${S.open.has("shut-moves:" + g) ? "" : " open"}><summary>what moves it: ${shown.length} input${shown.length === 1 ? "" : "s"}</summary><div class="stack">${scalarCards(shown, `mv-${g.replace(/[^A-Za-z0-9_-]/g, "_")}-`)}</div></details>` : "";
  // data-scalar names the one card of each scalar that the screen tests read
  for (const copy of $$("[data-scalar]", slot)) copy.removeAttribute("data-scalar");
}
// The game's results as `calculate` answers them, under the names a formula
// reads them by (stag_hunt.even_mix.me.stag), each with its value in full
// for the screen test
function resultsList(game) {
  const paths = gameResults(S.structure, S.calc).filter((p) => p.startsWith(game + "."));
  if (!paths.length) return "";
  const open = S.open.has("results:" + game);
  return `<details class="results" data-results="${esc(game)}"${open ? " open" : ""}><summary>${paths.length} results a formula can read</summary><table class="report"><tbody>` +
    paths.map((p) => { const v = valueOf(p); return `<tr data-scalar="${esc(p)}" data-value="${esc(v === undefined || v === null ? "" : String(v))}"><th scope="row" class="mono">${esc(p)}</th><td>${esc(fmt(v))}</td></tr>`; }).join("") +
    `</tbody></table></details>`;
}
