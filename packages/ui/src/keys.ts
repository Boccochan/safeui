// Spec: SUI-SPEC-M-KEYS. Keyboard chords: the same normal form as the checker (model.rs normalize_chord).
export const NAMED_KEYS = ["Enter", "Escape", "Delete", "Backspace", "Tab", "Space", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Home", "End", "PageUp", "PageDown"] as const;
const MODS = ["ctrl", "shift", "alt", "meta"] as const;

/** Canonical chord (modifiers in the order ctrl, shift, alt, meta, then the key) or `undefined` when it is not one. */
export function normalizeChord(s: string): string | undefined {
  const parts = s.split("+");
  const key = parts[parts.length - 1]!;
  const seen = new Set<string>();
  for (const m of parts.slice(0, -1)) {
    const lower = m.toLowerCase();
    if (!(MODS as readonly string[]).includes(lower) || seen.has(lower)) return undefined;
    seen.add(lower);
  }
  const named = NAMED_KEYS.find((n) => n.toLowerCase() === key.toLowerCase());
  const k = [...key].length === 1 ? key.toLowerCase() : named;
  if (k === undefined) return undefined;
  return [...MODS.filter((m) => seen.has(m)), k].join("+");
}

/** The chord of a DOM keyboard event, in normal form. */
export function chordOf(e: { key: string; ctrlKey?: boolean; shiftKey?: boolean; altKey?: boolean; metaKey?: boolean }): string | undefined {
  const key = e.key === " " ? "Space" : e.key;
  if (["Control", "Shift", "Alt", "Meta"].includes(key)) return undefined;
  const mods = [e.ctrlKey && "ctrl", e.shiftKey && "shift", e.altKey && "alt", e.metaKey && "meta"].filter(Boolean).join("+");
  // shift is part of a character's identity ("A", "?"), not a modifier of a letter shortcut, unless other modifiers are held
  return normalizeChord((mods ? mods + "+" : "") + key);
}
