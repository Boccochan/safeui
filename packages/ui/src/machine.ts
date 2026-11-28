// Spec: SUI-SPEC-UI-MACHINE. All UI state is a statechart declared as data; no hooks, no effects.
import type { View } from "./view.ts";

/** Bounded integer context value (SUI-SPEC-M-INT-CONTEXT); changed only by `set` on transitions. */
export type IntSpec = { readonly kind: "int"; readonly value: number; readonly min: number; readonly max: number };
/** A closed set of string values (an enum) in context; `set` may only assign one of `options` (SUI-SPEC-M-CHOICE). */
export type ChoiceSpec = { readonly kind: "choice"; readonly value: string; readonly options: readonly string[] };
export const choice = (p: Omit<ChoiceSpec, "kind">): ChoiceSpec => ({ kind: "choice", ...p });
export const int = (p: Omit<IntSpec, "kind">): IntSpec => ({ kind: "int", ...p });
/** A transition that also updates ints: "+n" / "-n" add, a number assigns, "$arg" stores the pressed button's `arg` (all clamped to min..max). */
export type Transition<S extends string> = {
  readonly to: S;
  readonly set?: Readonly<Record<string, string | number>>;
};

export type StateDef<E extends string, S extends string> = {
  readonly view: View;
  /** Event name -> next state. Anything not listed is not a legal transition. */
  readonly on: Readonly<Partial<Record<E, S | Transition<S>>>>;
  /** Declared timeout (SUI-SPEC-M-AFTER): the library has no timers; the host runtime fires this. */
  readonly after?: { readonly ms: number; readonly to: S; readonly set?: Readonly<Record<string, string | number>> };
};
export type Machine<S extends string, E extends string> = {
  readonly id: string;
  readonly initial: S;
  /** Initial values of the machine's data; inputs bind to these keys (SUI-SPEC-M-BIND). */
  readonly context?: Readonly<Record<string, string | IntSpec | ChoiceSpec>>;
  readonly states: Readonly<Record<S, StateDef<E, S>>>;
};

export const machine = <S extends string, E extends string>(
  m: Machine<S, E>,
): Machine<S, E> => m;

/** Pure transition: unknown events leave the state unchanged. */
export function transition<S extends string, E extends string>(
  m: Machine<S, E>,
  state: S,
  event: E,
): S {
  const t = m.states[state].on[event] as S | Transition<S> | undefined;
  return t === undefined ? state : targetOf(t);
}

/**
 * Pure update for a fired timeout (SUI-SPEC-M-AFTER-SET): go to `after.to` and apply `after.set` to
 * the int context exactly like a transition (clamped to min..max).
 */
export function applyAfter<S extends string, E extends string>(
  m: Machine<S, E>,
  state: S,
  ctx: Context,
): { readonly state: S; readonly ctx: Context } {
  const a = m.states[state].after;
  if (a === undefined) return { state, ctx };
  const tmp = { ...m, states: { ...m.states, [state]: { ...m.states[state], on: { $after: { to: a.to, set: a.set } } } } } as unknown as Machine<S, E | "$after">;
  return applyEvent(tmp, state, ctx, "$after");
}

/** Target state of a transition value. */
const targetOf = <S extends string>(t: S | Transition<S>): S => (typeof t === "string" ? t : t.to);

/** Pure transition that also applies `set` to the int context, clamped to each int's range. */
export function applyEvent<S extends string, E extends string>(
  m: Machine<S, E>,
  state: S,
  ctx: Context,
  event: E,
  arg?: string | number,
): { readonly state: S; readonly ctx: Context } {
  const t = m.states[state].on[event] as S | Transition<S> | undefined;
  if (t === undefined) return { state, ctx };
  if (typeof t === "string" || t.set === undefined) return { state: targetOf(t), ctx };
  const next: Record<string, string> = { ...ctx };
  for (const [key, op] of Object.entries(t.set)) {
    const spec = m.context?.[key];
    if (spec === undefined) continue;
    if (typeof spec === "string" || spec.kind === "choice") {
      // string/choice keys are assigned a literal or the pressed button's arg
      const next_ = op === "$arg" ? String(arg) : String(op);
      if (typeof spec === "object" && !spec.options.includes(next_)) continue;
      next[key] = next_;
      continue;
    }
    const cur = Number(ctx[key] ?? spec.value);
    const raw =
      typeof op === "number"
        ? op
        : op === "$arg"
          ? Number(arg)
          : /^[+-]/.test(op)
            ? cur + Number(op)
            : Number(op);
    next[key] = String(Math.min(spec.max, Math.max(spec.min, raw)));
  }
  return { state: targetOf(t), ctx: next };
}

/** States reachable from `initial`, sorted. Unreachable declared states are a bug. */
export function reachable<S extends string, E extends string>(m: Machine<S, E>): S[] {
  const seen = new Set<S>([m.initial]);
  const queue: S[] = [m.initial];
  for (let s = queue.shift(); s !== undefined; s = queue.shift()) {
    const st = m.states[s];
    const nexts = [
      ...(Object.values(st.on) as (S | Transition<S>)[]).map(targetOf),
      ...(st.after ? [st.after.to] : []),
    ];
    for (const next of nexts) {
      if (!seen.has(next)) {
        seen.add(next);
        queue.push(next);
      }
    }
  }
  return [...seen].sort();
}

export type Context = Readonly<Record<string, string>>;

/** Initial context of a machine (empty if none declared). */
export const initialContext = (m: {
  readonly context?: Readonly<Record<string, string | IntSpec | ChoiceSpec>>;
}): Context =>
  Object.fromEntries(
    Object.entries(m.context ?? {}).map(([k, v]) => [k, typeof v === "string" ? v : String(v.value)]),
  );

/** Pure update: flip a toggle bound to `key` between off ("") and on ("on"). */
export const applyToggle = (ctx: Context, key: string): Context => ({
  ...ctx,
  [key]: (ctx[key] ?? "") === "" ? "on" : "",
});

/**
 * Pure update for an input that edits an int (SUI-SPEC-M-WHEN-LOGIC): digits only, clamped to the
 * int's min..max; anything else (or empty) keeps the previous value.
 */
export function applyIntInput<S extends string, E extends string>(
  m: Machine<S, E>,
  ctx: Context,
  key: string,
  text: string,
): Context {
  const spec = m.context?.[key];
  if (typeof spec !== "object" || spec.kind !== "int" || !/^\d+$/.test(text)) return ctx;
  return { ...ctx, [key]: String(Math.min(spec.max, Math.max(spec.min, Number(text)))) };
}

/** Pure update: an input bound to `key` was edited to `value`. Other keys are untouched. */
export const applyInput = (ctx: Context, key: string, value: string): Context => ({
  ...ctx,
  [key]: value,
});
