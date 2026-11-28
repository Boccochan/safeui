// Several independent numbers in one line (SUI-SPEC-M-INT-TEXT-INDEPENDENT): 121 x 6 x 9 value
// combinations, but the parts share no key so the widest line is found part by part.
const quote = machine({
  id: "quote-summary",
  initial: "main",
  context: {
    age: int({ value: 30, min: 0, max: 120 }),
    kids: int({ value: 0, min: 0, max: 5 }),
    months: int({ value: 12, min: 1, max: 36 }),
  },
  states: {
    main: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [
        text({ id: "who", content: ["Age ", val({ key: "age" }), ", ", val({ key: "kids" }), " kids, ", val({ key: "months" }), " months"], cols: 30 }),
        text({ id: "price", content: ["$", val({ terms: [{ key: "age", times: 2 }, { key: "kids", times: 15 }], plus: 40 }), " / month"], variant: "heading", cols: 20 }),
        button({ id: "older", label: "Older", onPress: "older" }),
      ] }),
      on: { older: { to: "main", set: { age: "+1" } } },
    },
  },
});
