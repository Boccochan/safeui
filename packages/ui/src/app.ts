// Spec: SUI-SPEC-M-APP. The run time of a compiled app: event wiring, transition execution, timeouts, resource
// requests and URL sync. Everything outside the pure core is a port the host injects (a driver that shows the
// state, a timer, a navigator); the app never touches `window`, `Date` or `fetch` itself.
import { applyAfter, applyEvent, fileVerdict, commandsOf, applyInput, applyMessage, applyToggle, initialContext, withDerived, type Context, type Machine } from "./machine.ts";
import { compileView, type Compiled } from "./compile.ts";
import { defaultTheme, type Theme } from "./render.ts";
import { matchRoute, printRoute } from "./route.ts";
import { chordOf, normalizeChord } from "./keys.ts";
import { restore, serialize, type StoragePort } from "./storage.ts";
import { resourceStates } from "./scenario.ts";

/** What shows a state: the DOM in a browser, a recorder in tests. */
export type Driver = {
  /** The state changed: build its view for `ctx`. */
  mount(state: string, ctx: Context): void;
  /** Same state, some keys changed. */
  update(ctx: Context, changed: readonly string[]): void;
};
export type Ports = {
  /** Start a timer; returns a handle for `clearTimer`. */
  setTimer(fn: () => void, ms: number): unknown;
  clearTimer(handle: unknown): void;
  /** The URL should now be `url` (history port). */
  navigate?(url: string): void;
  /** The page title should now be `title` (SUI-SPEC-M-ROUTE-EXTRAS). */
  setTitle?(title: string): void;
  /** Persisted keys are read at start and written when they change (SUI-SPEC-M-STORAGE). */
  storage?: StoragePort;
  /** The user should pick a file: the host opens its picker (restricted to `accept`) and later calls `file`. */
  pickFile?(name: string, accept: readonly string[], maxKb: number): void;
  /** Put `text` on the clipboard (SUI-SPEC-M-COMMANDS). */
  copy?(text: string): void;
  /** Move keyboard focus to the node `id` of the state just shown (SUI-SPEC-M-COMMANDS). */
  focus?(id: string): void;
  /** A socket should connect (attempt 0) or reconnect (attempt n): the host opens it and reports `socket`. */
  connect?(socket: string, attempt: number): void;
  /** A resource's request started: the host performs it and later calls `respond`. */
  request?(resource: string, event: string, seq?: number): void;
  /** The request `seq` of `resource` was superseded (policy `cancel`): the host may abort it. */
  cancel?(resource: string, seq: number): void;
};

export type App = {
  state(): string;
  ctx(): Context;
  /** A button / toggle / select / input of the current view fired. */
  dispatch(event: string, arg?: string | number): void;
  /** An input bound to `key` was edited. */
  input(key: string, value: string): void;
  /** A toggle bound to `key` was flipped. */
  toggle(key: string): void;
  /** The environment answers the request in flight. */
  respond(resource: string, outcome: string, values?: Readonly<Record<string, string | number>>, seq?: number): void;
  /** The connection of `socket` changed: opened, was dropped (reconnects up to `retry.max` times, then fails) or was closed by the server. */
  socket(socket: string, what: "open" | "drop" | "close"): void;
  /** A message of `kind` arrived on `socket`: dropped unless the socket is open and the payload is inside its declaration. */
  message(socket: string, kind: string, payload?: string | number): void;
  /** The user picked a file: its media type and size in kilobytes. The pick becomes ready or says why it was rejected. */
  file(name: string, type: string, kb: number): void;
  /** A keyboard chord was pressed (`ctrl+z`): runs the current state's shortcut, if it has one. Returns whether one ran. */
  key(chord: string): boolean;
  /** The environment changed `key` (the network dropped, the role changed). */
  environment(key: string, value: string): void;
  /** The browser went to `url` (back/forward, a link, the first load). */
  go(url: string): void;
  stop(): void;
};

const changedKeys = (a: Context, b: Context): string[] => [...new Set([...Object.keys(a), ...Object.keys(b)])].filter((k) => (a[k] ?? "") !== (b[k] ?? "")).sort();

