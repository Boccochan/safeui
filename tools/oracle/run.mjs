// Real-browser oracle (SUI-SPEC-ORACLE): renders each predicted state and compares rectangles.
// usage: node --experimental-strip-types run.mjs <layout.json>
import { stripTypeScriptTypes } from "node:module";
import { chromium } from "playwright-core";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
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
  // the screen body runs in its own function scope so it may declare names that the library also exports (e.g. `list`)
  new Function(...names, `(function () {
${stripTypes(readFileSync(file, "utf8"))}
})();`)(...names.map((n) => env[n]));
  return registry;
}

// the browser rectangle of a node, clipped to scroll viewports like the prediction (SUI-SPEC-M-SCROLL)
async function clippedBox(loc) {
  const box = await loc.boundingBox();
  if (!box) return null;
  const clip = await loc.evaluate((el) => {
    let r = null;
    for (let p = el.parentElement; p; p = p.parentElement) {
      if (!p.hasAttribute("data-safeui-scroll")) continue;
      const b = p.getBoundingClientRect();
      const cs = getComputedStyle(p);
      const pad = (k) => parseFloat(cs.getPropertyValue(k)) || 0;
      const c = { x0: b.left + pad("padding-left"), y0: b.top + pad("padding-top"), x1: b.right - pad("padding-right"), y1: b.bottom - pad("padding-bottom") };
      r = r ? { x0: Math.max(r.x0, c.x0), y0: Math.max(r.y0, c.y0), x1: Math.min(r.x1, c.x1), y1: Math.min(r.y1, c.y1) } : c;
    }
    return r;
  });
  if (!clip) return box;
  const x0 = Math.max(box.x, clip.x0), y0 = Math.max(box.y, clip.y0);
  const x1 = Math.min(box.x + box.width, clip.x1), y1 = Math.min(box.y + box.height, clip.y1);
  return x1 > x0 && y1 > y0 ? { x: x0, y: y0, width: x1 - x0, height: y1 - y0 } : { x: Math.min(x0, clip.x1), y: Math.min(y0, clip.y1), width: 0, height: 0 };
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
    // what the browser lays out inside a scroll viewport is clipped to it, like the prediction (SUI-SPEC-M-SCROLL)
    const clip = await page.locator(`[data-safeui-id="${n.id}"]`).first().evaluate((el) => {
      let r = null;
      for (let p = el.parentElement; p; p = p.parentElement) {
        if (!p.hasAttribute("data-safeui-scroll")) continue;
        const b = p.getBoundingClientRect();
        const cs = getComputedStyle(p);
        const pad = (k) => parseFloat(cs.getPropertyValue(k)) || 0;
        const c = { x0: b.left + pad("padding-left"), y0: b.top + pad("padding-top"), x1: b.right - pad("padding-right"), y1: b.bottom - pad("padding-bottom") };
        r = r ? { x0: Math.max(r.x0, c.x0), y0: Math.max(r.y0, c.y0), x1: Math.min(r.x1, c.x1), y1: Math.min(r.y1, c.y1) } : c;
      }
      return r;
    });
    let got = box ?? { x: NaN, y: NaN, width: NaN, height: NaN };
    if (clip && box) {
      const x0 = Math.max(box.x, clip.x0), y0 = Math.max(box.y, clip.y0);
      const x1 = Math.min(box.x + box.width, clip.x1), y1 = Math.min(box.y + box.height, clip.y1);
      got = x1 > x0 && y1 > y0 ? { x: x0, y: y0, width: x1 - x0, height: y1 - y0 } : { x: Math.min(x0, clip.x1), y: Math.min(y0, clip.y1), width: 0, height: 0 };
    }
    const diffs = [["x", n.x, got.x], ["y", n.y, got.y], ["w", n.w, got.width], ["h", n.h, got.height]]
      .filter(([, want, have]) => !(Math.abs(want - have) <= TOL));
    if (diffs.length) {
      failures.push(`${st.machine}/${st.state}/${n.id}: ` + diffs.map(([k, w, h]) => `${k} predicted ${w} browser ${h}`).join(", "));
    }
  }
}
// computed-style baseline (SUI-SPEC-M-VISUAL-STYLE): the look of every node of every state, as the browser computes
// it, reduced to one hash per state. A change in any colour, font, border, radius, shadow, display... of any node changes
// the hash; the baseline file changes only with a human decision (SAFEUI_UPDATE_STYLE_BASELINE=1 writes it).
const STYLE_PROPS = ["color", "backgroundColor", "fontSize", "fontWeight", "fontFamily", "borderTopWidth", "borderTopColor", "borderTopStyle", "borderTopLeftRadius", "boxShadow", "opacity", "display", "position", "zIndex", "overflowX", "overflowY", "textOverflow", "whiteSpace", "pointerEvents", "textAlign", "justifyContent", "alignItems", "flexDirection", "rowGap", "paddingTop", "paddingLeft"];
const fnv = (s) => {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h.toString(16).padStart(8, "0");
};
const baselineFile = resolve("tools/oracle/style-baseline.json");
const styleHashes = {};
for (const st of layout.states) {
  const m = cache.get(st.file).find((x) => x.id === st.machine);
  await page.setContent(`<!doctype html><body style="margin:0">${ui.renderToHtml(m.states[st.state.split("[")[0]].view, theme, ctxFor(m, st))}</body>`);
  const sig = await page.evaluate(({ ids, props }) => ids.map((id) => {
    const el = document.querySelector(`[data-safeui-id="${id}"]`);
    if (!el) return `${id}:missing`;
    const cs = getComputedStyle(el);
    return `${id}:` + props.map((p) => cs[p]).join("|");
  }).join("\n"), { ids: st.nodes.map((n) => n.id), props: STYLE_PROPS });
  styleHashes[`${st.file}|${st.machine}|${st.state}|${JSON.stringify(st.context ?? {})}`] = fnv(sig);
}
if (process.env.SAFEUI_UPDATE_STYLE_BASELINE === "1") {
  const sorted = Object.fromEntries(Object.entries(styleHashes).sort(([a], [b]) => (a < b ? -1 : 1)));
  writeFileSync(baselineFile, JSON.stringify(sorted, null, 1) + "\n");
  console.log(`oracle: style baseline written (${Object.keys(sorted).length} states)`);
} else if (existsSync(baselineFile)) {
  const base = JSON.parse(readFileSync(baselineFile, "utf8"));
  let diffs = 0;
  for (const [k, h] of Object.entries(styleHashes)) {
    if (base[k] === undefined) failures.push(`style baseline: new state ${k} (update the baseline after a human review)`);
    else if (base[k] !== h) (diffs++, failures.push(`style baseline: the look of ${k} changed`));
  }
  for (const k of Object.keys(base)) if (styleHashes[k] === undefined) failures.push(`style baseline: ${k} no longer exists`);
  console.log(`oracle: computed styles of ${Object.keys(styleHashes).length} states compared with the baseline (${diffs} changed)`);
}

