# ADR 0004: Conditional views as checked variants (`when`)

- Status: accepted (issue #7)
- Problem: context values were display-only, so a screen could not show "Email is required" or hide
  a button until a field is filled, yet the checker's guarantees depend on knowing the layout.
- Decision: any node may declare `when: { key, is: "empty" | "nonempty" }` over a machine context
  key. The checker does not evaluate conditions at runtime; it expands each state into one concrete
  view per combination of the keys the state uses and runs layout, occlusion and event checks on
  every variant. Diagnostics name the variant (`state[email=empty]`) so the failing combination is
  visible. At most 4 keys per state (16 variants); beyond that SUI0116.
- Why this form: the predicate language is closed and tiny (two outcomes per key), so enumeration is
  exact rather than sampled, and the fixed-size boxes keep every variant's geometry static. The
  browser oracle verifies each variant's rectangles (74 on examples/screens).
- Not doing (on purpose): numeric/boolean context types, comparisons other than empty/nonempty,
  derived or computed values, and text whose width depends on a value. Each would either make the
  variant space unbounded or make geometry value-dependent, which breaks static checking. Revisit
  with a concrete screen that cannot be expressed (issue #11 is the place to find one).
- Known follow-up: the WCAG contrast check (PR #12) walks base views; it should iterate variants too
  once both land.
