// The analyses that are models of their own (ADR-077), in a headless browser:
// every file of every example set whose sections Forge's `model` names as a
// decision tree, real options, a bootstrap or a Bayesian network opens on a
// card drawn from its tool's answer, not on an empty page:
//
// - every number on the card is the tool's, at the place in the answer the
//   card says it shows (a JSON pointer), in full;
// - each card shows its main figures: a tree's expected value and best
//   choice, the value with the options and without, the estimate and each
//   interval, every state of every node of a network;
// - on a network, a state tapped is evidence: the chances are then the
//   tool's given that state, and a second tap takes it back;
// - on a tree, a chance tapped is varied (ADR-084): the switches are the
//   tool's with `vary`, and a second tap takes them back; settlement.yaml,
//   opened from a link, gives refusing above 65.38% (85/130, the file's own
//   working), and a chance with no other branch to give way says why and
//   keeps the tree;
// - in a scenario chosen on the Model view the card is drawn from the tool's
//   answer in that scenario, and expected_loss.yaml's recession gives the
//   file's own working by hand (865/1254);
// - no card makes the page scroll sideways at 390 px.
//
//   node studio/tests/analyses.mjs <built Studio dir or address>

import { createServer } from "node:http";
import { readFileSync, existsSync, statSync } from "node:fs";
import { join, extname, resolve } from "node:path";
import { chromium } from "playwright";

const [where] = process.argv.slice(2);
const remote = /^https?:/.test(where);
const dir = resolve(where);
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".wasm": "application/wasm" };
const server = createServer((req, res) => {
  let file = join(dir, decodeURIComponent(new URL(req.url, "http://x").pathname));
  if (existsSync(file) && statSync(file).isDirectory()) file = join(file, "index.html");
  if (!file.startsWith(dir) || !existsSync(file)) { res.writeHead(404); res.end(); return; }
  res.writeHead(200, { "content-type": TYPES[extname(file)] || "application/octet-stream" });
  res.end(readFileSync(file));
});
if (!remote) await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = remote ? where.replace(/\/$/, "") : `http://127.0.0.1:${server.address().port}`;

const browser = await chromium.launch();
const failures = [];
const fail = (m) => failures.push(m);
const TOOLS = { decision_tree: "decision_tree", real_options: "real_options", bootstrap: "bootstrap", bayesian_network: "bayesian" };
// The pointers a card must show, by section
const MUST = {
  decision_tree: ["/root_expected_value", "/risk_profile/probability_positive"],
  real_options: ["/project_value_with_options", "/traditional_npv"],
  bootstrap: ["/original_estimate", "/confidence_intervals/0/lower", "/confidence_intervals/0/upper"],
  bayesian_network: [],
};
const at = (answer, pointer) => pointer.split("/").slice(1).reduce((o, k) => (o == null ? o : o[k.replace(/~1/g, "/").replace(/~0/g, "~")]), answer);

// A page of its own (a browser context with nothing stored): a link then
// opens without asking to replace the person's files (ADR-080)
async function newPage() {
  const p = await browser.newPage({ viewport: { width: 390, height: 844 } });
  await p.addInitScript(() => localStorage.setItem("forge-studio-welcome-seen", "1"));
  p.on("pageerror", (e) => fail(`page error: ${e.message}`));
  return p;
}
let page = await newPage();
await page.goto(`${base}/`);
await page.waitForFunction(() => document.body.dataset.state === "ready", null, { timeout: 120000 });

// Every file of every set whose sections are one of these, by Forge's `model`
const found = await page.evaluate(async (tools) => {
  const { call } = await import("./forge.js");
  const sets = await (await fetch("examples.json")).json();
  const list = [];
  for (const set of sets) {
    for (const file of Object.keys(set.files)) {
      const m = await call("model", { files: set.files, main: file }).catch(() => null);
      for (const section of m ? m.analyses.filter((a) => a in tools) : []) list.push({ set: set.id, file, section, files: set.files });
    }
  }
  return list;
}, TOOLS);
if (!found.some((f) => f.file === "expected_loss.yaml")) fail("no example set has a network with scenarios (expected_loss.yaml)");
if (found.length < 9) fail(`only ${found.length} analysis files found in the example sets`);

