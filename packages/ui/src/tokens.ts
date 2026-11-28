// Spec: SUI-SPEC-UI-TOKENS. Styles are expressed only through branded tokens.
declare const brand: unique symbol;
type Brand<T, B extends string> = T & { readonly [brand]: B };

export type ColorToken = Brand<string, "color">;
export type SpaceToken = Brand<number, "space">;

export const color = (name: string): ColorToken => name as ColorToken;
export const space = (step: 0 | 1 | 2 | 3 | 4 | 6 | 8): SpaceToken =>
  (step * 4) as SpaceToken;

export type RadiusToken = Brand<number, "radius">;
/** Corner radius; one step = 4px. Allowed steps come from rules.yaml `radius_steps`. */
export const radius = (step: 0 | 1 | 2 | 3 | 4): RadiusToken => (step * 4) as RadiusToken;
