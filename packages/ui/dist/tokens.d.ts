declare const brand: unique symbol;
type Brand<T, B extends string> = T & {
    readonly [brand]: B;
};
export type ColorToken = Brand<string, "color">;
export type SpaceToken = Brand<number, "space">;
export declare const color: (name: string) => ColorToken;
export declare const space: (step: 0 | 1 | 2 | 3 | 4 | 6 | 8) => SpaceToken;
export type RadiusToken = Brand<number, "radius">;
/** Corner radius; one step = 4px. Allowed steps come from rules.yaml `radius_steps`. */
export declare const radius: (step: 0 | 1 | 2 | 3 | 4) => RadiusToken;
export {};