// The numbers on a card against the tool's answer
async function compare(label, answer, section) {
  const shown = await page.$$eval("[data-analysis] [data-num]", (els) => els.map((e) => [e.dataset.num, e.dataset.value]));
  if (!shown.length) fail(`${label}: the card shows no number`);
  for (const [pointer, value] of shown) {
    const want = at(answer, pointer);
    if (String(want) !== value) fail(`${label}: ${pointer} shows ${value}, Forge answers ${want}`);
  }
  for (const pointer of MUST[section]) if (!shown.some(([p]) => p === pointer)) fail(`${label}: the card does not show ${pointer}`);
  return shown.length;
}
const answer = (item, extra = {}) => page.evaluate(async ({ item, tool, extra }) => {
  const { call } = await import("./forge.js");
  return call(tool, { files: item.files, main: item.file, ...extra });
}, { item, tool: TOOLS[item.section], extra });
const drawn = () => page.waitForFunction(() => document.body.dataset.state === "ready" && document.querySelector("[data-analysis] [data-num], [data-analysis] .msg.bad"), null, { timeout: 120000 });

let numbers = 0, evidence = 0, scenarioRuns = 0, varied = 0;
const ready = async (click) => {
  const g = Number(await page.evaluate(() => document.body.dataset.generation));
  await click();
  await page.waitForFunction((n) => Number(document.body.dataset.generation) > n && document.body.dataset.state === "ready", g, { timeout: 60000 });
};
// A tree's first chance tapped: the tool's switches, then tapped again, none
async function varyTree(label, item) {
  const chips = await page.$$eval("[data-vary]", (els) => els.map((e) => e.dataset.vary));
  if (!chips.length) { fail(`${label}: the tree offers no chance to vary`); return null; }
  await ready(() => page.click(`[data-vary="${chips[0]}"]`));
  const answered = await answer(item, { vary: chips[0] }).catch((e) => fail(`${label}: Forge cannot vary ${chips[0]}: ${e.message}`));
  if (!answered) return null;
  numbers += await compare(`${label} varying ${chips[0]}`, answered, item.section);
  if ((await page.getAttribute(`[data-vary="${chips[0]}"]`, "aria-pressed")) !== "true") fail(`${label}: ${chips[0]} is not pressed once tapped`);
  const rows = await page.$$eval("[data-switch]", (els) => els.map((e) => e.dataset.switch));
  if (JSON.stringify(rows) !== JSON.stringify(answered.vary.switches.map((w) => w.decision))) fail(`${label}: the switches shown are ${rows.join(", ")}, not Forge's`);
  if (!answered.vary.switches.length && !(await page.$("[data-vary-none]"))) fail(`${label}: no switch, and the card does not say so`);
  await ready(() => page.click(`[data-vary="${chips[0]}"]`));
  if (await page.$("[data-switch], [data-vary-none]")) fail(`${label}: the switches stay once ${chips[0]} is tapped again`);
  varied++;
  return answered;
}
for (const item of found) {
  const label = `${item.set}/${item.file}`;
  await page.goto(`${base}/?example=${item.set}&model=${item.file}`);
  try { await drawn(); } catch (e) { fail(`${label}: no card was drawn`); continue; }
  const bad = await page.$("[data-analysis] .msg.bad");
  if (bad) { fail(`${label}: ${await bad.textContent()}`); continue; }
  numbers += await compare(label, await answer(item), item.section);
  const wide = await page.evaluate(() => document.documentElement.scrollWidth);
  if (wide > 390) fail(`${label}: at 390 px the card makes the page ${wide} px wide`);
  if (item.section === "decision_tree") await varyTree(label, item);
  if (item.section !== "bayesian_network") continue;
  // Every state of every node, then one seen, then taken back
  const plain = await answer(item);
  const states = await page.$$eval("[data-ev]", (els) => els.map((e) => `${e.dataset.ev}=${e.dataset.state}`));
  const all = Object.values(plain.queries).flatMap((q) => q.states.map((s) => `${q.name}=${s}`));
  if (JSON.stringify([...states].sort()) !== JSON.stringify([...all].sort())) fail(`${label}: the states on screen are ${states.join(", ")}, not ${all.join(", ")}`);
  const [node, state] = states[0].split("=");
  let before = Number(await page.evaluate(() => document.body.dataset.generation));
  await page.click(`[data-ev="${node}"][data-state="${state}"]`);
  await page.waitForFunction((g) => Number(document.body.dataset.generation) > g && document.body.dataset.state === "ready", before, { timeout: 60000 });
  const given = await answer(item, { evidence: [`${node}=${state}`] });
  numbers += await compare(`${label} given ${node}=${state}`, given, item.section);
  if ((await page.getAttribute(`[data-ev="${node}"][data-state="${state}"]`, "aria-pressed")) !== "true") fail(`${label}: ${node}=${state} is not pressed once seen`);
  if (await page.$(`[data-node="${node}"] [data-num]`)) fail(`${label}: ${node}, seen, still shows chances`);
  before = Number(await page.evaluate(() => document.body.dataset.generation));
  await page.click(`[data-ev="${node}"][data-state="${state}"]`);
  await page.waitForFunction((g) => Number(document.body.dataset.generation) > g && document.body.dataset.state === "ready", before, { timeout: 60000 });
  numbers += await compare(`${label} with nothing seen again`, plain, item.section);
  evidence++;
  // In a scenario the model has: the chances are the tool's in that scenario, not the plan's
  const scenarios = await page.evaluate(async (item) => (await (await import("./forge.js")).call("model", { files: item.files, main: item.file })).scenarios, item);
  for (const name of scenarios) {
    const move = async (click) => {
      const g = Number(await page.evaluate(() => document.body.dataset.generation));
      await click();
      await page.waitForFunction((n) => Number(document.body.dataset.generation) > n && document.body.dataset.state === "ready", g, { timeout: 60000 });
    };
    await move(() => page.click(`[data-scn="${name}"]`));
    const where = `${label} in ${name}`;
    if (!(await page.$(`[data-bn-scenario="${name}"]`))) fail(`${where}: the card does not say the scenario`);
    const inScenario = await answer(item, { scenario: name });
    numbers += await compare(where, inScenario, item.section);
    await move(() => page.click(`[data-ev="${node}"][data-state="${state}"]`));
    const seen = await answer(item, { scenario: name, evidence: [`${node}=${state}`] });
    numbers += await compare(`${where} given ${node}=${state}`, seen, item.section);
    if (JSON.stringify(seen.queries) === JSON.stringify(given.queries) && JSON.stringify(inScenario.queries) === JSON.stringify(plain.queries)) fail(`${where}: Forge answers as in the plan`);
    // expected_loss.yaml, in the recession, by Bayes' rule by hand: 0.0865 / 0.1254 (the file's own working)
    if (item.file === "expected_loss.yaml" && name === "recession") {
      await move(() => page.click(`[data-ev="${node}"][data-state="${state}"]`));
      await move(() => page.click('[data-ev="default"][data-state="yes"]'));
      const shown = Number(await page.getAttribute('[data-node="economy"] [data-num="/queries/economy/probabilities/2"]', "data-value"));
      if (Math.abs(shown - 865 / 1254) > 1e-9) fail(`${where}: the bad year given a default shows ${shown}, by hand 865/1254`);
      await move(() => page.click('[data-ev="default"][data-state="yes"]'));
    } else await move(() => page.click(`[data-ev="${node}"][data-state="${state}"]`));
    await move(() => page.click('[data-scn=""]'));
    if (await page.$("[data-bn-scenario]")) fail(`${label}: the plan still says a scenario`);
    numbers += await compare(`${label} back at the plan`, plain, item.section);
    scenarioRuns++;
  }
}

