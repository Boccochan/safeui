// Spec: SUI-SPEC-UI-VIEW. UI is a plain data tree; every node has a declared stable id.
import type { ColorToken, RadiusToken, SpaceToken } from "./tokens.ts";

export type Align = "start" | "center" | "end";
/** Condition on a machine context value; the node is shown only when it holds. */
export type When =
  | { readonly key: string; readonly is: "empty" | "nonempty" }
  /** Holds when context[key] has fewer than n characters (empty counts). */
  | { readonly key: string; readonly is: "shorterThan"; readonly n: number }
  /** Holds when context[key] differs from (`differs`) or equals (`same`) context[from]. */
  | { readonly key: string; readonly is: "differs" | "same"; readonly from: string }
  /** Numeric comparison on an int context key (SUI-SPEC-M-INT-WHEN). */
  | { readonly key: string; readonly is: "atLeast" | "atMost"; readonly n: number }
  /** The value is (not) exactly `value`, e.g. the option picked in a `select` (SUI-SPEC-M-WHEN-EQUALS). */
  | { readonly key: string; readonly is: "equals" | "notEquals"; readonly value: string }
  /** One int compared with another (SUI-SPEC-M-WHEN-LOGIC). */
  | { readonly key: string; readonly is: "above" | "notAbove"; readonly than: string }
  /** Logical combinations of conditions. */
  | { readonly all: readonly When[] }
  | { readonly any: readonly When[] }
  | { readonly not: When };
