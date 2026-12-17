// Spec: SUI-SPEC-M-REORDER. A reorderable list of labelled rows: lowered, like `each`, into what the library already
// verifies (grid ints, derived pixel ints, draggable canvas shapes and one reducer), so it needs no checker support of
// its own beyond `distinct`.
import { derive, fn, int, type DeriveSpec, type IntSpec, type Update } from "./machine.ts";
import { shape, type ShapeView } from "./view.ts";
import { color } from "./tokens.ts";

export type ReorderParams = {
  /** Prefix of the keys and events: `<id>-0`.. are the positions, `<id>-grab` and `<id>-moved` the events. */
  readonly id: string;
  /** One row per label, 2..=8; the initial order is the order written. */
  readonly labels: readonly string[];
  readonly width: number;
  /** Pixels per row. */
  readonly rowHeight: number;
};

export type Reorder = {
  /** The position of every row (an int key per row, 0..n-1; all different) and the row being dragged. */
  readonly context: Readonly<Record<string, IntSpec>>;
  readonly derived: Readonly<Record<string, DeriveSpec>>;
  /** The draggable rows, to put in a canvas of `width` x `height`. */
  readonly shapes: readonly ShapeView[];
  readonly height: number;
  /** The position keys, row 0 first: `positions` read in order of the numbers they hold is the current order. */
  readonly positions: readonly string[];
  /** Events to merge into `on` of the state that shows the canvas. */
  readonly on: Readonly<Record<string, { readonly to: string; readonly update: Update }>>;
  /** Where the rows go when the drag ends: `to` of the events. */
  readonly grabEvent: string;
  readonly movedEvent: string;
};

/** Reorderable rows. `to` is the state the events stay in. */
export function reorder(p: ReorderParams, to: string): Reorder {
  const n = p.labels.length;
  if (!(Number.isInteger(n) && n >= 2 && n <= 8)) throw new Error("reorder: 2..=8 labels");
  const pos = (i: number): string => `${p.id}-${i}`;
  const gKey = `${p.id}-g`;
  const px = (i: number): string => `${p.id}-y${i}`;
  const positions = p.labels.map((_, i) => pos(i));
  const context: Record<string, IntSpec> = { [gKey]: int({ value: 0, min: 0, max: n - 1 }) };
  const derived: Record<string, DeriveSpec> = {};
  const shapes: ShapeView[] = [];
  p.labels.forEach((label, i) => {
    context[pos(i)] = int({ value: i, min: 0, max: n - 1 });
    derived[px(i)] = derive({ from: [pos(i)], min: 0, max: (n - 1) * p.rowHeight, fn: fn((c) => (c[pos(i)] as number) * p.rowHeight) });
    shapes.push(shape({ id: `${p.id}-row-${i}`, form: "rect", x: 0, y: { key: px(i) }, w: p.width, h: p.rowHeight - 4, fill: color("primary"), label, arg: String(i), draggable: { y: pos(i), unit: p.rowHeight }, onGrab: `${p.id}-grab`, onMoved: `${p.id}-moved` }));
  });
  const move: Update = {
    reads: [...positions, gKey],
    writes: positions,
    distinct: true,
    fn: fn((c) => {
      const g = c[gKey] as number;
      const others = positions.map((_, i) => i).filter((i) => i !== g).sort((a, b) => (c[pos(a)] as number) - (c[pos(b)] as number) || a - b);
      others.splice(c[pos(g)] as number, 0, g);
      return Object.fromEntries(others.map((item, slot) => [pos(item), slot]));
    }),
  };
  const grab: Update = { reads: [], writes: [gKey], fn: fn((_c, a) => ({ [gKey]: Number(a) })) };
  return {
    context,
    derived,
    shapes,
    height: n * p.rowHeight,
    positions,
    grabEvent: `${p.id}-grab`,
    movedEvent: `${p.id}-moved`,
    on: { [`${p.id}-grab`]: { to, update: grab }, [`${p.id}-moved`]: { to, update: move } },
  };
}
