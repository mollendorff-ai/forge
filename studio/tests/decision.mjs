// The decision on Analyze's simulate card (ADR-083), in a headless browser at
// 390 px, on the summer stall (studio/tests/decision/stall.yaml, opened by a
// link after the #): after "Run the simulation" the card shows what
// forge simulate answers under `decision`, from the same runs and seed:
//
// - each option with its mean and share, the best choice, the EVPI;
// - each input's value, largest first, the weather at the EVPI and the
//   common cost at 0;
// - the note that below 5,000 runs the values lean low;
// - a model with no decision: has none of it, and nothing is wider than 390 px.
//
//   node studio/tests/decision.mjs <built Studio dir>

import { createServer } from "node:http";
import { readFileSync, existsSync, statSync } from "node:fs";
import { join, extname, resolve } from "node:path";
import { chromium } from "playwright";
import { about, worth } from "../decision.js";

const [where] = process.argv.slice(2);
const dir = resolve(where);
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".wasm": "application/wasm" };
const server = createServer((req, res) => {
  let file = join(dir, decodeURIComponent(new URL(req.url, "http://x").pathname));
  if (existsSync(file) && statSync(file).isDirectory()) file = join(file, "index.html");
  if (!file.startsWith(dir) || !existsSync(file)) { res.writeHead(404); res.end(); return; }
  res.writeHead(200, { "content-type": TYPES[extname(file)] || "application/octet-stream" });
  res.end(readFileSync(file));
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;

const failures = [];
const fail = (m) => failures.push(m);
const text = readFileSync(new URL("./decision/stall.yaml", import.meta.url), "utf8");
const link = `${base}/#name=stall.yaml&yaml=${encodeURIComponent(text)}`;
const browser = await chromium.launch();

// The stall, and the same model with its decision: taken out
for (const withDecision of [true, false]) {
  const model = withDecision ? text : text.split("decision:")[0].replace("5.7.0", "5.6.0");
  const page = await browser.newPage({ viewport: { width: 390, height: 844 } });
  page.on("pageerror", (e) => fail(`${withDecision}: ${e.message}`));
  await page.goto(withDecision ? link : `${base}/#name=stall.yaml&yaml=${encodeURIComponent(model)}`);
  await page.waitForFunction(() => document.body.dataset.state !== "loading", null, { timeout: 180000 });
  await page.click('.tab[data-tab="analyze"]');
  await page.selectOption("#sim-n", "1000");
  await page.click("#sim-run");
  await page.waitForSelector("#sim-out", { timeout: 120000 });
  const seed = Number(await page.inputValue("#sim-seed"));
  const answer = await page.evaluate(async ([f, sd]) => {
    const { call } = await import("./forge.js");
    return call("simulate", { files: { "stall.yaml": f }, main: "stall.yaml", iterations: 1000, seed: sd });
  }, [model, seed]);
  const d = answer.monte_carlo_results.decision;
  const shown = await page.$$eval("#sim-box [data-option], #sim-box [data-decision-input], #sim-box [data-best], #sim-box [data-evpi], #sim-box [data-lean-low]", (els) => els.map((e) => ({ ...e.dataset, text: e.textContent })));
  if (!withDecision) {
    if (d !== undefined || shown.length) fail(`no decision: gave ${JSON.stringify(shown)} and ${JSON.stringify(d)}`);
  } else {
    const options = shown.filter((s) => s.option !== undefined);
    if (JSON.stringify(options.map((o) => [o.option, Number(o.mean), Number(o.share)])) !== JSON.stringify(d.options.map((o) => [o.name, o.mean, o.best_share]))) fail(`options show ${JSON.stringify(options)}, simulate gives ${JSON.stringify(d.options)}`);
    const best = shown.find((s) => s.best !== undefined);
    if (best?.best !== d.best || best.text.indexOf(about(d.runner_up.difference)) < 0) fail(`best shows ${JSON.stringify(best)}, simulate gives ${d.best} ahead by ${d.runner_up.difference}`);
    const evpi = shown.find((s) => s.evpi !== undefined);
    if (Number(evpi?.evpi) !== d.evpi.value || evpi.text.indexOf(about(d.evpi.value)) < 0) fail(`EVPI shows ${JSON.stringify(evpi)}, simulate gives ${d.evpi.value}`);
    const inputs = shown.filter((s) => s.decisionInput !== undefined).map((s) => [s.decisionInput, Number(s.value), s.text]);
    const want = d.inputs.values.map((i) => [i.input, i.value, `${i.input}${worth(i, d.runs)}`]);
    if (JSON.stringify(inputs) !== JSON.stringify(want)) fail(`inputs show ${JSON.stringify(inputs)}, simulate gives ${JSON.stringify(want)}`);
    // The stall by hand: open best at -500, EVPI 1,500, the weather worth all of it, the cost nothing
    if (d.best !== "open" || Math.abs(d.evpi.value - 1500) > 1 || d.inputs.values[0].input !== "stall.weather" || Math.abs(d.inputs.values[0].value - 1500) > 1 || d.inputs.values[1].value !== 0) fail(`the stall is not as by hand: ${JSON.stringify(d)}`);
    if (!shown.some((s) => s.leanLow !== undefined)) fail("1,000 runs carry no note that the values lean low");
  }
  const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  if (wide) fail(`${withDecision}: the page is wider than 390 px`);
  await page.close();
}

await browser.close();
server.close();
if (failures.length) {
  console.error(`${failures.length} problems:\n` + failures.slice(0, 60).join("\n"));
  process.exit(1);
}
console.log("The decision on Analyze's simulate card is forge simulate's: each option's mean and share, the best, the EVPI and each input's value largest first, with the note below 5,000 runs; a model with no decision has none.");
