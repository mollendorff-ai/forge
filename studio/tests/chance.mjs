// "How likely" on Forge Studio (F-STUDIO-THRESHOLD), in a headless browser
// at 390 px, on the starter with plan.units_per_month made uncertain:
//
// - under plan.profit's range, "below 1,500" gives 23.64%, the chance
//   `forge simulate starter.yaml -n 5000 --seed 7` gives with the threshold
//   `plan.profit < 1500` (forge-wasm's native test checks the same against
//   the file on disk), and the file is not changed by asking;
// - Analyze's simulation, 5000 runs and seed 7, gives the same, and "above"
//   gives Forge's own answer for the files with that threshold;
// - an answer the model has changed since is not offered to keep;
// - Keep it writes thresholds: ["< 1500"] under plan.profit's output, and
//   the range shows it; asked again, the model asks it already;
// - an empty figure is asked for.
//
//   node studio/tests/chance.mjs <built Studio dir or address>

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

const COMMAND_LINE = 0.2364; // forge simulate's P(plan.profit < 1500), 5000 runs, seed 7
const browser = await chromium.launch();
const failures = [];
const fail = (m) => failures.push(m);
const page = await browser.newPage({ viewport: { width: 390, height: 844 } });
page.on("pageerror", (e) => fail(e.message));
await page.goto(`${base}/?example=starter&model=starter.yaml`);
await page.waitForFunction(() => document.body.dataset.state !== "loading", null, { timeout: 120000 });

const generation = async () => Number(await page.evaluate(() => document.body.dataset.generation));
const banded = () => page.waitForFunction(() => document.body.dataset.state !== "loading" && document.body.dataset.band === "ready", null, { timeout: 180000 });
const file = () => page.evaluate(() => JSON.parse(localStorage.getItem("forge-studio-v3")).files["starter.yaml"]);
async function changed(click) {
  const g = await generation();
  await click();
  await page.waitForFunction((n) => Number(document.body.dataset.generation) > n, g, { timeout: 60000 });
  await banded();
}
// The chance a form shows after asking, or its message
async function asked(form, sign, figure) {
  await page.selectOption(`${form} [data-chance-sign]`, sign);
  await page.fill(`${form} [data-chance-figure]`, figure);
  await page.click(`${form} [data-chance-ask]`);
  await page.waitForFunction((f) => { const b = document.querySelector(`${f} [data-chance-says]`); return b && !/running/.test(b.textContent) && b.textContent.trim(); }, form, { timeout: 120000 });
  return page.evaluate((f) => {
    const b = document.querySelector(`${f} [data-chance]`);
    return b ? Number(b.dataset.chance) : document.querySelector(`${f} [data-chance-says]`).textContent.trim();
  }, form);
}

await changed(() => page.click('[data-uncertain="plan.units_per_month"]'));
const made = await file();

// F-STUDIO-WORDS: the card stays where its line is (second, after price), and a
// result that does not vary shows no range
const order = await page.$$eval('[data-card^="plan."]', (els) => els.map((e) => e.dataset.card).slice(0, 2));
if (order.join() !== "plan.price,plan.units_per_month") fail(`Make uncertain moved the card: the plan starts ${order.join(", ")}`);
await page.waitForSelector('[data-band="totals.revenue"]', { state: "attached", timeout: 60000 });
const constant = await page.$$eval('[data-band="totals.revenue"] .band-track, [data-band="totals.revenue"] .band-ends', (els) => els.length);
if (constant) fail("totals.revenue does not vary, and still shows a range");

// On the card: the model's own runs and seed (make_uncertain wrote 5000 and 7)
const card = '[data-card="plan.profit"] details[data-chance-of="plan.profit"]';
await page.click(`${card} > summary`);
let got = await asked(card, "<", "1,500");
if (got !== COMMAND_LINE) fail(`the card gives ${got} for plan.profit below 1,500, not forge simulate's ${COMMAND_LINE}`);
if ((await file()) !== made) fail("asking changed the file");
if ((await asked(card, "<", "")) !== "Type the figure.") fail("an empty figure is not asked for");