export function createApp(m: Machine<string, string>, driver: Driver, ports: Ports, url?: string): App {
  let state: string = m.initial;
  let ctx: Context = initialContext(m);
  for (const k of Object.keys(m.resources ?? {})) ctx = { ...ctx, [k]: "idle" };
  for (const k of Object.keys(m.sockets ?? {})) ctx = { ...ctx, [k]: "idle" };
  for (const k of Object.keys(m.files ?? {})) ctx = { ...ctx, [k]: "idle" };
  const attempts: Record<string, number> = {}; // reconnection attempts used since a socket last opened
  // what the user saved last time (held to the declared domains, migrated if it is old)
  if (m.storage !== undefined && ports.storage !== undefined) ctx = withDerived(m, { ...ctx, ...restore(m, ports.storage.get(m.storage.name)) });
  // requests per resource: the newest sequence number, and how many started while one was in flight (policy queue)
  const seqs: Record<string, { current: number; queued: number }> = {};
  let timer: unknown;
  const arm = (): void => {
    if (timer !== undefined) ports.clearTimer(timer);
    timer = undefined;
    const after = m.states[state]!.after;
    if (after !== undefined && "ms" in after) {
      const entered = state;
      timer = ports.setTimer(() => {
        timer = undefined;
        if (state === entered) apply(applyAfter(m, state, ctx));
      }, after.ms);
    }
  };
  const urlOf = (): string | undefined => {
    const r = (m.routes ?? []).find((x) => "state" in x && x.state === state);
    return r === undefined ? undefined : printRoute(r, ctx);
  };
  const apply = (next: { readonly state: string; readonly ctx: Context }, silent = false): void => {
    const prev = ctx;
    const moved = next.state !== state;
    state = next.state;
    ctx = next.ctx;
    // persisted keys that changed are written through the port; a failed write is visible in the status key
    if (m.storage !== undefined && ports.storage !== undefined && m.storage.keys.some((k) => (prev[k] ?? "") !== (ctx[k] ?? ""))) {
      const ok = ports.storage.set(m.storage.name, serialize(m, ctx));
      if (m.storage.status !== undefined) ctx = { ...ctx, [m.storage.status]: ok ? "ok" : "failed" };
    }
    if (moved) {
      driver.mount(state, ctx);
      arm();
      const u = urlOf();
      if (!silent && u !== undefined) ports.navigate?.(u);
      const title = (m.routes ?? []).find((x) => "state" in x && x.state === state);
      if (title !== undefined && "title" in title && title.title !== undefined) ports.setTitle?.(title.title);
    } else {
      const ch = changedKeys(prev, ctx);
      if (ch.length > 0) driver.update(ctx, ch);
    }
  };
  const app: App = {
    state: () => state,
    ctx: () => ctx,
    dispatch(event, arg) {
      if (m.states[state]!.on[event] === undefined) return;
      const from = state;
      const r = applyEvent(m, state, ctx, event, arg);
      let next = r.ctx;
      for (const [k, spec] of Object.entries(m.resources ?? {})) {
        if (spec.load === event) {
          const s = (seqs[k] ??= { current: 0, queued: 0 });
          const inFlight = ctx[k] === "loading";
          if (inFlight && spec.concurrency === "ignore") continue; // the second press does nothing
          if (inFlight && spec.concurrency === "queue") {
            s.queued++; // starts when the first answer arrives
            continue;
          }
          if (inFlight && spec.concurrency === "cancel") ports.cancel?.(k, s.current);
          s.current++;
          next = { ...next, [k]: "loading" };
          ports.request?.(k, event, s.current);
        }
      }
      for (const [k, spec] of Object.entries(m.sockets ?? {})) {
        if (spec.open === event && ["idle", "closed", "failed"].includes(ctx[k] ?? "idle")) {
          next = { ...next, [k]: "connecting" };
          attempts[k] = 0;
          ports.connect?.(k, 0);
        }
      }
      apply({ state: r.state, ctx: withDerived(m, next) });
      for (const [k, spec] of Object.entries(m.files ?? {})) if (spec.pick === event) ports.pickFile?.(k, spec.accept, spec.maxKb);
      const cmds = commandsOf(m, from, ctx, event);
      if (cmds.copy !== undefined) ports.copy?.(cmds.copy);
      if (cmds.focus !== undefined) ports.focus?.(cmds.focus);
    },
    socket(name, what) {
      const spec = m.sockets?.[name];
      const now = ctx[name];
      if (spec === undefined) return;
      let next: string;
      if (what === "open" && (now === "connecting" || now === "reconnecting")) {
        attempts[name] = 0;
        next = "open";
      } else if (what === "drop" && (now === "connecting" || now === "open" || now === "reconnecting")) {
        const used = attempts[name] ?? 0;
        if (used < spec.retry.max) {
          attempts[name] = used + 1;
          next = "reconnecting";
          ports.connect?.(name, used + 1);
        } else next = "failed";
      } else if (what === "close" && now === "open") next = "closed";
      else return;
      apply({ state, ctx: withDerived(m, { ...ctx, [name]: next }) });
    },
    file(name, type, kb) {
      const spec = m.files?.[name];
      if (spec === undefined) return;
      apply({ state, ctx: withDerived(m, { ...ctx, [name]: fileVerdict(spec, type, kb) }) });
    },
    message(name, kind, payload) {
      if (ctx[name] !== "open") return;
      const next = applyMessage(m, ctx, name, kind, payload);
      if (next !== undefined) apply({ state, ctx: next });
    },
    input: (key, value) => apply({ state, ctx: applyInput(ctx, key, value, m) }),
    toggle: (key) => apply({ state, ctx: applyToggle(ctx, key, m) }),
    respond(resource, outcome, values = {}, seq) {
      const spec = m.resources?.[resource];
      if (spec === undefined || ctx[resource] !== "loading" || outcome === "idle" || outcome === "loading" || !resourceStates(spec).includes(outcome)) return;
      const s = (seqs[resource] ??= { current: 0, queued: 0 });
      // an answer to a superseded request must not overwrite the newer one (policies latest and cancel)
      if (seq !== undefined && seq !== s.current && (spec.concurrency === "latest" || spec.concurrency === "cancel")) return;
      if (s.queued > 0) {
        // policy queue: this answer is not shown; the next queued request starts now
        s.queued--;
        s.current++;
        ports.request?.(resource, spec.load ?? "", s.current);
        return;
      }
      let next: Context = { ...ctx, [resource]: outcome };
      for (const [k, v] of Object.entries(values)) next = { ...next, [k]: String(v) };
      apply({ state, ctx: withDerived(m, next) });
    },
    key(chord) {
      const norm = normalizeChord(chord);
      if (norm === undefined) return false;
      const ev = Object.entries(m.states[state]!.keys ?? {}).find(([c]) => normalizeChord(c) === norm)?.[1];
      if (ev === undefined || m.states[state]!.on[ev] === undefined) return false;
      app.dispatch(ev);
      return true;
    },
    environment(key, value) {
      const spec = m.environment?.[key];
      if (spec === undefined || !spec.options.includes(value)) return;
      apply({ state, ctx: withDerived(m, { ...ctx, [key]: value }) });
    },
    go(target) {
      const hit = matchRoute(m, target, ctx);
      if (hit === undefined) return;
      apply({ state: hit.state, ctx: { ...ctx, ...hit.ctx } }, true);
    },
    stop() {
      if (timer !== undefined) ports.clearTimer(timer);
      timer = undefined;
    },
  };
  driver.mount(state, ctx);
  arm();
  if (url !== undefined) app.go(url);
  return app;
}

