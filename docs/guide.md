# SafeUI guide: writing a screen

This guide is for people (and AI agents) who write UI with `@safeui/ui` and want `safeui check`
to pass. The full, runnable example is [examples/guide/newsletter.ts](../examples/guide/newsletter.ts);
it is checked in CI, so it never goes stale.

## 1. The idea

A screen is **data**, not code that runs. You declare

1. **tokens**: colours, spacing and radii come from a fixed set (`color("primary")`, `space(4)`),
2. **views**: a tree of `stack`, `row`, `text`, `button`, `input`, `layer`,
3. **a statechart**: `machine({...})` says which view is shown in which state and which events move
   between states.

There is no CSS, no hooks and no effects. Because everything is data, `safeui check` can predict
the layout and the reachable states without a browser.

## 2. Setup

```sh
# the package is not published yet; until then use it from this repository
npm --prefix packages/ui install
cargo build -p safeui-cli
```

Put a `safeui.rules.yaml` at your project root (copy the one in this repo). It defines the allowed
palette (`colors`), spacing steps, forbidden APIs and layer names. Edit it to match your design
system; the checker enforces exactly what it says. `safeui rules-check --rules safeui.rules.yaml`
lints the file.

## 3. Tokens

```ts
import { color, space, radius } from "@safeui/ui";

color("primary");   // must be listed in rules.palette (else SUI0001)
space(4);           // 0 | 1 | 2 | 3 | 4 | 6 | 8 (4px per step)
radius(2);          // 0..4
```

Raw values (`"#ff0000"`, `"12px"`, `style`, `className`) are rejected by the type system and by
the checker (SUI0001/0002/0004).

## 4. Views

| Builder | Use for | Notable props |
|---|---|---|
| `stack` | vertical box | `gap` (required), `padding`, `align`, `background`, `border`, `radius`, `children` |
| `row` | horizontal box | same as `stack` |
| `text` | a label | `content`, `variant` (body/heading/caption), `cols`, `wrap`, `color` |
| `button` | an action | `label`, `onPress` (an event name), `background`, `color` |
| `input` | text field | `cols`, `placeholder`, `bind` (context key), `onInput` (event name) |
| `layer` | toast / dropdown / modal | `layer` (name from rules), `place`, `scrim`, `mayCover` |

Rules of thumb:

- Every node needs an `id`, unique inside one state's view. Diagnostics and `safeui diff` address
  nodes by id.
- Sizes come from the content (fixed font metrics, see ADR 0003), so you rarely set widths.
- Show a node only sometimes with `when: { key: "email", is: "nonempty" }` on a context key.

`safeui components` prints the complete prop list as JSON (it is what the MCP server gives to AI
agents).

## 5. State: `machine`

```ts
const m = machine({
  id: "newsletter",
  initial: "form",
  context: { email: "" },               // initial values for bound inputs
  states: {
    form:   { view: ..., on: { edit: "form", send: "thanks" } },
    thanks: { view: ..., on: { again: "form" }, after: { ms: 3000, to: "form" } },
  },
});
```

- `on` maps an **event name** to the next state. Every `button.onPress` and `input.onInput` in a
  state's view must appear in that state's `on` (otherwise the button is dead: SUI0107).
- `after` declares a timeout. The library has no timers; your host app fires it. Do not use
  `setTimeout` (forbidden by the rules).
- Every declared state must be reachable from `initial`.
- Write views as literals, top-level `const`s, or small pure helper functions. Anything the
  checker cannot evaluate statically is reported as SUI0105.

## 6. Overlays

Toasts, dropdowns and modals are `layer` nodes, placed by name (`place: "bottom-end"`), never by
coordinates. The layout check reports when a layer covers a button, input or text
(`SUI0100`), with the event path that reaches that state. If covering is intended, say so:
`mayCover: ["pay"]` for specific nodes, or `scrim: true` for a modal that dims everything.

## 7. Check, read, fix

```sh
safeui check --rules safeui.rules.yaml src/screens
```

Exit code `0` = pass, `1` = errors, `2` = only `needs_review` items (things the checker refuses to
guess). Each diagnostic has a code, location, expected, found, help and, for state-dependent
problems, a repro path:

```
error[SUI0100]: layer `notice` covers button `pay` in state `toast`
  --> examples/dynamic-bad/checkout.ts:20:17
  help: move or shrink the layer, or add "pay" to its mayCover ...
  repro: initial: idle -> pay -> toast
```

`safeui explain SUI0100` shows why a rule exists with a bad and a good example. Use
`--format json` or `--format sarif` for tools and CI.

## 8. Rendering

`renderToHtml(view, theme, context)` turns a view into HTML. It is deterministic and is the only
place raw CSS is produced. Pass a `theme` that maps each palette name to a real colour.

## 9. Working with an AI agent

Install the Claude Code plugin in `plugin/` (post-edit hook + repair skill + `/safeui-check`) or run
`safeui mcp --rules safeui.rules.yaml` to give any MCP client the tools `check`, `explain`,
`get_rules` and `get_component_spec`. See also [evals/README.md](../evals/README.md).
