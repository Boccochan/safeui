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

// the showcase shop: real clicks through load, list, cart, checkout, a guarded route and the island
const shopBody = strip(readFileSync(resolve("examples/apps3/showcase.ts"), "utf8"));
await page.evaluate(async (body) => {
  const ui = await import("/index.ts");
  const registry = [];
  const env = { ...ui, machine: (m) => (registry.push(m), m) };
  const names = Object.keys(env);
  new Function(...names, `(function () {
${body}
})();`)(...names.map((n) => env[n]));
  const root = document.getElementById("app");
  root.innerHTML = "";
  let app;
  const driver = ui.domDriver(registry[0], root, () => app);
  window.__titles = [];
  window.__urls = [];
  app = ui.createApp(registry[0], driver, { setTimer: (fn, ms) => setTimeout(fn, ms), clearTimer: (h) => clearTimeout(h), navigate: (u) => window.__urls.push(u), setTitle: (t) => window.__titles.push(t), request: () => {} });
  window.__shop = app;
}, shopBody);
const click = (id) => page.locator(`#app [data-safeui-id="${id}"]`).click();
const text = (id) => page.locator(`#app [data-safeui-id="${id}"]`).first().innerText();
check(await shown("load-first"), "shop: the idle catalog offers Load products");
await click("load-first");
check(await shown("loading"), "shop: loading is shown after the click");
await page.evaluate(() => window.__shop.respond("catalog", "ok", { products: 3 }));
check((await shown("p-2")) && !(await shown("p-3")) && !(await shown("loading")), "shop: three products are listed");
await click("add");
await click("add");
await click("go-cart");
check((await text("total")).includes("Items: 2") && (await text("total")).includes("$24"), "shop: the cart total follows the items");
await click("checkout");
check((await shown("name")) && !(await shown("pay")), "shop: checkout hides Pay until the form is valid");
await page.locator('#app [data-safeui-id="name"]').fill("Ann");
await click("agree");
check(await shown("pay"), "shop: name + agreement make Pay appear (derived order is ok)");
await page.evaluate(() => window.__shop.environment("online", "offline"));
check(await shown("offline"), "shop: going offline shows the banner");
check((await page.evaluate(() => window.__urls.join(","))) === "/cart,/checkout", "shop: the URL follows the state");
check((await page.evaluate(() => window.__titles.join(","))) === "Cart,Checkout", "shop: the title follows the state");
await page.evaluate(() => window.__shop.go("/admin"));
check((await page.evaluate(() => window.__shop.state())) === "login", "shop: a guest is sent to sign in from /admin");
await page.evaluate(() => { window.__shop.environment("role", "admin"); window.__shop.go("/admin/orders"); });
check((await page.evaluate(() => window.__shop.state())) === "orders", "shop: an admin reaches /admin/orders");
await page.evaluate(() => window.__shop.go("/nowhere"));
check((await page.evaluate(() => window.__shop.state())) === "missing", "shop: an unknown address shows the not-found page");
await page.evaluate(() => window.__shop.go("/about"));
check((await page.locator('#app [data-safeui-island="map"]').count()) === 1, "shop: the about page carries the map island");

// the design tool: real pointer drags, clamped by the declared ranges, selection and recolouring
const designBody = strip(readFileSync(resolve("examples/apps3/designer.ts"), "utf8"));
await page.evaluate(async (body) => {
  const ui = await import("/index.ts");
  const registry = [];
  const env = { ...ui, machine: (m) => (registry.push(m), m) };
  const names = Object.keys(env);
  new Function(...names, `(function () {
${body}
})();`)(...names.map((n) => env[n]));
  const root = document.getElementById("app");
  root.innerHTML = "";
  let app;
  const driver = ui.domDriver(registry[0], root, () => app);
  app = ui.createApp(registry[0], driver, { setTimer: (fn, ms) => setTimeout(fn, ms), clearTimer: (h) => clearTimeout(h) });
  window.__design = app;
}, designBody);
const ctxOf = () => page.evaluate(() => window.__design.ctx());
const center = async (id) => {
  const b = await page.locator(`#app [data-safeui-id="${id}"]`).boundingBox();
  return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
};
let c0 = await center("shape-a");
await page.mouse.move(c0.x, c0.y);
await page.mouse.down();
await page.mouse.move(c0.x + 30, c0.y + 20, { steps: 4 });
await page.mouse.up();
let cx = await ctxOf();
check(cx.ax === "50" && cx.ay === "40", `design: dragging the card by (30, 20) moves it to (50, 40), got (${cx.ax}, ${cx.ay})`);
check(cx.selected === "a" && (await shown("handle-a")), "design: the dragged shape is selected and shows its handle");
c0 = await center("shape-a");
await page.mouse.move(c0.x, c0.y);
await page.mouse.down();
await page.mouse.move(c0.x + 900, c0.y + 900, { steps: 6 });
await page.mouse.up();
cx = await ctxOf();
check(cx.ax === "160" && cx.ay === "160", `design: a drag far outside is clamped to the declared range, got (${cx.ax}, ${cx.ay})`);
const card = await page.locator('#app [data-safeui-id="shape-a"]').boundingBox();
const cv = await page.locator('#app [data-safeui-id="canvas"]').boundingBox();
check(card.x >= cv.x - 0.5 && card.y >= cv.y - 0.5 && card.x + card.width <= cv.x + cv.width + 0.5 && card.y + card.height <= cv.y + cv.height + 0.5, "design: the card is still inside the canvas in the browser");
await page.locator('#app [data-safeui-id="layer-b"]').click();
check((await ctxOf()).selected === "b" && (await shown("row-bx")), "design: the layers list selects the dot and shows its properties");
await page.locator('#app [data-safeui-id="in-bx"]').fill("999");
check((await ctxOf()).bx === "240", "design: typing 999 into X is clamped to 240");

await browser.close();
if (failures.length) {
  console.error(`e2e: ${failures.length} failure(s)`);
  for (const f of failures) console.error("  - " + f);
  process.exit(1);
}
console.log("e2e: OK (compiled apps in a real browser: events, requests, incremental updates, routes, guards, islands)");
