// Forge Studio's state, and what every view reads of it: the open model's
// names and the numbers Forge answered for them. It calculates nothing
// (studio/tests/no-engine.mjs); app.js and the views' modules share it.

import { call } from "./forge.js";
import { esc } from "./text.js";
import { fmt, short } from "./format.js";
import { functionsOf } from "./suggest.js";

export const $ = (s, el = document) => el.querySelector(s);
export const $$ = (s, el = document) => [...el.querySelectorAll(s)];

export const S = {
  sets: [], set: null, files: {}, main: "", title: "", version: "",
  structure: null, scenarios: null, scenarioError: null, report: null, scenario: null, calc: null, games: null,
  error: null, generation: 0, open: new Set(), prev: {}, yamlFile: "", tab: "model",
  analyze: {}, tools: {}, kinds: {}, band: null,
  // The last delete, while it can be undone (edit.js)
  undo: null,
  // The answers of a decision tree, real options, a bootstrap or a Bayesian
  // network the file holds (ADR-077); a network's nodes and what was seen
  answers: {}, bnNodes: null, evidence: {}, treeVary: null,
};

// ---------- names ----------
// A scalar's path is group.name, or name at the top level, or @ns.group.name
// in an included file.
export function split(path) {
  let ns = null, rest = path;
  const m = /^@([^.]+)\.(.*)$/.exec(path);
  if (m) [ns, rest] = [m[1], m[2]];
  const dot = rest.lastIndexOf(".");
  return { ns, group: dot < 0 ? null : rest.slice(0, dot), name: dot < 0 ? rest : rest.slice(dot + 1) };
}
export const leaf = (path) => split(path).name;
export const fileOfNs = (ns) => (ns ? (S.structure.includes.find((i) => i.as === ns) || {}).file : S.main);
export const allScalars = () => S.structure ? [...S.structure.scalars, ...S.structure.includes.flatMap((i) => i.scalars)] : [];
// The inputs an analysis can vary: numbers, not dates (ADR-060)
export const inputs = () => (S.structure ? S.structure.scalars.filter((s) => s.formula == null && s.value != null && !s.date) : []);
export const results = () => (S.structure ? S.structure.scalars.filter((s) => s.formula != null) : []);
// An uncertain input of an included file is in the answer's plan figures only (ADR-076)
export const valueOf = (path) => (!S.calc ? undefined : path in S.calc.scalars ? S.calc.scalars[path] : S.calc.at_plan && path in S.calc.at_plan ? S.calc.at_plan[path] : undefined);
// The unit the model gives a scalar or a column (null when it has none), so
// that a number is shown as a percentage by its unit first (format.js)
export function unitAt(path) {
  if (!S.structure || !path) return null;
  const entry = formulaOf(S.structure, String(path).replace(/ \(row \d+\)$/, ""));
  return entry && entry.unit ? entry.unit : null;
}
// A value with a format: is shown as Forge formats it (ADR-061); Studio adds
// no rule of its own then
export const formattedAt = (path) => (S.calc && S.calc.formatted && path in S.calc.formatted ? S.calc.formatted[path] : undefined);
export const fmtAt = (v, path) => fmt(v, leaf(String(path || "").replace(/ \(row \d+\)$/, "")), unitAt(path));
export const shortAt = (v, path) => short(v, leaf(String(path || "").replace(/ \(row \d+\)$/, "")), unitAt(path));
export const request = (extra = {}) => ({ files: S.files, main: S.main, ...extra });
export function rowLabels(table) {
  const t = S.calc && S.calc.tables[table];
  if (!t) return [];
  const n = Math.max(0, ...Object.values(t.values).map((x) => x.length));
  const dates = Object.values(t.values).find((col) => col.length === n && col.every((x) => typeof x === "string" && /^\d{4}-\d{2}-\d{2}$/.test(x)));
  return Array.from({ length: n }, (_, i) => (dates ? dates[i] : String(i + 1)));
}
// Where a formula of the model is: a scalar, or a table's column
export function formulaOf(structure, path) {
  const scalars = [...structure.scalars, ...structure.includes.flatMap((i) => i.scalars)];
  const s = scalars.find((x) => x.path === path);
  if (s) return s;
  for (const t of [...structure.tables, ...structure.includes.flatMap((i) => i.tables)]) {
    const c = t.columns.find((x) => `${t.name}.${x.name}` === path);
    if (c) return c;
  }
  return null;
}
// Forge's own function list, for the suggestions and a distribution's card
export let functionList = null;
let functionsLoading = null;
export function loadFunctions() {
  if (!functionsLoading) {
    functionsLoading = call("functions", {}).then((a) => { functionList = functionsOf(a); }).catch(() => { functionList = []; });
  }
  return functionsLoading;
}
// The templates Forge serves for "add a game" (ADR-076 decision 6)
export let templates = [];
export async function loadTemplates() { templates = await call("templates", {}).catch(() => []); }
// A box of a view shows a refusal, or that Forge is working
export const fail = (box, e) => { box.innerHTML = `<div class="msg bad">${esc(e.message)}</div>`; };
export const busy = (box, text) => { box.innerHTML = `<p class="note">${esc(text)}</p>`; };
