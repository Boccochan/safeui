// (promoted from apps2) analytics dashboard. KPI cards (equal width), bar chart as progress rows, range switch, deltas.
const kpi = (id, label, value, delta, good) =>
  stack({ id, fill: true, gap: space(1), padding: space(3), background: color("surface"), radius: radius(2), children: [
    text({ id: `${id}-l`, content: label, variant: "caption", color: color("text") }),
    text({ id: `${id}-v`, content: value, variant: "heading", color: color("text") }),
    text({ id: `${id}-d`, content: delta, variant: "caption", color: good ? color("success") : color("danger") }),
  ] });
const bar = (id, label, v) =>
  row({ id, gap: space(2), align: "center", children: [
    text({ id: `${id}-t`, content: label, cols: 4, variant: "caption" }),
    progress({ id: `${id}-p`, value: v, max: 10, cols: 26 }),
    text({ id: `${id}-n`, content: `${v * 10}`, cols: 3, align: "end", variant: "caption" }),
  ] });
const dashboard = machine({
  id: "dashboard",
  initial: "main",
  context: { range: choice({ value: "7d", options: ["7d", "30d", "90d"] }) },
  states: {
    main: {
      view: stack({ id: "root", fill: true, padding: space(3), gap: space(3), children: [
        row({ id: "head", fill: true, justify: "between", align: "center", gap: space(2), children: [
          text({ id: "title", content: "Overview", variant: "heading" }),
          select({ id: "range", options: ["7d", "30d", "90d"], bind: "range", onSelect: "range" }),
        ] }),
        row({ id: "cards", fill: true, gap: space(2), children: [
          kpi("k1", "Visitors", "12.4k", "+8%", true),
          kpi("k2", "Orders", "318", "-2%", false),
        ] }),
        text({ id: "chart-t", content: "Sales by day", variant: "heading" }),
        bar("mon", "Mon", 4),
        bar("tue", "Tue", 7),
        bar("wed", "Wed", 9),
        bar("thu", "Thu", 6),
        text({ id: "note", content: "Showing the last 7 days", variant: "caption", color: color("text"), when: { key: "range", is: "equals", value: "7d" } }),
        text({ id: "note2", content: "Showing the last 30 days", variant: "caption", color: color("text"), when: { key: "range", is: "equals", value: "30d" } }),
        text({ id: "note3", content: "Showing the last 90 days", variant: "caption", color: color("text"), when: { key: "range", is: "equals", value: "90d" } }),
      ] }),
      on: { range: "main" },
    },
  },
});
