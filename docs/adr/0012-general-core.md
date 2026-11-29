# ADR 0012: make the state and event layers general (review after the designer)

- Status: **accepted**. Supersedes the narrow special cases that had accumulated in M2-M5.

## What went wrong
Building a design tool showed that the library could not express undo, zoom, shortcuts, resize handles, text on the
canvas, a dynamic number of shapes or groups. The cause was not the foundation (staging, IR, checker, compiler, run
time, gates) but the *state and event layers*, which had grown one special case per request: `set` could only read
its own key; `derived` could only return a choice; the only event sources were buttons and inputs; a shape could
only drag its own x and y; list items could not live in a canvas.

## Decision: a small general core, and the old forms as shorthand
- **Reducers over the whole store:** `update: { reads, writes, fn }` (SUI-SPEC-M-UPDATE). Pure, reads several keys and
  the arg, returns a patch; held to the declared domains; checked over everything it reads (exhaustive when small,
  sampled with a needs_review warning otherwise). `set` strings and `set: fn` stay as single-key shorthand.
- **Derived values of any type:** `t.derive` returns a choice or an int with a declared range (SUI-SPEC-M-DERIVED-INT);
  every proof that reads int ranges uses the declared range.
- **Every input is an event source:** keyboard chords (SUI-SPEC-M-KEYS), pointer drags with grab/move events,
  snap-to-grid units, any plain int key as a drag target (SUI-SPEC-M-CANVAS-VIEW), next to buttons and inputs.
- **Free layout is a first-class container:** canvas window/content, zoom and pan, groups, `each` for dynamic
  collections, labels that follow the context (SUI-SPEC-M-CANVAS, SUI-SPEC-M-CANVAS-VIEW).
- **No silent no-ops:** unknown properties are errors with a suggestion (SUI-SPEC-M-PROPS). The designer's
  `compact: true` had changed nothing, and nothing said so.

## Kept (the basic policy did not change)
TypeScript only; author code runs in a deterministic sandbox; everything verifiable is verified by execution or by
interval proof, the rest is a warning with two exits; no SSR, a compiled client; visual correctness gated by the
oracle (rectangles, compiled DOM, computed styles); user-first design.

## Cost the reviewer should know
Reducers over many wide ints cannot be enumerated: they are sampled and say so (SUI0132). The designer therefore
keeps positions on a coarse grid (ints of tens of values, shown through derived pixel ints), which makes every
reducer in it exhaustively checked.
