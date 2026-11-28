# SafeUI

UI breakage that AI-written code tends to cause (off-palette colours, buttons covered by toasts,
dead buttons, unreadable text) is hard to review by eye and easy to miss. SafeUI makes it
**deterministically checkable**: a Rust checker reads a small declarative TypeScript UI library and
fails with diagnostics an AI agent can act on. Same input, same output, in CI too.

```
rules.yaml  ──►  safeui check  ──►  diagnostics (JSON / SARIF / human)  ──►  AI fixes  ──►  exit 0
 (palette,       static + statechart + layout          expected / found / help / repro path
  scale, ...)    checks, no browser needed
```

Status: working prototype. Names and the exact vocabulary are not final (see
[docs/roadmap.md](docs/roadmap.md) and the open issues).

## Try it in five minutes

Requirements: Rust (stable), Node 22. A browser is only needed for the optional oracle/review tools.

```sh
git clone <this repo> && cd safeui
npm --prefix packages/ui install        # once
cargo build -p safeui-cli

# A clean screen, then one that breaks the rules
./target/debug/safeui check --rules safeui.rules.yaml examples/screens
./target/debug/safeui check --rules safeui.rules.yaml examples/dynamic-bad
```

The second command reports that a toast covers the Pay button, with the event path that reaches
that state:

```
error[SUI0100]: layer `notice` covers button `pay` in state `toast`
  --> examples/dynamic-bad/checkout.ts:20:17
  help: move or shrink the layer, or add "pay" to its mayCover ...
  repro: initial: idle -> pay -> toast
```

## What it checks

| Layer | Examples | Needs a browser |
|---|---|---|
| Static (T1) | colours outside the palette, off-scale spacing/radius, `style`/`className`, effects/timers/DOM access | no |
| Statechart (T2) | unreachable states, undeclared targets, buttons whose event is not handled, duplicate ids | no |
| Layout (T3) | a layer covering text/buttons/inputs, layers outside the viewport, content larger than its box | no |
| Oracle (T4) | `cargo xtask oracle` compares the predicted rectangles with a real browser | yes |

Everything that cannot be decided deterministically is reported as `needs_review` (exit code 2)
instead of being guessed. Run `safeui explain SUI0100` for any code.

## The library

UI is plain data: a `machine({...})` statechart whose states hold a view tree built from
`stack`, `row`, `text`, `button`, `input`, `toggle`, `select`, `progress`, `image`, `icon` and
`layer`, styled only with palette/space tokens. Data is typed (`int`, `choice`), changed only by
transitions (`set`, button `arg`, guarded branches, timeouts), shown with `val(...)` and switched
with `when`; layout has `fill`, `fillHeight`, `justify` and anchored layers. There is no React, no
hooks and no effects. See the [usage guide](docs/guide.md), `examples/screens/` and `safeui components`.

## Commands

| Command | Purpose |
|---|---|
| `safeui check --rules R [--format human\|json\|sarif] PATH...` | run the checks (exit 0 pass, 1 error, 2 needs review) |
| `safeui explain CODE` | why a diagnostic exists, with good/bad examples |
| `safeui rules-check --rules R` | lint the rules file |
| `safeui layout`, `safeui diff` | predicted rectangles; structural diff between two revisions |
| `safeui hook`, `safeui mcp` | Claude Code post-edit hook; MCP server (check, explain, get_rules, get_component_spec) |
| `cargo verify` | the full development gate (fmt, clippy, tests, TS, spec traceability) |
| `cargo xtask oracle` / `review` / `evals` | browser oracle; before/after screenshot review; live AI evals (paid) |

## Distribution

- **Licence**: MIT (see [LICENSE](LICENSE)).
- **Not published yet.** The repo is private; `@safeui/ui` is marked `"private": true` so it cannot
  be published by accident. Names `safeui` / `@safeui/ui` were free on crates.io and npm when
  checked (2026-11-28); the npm scope `@safeui` must still be created before publishing.
- **npm package** (`packages/ui`): `npm --prefix packages/ui run build` emits `dist/` (JS + `.d.ts`);
  `npm --prefix packages/ui pack` builds the tarball (`prepack` runs the build). To publish later,
  remove `"private": true` and run `npm publish --access public` from `packages/ui`.

## Working on it with an AI agent

Read [CLAUDE.md](CLAUDE.md). Behaviour lives in [docs/spec/core.yaml](docs/spec/core.yaml); every
spec id must be referenced by a test, and `cargo verify` rejects disabled tests.
The Claude Code plugin in `plugin/` wires the checker into editing (hook, skills, MCP).

## Honest limits

- The layout model is a fixed grid (monospace cells), verified against Chromium, not real font
  measurement. See [ADR 0002](docs/adr/0002-manual-layout-before-taffy.md).
- Evidence of usability is 40+ AI-written screens in `examples/screens`, `examples/apps` and
  `examples/apps2` ([docs/eval-log.md](docs/eval-log.md)), written by the library's own author model;
  the live success rate over fresh agents (`cargo xtask evals`, paid) is only measured on small task
  sets.
- Not covered: scrolling and lists of unknown length, free text values in `val`, real font
  measurement, per-item data (a card per record).
