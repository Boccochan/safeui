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

## Human decision points
Spec changes, snapshot changes, `needs_review` items, new dependencies, security-relevant changes.

## Commands
- `cargo verify` — full gate (fmt, clippy, tests, TS typecheck/tests, traceability, anti-cheat)
- `npm --prefix packages/ui install` — once, before verify

## More commands
- `cargo xtask oracle` — compare predicted layout with a real browser (needs Edge/Chromium; not part of verify)
- `cargo xtask review <before-path> <after-path> --out <dir>` — side-by-side screenshot review page with framed changes
- `safeui check|explain|rules|rules-check|components|layout|diff|hook|mcp` — see docs/spec/core.yaml for each contract
- `cargo deny check` — dependency policy (CI runs it)
