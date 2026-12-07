// A model of one's own (roadmap F-STUDIO-NEW-MODEL), in a headless browser:
//
// - a first visit has New model on the welcome card; it asks for a group and
//   its first input, refuses a name that starts with a digit or a value that
//   is not a number, and otherwise opens a model of those three lines;
// - the Add form is then open on the group: one formula, and the model
//   calculates (price 40, revenue =price * 2 is 80, worked out by hand);
// - the model is kept (a reload shows it) and Files offers New model too.
//
//   node studio/tests/newmodel.mjs <built Studio dir or address>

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
const page = await browser.newPage({ viewport: { width: 390, height: 844 } });
page.on("pageerror", (e) => fail(e.message));
await page.goto(`${base}/`);
await page.waitForFunction(() => document.body.dataset.state !== "loading" && document.querySelector("[data-scalar]"), null, { timeout: 120000 });

// Three taps and the typing: New model, Create, then the second Add
await page.click("#welcome [data-newmodel]");
await page.waitForSelector("[data-newmodel-form]");
await page.fill("[data-nm-name]", "1st");
await page.fill("[data-nm-value]", "40");
await page.click("[data-newmodel-form] button[type=submit]");
const refused = await page.textContent("[data-nm-msg]");
if (!/starts with a digit/.test(refused)) fail(`a name starting with a digit is not refused: ${refused}`);
await page.fill("[data-nm-name]", "price");
await page.fill("[data-nm-value]", "abc");
await page.click("[data-newmodel-form] button[type=submit]");
if ((await page.textContent("[data-nm-msg]")) !== "The value must be a number.") fail("a value that is no number is not refused");
// A name Forge cannot take leaves the model that is open, and says why
await page.fill("[data-nm-group]", "_forge_version");
await page.fill("[data-nm-value]", "40");
await page.click("[data-newmodel-form] button[type=submit]");
await page.waitForFunction(() => document.querySelector("[data-nm-msg]") && !document.querySelector("[data-nm-msg]").hidden && document.querySelector("[data-nm-msg]").textContent.length > 0);
if (!(await page.evaluate(() => JSON.parse(localStorage.getItem("forge-studio-v3") || "{}").files?.["my_model.yaml"] === undefined))) fail("a refused name replaced the open model");
await page.fill("[data-nm-group]", "plan");
await page.click("[data-newmodel-form] button[type=submit]");
await page.waitForFunction(() => document.body.dataset.state !== "loading" && document.querySelector('[data-scalar="plan.price"]'), null, { timeout: 120000 });

const file = () => page.evaluate(() => JSON.parse(localStorage.getItem("forge-studio-v3")).files);
const files = await file();
if (JSON.stringify(files) !== JSON.stringify({ "my_model.yaml": '_forge_version: "5.1.0"\nplan:\n  price: 40\n' })) fail(`the model's file is ${JSON.stringify(files)}`);
if (await page.isVisible("#welcome")) fail("the welcome card is still shown over the model");

// Add is open on the group; a formula calculates
if (!(await page.isVisible('[data-addslot="plan"] [data-aname]'))) fail("Add is not open on the group");
await page.click('[data-addslot="plan"] [data-akind="formula"]');
await page.fill('[data-addslot="plan"] [data-aname]', "revenue");
await page.fill('[data-addslot="plan"] [data-aform]', "=price * 2");
const g = await page.evaluate(() => Number(document.body.dataset.generation));
await page.click('[data-addslot="plan"] [data-asave]');
await page.waitForFunction((n) => Number(document.body.dataset.generation) > n && document.body.dataset.state !== "loading", g, { timeout: 60000 });
await page.waitForSelector('[data-card="plan.revenue"]');
const revenue = await page.$eval('[data-card="plan.revenue"] [data-val]', (e) => e.textContent.replace(/[^0-9.]/g, ""));
if (revenue !== "80") fail(`plan.revenue shows ${revenue}, not 80`);

// Kept over a reload; Files offers New model too
await page.reload();
await page.waitForSelector('[data-card="plan.revenue"]', { timeout: 120000 });
await page.click('.tab[data-tab="files"]');
if (!(await page.isVisible("#view-files [data-newmodel]"))) fail("Files has no New model");
await page.click("#view-files [data-newmodel]");
await page.fill("[data-nm-group]", "budget");
await page.fill("[data-nm-name]", "rent");
await page.fill("[data-nm-value]", "1200");
await page.click("[data-newmodel-form] button[type=submit]");
await page.waitForSelector('[data-scalar="budget.rent"]', { timeout: 60000 });
if (await page.isVisible('[data-card="plan.revenue"]')) fail("Files' New model kept the old model");

await browser.close();
server.close();
if (failures.length) {
  console.error(`${failures.length} problems:\n` + failures.join("\n"));
  process.exit(1);
}
console.log("New model: from a first visit, New model refuses a bad name and a bad value, opens plan.price as one input, Add is open on the group, one formula calculates (=price * 2 is 80), the model is kept over a reload, and Files offers New model too.");
