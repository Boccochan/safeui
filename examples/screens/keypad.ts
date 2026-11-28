// Ten buttons, one event: each passes its digit as `arg` and the transition stores it (SUI-SPEC-M-EVENT-ARG).
const key = (d) => button({ id: `k${d}`, label: `${d}`, onPress: "press", arg: d });
const keypad = machine({
  id: "keypad",
  initial: "main",
  context: { last: int({ value: 0, min: 0, max: 9 }) },
  states: {
    main: {
      view: stack({ id: "root", padding: space(4), gap: space(2), align: "center", children: [
        text({ id: "shown", content: ["Last: ", val({ key: "last" })], variant: "heading", cols: 7 }),
        row({ id: "r1", gap: space(1), children: [key(1), key(2), key(3)] }),
        row({ id: "r2", gap: space(1), children: [key(4), key(5), key(6)] }),
        row({ id: "r3", gap: space(1), children: [key(7), key(8), key(9)] }),
        key(0),
      ] }),
      on: { press: { to: "main", set: { last: "$arg" } } },
    },
  },
});
