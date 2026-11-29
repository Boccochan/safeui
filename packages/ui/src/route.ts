// Spec: SUI-SPEC-M-ROUTE. URLs are a projection of state; the checker proves print/match are inverse over the
// declared domain (route.rs) and this is the run-time implementation of the same two functions.
import type { Context, IntSpec, Machine, RouteGuard } from "./machine.ts";

export type Route = { readonly path: string; readonly state?: string; readonly title?: string; readonly redirect?: string; readonly guard?: RouteGuard };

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
  ctx: Context = {},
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
        if (route.redirect !== undefined) return hops < 8 ? matchRoute(m, route.redirect, ctx, hops + 1) : undefined;
        if (route.guard !== undefined) {
          const seen = Object.fromEntries(route.guard.reads.map((k) => [k, vals[k] ?? ctx[k] ?? ""]));
          const typed = Object.fromEntries(Object.entries(seen).map(([k, v]) => [k, typeof m.context?.[k] === "object" && (m.context[k] as { kind?: string }).kind === "int" ? Number(v) : v]));
          if (!route.guard.fn.run(typed)) return hops < 8 ? matchRoute(m, route.guard.else, ctx, hops + 1) : undefined;
        }
        return route.title === undefined ? { state: route.state!, ctx: vals } : { state: route.state!, ctx: vals, title: route.title };
      }
    }
  }
  return m.notFound === undefined ? undefined : { state: m.notFound, ctx: {} };
}

/**
 * Nested routes (SUI-SPEC-M-ROUTE-NEST): routes under `prefix` that share settings such as a guard. Returns flat routes,
 * so the checker proves URL <-> state for the whole tree; a child's own settings win over the shared ones.
 */
export function nest<R extends Route>(prefix: string, routes: readonly R[], shared: Partial<Route> = {}): R[] {
  return routes.map((r) => ({ ...shared, ...r, path: r.path === "/" ? prefix : prefix + r.path }) as R);
}