// settlement.yaml, which no set has, from a link: refusing the offer pays
// above 85/130 of a win, where the choice at the root changes
const settlement = readFileSync(new URL("../../examples/questions/settlement.yaml", import.meta.url), "utf8");
const linked = { set: "link", file: "settlement.yaml", section: "decision_tree", files: { "settlement.yaml": settlement } };
await page.close();
page = await newPage();
await page.goto(`${base}/#name=settlement.yaml&yaml=${encodeURIComponent(settlement)}`);
await drawn();
await ready(() => page.click('[data-vary="verdict.win"]'));
numbers += await compare("settlement.yaml varying verdict.win", await answer(linked, { vary: "verdict.win" }), "decision_tree");
const root = await page.$('[data-switch="root"] [data-num]');
const rootAt = root ? Number(await root.getAttribute("data-value")) : NaN;
if (!(Math.abs(rootAt - 85 / 130) < 1e-12)) fail(`settlement.yaml: the root's choice changes at ${rootAt}, by hand 85/130`);
if (!root || (await root.textContent()) !== "65.38%") fail(`settlement.yaml: the root's switch shows ${root && (await root.textContent())}, not 65.38%`);
// The chance tapped renamed in the editor: the tree is drawn, not an error
await page.click('.tab[data-tab="yaml"]');
await page.locator("#yaml-editor").fill(settlement.replace("\n        win:\n", "\n        won:\n"));
await page.locator("#yaml-editor").dispatchEvent("input");
await ready(() => page.click("#yaml-apply"));
await page.click('.tab[data-tab="model"]');
if (await page.$("[data-analysis] .msg.bad, [data-switch]")) fail("settlement.yaml: once verdict.win is renamed, the card still asks to vary it");
if (!(await page.$('[data-vary="verdict.won"][aria-pressed="false"]'))) fail("settlement.yaml: the renamed chance is not offered, unpressed");
// A chance whose node has no other branch with a chance to give way
const sure = "_forge_version: \"5.1.0\"\ndecision_tree:\n  name: Sure\n  root:\n    type: decision\n    name: Go\n    branches:\n      go:\n        next: luck\n      stay:\n        value: 1\n  nodes:\n    luck:\n      type: chance\n      name: Luck\n      branches:\n        good:\n          probability: 1\n          value: 2\n        bad:\n          probability: 0\n          value: 0\n";
await page.close();
page = await newPage();
await page.goto(`${base}/#name=sure.yaml&yaml=${encodeURIComponent(sure)}`);
await drawn();
await ready(() => page.click('[data-vary="luck.good"]'));
const why = await page.$("[data-analysis] .msg.bad");
const said = why ? await why.textContent() : "";
if (!said.includes("no other branch") || said.includes("--vary")) fail(`sure.yaml: varying luck.good says "${said}", not why it cannot, in Studio's words`);
if (!(await page.$('[data-analysis] [data-num="/root_expected_value"]'))) fail("sure.yaml: the tree is gone once a chance cannot be varied");
if ((await page.getAttribute('[data-vary="luck.bad"]', "aria-pressed")) !== "false") fail("sure.yaml: the other chance cannot be tapped");

