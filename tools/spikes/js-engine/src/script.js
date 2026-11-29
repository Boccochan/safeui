// A representative AI-written authoring script: modern JS, closures, spread, array methods, classes,
// destructuring, optional chaining, template literals, Object.entries/fromEntries, Map/Set, JSON.
const tokens = { primary: "primary", surface: "surface" };
const node = (kind, props, children = []) => ({ kind, ...props, children });
class Cell { constructor(n, sel) { this.n = n; this.sel = sel; }
  view() { return node("button", { id: `d${this.n}`, label: String(this.n), bg: this.sel === this.n ? tokens.primary : tokens.surface }); } }
const days = Array.from({ length: 21 }, (_, i) => i + 1);
const weeks = [0, 7, 14].map((from) => node("row", { id: `w${from}` }, days.slice(from, from + 7).map((n) => new Cell(n, 3).view())));
const flags = new Map(Object.entries({ a: 1, b: 2 }));
const sorted = [...new Set([3, 1, 2, 3])].sort((x, y) => x - y);
const { a, ...rest } = { a: 1, b: 2, c: 3 };
const opt = ({ x: { y: 5 } })?.x?.y ?? 0;
const text = Object.fromEntries(Object.entries({ one: 1, two: 2 }).map(([k, v]) => [k.toUpperCase(), v * 2]));
function* gen() { yield 1; yield 2; }
const g = [...gen()];
const tpl = `${a}-${opt}-${[...flags.keys()].join("+")}`;
JSON.stringify({ weeks, sorted, rest, text, g, tpl, nul: typeof Date, rnd: typeof Math.random, intl: typeof Intl, big: typeof BigInt });
