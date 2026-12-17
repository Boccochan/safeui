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
  app = ui.createApp(registry[0], driver, {
    setTimer: (fn, ms) => setTimeout(fn, ms),
    clearTimer: (h) => clearTimeout(h),
    focus: (id) => root.querySelector(`[data-safeui-id="${id}"]`)?.focus(),
    copy: (text) => { window.__copied = text; },
  });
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
check(cx.ax === "5" && cx.ay === "4", `design: dragging the card by (30, 20) px snaps to the grid: (5, 4), got (${cx.ax}, ${cx.ay})`);
check(cx.selected === "a" && (await shown("handle-a")), "design: the dragged shape is selected and shows its handle");
await page.keyboard.press("Control+z");
cx = await ctxOf();
check(cx.ax === "2" && cx.ay === "2", `design: ctrl+z undoes the drag, got (${cx.ax}, ${cx.ay})`);
await page.keyboard.press("ArrowRight");
await page.keyboard.press("ArrowRight");
check((await ctxOf()).ax === "4", "design: the arrow keys nudge the selected shape");
c0 = await center("shape-a");
await page.mouse.move(c0.x, c0.y);
await page.mouse.down();
await page.mouse.move(c0.x + 900, c0.y + 900, { steps: 6 });
await page.mouse.up();
cx = await ctxOf();
check(cx.ax === "26" && cx.ay === "20", `design: a drag far outside is clamped to the declared range, got (${cx.ax}, ${cx.ay})`);
// the resize handle drags the card's width and height, not its own position
await page.locator('#app [data-safeui-id="reset"]').click();
check((await ctxOf()).ax === "2" && (await ctxOf()).ay === "2", "design: Reset puts the card back");
const hb = await center("resize-a");
await page.mouse.move(hb.x, hb.y);
await page.mouse.down();
await page.mouse.move(hb.x - 30, hb.y - 20, { steps: 4 });
await page.mouse.up();
cx = await ctxOf();
check(cx.aw === "7" && cx.ah === "5", `design: dragging the corner handle resizes the card to (7, 5) units, got (${cx.aw}, ${cx.ah})`);
// zoom: the window shows the same content larger; dragging stays 1:1 with the pointer
await page.locator('#app [data-safeui-id="zin"]').click();
await page.locator('#app [data-safeui-id="zin"]').click();
check((await ctxOf()).zoom === "150", "design: the zoom buttons step by 25 percent");
const z0 = await center("shape-c");
await page.locator('#app [data-safeui-id="layer-c"]').click();
await page.mouse.move(z0.x, z0.y);
await page.mouse.down();
await page.mouse.move(z0.x + 30, z0.y, { steps: 4 });
await page.mouse.up();
check((await ctxOf()).cx === "6", `design: at 150% a 30px drag moves 20 content px = 2 grid steps (4 -> 6), got ${(await ctxOf()).cx}`);
await page.keyboard.press("Control+0");
check((await ctxOf()).zoom === "100", "design: ctrl+0 resets the zoom");
await page.locator('#app [data-safeui-id="layer-b"]').click();
await page.locator('#app [data-safeui-id="in-bx"]').fill("999");
check((await ctxOf()).bx === "36", "design: typing 999 into X is clamped to 36");
await page.locator('#app [data-safeui-id="more-stars"]').click();
check(await shown("star-2"), "design: the dynamic row of stars grows");
await page.keyboard.press("Delete");
check(!(await shown("shape-b")), "design: Delete hides the selected shape");
// commands: the host moves the cursor and fills the clipboard
await page.locator('#app [data-safeui-id="rename"]').click();
check(await page.evaluate(() => document.activeElement?.closest("[data-safeui-id]")?.getAttribute("data-safeui-id") === "in-ttl" || document.activeElement?.getAttribute("data-safeui-id") === "in-ttl"), "design: Rename puts keyboard focus in the title field");
await page.locator('#app [data-safeui-id="copy-title"]').click();
check((await page.evaluate(() => window.__copied)) === "Hello", "design: Copy title puts the title on the clipboard");

// a reorderable list: a real drag moves the row, the others shift, and the positions stay a permutation
const tasksBody = strip(readFileSync(resolve("examples/apps3/tasks.ts"), "utf8"));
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
  window.__tasks = app;
}, tasksBody);
const r0 = await center("tasks-row-0");
await page.mouse.move(r0.x, r0.y);
await page.mouse.down();
await page.mouse.move(r0.x, r0.y + 64, { steps: 6 });
await page.mouse.up();
const order = await page.evaluate(() => { const c = window.__tasks.ctx(); return [c["tasks-0"], c["tasks-1"], c["tasks-2"]].join(","); });
check(order === "2,0,1", `tasks: dragging the first row two rows down gives positions 2,0,1, got ${order}`);
const r1 = await page.locator('#app [data-safeui-id="tasks-row-1"]').boundingBox();
check(r1.y < (await page.locator('#app [data-safeui-id="tasks-row-0"]').boundingBox()).y, "tasks: the row that was second is now above the dragged one");

await browser.close();
if (failures.length) {
  console.error(`e2e: ${failures.length} failure(s)`);
  for (const f of failures) console.error("  - " + f);
  process.exit(1);
}
console.log("e2e: OK (compiled apps in a real browser: events, requests, incremental updates, routes, guards, islands)");
