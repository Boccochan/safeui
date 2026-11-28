// App 10: fitness. Steps vs goal (progress), water counter (+/-), weekly mini bar chart.
// GAP (written naturally): a bar chart needs bars of different heights; there is only a horizontal `progress`.
const bar = (id, day, v) =>
  row({ id, gap: space(2), align: "center", children: [
    text({ id: `${id}-d`, content: day, cols: 3, variant: "caption" }),
    progress({ id: `${id}-p`, value: v, max: 10, cols: 20 }),
  ] });
const fitness = machine({
  id: "fitness",
  initial: "today",
  context: { steps: int({ value: 6, min: 0, max: 10 }), water: int({ value: 3, min: 0, max: 8 }) },
  states: {
    today: {
      view: stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
        text({ id: "title", content: "Today", variant: "heading" }),
        text({ id: "steps-l", content: ["Steps ", val({ key: "steps", times: 1000 }), " / 10000"], cols: 24, color: color("text") }),
        progress({ id: "steps", bind: "steps", max: 10, cols: 30 }),
        row({ id: "water", gap: space(2), align: "center", children: [
          text({ id: "water-l", content: ["Water ", val({ key: "water" }), " cups"], cols: 14 }),
          button({ id: "w-", label: "-", onPress: "w-" }),
          button({ id: "w+", label: "+", onPress: "w+", background: color("primary"), color: color("white") }),
        ] }),
        text({ id: "week", content: "This week", variant: "heading" }),
        bar("mon", "Mon", 4),
        bar("tue", "Tue", 7),
        bar("wed", "Wed", 9),
        text({ id: "goal", content: "Goal reached!", color: color("success"), when: { key: "steps", is: "atLeast", n: 10 } }),
      ] }),
      on: { "w-": { to: "today", set: { water: "-1" } }, "w+": { to: "today", set: { water: "+1" } } },
    },
  },
});
