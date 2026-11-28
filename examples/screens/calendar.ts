// A 7-column month on a 360px screen (SUI-SPEC-M-COMPACT): compact buttons inside equal-width fill
// columns, one event with an arg for all 21 days, the picked day kept in an int.
const dow = ["M", "T", "W", "T", "F", "S", "S"];
const day = (n) =>
  stack({ id: `c${n}`, fill: true, gap: space(0), align: "center", children: [
    button({ id: `d${n}`, label: `${n}`, onPress: "pick", arg: n, size: "compact" }),
  ] });
const week = (id, from) =>
  row({ id, fill: true, gap: space(0), children: [day(from), day(from + 1), day(from + 2), day(from + 3), day(from + 4), day(from + 5), day(from + 6)] });
const calendar = machine({
  id: "calendar",
  initial: "main",
  context: { picked: int({ value: 1, min: 1, max: 21 }) },
  states: {
    main: {
      view: stack({ id: "root", fill: true, padding: space(3), gap: space(2), children: [
        text({ id: "title", content: "December 2026", variant: "heading" }),
        row({ id: "dow", fill: true, gap: space(0), children: dow.map((d, i) => stack({ id: `h${i}`, fill: true, gap: space(0), align: "center", children: [text({ id: `ht${i}`, content: d, variant: "caption", cols: 2, align: "center" })] })) }),
        week("w1", 1),
        week("w2", 8),
        week("w3", 15),
        text({ id: "sel", content: ["Picked: Dec ", val({ key: "picked" })], cols: 14 }),
      ] }),
      on: { pick: { to: "main", set: { picked: "$arg" } } },
    },
  },
});
