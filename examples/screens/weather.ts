// Weather (promoted from apps2): the unit switch converts the temperature (`val` div) and swaps the
// daily table with `when` equals; every variant is checked against the fixed boxes.
const day = (id, d, c, f) =>
  row({ id, gap: space(2), align: "center", children: [
    text({ id: `${id}-d`, content: d, cols: 4 }),
    text({ id: `${id}-c`, content: c, variant: "caption", cols: 7, align: "end", when: { key: "unit", is: "equals", value: "C" } }),
    text({ id: `${id}-f`, content: f, variant: "caption", cols: 7, align: "end", when: { key: "unit", is: "equals", value: "F" } }),
  ] });
const weather = machine({
  id: "weather",
  initial: "main",
  context: { temp: int({ value: 21, min: -30, max: 45 }), unit: choice({ value: "C", options: ["C", "F"] }) },
  states: {
    main: {
      view: stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
        row({ id: "head", fill: true, justify: "between", align: "center", gap: space(2), children: [
          text({ id: "city", content: "Tokyo", variant: "heading" }),
          select({ id: "unit", options: ["C", "F"], bind: "unit", onSelect: "unit" }),
        ] }),
        text({ id: "nowc", content: [val({ key: "temp" }), " deg C"], variant: "heading", cols: 10, when: { key: "unit", is: "equals", value: "C" } }),
        text({ id: "nowf", content: [val({ key: "temp", times: 9, div: 5, plus: 32 }), " deg F"], variant: "heading", cols: 10, when: { key: "unit", is: "equals", value: "F" } }),
        day("d1", "Mon", "17-24", "63-75"),
        day("d2", "Tue", "19-27", "66-81"),
        day("d3", "Wed", "16-22", "61-72"),
        row({ id: "adjust", gap: space(3), children: [
          button({ id: "colder", label: "-", onPress: "colder" }),
          button({ id: "warmer", label: "+", onPress: "warmer" }),
        ] }),
      ] }),
      on: { unit: "main", colder: { to: "main", set: { temp: "-1" } }, warmer: { to: "main", set: { temp: "+1" } } },
    },
  },
});
