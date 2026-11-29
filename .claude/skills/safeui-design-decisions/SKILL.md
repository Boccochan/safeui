---
name: safeui-design-decisions
description: How to choose between designs when building or extending SafeUI (new feature, new dependency, new rule, new diagnostic, new API). Use before proposing or implementing anything where more than one approach is possible. The choice criterion is what is best for the engineers and AI agents who USE the library, never how easy it is for us to build.
---

# Choosing designs for SafeUI: best for the people (and AIs) who use it

The maintainer's standing instruction (2026-11-29): **pick the method that is best for the engineers and
AI agents who use the library. Our implementation effort is not a criterion.** Effort may decide the
*order* of work and the *risk* we plan for; it never decides the *choice*.

## Procedure
1. **Name the user and the job.** Who writes or reviews the code (an AI agent, an engineer reading a CI
   failure, a maintainer approving a review item)? What are they trying to get done?
2. **List at least two options**, including the one that is hardest for us to build.
3. **Score each option for the user only** (write it in the ADR/PR, 1-3 lines each):
   - time to first green on a real task (including importing what they already have);
   - how many existing assets work unchanged (OpenAPI, JSON Schema, MSW handlers, HAR, GraphQL, design tokens);
   - feedback speed (watch mode, incremental checks, caching) and diagnostic quality (code, location,
     expected, found, help, repro scenario they can run);
   - failure modes: what silently goes wrong, what the user can no longer express;
   - one set of doubles/fixtures for checking, unit tests, dev and e2e.
4. **Pick the best for the user.** If our cost is high, say so and schedule it; do not downgrade the choice.
5. **Check the project's invariants still hold** (below). If an option breaks one, fix the option (pinning,
   vendoring, differential tests, a Warning) rather than dropping the user benefit.
6. Record the decision (ADR "options considered, who is affected, evidence") and measure it with the live
   eval (`cargo xtask evals`) when it affects what AI authors write.

## Corollaries already decided
- **Full-fidelity standards, not subsets:** read and write OpenAPI 3.1, JSON Schema 2020-12, MSW handlers,
  HAR and GraphQL SDL at full fidelity, using established libraries. Keep determinism with version pins,
  vendoring, lockfiles, `cargo deny`, and differential tests that fail CI when a library's behaviour changes.
  New dependencies still need maintainer approval (say so in the PR).
- **Compute first; warn and ask for review for the rest:** anything that cannot be fully guaranteed is a
  Warning (`needs_review`, exit code 2) naming the unverified property with two ways out: change the approach
  to a computable one, or request a human/AI visual or semantic confirmation recorded in the review ledger
  (keyed by content hash). Never a silent pass.
- **Reduce combinations soundly before sampling:** prove independence from the IR, accept declared
  `interacts`, fall back to pairwise plus a Warning; verify incrementally (changed screens only, cached by
  content hash) with a time budget and a coverage report; the full matrix runs nightly.
- **External factors are injected ports with contracts**; no ambient `fetch`/`Date`/`random`/storage/`navigator`.
  The same scenarios serve the checker, unit tests, the dev server and e2e (MSW adapter, record/replay).
- **Visual correctness is a premise:** every visible feature is covered by the visual gate layers (tokens,
  static geometry, rectangle oracle, computed-style oracle, computed pixels with browser calibration,
  interactive-state matrix).
- **Diagnostics are for the AI reader first:** a repair must be possible from the message alone.

## Invariants that must not be traded away
Deterministic output (same input, same verdict, no clock/randomness/hash-map order), CI-checkable without a
browser (the browser is only an oracle), no silent passes, human decision points (spec changes, snapshot
changes, `needs_review` items, new dependencies, security-relevant changes).
