// Spec: SUI-SPEC-M-STORAGE. Persisting context keys through the host's storage port: what is written, and how stored data
// of any age or condition is read back. The checker's simulator implements the same rules (sim.rs).
import type { Context, Machine } from "./machine.ts";

export type StorageSpec = {
  readonly name: string;
  readonly keys: readonly string[];
  readonly version?: number;
  /** One entry per old version: recorded `samples` of what it wrote, and a pure function from the old values to new ones. */
  readonly migrate?: readonly { readonly from: number; readonly samples: readonly Readonly<Record<string, string | number>>[]; readonly fn: { readonly run: (old: Readonly<Record<string, string | number>>) => Readonly<Record<string, string | number>> } }[];
  /** Older versions are dropped instead of migrated. */
  readonly discardOlder?: boolean;
  /** A choice key (ok | failed) the app sets from the outcome of a write. */
  readonly status?: string;
};

/** The storage port: the host's localStorage, IndexedDB, a file... `set` returns false when the write failed (quota). */
export type StoragePort = { get(name: string): string | null; set(name: string, json: string): boolean };

/** What is written: the version and the values of the persisted keys (numbers for ints). */
export function serialize(m: Machine<string, string>, ctx: Context): string {
  const sp = m.storage!;
  const values: Record<string, string | number> = {};
  for (const k of sp.keys) {
    const spec = m.context?.[k];
    const v = ctx[k];
    if (v === undefined) continue;
    values[k] = typeof spec === "object" && spec.kind === "int" ? Number(v) : v;
  }
  return JSON.stringify({ v: sp.version ?? 1, values });
}

const okValue = (m: Machine<string, string>, k: string, v: unknown): string | undefined => {
  const spec = m.context?.[k];
  if (typeof spec === "object" && spec.kind === "int") {
    return typeof v === "number" && Number.isInteger(v) && v >= spec.min && v <= spec.max ? String(v) : undefined;
  }
  if (typeof v !== "string") return undefined;
  if (typeof spec === "object" && spec.kind === "choice") return spec.options.includes(v) ? v : undefined;
  if (typeof spec === "object" && spec.kind === "string") return [...v].length <= spec.maxLen ? v : undefined;
  return v;
};

/**
 * The values to restore from what the port returned. Corrupt, missing, newer or unmigratable data restores nothing;
 * older data is migrated one version at a time; every value is held to the key's declared domain, so storage can never
 * put the app in a state it could not reach otherwise.
 */
export function restore(m: Machine<string, string>, raw: string | null | undefined): Context {
  const sp = m.storage;
  if (sp === undefined || raw === null || raw === undefined) return {};
  let data: { v?: unknown; values?: unknown };
  try {
    data = JSON.parse(raw) as typeof data;
  } catch {
    return {};
  }
  if (typeof data !== "object" || data === null || typeof data.v !== "number" || typeof data.values !== "object" || data.values === null) return {};
  let version = data.v;
  let values = { ...(data.values as Record<string, unknown>) };
  const current = sp.version ?? 1;
  while (version < current) {
    const mg = sp.migrate?.find((x) => x.from === version);
    if (mg === undefined) return {};
    try {
      values = { ...values, ...mg.fn.run(values as Record<string, string | number>) };
    } catch {
      return {};
    }
    version++;
  }
  if (version !== current) return {};
  const out: Record<string, string> = {};
  for (const k of sp.keys) {
    const v = okValue(m, k, values[k]);
    if (v !== undefined) out[k] = v;
  }
  return out;
}
