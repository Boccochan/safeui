import type { View } from "./view.ts";
export type StateDef<E extends string, S extends string> = {
    readonly view: View;
    /** Event name -> next state. Anything not listed is not a legal transition. */
    readonly on: Readonly<Partial<Record<E, S>>>;
    /** Declared timeout (SUI-SPEC-M-AFTER): the library has no timers; the host runtime fires this. */
    readonly after?: {
        readonly ms: number;
        readonly to: S;
    };
};
export type Machine<S extends string, E extends string> = {
    readonly id: string;
    readonly initial: S;
    /** Initial values of the machine's data; inputs bind to these keys (SUI-SPEC-M-BIND). */
    readonly context?: Readonly<Record<string, string>>;
    readonly states: Readonly<Record<S, StateDef<E, S>>>;
};
export declare const machine: <S extends string, E extends string>(m: Machine<S, E>) => Machine<S, E>;
/** Pure transition: unknown events leave the state unchanged. */
export declare function transition<S extends string, E extends string>(m: Machine<S, E>, state: S, event: E): S;
/** States reachable from `initial`, sorted. Unreachable declared states are a bug. */
export declare function reachable<S extends string, E extends string>(m: Machine<S, E>): S[];
export type Context = Readonly<Record<string, string>>;
/** Initial context of a machine (empty if none declared). */
export declare const initialContext: (m: {
    readonly context?: Context;
}) => Context;
/** Pure update: an input bound to `key` was edited to `value`. Other keys are untouched. */
export declare const applyInput: (ctx: Context, key: string, value: string) => Context;
