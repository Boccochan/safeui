// Side-by-side review page (SUI-SPEC-REVIEW).
// usage: node review.mjs <before-layout.json> <after-layout.json> <diff.json> <check.json> <outDir>
import { stripTypeScriptTypes } from "node:module";
import { chromium } from "playwright-core";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { resolve, join } from "node:path";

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

const [beforeP, afterP, diffP, checkP, outDir] = process.argv.slice(2);
// Screens may use TypeScript type annotations; `safeui check` accepts them, so the renderers must too.
const stripTypes = (src) => stripTypeScriptTypes(src, { mode: "strip" });
const ui = await import(pathToFileURL(resolve("packages/ui/src/index.ts")).href);
const read = (p) => JSON.parse(readFileSync(p, "utf8"));
const theme = {
  ...ui.defaultTheme,
  ...(read(afterP).colors ?? {}),
  ...Object.fromEntries(Object.entries(read(afterP).assets ?? {}).map(([k, v]) => ["asset:" + k, v])),
};
const before = read(beforeP), after = read(afterP), diff = read(diffP).changes, check = read(checkP);
mkdirSync(outDir, { recursive: true });

const COLORS = { added: "#1a9850", removed: "#d73027", moved: "#4575b4", resized: "#f46d43", moved_resized: "#f46d43" };
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

const sources = new Map();
function machineOf(file, id) {
  if (!sources.has(file)) {
    const registry = [];
    const env = { ...ui, machine: (m) => (registry.push(m), m) };
    const names = Object.keys(env);
    new Function(...names, `(function () {
${stripTypes(readFileSync(file, "utf8"))}
})();`)(...names.map((n) => env[n]));
    sources.set(file, registry);
  }
  return sources.get(file).find((m) => m.id === id);
}

const groups = new Map(); // machine/state -> {before?, after?, changes[]}
const touch = (m, s) => {
  const k = `${m}/${s}`;
  if (!groups.has(k)) groups.set(k, { machine: m, state: s, changes: [] });
  return groups.get(k);
};
for (const c of diff) touch(c.machine, c.state).changes.push(c);
for (const st of before.states) if (groups.has(`${st.machine}/${st.state}`)) touch(st.machine, st.state).before = st;
for (const st of after.states) if (groups.has(`${st.machine}/${st.state}`)) touch(st.machine, st.state).after = st;

const browser = await chromium.launch({ channel: process.env.SAFEUI_BROWSER ?? "msedge" });
const page = await browser.newPage({ viewport: after.viewport });

async function shoot(st, side, changes, name) {
  if (!st) return null;
  const m = machineOf(st.file, st.machine);
  await page.setContent(`<!doctype html><body style="margin:0;background:#fff">${ui.renderToHtml(m.states[st.state.split("[")[0]].view, theme, { ...ui.initialContext(m), ...(st.context ?? {}) })}</body>`);
  const plain = `${name}-${side}.png`;
  await page.screenshot({ path: join(outDir, plain) });
  const frames = changes
    .filter((c) => (side === "before" ? c.before : c.after))
    .map((c) => {
      const r = side === "before" ? c.before : c.after;
      const color = COLORS[c.change];
      const dash = c.derived ? "dashed" : "solid";
      return `<div data-safeui-overlay style="position:fixed;pointer-events:none;box-sizing:border-box;left:${r.x}px;top:${r.y}px;width:${r.w}px;height:${r.h}px;border:2px ${dash} ${color}"></div>`;
    });
  await page.evaluate((html) => document.body.insertAdjacentHTML("beforeend", html.join("")), frames);
  const framed = `${name}-${side}-framed.png`;
  await page.screenshot({ path: join(outDir, framed) });
  return framed;
}

let sections = "";
for (const g of [...groups.values()].sort((a, b) => `${a.machine}/${a.state}`.localeCompare(`${b.machine}/${b.state}`))) {
  const name = fileName(`${g.machine}-${g.state}`);
  const b = await shoot(g.before, "before", g.changes, name);
  const a = await shoot(g.after, "after", g.changes, name);
  const rows = g.changes.map((c) => `<li class="${c.change}${c.derived ? " derived" : ""}"><b>${esc(c.id)}</b> ${esc(c.change)}${c.derived ? " (follows parent)" : ""}</li>`).join("");
  sections += `<section><h2>${esc(g.machine)} / ${esc(g.state)}</h2><div class="pair"><figure><figcaption>before</figcaption>${b ? `<img src="${b}">` : "<em>state did not exist</em>"}</figure><figure><figcaption>after</figcaption>${a ? `<img src="${a}">` : "<em>state removed</em>"}</figure></div><ul>${rows}</ul></section>`;
}
await browser.close();

const reviews = check.diagnostics.filter((d) => d.severity === "needs_review");
const reviewHtml = reviews.length
  ? `<section><h2>Needs human review (${reviews.length})</h2><ul>${reviews.map((d) => `<li><b>${esc(d.code)}</b> ${esc(d.message)} <code>${esc(d.location.file)}:${d.location.line}</code></li>`).join("")}</ul></section>`
  : "";
const errors = check.diagnostics.filter((d) => d.severity === "error");
const errHtml = errors.length
  ? `<section><h2>Errors (${errors.length})</h2><ul>${errors.map((d) => `<li><b>${esc(d.code)}</b> ${esc(d.message)} <code>${esc(d.location.file)}:${d.location.line}</code></li>`).join("")}</ul></section>`
  : "";
const legend = Object.entries(COLORS).map(([k, c]) => `<span style="border:2px solid ${c};padding:0 6px;margin-right:6px">${k}</span>`).join("");
writeFileSync(join(outDir, "index.html"), `<!doctype html><meta charset="utf-8"><title>safeui review</title><style>body{font:14px system-ui;margin:16px}.pair{display:flex;gap:16px;flex-wrap:wrap}figure{margin:0}img{border:1px solid #ccc;max-width:100%}li.derived{opacity:.6}</style><h1>safeui review</h1><p>${legend} <span style="border:2px dashed #888;padding:0 6px">derived</span></p>${errHtml}${reviewHtml}${sections || "<p>No structural changes.</p>"}`);
console.log(`review: ${groups.size} changed state(s), ${reviews.length} needs_review, written to ${join(outDir, "index.html")}`);

// Machine-readable summary for CI comments (SUI-SPEC-REVIEW-CI).
const counts = {};
for (const c of diff) if (!c.derived) counts[c.change] = (counts[c.change] ?? 0) + 1;
writeFileSync(
  join(outDir, "summary.json"),
  JSON.stringify(
    {
      changed_states: groups.size,
      changes: counts,
      derived: diff.filter((c) => c.derived).length,
      needs_review: reviews.length,
      errors: errors.length,
    },
    null,
    2,
  ),
);
