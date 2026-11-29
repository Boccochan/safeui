# ADR 0008: pure TypeScript reducers and guards, verified by executing them (M2)

- Status: **proposed**; needs the maintainer's go-ahead (roadmap M2 "DECIDE": how strict the pure subset is).
- Builds on ADR 0006 section 3.2 and ADR 0007 (QuickJS staging sandbox). No new dependency.

## User and job
An AI agent writes the behaviour of a screen: "add to cart, but at most 9", "valid when email has `@` and
password is 8+ characters", "show the discounted total". Today it must squeeze this into the string
mini-language (`"+1"`, `"$arg"`, `when` atoms). What they need: write the rule as ordinary TypeScript, get
a CI verdict that is a proof where possible, a clear counter-example where not, and the same function
running in the shipped app.

## Options (scored for the user only)
1. **Keep growing the data mini-language** (more ops/atoms). Everything stays decidable, but every new rule
   is a language change; AI authors hit the wall constantly (see the probe rounds); logic is written twice
   (declaration + the code that ships).
2. **Pure functions, checker re-implements their semantics** (the old static evaluator). Rejected in M1:
   always incomplete (SUI0105), diverges from the browser.
3. **Pure functions executed by the real engine over declared domains** (chosen). One definition used by
   the checker, unit tests and the shipped client; exact JavaScript semantics; exhaustive when the domain is
   small (proof), sampled otherwise (reported, never a silent pass).

## Decision
- `reduce`, `guard`, `derive`, `validate` are plain TS functions marked with a builder
  (`fn(name, (ctx, arg) => ...)`) so the stager can register them. Inputs are deep-frozen; a function may not
  mutate them, read ambient state, or loop past the step budget (same sandbox, per-call budget).
- **The sandbox outlives staging**: staging returns the IR plus a `Session` holding the QuickJS context.
  The IR refers to functions by id (`{ kind: "fn", id }`); the checker calls `session.call(id, input)`.
  Calls take and return JSON (structured-clone-safe values only), so results are deterministic and cacheable
  by `(function source hash, input)`.
- **Domains come from the schema** (`t.int/t.choice/t.text/t.list`, ...). The checker enumerates:
  exhaustive when the product of domains is at most N (default 4096; independent fields are reduced
  soundly: a function whose source reads only some fields is enumerated over those, found by running it on a
  recording proxy and re-checking); otherwise boundary values + seeded pseudo-random sampling (seed fixed
  in the IR, never the clock). Assurance is reported per function: `proven | sampled | trusted`.
- **Checks on a reducer**: result stays inside every declared type (the generalisation of SUI0127),
  totality (no throw), determinism (called twice, equal), purity (inputs unchanged), termination (budget).
  A violation reports the concrete input and output (repro for the AI reader).
- **Run time**: the same function ships; the runtime validates inputs/outputs against the schema (reject or
  clamp as declared) so the enumerated domain is the reachable one.
- Existing string ops (`"+1"`, `"$arg"`) stay as sugar and are lowered to functions, so one checker path.

## Consequences / risks
- Cost: Session lifetime and a call API in `stage.rs`; machine_check must treat a transition's effect as an
  opaque-but-executable function instead of parsing strings (variants-by-value, reachability and invariants
  then run on enumerated results). Order the work: Session + `fn` + totality/range checks first, then lower the
  string ops, then derive/validate rendering.
- Large domains are only sampled: surfaced as `needs_review` with the two exits (change approach to a
  smaller/decomposed domain, or record a review). Whether to add an SMT solver for larger domains stays the
  separate DECIDE item.
- Purity is enforced by freezing + differential double-call, not by a lint; a function that smuggles state
  through a closure is caught only if it changes results between calls (documented limit, `trusted` otherwise).

## Not decided here
SMT solver; list/record domains (M4); effects (M3).
