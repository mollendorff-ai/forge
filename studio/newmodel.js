// A model of one's own (roadmap F-STUDIO-NEW-MODEL): the person names a group
// and its first input, and the page opens a model with that one line. Forge's
// `edit` cannot add to a model with nothing in it, so the model starts with
// one input; the Add form then opens on the group for the next. The page
// writes only these three lines, and Forge reads them back like any file.

import { readNumber } from "./format.js";
import { nameFor, nameProblem } from "./edit.js";

// The format a new model is written in: the one the starter example uses
export const NEW_FORMAT = "5.1.0";

// The button of the welcome card and of Files
export const newModelButton = `<button type="button" class="btn" data-newmodel>New model</button>`;

// The form, in the sheet
export const newModelForm = () => `<form class="fedit" data-newmodel-form>
  <p class="note">A model of your own, calculated here. Name a group and its first input; then Add gives it more inputs and formulas.</p>
  <div><label class="lab" for="nm-group">Group</label><input class="txt" id="nm-group" data-nm-group value="plan" autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck="false"></div>
  <div><label class="lab" for="nm-name">First input</label><input class="txt" id="nm-name" data-nm-name autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck="false" placeholder="price"></div>
  <div><label class="lab" for="nm-value">Value</label><input class="txt" id="nm-value" data-nm-value inputmode="decimal" autocomplete="off" placeholder="0"></div>
  <div class="btns"><button type="submit" class="btn primary">Create</button></div>
  <div class="msg bad" data-nm-msg hidden></div></form>`;

// What the form holds: { group, text } for the model's file, or { problem }
export function newModelOf(form) {
  const group = nameFor(form.querySelector("[data-nm-group]").value), name = nameFor(form.querySelector("[data-nm-name]").value);
  const value = readNumber(form.querySelector("[data-nm-value]").value);
  const problem = nameProblem(group) || nameProblem(name) || (value === null ? "The value must be a number." : null);
  if (problem) return { problem };
  return { group, text: `_forge_version: "${NEW_FORMAT}"\n${group}:\n  ${name}: ${value}\n` };
}
export const showProblem = (form, problem) => { const m = form.querySelector("[data-nm-msg]"); m.hidden = false; m.textContent = problem; };
export const MODEL_FILE = "my_model.yaml";
