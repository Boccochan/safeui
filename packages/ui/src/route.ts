// Spec: SUI-SPEC-M-ROUTE. URLs are a projection of state; the checker proves print/match are inverse over the
// declared domain (route.rs) and this is the run-time implementation of the same two functions.
import type { Context, IntSpec, Machine } from "./machine.ts";

export type Route = { readonly path: string; readonly state?: string; readonly title?: string; readonly redirect?: string };

const encode = (s: string): string => [...new TextEncoder().encode(s)].map((b) => (/[A-Za-z0-9\-._~]/.test(String.fromCharCode(b)) ? String.fromCharCode(b) : `%${b.toString(16).toUpperCase().padStart(2, "0")}`)).join("");
const decode = (s: string): string | undefined => {
  try {
    return decodeURIComponent(s);
  } catch {
    return undefined;
  }
};

const accepts = (m: Machine<string, string>, key: string, v: string): boolean => {
  const spec = m.context?.[key];
  if (typeof spec !== "object") return false;
  if (spec.kind === "int") return /^-?\d+$/.test(v) && String(Number(v)) === v && Number(v) >= (spec as IntSpec).min && Number(v) <= (spec as IntSpec).max;
  if (spec.kind === "choice") return spec.options.includes(v);
  if (spec.kind === "string") return v !== "" && [...v].length <= spec.maxLen;
  return false;
};

const segs = (path: string): string[] => (path === "/" ? [] : path.slice(1).split("/"));

/** The URL of the state a route leads to, with the route's params taken from `ctx`. */
export function printRoute(r: Route, ctx: Context): string {
  const s = segs(r.path);
  return s.length === 0 ? "/" : "/" + s.map((p) => (p.startsWith(":") ? encode(ctx[p.slice(1)] ?? "") : p)).join("/");
}

/** The state and context values a URL stands for: the first route that accepts it, else `notFound`. */
export function matchRoute(
  m: Machine<string, string>,
  url: string,
  hops = 0,
): { readonly state: string; readonly ctx: Context; readonly title?: string } | undefined {
  const path = url.split(/[?#]/)[0] ?? "";
  const parts = path === "/" ? [] : path.startsWith("/") ? path.slice(1).split("/") : undefined;
  if (parts !== undefined) {
    for (const r of m.routes ?? []) {
      const rs = segs(r.path);
      if (rs.length !== parts.length) continue;
      const vals: Record<string, string> = {};
      const ok = rs.every((seg, i) => {
        if (!seg.startsWith(":")) return seg === parts[i];
        const v = decode(parts[i]!);
        if (v === undefined || !accepts(m, seg.slice(1), v)) return false;
        vals[seg.slice(1)] = v;
        return true;
      });
      if (ok) {
        const route = r as Route;
        if (route.redirect !== undefined) return hops < 8 ? matchRoute(m, route.redirect, hops + 1) : undefined;
        return route.title === undefined ? { state: route.state!, ctx: vals } : { state: route.state!, ctx: vals, title: route.title };
      }
    }
  }
  return m.notFound === undefined ? undefined : { state: m.notFound, ctx: {} };
}
