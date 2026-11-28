// Real-browser oracle (SUI-SPEC-ORACLE): renders each predicted state and compares rectangles.
// usage: node --experimental-strip-types run.mjs <layout.json>
import { stripTypeScriptTypes } from "node:module";
import { chromium } from "playwright-core";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { resolve } from "node:path";

// Screens may use TypeScript type annotations; `safeui check` accepts them, so the renderers must too.
const stripTypes = (src) => stripTypeScriptTypes(src, { mode: "strip" });
const ui = await import(pathToFileURL(resolve("packages/ui/src/index.ts")).href);
const layout = JSON.parse(readFileSync(process.argv[2], "utf8"));
const theme = {
  ...ui.defaultTheme,
  ...(layout.colors ?? {}),
  ...Object.fromEntries(Object.entries(layout.assets ?? {}).map(([k, v]) => ["asset:" + k, v])),
};
// Context for a layout variant: declared values overridden by the variant's witness context.
function ctxFor(m, st) {
  // `st.context` is a witness context computed by `safeui layout` (SUI-SPEC-M-WHEN-VALUES).
  return { ...ui.initialContext(m), ...(st.context ?? {}) };
}
const TOL = 0.5;

function loadMachines(file) {
  const registry = [];
  const env = { ...ui, machine: (m) => (registry.push(m), m) };
  const names = Object.keys(env);
  new Function(...names, stripTypes(readFileSync(file, "utf8")))(...names.map((n) => env[n]));
  return registry;
}

const browser = await chromium.launch({ channel: process.env.SAFEUI_BROWSER ?? "msedge" });
const page = await browser.newPage({ viewport: layout.viewport });
let checked = 0;
const failures = [];
const cache = new Map();
for (const st of layout.states) {
  if (!cache.has(st.file)) cache.set(st.file, loadMachines(st.file));
  const m = cache.get(st.file).find((x) => x.id === st.machine);
  await page.setContent(`<!doctype html><body style="margin:0">${ui.renderToHtml(m.states[st.state.split("[")[0]].view, theme, ctxFor(m, st))}</body>`);
  for (const n of st.nodes) {
    const box = await page.locator(`[data-safeui-id="${n.id}"]`).first().boundingBox();
    checked++;
    const clipped = await page.locator(`[data-safeui-id="${n.id}"]`).first().evaluate((el) => el.scrollWidth > el.clientWidth + 0.5);
    if (clipped) failures.push(`${st.machine}/${st.state}/${n.id}: content wider than its fixed box (text is clipped; pick a shorter label or widen the metric)`);
    const got = box ?? { x: NaN, y: NaN, width: NaN, height: NaN };
    const diffs = [["x", n.x, got.x], ["y", n.y, got.y], ["w", n.w, got.width], ["h", n.h, got.height]]
      .filter(([, want, have]) => !(Math.abs(want - have) <= TOL));
    if (diffs.length) {
      failures.push(`${st.machine}/${st.state}/${n.id}: ` + diffs.map(([k, w, h]) => `${k} predicted ${w} browser ${h}`).join(", "));
    }
  }
}
await browser.close();
if (failures.length) {
  console.error(`oracle: ${failures.length} mismatch(es) in ${checked} rectangles`);
  for (const f of failures) console.error("  - " + f);
  process.exit(1);
}
console.log(`oracle: OK (${checked} rectangles match the browser within ${TOL}px)`);
