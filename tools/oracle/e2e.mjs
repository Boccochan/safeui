// Real-browser run of the compiled app (SUI-SPEC-M-APP): the library is served to the page module by module,
// the example screen runs through createApp + domDriver, and the DOM is driven by real clicks.
// usage: node --experimental-strip-types e2e.mjs
import { stripTypeScriptTypes } from "node:module";
import { chromium } from "playwright-core";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const strip = (src) => stripTypeScriptTypes(src, { mode: "strip" });
const src = resolve("packages/ui/src");
const browser = await chromium.launch({ channel: process.env.SAFEUI_BROWSER ?? "msedge" });
const page = await browser.newPage({ viewport: { width: 360, height: 640 } });
await page.route("http://safeui.test/**", async (route) => {
  const path = new URL(route.request().url()).pathname;
  if (path === "/index.html") return route.fulfill({ contentType: "text/html", body: "<!doctype html><body style='margin:0'><div id='app'></div></body>" });
  return route.fulfill({ contentType: "text/javascript", body: strip(readFileSync(resolve(src, "." + path), "utf8")) });
});
await page.goto("http://safeui.test/index.html");
const failures = [];
const check = (ok, what) => {
  if (!ok) failures.push(what);
};

const file = resolve("examples/screens/todo-resource.ts");
const body = strip(readFileSync(file, "utf8"));
await page.evaluate(async (body) => {
  const ui = await import("/index.ts");
  const registry = [];
  const env = { ...ui, machine: (m) => (registry.push(m), m) };
  const names = Object.keys(env);
  new Function(...names, `(function () {\n${body}\n})();`)(...names.map((n) => env[n]));
  const root = document.getElementById("app");
  const timers = [];
  let app;
  const driver = ui.domDriver(registry[0], root, () => app);
  app = ui.createApp(registry[0], driver, {
    setTimer: (fn, ms) => setTimeout(fn, ms),
    clearTimer: (h) => clearTimeout(h),
    request: (r, e) => (window.__requests = [...(window.__requests ?? []), `${r}:${e}`]),
  });
  window.__app = app;
}, body);

const shown = async (id) => (await page.locator(`#app [data-safeui-id="${id}"]`).first().isVisible());
check(await shown("title"), "title is shown at start");
check(!(await shown("loading")), "loading is hidden at start");

await page.evaluate(() => window.__app.dispatch("load"));
check(await shown("loading"), "pressing load shows the loading note");
check((await page.evaluate(() => window.__requests)).join() === "todos:load", "the request port was called once");

await page.evaluate(() => window.__app.respond("todos", "ok", { count: 3 }));
check(!(await shown("loading")), "loading is hidden after the answer");
check((await shown("todo-0")) && (await shown("todo-2")) && !(await shown("todo-3")), "three rows are shown");

await page.evaluate(() => {
  window.__app.dispatch("load");
  window.__app.respond("todos", "error.network");
});
check(await shown("err-net"), "the network failure is shown");
check(!(await shown("todo-0")), "rows are hidden on failure");
await page.locator('#app [data-safeui-id="retry-net"]').click();
check((await page.evaluate(() => window.__app.ctx().todos)) === "loading", "clicking Retry in the DOM sends load");
check(await shown("loading"), "and the loading note is shown again");

await browser.close();
if (failures.length) {
  console.error(`e2e: ${failures.length} failure(s)`);
  for (const f of failures) console.error("  - " + f);
  process.exit(1);
}
console.log("e2e: OK (compiled app in a real browser: events, requests, incremental updates)");
