# SafeUI — instructions for AI agents

SafeUI = Rust checker (`crates/`) + new TypeScript UI library (`packages/ui`) that make UI
breakage (style drift, dynamic components covering/disabling others) deterministically
detectable. This project is developed almost entirely by AI. Read docs/adr/ before redesigning anything.

## Definition of done
`cargo verify` exits 0. Nothing is done until it does. Never report success without running it.

## Workflow
1. Pick the first unchecked item in docs/roadmap.md.
2. Add/extend the spec in `docs/spec/*.yaml` (`- id: SUI-SPEC-...`) BEFORE code.
3. Write a test whose body or name mentions the spec id, then implement.
4. Tick the roadmap item. One item = one spec id = one PR.

## Hard rules
- Output must be deterministic (sorted, no timestamps, no hash-map iteration order in output).
- Never disable tests (`#[ignore]`, `.skip(`, `xit(`) or weaken assertions to get green; verify rejects it.
- Never auto-accept snapshots (`cargo insta accept`, `INSTA_UPDATE=always`). Report snapshot changes to the human.
- No new dependencies without saying so in the PR; no UI-library deps in packages/ui.
- UI library: declarative data only, token-typed styles, no raw CSS, no effects/hooks, no DOM access outside the renderer.
- Diagnostics are written for AI readers: code, location, expected, found, help, repro_path.

## Design principle: best for the people and AIs who use the library
When choosing between designs, pick what is best for the engineers and AI agents who **use** the library
(time to first green, existing assets working unchanged, feedback speed, diagnostic quality, failure
modes). **Our own implementation effort is never a criterion**; it only affects ordering and risk.
Use the `safeui-design-decisions` skill (.claude/skills) before proposing or implementing anything with
more than one possible approach. Standing consequences: support existing standards (OpenAPI, JSON Schema,
MSW, HAR, GraphQL) at full fidelity and guard determinism with pins/vendoring/differential tests; compute
what can be computed and turn the rest into a Warning that asks for a change of approach or a recorded
human/AI review; reduce combinations soundly (proven independence, declared interactions, pairwise +
Warning) and verify incrementally; inject every external factor as a typed port with a contract; treat
visual correctness as a premise. Details: docs/adr/0006-verifiable-application-language.md.

## Human decision points
Spec changes, snapshot changes, `needs_review` items, new dependencies, security-relevant changes.

## Commands
- `cargo verify` — full gate (fmt, clippy, tests, TS typecheck/tests, traceability, anti-cheat)
- `npm --prefix packages/ui install` — once, before verify

## More commands
- `cargo xtask oracle` — compare predicted layout, the compiled client and computed styles with a real browser, and run the compiled app e2e (needs Edge/Chromium; not part of verify). `SAFEUI_UPDATE_STYLE_BASELINE=1 cargo xtask oracle` rewrites `tools/oracle/style-baseline.json` (a human decision: review the diff)
- `node --experimental-strip-types tools/demo/serve.mjs [app.ts] [port]` — run an app in your own browser at http://localhost:5173 with a panel that plays the environment (server answers, delay, online/offline, role); default app examples/apps3/showcase.ts
- `cargo xtask review <before-path> <after-path> --out <dir>` — side-by-side screenshot review page with framed changes
- `safeui check|explain|rules|rules-check|components|layout|diff|hook|mcp|trust|ledger-template` — see docs/spec/core.yaml for each contract. `safeui check --ledger f.json` applies recorded reviews of `needs_review` findings; `safeui trust <paths>` lists the islands (trusted, unchecked components)
- `cargo deny check` — dependency policy (CI runs it)