/** A driver that shows states with the compiled client in a DOM element (the browser glue). */
export function domDriver(
  m: Machine<string, string>,
  root: { innerHTML: string; querySelector(sel: string): unknown; addEventListener(type: string, fn: (e: unknown) => void): void },
  app: () => App,
  theme: Theme = defaultTheme,
): Driver {
  const cache = new Map<string, Compiled>();
  let handle: { update(c: Context, changed?: string[]): void } | undefined;
  type El = { closest(sel: string): El | null; getAttribute(k: string): string | null; value?: string };
  const hit = (e: unknown, sel: string): El | null => ((e as { target?: El }).target?.closest(sel)) ?? null;
  root.addEventListener("click", (e) => {
    const press = hit(e, "[data-safeui-on-press]");
    if (press) return app().dispatch(press.getAttribute("data-safeui-on-press")!, press.getAttribute("data-safeui-arg") ?? undefined);
    const opt = hit(e, "[data-safeui-option]");
    const group = hit(e, "[data-safeui-on-select]");
    if (opt && group) {
      app().input(group.getAttribute("data-safeui-bind")!, opt.getAttribute("data-safeui-option")!);
      return app().dispatch(group.getAttribute("data-safeui-on-select")!, opt.getAttribute("data-safeui-option")!);
    }
    const tog = hit(e, "[data-safeui-on-toggle]");
    if (tog) {
      app().toggle(tog.getAttribute("data-safeui-bind")!);
      app().dispatch(tog.getAttribute("data-safeui-on-toggle")!);
    }
  });
  // dragging a shape moves its x and y int keys with the pointer (clamped to their declared ranges by the app)
  let drag: { el: El & { setPointerCapture?(id: number): void }; xKey: string | undefined; yKey: string | undefined; scale: number; x0: number; y0: number; px: number; py: number } | undefined;
  root.addEventListener("pointerdown", (e) => {
    const el = hit(e, "[data-safeui-drag]");
    if (!el) return;
    const ev = e as { clientX: number; clientY: number; pointerId?: number };
    const xKey = el.getAttribute("data-safeui-x") ?? undefined;
    const yKey = el.getAttribute("data-safeui-y") ?? undefined;
    const c = app().ctx();
    // inside a zoomed canvas one screen pixel is 100/zoom content units
    const zoomKey = (el as { closest(s: string): { getAttribute(k: string): string | null } | null }).closest("[data-safeui-zoom]")?.getAttribute("data-safeui-zoom");
    const scale = zoomKey ? Math.max(0.01, Number(c[zoomKey] ?? 100) / 100) : 1;
    const unit = Number(el.getAttribute("data-safeui-unit") ?? 1) || 1;
    drag = { el, xKey, yKey, x0: Number(c[xKey ?? ""] ?? 0), y0: Number(c[yKey ?? ""] ?? 0), px: ev.clientX, py: ev.clientY, scale: scale * unit };
    const grab = el.getAttribute("data-safeui-on-grab");
    if (grab) app().dispatch(grab, el.getAttribute("data-safeui-arg") ?? undefined);
    (el as { setPointerCapture?(id: number): void }).setPointerCapture?.(ev.pointerId ?? 0);
  });
  root.addEventListener("pointermove", (e) => {
    if (!drag) return;
    const ev = e as { clientX: number; clientY: number };
    if (drag.xKey !== undefined) app().input(drag.xKey, String(Math.round(drag.x0 + (ev.clientX - drag.px) / drag.scale)));
    if (drag.yKey !== undefined) app().input(drag.yKey, String(Math.round(drag.y0 + (ev.clientY - drag.py) / drag.scale)));
  });
  const endDrag = (): void => {
    if (!drag) return;
    const moved = drag.el.getAttribute("data-safeui-on-moved");
    drag = undefined;
    if (moved) app().dispatch(moved);
  };
  root.addEventListener("pointerup", endDrag);
  root.addEventListener("pointercancel", endDrag);
  // keyboard shortcuts of the current state; plain keys are ignored while the user types in an input
  const doc = (root as { ownerDocument?: { addEventListener(type: string, fn: (e: unknown) => void): void } }).ownerDocument;
  doc?.addEventListener("keydown", (e) => {
    const ev = e as { key: string; ctrlKey?: boolean; shiftKey?: boolean; altKey?: boolean; metaKey?: boolean; target?: { tagName?: string }; preventDefault(): void };
    const chord = chordOf(ev);
    if (chord === undefined) return;
    const typing = ["INPUT", "TEXTAREA", "SELECT"].includes(ev.target?.tagName ?? "");
    if (typing && !chord.includes("+") && chord.length === 1) return;
    if (app().key(chord)) ev.preventDefault();
  });
  root.addEventListener("input", (e) => {
    const inp = hit(e, "[data-safeui-bind]");
    if (inp && inp.value !== undefined) {
      app().input(inp.getAttribute("data-safeui-bind")!, inp.value);
      const ev = inp.getAttribute("data-safeui-on-input");
      if (ev) app().dispatch(ev);
    }
  });
  return {
    mount(state, ctx) {
      let c = cache.get(state);
      if (c === undefined) cache.set(state, (c = compileView(m.states[state]!.view, theme)));
      const body = c.js.replace("export const deps", "const deps").replace("export function mount", "function mount");
      handle = new Function(`${body}\nreturn mount;`)()(root, ctx);
    },
    update: (ctx, changed) => handle?.update(ctx, [...changed]),
  };
}
