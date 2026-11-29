// Spec: SUI-SPEC-M-COMPILE. The compiler turns the view of one state into plain JavaScript that builds the DOM
// once and, when the context changes, updates only the nodes that read a changed key (Svelte-style; no
// virtual DOM, no hydration, no framework at run time). Output is a pure function of the view, so compiling
// twice gives the same text (compileHash). The static markup is produced by the reference renderer, so the
// compiled DOM and `renderToHtml` cannot disagree about styles; the browser oracle compares their rectangles.
import { renderToHtml, type Theme, defaultTheme } from "./render.ts";
import { resolveText, type ValExpr, type View, type When } from "./view.ts";

export class CompileError extends Error {}

const q = (s: string): string => JSON.stringify(s);
const val = (k: string): string => `(c[${q(k)}] ?? "")`;

/** A `when` as a JavaScript expression over the context object `c`; mirrors `whenHolds`. */
export function whenJs(w: When): string {
  if ("all" in w) return w.all.length === 0 ? "true" : `(${w.all.map(whenJs).join(" && ")})`;
  if ("any" in w) return w.any.length === 0 ? "false" : `(${w.any.map(whenJs).join(" || ")})`;
  if ("not" in w) return `!${whenJs(w.not)}`;
  const v = val(w.key);
  switch (w.is) {
    case "empty": return `(${v} === "")`;
    case "nonempty": return `(${v} !== "")`;
    case "shorterThan": return `([...${v}].length < ${w.n})`;
    case "differs": return `(${v} !== ${val(w.from)})`;
    case "same": return `(${v} === ${val(w.from)})`;
    case "equals": return `(${v} === ${q(w.value)})`;
    case "notEquals": return `(${v} !== ${q(w.value)})`;
    case "atLeast": return `(Number(${v}) >= ${w.n})`;
    case "atMost": return `(Number(${v}) <= ${w.n})`;
    case "above": return `(Number(${v}) > Number(c[${q(w.than)}] ?? 0))`;
    case "notAbove": return `!(Number(${v}) > Number(c[${q(w.than)}] ?? 0))`;
  }
}

export const whenKeys = (w: When): string[] => {
  if ("all" in w) return w.all.flatMap(whenKeys);
  if ("any" in w) return w.any.flatMap(whenKeys);
  if ("not" in w) return whenKeys(w.not);
  return [w.key, ...("from" in w ? [w.from] : []), ...("than" in w ? [w.than] : [])];
};

/** A text's content as a JavaScript expression over `c`; mirrors `resolveText`. */
function partJs(p: string | ValExpr): string {
  if (typeof p === "string") return q(p);
  if (p.terms !== undefined) {
    const t = p.terms.map((x) => `Number(${val(x.key)}) * ${x.times ?? 1}`).join(" + ");
    return `String(${t === "" ? "0" : t} + ${p.plus ?? 0})`;
  }
  if (p.count !== undefined) {
    const want = p.is === "empty" ? "true" : "false";
    return `String([${p.count.map(q).join(",")}].filter((k) => ((c[k] ?? "") === "") === ${want}).length)`;
  }
  if (p.key === undefined) return `""`;
  if (p.map !== undefined) return `(${JSON.stringify(p.map)}[${val(p.key)}] ?? "")`;
  if (p.times === undefined && p.plus === undefined && p.div === undefined) return val(p.key);
  return `String(Math.floor((Number(${val(p.key)}) * ${p.times ?? 1}) / ${p.div ?? 1} + 0.5) + ${p.plus ?? 0})`;
}
const partKeys = (p: string | ValExpr): string[] =>
  typeof p === "string" ? [] : [...(p.key !== undefined ? [p.key] : []), ...(p.terms?.map((t) => t.key) ?? []), ...(p.count ?? [])];

type Entry = { readonly id: string; readonly js: string; readonly keys: readonly string[] };

type CanvasBind = { readonly id: string; readonly zoom: string | null; readonly panX: string | null; readonly panY: string | null };
type ShapeBind = { readonly id: string; readonly keys: readonly (string | null)[]; readonly fillKey: string | null };
type Bind = { readonly id: string; readonly kind: "input" | "toggle" | "select" | "progress"; readonly key: string; readonly options?: readonly string[]; readonly w?: number; readonly max?: number };

