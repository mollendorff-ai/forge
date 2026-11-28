// What is surprising (ADR-082), on Studio's Analyze view, in a headless
// browser: the card runs the `insights` tool on the open model and draws its
// answer, adding nothing of its own.
//
// - on the bagel set's simulated shop, its price war and its first month,
//   every finding on the card is the tool's, in the tool's order, with its
//   check's heading, its sentence and its command as the tool gives them;
//   every count of what was checked is the tool's, and so is every input or
//   output it did not check;
// - the simulated shop names the price within 10% of break-even (15.97
//   against 16) and the mean far below the plan (-15,925.94 against 786.32);
//   the price war names the equilibrium both shops would leave together
//   (19,188.94 each against 21,489.38) and the one loyal regulars move;
//   the first month gives no finding, and says so;
// - one run at a time; the answer stays when Analyze is drawn again, and a
//   price typed on the Model view makes it say it is out of date; the next
//   is from the files as they are now, not as they were opened;
// - the Tools tab runs forge_insights here and shows the tool's answer whole;
// - the card does not make the page scroll sideways at 390 px.
//
//   node studio/tests/insights.mjs <built Studio dir or address>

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
const HEADINGS = { near_break_even: "Near break-even", near_turning_point: "Near a turning point", mean_is_not_plan: "The mean is not the plan", borrowed_sign: "A driver's sign is borrowed", game_equilibrium: "A game's equilibrium" };

const page = await browser.newPage({ viewport: { width: 390, height: 844 } });
await page.addInitScript(() => localStorage.setItem("forge-studio-welcome-seen", "1"));
page.on("pageerror", (e) => fail(`page error: ${e.message}`));
const ready = () => page.waitForFunction(() => document.body.dataset.state === "ready", null, { timeout: 120000 });

// The tool's answer for the files as Studio holds them now
// (what it saved once edited, or the set's files as opened)
let opened = null;
const direct = () => page.evaluate(async (model) => {
  const { call } = await import("./forge.js");
  const saved = JSON.parse(localStorage.getItem("forge-studio-v3"));
  if (saved && saved.main === model) return call("insights", { files: saved.files, main: saved.main });
  const set = (await (await fetch("examples.json")).json()).find((x) => x.id === "bagel");
  return call("insights", { files: set.files, main: model });
}, opened);
// Run the card and read what it shows
async function card() {
  await page.click('.tab[data-tab="analyze"]');
  // One run at a time: the button is off from the tap until the answer comes
  if (!(await page.evaluate(() => { document.querySelector("#ins-run").click(); return document.querySelector("#ins-run").disabled; }))) fail("the button can start a second run while one is going");
  await page.waitForFunction(() => document.querySelector("#ins-box [data-checked], #ins-box .msg.bad"), null, { timeout: 180000 });
  return page.evaluate(() => {
    const box = document.querySelector("#ins-box");
    const bad = box.querySelector(".msg.bad");
    return {
      error: bad ? bad.textContent : null,
      findings: [...box.querySelectorAll("[data-finding]")].map((f) => ({ check: f.dataset.check, heading: f.querySelector(".sub").textContent, says: f.querySelector("[data-says]").textContent, command: f.querySelector("[data-command]").textContent })),
      counts: Object.fromEntries([...box.querySelectorAll("[data-num]")].map((n) => [n.dataset.num.replace("/checked/", ""), n.dataset.value])),
      notChecked: [...box.querySelectorAll("[data-not-checked]")].map((n) => n.dataset.notChecked),
      none: !!box.querySelector("[data-no-finding]"),
      stale: !!box.querySelector("[data-stale]"),
      wide: document.documentElement.scrollWidth,
    };
  });
}
// The card against the tool's answer; what it shows, for the checks by name
async function compare(label) {
  const shown = await card(), answer = await direct();
  if (shown.error) { fail(`${label}: ${shown.error}`); return shown; }
  if (shown.findings.length !== answer.findings.length) fail(`${label}: ${shown.findings.length} findings on the card, the tool has ${answer.findings.length}`);
  answer.findings.forEach((f, i) => {
    const s = shown.findings[i] || {};
    if (s.check !== f.check || s.heading !== HEADINGS[f.check]) fail(`${label}: finding ${i + 1} is headed ${s.heading} (${s.check}), the tool's is ${f.check}`);
    if (s.says !== f.says) fail(`${label}: finding ${i + 1} says "${s.says}", the tool "${f.says}"`);
    if (s.command !== f.command) fail(`${label}: finding ${i + 1}'s command is "${s.command}", the tool's "${f.command}"`);
  });
  for (const k of ["inputs", "outputs", "calculations", "runs"]) if (shown.counts[k] !== String(answer.checked[k])) fail(`${label}: ${k} checked shows ${shown.counts[k]}, the tool ${answer.checked[k]}`);
  const not = answer.not_checked.map((n) => n.name);
  if (JSON.stringify(shown.notChecked) !== JSON.stringify(not)) fail(`${label}: not checked shows ${shown.notChecked.join(", ")}, the tool ${not.join(", ")}`);
  if (shown.none !== (answer.findings.length === 0)) fail(`${label}: the card says no finding: ${shown.none}, with ${answer.findings.length} from the tool`);
  if (shown.stale) fail(`${label}: an answer just given says the model has changed since`);
  if (shown.wide > 390) fail(`${label}: at 390 px the card makes the page ${shown.wide} px wide`);
  return shown;
}
const open = async (model) => { opened = model; await page.goto(`${base}/?example=bagel&model=${model}`); await ready(); };
const says = (shown, check) => shown.findings.filter((f) => f.check === check).map((f) => f.says).join(" | ");

