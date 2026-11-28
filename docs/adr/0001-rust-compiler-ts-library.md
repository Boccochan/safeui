# ADR 0001: Rust compiler, new TypeScript UI library, AI-delegated development

- Status: accepted
- Decision: The checker is a single Rust binary. The UI library is a new TypeScript
  library with no dependency on React or other UI libraries, designed as a language
  subset the checker can analyse fully (declarative view tree + statechart, token-only styles).
- Development is delegated to AI. The harness (`cargo verify`, spec traceability,
  anti-cheating checks, evals) exists so that AI can work autonomously and be stopped
  mechanically when it cheats or regresses.
- Task runner: `cargo xtask` (no extra tool to install; `just` is not assumed).
