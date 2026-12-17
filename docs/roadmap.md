# Roadmap

Pick the first unchecked item, write/extend the spec in docs/spec first, then tests, then code.
One item = one spec id = one PR. `cargo verify` must be green.

## H: harness
- [x] workspace, diagnostics crate, `cargo verify`
- [x] spec traceability check, anti-cheating checks (ignored/skipped tests, snapshot auto-accept)
- [x] CLAUDE.md / AGENTS.md, CI workflow
- [x] determinism test over thread counts (CLI checks files in parallel)
- [x] deny.toml (not yet run: cargo-deny not installed locally), mutation job workflow

## M0: static checker + library core
- [x] packages/ui: token types, view tree, Button/Stack/Text, statechart types, minimal renderer
- [x] crates/safeui-rules (rules.yaml schema), safeui-check (oxc AST + T1 rules), safeui-cli
- [x] examples/ violating + clean, CLI integration tests (insta snapshots not yet adopted)

## M1: AI integration
- [x] Claude Code plugin (post-edit hook via `safeui hook`, repair skill, /safeui-check), MCP: check/explain/get_rules/get_component_spec
- [x] evals/ first task set (deterministic fixtures; live agent-loop runner still TODO)

## M2: dynamic UI
- [x] statechart T2 checks, Layer, T3 layout (fixed metrics, see ADR 0002) occlusion check with repro path
- [x] real-browser oracle comparison (`cargo xtask oracle`, Edge via playwright-core; not in verify because it needs a browser)

## Next
- [x] input values via machine context + bind (SUI-SPEC-M-BIND)
- [x] CI: oracle job (chromium), SARIF upload job, weekly mutation job (workflows written, not yet run on GitHub)
- [x] machine(): resolve `const` references (SUI-SPEC-M-CONST)
- [ ] measure real text widths (oracle currently only checks enforced fixed boxes, not font metrics)
- [ ] review viewer, structural diff, SARIF
- [x] `safeui diff` structural layout diff (moves\/resizes\/adds\/removes); keyed by machine/state/id with derived-change reduction; still TODO: framed PNG export, side-by-side screenshot viewer

