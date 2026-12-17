// Spec: SUI-SPEC-UI-MACHINE. All UI state is a statechart declared as data; no hooks, no effects.
import { whenHolds, type View, type When } from "./view.ts";
import { cells } from "./render.ts";

/** Bounded integer context value (SUI-SPEC-M-INT-CONTEXT); changed only by `set` on transitions. */
export type IntSpec = { readonly kind: "int"; readonly value: number; readonly min: number; readonly max: number };
/** A closed set of string values (an enum) in context; `set` may only assign one of `options` (SUI-SPEC-M-CHOICE). */
export type ChoiceSpec = { readonly kind: "choice"; readonly value: string; readonly options: readonly string[] };
export const choice = (p: Omit<ChoiceSpec, "kind">): ChoiceSpec => ({ kind: "choice", ...p });
export const int = (p: Omit<IntSpec, "kind">): IntSpec => ({ kind: "int", ...p });
/** Text whose length is bounded by declaration (SUI-SPEC-M-TEXT-BOUND); the run-time rejects longer input. */
/** `narrow: true` accepts only single-width characters, so the worst case is one cell per character (else two). */
export type StringSpec = { readonly kind: "string"; readonly value: string; readonly maxLen: number; readonly narrow?: boolean };
/** A pure function registered for verification (SUI-SPEC-M-FN): the checker runs it over the declared domain. */
export type Fn<A extends readonly unknown[], R> = { readonly kind: "fn"; readonly run: (...args: A) => R };
export const fn = <A extends readonly unknown[], R>(run: (...args: A) => R): Fn<A, R> => ({ kind: "fn", run });
/** A value computed by a pure function from other keys (SUI-SPEC-M-DERIVED); behaves like a choice of `options`. */
export type DeriveSpec = {
  readonly kind: "derive";
  readonly from: readonly string[];
  /** A derived choice: the closed set of values the function may return. */
  readonly options?: readonly string[];
  /** A derived int (SUI-SPEC-M-DERIVED-INT): the declared range the function stays inside; use it like any int (shape size, list length, text). */
  readonly min?: number;
  readonly max?: number;
  readonly fn: Fn<[Readonly<Record<string, string | number>>], string | number>;
};
export const derive = (p: Omit<DeriveSpec, "kind">): DeriveSpec => ({ kind: "derive", ...p });
/** A value owned by the environment: idle | loading | empty | ok | error | timeout (SUI-SPEC-M-RESOURCE). */
/** `load` is the event that starts the request; `retry.max` bounds automatic retries (SUI-SPEC-M-RESOURCE-PROTOCOL). */
export type ResourceSpec = {
  readonly kind: "resource";
  readonly load?: string;
  readonly retry?: { readonly max: number };
  /** What happens to a request started while another is in flight: the newest answer wins, the old one is cancelled, they queue, or the new one is ignored (SUI-SPEC-M-RESOURCE-CONCURRENCY). */
  readonly concurrency?: "latest" | "cancel" | "queue" | "ignore";
  /** Named failure kinds (SUI-SPEC-M-RESOURCE-ERRORS): the value becomes `error.<kind>`; `recover` is the event that gets out of it (default `load`). */
  readonly errors?: Readonly<Record<string, { readonly recover?: string }>>;
};
export const resource = (p: Omit<ResourceSpec, "kind"> = {}): ResourceSpec => ({ kind: "resource", ...p });
/**
 * A live connection owned by the environment (SUI-SPEC-M-SOCKET): idle | connecting | open | reconnecting | closed | failed.
 * `open` is the event that connects; `retry.max` bounds reconnection after a drop; each message kind declares the one
 * `payload` it carries (a bounded value) and the reducer that applies it.
 */
export type SocketSpec = {
  readonly kind: "socket";
  readonly open: string;
  readonly retry: { readonly max: number };
  readonly messages?: Readonly<Record<string, { readonly payload?: IntSpec | ChoiceSpec | StringSpec; readonly update: Update }>>;
};
export const socket = (p: Omit<SocketSpec, "kind">): SocketSpec => ({ kind: "socket", ...p });
/**
 * A file the user picks (SUI-SPEC-M-FILE): idle | ready | rejected.type | rejected.size. `pick` is the event that opens the
 * host's file picker; the host reports what was chosen and the library judges it against `accept` and `maxKb`.
 */
