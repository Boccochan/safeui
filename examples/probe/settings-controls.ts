// Probe 2: checkbox / toggle / radio / select. No such components -> modelled with buttons.
const settings = machine({
  id: "settings-controls",
  initial: "off",
  states: {
    off: {
      view: stack({
        id: "root", padding: space(4), gap: space(3),
        children: [
          text({ id: "title", content: "Notifications", variant: "heading" }),
          row({ id: "r1", gap: space(3), align: "center", children: [text({ id: "l1", content: "Email me", cols: 12 }), button({ id: "t1", label: "OFF", onPress: "toggle" })] }),
          row({ id: "r2", gap: space(3), align: "center", children: [text({ id: "l2", content: "Plan", cols: 12 }), button({ id: "free", label: "Free", onPress: "toggle", background: color("primary"), color: color("white") }), button({ id: "pro", label: "Pro", onPress: "toggle" })] }),
        ],
      }),
      on: { toggle: "on" },
    },
    on: {
      view: stack({
        id: "root", padding: space(4), gap: space(3),
        children: [
          text({ id: "title", content: "Notifications", variant: "heading" }),
          row({ id: "r1", gap: space(3), align: "center", children: [text({ id: "l1", content: "Email me", cols: 12 }), button({ id: "t1", label: "ON", onPress: "toggle", background: color("success"), color: color("white") })] }),
        ],
      }),
      on: { toggle: "off" },
    },
  },
});