/** Whether a `when` holds for a context (SUI-SPEC-M-WHEN-VALUES); keys that are missing count as "". */
export function whenHolds(w: When, ctx: Readonly<Record<string, string>>): boolean {
  if ("all" in w) return w.all.every((c) => whenHolds(c, ctx));
  if ("any" in w) return w.any.some((c) => whenHolds(c, ctx));
  if ("not" in w) return !whenHolds(w.not, ctx);
  const v = ctx[w.key] ?? "";
  switch (w.is) {
    case "empty": return v === "";
    case "nonempty": return v !== "";
    case "shorterThan": return [...v].length < w.n;
    case "differs": return v !== (ctx[w.from] ?? "");
    case "same": return v === (ctx[w.from] ?? "");
    case "equals": return v === w.value;
    case "notEquals": return v !== w.value;
    case "atLeast": return Number(v) >= w.n;
    case "atMost": return Number(v) <= w.n;
    case "above": return Number(v) > Number(ctx[w.than] ?? 0);
    case "notAbove": return !(Number(v) > Number(ctx[w.than] ?? 0));
  }
}
export type StackView = {
  readonly kind: "stack";
  readonly id: string;
  /** Show this node only when context[key] is empty or non-empty (SUI-SPEC-M-WHEN). */
  readonly when?: When;
  /** Stretch to the available width: the viewport at the root, the parent's inner width otherwise; in a `fill` row, fill children share the leftover width. */
  readonly fill?: boolean;
  /** Root stack only: as tall as the viewport; combine with `justify` to pin children to the bottom (SUI-SPEC-M-FILL-HEIGHT). */
  readonly fillHeight?: boolean;
  /** A fixed-height viewport (px) onto taller content: children are clipped to it and scroll inside it (SUI-SPEC-M-SCROLL). */
  readonly scroll?: number;
  /** Set by `list`: the int key that is the length, and the maximum number of items (SUI-SPEC-M-LIST). */
  readonly listCount?: string;
  readonly listMax?: number;
  /** Vertical distribution of children in a `fillHeight` stack (default start). */
  readonly justify?: "start" | "center" | "end" | "between";
  readonly gap: SpaceToken;
  /** Space inside the box around the children. */
  readonly padding?: SpaceToken;
  /** Horizontal alignment of children (default start). */
  readonly align?: Align;
  readonly background?: ColorToken;
  /** Outline colour, drawn without changing the box size. */
  readonly border?: ColorToken;
  readonly radius?: RadiusToken;
  readonly children: readonly View[];
};
/** Horizontal sibling of `stack`: children side by side, top aligned. */
export type RowView = {
  readonly kind: "row";
  readonly id: string;
  /** Show this node only when context[key] is empty or non-empty (SUI-SPEC-M-WHEN). */
  readonly when?: When;
  /** Stretch to the available width: the viewport at the root, the parent's inner width otherwise; in a `fill` row, fill children share the leftover width. */
  readonly fill?: boolean;
  /** Main-axis distribution of children in a `fill` row (default start); `between` pushes the first and last apart. */
  readonly justify?: "start" | "center" | "end" | "between";
  readonly gap: SpaceToken;
  readonly padding?: SpaceToken;
  /** Vertical alignment of children (default start). */
  readonly align?: Align;
  readonly background?: ColorToken;
  readonly border?: ColorToken;
  readonly radius?: RadiusToken;
  readonly children: readonly View[];
};
/** A value shown in text: `key * times + plus` of an int context key (SUI-SPEC-M-INT-TEXT), or the option of a choice key as is. */
export type ValExpr = {
  readonly kind: "val";
  readonly key?: string;
  readonly times?: number;
  readonly plus?: number;
  /** `round(key * times / div) + plus` (rounds half up), e.g. Celsius to Fahrenheit: times 9, div 5, plus 32 (SUI-SPEC-M-VAL-MAP). */
  readonly div?: number;
  /** Show the text of the option of a choice `key`: one entry per option (SUI-SPEC-M-VAL-MAP). */
  readonly map?: Readonly<Record<string, string>>;
  /** `sum(key * times) + plus` over several int keys (SUI-SPEC-M-VAL-SUM); use instead of `key`. */
  readonly terms?: readonly { readonly key: string; readonly times?: number }[];
  /** How many of these plain keys (e.g. toggles) are non-empty, or empty with `is: "empty"`. */
  readonly count?: readonly string[];
  readonly is?: "nonempty" | "empty";
};
export const val = (p: Omit<ValExpr, "kind">): ValExpr => ({ kind: "val", ...p });
/** Resolve a text's content for a context (ints are stored as numeric strings). */
export function resolveText(content: string | readonly (string | ValExpr)[], ctx: Readonly<Record<string, string>>): string {
  if (typeof content === "string") return content;
  return content
    .map((p) =>
      typeof p === "string"
        ? p
        : p.terms !== undefined
          ? String(p.terms.reduce((n, t) => n + Number(ctx[t.key] ?? 0) * (t.times ?? 1), p.plus ?? 0))
          : p.count !== undefined
            ? String(p.count.filter((k) => ((ctx[k] ?? "") === "") === (p.is === "empty")).length)
            : p.key === undefined
              ? ""
              : p.map !== undefined
                ? (p.map[ctx[p.key] ?? ""] ?? "")
                : p.times === undefined && p.plus === undefined && p.div === undefined
                  ? (ctx[p.key] ?? "")
                  : String(Math.floor((Number(ctx[p.key] ?? 0) * (p.times ?? 1)) / (p.div ?? 1) + 0.5) + (p.plus ?? 0)),
    )
    .join("");
}
export type TextView = {
  readonly kind: "text";
  /** What to do when a data-driven text is wider than `cols` (SUI-SPEC-M-TEXT-POLICY); without it the checker requires `cols` to fit the worst case. */
  readonly overflow?: "clip" | "ellipsis";
  readonly id: string;
  /** Show this node only when context[key] is empty or non-empty (SUI-SPEC-M-WHEN). */
  readonly when?: When;
  /** A string, or parts mixing strings and `val` numbers (then `cols` is required, SUI0124). */
  readonly content: string | readonly (string | ValExpr)[];
  /** Fixed width in display columns (>= content); lets rows line up in columns. */
  readonly cols?: number;
  /** Typography variant (default body): fixed font size, line height and cell width. */
  readonly variant?: "body" | "heading" | "caption";
  /** Text alignment inside the `cols` box (default start); has no effect on layout. */
  readonly align?: Align;
  /** Wrap inside the `cols` wide box (max 30 columns, no wide characters). */
  readonly wrap?: boolean;
  readonly color?: ColorToken;
};
export type ButtonView = {
  readonly kind: "button";
  readonly id: string;
  /** Show this node only when context[key] is empty or non-empty (SUI-SPEC-M-WHEN). */
  readonly when?: When;
  /** A string, or parts mixing strings and `val` (then `cols` is required, SUI0124; SUI-SPEC-M-BUTTON-LABEL). */
  readonly label: string | readonly (string | ValExpr)[];
  /** Fixed label width in display columns (the button is 8px per column + 32px, or + 16px compact). */
  readonly cols?: number;
  /** Name of the statechart event sent when pressed. The state's `on` must handle it. */
  readonly onPress: string;
  /** `compact`: 8px per cell + 16px wide and 32px high instead of + 32px and 40px (dense grids, SUI-SPEC-M-COMPACT). */
  readonly size?: "regular" | "compact";
  /** Value passed with the event; a transition can store it with `set: { key: "$arg" }` (SUI-SPEC-M-EVENT-ARG). */
  readonly arg?: string | number;
  readonly background?: ColorToken;
  readonly color?: ColorToken;
  readonly radius?: RadiusToken;
};
/** Single-line text field with a fixed box: 8px per column + 16px wide, 40px high. */
export type InputView = {
  readonly kind: "input";
  readonly id: string;
  /** Show this node only when context[key] is empty or non-empty (SUI-SPEC-M-WHEN). */
  readonly when?: When;
  readonly placeholder?: string;
  /** The accessible name announced by screen readers (SUI-SPEC-M-A11Y); falls back to the placeholder. */
  readonly label?: string;
  /** Width in display columns (default 20). */
  readonly cols?: number;
  /** Optional event sent when the value changes; if set, the state's `on` must handle it. */
  readonly onInput?: string;
  /** Context key whose value this input shows and edits (must be declared in the machine's context). */
  readonly bind?: string;
};
/** On/off switch bound to a context key: on when the value is non-empty (SUI-SPEC-M-TOGGLE). 20px box + 8px gap + label, 40px high. */
export type ToggleView = {
  readonly kind: "toggle";
  readonly id: string;
  readonly when?: When;
  readonly label: string;
  /** Context key holding the state ("" = off, anything else = on); must be declared in the machine's context. */
  readonly bind: string;
  /** Event sent when toggled; the state's `on` must handle it (use `applyToggle` to flip the value). */
  readonly onToggle: string;
};
/**
 * Exclusive choice (segmented control) bound to a context key; the selected option is the one equal to
 * the value (SUI-SPEC-M-SELECT). Options sit side by side, each 8px per cell + 32px wide, 40px high.
 */