export type Compiled = { readonly js: string; readonly whens: readonly Entry[]; readonly texts: readonly Entry[]; readonly binds: readonly Bind[]; readonly shapes: readonly ShapeBind[]; readonly canvases: readonly CanvasBind[] };

/** Compile the view of one state. Throws `CompileError` for nodes the compiled client does not support. */
export function compileView(view: View, theme: Theme = defaultTheme): Compiled {
  const whens: Entry[] = [];
  const texts: Entry[] = [];
  const binds: Bind[] = [];
  const shapes: ShapeBind[] = [];
  const canvases: CanvasBind[] = [];
  const strip = (v: View): View => {
    if (v.kind === "canvas" && (v.zoom || v.panX || v.panY)) canvases.push({ id: v.id, zoom: v.zoom?.key ?? null, panX: v.panX?.key ?? null, panY: v.panY?.key ?? null });
    if (v.kind === "shape" && v.label !== undefined && typeof v.label !== "string") {
      const parts = v.label;
      texts.push({ id: v.id, js: parts.map(partJs).join(" + ") || `""`, keys: [...new Set(parts.flatMap(partKeys))].sort() });
    }
    if (v.kind === "shape") {
      const k = (d: unknown): string | null => (typeof d === "object" && d !== null ? (d as { key: string }).key : null);
      const sb = { id: v.id, keys: [k(v.x), k(v.y), k(v.w), k(v.h)], fillKey: v.fillBy?.key ?? null };
      if (sb.keys.some((x) => x !== null) || sb.fillKey !== null) shapes.push(sb);
    }
    if (v.kind === "input" && v.bind !== undefined) binds.push({ id: v.id, kind: "input", key: v.bind });
    if (v.kind === "toggle") binds.push({ id: v.id, kind: "toggle", key: v.bind });
    if (v.kind === "select") binds.push({ id: v.id, kind: "select", key: v.bind, options: v.options });
    if (v.kind === "progress" && v.bind !== undefined) binds.push({ id: v.id, kind: "progress", key: v.bind, w: 8 * (v.cols ?? 20), max: v.max });
    const { when, ...rest } = v as View & { when?: When };
    if (when !== undefined) whens.push({ id: v.id, js: whenJs(when), keys: [...new Set(whenKeys(when))].sort() });
    let out = rest as View;
    if (v.kind === "text" && typeof v.content !== "string") {
      const parts = v.content;
      texts.push({ id: v.id, js: parts.map(partJs).join(" + ") || `""`, keys: [...new Set(parts.flatMap(partKeys))].sort() });
      out = { ...(out as typeof v), content: resolveText(parts, {}) } as View;
    }
    if (v.kind === "shape" && v.label !== undefined && typeof v.label !== "string") out = { ...(out as typeof v), label: resolveText(v.label, {}) } as View;
    if ("children" in out) out = { ...out, children: out.children.map(strip) } as View;
    return out;
  };
  const clean = strip(view);
  const html = renderToHtml(clean, theme, {});
  const byKey = new Map<string, Set<string>>();
  const bindEntries: Entry[] = [
    ...binds.map((b) => ({ id: b.id, js: "", keys: [b.key] })),
    ...shapes.map((s) => ({ id: s.id, js: "", keys: [...s.keys.filter((x): x is string => x !== null), ...(s.fillKey ? [s.fillKey] : [])] })),
    ...canvases.map((c) => ({ id: c.id, js: "", keys: [c.zoom, c.panX, c.panY].filter((x): x is string => x !== null) })),
  ];
  for (const e of [...whens, ...texts, ...bindEntries]) for (const k of e.keys) (byKey.get(k) ?? byKey.set(k, new Set()).get(k)!).add(e.id);
  const deps = Object.fromEntries([...byKey.entries()].sort(([a], [b]) => (a < b ? -1 : 1)).map(([k, ids]) => [k, [...ids].sort()]));
  const fnList = (es: readonly Entry[]): string =>
    es.map((e) => `  [${q(e.id)}, (c) => ${e.js}, ${JSON.stringify(e.keys)}]`).join(",\n");
  const js = `// compiled by @safeui/ui (SUI-SPEC-M-COMPILE): do not edit
const HTML = ${q(html)};
const WHEN = [
${fnList(whens)}
];
const TEXT = [
${fnList(texts)}
];
const BIND = ${JSON.stringify(binds.map((b) => [b.id, b.kind, b.key, b.options ?? null, b.w ?? null, b.max ?? null]))};
const CANVASES = ${JSON.stringify(canvases.map((c) => [c.id, c.zoom, c.panX, c.panY]))};
const SHAPES = ${JSON.stringify(shapes.map((s) => [s.id, s.keys, s.fillKey]))};
const THEME = ${JSON.stringify(theme)};
const ON = ${q(theme.primary ?? "primary")};
const OFF = "#fff";
const WHITE = ${q(theme.white ?? "white")};
export const deps = ${JSON.stringify(deps)};
export function mount(root, ctx) {
  root.innerHTML = HTML;
  const find = (id) => root.querySelector('[data-safeui-id="' + id + '"]');
  const w = WHEN.map(([id, f, keys]) => { const el = find(id); return { el, f, keys, d: el.style.display }; });
  const t = TEXT.map(([id, f, keys]) => ({ el: find(id), f, keys }));
  const b = BIND.map(([id, kind, key, options, pw, max]) => ({ el: find(id), kind, key, options, pw, max }));
  const cv = CANVASES.map(([id, zoom, panX, panY]) => ({ el: find(id), zoom, panX, panY }));
  const sh = SHAPES.map(([id, keys, fillKey]) => ({ el: find(id), keys, fillKey }));
  const hit = (keys, changed) => changed === undefined || keys.some((k) => changed.includes(k));
  const update = (c, changed) => {
    for (const x of w) if (hit(x.keys, changed)) x.el.style.display = x.f(c) ? x.d : "none";
    for (const x of t) if (hit(x.keys, changed)) x.el.textContent = x.f(c);
    for (const x of cv) {
      if (!hit([x.zoom, x.panX, x.panY].filter((k) => k !== null), changed)) continue;
      const z = (x.zoom === null ? 100 : Number(c[x.zoom] ?? 100)) / 100;
      const px = x.panX === null ? 0 : Number(c[x.panX] ?? 0);
      const py = x.panY === null ? 0 : Number(c[x.panY] ?? 0);
      x.el.firstChild.style.transform = "translate(" + (-px * z) + "px," + (-py * z) + "px) scale(" + z + ")";
    }
    for (const x of sh) {
      const used = [...x.keys.filter((k) => k !== null), ...(x.fillKey ? [x.fillKey] : [])];
      if (!hit(used, changed)) continue;
      const n = (k) => Number(c[k] ?? 0);
      if (x.keys[0] !== null) x.el.style.left = n(x.keys[0]) + "px";
      if (x.keys[1] !== null) x.el.style.top = n(x.keys[1]) + "px";
      if (x.keys[2] !== null) x.el.style.width = n(x.keys[2]) + "px";
      if (x.keys[3] !== null) x.el.style.height = n(x.keys[3]) + "px";
      if (x.fillKey) x.el.style.background = THEME[c[x.fillKey] ?? ""] ?? c[x.fillKey] ?? "";
    }
    for (const x of b) {
      if (!hit([x.key], changed)) continue;
      const v = c[x.key] ?? "";
      if (x.kind === "input") x.el.value = v;
      else if (x.kind === "toggle") {
        const on = v !== "";
        x.el.setAttribute("aria-checked", String(on));
        x.el.firstChild.style.background = on ? ON : OFF;
      } else if (x.kind === "select") {
        x.options.forEach((o, i) => {
          const on = o === v, e = x.el.children[i];
          e.setAttribute("aria-checked", String(on));
          e.style.background = on ? ON : "#e8e8e8";
          e.style.color = on ? WHITE : "inherit";
        });
      } else {
        const n = Number(v);
        x.el.setAttribute("aria-valuenow", String(n));
        x.el.firstChild.style.width = Math.round((x.pw * Math.min(Math.max(n, 0), x.max)) / x.max) + "px";
      }
    }
  };
  update(ctx);
  return { update };
}
`;
  return { js, whens, texts, binds, shapes, canvases };
}

/** FNV-1a hash of the compiled text: the determinism gate compiles twice and compares. */
export const compileHash = (js: string): string => {
  let h = 0x811c9dc5;
  for (let i = 0; i < js.length; i++) {
    h ^= js.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h.toString(16).padStart(8, "0");
};
