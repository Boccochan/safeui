// Spec: SUI-SPEC-M-ORDERING. Bounded exploration of request orderings: for every resource that can be started twice,
// two requests are issued and their answers delivered in every order with every pair of outcomes; the declared
// concurrency policy must give the result it promises (no stale answer overwrites a newer one).
import { createApp, type Driver, type Ports } from "./app.ts";
import type { Machine } from "./machine.ts";
import { resourceStates } from "./scenario.ts";

export type OrderingReport = { readonly runs: number; readonly violations: readonly string[] };

export function exploreOrderings(m: Machine<string, string>): OrderingReport {
  const violations: string[] = [];
  let runs = 0;
  const driver: Driver = { mount: () => {}, update: () => {} };
  for (const [res, spec] of Object.entries(m.resources ?? {})) {
    if (spec.load === undefined || m.states[m.initial]?.on[spec.load] === undefined) continue;
    const outcomes = resourceStates(spec).filter((o) => o !== "idle" && o !== "loading");
    for (const a of outcomes) for (const b of outcomes) for (const order of ["in order", "reversed"] as const) {
      runs++;
      const requests: number[] = [];
      const ports: Ports = { setTimer: () => 0, clearTimer: () => {}, request: (_r, _e, seq) => void requests.push(seq ?? 0) };
      const app = createApp(m, driver, ports);
      app.dispatch(spec.load);
      app.dispatch(spec.load);
      const policy = spec.concurrency ?? "none";
      const answers: [number, string][] = [[1, a], [2, b]];
      if (policy === "ignore" && requests.length !== 1) violations.push(`${res}: policy ignore started ${requests.length} requests`);
      if (policy === "ignore" || policy === "queue") {
        // one request at a time: answer whatever is asked for, in the order it is asked
        for (let guard = 0; guard < 4 && app.ctx()[res] === "loading"; guard++) {
          const seq = requests[requests.length - 1]!;
          app.respond(res, seq === 1 ? a : b, {}, seq);
        }
        const want = policy === "ignore" ? a : b;
        if (app.ctx()[res] !== want) violations.push(`${res}: policy ${policy}, outcomes (${a}, ${b}): ended as ${app.ctx()[res]}, expected ${want}`);
        continue;
      }
      const seqOrder = order === "in order" ? answers : [...answers].reverse();
      for (const [seq, o] of seqOrder) app.respond(res, o, {}, seq);
      // the newest request (2) must decide the result, whatever order the answers arrive in
      if (policy === "latest" || policy === "cancel") {
        if (app.ctx()[res] !== b) violations.push(`${res}: policy ${policy}, outcomes (${a}, ${b}), answers ${order}: ended as ${app.ctx()[res]}, expected ${b}`);
      } else if (a !== b && app.ctx()[res] !== b) {
        violations.push(`${res}: no concurrency policy: with outcomes (${a}, ${b}) and answers ${order} the result is ${app.ctx()[res]}, not the newest request's ${b}`);
      }
    }
  }
  return { runs, violations: violations.sort() };
}
