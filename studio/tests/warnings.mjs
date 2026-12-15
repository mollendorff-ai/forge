// A name that nothing in the model holds, under IFERROR, is a warning in
// Forge Studio as it is in forge calculate (roadmap F-STUDIO-CALCULATE-WARNINGS):
// =IFERROR(nothing_here, 0) is 0 as in Excel, and the status says 1 warning
// and names nothing_here when it is tapped.
//
//   node studio/tests/warnings.mjs <built Studio dir or address>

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
const model = '_forge_version: "5.4.0"\nprice: {value: 40}\nsafe: {formula: "=IFERROR(nothing_here, 0)"}\n';
await page.goto(`${base}/#yaml=${encodeURIComponent(model)}`);
await page.waitForFunction(() => document.body.dataset.state !== "loading" && document.querySelector('[data-scalar="safe"]'), null, { timeout: 120000 });
const safe = Number(await page.getAttribute('[data-scalar="safe"]', "data-value"));
if (safe !== 0) fail(`safe is ${safe}, not 0`);
const status = (await page.textContent("#status-text")).trim();
if (status !== "1 warning") fail(`the status says "${status}", not "1 warning"`);
await page.click("#status");
const sheet = await page.textContent("#sheet-body");
if (!/nothing_here/.test(sheet)) fail(`the warning does not name nothing_here: ${sheet}`);
await browser.close();
server.close();
if (failures.length) { console.error(failures.join("\n")); process.exit(1); }
console.log("a name under IFERROR that the model does not hold is a warning in Studio");
