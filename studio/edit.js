// Changing the model on its cards: a formula edited in place, an element
// added or deleted. Forge's `edit` writes each change (ADR-075).

import { call } from "./forge.js";
import { esc } from "./text.js";
import { refusalHtml } from "./refusal.js";
import { readNumber } from "./format.js";
import { $, $$, S, leaf, allScalars, formulaOf } from "./state.js";

// What the page does after a change: write it to the YAML view, keep the
// files, calculate again, show a sheet, draw the cards again (app.js)
let page = null;
export const useEditing = (p) => { page = p; };

// ---------- editing a formula on its card (roadmap S7) ----------
// The new text is kept only when Forge accepts it: the model must validate
// (or simulate, for a model with distributions), and Forge must read back
// exactly this formula and nothing else changed. Otherwise Forge's message is
// shown and the file is as it was.
// A name with a card, which a refusal links to (studio/refusal.js)
export const isCard = (path) => !!$(`#view-model [data-card="${CSS.escape(path)}"]`);
const slotOf = (path) => $(`#view-model [data-fslot="${CSS.escape(path)}"]`);
export function openFormulaEditor(path) {
  const slot = slotOf(path), entry = formulaOf(S.structure, path);
  if (!slot || !entry) return;
  slot.dataset.before = slot.innerHTML;
  slot.classList.add("editing");
  slot.innerHTML = `<div class="fedit"><label class="lab" for="f-${esc(path)}">Formula of ${esc(path)}</label>
    <div class="suggest" data-suggest hidden aria-label="Suggestions"></div>
    <input class="txt" id="f-${esc(path)}" data-finput="${esc(path)}" value="${esc(entry.formula)}" autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck="false">
    <div class="btns"><button type="button" class="btn primary" data-fsave="${esc(path)}">Check and save</button><button type="button" class="btn" data-fcancel="${esc(path)}">Cancel</button></div>
    <div class="msg bad" data-fmsg hidden></div></div>`;
  const input = $("[data-finput]", slot);
  input.focus();
  input.setSelectionRange(input.value.length, input.value.length);
}
export function closeFormulaEditor(path) {
  const slot = slotOf(path);
  if (!slot || slot.dataset.before === undefined) return;
  slot.innerHTML = slot.dataset.before;
  delete slot.dataset.before;
  slot.classList.remove("editing");
}
export async function saveFormula(path) {
  const slot = slotOf(path);
  if (!slot) return;
  const input = $("[data-finput]", slot), msg = $("[data-fmsg]", slot), button = $("[data-fsave]", slot);
  let formula = input.value.trim();
  if (!formula.startsWith("=")) formula = "=" + formula;
  const entry = formulaOf(S.structure, path);
  if (!entry) return;
  if (formula === entry.formula) { closeFormulaEditor(path); return; }
  button.disabled = true;
  const why = await writeFormula(path, formula);
  if (why) { msg.hidden = false; msg.innerHTML = refusalHtml(why, null, isCard); button.disabled = false; }
}
// `formula` written by Forge's `edit`: the reason when it is refused, and the
// files as they were
export const writeFormula = (path, formula) => editModel([{ op: "set_formula", path, formula }]);

// A change Forge writes itself (ADR-075): `edit` answers the new text of each
// file it changed, kept only when Forge reads the model back as asked;
// otherwise why not, and the files are as they were. `applied` is called once
// the files hold the change, before Forge reads them again
export async function editModel(changes, applied) {
  let answer;
  try {
    answer = await call("edit", { files: S.files, main: S.main, changes });
  } catch (e) {
    return e.message;
  }
  S.files = { ...S.files, ...answer.files };
  for (const file of Object.keys(answer.files)) page.refreshEditor(file);
  page.save();
  applied?.();
  await page.load();
  return null;
}

// The name Forge will use for what a person typed: lower case, other
// characters dropped, then runs of spaces and dashes to one _. Kept are the
// characters Forge's names hold (is_name in src/edit/mod.rs): Unicode
// Alphabetic, which takes in the vowel signs of Devanagari, numbers and _
export function nameFor(typed) {
  return typed.toLowerCase().replace(/[^\p{Alphabetic}\p{N}_\s-]/gu, "").trim().replace(/[\s-]+/gu, "_");
}
// Why a name cannot be taken, before Forge is asked; null when it can
export function nameProblem(name) {
  if (!name) return "A name needs a letter.";
  if (/^\p{N}/u.test(name)) return `${name} starts with a digit: a name starts with a letter or _.`;
  return null;
}
// Under the name field, as it is typed: the name that will be taken, when it differs
export function showName(slot) {
  const typed = $("[data-aname]", slot).value.trim(), name = nameFor(typed), line = $("[data-aprev]", slot);
  const problem = nameProblem(name);
  line.hidden = !typed || (name === typed && !problem);
  line.textContent = problem || `Will be added as ${name}`;
}

