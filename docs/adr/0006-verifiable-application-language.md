# ADR 0006: A verifiable application language (staged IR, total runtime language, effects as data)

- Status: **direction accepted** by the maintainer (2026-11-29); details below are proposals to be
  decided milestone by milestone (decision points are marked **DECIDE**). Multi-month programme.
- Supersedes the long-term shape of ADR 0001 (TypeScript parsed and *statically evaluated* by the
  checker). The current library becomes "vocabulary v0" and is migrated, not thrown away.

## 1. Goal (restated by the maintainer)
The final product is a library for **web applications** that can do what Next.js, React Router, Vue
and Svelte do. Human ergonomics do not matter (AI writes the code). The one non-negotiable rule:
**everything must be mechanically and deterministically verifiable in CI.** Same input, same verdict,
no browser needed for the verdict (a browser is used only as an oracle that checks the checker).

## 1b. Premise: visual correctness is verified, not hoped for
This project exists to make **style drift and visual breakage mechanically detectable** (off-palette
colours, a layer covering or disabling another control, text clipped or overflowing, unreadable
contrast). Every capability added by this programme is admissible only if its visual consequences are
covered by a gate. The visual guarantees are layered, from strongest to weakest, and each report says
which layer produced the verdict:
1. **By construction (cannot drift):** no raw CSS/HTML, colours/spacing/radius/typography only from
   tokens, so style drift is unrepresentable (today).
2. **Static geometry proof:** predicted rectangles for every reachable state x variant; fit, overlap,
   occlusion, overflow, clipping, viewport, contrast (today, on a fixed monospace grid).
3. **Rectangle oracle:** the predicted rectangles equal Chromium's, every checked variant (today).
4. **Computed-style oracle (new):** every node's computed style (colour, background, font, border,
   radius, opacity, display, z-order, pointer-events) equals the prediction, so a breakage that keeps the
   rectangles but changes the look is caught.
5. **Pixel snapshots (new):** the checker's own deterministic rasterisation of the states matrix, calibrated against pinned Chromium + pinned fonts within a tolerance: (default/hover/focus/active/disabled/error/empty/loading x viewport x theme x locale);
   snapshot changes need maintainer approval (already a rule in CLAUDE.md).
6. **Interactive-state matrix (new):** hover/focus/active/disabled/focus-visible are first-class states
   of every control, rendered and checked like any other variant.
7. **Cross-engine (later):** WebKit and Firefox as additional oracles for the rectangle and
   computed-style layers.