export type SelectView = {
  readonly kind: "select";
  readonly id: string;
  readonly when?: When;
  readonly options: readonly string[];
  /** Context key holding the selected option; must be declared in the machine's context. */
  readonly bind: string;
  /** Event sent when an option is picked; the state's `on` must handle it (use `applyInput` to store the option). */
  readonly onSelect: string;
};
/** Progress bar: a track 8px per column wide (default 20), 12px high, filled value/max from the left. */
export type ProgressView = {
  readonly kind: "progress";
  readonly id: string;
  readonly when?: When;
  /** Literal value, 0..max. Give exactly one of `value` and `bind`. */
  readonly value?: number;
  /** Context key of an int(...) whose range lies within 0..max; the fill follows its current value. */
  readonly bind?: string;
  /** Must be > 0 (SUI0122). */
  readonly max: number;
  readonly cols?: number;
};
/** Picture from an asset allowed in rules.yaml `assets`; fixed size, `alt` required (SUI-SPEC-M-IMAGE). */
export type ImageView = {
  readonly kind: "image";
  readonly id: string;
  readonly when?: When;
  readonly asset: string;
  readonly alt: string;
  readonly width: number;
  readonly height: number;
};
export type IconName = "search" | "close" | "check" | "menu" | "star" | "user" | "mail" | "home" | "settings" | "plus" | "minus" | "arrow-left" | "arrow-right";
/** A 24x24 glyph from a fixed set; `label` is its accessible name (SUI-SPEC-M-IMAGE). */
export type IconView = {
  readonly kind: "icon";
  readonly id: string;
  readonly when?: When;
  readonly name: IconName;
  readonly label: string;
};
/** A shape's position or size: a number, or an int key of the context that moves with the context (SUI-SPEC-M-CANVAS). */
export type Dim = number | { readonly key: string };
/** A rectangle, ellipse or label at an explicit position inside a canvas; draggable shapes move their x and y int keys. */
export type ShapeView = {
  readonly kind: "shape";
  readonly id: string;
  readonly when?: When;
  readonly form?: "rect" | "ellipse" | "label" | "group";
  /** Shapes inside a group: their x and y are relative to the group, and they are clipped to it. */
  readonly children?: readonly ShapeView[];
  readonly x: Dim;
  readonly y: Dim;
  readonly w: Dim;
  readonly h: Dim;
  /** Palette token of a fixed fill. */
  readonly fill?: ColorToken;
  /** A choice key whose value is the palette token to fill with. */
  readonly fillBy?: { readonly key: string };
  /** Text drawn in the shape (also its accessible name): a string, or parts that follow the context like a text's content. */
  readonly label?: string | readonly (string | ValExpr)[];
  /** Event sent when the shape is pressed (with `arg`); the state must handle it. */
  readonly onPress?: string;
  readonly arg?: string | number;
  /** The pointer drags it: x and y must be int keys, which the runtime clamps to their range. */
  readonly draggable?: boolean | { readonly x?: string; readonly y?: string; /** pixels per step of the int keys (snap to a grid); default 1 */ readonly unit?: number };
  /** Event sent when a drag ends. */
  readonly onMoved?: string;
  /** Event sent when a drag starts (with `arg`): the place to record what undo should restore. */
  readonly onGrab?: string;
};
/** A fixed box in which shapes sit at explicit positions; what leaves it is clipped (SUI-SPEC-M-CANVAS). */
export type CanvasView = {
  readonly kind: "canvas";
  readonly id: string;
  readonly when?: When;
  readonly width: number;
  readonly height: number;
  readonly label?: string;
  /** The size of the content the shapes live in (default: the window's size); `width`/`height` are the window onto it. */
  readonly contentWidth?: number;
  readonly contentHeight?: number;
  /** Int keys: zoom in percent, and the content point shown at the window's top-left corner (SUI-SPEC-M-CANVAS-VIEW). */
  readonly zoom?: { readonly key: string };
  readonly panX?: { readonly key: string };
  readonly panY?: { readonly key: string };
  readonly children: readonly ShapeView[];
};
/** An existing component trusted through a declared contract (SUI-SPEC-M-ISLAND): a fixed box the host fills. */
export type IslandView = {
  readonly kind: "island";
  readonly id: string;
  readonly when?: When;
  /** What it is, for the trust report ("map", "chart", ...). */
  readonly component: string;
  readonly width: number;
  readonly height: number;
  /** The accessible name. */
  readonly label: string;
  /** ARIA role (default "application"). */
  readonly role?: string;
  /** Events it may send; the state that shows it must handle each. */
  readonly events?: readonly string[];
  /** Path of the browser contract test; without it the island is only trusted. */
  readonly tested?: string;
};
export type View = CanvasView | ShapeView | IslandView | StackView | RowView | TextView | ButtonView | InputView | ToggleView | SelectView | ProgressView | ImageView | IconView | LayerView;

