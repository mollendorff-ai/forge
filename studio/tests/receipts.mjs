// A write-up's Studio link (ADR-085, question 5), in a headless browser: the
// link Forge wrote into studio/tests/receipts/memo.md (forge calculate
// --studio-link) opens the model it carries, and each number the write-up
// gives for the model as written is what Studio shows for that result,
// written in the number's own format. A number of a scenario is left out:
// Studio opens a link at the file as written.
//
//   node studio/tests/receipts.mjs <built Studio dir>

import { createServer } from "node:http";
import { readFileSync, existsSync, statSync } from "node:fs";
import { join, extname, resolve } from "node:path";
import { chromium } from "playwright";

const dir = resolve(process.argv[2]);
const memo = readFileSync(new URL("./receipts/memo.md", import.meta.url), "utf8");
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".wasm": "application/wasm" };
const server = createServer((req, res) => {
  let file = join(dir, decodeURIComponent(new URL(req.url, "http://x").pathname));
  if (existsSync(file) && statSync(file).isDirectory()) file = join(file, "index.html");
  if (!file.startsWith(dir) || !existsSync(file)) { res.writeHead(404); res.end(); return; }
  res.writeHead(200, { "content-type": TYPES[extname(file)] || "application/octet-stream" });
  res.end(readFileSync(file));
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}/`;
const failures = [];
const fail = (m) => failures.push(m);

// A number written as the receipt's text is: its decimals, ',' between
// thousands when it has them, and '%'
function written(value, like) {
  const percent = like.endsWith("%");
  const decimals = (like.replace("%", "").split(".")[1] || "").length;
  const scaled = Number(value) * (percent ? 100 : 1);
  let text = Math.abs(scaled).toFixed(decimals);
  if (like.includes(",") || Math.abs(scaled) >= 1000 && !/^-?\d{4}/.test(like)) {
    const [whole, fraction] = text.split(".");
    text = whole.replace(/\B(?=(\d{3})+(?!\d))/g, ",") + (fraction ? "." + fraction : "");
  }
  const zero = /^[0.,]+$/.test(text);
  return (scaled < 0 && !zero ? "-" : "") + text + (percent ? "%" : "");
}

const receipts = [...memo.matchAll(/\[([^\]]+)\]\(([^)#?]+\.ya?ml)(\?[^)#]*)?#([^)]+)\)/g)]
  .filter((m) => !m[3])
  .map((m) => ({ text: m[1], result: m[4] }));
const link = memo.match(/\]\(https:\/\/forge\.mollendorff\.ai\/(#[^)]+)\)/);
if (receipts.length < 4) fail(`only ${receipts.length} numbers of the plan in the write-up`);
if (!link) fail("the write-up has no Studio link");

const browser = await chromium.launch();
if (link) {
  const page = await browser.newPage();
  page.on("pageerror", (e) => fail(`page error: ${e.message}`));
  await page.goto(base + link[1]);
  await page.waitForFunction(() => document.body.dataset.state !== "loading" && document.querySelector("[data-scalar]"), null, { timeout: 120000 });
  const state = await page.evaluate(() => document.body.dataset.state);
  if (state !== "ready") fail(`the link's model says ${state}`);
  const shown = new Map(await page.$$eval("[data-scalar]", (els) => els.map((e) => [e.dataset.scalar, e.dataset.value])));
  for (const { text, result } of receipts) {
    if (!shown.has(result)) { fail(`${result} is not on screen`); continue; }
    const studio = written(shown.get(result), text);
    if (studio !== text) fail(`${result}: the write-up says ${text}, Studio shows ${shown.get(result)} (${studio})`);
  }
}
await browser.close();
server.close();
if (failures.length) {
  console.error(failures.join("\n"));
  process.exit(1);
}
console.log(`receipts: ${receipts.length} numbers of the write-up are what Studio shows from its link`);