export type FileSpec = { readonly kind: "file"; readonly pick: string; readonly accept: readonly string[]; readonly maxKb: number };
export const fileInput = (p: Omit<FileSpec, "kind">): FileSpec => ({ kind: "file", ...p });
/** What a picked file becomes: `ready`, or why it is rejected (type is judged before size). */
export function fileVerdict(spec: FileSpec, type: string, kb: number): "ready" | "rejected.type" | "rejected.size" {
  const hit = spec.accept.some((a) => (a.endsWith("/*") ? type.startsWith(a.slice(0, -1)) && type.length > a.length - 1 : a === type));
  return !hit ? "rejected.type" : kb > spec.maxKb ? "rejected.size" : "ready";
}
export const RESOURCE_STATES = ["idle", "loading", "empty", "ok", "error", "timeout"] as const;
/** Schema builders: `t.int`, `t.choice`, `t.text` (the same values as `int`, `choice`). */
export const t = {
  derive,
  int,
  choice,
  text: (p: Omit<StringSpec, "kind">): StringSpec => ({ kind: "string", ...p }),
};
/** A transition that also updates ints: "+n" / "-n" add, a number assigns, "$arg" stores the pressed button's `arg` (all clamped to min..max). */
/**
 * A whole-store reducer (SUI-SPEC-M-UPDATE): a pure function of the keys it `reads` (numbers for ints) and the pressed
 * button's arg that returns new values for some of the keys it `writes`. The checker runs it over the declared domain.
 */
export type Update = {
  readonly reads: readonly string[];
  readonly writes: readonly string[];
  /** The values it writes are all different; a patch that repeats one is ignored (SUI-SPEC-M-REORDER). */
  readonly distinct?: boolean;
  readonly fn: Fn<[Readonly<Record<string, string | number>>, string | number | undefined], Readonly<Record<string, string | number>>>;
};
export type Transition<S extends string> = {
  readonly to: S;
  /** Move keyboard focus to this node of the target state (SUI-SPEC-M-COMMANDS). */
  readonly focus?: string;
  /** Put the text of this context key on the clipboard (SUI-SPEC-M-COMMANDS). */
  readonly copy?: string;
  readonly set?: Readonly<Record<string, string | number | Fn<[number, string | undefined], number>>>;
  readonly update?: Update;
};

/** One branch of a guarded transition: the first whose `if` holds wins; the last has no `if` (SUI-SPEC-M-GUARDS). */
export type Branch<S extends string> = {
  readonly if?: When;
  readonly to: S;
  readonly set?: Readonly<Record<string, string | number | Fn<[number, string | undefined], number>>>;
  readonly update?: Update;
};

export type StateDef<E extends string, S extends string> = {
  readonly view: View;
  /** Event name -> next state. Anything not listed is not a legal transition. */
  readonly on: Readonly<Partial<Record<E, S | Transition<S> | readonly Branch<S>[]>>>;
  /** What is true about the context while in this state: a number, [min, max] for ints, option names for choices (SUI-SPEC-M-STATE-INVARIANTS). */
  readonly with?: Readonly<Record<string, number | readonly [number, number] | string | readonly string[]>>;
  /** Keyboard shortcuts of this state: chord (`ctrl+z`, `Delete`, `shift+ArrowLeft`) -> event (SUI-SPEC-M-KEYS). */
  readonly keys?: Readonly<Record<string, E>>;
  /** Declared timeout (SUI-SPEC-M-AFTER): the library has no timers; the host runtime fires this. */
  readonly after?:
    | { readonly ms: number; readonly to: S; readonly set?: Readonly<Record<string, string | number>> }
    | { readonly ms: number; readonly branches: readonly Branch<S>[] };
};
/** One step of a scenario (SUI-SPEC-M-SCENARIO): what the user or the environment does, or what must hold. */
export type ScenarioStep =
  | { readonly press: string; readonly arg?: string | number }
  | { readonly respond: string; readonly as?: string; readonly with?: Readonly<Record<string, string | number>> }
  | { readonly tick: number }
  | { readonly socket: string; readonly as?: "open" | "drop" | "close" }
  | { readonly message: string; readonly with?: string | number }
  | { readonly key: string }
  | { readonly file: string; readonly type: string; readonly kb: number }
  | { readonly input: Readonly<Record<string, string | number>> }
  | { readonly reload: "stored" | "empty" | "corrupt" | "full" | { readonly version: number; readonly values: Readonly<Record<string, string | number>> } }
  | { readonly environment: Readonly<Record<string, string>> }
  | {
      readonly expect: {
        readonly state?: string;
        readonly ctx?: Readonly<Record<string, string | number>>;
        readonly visible?: readonly string[];
        readonly hidden?: readonly string[];
        readonly focus?: string;
        readonly copied?: string;
      };
    };
