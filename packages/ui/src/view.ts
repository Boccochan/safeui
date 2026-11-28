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
export type View = StackView | TextView | ButtonView;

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
    if (v.kind === "stack") v.children.forEach(walk);
  };
  walk(root);
  return [...dup].sort();
}
