// Probe 20: shopping cart with quantity +/- and a changing total. context is string-only; no arithmetic.
const cart = machine({
  id: "cart",
  initial: "one",
  context: { qty: "1" },
  states: {
    one: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [
        text({ id: "title", content: "Cart", variant: "heading" }),
        row({ id: "line", gap: space(3), align: "center", children: [
          text({ id: "name", content: "Coffee beans", cols: 14 }),
          button({ id: "minus", label: "-", onPress: "dec" }),
          text({ id: "qty", content: "1", cols: 3 }),
          button({ id: "plus", label: "+", onPress: "inc" }),
        ] }),
        text({ id: "total", content: "Total: $12", variant: "heading" }),
        button({ id: "pay", label: "Pay", onPress: "pay", background: color("primary"), color: color("white") }),
      ] }),
      on: { inc: "one", dec: "one", pay: "one" },
    },
  },
});
