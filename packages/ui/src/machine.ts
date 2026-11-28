// Spec: SUI-SPEC-UI-MACHINE. All UI state is a statechart declared as data; no hooks, no effects.
import type { View } from "./view.ts";

export type StateDef<E extends string, S extends string> = {
  readonly view: View;
  /** Event name -> next state. Anything not listed is not a legal transition. */
  readonly on: Readonly<Partial<Record<E, S>>>;
};
export type Machine<S extends string, E extends string> = {
  readonly id: string;
  readonly initial: S;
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
    for (const next of Object.values(m.states[s].on) as S[]) {
      if (!seen.has(next)) {
        seen.add(next);
        queue.push(next);
      }
    }
  }
  return [...seen].sort();
}
