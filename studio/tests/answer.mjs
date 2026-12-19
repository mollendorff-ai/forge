// The answer before the inputs (F-STUDIO-ANSWER-FIRST), in a headless browser:
//
// - on a 390x844 phone, the bagel's plan opened from its question shows
//   year.profit in the first screen, with the number on its card; so does
//   a 1440 px screen;
// - the answer is the main file's last group of results (the bagel's year),
//   the outputs the simulation asks about that are scalars, or the scalar
//   decision: chooses by first, as Forge's `model` names them;
// - a group named check or checks is not the answer: the mortgage's is
//   paid_off, not the three zeros that hold its schedule to the closed forms
//   (F-STUDIO-ANSWER-NOT-CHECKS);
// - moving an input calculates it again, and a row taps through to its card;
// - an uncertain model's row carries the simulation's P5 to P95.
//
//   node studio/tests/answer.mjs <built Studio dir or address>

import { createServer } from "node:http";
import { readFileSync, existsSync, statSync } from "node:fs";
import { join, extname, resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const [where] = process.argv.slice(2);
const remote = /^https?:/.test(where);
const dir = resolve(where);
const examples = join(dirname(fileURLToPath(import.meta.url)), "../../examples");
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
const ready = (page) => page.waitForFunction(() => document.body.dataset.state === "ready" && document.querySelector("[data-scalar]"), null, { timeout: 120000 });
const generation = (page) => page.evaluate(() => Number(document.body.dataset.generation));
const settle = (page, before) => page.waitForFunction((g) => Number(document.body.dataset.generation) > g && document.body.dataset.state !== "loading", before, { timeout: 60000 });
const paths = (page) => page.$$eval("[data-answer-of]", (rows) => rows.map((r) => r.dataset.answerOf));
const answerValue = (page, path) => page.getAttribute(`[data-answer-of="${path}"]`, "data-value");
const cardValue = (page, path) => page.getAttribute(`[data-scalar="${path}"]`, "data-value");
// Whether an element is wholly inside the screen as it is now
const onScreen = (page, selector) => page.$eval(selector, (el) => { const r = el.getBoundingClientRect(); return r.top >= 0 && r.bottom <= window.innerHeight && r.height > 0; });

const YEAR = ["year.revenue", "year.profit", "year.margin", "year.dozens_sold", "year.food_cost_share", "year.worst_month_profit", "year.npv_first_year", "year.first_year_return"];

// The bagel's plan, opened from its question, on a phone and on a wide screen
for (const [width, height] of [[390, 844], [1440, 900]]) {
  const context = await browser.newContext({ viewport: { width, height } });
  const page = await context.newPage();
  page.on("pageerror", (e) => fail(`${width} px: page error: ${e.message}`));
  await page.goto(`${base}/?example=bagel`);
  await ready(page);
  await page.click('#welcome [data-model="bagel.yaml"]');
  if (await page.locator("#welcome").count()) fail(`${width} px: the question tapped left the welcome card on screen`);
  const shown = await paths(page);
  if (JSON.stringify(shown) !== JSON.stringify(YEAR)) fail(`${width} px: the bagel's answer is ${shown.join(", ")}, not the year's results`);
  if (!(await onScreen(page, '[data-answer-of="year.profit"]'))) fail(`${width} px: year.profit is not in the first screen`);
  if (!(await page.locator('[data-answer-of="year.profit"]').innerText()).includes("786.32")) fail(`${width} px: the answer does not show 786.32`);
  if ((await answerValue(page, "year.profit")) !== (await cardValue(page, "year.profit"))) fail(`${width} px: the answer's year.profit is not its card's`);
  if (width === 390) {
    // An input moved: the answer is Forge's again
    const before = await generation(page);
    const old = await answerValue(page, "year.profit");
    await page.fill('[data-input="assumptions.open_days_per_month"]', "28");
    await settle(page, before);
    const now = await answerValue(page, "year.profit");
    if (now === old) fail("an input moved, and the answer's year.profit stayed");
    if (now !== (await cardValue(page, "year.profit"))) fail("after an input moved, the answer's year.profit is not its card's");
    // A row taps through to its card
    await page.click('[data-answer-of="year.worst_month_profit"]');
    await page.waitForTimeout(400);
    if (!(await onScreen(page, '[data-scalar="year.worst_month_profit"]'))) fail("a tap on year.worst_month_profit does not bring its card on screen");
  }
  await context.close();
}

// A model whose last group is its checks: the mortgage ends with check:,
// three zeros that hold the schedule to the closed forms, and its answer is
// the group above it, paid_off. The figures are the schedule's by hand
// (Python, month by month): 450,000 at 4.79% compounded half-yearly is
// 0.39524% a month, and a payment of 2,563.69 plus 300 pays it off in 247
// months, the last of 42.25, from December 2026 to June 2047
{
  const page = await browser.newPage({ viewport: { width: 390, height: 844 } });
  page.on("pageerror", (e) => fail(`page error: ${e.message}`));
  await page.goto(`${base}/?example=mortgage`);
  await ready(page);
  const shown = await paths(page);
  const PAID_OFF = ["paid_off.payments", "paid_off.last_payment", "paid_off.year", "paid_off.month_of_year"];
  if (shown.some((p) => p.startsWith("check."))) fail(`the mortgage's answer shows its checks: ${shown.join(", ")}`);
  if (JSON.stringify(shown) !== JSON.stringify(PAID_OFF)) fail(`the mortgage's answer is ${shown.join(", ")}, not paid_off's results`);
  else {
    if ((await answerValue(page, "paid_off.payments")) !== "247") fail(`the mortgage's answer has paid_off.payments ${await answerValue(page, "paid_off.payments")}, not 247`);
    if ((await answerValue(page, "paid_off.year")) !== "2047") fail(`the mortgage's answer has paid_off.year ${await answerValue(page, "paid_off.year")}, not 2047`);
  }
  await page.close();
}

// An uncertain model: the outputs the simulation asks about that are
// scalars (months.profit is a table's column), each with its range
{
  const page = await browser.newPage({ viewport: { width: 390, height: 844 } });
  page.on("pageerror", (e) => fail(`page error: ${e.message}`));
  await page.goto(`${base}/?example=bagel&model=bagel_simulate.yaml`);
  await ready(page);
  const shown = await paths(page);
  if (JSON.stringify(shown) !== JSON.stringify(["year.profit", "year.worst_month_profit"])) fail(`bagel_simulate's answer is ${shown.join(", ")}`);
  await page.waitForFunction(() => document.body.dataset.band === "ready", null, { timeout: 120000 });
  const range = await page.locator('[data-answer-of="year.profit"] [data-ans-range]').innerText();
  if (!/^P5 \S+ to P95 \S+$/.test(range)) fail(`bagel_simulate's year.profit has no range in the answer: "${range}"`);
  await page.close();
}

// A decision: the scalar it chooses by first, then what the simulation asks about
{
  const text = readFileSync(join(examples, "questions/food_truck_decision.yaml"), "utf8");
  const page = await browser.newPage({ viewport: { width: 390, height: 844 } });
  page.on("pageerror", (e) => fail(`page error: ${e.message}`));
  await page.goto(`${base}/#name=food_truck_decision.yaml&yaml=${encodeURIComponent(text)}`);
  await ready(page);
  const shown = await paths(page);
  if (JSON.stringify(shown) !== JSON.stringify(["decide.profit", "season.profit"])) fail(`the food truck's answer is ${shown.join(", ")}, not decide.profit then season.profit`);
  await page.close();
}

await browser.close();
if (!remote) server.close();
if (failures.length) {
  console.error(failures.map((f) => `FAIL ${f}`).join("\n"));
  process.exit(1);
}
console.log("ok: the answer is above the inputs, Forge's, and taps through to its card");
