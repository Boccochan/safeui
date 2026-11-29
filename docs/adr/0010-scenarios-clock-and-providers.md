# ADR 0010: scenarios, the virtual clock, and providers (M3)

- Status: **accepted for scenarios and the clock** (no new dependency). **Proposed, needs the maintainer's
  decision:** the dependencies for full-fidelity OpenAPI / JSON Schema / MSW support (section "Providers").
- Builds on ADR 0006 section 3.10 and ADR 0009.

## User and job
An AI agent (or engineer) must be able to say "when the API is slow, then fails with 401, then the user
signs in" as data, have CI prove the screen survives it, and reuse the very same script in unit tests, the
dev server and a browser run.

## Options (user view)
1. **Hand-written test code per case** (Jest + MSW handlers + fake timers). Flexible, but each project
   invents its own harness; nothing checks that the cases cover the states; scripts cannot be read by the
   checker.
2. **Scenarios as data in the IR, executed by the checker with the machine's own rules** (chosen). One
   script format; the checker runs it deterministically (no clock, no network); a failing step is a
   diagnostic with the steps so far as the repro; the same data later drives the run-time test harness and
   the MSW/dev-server provider.
3. **Model-check the whole machine against every environment** (explore all interleavings). Strongest, but
   needs scenarios and a bounded explorer first; it is built on top of 2 (ordering exploration is a later slice).

## Decision
- A machine may declare `scenarios: [{ name, steps }]`. Steps: `press`, `respond` (the environment answers
  the request in flight with one of the resource's outcomes, carrying values such as a list length), `tick`
  (virtual milliseconds; `after` timeouts fire), `expect` (state, context, nodes shown/hidden).
- The simulator (`sim.rs`) uses the same transition rules as the run time: events, guards, `set`
  (including verified `fn` reducers), derived keys, resource requests (pressing a resource's `load` event
  puts it in flight), timeouts. Time moves only by `tick`: there is no wall clock, so runs are identical
  everywhere.
- Failures are SUI0140 with the failing step and the steps so far (`repro_path`).
- Next slices: run-time parity (`runScenario` in `packages/ui`, differential test against the simulator),
  scenario generation from contracts (every response kind, empty / one / max, boundary values), ordering
  exploration with the concurrency policy, environment parameters (permissions, flags, device).

## Providers (decision requested)
Scenarios become provider behaviour in three ways: *scenario provider* (in-process, no dependency),
*record/replay* (HAR-like fixtures, own JSON), and an *MSW adapter* (export the scenario as MSW handlers for
browser/e2e/Storybook; import existing handlers as input). For full fidelity the design principle prefers
established libraries over home-made subsets:
- MSW itself (npm, dev dependency of the *user's* project, not of `packages/ui`): the adapter emits
  handlers; it needs no dependency in this repo if it only generates source text; reading existing handlers
  needs a TypeScript parser (already in the Rust workspace: oxc).
- OpenAPI 3.1 / JSON Schema 2020-12 import: a Rust crate (candidates: `jsonschema`, `openapiv3`/`oas3`),
  pinned and covered by differential tests so determinism holds.
**Recommendation:** generate MSW handler source text without a new dependency; add a JSON Schema validator
crate (pinned) when the contract slice starts. Both need an explicit yes before the dependency lands.

## Consequences
- Scenarios are cheap to write and always checked, so AI-written apps carry executable specifications.
- Risk: the simulator and the run time must not diverge; the differential test (same scenarios run by both)
  is the gate and lands with the run-time slice.
