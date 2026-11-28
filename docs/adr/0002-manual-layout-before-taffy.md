# ADR 0002: Hand-written column layout with fixed metrics instead of Taffy (for now)

- Status: accepted (revisit when rows/grids are added)
- Decision: T3 uses a tiny deterministic layout (docs/spec SUI-SPEC-M-LAYOUT): fixed text/button
  metrics, column stacks, overlays placed in the viewport. The library only has column stacks and
  layers, so Taffy would add a dependency without adding accuracy yet.
- Known gap: the metrics are an approximation. They are only trustworthy once compared against a
  real browser (Playwright oracle, roadmap M2). Until then SUI0100/SUI0106 results describe the
  declared model, not pixels.