// image baseline (SUI-SPEC-M-VISUAL-IMAGE): what every state looks like, as the screenshot reduced to an 8x8 grid of
// brightness (one hex digit, 16 levels, per cell), with the text hidden so fonts do not matter. Anti-aliasing moves a cell by less than two levels;
// a missing, moved or recoloured block moves several cells by more. A state fails when more than IMAGE_TOLERANCE cells
// differ by two levels or more. The baseline changes only with a human decision, like the style baseline.
const IMAGE_TOLERANCE = 3;
const imageFile = resolve("tools/oracle/image-baseline.json");
const imageHashes = {};
for (const st of layout.states) {
  const m = cache.get(st.file).find((x) => x.id === st.machine);
  await page.setContent(`<!doctype html><body style="margin:0">${ui.renderToHtml(m.states[st.state.split("[")[0]].view, theme, ctxFor(m, st))}</body>`);
  // text is hidden: glyph shapes differ between operating systems and fonts (the boxes are fixed, so rectangles and
  // computed styles already cover text); what is compared is blocks, backgrounds, borders, shadows and images
  await page.addStyleTag({ content: "*{color:transparent!important;text-shadow:none!important}::placeholder{color:transparent!important}" });
  const png = (await page.screenshot()).toString("base64");
  imageHashes[`${st.file}|${st.machine}|${st.state}|${JSON.stringify(st.context ?? {})}`] = await page.evaluate(async (b64) => {
    const bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
    const bmp = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
    const c = new OffscreenCanvas(8, 8);
    const g = c.getContext("2d");
    g.drawImage(bmp, 0, 0, 8, 8);
    const d = g.getImageData(0, 0, 8, 8).data;
    let hex = "";
    for (let i = 0; i < 64; i++) hex += Math.min(15, Math.floor((0.299 * d[i * 4] + 0.587 * d[i * 4 + 1] + 0.114 * d[i * 4 + 2]) / 16)).toString(16);
    return hex;
  }, png);
}
const bits = (a, b) => [...a].filter((ch, i) => Math.abs(parseInt(ch, 16) - parseInt(b[i], 16)) >= 2).length;
if (process.env.SAFEUI_UPDATE_IMAGE_BASELINE === "1") {
  const sorted = Object.fromEntries(Object.entries(imageHashes).sort(([x], [y]) => (x < y ? -1 : 1)));
  writeFileSync(imageFile, JSON.stringify(sorted, null, 1) + "\n");
  console.log(`oracle: image baseline written (${Object.keys(sorted).length} states)`);
} else if (existsSync(imageFile)) {
  const base = JSON.parse(readFileSync(imageFile, "utf8"));
  let moved = 0;
  for (const [k, h] of Object.entries(imageHashes)) {
    if (base[k] === undefined) failures.push(`image baseline: new state ${k} (update the baseline after a human review)`);
    else if (bits(base[k], h) > IMAGE_TOLERANCE) (moved++, failures.push(`image baseline: ${k} looks different (${bits(base[k], h)} of 64 cells changed by two brightness levels or more)`));
  }
  for (const k of Object.keys(base)) if (imageHashes[k] === undefined) failures.push(`image baseline: ${k} no longer exists`);
  console.log(`oracle: images of ${Object.keys(imageHashes).length} states compared with the baseline (${moved} changed beyond ${IMAGE_TOLERANCE} cells)`);
}

