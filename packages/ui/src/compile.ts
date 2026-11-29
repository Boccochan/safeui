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

export type Compiled = { readonly js: string; readonly whens: readonly Entry[]; readonly texts: readonly Entry[] };

/** Compile the view of one state. Throws `CompileError` for nodes the compiled client does not support yet. */
export function compileView(view: View, theme: Theme = defaultTheme): Compiled {
  const whens: Entry[] = [];
  const texts: Entry[] = [];
  const strip = (v: View): View => {
    if (v.kind === "input" || v.kind === "toggle" || v.kind === "select" || (v.kind === "progress" && v.bind !== undefined)) {
      throw new CompileError(`node \`${v.id}\` (${v.kind}) is bound to the context; the compiled client supports when/text only so far`);
    }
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
  for (const e of [...whens, ...texts]) for (const k of e.keys) (byKey.get(k) ?? byKey.set(k, new Set()).get(k)!).add(e.id);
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
export const deps = ${JSON.stringify(deps)};
export function mount(root, ctx) {
  root.innerHTML = HTML;
  const find = (id) => root.querySelector('[data-safeui-id="' + id + '"]');
  const w = WHEN.map(([id, f, keys]) => { const el = find(id); return { el, f, keys, d: el.style.display }; });
  const t = TEXT.map(([id, f, keys]) => ({ el: find(id), f, keys }));
  const hit = (keys, changed) => changed === undefined || keys.some((k) => changed.includes(k));
  const update = (c, changed) => {
    for (const x of w) if (hit(x.keys, changed)) x.el.style.display = x.f(c) ? x.d : "none";
    for (const x of t) if (hit(x.keys, changed)) x.el.textContent = x.f(c);
  };
  update(ctx);
  return { update };
}
`;
  return { js, whens, texts };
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
