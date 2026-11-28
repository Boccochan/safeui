// Each state guarantees the stage it is in (SUI-SPEC-M-STATE-INVARIANTS): the cancel button's `when`
// is only checked for the stages that state can have, so `arrived` needs no dead `ask` handler.
const stage = (id, label) => text({ id, content: label, color: color("text") });
const screen = (label, extra) =>
  stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
    text({ id: "title", content: "Order #1042", variant: "heading" }),
    progress({ id: "bar", bind: "stage", max: 4, cols: 30 }),
    stage("now", label),
    button({ id: "cancel", label: "Cancel order", onPress: "ask", background: color("danger"), color: color("white"), when: { key: "stage", is: "atMost", n: 2 } }),
    ...extra,
  ] });
const delivery = machine({
  id: "delivery-tracking",
  initial: "placed",
  context: { stage: int({ value: 1, min: 1, max: 4 }) },
  states: {
    placed: { with: { stage: 1 }, view: screen("Order placed", []), on: { advance: { to: "cooking", set: { stage: 2 } }, ask: "confirm" } },
    cooking: { with: { stage: 2 }, view: screen("Cooking", []), on: { advance: { to: "enroute", set: { stage: 3 } }, ask: "confirm" } },
    enroute: { with: { stage: 3 }, view: screen("On the way", []), on: { advance: { to: "arrived", set: { stage: 4 } } } },
    arrived: { with: { stage: 4 }, view: screen("Arrived", []), on: {} },
    confirm: {
      with: { stage: [1, 2] },
      view: screen("Cancel this order?", [
        layer({ id: "dlg", layer: "modal", place: "center", scrim: true, padding: space(4), gap: space(3), background: color("white"), border: color("danger"), children: [
          text({ id: "dlg-t", content: "Really cancel?" }),
          row({ id: "dlg-a", gap: space(3), children: [
            button({ id: "keep", label: "Keep", onPress: "keep" }),
            button({ id: "yes", label: "Cancel it", onPress: "yes", background: color("danger"), color: color("white") }),
          ] }),
        ] }),
      ]),
      on: { keep: { to: "placed", set: { stage: 1 } }, yes: { to: "placed", set: { stage: 1 } }, advance: "confirm", ask: "confirm" },
    },
  },
});
