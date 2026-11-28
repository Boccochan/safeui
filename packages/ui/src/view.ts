// Spec: SUI-SPEC-UI-VIEW. UI is a plain data tree; every node has a declared stable id.
import type { ColorToken, SpaceToken } from "./tokens.ts";

export type StackView = {
  readonly kind: "stack";
  readonly id: string;
  readonly gap: SpaceToken;
  readonly background?: ColorToken;
  readonly children: readonly View[];
};
export type TextView = {
  readonly kind: "text";
  readonly id: string;
  readonly content: string;
  readonly color?: ColorToken;
};
export type ButtonView = {
  readonly kind: "button";
  readonly id: string;
  readonly label: string;
  /** Name of the statechart event sent when pressed. */
  readonly onPress: string;
};
export type View = StackView | TextView | ButtonView | LayerView;

export const stack = (p: Omit<StackView, "kind">): StackView => ({ kind: "stack", ...p });
export const text = (p: Omit<TextView, "kind">): TextView => ({ kind: "text", ...p });
export const button = (p: Omit<ButtonView, "kind">): ButtonView => ({ kind: "button", ...p });

/** Ids must be unique within a tree so diagnostics and diffs can address nodes. */
export function duplicateIds(root: View): string[] {
  const seen = new Set<string>();
  const dup = new Set<string>();
  const walk = (v: View): void => {
    if (seen.has(v.id)) dup.add(v.id);
    seen.add(v.id);
    if (v.kind === "stack" || v.kind === "layer") v.children.forEach(walk);
  };
  walk(root);
  return [...dup].sort();
}

export type LayerName = string;
export type Place = "top-start" | "top-end" | "bottom-start" | "bottom-end" | "center";
/** Overlay (toast/dropdown/modal). Lives in a managed layer; never positions itself with raw CSS. */
export type LayerView = {
  readonly kind: "layer";
  readonly id: string;
  readonly layer: LayerName;
  readonly place: Place;
  readonly width: number;
  readonly height: number;
  /** Ids of base-view buttons this layer is allowed to cover. */
  readonly mayCover?: readonly string[];
  readonly children: readonly View[];
};
export const layer = (p: Omit<LayerView, "kind">): LayerView => ({ kind: "layer", ...p });
