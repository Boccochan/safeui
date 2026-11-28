// (promoted from apps2) ticket purchase. Quantity, total, payment method, discount code with validation.
const tickets = machine({
  id: "tickets",
  initial: "buy",
  context: {
    adults: int({ value: 1, min: 0, max: 8 }),
    kids: int({ value: 0, min: 0, max: 8 }),
    pay: choice({ value: "Card", options: ["Card", "Cash", "Points"] }),
    code: "",
  },
  states: {
    buy: {
      view: stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
        text({ id: "title", content: "Museum tickets", variant: "heading" }),
        row({ id: "ra", gap: space(2), align: "center", children: [
          text({ id: "la", content: "Adult $20", cols: 10 }),
          button({ id: "a-", label: "-", onPress: "a-", size: "compact" }),
          text({ id: "na", content: [val({ key: "adults" })], cols: 2, align: "center" }),
          button({ id: "a+", label: "+", onPress: "a+", size: "compact" }),
        ] }),
        row({ id: "rk", gap: space(2), align: "center", children: [
          text({ id: "lk", content: "Child $8", cols: 10 }),
          button({ id: "k-", label: "-", onPress: "k-", size: "compact" }),
          text({ id: "nk", content: [val({ key: "kids" })], cols: 2, align: "center" }),
          button({ id: "k+", label: "+", onPress: "k+", size: "compact" }),
        ] }),
        input({ id: "code", placeholder: "Discount code", cols: 16, bind: "code", onInput: "code" }),
        text({ id: "badcode", content: "Codes have 6 characters", variant: "caption", color: color("danger"), when: { all: [{ key: "code", is: "nonempty" }, { key: "code", is: "shorterThan", n: 6 }] } }),
        select({ id: "pay", options: ["Card", "Cash", "Points"], bind: "pay", onSelect: "pay" }),
        text({ id: "total", content: ["Total $", val({ terms: [{ key: "adults", times: 20 }, { key: "kids", times: 8 }] })], variant: "heading", cols: 10 }),
        button({ id: "buy", label: "Buy", onPress: "buy", background: color("primary"), color: color("white"), when: { any: [{ key: "adults", is: "atLeast", n: 1 }, { key: "kids", is: "atLeast", n: 1 }] } }),
      ] }),
      on: {
        "a-": { to: "buy", set: { adults: "-1" } }, "a+": { to: "buy", set: { adults: "+1" } },
        "k-": { to: "buy", set: { kids: "-1" } }, "k+": { to: "buy", set: { kids: "+1" } },
        code: "buy", pay: "buy", buy: "buy",
      },
    },
  },
});
