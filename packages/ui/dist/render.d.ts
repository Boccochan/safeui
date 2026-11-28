import type { View } from "./view.ts";
/** Palette name -> CSS colour. rules.yaml `colors` overrides these defaults. */
export type Theme = Readonly<Record<string, string>>;
export declare const defaultTheme: Theme;
export declare const cells: (s: string) => number;
export declare function renderToHtml(v: View, theme?: Theme, ctx?: Readonly<Record<string, string>>): string;
