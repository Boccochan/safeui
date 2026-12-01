# Capability matrix: what Next.js / React Router / Vue / Svelte do, and how SafeUI will do it verifiably

Legend: **now** = works in the prototype (vocabulary v0) · **M#** = milestone in ADR 0006 · **island** =
declared contract, internals trusted · **no** = deliberately never (non-goal).
"Verified by" is the property CI checks; it is what makes the feature admissible.

## Status (2026-11-29)

Delivered and gated in CI: staged IR (M1); typed bounded store, pure `fn` reducers and derived keys verified by
execution, runtime boundary (M2); resources with every state rendered, failure kinds with recoveries, bounded retry,
concurrency policy, scenarios run by the checker and the run time, environment keys (M3); fixed scroll viewports,
bounded lists bound to resources, data text at its worst case with a declared overflow policy (M4); typed routes with
URL <-> state proven, the compiler to plain JS (when/text/binds, deterministic, oracle-verified), the app run time with
injected ports and a browser e2e (M5); several viewports, themes, accessible names (M6); islands with contracts and
`safeui trust` (M7); screen mutation score and a checking-time budget (M8); computed-style baseline and the review
ledger (visual gates, #114). Still open: nested routes/layouts/guards/redirects and `setTitle` (M5), real font metrics
(M6, needs a dependency decision), OpenAPI/JSON Schema import and the MSW adapter (M3, needs a dependency decision),
reference apps beyond the shop (M9). Decided against, with measurements: a pixel or perceptual image baseline (on CI a
brightness-grid hash drifted by 4-11 of 64 cells between Windows/Edge and Linux/Chromium even with the text hidden; a
tolerance wide enough to absorb it catches 21 of the 157 states a deliberate colour change alters, while the exact
computed-style baseline is identical on both platforms), and real font metrics (the fixed monospace grid is the design,
ADR 0003).

| Capability (framework) | SafeUI way | Verified by | When |
|---|---|---|---|
| Components, props, slots, composition (all) | Staged functions produce IR components with typed params; slots are typed child lists | IR schema, id uniqueness, params total | now (helpers) / M1 |
| Local and global state (React/Vue/Svelte) | Typed bounded store + statecharts | reachability, invariants, bounds | now (int/choice) / M2 |
| Derived/computed values (Vue computed, Svelte $:) | pure TS functions over declared domains over the store | totality, types, bounded cost | now (`val`) / M2 |
| Conditional / list rendering (all) | `when` by value; bounded lists with item template | variants by value; 0,1,2,N-1,N items | now / M4 |
| Forms and validation (all) | Inputs bound to typed store fields; validators are pure TS | every error state rendered; all submit paths | now (partial) / M2 |
| Events, handlers | Events dispatch statechart transitions (guards/reducers are pure TS) | no dead or unhandled events | now |
| Side effects (useEffect, onMount, watch) | Commands and subscriptions emitted by transitions | protocol completeness, bounded retries | M3 |
| Data fetching, caching, suspense (RR loaders, Next fetch, SWR) | `resource` with schema + cache policy; four states | all states render; schema contract tests | M3 |
| Mutations, server actions | Command + typed result event | success/error/timeout handled | M3 |
| Routing: params, nested routes, layouts, guards, redirects, lazy | Route statechart, typed params, URL projection | bijection, reachability, guard totality | M5 |
| Navigation, history, link prefetch | `navigate` command, route resources | no dangling targets | M5 |
| SSR, SSG, ISR, streaming, server components (Next) | **no** (maintainer decision 2026-11-29) | n/a | never |
| Client rendering/updates (React/Vue/Svelte) | IR compiled to plain JS with fine-grained DOM updates (Svelte model), no virtual DOM, no hydration | compile twice = same hash; compiled DOM equals the reference renderer in the browser oracle | M5 |
| Page title/metadata | `setTitle` command per route | bounded text, required per route | M5 |
| Error boundaries | Error variants of resources and routes are states | every error state rendered | M3 |
| Context / dependency injection | Typed store scopes and ports | scope resolution total | M2 |
| Portals, modals, popovers, tooltips | Layers (anchored, scrim) | overlap/occlusion (now), viewport fit | now |
| Refs, focus, scroll position | Commands (`focus`, `scrollTo`) with declared targets | targets exist in every state | M3 |
| Scrolling, virtual lists | Fixed-rectangle scroll container, bounded item count | clip-relative layout checks | M4 |
| Free text from data | Declared max length + overflow policy | worst case fits | M4 |
| Styling, design tokens, themes, dark mode | Tokens only, multiple themes | contrast and layout in **every** theme | now (tokens) / M6 |
| Responsive layout, media queries | Declared viewports; layout checked in each | fit/occlusion per viewport | M6 |
| Animation, transitions | Declared start/end states + duration token; reduced-motion variant | both end states checked | M6 |
| Real fonts, i18n, RTL, number/date formats | Pinned fonts + deterministic shaper; message catalogs as typed data | catalog completeness, fit per locale | M6 |
| Accessibility (roles, focus order, labels, keyboard) | Roles/labels required by component type; focus order derived and checked | rule set per component | now (partial) / M6 |
| Images/fonts optimisation (Next) | Asset allow-list with size and alt | allow-list, alt, dimensions | now (images) |
| Code splitting, lazy routes | Route-level chunks listed in the IR | chunk graph covers all routes | M5 |
| Auth, middleware, server components | Guards (pure TS) and server-side effects as ports with fixtures | guards total, all branches rendered | M3/M5 |
| Real-time (websocket, SSE) | `sockets`: connection states, bounded reconnection, typed messages with verified reducers | every connection state rendered, every payload run (SUI-SPEC-M-SOCKET) | done |
| Third-party widgets (maps, editors, charts) | **Islands** with contracts | trust report, contract tests | M7 |
| Devtools, hot reload | Not a goal for correctness; viewer from `safeui review` | n/a | n/a |
| Arbitrary JS at run time, raw CSS/HTML, eval | **no** | n/a | never |

Reference apps that close the matrix (ADR 0006, M9): client-side blog with routes; SPA with nested routes
and guards; todo/forms app; filterable paginated table with infinite scroll; realtime chat.

## External factors are injected, modelled and explored (ADR 0006 section 3.10)
API mocking (MSW-style), clock, storage, URL, session/roles, feature flags, device/environment,
permissions, files, third-party scripts and data shape are all **ports with contracts**; the checker
explores the scenario matrix generated from the contracts (including response ordering and failures),
the same doubles serve unit tests, dev and e2e (MSW adapter, record/replay), and conformance of the
real service is checked by contract tests outside the deterministic gate.

## Visual correctness is a premise, not a row
See ADR 0006 section 1b: layers 1-3 exist today (tokens only, static geometry proof, rectangle oracle);
computed-style oracle, pixel snapshots of the states matrix, the interactive-state matrix (hover, focus,
active, disabled) and cross-engine oracles are the **visual gates**, required by every milestone that
adds something visible.
