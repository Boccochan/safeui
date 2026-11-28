const checkout = machine({
  id: "checkout",
  initial: "idle",
  states: {
    idle: {
      view: stack({
        id: "root",
        gap: space(4),
        children: [text({ id: "title", content: "Order" }), button({ id: "pay", label: "Pay", onPress: "pay" })],
      }),
      on: { pay: "toast" },
    },
    toast: {
      view: stack({
        id: "root",
        gap: space(4),
        children: [
          text({ id: "title", content: "Order" }),
          button({ id: "pay", label: "Pay", onPress: "pay" }),
          layer({ id: "notice", layer: "toast", place: "top-start", width: 200, height: 60, children: [] }),
        ],
      }),
      on: { dismiss: "idle", pay: "toast" },
    },
    orphan: { view: text({ id: "o", content: "never shown" }), on: {} },
  },
});