await open("bagel_simulate.yaml");
let shown = await compare("bagel_simulate.yaml");
if (!/price_per_dozen at 15\.97 against 16/.test(says(shown, "near_break_even"))) fail(`bagel_simulate.yaml: no price within 10% of break-even: ${says(shown, "near_break_even")}`);
if (!/year\.profit averages -15,925\.94 over 5000 runs against 786\.32/.test(says(shown, "mean_is_not_plan"))) fail(`bagel_simulate.yaml: no mean far below the plan: ${says(shown, "mean_is_not_plan")}`);
if (!shown.notChecked.includes("months.profit")) fail("bagel_simulate.yaml: months.profit is not listed as not checked");
// Drawn again (the Model view and back), the card keeps its answer
await page.click('.tab[data-tab="model"]');
await page.click('.tab[data-tab="analyze"]');
if (!(await page.$("#ins-box [data-checked]")) || (await page.$("#ins-box [data-stale]"))) fail("bagel_simulate.yaml: the answer is gone, or out of date, once Analyze is drawn again");

await open("price_war.yaml");
shown = await compare("price_war.yaml");
const game = says(shown, "game_equilibrium");
if (!/both cut \(19,188\.94 each\).*both hold \(21,489\.38 each\): they would all rather leave it together/.test(game)) fail(`price_war.yaml: no equilibrium both would leave: ${game}`);
if (!/Under scenario loyal_regulars/.test(game)) fail(`price_war.yaml: loyal regulars do not move the equilibrium: ${game}`);
if (!shown.findings.some((f) => f.command === "forge game price_war.yaml --game price_war -o price_war.json")) fail("price_war.yaml: no finding carries the game's command");

await open("first_month.yaml");
shown = await compare("first_month.yaml");
if (!shown.none || shown.findings.length) fail(`first_month.yaml: ${shown.findings.length} findings, and the card ${shown.none ? "says" : "does not say"} there is none`);

// The Tools tab runs forge_insights here, whole
await open("price_war.yaml");
await page.click('.tab[data-tab="mcp"]');
await page.click('[data-tool="insights"]');
await page.click('[data-run="insights"]');
await page.waitForFunction(() => /<pre|msg bad/.test(document.querySelector('[data-out="insights"]').innerHTML), null, { timeout: 180000 });
{
  const text = await page.textContent('[data-out="insights"] pre');
  let tool = null;
  try { tool = JSON.parse(text); } catch (e) { fail(`the Tools tab's forge_insights answer is not whole JSON: ${text.slice(0, 200)}`); }
  if (tool && JSON.stringify(tool) !== JSON.stringify(await direct())) fail("the Tools tab's forge_insights answer is not the tool's answer");
}

// A price typed on the Model view: the answer before it says it is out of
// date, and the next is from the price typed
await open("bagel.yaml");
await compare("bagel.yaml");
await page.click('.tab[data-tab="model"]');
const before = await page.evaluate(() => Number(document.body.dataset.generation));
await page.fill('[data-input="assumptions.price_per_dozen"]', "17");
await page.waitForFunction((g) => Number(document.body.dataset.generation) > g && document.body.dataset.state === "ready", before, { timeout: 60000 });
await page.click('.tab[data-tab="analyze"]');
if (!(await page.$("#ins-box [data-stale]")) || !(await page.$("#ins-box [data-checked]"))) fail("bagel.yaml at 17 a dozen: the answer from 16 does not say the model has changed since");
shown = await compare("bagel.yaml at 17 a dozen");
const price = (await direct()).findings.flatMap((f) => f.figures.inputs || []).find((x) => x.input === "assumptions.price_per_dozen");
if (!price || price.plan !== 17) fail(`bagel.yaml at 17 a dozen: the break-even is found from a price of ${price && price.plan}, not 17`);
if (/price_per_dozen at [\d.]+ against 16\b/.test(says(shown, "near_break_even"))) fail(`bagel.yaml at 17 a dozen: the card still reads the price as 16: ${says(shown, "near_break_even")}`);

await browser.close();
if (!remote) server.close();
if (failures.length) {
  console.error(`${failures.length} problems:\n` + failures.join("\n"));
  process.exit(1);
}
console.log("Insights: on the simulated bagel shop, its price war and its first month, every finding on the Analyze card is the tool's, in its order, with its sentence and its command; every count and every input not checked is the tool's; an answer stays when the view is drawn again and says when it is out of date; a price typed is in the next; and the Tools tab's forge_insights answers the same.");
