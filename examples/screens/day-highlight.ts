// One of 21 days is highlighted: 21 conditions on ONE key (SUI-SPEC-M-WHEN-BY-VALUE). The variants come
// from the values the key can take (22), not from 2^21 combinations, so the check is exhaustive.
const days = Array.from({ length: 21 }, (_, i) => `d${i + 1}`);
const cell = (id) =>
  stack({ id: `c-${id}`, fill: true, gap: space(0), align: "center", children: [
    button({ id: `on-${id}`, label: id, onPress: "pick", arg: id, size: "compact", background: color("primary"), color: color("white"), when: { key: "day", is: "equals", value: id } }),
    button({ id: `off-${id}`, label: id, onPress: "pick", arg: id, size: "compact", when: { key: "day", is: "notEquals", value: id } }),
  ] });
const week = (from) => row({ id: `w${from}`, fill: true, gap: space(0), children: [cell(days[from]), cell(days[from + 1]), cell(days[from + 2]), cell(days[from + 3]), cell(days[from + 4]), cell(days[from + 5]), cell(days[from + 6])] });
const highlight = machine({
  id: "day-highlight",
  initial: "main",
  context: { day: choice({ value: "d1", options: days }) },
  states: {
    main: {
      view: stack({ id: "root", fill: true, padding: space(3), gap: space(2), children: [
        text({ id: "title", content: ["Picked: ", val({ key: "day" })], cols: 12 }),
        week(0), week(7), week(14),
      ] }),
      on: { pick: { to: "main", set: { day: "$arg" } } },
    },
  },
});