const headings = await page.evaluate(() => { document.querySelector('.tab[data-tab="analyze"]').click(); return [...document.querySelectorAll("#view-analyze .eyebrow")].map((e) => e.textContent.trim()); });
if (!headings.length || headings.some((h) => /^forge/i.test(h))) fail(`an Analyze heading starts with Forge: ${headings.join(" | ")}`);

// Analyze: its runs and seed, the same chance; above, Forge's own answer
await page.click('.tab[data-tab="analyze"]');
await page.click("#sim-run");
await page.waitForSelector("#sim-out", { timeout: 120000 });
await page.selectOption("#sim-out", "plan.profit");
const analyze = '#sim-box [data-chance-of="plan.profit"]';
got = await asked(analyze, "<", "1500");
if (got !== COMMAND_LINE) fail(`Analyze gives ${got} for plan.profit below 1500, not forge simulate's ${COMMAND_LINE}`);
const forge = await page.evaluate(async () => {
  const { call } = await import("./forge.js");
  const set = JSON.parse(localStorage.getItem("forge-studio-v3")).files;
  const { files } = await call("edit", { files: set, main: "starter.yaml", changes: [{ op: "add_threshold", path: "plan.profit", value: "> 2000" }] });
  const r = await call("simulate", { files: { ...set, ...files }, main: "starter.yaml", iterations: 5000, seed: 7, decision: false });
  return r.monte_carlo_results.outputs["plan.profit"].thresholds["> 2000"];
});
got = await asked(analyze, ">", "2000");
if (got !== forge) fail(`Analyze gives ${got} for plan.profit above 2000, Forge ${forge}`);

// An answer the model has changed since is not offered to keep
await asked(analyze, "<", "1500");
await page.click('.tab[data-tab="model"]');
await changed(() => page.fill('[data-input="plan.price"]', "41"));
await page.click('.tab[data-tab="analyze"]');
if (await page.$("#view-analyze [data-chance-keep]")) fail("Analyze still offers to keep an answer the model has changed since");
const cardSays = await page.textContent(`${card} [data-chance-says]`);
if (cardSays.trim()) fail(`the card still shows an answer the model has changed since: "${cardSays}"`);
await page.click('.tab[data-tab="model"]');
await changed(() => page.fill('[data-input="plan.price"]', "40"));
if ((await file()) !== made) fail("the price typed back to 40 does not give the file back");
await page.click('.tab[data-tab="analyze"]');

// Keep it: the threshold in the file, and on the range
await page.click("#sim-run");
await page.waitForSelector("#sim-out", { timeout: 120000 });
await page.selectOption("#sim-out", "plan.profit");
await asked(analyze, "<", "1500");
await changed(() => page.click(`${analyze} [data-chance-keep]`));
const kept = await file();
if (kept !== made.replace("    - variable: plan.profit\n", "    - variable: plan.profit\n      thresholds: [\"< 1500\"]\n")) fail(`Keep it did not write the one threshold:\n${kept.slice(kept.indexOf("monte_carlo"))}`);
await page.click('.tab[data-tab="model"]');
const line = await page.evaluate(() => {
  const b = document.querySelector('[data-band="plan.profit"] .band-th b');
  return b ? Number(b.dataset.value) : null;
});
if (line !== COMMAND_LINE) fail(`the range shows ${line} for < 1500 once kept`);
await page.evaluate((c) => { document.querySelector(c).open = true; }, card);
got = await asked(card, "<", "1500");
const again = await page.textContent(`${card} [data-chance-says]`);
if (got !== COMMAND_LINE || !/asks it already/.test(again) || (await page.$(`${card} [data-chance-keep]`))) fail(`asked again: ${got}, "${again}"`);
const wide = await page.evaluate(() => [...document.querySelectorAll("[data-chance-of], [data-chance-of] *")].filter((e) => e.getBoundingClientRect().right > 391).length);
if (wide) fail(`${wide} parts of the forms are wider than 390 px`);

await browser.close();
if (!remote) server.close();
if (failures.length) {
  console.error(`${failures.length} problems:\n` + failures.join("\n"));
  process.exit(1);
}
console.log(`How likely: on the starter made uncertain, plan.profit below 1,500 is forge simulate's ${(COMMAND_LINE * 100).toFixed(2)}% on its card and in Analyze, above 2000 is Forge's answer, asking changes no file, Keep it writes the one threshold and the range shows it, and asked again the model asks it already.`);
