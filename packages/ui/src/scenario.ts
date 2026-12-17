// Spec: SUI-SPEC-M-SCENARIO. Runs the scenarios of a machine with the run-time rules (applyEvent, applyAfter,
// derived keys, resource requests); the checker runs the same scripts in Rust (sim.rs) and a differential test
// keeps the two engines in agreement.
import { applyAfter, applyEvent, fileVerdict, applyInput, commandsOf, applyMessage, initialContext, payloadProblem, withDerived, type Context, type Machine, type ResourceSpec, type Scenario, type ScenarioStep } from "./machine.ts";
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
  let focus: string | undefined; // what the last commands asked of the host
  let copied: string | undefined;
  const attempts: Record<string, number> = {}; // reconnection attempts used since a socket last opened
  for (const [i, s] of sc.steps.entries()) {
    const n = i + 1;
    const step: ScenarioStep = s;
    // the previous step changed state: write the persisted keys now, so an expectation sees the status key
    if (dirty) persist();
    dirty = !("expect" in step) && !("reload" in step);
    if ("press" in step) {
      const handled = m.states[state]!.on[step.press] !== undefined;
      if (!handled) return fail(n, `the event \`${step.press}\` is not handled in state \`${state}\``);
      const from = state;
      const r = applyEvent(m, state, ctx, step.press, step.arg);
      state = r.state;
      ctx = r.ctx;
      const loading: Record<string, string> = {};
      for (const [k, spec] of Object.entries(m.resources ?? {})) if (spec.load === step.press) loading[k] = "loading";
      for (const [k, spec] of Object.entries(m.sockets ?? {})) {
        if (spec.open === step.press && ["idle", "closed", "failed"].includes(ctx[k] ?? "idle")) {
          loading[k] = "connecting";
          attempts[k] = 0;
        }
      }
      ctx = withDerived(m, { ...ctx, ...loading });
      const cmds = commandsOf(m, from, ctx, step.press);
      if (cmds.copy !== undefined) copied = cmds.copy;
      if (cmds.focus !== undefined) {
        if (!visibleIds(m, state, ctx).has(cmds.focus)) return fail(n, `\`${step.press}\` focuses \`${cmds.focus}\`, but it is hidden in state \`${state}\` under this context`);
        focus = cmds.focus;
      }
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
    } else if ("socket" in step) {
      const spec = m.sockets?.[step.socket];
      if (spec === undefined) return fail(n, `\`${step.socket}\` is not a socket of this machine`);
      const now = ctx[step.socket] ?? "";
      const as = step.as ?? "open";
      const used = attempts[step.socket] ?? 0;
      let next: string;
      if (as === "open" && (now === "connecting" || now === "reconnecting")) {
        attempts[step.socket] = 0;
        next = "open";
      } else if (as === "drop" && (now === "connecting" || now === "open" || now === "reconnecting")) {
        if (used < spec.retry.max) {
          attempts[step.socket] = used + 1;
          next = "reconnecting";
        } else next = "failed";
      } else if (as === "close" && now === "open") next = "closed";
      else if (as === "open" || as === "drop" || as === "close") return fail(n, `\`${step.socket}\` cannot ${as} while it is \`${now}\``);
      else return fail(n, `\`${as}\` is not something a socket does (open, drop or close)`);
      ctx = withDerived(m, { ...ctx, [step.socket]: next });
    } else if ("message" in step) {
      const [sock = "", kind = ""] = step.message.split(".");
      const spec = m.sockets?.[sock];
      if (spec === undefined) return fail(n, `\`${sock}\` is not a socket of this machine`);
      if (ctx[sock] !== "open") return fail(n, `protocol error: \`${kind}\` arrived on \`${sock}\` while it is \`${ctx[sock] ?? ""}\`, not open`);
      const msg = spec.messages?.[kind];
      if (msg === undefined) return fail(n, `\`${sock}\` declares no message \`${kind}\``);
      const why = payloadProblem(msg.payload, step.with);
      if (why !== undefined) return fail(n, `the payload of \`${kind}\` is rejected: ${why}`);
      ctx = applyMessage(m, ctx, sock, kind, step.with) ?? ctx;
      dirty = true;
    } else if ("reload" in step) {
      const r = step.reload;
      full = r === "full";
      const raw = r === "stored" || r === "full" ? stored : r === "empty" ? null : r === "corrupt" ? "{not json" : JSON.stringify({ v: r.version, values: r.values });
      state = m.initial;
      elapsed = 0;
      ctx = initialContext(m);
      for (const k of Object.keys(m.resources ?? {})) ctx = { ...ctx, [k]: "idle" };
      for (const k of Object.keys(attempts)) delete attempts[k];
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
    } else if ("file" in step) {
      const spec = m.files?.[step.file];
      if (spec === undefined) return fail(n, `\`${step.file}\` is not a file pick of this machine`);
      ctx = withDerived(m, { ...ctx, [step.file]: fileVerdict(spec, step.type, step.kb) });
    } else if ("input" in step) {
      for (const [k, v] of Object.entries(step.input)) {
        if (m.environment?.[k] !== undefined || m.derived?.[k] !== undefined || m.context?.[k] === undefined) return fail(n, `\`${k}\` is not a key the user can edit`);
        ctx = applyInput(ctx, k, String(v), m);
      }
      ctx = withDerived(m, ctx);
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
      if (e.focus !== undefined && e.focus !== focus) return fail(n, `expected focus on \`${e.focus}\`, but it is on \`${focus ?? "nothing"}\``);
      if (e.copied !== undefined && e.copied !== copied) return fail(n, `expected \`${e.copied}\` on the clipboard, but it holds \`${copied ?? "nothing"}\``);
      for (const [k, v] of Object.entries(e.ctx ?? {})) if ((ctx[k] ?? "") !== String(v)) return fail(n, `expected \`${k}\` to be \`${v}\`, but it is \`${ctx[k] ?? ""}\``);
      const vis = visibleIds(m, state, ctx);
      for (const id of e.visible ?? []) if (!vis.has(id)) return fail(n, `expected \`${id}\` to be shown, but it is hidden`);
      for (const id of e.hidden ?? []) if (vis.has(id)) return fail(n, `expected \`${id}\` to be hidden, but it is shown`);
    }
  }
  if (dirty) persist();
  return { ok: true, state, ctx };
}
