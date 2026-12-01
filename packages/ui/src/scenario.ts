// Spec: SUI-SPEC-M-SCENARIO. Runs the scenarios of a machine with the run-time rules (applyEvent, applyAfter,
// derived keys, resource requests); the checker runs the same scripts in Rust (sim.rs) and a differential test
// keeps the two engines in agreement.
import { applyAfter, applyEvent, initialContext, withDerived, type Context, type Machine, type ResourceSpec, type Scenario, type ScenarioStep } from "./machine.ts";
import { whenHolds, type View } from "./view.ts";
import { normalizeChord } from "./keys.ts";
import { restore, serialize } from "./storage.ts";

export type ScenarioResult =
  | { readonly ok: true; readonly state: string; readonly ctx: Context }
  | { readonly ok: false; readonly step: number; readonly message: string };

/** Every value a resource can have (SUI-SPEC-M-RESOURCE, SUI-SPEC-M-RESOURCE-ERRORS). */
export const resourceStates = (r: ResourceSpec): string[] => [
  "idle",
  "loading",
  "empty",
  "ok",
  "timeout",
  ...(r.errors === undefined || Object.keys(r.errors).length === 0 ? ["error"] : Object.keys(r.errors).map((k) => `error.${k}`)),
];

const shown = (v: View, ctx: Context, out: Set<string>): void => {
  if ("when" in v && v.when !== undefined && !whenHolds(v.when, ctx)) return;
  out.add(v.id);
  if ("children" in v) for (const c of v.children) shown(c, ctx, out);
};

/** Ids of the nodes shown in `state` under `ctx`. */
export const visibleIds = (m: Machine<string, string>, state: string, ctx: Context): Set<string> => {
  const out = new Set<string>();
  shown(m.states[state]!.view, ctx, out);
  return out;
};

export function runScenario(m: Machine<string, string>, sc: Scenario): ScenarioResult {
  let state: string = m.initial;
  let ctx: Context = initialContext(m);
  let elapsed = 0;
  let stored: string | null = null; // what the storage port holds
  let full = false; // the port refuses writes
  const persist = (): void => {
    const sp = m.storage;
    if (sp === undefined) return;
    if (full) {
      if (sp.status !== undefined) ctx = { ...ctx, [sp.status]: "failed" };
      return;
    }
    stored = serialize(m, ctx);
    if (sp.status !== undefined) ctx = { ...ctx, [sp.status]: "ok" };
  };
  const fail = (step: number, message: string): ScenarioResult => ({ ok: false, step, message });
  let dirty = false;
  for (const [i, s] of sc.steps.entries()) {
    const n = i + 1;
    const step: ScenarioStep = s;
    // the previous step changed state: write the persisted keys now, so an expectation sees the status key
    if (dirty) persist();
    dirty = !("expect" in step) && !("reload" in step);
    if ("press" in step) {
      const handled = m.states[state]!.on[step.press] !== undefined;
      if (!handled) return fail(n, `the event \`${step.press}\` is not handled in state \`${state}\``);
      const r = applyEvent(m, state, ctx, step.press, step.arg);
      state = r.state;
      ctx = r.ctx;
      const loading: Record<string, string> = {};
      for (const [k, spec] of Object.entries(m.resources ?? {})) if (spec.load === step.press) loading[k] = "loading";
      ctx = withDerived(m, { ...ctx, ...loading });
    } else if ("respond" in step) {
      const spec = m.resources?.[step.respond];
      if (spec === undefined) return fail(n, `\`${step.respond}\` is not a resource of this machine`);
      if (ctx[step.respond] !== "loading") return fail(n, `\`${step.respond}\` answers, but no request is in flight`);
      const outcome = step.as ?? "ok";
      if (outcome === "idle" || outcome === "loading" || !resourceStates(spec).includes(outcome)) return fail(n, `\`${outcome}\` is not an answer of \`${step.respond}\``);
      let next: Context = { ...ctx, [step.respond]: outcome };
      for (const [k, v] of Object.entries(step.with ?? {})) {
        const r = applyEvent({ ...m, states: { [state]: { ...m.states[state]!, on: { $with: { to: state, set: { [k]: v } } } } } } as never, state, next, "$with" as never);
        next = r.ctx;
      }
      ctx = withDerived(m, next);
    } else if ("reload" in step) {
      const r = step.reload;
      full = r === "full";
      const raw = r === "stored" || r === "full" ? stored : r === "empty" ? null : r === "corrupt" ? "{not json" : JSON.stringify({ v: r.version, values: r.values });
      state = m.initial;
      elapsed = 0;
      ctx = initialContext(m);
      for (const k of Object.keys(m.resources ?? {})) ctx = { ...ctx, [k]: "idle" };
      ctx = withDerived(m, { ...ctx, ...restore(m, raw) });
    } else if ("key" in step) {
      const norm = normalizeChord(step.key);
      if (norm === undefined) return fail(n, `\`${step.key}\` is not a chord`);
      const ev = Object.entries(m.states[state]!.keys ?? {}).find(([c]) => normalizeChord(c) === norm)?.[1];
      if (ev === undefined) return fail(n, `the state \`${state}\` has no shortcut \`${norm}\``);
      if (m.states[state]!.on[ev] === undefined) return fail(n, `the event \`${ev}\` is not handled in state \`${state}\``);
      const r = applyEvent(m, state, ctx, ev);
      state = r.state;
      ctx = r.ctx;
    } else if ("environment" in step) {
      for (const [k, v] of Object.entries(step.environment)) {
        const spec = m.environment?.[k];
        if (spec === undefined) return fail(n, `\`${k}\` is not an environment key of this machine`);
        if (!spec.options.includes(v)) return fail(n, `\`${v}\` is not a value of the environment key \`${k}\``);
        ctx = { ...ctx, [k]: v };
      }
      ctx = withDerived(m, ctx);
    } else if ("tick" in step) {
      elapsed += step.tick;
      const after = m.states[state]!.after;
      if (after !== undefined && "ms" in after && elapsed >= after.ms) {
        const r = applyAfter(m, state, ctx);
        if (r.state !== state) elapsed = 0;
        state = r.state;
        ctx = r.ctx;
      }
    } else {
      const e = step.expect;
      if (e.state !== undefined && e.state !== state) return fail(n, `expected state \`${e.state}\`, but it is \`${state}\``);
      for (const [k, v] of Object.entries(e.ctx ?? {})) if ((ctx[k] ?? "") !== String(v)) return fail(n, `expected \`${k}\` to be \`${v}\`, but it is \`${ctx[k] ?? ""}\``);
      const vis = visibleIds(m, state, ctx);
      for (const id of e.visible ?? []) if (!vis.has(id)) return fail(n, `expected \`${id}\` to be shown, but it is hidden`);
      for (const id of e.hidden ?? []) if (vis.has(id)) return fail(n, `expected \`${id}\` to be hidden, but it is shown`);
    }
  }
  if (dirty) persist();
  return { ok: true, state, ctx };
}
