# Roadmap

Pick the first unchecked item, write/extend the spec in docs/spec first, then tests, then code.
One item = one spec id = one PR. `cargo verify` must be green.

## H: harness
- [x] workspace, diagnostics crate, `cargo verify`
- [x] spec traceability check, anti-cheating checks (ignored/skipped tests, snapshot auto-accept)
- [x] CLAUDE.md / AGENTS.md, CI workflow
- [ ] determinism test over thread counts for the CLI (needs M0 CLI)
- [ ] cargo-deny config, mutation testing job

## M0: static checker + library core
- [x] packages/ui: token types, view tree, Button/Stack/Text, statechart types, minimal renderer
- [x] crates/safeui-rules (rules.yaml schema), safeui-check (oxc AST + T1 rules), safeui-cli
- [x] examples/ violating + clean, CLI integration tests (insta snapshots not yet adopted)

## M1: AI integration
- [ ] Claude Code plugin (post-edit check hook, repair skill), MCP: check/explain/get_rules/get_component_spec
- [ ] evals/ first task set

## M2: dynamic UI
- [ ] statechart T2 checks, Layer, T3 layout (Taffy) occlusion check with repro path
- [ ] real-browser oracle comparison (Playwright)
