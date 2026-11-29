# ADR 0011: a canvas with positioned shapes (the "Figma-like" gap)

- Status: **accepted** (built together with `examples/apps3/designer.ts`).

## User and job
An AI agent builds an editor: things placed freely on a surface, dragged, selected, nudged, resized, recoloured.
Everything the library had was flow layout (stack/row) or anchored layers, so none of that could be written.

## Options (user view)
1. **An island** around a canvas library: works today, but the checker sees nothing inside; the most important
   property of an editor (nothing ends up outside the artboard) is exactly what is lost.
2. **Faking positions with a grid of `when`s**: a position becomes a combinatorial explosion of states.
3. **A `canvas` with `shape`s whose x, y, w, h are numbers or int keys** (chosen): positions are values, and the
   checker reasons about them with interval arithmetic instead of enumerating them.

## Decision
- `canvas({ width, height, children })` is a fixed, clipped box; `shape({ form, x, y, w, h, fill | fillBy, label,
  onPress, arg, draggable, onMoved })` is placed absolutely. Dimensions may be `{ key }` of a `t.int`.
- **Proof, not enumeration** (SUI0160): from the declared ranges, `min(x) >= 0` and `max(x) + max(w) <= canvas width`
  (same for y). Whatever the user drags or types, the shape stays inside; the message names the range to declare.
- Dragging writes the shape's int keys through the same bounded `input` path as typing, so the runtime clamps to the
  declared range: the proof and the behaviour are the same fact. `fillBy` takes a choice whose options are palette tokens.
- Overlap between shapes is intended (it is a design tool) and is not an error; shapes are laid out at the initial
  values of their keys and clipped to the canvas; the browser oracle and computed-style baseline cover them.

## Gaps found while building the designer (not solved here)
Undo/redo beyond "reset" (a `set` cannot read another key), zoom/pan (a scale factor applied to every dimension),
keyboard shortcuts and multi-select, text editing on the canvas, grouping/nesting of shapes.
