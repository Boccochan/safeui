// App 9: weather. Current temp with unit switch (C/F), hourly strip, weekly high/low bars.
const hour = (id, h, t) =>
  stack({ id, gap: space(1), align: "center", children: [
    text({ id: `${id}-h`, content: h, variant: "caption", color: color("text"), cols: 5, align: "center" }),
    text({ id: `${id}-t`, content: [val({ key: "temp", plus: t })], cols: 5, align: "center" }),
  ] });
const day = (id, d, hi, lo) =>
  row({ id, gap: space(2), align: "center", children: [
    text({ id: `${id}-d`, content: d, cols: 4 }),
    progress({ id: `${id}-p`, value: hi, max: 40, cols: 20 }),
    text({ id: `${id}-v`, content: `${lo}-${hi}`, variant: "caption", cols: 7, align: "end" }),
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
        text({ id: "now", content: [val({ key: "temp" }), " deg ", val({ key: "unit" })], variant: "heading", cols: 12 }),
        row({ id: "hours", fill: true, gap: space(1), children: [hour("h1", "Now", 0), hour("h2", "13:00", 1), hour("h3", "14:00", 2), hour("h4", "15:00", 1), hour("h5", "16:00", -1)] }),
        day("d1", "Mon", 24, 17),
        day("d2", "Tue", 27, 19),
        day("d3", "Wed", 22, 16),
      ] }),
      on: { unit: "main" },
    },
  },
});
