// Spec: SUI-SPEC-M-I18N. Message catalogs lowered into `val({ key, map })` lookups on a locale choice, so every text
// in every language is checked for width like any other text, and the locale is an ordinary key (selectable, storable).
import { choice, type ChoiceSpec } from "./machine.ts";
import { val, type ValExpr } from "./view.ts";

export type I18nParams = {
  /** The context key holding the current locale. */
  readonly key: string;
  /** Messages per locale: `{ en: { hello: "Hello, {name}" }, ja: { hello: "{name}さん、こんにちは" } }`. The first locale is the default. */
  readonly locales: Readonly<Record<string, Readonly<Record<string, string>>>>;
};

export type I18n = {
  /** Put this under `context[key]`: a choice over the locales (bind a `select` to it to let the user switch). */
  readonly locale: ChoiceSpec;
  /** The parts of a text (or button label) saying `message` in the current locale; `{name}` placeholders take `params[name]`. */
  readonly tr: (message: string, params?: Readonly<Record<string, ValExpr>>) => readonly (string | ValExpr)[];
};

const split = (s: string): { frags: string[]; names: string[] } => {
  const frags: string[] = [];
  const names: string[] = [];
  let rest = s;
  for (let m = /\{([A-Za-z][A-Za-z0-9]*)\}/.exec(rest); m !== null; m = /\{([A-Za-z][A-Za-z0-9]*)\}/.exec(rest)) {
    frags.push(rest.slice(0, m.index));
    names.push(m[1] as string);
    rest = rest.slice(m.index + m[0].length);
  }
  frags.push(rest);
  return { frags, names };
};

export function i18n(p: I18nParams): I18n {
  const names = Object.keys(p.locales);
  if (names.length === 0) throw new Error("i18n: declare at least one locale");
  const first = names[0] as string;
  const all = new Set<string>();
  for (const l of names) for (const k of Object.keys(p.locales[l] ?? {})) all.add(k);
  for (const k of [...all].sort()) {
    const ref = split(p.locales[first]?.[k] ?? "");
    for (const l of names) {
      const text = p.locales[l]?.[k];
      if (text === undefined) throw new Error(`i18n: the message "${k}" is missing in the locale "${l}"`);
      const sp = split(text);
      if (sp.names.join(",") !== ref.names.join(",")) {
        throw new Error(`i18n: the message "${k}" has the placeholders [${sp.names.join(", ")}] in "${l}" but [${ref.names.join(", ")}] in "${first}"; keep the same placeholders in the same order (split a message whose word order differs into two)`);
      }
    }
  }
  return {
    locale: choice({ value: first, options: names }),
    tr(message, params = {}) {
      const per = names.map((l) => [l, p.locales[l]?.[message]] as const);
      if (per.some(([, t]) => t === undefined)) throw new Error(`i18n: unknown message "${message}"`);
      const ref = split(p.locales[first]?.[message] as string);
      for (const n of ref.names) if (params[n] === undefined) throw new Error(`i18n: the message "${message}" needs the parameter "${n}"`);
      const parts: (string | ValExpr)[] = [];
      for (let i = 0; i <= ref.names.length; i++) {
        const map = Object.fromEntries(per.map(([l, t]) => [l, split(t as string).frags[i] as string]));
        if (Object.values(map).some((x) => x !== "")) parts.push(val({ key: p.key, map }));
        const name = ref.names[i];
        if (name !== undefined) parts.push(params[name] as ValExpr);
      }
      return parts;
    },
  };
}
