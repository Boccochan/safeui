// Probe 8: dashboard cards in a 3-column grid; cards should be the same width. No grid -> rows of rows.
const stat = (id, label, value) =>
  stack({ id, gap: space(1), padding: space(3), background: color("surface"), radius: radius(2), children: [
    text({ id: `${id}-l`, content: label, variant: "caption", color: color("text") }),
    text({ id: `${id}-v`, content: value, variant: "heading", color: color("text") }),
  ] });
const dashboard = machine({
  id: "dashboard",
  initial: "ready",
  states: {
    ready: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [
        text({ id: "title", content: "Overview", variant: "heading" }),
        row({ id: "row1", gap: space(3), children: [stat("s1", "Visitors", "12,400"), stat("s2", "Orders", "318"), stat("s3", "Revenue", "$9,120")] }),
        row({ id: "row2", gap: space(3), children: [stat("s4", "Refunds", "7"), stat("s5", "Conversion rate", "2.6%"), stat("s6", "Avg. cart", "$28.7")] }),
        button({ id: "refresh", label: "Refresh", onPress: "refresh" }),
      ] }),
      on: { refresh: "ready" },
    },
  },
});
