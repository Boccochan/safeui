export const stack = (p) => ({ kind: "stack", ...p });
export const row = (p) => ({ kind: "row", ...p });
export const text = (p) => ({ kind: "text", ...p });
export const button = (p) => ({ kind: "button", ...p });
export const input = (p) => ({ kind: "input", ...p });
/** Ids must be unique within a tree so diagnostics and diffs can address nodes. */
export function duplicateIds(root) {
    const seen = new Set();
    const dup = new Set();
    const walk = (v) => {
        if (seen.has(v.id))
            dup.add(v.id);
        seen.add(v.id);
        if (v.kind === "stack" || v.kind === "row" || v.kind === "layer")
            v.children.forEach(walk);
    };
    walk(root);
    return [...dup].sort();
}
export const layer = (p) => ({ kind: "layer", ...p });
