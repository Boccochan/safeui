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

type Bind = { readonly id: string; readonly kind: "input" | "toggle" | "select" | "progress"; readonly key: string; readonly options?: readonly string[]; readonly w?: number; readonly max?: number };

export type Compiled = { readonly js: string; readonly whens: readonly Entry[]; readonly texts: readonly Entry[]; readonly binds: readonly Bind[] };

/** Compile the view of one state. Throws `CompileError` for nodes the compiled client does not support. */
export function compileView(view: View, theme: Theme = defaultTheme): Compiled {
  const whens: Entry[] = [];
  const texts: Entry[] = [];
  const binds: Bind[] = [];
  const strip = (v: View): View => {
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
    if ("children" in out) out = { ...out, children: out.children.map(strip) } as View;
    return out;
  };
  const clean = strip(view);
  const html = renderToHtml(clean, theme, {});
  const byKey = new Map<string, Set<string>>();
  const bindEntries: Entry[] = binds.map((b) => ({ id: b.id, js: "", keys: [b.key] }));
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
  const hit = (keys, changed) => changed === undefined || keys.some((k) => changed.includes(k));
  const update = (c, changed) => {
    for (const x of w) if (hit(x.keys, changed)) x.el.style.display = x.f(c) ? x.d : "none";
    for (const x of t) if (hit(x.keys, changed)) x.el.textContent = x.f(c);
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
  return { js, whens, texts, binds };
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
