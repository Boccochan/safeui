// Written the natural JS way (SUI-SPEC-M-EVAL-JS): ===, &&, !, closures over helper parameters in
// .map, object spread of shared events, Array.from, filter/join and undefined.
const days = ["M", "T", "W", "T", "F"];
const cell = (n, sel) =>
  button({
    id: `d${n}`,
    label: `${n}`,
    onPress: "pick",
    background: sel === n ? color("primary") : color("surface"),
    color: sel === n && !false ? color("white") : color("text"),
  });
const week = (sel) =>
  row({ id: "week", gap: space(1), children: [1, 2, 3, 4, 5].map((n) => cell(n, sel)) });
const heads = Array.from({ length: 5 }, (_, i) =>
  text({ id: `h${i}`, content: days[i], cols: 5, variant: "caption", align: "center" }),
);
const shared = { pick: "chosen" };
const visible = ["Mon", "Tue", "Wed"].filter((d) => d !== "Tue");
const page = (sel, note) =>
  stack({ id: "root", padding: space(3), gap: space(3), children: [
    text({ id: "title", content: visible.join(" / "), variant: "heading" }),
    row({ id: "heads", gap: space(1), children: heads }),
    week(sel),
    text({ id: "note", content: note ?? "Pick a day", variant: "caption", color: color("text") }),
    button({ id: "clear", label: "Clear", onPress: "clear", background: sel > 0 ? color("primary") : undefined, color: sel > 0 ? color("white") : undefined }),
  ] });
const calendar = machine({
  id: "calendar-week",
  initial: "none",
  states: {
    none: { view: page(0), on: { ...shared, clear: "none" } },
    chosen: { view: page(3, "Day 3 selected"), on: { ...shared, clear: "none" } },
  },
});
