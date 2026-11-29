// smoke test of the local demo server (SUI-SPEC-M-DEMO): load the page, press Load products, see the list, go to the cart
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
// without an address, start the demo server on a private port for the duration of the check
let server;
let base = process.argv[2];
if (!base) {
  server = spawn(process.execPath, ["--experimental-strip-types", "--no-warnings", "tools/demo/serve.mjs", "examples/apps3/showcase.ts", "5179"], { stdio: "ignore" });
  base = "http://localhost:5179";
  for (let i = 0; i < 50; i++) {
    try { await fetch(base + "/"); break; } catch { await new Promise((r) => setTimeout(r, 100)); }
  }
}
const browser = await chromium.launch({ channel: process.env.SAFEUI_BROWSER ?? "msedge" });
const page = await browser.newPage({ viewport: { width: 900, height: 800 } });
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
const open = async (path) => { await page.goto(base + path); await page.waitForFunction(() => document.getElementById("state").textContent !== ""); };
await open("/");
const vis = async (id) => page.locator(`#app [data-safeui-id="${id}"]`).first().isVisible();
const fail = [];
const check = (ok, w) => { if (!ok) fail.push(w); };
check(await vis("load-first"), "Load products is offered at the start");
await page.selectOption("#delay", "300");
await page.locator('#app [data-safeui-id="load-first"]').click();
check(await vis("loading"), "loading shows while the pretend server thinks");
await page.waitForFunction(() => document.querySelector('#app [data-safeui-id="p-2"]')?.offsetParent !== null, null, { timeout: 5000 });
check(await vis("p-0") && !(await vis("p-3")), "three products arrive");
await page.locator('#app [data-safeui-id="go-cart"]').click();
check((await page.locator("#url").innerText()) === "/cart", "the address follows to /cart");
check((await page.title()).startsWith("Cart"), "the title follows");
await open("/admin");
check((await page.locator("#state").innerText()) === "login", "a guest is sent to sign in from /admin");
await page.selectOption("#role", "admin");
await open("/nowhere");
check((await page.locator("#state").innerText()) === "missing", "an unknown address shows not found");
check(errors.length === 0, "no console errors: " + errors.join(" | "));
await browser.close();
server?.kill();
if (fail.length) { console.error("demo: " + fail.join("; ")); process.exit(1); }
console.log("demo: OK");
