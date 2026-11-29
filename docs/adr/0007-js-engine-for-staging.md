# ADR 0007: JavaScript engine for the staging level (M1 spike)

- Status: **accepted** (maintainer, 2026-11-29: "任せる"); QuickJS via `rquickjs =0.9.0` and oxc `semantic`/`transformer`/`codegen` `=0.152.0` are in use since M1.
- Context: ADR 0006 runs the author's TypeScript for real, in a deterministic sandbox, to produce the IR.
  Which engine?
- Decided by (skill `safeui-design-decisions`): what is best for the engineers and AI agents who write the
  screens, not what is easiest for us to embed.

## User and job
An AI agent (or engineer) writes ordinary modern TypeScript to describe screens. What matters to them:
(1) what the checker says must be what the browser does, so JavaScript semantics must match V8 (Chromium
is the oracle); (2) their natural code must just work (no "unsupported syntax"); (3) feedback in
milliseconds; (4) a runaway script must produce a clear diagnostic, never hang CI; (5) the verdict must be
identical on every machine.

## Options measured (tools/spikes/js-engine, Windows 11, rustc 1.96, Node 22.13, release builds)
| | QuickJS (`rquickjs` 0.9) | Boa 0.20 | Node `vm` (external process) |
|---|---|---|---|
| Deterministic (same script twice, `Date`/`Math.random`/`eval` removed) | yes | yes | yes |
| Fresh context per run, 500 runs | **0.71 ms/run** | 1.67 ms/run | 0.78 ms/run (+ process start ~40 ms once) |
| Binary size added | **+1.0 MB** | +11 MB | none (needs Node installed and version-pinned) |
| Runaway loop stopped | yes (interrupt handler, 1.8 ms) | yes (loop limit, 1.9 ms) | yes (timeout), but `vm` is not a sandbox |
| Memory bomb stopped | **yes (memory limit)** | no memory limit | no (needs worker `resourceLimits`) |
| Probes identical to V8 (45 language/library probes: ES2023 array/string/regex/class/private/proxy/bigint/generators/number formatting/sort stability...) | 43/45 | 43/45 | reference |
| `Intl` | absent (good: locale-dependent) | absent | present (a determinism hazard: must be deleted and `localeCompare` re-provided) |
| TypeScript | via `oxc_transformer` | same | same (or Node's strip-types) |
| Build needs | C compiler (built in 14 s here, no libclang) | pure Rust (built in 2 min) | none |
The 2 probes where QuickJS and Boa differ from V8 are exactly `Intl` and `localeCompare` ordering, i.e. the
locale-dependent behaviour that must go through an explicit `LocaleCollator`/`Intl` port anyway (ADR 0006
3.10). Nothing else differed.

TypeScript stripping works with `oxc_transformer =0.152.0` (+ `oxc_semantic`, `oxc_codegen`): interfaces,
type aliases, generics, `enum` (lowered to an object), class parameter properties, `as`, `!`, `satisfies`.

## Recommendation: embedded QuickJS (`rquickjs`) + `oxc_transformer`
Best for the users: fastest feedback, the strictest sandbox (interrupt handler **and** memory limit), no
Node needed at check time, `Intl`/`Date`/randomness absent by construction, and semantics matching V8 on
every probe that is not locale-dependent. Boa is the same fidelity but 2.4x slower, 11x bigger and has no
memory limit. Node `vm` has the highest raw fidelity for Chromium but is an external moving part (version
drift, `Intl`, no real isolation) and loses to QuickJS on the points users feel.
Guards that keep the choice honest (all become CI gates in M1/M8):
1. differential gate: run the staged IR-producing script under QuickJS and, in the browser oracle, under
   V8, and compare outputs on every example (any difference fails CI);
2. a test262 subset of the language features the pure subset allows, run under QuickJS, with the list of
   excluded features in the repo;
3. version pin (`=` requirement), vendored crate source, `cargo deny`, lockfile (already policy).

## Dependencies requested (approval needed)
- `rquickjs = "=0.9.x"` (MIT; bundles the QuickJS C sources; needs a C compiler to build: standard on CI and
  dev machines; release binaries for users will be prebuilt),
- `oxc_semantic`, `oxc_transformer`, `oxc_codegen` `=0.152.0` (same pinned family as the existing oxc crates).

## Risks
C toolchain required to build from source; QuickJS conformance is high but not complete (mitigated by the
differential and test262 gates); fuel is an interrupt callback, not an exact instruction count (the
diagnostic reports "exceeded the step budget", which is what users need).

## Next (once approved)
M1 issue #104: add the dependencies, implement `safeui stage` (TS -> JS -> sandboxed execution -> IR JSON),
the determinism gate (stage twice, same hash), the banned-API diagnostics, and migrate `examples/`.
