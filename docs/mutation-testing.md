# Mutation testing

`cargo mutants` changes the code (flips `<` to `<=`, deletes a match arm, replaces a function body)
and checks that the test suite fails. A surviving mutant means a behaviour no test pins down. This
matters most here because the tests are written by AI: it is the mechanical check that they can
actually fail.

Run: `cargo mutants --workspace` (config in `.cargo/mutants.toml`; about 40 minutes on a laptop,
`-j 3` helps). `--iterate` re-runs only the mutants that survived last time. The weekly GitHub
workflow (`mutation.yml`) runs the same command.

## First run (2026-11-28, issue #3)

| | count |
|---|---|
| mutants | 452 |
| caught | 333 |
| survived | 95 |
| unviable (do not compile) | 22 |
| timeouts | 2 |

Where they survived: layout arithmetic and placement (`machine_check.rs`, 62), the CLI's subcommand
dispatch and output modes (`main.rs`, 18), the diff classifier (`diff.rs`, 4), MCP, the evaluator,
and rules display/lint. The pattern was clear: behaviour that the browser oracle verifies
(`cargo xtask oracle`) was not pinned by `cargo test`, and most subcommands were only exercised
through a few happy paths.

## What was added

- `crates/safeui-check/tests/layout_golden.rs`: exact numbers for placement (all five places in a
  360x640 viewport), stack/row alignment and padding, layer children flow, strict overlap edges on all
  four sides, viewport fit boundaries, explicit-size and `cols` boundaries, scrim/inert behaviour, the
  31-hop const chain limit, and diagnostic locations.
- `crates/safeui-cli/tests/commands.rs`: every subcommand (`explain`, `rules`, `rules-check`,
  `components`, `check --format human|json|sarif`, `hook`, `mcp`, `diff`), directory skipping and
  exit codes.
- Extra cases in `diff.rs` and `safeui-rules` (axis-only moves, derived moves on x, error display).

## Result after the fixes

Re-running the survivors: 95 -> 7 -> 0. The last 9 re-checked mutants were 7 caught and 2 timeouts.
The two timeouts mutate the breadth-first search in `paths()` so that it never terminates; a hang is
a detected failure, so they are counted as caught. No mutant is excluded.

## Reading the numbers honestly

- This is 100% of *viable* mutants caught at the time of writing, on the current code. New code starts
  unmeasured; the weekly job exists to catch regressions in test strength.
- Mutation testing only checks assertions that exist. It cannot tell whether a spec is right or
  whether the oracle's fixed-grid model matches real fonts.