// ---------- adding and deleting an element (roadmap S9) ----------
// Forge's `edit` writes the new lines and keeps them only when it reads back
// the model before with the one element added or gone. Otherwise its message
// is shown and the files are as they were.
export function openAddForm(button) {
  const slot = $(`[data-addslot="${CSS.escape(button.dataset.add)}"]`, $("#view-model"));
  if (!slot) return;
  if (!slot.hidden) { closeAddForm(slot); return; }
  Object.assign(slot.dataset, { ns: button.dataset.ns, group: button.dataset.group, after: button.dataset.after, kind: button.dataset.kind === "column" ? "column" : "input" });
  const where = button.dataset.group || "the top level";
  const column = button.dataset.kind === "column";
  slot.innerHTML = `<div class="fedit">
    ${column ? `<p class="note">A new column of ${esc(where)}, calculated for each row.</p>` : `<div class="chips" role="group" aria-label="Kind"><button type="button" class="chip" data-akind="input" aria-pressed="true">Input</button><button type="button" class="chip" data-akind="formula" aria-pressed="false">Formula</button></div>`}
    <div><label class="lab" for="a-name-${esc(button.dataset.add)}">Name</label><input class="txt" id="a-name-${esc(button.dataset.add)}" data-aname aria-describedby="a-prev-${esc(button.dataset.add)}" autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck="false" placeholder="new_name"><p class="note" data-aprev aria-live="polite" id="a-prev-${esc(button.dataset.add)}" hidden></p></div>
    <div data-avalue ${column ? "hidden" : ""}><label class="lab" for="a-value-${esc(button.dataset.add)}">Value</label><input class="txt" id="a-value-${esc(button.dataset.add)}" data-ainput inputmode="decimal" autocomplete="off" placeholder="0"></div>
    <div data-aformula ${column ? "" : "hidden"}><label class="lab" for="a-formula-${esc(button.dataset.add)}">Formula</label><div class="suggest" data-suggest hidden aria-label="Suggestions"></div><input class="txt" id="a-formula-${esc(button.dataset.add)}" data-aform autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck="false" placeholder="=…"></div>
    ${column ? "" : `<div><label class="lab" for="a-unit-${esc(button.dataset.add)}">Unit (optional)</label><input class="txt" id="a-unit-${esc(button.dataset.add)}" data-aunit autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck="false" placeholder="CAD, %, months…"></div>`}
    <div class="btns"><button type="button" class="btn primary" data-asave>Check and add</button><button type="button" class="btn" data-acancel>Cancel</button></div>
    <div class="msg bad" data-amsg hidden></div></div>`;
  slot.hidden = false;
  $("[data-aname]", slot).focus();
}
export function setAddKind(slot, kind) {
  slot.dataset.kind = kind;
  $$("[data-akind]", slot).forEach((b) => b.setAttribute("aria-pressed", b.dataset.akind === kind));
  $("[data-avalue]", slot).hidden = kind !== "input";
  $("[data-aformula]", slot).hidden = kind !== "formula";
}
export function closeAddForm(slot) { slot.hidden = true; slot.innerHTML = ""; }

export async function saveAdd(slot) {
  const msg = $("[data-amsg]", slot), button = $("[data-asave]", slot);
  const say = (text) => { msg.hidden = false; msg.textContent = text; };
  const { ns, group, after, kind } = slot.dataset;
  const name = nameFor($("[data-aname]", slot).value), problem = nameProblem(name);
  if (problem) { say(problem); return; }
  const prefix = `${ns ? "@" + ns + "." : ""}${group ? group + "." : ""}`;
  const path = prefix + name;
  if (formulaOf(S.structure, path) || allScalars().some((x) => x.path === path)) { say(`${path} is already in the model.`); return; }
  const unitField = $("[data-aunit]", slot), unit = unitField ? unitField.value.trim() || null : null;
  let entry;
  if (kind === "input") {
    const value = readNumber($("[data-ainput]", slot).value);
    if (value === null) { say("The value must be a number."); return; }
    entry = { kind, value, unit };
  } else {
    let formula = $("[data-aform]", slot).value.trim();
    if (!formula) { say("Write the formula."); return; }
    if (!formula.startsWith("=")) formula = "=" + formula;
    entry = { kind, formula, unit };
  }
  button.disabled = true;
  const why = await editModel([{ op: "add", path, ...(kind === "input" ? { value: entry.value } : { formula: entry.formula }), ...(entry.unit ? { unit: entry.unit } : {}), ...(!group && after ? { after } : {}) }]);
  if (why) {
    msg.hidden = false;
    msg.innerHTML = refusalHtml(why, null, isCard);
    button.disabled = false;
  }
}

export function askDelete(button) {
  const path = button.dataset.del;
  button.hidden = true;
  button.insertAdjacentHTML("afterend", `<span class="del-ask">Delete ${esc(leaf(path))}? <button type="button" class="edit-btn warn" data-delyes="${esc(path)}">Delete</button><button type="button" class="edit-btn" data-delno>Keep</button></span>`);
}
export async function deleteElement(path) {
  const before = { ...S.files };
  const why = await editModel([{ op: "delete", path }], () => {
    S.undo = { path, before, after: JSON.stringify(S.files) };
    showUndo();
  });
  if (why) {
    page.openSheet("Not deleted", refusalHtml(why, path, isCard));
    page.redraw();
  }
}
// The last delete can be undone while the files are as it left them: any later
// change takes the offer away, so an undo never throws one away
export function showUndo() {
  if (S.undo && JSON.stringify(S.files) !== S.undo.after) S.undo = null;
  const bar = $("#undo"), text = S.undo ? `Deleted ${S.undo.path}.` : "";
  bar.hidden = !S.undo;
  if (bar.dataset.text === text) return; // left as it is: a tap on Undo is not lost
  bar.dataset.text = text;
  bar.innerHTML = S.undo ? `<span>${esc(text)}</span><button type="button" class="btn" data-undo>Undo</button><button type="button" class="undo-close" data-undoclose aria-label="Dismiss">✕</button>` : "";
}
export function dismissUndo() { S.undo = null; showUndo(); }
export async function undoDelete() {
  showUndo();
  if (!S.undo) return;
  S.files = S.undo.before;
  S.undo = null;
  showUndo();
  for (const file of Object.keys(S.files)) page.refreshEditor(file);
  page.save();
  await page.load();
}
