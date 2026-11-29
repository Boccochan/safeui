// Renders every machine state of a layout.json in a real browser into <outDir> + index.html.
// usage: node gallery.mjs <layout.json> <outDir>
import { stripTypeScriptTypes } from "node:module";
import { chromium } from "playwright-core";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { resolve, join } from "node:path";

// Screens may use TypeScript type annotations; `safeui check` accepts them, so the renderers must too.
// A file name for a state: readable prefix plus a hash, so long variant labels (many `when` atoms) stay under path limits.
function fileName(label) {
  let h = 0x811c9dc5;
  for (let i = 0; i < label.length; i++) {
    h ^= label.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  const short = label.replace(/[^\w-]/g, "_").slice(0, 60);
  return label.length > 60 ? `${short}-${h.toString(16).padStart(8, "0")}` : short;
}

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
const outDir = process.argv[3];
mkdirSync(outDir, { recursive: true });
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

const cache = new Map();
function machineOf(file, id) {
  if (!cache.has(file)) {
    const reg = [];
    const env = { ...ui, machine: (m) => (reg.push(m), m) };
    const names = Object.keys(env);
    new Function(...names, `(function () {
${stripTypes(readFileSync(file, "utf8"))}
})();`)(...names.map((n) => env[n]));
    cache.set(file, reg);
  }
  return cache.get(file).find((m) => m.id === id);
}

const browser = await chromium.launch({ channel: process.env.SAFEUI_BROWSER ?? "msedge" });
const page = await browser.newPage({ viewport: layout.viewport });
let html = "";
for (const st of layout.states) {
  const m = machineOf(st.file, st.machine);
  await page.setContent(`<!doctype html><body style="margin:0;background:#fff">${ui.renderToHtml(m.states[st.state.split("[")[0]].view, theme, ctxFor(m, st))}</body>`);
  const name = fileName(`${st.machine}-${st.state}`);
  await page.screenshot({ path: join(outDir, `${name}.png`) });
  html += `<figure><figcaption>${esc(st.machine)} / ${esc(st.state)}<br><small>${esc(st.file)}</small></figcaption><img src="${name}.png"></figure>`;
}
await browser.close();
writeFileSync(join(outDir, "index.html"), `<!doctype html><meta charset="utf-8"><title>safeui gallery</title><style>body{font:14px system-ui;margin:16px;display:flex;flex-wrap:wrap;gap:20px}figure{margin:0}img{border:1px solid #ccc}</style>${html}`);
console.log(`gallery: ${layout.states.length} state(s) -> ${join(outDir, "index.html")}`);