// A tie region: two ways in (early, late) worth the same from 20% to 50% of v.win
// (by hand: early is 4 up to 0.2, late 20 p from there, and 40 p - 10 past 0.5; so at
// 0.199 early 4 and late 3.98, at 0.501 early 10.02 and late 10.04)
const tie = "_forge_version: \"5.1.0\"\ndecision_tree:\n  name: Tie\n  root:\n    type: decision\n    name: Choose\n    branches:\n      b_early: {next: early}\n      a_late: {next: late}\n  nodes:\n    early:\n      type: decision\n      name: Early\n      branches:\n        sure: {value: 4}\n        half: {next: half}\n    late:\n      type: decision\n      name: Late\n      branches:\n        sure: {value: 2}\n        half: {next: half}\n        full: {next: v, cost: 10}\n    half:\n      type: chance\n      name: Half\n      branches:\n        rides: {probability: 0.5, next: v}\n        nothing: {probability: 0.5, value: 0}\n    v:\n      type: chance\n      name: V\n      branches:\n        win: {probability: 0.5, value: 40}\n        lose: {probability: 0.5, value: 0}\n";
await page.close();
page = await newPage();
await page.goto(`${base}/#name=tie.yaml&yaml=${encodeURIComponent(tie)}`);
await drawn();
await ready(() => page.click('[data-vary="v.win"]'));
const tied = await answer({ set: "link", file: "tie.yaml", section: "decision_tree", files: { "tie.yaml": tie } }, { vary: "v.win" });
numbers += await compare("tie.yaml varying v.win", tied, "decision_tree");
const at0 = tied.vary.switches.findIndex((w) => w.decision === "root");
const tieRow = await page.$('[data-switch="root"]');
const tieText = tieRow ? await tieRow.textContent() : "";
const figure = async (pointer) => Number(await page.getAttribute(`[data-switch="root"] [data-num="${pointer}"]`, "data-value"));
if (!tieText.includes("(worth the same) up to 50.00%")) fail(`tie.yaml: the root's row says "${tieText}", not a tie up to 50.00%`);
for (const [pointer, by] of [["at", 0.2], ["tied_to", 0.5], ["before/probability", 0.199], ["before/below", 4], ["before/above", 3.98], ["after/probability", 0.501], ["after/below", 10.02], ["after/above", 10.04]]) {
  const shown = await figure(`/vary/switches/${at0}/${pointer}`);
  if (!(Math.abs(shown - by) < 1e-6)) fail(`tie.yaml: the root's ${pointer} is ${shown}, by hand ${by}`);
}
varied++;

await browser.close();
if (!remote) server.close();
if (failures.length) {
  console.error(`${failures.length} problems:\n` + failures.join("\n"));
  process.exit(1);
}
console.log(`Analyses: ${found.length} files of the example sets open on a card drawn from their tool (${[...new Set(found.map((f) => f.section))].join(", ")}), ${numbers} numbers each Forge's, and on ${evidence} Bayesian networks a state tapped is evidence, and tapped again is not, and in ${scenarioRuns} scenarios of them the chances are the tool's in that scenario; on ${varied} trees a chance tapped gives Forge's switches, and settlement.yaml's root changes at 85/130.`);