Honest status today: layers 1-3 exist. Everything else listed here is **not yet implemented, and all of
it is computable by the checker itself** (the project's rule: predictions are computed, the browser is
only the oracle that calibrates them):
- real text width = sum of glyph advances from pinned font files (browser set to `font-kerning: none`,
  ligatures off, so the sum is exact; full-width CJK advance = font size; wrapping by UAX#14 rules);
- viewports, themes, locales, zoom and font scale are parameters of the layout function: loop over the
  declared values;
- scrolling is a fixed rectangle; animation is a pure function of time (easing curves), so any frame
  can be computed and checked for overlap;
- computed styles come from the same token table the renderer uses; hover/focus/active/disabled are
  states whose style deltas are computed like any other variant;
- pixels: the vocabulary is closed (rects, borders, radius, text, shadow), so the checker can
  rasterise the predicted view itself; the browser only calibrates "this rasteriser is close to
  Chromium" within a tolerance.
What cannot be computed (the real holes): other engines' behaviour until they are added as oracles,
the inside of islands and the content of photos, subjective aesthetics (only proxies such as spacing
scale, alignment, minimum tap size), and OS-level anti-aliasing (pixel comparison needs a tolerance).
New dependencies (font table reader, rasteriser) or a minimal in-house implementation are a
**DECIDE** item.

## 2. What the prototype taught us (evidence, not opinion)
- The dominant failure of AI authors was SUI0105 ("the checker cannot evaluate this JavaScript"): the
  static evaluator re-implements a JS subset and AI code keeps leaving it (7 of 10 tasks in run 1;
  `===`, `&&`, closures, spread, computed keys, `String()` each needed a patch).
- Rice's theorem: no checker can decide properties of arbitrary programs. Every verified property so
  far worked because the domain was **finite and declared** (ints with min/max, choices, texts with a
  fixed `cols`, states). Everything unbounded (data from a server, lists, free text, scrolling) was
  rejected, and that is exactly what real apps are made of.
- 25 new library features in two weeks were each small, but they were all points on one curve:
  "make one more runtime behaviour declarative and bounded". That curve has to become the design.

## 3. Decision
### 3.1 Two levels, never mixed
1. **Staging level (authoring): full JavaScript/TypeScript, executed for real, but only to produce a
   program.** The AI may use loops, helpers, array methods, generics, whatever: the script runs in a
   deterministic sandbox (no clock, no randomness, no I/O, step and memory limits, frozen globals) and
   its only output is the **IR** (below). The checker never "evaluates JS statically" again; SUI0105
   disappears as a category. CI runs the staging twice and compares IR hashes (determinism gate).
2. **Run-time level (what ships and what is verified): the IR plus pure TypeScript functions over
   declared domains.** The IR is a canonical, versioned, JSON-shaped program: components, typed store,
   statecharts, routes, resources, effects, layout, styles. It is what the Rust model (`model.rs`)
   already is today; it gets extended, not replaced. Behaviour is data or a pure function (3.2).

### 3.2 Run-time logic is plain TypeScript, verified by *executing* it over declared finite domains
No new language. Guards, reducers, derived values, validators and formatters are ordinary TypeScript
functions in a **restricted, pure subset** (no I/O, clock, randomness, mutation of inputs, or
unbounded recursion; unbounded loops are caught by a step budget). What makes them verifiable is not
a syntax but a **declared domain**: every store field and event payload has a runtime schema with
bounds (`int(0, 9)`, `choice([...])`, `text(maxLen)`, `list(item, max)`, ...), which is what the
prototype's `int`/`choice` already are.
- The checker does not re-implement JavaScript semantics (that was the evaluator's weakness, SUI0105).
  It **runs the real function in the same deterministic sandbox** on the enumerated domain: exhaustively
  when the domain is small (a proof), by small-scope plus property-based sampling when it is large
  (reported as needs_review, never as a pass). Types of assurance are explicit in every report:
  *proven* (exhaustive over the declared bounds), *sampled*, *trusted* (islands).
- Soundness boundary: the run-time **enforces the declared domains at every port** (incoming data and
  events are validated against their schemas and rejected or clamped), so the domain the checker
  enumerated is the domain the app can actually reach.
- The ECMAScript spec is the single semantics. Differences between the checker's engine and the
  browser's are covered by differential tests in the existing browser oracle.
- **DECIDE (M2):** how strict the restricted subset is (lint rules plus sandbox fuel), and which schema
  library syntax to adopt (extend the current builders; no external UI-library dependency).

### 3.3 Typed, bounded store and statecharts
The store is a record of bounded types (generalises `int`/`choice`/strings today). Hierarchical and
parallel statecharts (generalises `machine`) transition on events; reducers and guards are pure TypeScript functions over the declared domains. The
existing checks (reachability, dead events, invariants, variants by value) extend to the store.

### 3.4 Effects as data, results as typed events
Anything that touches the world is a **command** emitted by a transition (http, navigate, storage,
timer, focus, clipboard, analytics, websocket send...) or a **subscription** (websocket, interval,
media query). The host runtime executes them through *ports*. Results come back as events with
schema-typed payloads, always as a closed sum (`ok(T) | error(E) | timeout | cancelled`).
The checker verifies the protocol: every response variant is handled, retries and timeouts are
bounded, a pending command cannot leak across a route change, every `resource` renders its four
states (idle/loading/ok/error) and its empty/overflow shapes.
- `resource`: declared request template + response schema + cache/invalidation policy. Schemas are
  contracts (checked in CI by contract tests against recorded fixtures, never by a live server).

### 3.5 Collections, scrolling, text: bounded by declaration
- Lists declare a maximum length and an item template; keys are total functions; the checker verifies
  the template for 0, 1, 2, N-1 and N items (small-scope) plus an inductive argument for uniform
  stacking. A scroll container is a **fixed rectangle**: children may exceed it by design and are
  clipped/virtualised, so occlusion/overlap/viewport checks stay decidable relative to that rectangle.
- Texts that come from data declare a maximum length and an overflow policy (wrap to at most K lines,
  clamp, ellipsis). "Free text" is allowed because its **worst case is declared**.
- Real text metrics replace the fixed grid: pinned font files and a deterministic shaper in the
  checker (same advances on every OS), verified against Chromium by the oracle. **DECIDE (M6).**

### 3.6 Routing and the compiled client runtime (no SSR, no hydration, no virtual DOM)
Decided by the maintainer: **SSR is dropped; the client model is Svelte's**: the IR is *compiled* to
plain JavaScript that creates the DOM once and updates only what depends on a changed store field
(fine-grained updates), with no virtual DOM and no hydration step. Consequences:
- The compiler is deterministic and its output is checkable: compile twice and compare hashes; the
  compiled DOM must match the reference renderer (`renderToHtml`, kept as the *test oracle*, not as a
  product feature) in the existing browser oracle for every checked variant.
- The dependency graph (store field -> DOM nodes/attributes) is explicit in the IR, so "no update is
  missed" is checkable statically: every expression's reads are known (reads are declared domains).
- Routes are a hierarchical statechart whose states carry typed params; the URL is a *projection* of
  the state (browser history is a port). Checks: URL <-> state bijection (parse(print(s)) = s and
  print(parse(u)) = canonical u), every route reachable, guards total, nested layouts compose, loaders
  are resources with the four states. Page title/metadata is a command (`setTitle`) with bounded text.
- No server rendering means no server-only features in scope: no SSG/ISR/streaming, no server
  components. A server, if any, is only a backend reached through declared resources and commands.

### 3.7 Islands (the controlled escape hatch)
Third-party components (maps, rich text editors, charts, payment widgets) are **islands** declared with
a contract: size policy, events in/out (typed), states, accessible role, allowed ports. The checker
trusts the contract; the island's internals are covered by separate contract tests. CI prints a
**trust report**: how many islands, which contracts, which are untested. The size of that list is a
number the project tracks and tries to keep small.

### 3.8 Gates (what CI enforces)
The visual layers of 1b are gates like any other: a milestone is not done until the features it adds
are covered by the applicable visual layers.
Determinism (double staging + double compile, identical hashes), layout fit/occlusion/overflow across **all declared
viewports and themes**, state/route reachability and totality, dead/unhandled events, protocol
completeness of effects and resources, invariants, bounded cost, contrast and accessibility rules,
output escaping (no XSS by construction), i18n completeness, URL bijection, schema contract tests,
Rust-vs-JS semantic equivalence, and the trust report.

### 3.9 What cannot be computed: warn, then change approach or review (maintainer's rule)
Policy: **compute everything that can be computed; whatever cannot be fully guaranteed is never
passed silently. It is reported as a Warning (needs_review, exit code 2) that names the unverified
property and offers exactly two ways out:**
1. **Change the approach** to a computable alternative (the diagnostic names it: use a declared
   bound, a token instead of an arbitrary value, a contract-tested island instead of free content...).
2. **Request a visual/semantic confirmation** by the user or by an AI reviewer. The checker generates
   the review artifact (screenshots of exactly the affected states with the region framed, the IR
   excerpt, and a checklist of what to confirm). The confirmation is recorded in a committed
   **review ledger** keyed by the content hash of the thing reviewed (IR + store fixture + viewport +
   theme + locale + fonts). CI stays deterministic: it only checks that every Warning has a ledger entry
   whose hash still matches. If the screen changes, the hash changes and the Warning returns. An entry
   records who confirmed (human or AI model/version), when, and the checklist result.
Warning families (each with a stable code, `safeui explain`, and its two ways out): sampled instead of
exhaustive (SUI0116 today), value domain too large to enumerate, island content and photo content,
engine coverage (verified in Chromium only), pixel comparison within tolerance, subjective proxies
(alignment, hierarchy, minimum tap size), animation sampled between frames, locale/viewport matrix
truncated by its cap. Assurance level is part of every verdict: *proven*, *sampled*, *trusted*,
*reviewed-by-human*, *reviewed-by-AI*. Reviewed items are listed in the trust report next to islands, and
the project tracks their count; an AI review is weaker than a human one and is reported as such.

### 3.10 External factors: ports, environment models, scenarios (the MSW question, generalised)
A UI that depends on something outside the program (an API, the clock, storage, the URL, the device)
is verifiable only if that something is an explicit, typed, **injected dependency with a model**. Rules:
1. **No ambient access.** The sandbox and the run-time expose no `fetch`, `Date`, `Math.random`,
   `localStorage`, `navigator`, `window`, `matchMedia`... An app *declares* what it requires
   (`requires: { api: HttpPort<Contract>, clock, storage, location, ... }`) and uses them only through
   those ports. This is dependency injection by construction, not by convention, and it is what makes
   the verdict deterministic.
2. **Every port has a contract** (the *environment model*): typed requests, the closed set of
   responses and failures (status classes, schema-violating body, network error, timeout, aborted),
   and a timing model (latency classes, ordering guarantees). For HTTP it is imported from OpenAPI /
   JSON Schema or written with the schema builders; for WebSocket/SSE it is the message union.
3. **Standards at full fidelity (decision: best for the engineers who already have these assets).**
   OpenAPI 3.1, JSON Schema 2020-12, MSW handlers, HAR and GraphQL SDL are read and written completely, with
   established libraries, not a subset. Determinism is protected by version pins, vendoring, lockfiles,
   `cargo deny` and differential tests that fail CI if a library's behaviour changes. Adding each library
   remains a maintainer-approved dependency.
3b. **Providers are interchangeable:** *production* (real network/clock), *scenario* (deterministic
   doubles used by the checker, unit tests and dev), *record/replay* (HAR-like captures turned into
   fixtures), and an *MSW adapter* (scenarios exported as MSW handlers so browser/e2e tests and Storybook
   -like viewers use the very same doubles; importing existing MSW handlers is supported as input,
   with a Warning that they are unchecked against a contract).
4. **A scenario is data**: a script of port behaviour (responses, fixtures, faults, delays, ordering,
   clock steps). Scenarios live in the IR, so the checker can enumerate them instead of hoping a human
   wrote the right ones.
5. **The checker explores the environment model, not just the program:** for every port it generates
   the scenario matrix from the contract (each response variant and failure; empty / one / max-size /
   overflow payloads; boundary values from the schema; longest strings, RTL, emoji, combining marks;
   nullable and optional fields absent) and runs the app model against it, rendering and checking
   **every reachable UI state under every external behaviour** (layout, occlusion, contrast, protocol,
   invariants, no stuck loading). This is bounded model checking of "app x environment".
6. **Concurrency and ordering are part of the model:** in-flight requests may complete in any order,
   late, twice, or never; the checker explores interleavings up to a declared bound and verifies the
   declared policy (latest-wins / cancel-previous / queue / exhaust), e.g. a stale response can never
   overwrite a newer state; optimistic updates roll back on failure; retries and backoff are bounded.
7. **The mock cannot silently drift from reality.** CI uses only fixtures and the contract. Conformance
   of the real service to the contract is checked by **contract tests** (consumer-driven: replay the
   app's recorded interactions against a provider; schema validation of captured traffic) run outside the
   deterministic gate on a schedule, and a failure opens an issue. An API with no contract is a Warning
   (3.9: change approach = write the schema, or request a review), never a silent pass.

Environment factors the contract/scenario mechanism must cover (each is a port or a declared
parameter with a finite set of classes):
| Factor | Port / parameter | Classes the checker explores |
|---|---|---|
| HTTP/GraphQL APIs | `HttpPort` | success variants, 4xx/5xx classes (401 mid-flow, 403, 404, 409, 422 with field errors, 429 + retry-after), network error, timeout, aborted, malformed body, partial failure of one of several requests |
| WebSocket / SSE / push | `StreamPort` | each message variant, disconnect, reconnect with gap, duplicate and out-of-order messages, backpressure |
| Time | `ClockPort` (virtual) | timers fire in order, long idle, clock jump (DST, skew, sleep/wake), timezone and calendar variants |
| Randomness / ids | `RandomPort` / `IdPort` | fixed seed; collisions treated as a failure class |
| Storage | `StoragePort` (local/session/IndexedDB/cookies) | empty, populated, stale schema version (migration), quota exceeded, disabled |
| Location / history | `LocationPort` | deep link, back/forward, refresh mid-flow, invalid/unknown route, param out of domain |
| Auth / session / roles / permissions | `SessionPort` | each role and permission set (the UI matrix per role), expired mid-flow, logged out |
| Feature flags / experiments / remote config | `FlagsPort` | all declared flags (full matrix up to a cap, pairwise above it, Warning when capped) |
| Device and environment | `EnvPort` | viewport, DPR, zoom, font scale, touch vs hover, reduced motion, colour scheme, forced colours/contrast, online/offline, language/locale/timezone/currency, visibility/focus |
| Browser capabilities and permissions | `CapabilityPort` | clipboard, geolocation, camera/mic, notifications: granted / denied / unavailable |
| Files and uploads | `FilePort` | empty, max size, wrong type, read error, progress and cancel |
| Third-party scripts (payments, analytics, maps) | **islands** (3.7) | present, blocked (ad blocker), failed to load, slow |
| Data shape | schema-driven | empty, one, many, max, over max, longest text, nullable fields |
| Caching | `CachePolicy` of a resource | fresh, stale-while-revalidate, expired, invalidated by a mutation |
| Multi-tab / lifecycle | `LifecyclePort` | another tab changed storage, page hidden/restored, unload during a pending command |

Consequences for the milestones: M3 grows (ports + contracts + scenario engine + MSW adapter +
record/replay + race explorer + contract tests); M6 owns the environment parameters (viewport, theme,
locale, motion, forced colours) as ports; M8 adds mutation testing of the scenario generator itself
("does the matrix catch a deliberately broken loading state?").

### 3.11 Developer workflow and combinatorial reduction (decision: best for the engineers and AIs who use it)
Large environment matrices (flags x viewports x themes x locales x scenarios) are reduced soundly, in
this order:
1. **Proven independence (exact).** Two conditions that read disjoint store fields, affect disjoint
   parts of the tree and cannot change each other's geometry are not multiplied; the proof is computed
   from the IR (partial-order-style reduction).
2. **Declared interaction.** Conditions that are not proven independent are checked exhaustively within a
   declared group (`interacts: [a, b]`); without a declaration the checker falls back to pairwise
   coverage and emits a Warning (3.9).
3. **Incremental, cached verification.** A change re-checks only the screens it can affect (the IR knows
   the dependency graph) and results are cached by content hash; the watch mode gives diagnostics in
   seconds on save; the full matrix runs in a scheduled job.
4. **Budget in time, not in count.** CI runs combinations by risk (previously failing, most used first)
   within a time budget and prints a coverage report; uncovered remainder is a Warning.
Tooling for the engineer/AI: every diagnostic carries a **runnable repro scenario**; a viewer (Storybook-like)
lets one pick screen, scenario, viewport, theme and locale; visual diffs show only changed screens and
approvals go to the review ledger; one set of scenarios/mocks serves the checker, unit tests, the dev
server and e2e.

## 4. Non-goals (stated so nobody asks AI to "just allow it")
Server-side rendering, static generation, hydration, server components, virtual DOM. Arbitrary JS at run time, `eval`, raw CSS/HTML escape hatches, unbounded recursion, floating point in
logic, wall-clock or randomness in logic (they enter as ports with fixture values), runtime plugin
loading, anything the checker cannot bound.

## 5. Risks and open questions
1. **Expressiveness vs checkability.** Bounded lists and total logic may feel tight for AI; measured by
   the live eval on application-level tasks (M9), not by taste.
2. **State-space explosion.** Enumeration scales to hundreds of variants (done: variants by value);
   bigger programs need abstraction (interval/octagon domains) or a solver. **DECIDE:** adopting an
   SMT solver (Z3) is a new dependency and a human decision.
3. **Staging sandbox.** Embedded QuickJS (`rquickjs`) or Boa (pure Rust) vs a pinned external runtime.
   New dependency, human decision; spike in M1 measures determinism and startup cost.
4. **Text-metrics determinism** across OS/font versions.
5. **Semantic drift** between the checker's JS engine and the browser's; mitigated by differential
   testing in the oracle and by keeping the pure subset small.
6. **Scope.** This is a language and a runtime, not a library. Milestones below each end in
   something runnable and gated; none depends on a later one to be useful.

## 6. Milestones (details and acceptance criteria in the GitHub milestone issues)
M1 IR + staging (replaces the static evaluator) · M2 pure-TS reducers verified by execution over declared domains, and the typed store ·
M3 effects, resources, protocol checks · M4 bounded collections, scrolling, text policies ·
M5 routing and the compiled (Svelte-style) client runtime · M6 real text metrics, multi-viewport, themes ·
M7 islands and the trust report · M8 equivalence harness, mutation testing, performance budgets ·
M9 application-level reference apps and the live eval on them.
Each reference app (blog with client-side routes; SPA with nested routes and guards; todo/forms app;
filterable paginated table with infinite scroll; realtime chat) is written by fresh AI agents, must
pass every gate, and its success rate is the programme's headline number.