## Programme: a verifiable application language (ADR 0006, started 2026-11-29)
Direction: TypeScript only (no new language); authoring TS is executed in a deterministic sandbox to
produce the IR; run-time logic is pure TS verified by executing it over declared finite domains;
effects are data; client runtime is Svelte-style compiled (no SSR, no hydration, no virtual DOM).
See [ADR 0006](adr/0006-verifiable-application-language.md) and the
[capability matrix](capability-matrix.md). Estimate: 140-220 PRs, 3-5 months (2-3 with parallel agents).
- [x] M1 IR + deterministic staging (replaces the static evaluator, SUI0105 category disappears) — done: staging (`stage.rs`), `check`/`layout` use it (SUI0130), `eval.rs` retired. Left for later: source-map for exceptions (runtime exceptions are reported at the first `machine(` call, not the throwing line)
- [ ] M2 typed bounded store; pure-TS reducers/guards verified by execution over declared domains — slice 1 (`t.int/t.choice/t.text`, bounded text SUI-SPEC-M-TEXT-BOUND) done; slice 2 (`fn` + sandbox `Session` + `check_fn`, SUI-SPEC-M-FN) done; slice 3 (`set: { k: fn(...) }` run over the domain, SUI0131/SUI0132, SUI-SPEC-M-FN-SET) done; slice 4 guards narrow fn inputs, slice 5 (`derived` keys, SUI0133) done; slice 6 booking form example (cross-field validation, every error state checked) + applyInput/applyToggle recompute derived; slice 7 runtime boundary (`acceptValue`, SUI-SPEC-M-BOUNDARY) done; next: lower "+1" to functions, SMT DECIDE (needs maintainer); core generalisation after the designer (ADR 0012): update reducers, derived ints, keys, canvas zoom/pan/groups/each, unknown-property errors
- [ ] M3 effects as data: commands, subscriptions, resources (4 states), protocol checks — slice 1 (ADR 0009, `resources`, SUI0134), slice 2 (`load`/`retry`, SUI0135-0137), slice 3 (named failure kinds with their own recovery) done; next: request/response schema, scenarios, virtual clock; slice 4 list bound to a resource (SUI-SPEC-M-LIST-RESOURCE) done; slice 5 concurrency policy (SUI0139) done; remaining: response schema, scenarios, virtual clock, MSW adapter, contract tests; slice 6 ADR 0010 + scenarios simulator (SUI-SPEC-M-SCENARIO, SUI0140) done; slice 7 run-time parity (`runScenario`, differential on examples) done; slice 8 environment keys (SUI-SPEC-M-ENVIRONMENT) done; slice 9 request/response contract + MSW handlers generated without a dependency (SUI-SPEC-M-MSW) done; slice 10 contract test from recordings (SUI-SPEC-M-CONTRACT) done; slice 11 ordering exploration + policy semantics in the run time (SUI-SPEC-M-ORDERING) done; slice 12 JSON Schema for response bodies via the pinned jsonschema crate (SUI-SPEC-M-SCHEMA) done; slice 13 storage port with versioned migrations (ADR 0013, SUI-SPEC-M-STORAGE) done; slice 14 sockets: connection states, bounded reconnection, verified message reducers (SUI-SPEC-M-SOCKET, SUI0170-0172, `examples/apps3/room.ts`) done; slice 15 focus and clipboard commands (SUI-SPEC-M-COMMANDS, SUI0173/0174) done; slice 16 reorderable lists (SUI-SPEC-M-REORDER, `distinct` updates, `{ input }` scenario step, `examples/apps3/tasks.ts`) done; slice 17 file picks judged by their declaration (SUI-SPEC-M-FILE, SUI0175/0176, `examples/apps3/avatar.ts`) done; slice 18 i18n catalogs lowered to lookups (SUI-SPEC-M-I18N, `examples/apps3/greeter.ts`) done, RTL/plural/format left
- [ ] M4 bounded lists, scroll containers, text policies — slice 1 (`stack({ scroll })` fixed viewport, clipped checks, oracle-verified, SUI-SPEC-M-SCROLL) done — slice 2 (`list({ count, max, item, empty })` lowered to int `when`s, every length checked, SUI-SPEC-M-LIST) done; slice 3 list count fits max (SUI0138), slice 4 data text worst case + overflow policy (SUI-SPEC-M-TEXT-POLICY) done; slice 5 canvas + shapes with drag, interval-proved bounds (ADR 0011, SUI-SPEC-M-CANVAS) done
- [ ] M5 routing (typed params, URL bijection) and the compiled client runtime — slice 1 (`routes`/`notFound`, URL<->state proven by round trip, SUI0141-0143, SUI-SPEC-M-ROUTE) done; slice 2 compiler (SUI-SPEC-M-COMPILE: when, text, input, toggle, select, progress; deterministic, deps table, oracle-verified on every example) done; slice 4 app run time (`createApp`, ports for timer/request/navigate, `domDriver`; SUI-SPEC-M-APP; real-browser e2e in the oracle) done. Left: nested routes/layouts/guards/redirects, setTitle, route-level lazy boundaries; slice 5 redirects and bounded page titles (SUI-SPEC-M-ROUTE-EXTRAS) done; slice 6 route guards (SUI-SPEC-M-ROUTE-GUARD) done; slice 7 nested routes via `nest` (SUI-SPEC-M-ROUTE-NEST) done
- [ ] M6 real text metrics, multi-viewport, themes, animation, i18n, accessibility rules — slice 1 (`viewports` in rules.yaml: every screen checked at every size, SUI-SPEC-M-VIEWPORTS) done; slice 2 themes (contrast per theme, SUI-SPEC-M-THEMES) done; slice 3 accessible names (SUI0150/0151, SUI-SPEC-M-A11Y) done
- [ ] M7 islands (contracts) and the trust report — slice 1 (`island` contract, SUI0152-0154, `safeui trust`, SUI-SPEC-M-ISLAND) done; left: browser contract-test harness
- [ ] M8 equivalence harness, mutation testing, performance budgets — slice 1 (screen-level mutation score, SUI-SPEC-M-MUTATE) done; slice 2 mount-cost budget `max_nodes` (SUI-SPEC-M-BUDGET) done
- [ ] M9 reference apps written by fresh AI agents; live eval at application level — `examples/apps3/showcase.ts` uses every feature and passes every gate (SUI-SPEC-M-SHOWCASE); live eval run 5 = 23/23