export type Scenario = { readonly name: string; readonly steps: readonly ScenarioStep[] };

/** A pure function over the values it reads decides whether the route may be shown; otherwise the user goes to `else` (SUI-SPEC-M-ROUTE-GUARD). */
export type RouteGuard = { readonly reads: readonly string[]; readonly fn: Fn<[Readonly<Record<string, string | number>>], boolean>; readonly else: string };

export type Machine<S extends string, E extends string> = {
  readonly id: string;
  readonly initial: S;
  /** Initial values of the machine's data; inputs bind to these keys (SUI-SPEC-M-BIND). */
  readonly context?: Readonly<Record<string, string | IntSpec | ChoiceSpec | StringSpec>>;
  /** Computed values (SUI-SPEC-M-DERIVED): recomputed after every event; never set. */
  readonly derived?: Readonly<Record<string, DeriveSpec>>;
  /** Environment-owned states (network, time): every state that shows one must render all of them. */
  readonly resources?: Readonly<Record<string, ResourceSpec>>;
  /** Live connections (SUI-SPEC-M-SOCKET): every state that shows one renders every state of its connection. */
  readonly sockets?: Readonly<Record<string, SocketSpec>>;
  /** File picks (SUI-SPEC-M-FILE): every state that shows one renders every outcome. */
  readonly files?: Readonly<Record<string, FileSpec>>;
  /** Keys the environment owns (connectivity, role, feature flags): choices nothing in the app sets (SUI-SPEC-M-ENVIRONMENT). */
  readonly environment?: Readonly<Record<string, ChoiceSpec>>;
  /** URL patterns that lead to states; `:name` segments are bounded context keys (SUI-SPEC-M-ROUTE). */
  readonly routes?: readonly ({ readonly path: string; readonly state: string; readonly title?: string; readonly guard?: RouteGuard } | { readonly path: string; readonly redirect: string })[];
  /** The state an unknown URL shows. */
  readonly notFound?: string;
  /** Context keys that survive a reload through the host's storage port (SUI-SPEC-M-STORAGE). */
  readonly storage?: import("./storage.ts").StorageSpec;
  /** Deterministic scripts the checker runs against this machine (SUI-SPEC-M-SCENARIO). */
  readonly scenarios?: readonly Scenario[];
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
  const t = m.states[state].on[event] as TransitionValue<S> | undefined;
  // without a context a guarded transition falls back to its last (default) branch
  return t === undefined ? state : (targetsOf(t).at(-1) as S);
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
  const value: TransitionValue<S> =
    "branches" in a ? a.branches : a.set === undefined ? { to: a.to } : { to: a.to, set: a.set };
  const tmp = { ...m, states: { ...m.states, [state]: { ...m.states[state], on: { $after: value } } } } as unknown as Machine<S, E | "$after">;
  return applyEvent(tmp, state, ctx, "$after");
}

type TransitionValue<S extends string> = S | Transition<S> | readonly Branch<S>[];

