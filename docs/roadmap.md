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