// the compiled client must produce the same rectangles as the reference renderer (SUI-SPEC-M-COMPILE)
let compiled = 0;
for (const st of layout.states) {
  const m = cache.get(st.file).find((x) => x.id === st.machine);
  const view = m.states[st.state.split("[")[0]].view;
  let out;
  try {
    out = ui.compileView(view, theme);
  } catch (e) {
    if (e instanceof ui.CompileError) continue;
    throw e;
  }
  const ctx = ctxFor(m, st);
  await page.setContent(`<!doctype html><body style="margin:0"><div id="app"></div></body>`);
  await page.evaluate(({ js, ctx }) => {
    const body = js.replace("export const deps", "const deps").replace("export function mount", "function mount");
    new Function(`${body}
mount(document.getElementById("app"), ${JSON.stringify(ctx)});`)();
  }, { js: out.js, ctx });
  for (const n of st.nodes) {
    const loc = page.locator(`#app [data-safeui-id="${n.id}"]`).first();
    const box = (await loc.count()) ? await clippedBox(loc) : null;
    const hidden = box === null;
    compiled++;
    if (hidden) {
      failures.push(`compiled ${st.machine}/${st.state}/${n.id}: not rendered by the compiled client`);
      continue;
    }
    const diffs = [["x", n.x, box.x], ["y", n.y, box.y], ["w", n.w, box.width], ["h", n.h, box.height]].filter(([, want, have]) => !(Math.abs(want - have) <= TOL));
    if (diffs.length) failures.push(`compiled ${st.machine}/${st.state}/${n.id}: ` + diffs.map(([k, w, h]) => `${k} predicted ${w} browser ${h}`).join(", "));
  }
}
console.log(`oracle: compiled client checked on ${compiled} rectangles`);
await browser.close();
if (failures.length) {
  console.error(`oracle: ${failures.length} mismatch(es) in ${checked} rectangles`);
  for (const f of failures) console.error("  - " + f);
  process.exit(1);
}
console.log(`oracle: OK (${checked} rectangles match the browser within ${TOL}px)`);
