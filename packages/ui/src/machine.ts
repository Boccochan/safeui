// Spec: SUI-SPEC-UI-MACHINE. All UI state is a statechart declared as data; no hooks, no effects.
import type { View } from "./view.ts";

export type StateDef<E extends string, S extends string> = {
  readonly view: View;
  /** Event name -> next state. Anything not listed is not a legal transition. */
  readonly on: Readonly<Partial<Record<E, S>>>;
  /** Declared timeout (SUI-SPEC-M-AFTER): the library has no timers; the host runtime fires this. */
  readonly after?: { readonly ms: number; readonly to: S };
};
export type Machine<S extends string, E extends string> = {
  readonly id: string;
  readonly initial: S;
  /** Initial values of the machine's data; inputs bind to these keys (SUI-SPEC-M-BIND). */
  readonly context?: Readonly<Record<string, string>>;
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
  return m.states[state].on[event] ?? state;
}

/** States reachable from `initial`, sorted. Unreachable declared states are a bug. */
export function reachable<S extends string, E extends string>(m: Machine<S, E>): S[] {
  const seen = new Set<S>([m.initial]);
  const queue: S[] = [m.initial];
  for (let s = queue.shift(); s !== undefined; s = queue.shift()) {
    const st = m.states[s];
    const nexts = [...(Object.values(st.on) as S[]), ...(st.after ? [st.after.to] : [])];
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
export const initialContext = (m: { readonly context?: Context }): Context => m.context ?? {};

/** Pure update: flip a toggle bound to `key` between off ("") and on ("on"). */
export const applyToggle = (ctx: Context, key: string): Context => ({
  ...ctx,
  [key]: (ctx[key] ?? "") === "" ? "on" : "",
});

/** Pure update: an input bound to `key` was edited to `value`. Other keys are untouched. */
export const applyInput = (ctx: Context, key: string, value: string): Context => ({
  ...ctx,
  [key]: value,
});
