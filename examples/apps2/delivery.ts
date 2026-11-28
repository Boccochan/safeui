// App 5: delivery tracking. Stepper (placed/cooking/on the way/arrived), ETA, cancel with confirm.
const stage = (id, label, on) =>
  row({ id, gap: space(2), align: "center", children: [
    stack({ id: `${id}-dot`, gap: space(0), padding: space(2), radius: radius(4), background: on ? color("success") : color("surface"), children: [text({ id: `${id}-d`, content: on ? "v" : " ", color: on ? color("white") : color("text"), cols: 1, align: "center" })] }),
    text({ id: `${id}-t`, content: label, color: on ? color("text") : color("text"), variant: on ? "heading" : "body" }),
  ] });
const screen = (n, eta, extra) =>
  stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
    text({ id: "title", content: "Order #1042", variant: "heading" }),
    stage("p1", "Order placed", n >= 1),
    stage("p2", "Cooking", n >= 2),
    stage("p3", "On the way", n >= 3),
    stage("p4", "Arrived", n >= 4),
    text({ id: "eta", content: eta, color: color("text"), cols: 24 }),
    button({ id: "cancel", label: "Cancel order", onPress: "ask", background: color("danger"), color: color("white"), when: { key: "stage", is: "atMost", n: 2 } }),
    ...extra,
  ] });
const delivery = machine({
  id: "delivery",
  initial: "placed",
  context: { stage: int({ value: 1, min: 1, max: 4 }) },
  states: {
    placed: { view: screen(1, "Arrives in about 35 min", []), on: { advance: { to: "cooking", set: { stage: 2 } }, ask: "confirm" } },
    cooking: { view: screen(2, "Arrives in about 25 min", []), on: { advance: { to: "enroute", set: { stage: 3 } }, ask: "confirm" } },
    enroute: { view: screen(3, "Arrives in about 10 min", []), on: { advance: { to: "arrived", set: { stage: 4 } } } },
    arrived: { view: screen(4, "Delivered. Enjoy!", []), on: {} },
    confirm: {
      view: screen(1, "Arrives in about 35 min", [
        layer({ id: "dlg", layer: "modal", place: "center", scrim: true, padding: space(4), gap: space(3), background: color("white"), border: color("danger"), children: [
          text({ id: "dlg-t", content: "Cancel this order?" }),
          row({ id: "dlg-a", gap: space(3), children: [
            button({ id: "keep", label: "Keep", onPress: "keep" }),
            button({ id: "yes", label: "Cancel it", onPress: "yes", background: color("danger"), color: color("white") }),
          ] }),
        ] }),
      ]),
      on: { keep: "placed", yes: "placed", advance: "confirm", ask: "confirm" },
    },
  },
});