/** The transition a value resolves to under a context: guarded branches pick the first whose `if` holds. */
function resolve<S extends string>(t: TransitionValue<S>, ctx: Readonly<Record<string, string>>): Transition<S> {
  if (typeof t === "string") return { to: t };
  if (Array.isArray(t)) {
    const branches = t as readonly Branch<S>[];
    const hit = (branches.find((b) => b.if === undefined || whenHolds(b.if, ctx)) ?? branches[branches.length - 1]) as Branch<S>;
    return { to: hit.to, ...(hit.set !== undefined ? { set: hit.set } : {}), ...(hit.update !== undefined ? { update: hit.update } : {}) };
  }
  return t as Transition<S>;
}

/** Every state a transition value can lead to. */
const targetsOf = <S extends string>(t: TransitionValue<S>): S[] =>
  typeof t === "string" ? [t] : Array.isArray(t) ? (t as readonly Branch<S>[]).map((b) => b.to) : [(t as Transition<S>).to];

/** Run a whole-store reducer on `ctx` and write what it returns (and may write, inside the declared domains) into `next`. */
function runUpdate<S extends string, E extends string>(m: Machine<S, E>, ctx: Context, next: Record<string, string>, update: Update, arg: string | number | undefined): void {
  // the reducer reads the context from before the transition; values outside a key's declared domain are rejected
  const read = Object.fromEntries(
    update.reads.map((k) => {
      const s = m.context?.[k];
      const v = ctx[k] ?? "";
      return [k, typeof s === "object" && s.kind === "int" ? Number(v) : v] as const;
    }),
  );
  const patch = update.fn.run(read, arg);
  if (update.distinct === true) {
    const vals = Object.values(patch).map(String);
    if (new Set(vals).size !== vals.length) return;
  }
  for (const [k, v] of Object.entries(patch)) {
    if (!update.writes.includes(k)) continue;
    const value = typeof v === "number" ? String(v) : v;
    const spec = m.context?.[k];
    if (spec === undefined || (m.derived !== undefined && k in m.derived) || (m.resources !== undefined && k in m.resources) || (m.environment !== undefined && k in m.environment)) continue;
    if (typeof spec === "object" && spec.kind === "int" && !(Number.isInteger(Number(value)) && Number(value) >= spec.min && Number(value) <= spec.max)) continue;
    if (typeof spec === "object" && spec.kind === "string" && [...value].length > spec.maxLen) continue; // rejected, not cut
    const accepted = typeof spec === "object" && spec.kind === "int" ? value : acceptValue(m, k, value);
    if (accepted !== undefined) next[k] = accepted;
  }
}

/**
 * A message arrived on an open socket (SUI-SPEC-M-SOCKET): `undefined` when its kind or payload is outside the
 * declaration (the message is dropped), else the context after the kind's reducer ran.
 */
export function applyMessage<S extends string, E extends string>(m: Machine<S, E>, ctx: Context, socket: string, kind: string, payload?: string | number): Context | undefined {
  const msg = m.sockets?.[socket]?.messages?.[kind];
  if (msg === undefined || payloadProblem(msg.payload, payload) !== undefined) return undefined;
  const next: Record<string, string> = { ...ctx };
  runUpdate(m, ctx, next, msg.update, payload);
  return withDerived(m, next);
}

/** Why a payload is outside what a message declares (`undefined` when it is inside). */
export function payloadProblem(p: IntSpec | ChoiceSpec | StringSpec | undefined, v: string | number | undefined): string | undefined {
  if (p === undefined) return v === undefined ? undefined : "the message carries no payload";
  if (v === undefined) return "the message needs a payload";
  if (p.kind === "int") return Number.isInteger(Number(v)) && Number(v) >= p.min && Number(v) <= p.max ? undefined : `${v} is not an integer in ${p.min}..${p.max}`;
  if (p.kind === "choice") return p.options.includes(String(v)) ? undefined : `${v} is not one of: ${p.options.join(", ")}`;
  return [...String(v)].length <= p.maxLen ? undefined : `longer than maxLen ${p.maxLen}`;
}

/** The values of a socket's connection (SUI-SPEC-M-SOCKET). */
export const SOCKET_STATES = ["idle", "connecting", "open", "reconnecting", "closed", "failed"] as const;