export const stack = (p: Omit<StackView, "kind">): StackView => ({ kind: "stack", ...p });
/**
 * A list of at most `max` items whose length is the int `count` in context (SUI-SPEC-M-LIST). The template
 * `item(i)` is expanded for every index and each item is shown only while `count` is at least i+1; `empty`
 * is shown while `count` is 0. The checker therefore lays the list out for every count (0, 1, ..., max).
 */
export const list = (
  p: Omit<StackView, "kind" | "children"> & {
    readonly count: string;
    readonly max: number;
    readonly item: (i: number) => View;
    readonly empty?: View;
    /** A resource that supplies the data: items show while it is `ok`, `empty` while it is `empty` (SUI-SPEC-M-LIST-RESOURCE). */
    readonly resource?: string;
  },
): StackView => {
  if (!Number.isInteger(p.max) || p.max < 1 || p.max > 200) throw new Error("list: max must be an integer in 1..=200");
  const { count, max, item, empty, resource, ...rest } = p;
  const gate = (v: View, cond: When): View => ({ ...v, when: v.when ? { all: [v.when, cond] } : cond }) as View;
  const kids: View[] = [];
  const ok: When | undefined = resource === undefined ? undefined : { key: resource, is: "equals", value: "ok" };
  const none: When = resource === undefined ? { key: count, is: "atMost", n: 0 } : { key: resource, is: "equals", value: "empty" };
  for (let i = 0; i < max; i++) {
    const more: When = { key: count, is: "atLeast", n: i + 1 };
    kids.push(gate(item(i), ok === undefined ? more : { all: [ok, more] }));
  }
  if (empty) kids.push(gate(empty, none));
  return { kind: "stack", ...rest, listCount: count, listMax: max, children: kids };
};
export const row = (p: Omit<RowView, "kind">): RowView => ({ kind: "row", ...p });
export const text = (p: Omit<TextView, "kind">): TextView => ({ kind: "text", ...p });
export const button = (p: Omit<ButtonView, "kind">): ButtonView => ({ kind: "button", ...p });
export const island = (p: Omit<IslandView, "kind">): IslandView => ({ kind: "island", ...p });
export const canvas = (p: Omit<CanvasView, "kind">): CanvasView => ({ kind: "canvas", ...p });
export const shape = (p: Omit<ShapeView, "kind">): ShapeView => ({ kind: "shape", ...p });
/**
 * A dynamic collection: `item(i)` for every index up to `max`, shown while `count` is at least i+1 (and, with a `resource`,
 * while it is ok). Unlike `list` it returns the nodes themselves, so it works wherever children go, a canvas included.
 */
