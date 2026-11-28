// A cart whose total follows the quantity (SUI-SPEC-M-INT-TEXT): the checker renders the total for
// every quantity 0..9 and requires the fixed `cols` box to fit the widest one. `when` on the int hides
// Pay and shows a hint when the cart is empty (SUI-SPEC-M-INT-WHEN).
const cart = machine({
  id: "cart",
  initial: "main",
  context: { qty: int({ value: 1, min: 0, max: 9 }) },
  states: {
    main: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [
        text({ id: "title", content: "Cart", variant: "heading" }),
        row({ id: "line", gap: space(3), align: "center", children: [
          text({ id: "name", content: "Coffee beans", cols: 14 }),
          button({ id: "minus", label: "-", onPress: "dec" }),
          text({ id: "qty", content: [val({ key: "qty" })], cols: 3 }),
          button({ id: "plus", label: "+", onPress: "inc" }),
        ] }),
        text({ id: "total", content: ["Total: $", val({ key: "qty", times: 12 })], cols: 11, variant: "heading" }),
        text({ id: "empty", content: "Your cart is empty", variant: "caption", color: color("text"), when: { key: "qty", is: "atMost", n: 0 } }),
        button({ id: "pay", label: "Pay", onPress: "pay", background: color("primary"), color: color("white"), when: { key: "qty", is: "atLeast", n: 1 } }),
      ] }),
      on: {
        inc: { to: "main", set: { qty: "+1" } },
        dec: { to: "main", set: { qty: "-1" } },
        pay: "main",
      },
    },
  },
});