/** What the transition of `event` asks of the host once it has happened: the clipboard text, then the node to focus. */
export function commandsOf<S extends string, E extends string>(m: Machine<S, E>, state: S, ctxAfter: Context, event: E): { readonly copy?: string; readonly focus?: string } {
  const raw = m.states[state].on[event] as TransitionValue<S> | undefined;
  if (raw === undefined || typeof raw === "string" || Array.isArray(raw)) return {};
  const tr = raw as Transition<S>;
  return { ...(tr.copy !== undefined ? { copy: ctxAfter[tr.copy] ?? "" } : {}), ...(tr.focus !== undefined ? { focus: tr.focus } : {}) };
}

/** Pure transition that also applies `set` to the int context, clamped to each int's range. */
export function applyEvent<S extends string, E extends string>(
  m: Machine<S, E>,
  state: S,
  ctx: Context,
  event: E,
  arg?: string | number,
): { readonly state: S; readonly ctx: Context } {
  const raw0 = m.states[state].on[event] as TransitionValue<S> | undefined;
  if (raw0 === undefined) return { state, ctx };
  // a guard may test the pressed button's arg through the reserved key `$arg` (SUI-SPEC-M-GUARD-ARG)
  const t = resolve(raw0, arg === undefined ? ctx : { ...ctx, $arg: String(arg) });
  if (t.set === undefined && t.update === undefined) return { state: t.to, ctx: withDerived(m, ctx) };
  const next: Record<string, string> = { ...ctx };
  for (const [key, op] of Object.entries(t.set ?? {})) {
    const spec = m.context?.[key];
    if (spec === undefined) continue;
    if (typeof spec === "string" || spec.kind === "choice" || spec.kind === "string") {
      // string/choice keys are assigned a literal or the pressed button's arg
      const next_ = op === "$arg" ? String(arg) : String(op);
      if (typeof spec === "object" && spec.kind === "choice" && !spec.options.includes(next_)) continue;
      // a bounded text never exceeds its maxLen at run time (SUI-SPEC-M-TEXT-BOUND): longer values are rejected
      if (typeof spec === "object" && spec.kind === "string" && [...next_].length > spec.maxLen) continue;
      next[key] = next_;
      continue;
    }
    const cur = Number(ctx[key] ?? spec.value);
    if (typeof op === "object") {
      // a verified pure function (SUI-SPEC-M-FN-SET): an integer outside the int's range is rejected
      const r = op.run(cur, arg === undefined ? undefined : String(arg));
      if (Number.isInteger(r) && r >= spec.min && r <= spec.max) next[key] = String(r);
      continue;
    }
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
  if (t.update !== undefined) runUpdate(m, ctx, next, t.update, arg);
  return { state: t.to, ctx: withDerived(m, next) };
}

/** States reachable from `initial`, sorted. Unreachable declared states are a bug. */
export function reachable<S extends string, E extends string>(m: Machine<S, E>): S[] {
  const seen = new Set<S>([m.initial]);
  const queue: S[] = [m.initial];
  for (let s = queue.shift(); s !== undefined; s = queue.shift()) {
    const st = m.states[s];
    const nexts = [
      ...(Object.values(st.on) as TransitionValue<S>[]).flatMap(targetsOf),
      ...(st.after ? ("branches" in st.after ? st.after.branches.map((b) => b.to) : [st.after.to]) : []),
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

/** Recompute the derived keys of `m` from `ctx` (ints are passed as numbers); a result outside `options` is ignored. */
export function withDerived(
  m: { readonly context?: Readonly<Record<string, string | IntSpec | ChoiceSpec | StringSpec>>; readonly derived?: Readonly<Record<string, DeriveSpec>> },
  ctx: Context,
): Context {
  if (m.derived === undefined) return ctx;
  const next: Record<string, string> = { ...ctx };
  for (const [key, d] of Object.entries(m.derived)) {
    const args = Object.fromEntries(
      d.from.map((k) => {
        const spec = m.context?.[k];
        const v = next[k] ?? "";
        return [k, typeof spec === "object" && spec.kind === "int" ? Number(v) : v];
      }),
    );
    const r = d.fn.run(args);
    if (d.options !== undefined) {
      if (typeof r === "string" && d.options.includes(r)) next[key] = r;
    } else if (typeof r === "number" && Number.isInteger(r) && r >= (d.min ?? -Infinity) && r <= (d.max ?? Infinity)) {
      next[key] = String(r);
    }
  }
  return next;
}

/** Initial context of a machine (empty if none declared). */
export const initialContext = (m: {
  readonly context?: Readonly<Record<string, string | IntSpec | ChoiceSpec | StringSpec>>;
  readonly derived?: Readonly<Record<string, DeriveSpec>>;
  readonly resources?: Readonly<Record<string, ResourceSpec>>;
  readonly sockets?: Readonly<Record<string, SocketSpec>>;
  readonly files?: Readonly<Record<string, FileSpec>>;
  readonly environment?: Readonly<Record<string, ChoiceSpec>>;
}): Context =>
  withDerived(
    m,
    Object.fromEntries([
      ...Object.keys(m.resources ?? {}).map((k) => [k, "idle"] as const),
      ...Object.keys(m.sockets ?? {}).map((k) => [k, "idle"] as const),
      ...Object.keys(m.files ?? {}).map((k) => [k, "idle"] as const),
      ...Object.entries(m.environment ?? {}).map(([k, v]) => [k, v.value] as const),
      ...Object.entries(m.derived ?? {}).map(([k, d]) => [k, d.options !== undefined ? (d.options[0] ?? "") : String(d.min ?? 0)] as const),
      ...Object.entries(m.context ?? {}).map(([k, v]) => [k, typeof v === "string" ? v : String(v.value)] as const),
    ]),
  );

/** Pure update: flip a toggle bound to `key` between off ("") and on ("on"). */
export const applyToggle = (ctx: Context, key: string, m?: Parameters<typeof withDerived>[0]): Context => {
  const next = { ...ctx, [key]: (ctx[key] ?? "") === "" ? "on" : "" };
  return m === undefined ? next : withDerived(m, next);
};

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
  return withDerived(m, { ...ctx, [key]: String(Math.min(spec.max, Math.max(spec.min, Number(text)))) });
}

/**
 * The one place outside values enter the store (SUI-SPEC-M-BOUNDARY): an input edit is checked against the
 * declared schema of `key`, so the domain the checker enumerated is the domain the app can reach.
 * - bounded text (`t.text`): longer than maxLen is cut to maxLen (typing never fails);
 * - choice: a value that is not an option is rejected;
 * - int: digits only, clamped to min..max; anything else is rejected;
 * - a derived key is computed and cannot be written: rejected.
 * Rejected means the context is returned unchanged.
 */
export function acceptValue(
  m: { readonly context?: Readonly<Record<string, string | IntSpec | ChoiceSpec | StringSpec>>; readonly derived?: Readonly<Record<string, DeriveSpec>> },
  key: string,
  value: string,
): string | undefined {
  if (m.derived !== undefined && key in m.derived) return undefined;
  const spec = m.context?.[key];
  if (spec === undefined || typeof spec === "string") return value;
  switch (spec.kind) {
    case "string": {
      const chars = [...value].filter((c) => spec.narrow !== true || cells(c) === 1);
      return chars.slice(0, spec.maxLen).join("");
    }
    case "choice":
      return spec.options.includes(value) ? value : undefined;
    case "int":
      return /^-?\d+$/.test(value) ? String(Math.min(spec.max, Math.max(spec.min, Number(value)))) : undefined;
  }
}

/** Pure update: an input bound to `key` was edited to `value`. With the machine the value is validated by its schema (see `acceptValue`). Other keys are untouched. */
export const applyInput = (ctx: Context, key: string, value: string, m?: Parameters<typeof withDerived>[0]): Context => {
  if (m === undefined) return { ...ctx, [key]: value };
  const v = acceptValue(m, key, value);
  return v === undefined ? ctx : withDerived(m, { ...ctx, [key]: v });
};