export function each<V extends View>(p: { readonly count: string; readonly max: number; readonly item: (i: number) => V; readonly resource?: string }): V[] {
  if (!Number.isInteger(p.max) || p.max < 1 || p.max > 200) throw new Error("each: max must be an integer in 1..=200");
  const out: V[] = [];
  for (let i = 0; i < p.max; i++) {
    const node = p.item(i);
    const more: When = { key: p.count, is: "atLeast", n: i + 1 };
    const cond: When = p.resource === undefined ? more : { all: [{ key: p.resource, is: "equals", value: "ok" }, more] };
    out.push({ ...node, when: node.when ? { all: [node.when, cond] } : cond, listCount: p.count, listMax: p.max } as V);
  }
  return out;
}
export const image = (p: Omit<ImageView, "kind">): ImageView => ({ kind: "image", ...p });
export const icon = (p: Omit<IconView, "kind">): IconView => ({ kind: "icon", ...p });
export const progress = (p: Omit<ProgressView, "kind">): ProgressView => ({ kind: "progress", ...p });
export const select = (p: Omit<SelectView, "kind">): SelectView => ({ kind: "select", ...p });
export const toggle = (p: Omit<ToggleView, "kind">): ToggleView => ({ kind: "toggle", ...p });
export const input = (p: Omit<InputView, "kind">): InputView => ({ kind: "input", ...p });

/** Ids must be unique within a tree so diagnostics and diffs can address nodes. */
export function duplicateIds(root: View): string[] {
  const seen = new Set<string>();
  const dup = new Set<string>();
  const walk = (v: View): void => {
    if (seen.has(v.id)) dup.add(v.id);
    seen.add(v.id);
    if (v.kind === "stack" || v.kind === "row" || v.kind === "layer") v.children.forEach(walk);
  };
  walk(root);
  return [...dup].sort();
}

export type LayerName = string;
export type Place = "top-start" | "top-end" | "bottom-start" | "bottom-end" | "center";
/**
 * Overlay (toast/dropdown/modal). Lives in a managed layer; never positions itself with raw CSS.
 * Children are laid out as a column inside `padding`. Omit width/height to size the layer to its
 * content (recommended); explicit sizes smaller than the content are an error (SUI0108).
 */
export type LayerView = {
  readonly kind: "layer";
  readonly id: string;
  /** Show this node only when context[key] is empty or non-empty (SUI-SPEC-M-WHEN). */
  readonly when?: When;
  readonly layer: LayerName;
  /** Viewport placement. Omit when `anchor` is set. */
  readonly place?: Place;
  /** Id of a base-view node the layer hangs off (dropdown, tooltip); placed `side` of it with a 4px gap. */
  readonly anchor?: string;
  readonly side?: "bottom-start" | "bottom-end" | "top-start" | "top-end";
  readonly width?: number;
  readonly height?: number;
  readonly padding?: SpaceToken;
  readonly gap?: SpaceToken;
  readonly background?: ColorToken;
  /** Outline colour (drawn without changing the box size). */
  readonly border?: ColorToken;
  readonly radius?: RadiusToken;
  /** Dim the whole viewport behind the layer (modal). A scrim layer covers everything on purpose. */
  readonly scrim?: boolean;
  /** Ids of base-view nodes this layer may cover on purpose, or "all". */
  readonly mayCover?: readonly string[] | "all";
  readonly children: readonly View[];
};
export const layer = (p: Omit<LayerView, "kind">): LayerView => ({ kind: "layer", ...p });
