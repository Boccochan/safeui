// Probe 16: a confirm modal opened from inside another modal (two scrims, stacked layers).
const base = (extra) =>
  stack({ id: "root", padding: space(4), gap: space(3), children: [
    text({ id: "title", content: "Account", variant: "heading" }),
    button({ id: "open", label: "Close account", onPress: "open" }),
    layer({ id: "m1", layer: "modal", place: "center", scrim: true, padding: space(4), gap: space(3), background: color("white"), border: color("text"), children: [
      text({ id: "m1t", content: "Account settings" }),
      button({ id: "danger", label: "Delete account", onPress: "ask", background: color("danger"), color: color("white") }),
      button({ id: "x", label: "Done", onPress: "close" }),
    ] }),
    ...extra,
  ] });
const nested = machine({
  id: "nested-modal",
  initial: "closed",
  states: {
    closed: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [
        text({ id: "title", content: "Account", variant: "heading" }),
        button({ id: "open", label: "Close account", onPress: "open" }),
      ] }),
      on: { open: "level1" },
    },
    level1: { view: base([]), on: { ask: "level2", close: "closed", open: "level1" } },
    level2: {
      view: base([
        layer({ id: "m2", layer: "modal", place: "center", scrim: true, padding: space(4), gap: space(3), background: color("white"), border: color("danger"), children: [
          text({ id: "m2t", content: "Really delete?" }),
          button({ id: "yes", label: "Yes, delete", onPress: "closeAll", background: color("danger"), color: color("white") }),
          button({ id: "no", label: "No", onPress: "back" }),
        ] }),
      ]),
      on: { closeAll: "closed", back: "level1", ask: "level2", close: "level2", open: "level2" },
    },
  },
});
