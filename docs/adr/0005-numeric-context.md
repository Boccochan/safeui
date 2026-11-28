# ADR 0005: Numeric context and computed values

- Status: **option A accepted** by the maintainer (issue #29). All three steps are implemented: (1) typed int context, `set` transitions, bound
  `progress` (SUI-SPEC-M-INT-CONTEXT, #42); (2) int-dependent text via `val` checked for every value
  (SUI-SPEC-M-INT-TEXT, #43); (3) numeric `when` (SUI-SPEC-M-INT-WHEN, #44).
- Syntax note: the declaration is `int({ value, min, max })` (one object argument, like every other
  constructor) rather than the positional `int(1, 0, 9)` sketched below.
- Problem: issue #11's probe `examples/probe/cart.ts` has a quantity with `+`/`-` and a total. Context is
  string-only and text content is a literal, so the total cannot follow the quantity and a *wrong*
  total passes `safeui check`. The progress bar (`progress`, SUI-SPEC-M-PROGRESS) likewise takes
  literals, so every value needs its own state.
- What ADR 0004 said to wait for: "a concrete screen that cannot be expressed". The cart is that screen.

## Constraints that must survive
1. Layout stays static. Text boxes have fixed `cols`; a value that changes text width would break the
   rectangle prediction (and the browser oracle). Any computed text therefore needs a declared
   maximum width (`cols`) and is checked to fit for every reachable value (SUI0109 already does this
   for literals).
2. The variant space stays finite. `when` enumerates condition combinations (ADR 0004/SUI-SPEC-M-WHEN-VALUES);
   a number must not make that unbounded.
3. Everything is pure data: no expressions evaluated at runtime by user code, no hooks.

## Options
A. **Bounded integer context** (recommended). `context: { qty: int(1, 0, 9) }` declares initial,
   min and max. Events change it declaratively in the statechart: `on: { inc: { to: "cart", set: { qty: "+1" } } }`
   (`+1`, `-1`, or a literal), clamped to min..max. Text may interpolate: `text({ content: tpl("Total: $", mul("qty", 12)), cols: 12 })`
   with a closed set of operators (`add`, `mul`). The checker enumerates every value in min..max (at most
   ~32 values per key, like the 4-key `when` limit), lays out each, and checks `cols` fits for all.
   Pro: exact, bounded, catches the wrong-total class of bug only if the formula is declared in data.
   Con: new syntax in `on` (transitions become objects), a small expression language to specify and test.
B. **Strings stay, add `choice`-like enumerations only.** `select` already gives a finite value set;
   the cart would be modelled as one state per quantity. No new language, but state count grows
   linearly and totals are still literals (a wrong total still passes).
C. **Do nothing; document the limit.** Honest, zero cost, leaves the cart unexpressible.

## Recommendation
Take A, in three steps, each its own spec id and PR: (1) typed `int` context with `set` transitions and
`progress` bound to it (no text interpolation yet), (2) text interpolation with `add`/`mul` and the
fit-for-every-value check, (3) `when` over numeric comparisons (`atLeast`/`atMost`), reusing the witness
mechanism from SUI-SPEC-M-WHEN-VALUES.

## Open questions for the human
- Is bounded integer enough, or are decimals/currency formatting required (they need fixed formatting rules)?
- Should transitions keep the current `on: { event: "state" }` shorthand next to the object form?
- Is the expression language (`add`, `mul`) acceptable, or should totals only be allowed via a lookup table?
