// App 1: e-commerce checkout. cart -> address -> payment -> (confirm modal) -> done.
// GAP (written naturally): the grand total is a sum of two quantities; val() takes one int key.
const line = (id, name, qty, price, key) =>
  row({ id, gap: space(2), align: "center", children: [
    text({ id: `${id}-name`, content: name, cols: 12 }),
    button({ id: `${id}-minus`, label: "-", onPress: `${key}-dec` }),
    text({ id: `${id}-qty`, content: [val({ key })], cols: 2 }),
    button({ id: `${id}-plus`, label: "+", onPress: `${key}-inc` }),
    text({ id: `${id}-sum`, content: ["$", val({ key, times: price })], cols: 4, align: "end" }),
  ] });

const frame = (title, body) =>
  stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
    text({ id: "title", content: title, variant: "heading" }),
    ...body,
  ] });

const checkout = machine({
  id: "checkout",
  initial: "cart",
  context: { beans: int({ value: 1, min: 0, max: 9 }), tea: int({ value: 0, min: 0, max: 9 }), name: "", addr: "", pay: "Card" },
  states: {
    cart: {
      view: frame("Cart", [
        line("l1", "Coffee beans", 1, 12, "beans"),
        line("l2", "Green tea", 1, 8, "tea"),
        text({ id: "empty", content: "Your cart is empty", variant: "caption", color: color("text"), when: { key: "beans", is: "atMost", n: 0 } }),
        button({ id: "next", label: "Checkout", onPress: "next", background: color("primary"), color: color("white"), when: { key: "beans", is: "atLeast", n: 1 } }),
      ]),
      on: {
        "beans-inc": { to: "cart", set: { beans: "+1" } },
        "beans-dec": { to: "cart", set: { beans: "-1" } },
        "tea-inc": { to: "cart", set: { tea: "+1" } },
        "tea-dec": { to: "cart", set: { tea: "-1" } },
        next: "address",
      },
    },
    address: {
      view: frame("Shipping", [
        input({ id: "name", placeholder: "Full name", cols: 24, bind: "name", onInput: "edit" }),
        input({ id: "addr", placeholder: "Address", cols: 24, bind: "addr", onInput: "edit" }),
        text({ id: "need", content: "Name and address are required", variant: "caption", color: color("danger"), when: { key: "addr", is: "empty" } }),
        row({ id: "actions", gap: space(3), children: [
          button({ id: "back", label: "Back", onPress: "back" }),
          button({ id: "go", label: "Continue", onPress: "next", background: color("primary"), color: color("white"), when: { key: "addr", is: "nonempty" } }),
        ] }),
      ]),
      on: { edit: "address", back: "cart", next: "payment" },
    },
    payment: {
      view: frame("Payment", [
        select({ id: "pay", options: ["Card", "Bank", "Cash"], bind: "pay", onSelect: "pick" }),
        button({ id: "place", label: "Place order", onPress: "place", background: color("primary"), color: color("white") }),
        button({ id: "back", label: "Back", onPress: "back" }),
        layer({ id: "confirm", layer: "modal", place: "center", scrim: true, padding: space(4), gap: space(3), background: color("white"), border: color("text"), when: { key: "name", is: "empty" }, children: [
          text({ id: "c-t", content: "Order as guest?" }),
          button({ id: "c-yes", label: "Yes", onPress: "place" }),
        ] }),
      ]),
      on: { pick: "payment", place: "done", back: "address" },
    },
    done: {
      view: frame("Thank you!", [
        text({ id: "msg", content: "Your order is on its way.", color: color("text") }),
        button({ id: "again", label: "Shop more", onPress: "again" }),
        layer({ id: "toast", layer: "toast", place: "bottom-end", padding: space(3), background: color("success"), children: [text({ id: "t", content: "Order placed", color: color("white") })] }),
      ]),
      on: { again: "cart" },
      after: { ms: 4000, to: "cart" },
    },
  },
});
